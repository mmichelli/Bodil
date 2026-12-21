//! Et lagringssted alle kan bruke (docs/lager-drift.md): den som driver, kjører en liten
//! påmelding ved siden av Garage. En Ekorn som spør, får sin egen bøtte, sin egen nøkkel og
//! en kvote, som en invitasjon. Ingen konto, ingen innlogging, og ingenting om selskapet
//! sendes: påmeldingen vet bare hvilken adresse spørsmålet kom fra, og den husker det bare
//! i minnet, for å telle.
//!
//! Det som stopper misbruk, er at plassen er liten og at det er grenser: per adresse per
//! døgn, i alt per døgn, og i alt på tjeneren. Kopiene er kryptert før de sendes, så den som
//! driver, kan ikke lese dem.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{IpAddr, Ipv6Addr, TcpStream};
use std::path::Path;
use std::time::Duration;

use chrono::NaiveDate;
use serde_json::{json, Value};

use super::s3::Http;
use super::{drift, invitasjon, land_tillatt, landnavn, Konfig, Oppsett};
use crate::tr;

pub const STI_OM: &str = "/ekorn/lager";
/// Fila skriptet `kopi.sh` på tjeneren skriver når en sikkerhetskopi er tatt: `{"dato": "ÅÅÅÅ-MM-DD"}`.
pub const KOPIFIL: &str = "kopi.json";
/// Så gammel kan sikkerhetskopien til stedet være før Ekorn sier fra, i dager.
pub const KOPI_GAMMEL: i64 = 35;
pub const STI_BLI_MED: &str = "/ekorn/lager/bli-med";
/// Miljøvariabelen som peker på et annet standardsted enn det Ekorn er bygget med.
pub const ADRESSEMILJO: &str = "EKORN_STANDARD_LAGER";
const DOGN: u64 = 24 * 60 * 60;

// ---------------------------------------------------------------------------------------
// Tjeneren.

/// Grensene. Plassen per bøtte står i `drift.yaml` (kvote_mb).
#[derive(Clone, Debug, PartialEq)]
pub struct Regler {
    /// Nye bøtter per adresse per døgn.
    pub per_adresse: usize,
    /// Nye bøtter i alt per døgn.
    pub per_dogn: usize,
    /// Bøtter i alt på tjeneren. Er det fullt, sier påmeldingen det.
    pub i_alt: usize,
}

impl Default for Regler {
    fn default() -> Self {
        Regler { per_adresse: 3, per_dogn: 200, i_alt: 2000 }
    }
}

/// Det påmeldingen husker, bare i minnet: når hver adresse sist fikk en bøtte.
#[derive(Default)]
pub struct Teller {
    per_adresse: HashMap<String, Vec<u64>>,
    fullt: bool,
}

impl Teller {
    fn rydd(&mut self, naa: u64) {
        self.per_adresse.values_mut().for_each(|v| v.retain(|t| t + DOGN > naa));
        self.per_adresse.retain(|_, v| !v.is_empty());
    }
}

/// Det grensen per adresse telles på: en IPv4-adresse, eller nettet (/64) en IPv6-adresse
/// ligger i. Én kunde får et helt /64, og kunne ellers spurt fra så mange adresser det skulle være.
fn nettet(adresse: &str) -> String {
    match adresse.trim().parse::<IpAddr>().map(|a| a.to_canonical()) {
        Ok(IpAddr::V6(a)) => format!("{}/64", Ipv6Addr::from_bits(a.to_bits() >> 64 << 64)),
        Ok(a) => a.to_string(),
        Err(_) => adresse.to_string(),
    }
}

/// Datoen for tjenerens siste sikkerhetskopi, slik `kopi.sh` skrev den. Bare en dato slipper ut.
fn sist_kopi(oppsett: &Oppsett) -> Option<String> {
    let v: Value = serde_json::from_str(&std::fs::read_to_string(oppsett.mappe.join(KOPIFIL)).ok()?).ok()?;
    dato(v["dato"].as_str()?).map(|d| d.to_string())
}

fn dato(s: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d").ok()
}

/// Et svar: statuskoden og JSON.
#[derive(Debug, PartialEq)]
pub struct Ut {
    pub status: u16,
    pub kropp: String,
}

fn ut(status: u16, v: Value) -> Ut {
    Ut { status, kropp: v.to_string() }
}

fn feil(status: u16, kode: &str) -> Ut {
    ut(status, json!({"v": 1, "feil": kode}))
}

/// Svarer på ett spørsmål. `adresse` er den som spør (fra proxyen foran), `naa` er sekunder
/// siden 1970. Svaret sier aldri noe om tjenerens innside, og koden føres ikke noe sted.
pub fn svar(oppsett: &Oppsett, regler: &Regler, teller: &mut Teller, metode: &str, sti: &str, adresse: &str, naa: u64, http: &dyn Http) -> Ut {
    let sti = sti.split('?').next().unwrap_or_default().trim_end_matches('/');
    let d = match drift::les(oppsett) {
        Ok(Some(d)) => d,
        _ => return feil(503, "ikke_satt_opp"),
    };
    match (metode, sti) {
        ("GET", STI_OM) => ut(200, json!({"v": 1, "navn": d.navn, "s3": d.s3, "land": d.land.to_uppercase(), "kontakt": d.kontakt, "kvote_mb": d.kvote_mb, "aapent": !teller.fullt, "kopi": sist_kopi(oppsett)})),
        ("POST", STI_BLI_MED) => {
            teller.rydd(naa);
            let nettet = nettet(adresse);
            if teller.per_adresse.get(&nettet).map_or(0, Vec::len) >= regler.per_adresse {
                return feil(429, "for_mange_fra_deg");
            }
            if teller.per_adresse.values().map(Vec::len).sum::<usize>() >= regler.per_dogn {
                return feil(429, "for_mange_i_dag");
            }
            match drift::antall(oppsett, http) {
                Ok(n) if n >= regler.i_alt => {
                    teller.fullt = true;
                    return feil(503, "fullt");
                }
                Ok(_) => teller.fullt = false,
                Err(_) => return feil(502, "tjeneren_svarer_ikke"),
            }
            // Navnet er tilfeldig: bøtta sier ikke hvem den tilhører.
            let navn = format!("p{}", &uuid::Uuid::new_v4().simple().to_string()[..20]);
            match drift::inviter(oppsett, &navn, http) {
                Ok(kode) => {
                    teller.per_adresse.entry(nettet).or_default().push(naa);
                    ut(201, json!({"v": 1, "kode": kode}))
                }
                Err(_) => feil(502, "tjeneren_svarer_ikke"),
            }
        }
        (_, STI_OM | STI_BLI_MED) => feil(405, "feil_metode"),
        _ => feil(404, "finnes_ikke"),
    }
}

/// Leser ett spørsmål fra en forbindelse og svarer. Gir statuskoden, til den som teller. Påmeldingen står bak en proxy som tar
/// https og setter `X-Forwarded-For`: uten den brukes adressen forbindelsen kom fra.
pub fn betjen(mut strom: TcpStream, oppsett: &Oppsett, regler: &Regler, teller: &mut Teller, naa: u64, http: &dyn Http) -> u16 {
    let _ = strom.set_read_timeout(Some(Duration::from_secs(5)));
    let _ = strom.set_write_timeout(Some(Duration::from_secs(5)));
    let mut hode = Vec::new();
    let mut buf = [0u8; 1024];
    // Bare hodet leses: spørsmålene har ikke noe innhold påmeldingen bruker.
    while !hode.windows(4).any(|w| w == b"\r\n\r\n") && hode.len() < 8192 {
        match strom.read(&mut buf) {
            Ok(0) | Err(_) => break,
            Ok(n) => hode.extend_from_slice(&buf[..n]),
        }
    }
    let tekst = String::from_utf8_lossy(&hode);
    let mut linjer = tekst.split("\r\n");
    let mut forste = linjer.next().unwrap_or_default().split(' ');
    let (metode, sti) = (forste.next().unwrap_or_default(), forste.next().unwrap_or_default());
    let videresendt = linjer.take_while(|l| !l.is_empty()).filter_map(|l| l.split_once(':')).find(|(n, _)| n.eq_ignore_ascii_case("x-forwarded-for")).and_then(|(_, v)| v.rsplit(',').next().map(|a| a.trim().to_string())).filter(|a| !a.is_empty());
    let adresse = videresendt.or_else(|| strom.peer_addr().ok().map(|a| a.ip().to_string())).unwrap_or_default();
    let u = if metode.is_empty() || !sti.starts_with('/') { feil(400, "uleselig") } else { svar(oppsett, regler, teller, metode, sti, &adresse, naa, http) };
    let grunn = match u.status {
        200 => "OK",
        201 => "Created",
        400 => "Bad Request",
        404 => "Not Found",
        405 => "Method Not Allowed",
        429 => "Too Many Requests",
        502 => "Bad Gateway",
        _ => "Service Unavailable",
    };
    let _ = write!(strom, "HTTP/1.1 {} {grunn}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n{}", u.status, u.kropp.len(), u.kropp);
    let _ = strom.flush();
    u.status
}

// ---------------------------------------------------------------------------------------
// Ekorn hos eieren.

/// Adressen til standardstedet: miljøvariabelen, ellers den Ekorn er bygget med.
pub fn adresse() -> Option<String> {
    std::env::var(ADRESSEMILJO).ok().or_else(|| option_env!("EKORN_STANDARD_LAGER").map(str::to_string)).map(|a| a.trim().trim_end_matches('/').to_string()).filter(|a| !a.is_empty())
}

/// Det standardstedet sier om seg selv, før eieren velger det.
#[derive(Clone, Debug, PartialEq)]
pub struct Om {
    pub navn: String,
    /// S3-adressen kopiene går til.
    pub s3: String,
    pub land: String,
    pub kontakt: String,
    pub kvote_mb: u64,
    /// Om det er plass til flere.
    pub aapent: bool,
    /// Datoen (ÅÅÅÅ-MM-DD) stedet sier det sist tok sikkerhetskopi av tjeneren. Det er
    /// driverens ord: Ekorn kan ikke kontrollere det.
    pub kopi: Option<String>,
}

fn nede() -> String {
    tr!("Fikk ikke svar fra lagringsstedet. Se at maskinen er på nett og prøv igjen senere. Ingenting er endret.")
}

fn trygg(adresse: &str) -> Result<(), String> {
    if adresse.starts_with("https://") || adresse.starts_with("http://127.0.0.1:") || adresse.starts_with("http://localhost:") {
        Ok(())
    } else {
        Err(tr!("Adressen til lagringsstedet må begynne med https://. Ingenting er sendt."))
    }
}

fn kall(adresse: &str, metode: &str, sti: &str, http: &dyn Http) -> Result<(u16, Value), String> {
    trygg(adresse)?;
    let s = http.send(metode, &format!("{adresse}{sti}"), &[("accept".into(), "application/json".into())], &[]).map_err(|_| nede())?;
    let v: Value = serde_json::from_slice(&s.kropp).map_err(|_| nede())?;
    if v["v"].as_i64() != Some(1) {
        return Err(tr!("Lagringsstedet svarer på en måte denne utgaven av Ekorn ikke kjenner. Oppdater Ekorn og prøv igjen. Ingenting er endret."));
    }
    Ok((s.status, v))
}

/// Spør standardstedet hvem det er. Sender ingenting om selskapet.
pub fn om(adresse: &str, http: &dyn Http) -> Result<Om, String> {
    let (status, v) = kall(adresse, "GET", STI_OM, http)?;
    if status != 200 {
        return Err(nede());
    }
    let s = |n: &str| crate::paa_en_linje(v[n].as_str().unwrap_or_default(), 200);
    let om = Om { navn: s("navn"), s3: s("s3"), land: s("land").to_uppercase(), kontakt: s("kontakt"), kvote_mb: v["kvote_mb"].as_u64().unwrap_or(0), aapent: v["aapent"].as_bool().unwrap_or(false), kopi: v["kopi"].as_str().and_then(dato).map(|d| d.to_string()) };
    if om.navn.is_empty() || om.s3.is_empty() || om.land.is_empty() {
        return Err(nede());
    }
    Ok(om)
}

/// Én linje om stedet, før eieren velger det.
pub fn omlinje(om: &Om) -> String {
    let plass = drift::storrelse(om.kvote_mb * 1024 * 1024);
    let linje = tr!("{navn}, i {land}. {plass} per selskap, gratis. Kopiene krypteres på maskinen din før de sendes, så den som driver stedet, kan ikke lese dem.", navn = om.navn, land = landnavn(&om.land), plass);
    let linje = if om.kontakt.is_empty() { linje } else { format!("{linje} {}", tr!("Drives av {kontakt}.", kontakt = om.kontakt)) };
    match &om.kopi {
        Some(d) => format!("{linje} {}", tr!("Stedet tar sikkerhetskopi av tjeneren, sist {dato}.", dato = super::norsk_dato(d))),
        None => linje,
    }
}

/// Hva stedet sier om sin egen sikkerhetskopi, til årskontrollen. Det er driverens ord.
pub fn kopilinje(navn: &str, om: &Om, i_dag: NaiveDate) -> String {
    match om.kopi.as_deref().and_then(dato) {
        None => tr!("{navn} sier ikke om tjeneren har sikkerhetskopi. Da er det de andre lagringsstedene dine som redder deg hvis den svikter.", navn),
        Some(d) if (i_dag - d).num_days() > KOPI_GAMMEL => tr!("{navn} tok sist sikkerhetskopi av tjeneren {dato}. Det er lenge siden. Spør den som driver stedet.", navn, dato = super::norsk_dato(&d.to_string())),
        Some(d) => tr!("{navn} tok sist sikkerhetskopi av tjeneren {dato}.", navn, dato = super::norsk_dato(&d.to_string())),
    }
}

/// Årskontrollen spør hvert S3-sted som er en Ekorn-påmelding, om sikkerhetskopien. Steder
/// som ikke svarer som en påmelding, hoppes stille over. Ingenting om selskapet sendes.
pub fn kopilinjer(konfig: &Konfig, http: &dyn Http, i_dag: NaiveDate) -> Vec<String> {
    let mut spurt = Vec::new();
    let mut linjer = Vec::new();
    for p in &konfig.plasser {
        if let super::Slag::S3 { endpoint, .. } = &p.slag {
            let adresse = endpoint.trim_end_matches('/').to_string();
            if spurt.contains(&adresse) {
                continue;
            }
            if let Ok(om) = om(&adresse, http) {
                linjer.push(kopilinje(&p.navn, &om, i_dag));
            }
            spurt.push(adresse);
        }
    }
    linjer
}

/// Ber om en plass. Svaret er en invitasjon: et passord, som ikke vises og ikke føres i loggen.
pub fn hent_kode(adresse: &str, http: &dyn Http) -> Result<String, String> {
    let (status, v) = kall(adresse, "POST", STI_BLI_MED, http)?;
    match (status, v["feil"].as_str().unwrap_or_default(), v["kode"].as_str()) {
        (201, _, Some(kode)) => Ok(kode.to_string()),
        (_, "for_mange_fra_deg", _) => Err(tr!("Lagringsstedet har alt gitt nettet ditt så mange plasser som det gir på ett døgn. Prøv igjen i morgen. Ingenting er endret.")),
        (_, "for_mange_i_dag", _) => Err(tr!("Lagringsstedet har gitt så mange plasser i dag som det gir på ett døgn. Prøv igjen i morgen. Ingenting er endret.")),
        (_, "fullt", _) => Err(tr!("Lagringsstedet er fullt og tar ikke imot flere. Velg et annet lagringssted. Ingenting er endret.")),
        _ => Err(nede()),
    }
}

/// Legger standardstedet til som lagringssted: spør hvem det er, ber om en plass og blir med
/// som med en invitasjon. Har eieren det allerede, spørres det ikke på nytt.
pub fn bli_med(rot: &Path, oppsett: &Oppsett, adresse: &str, http: &dyn Http, i_dag: &str) -> Result<Vec<String>, String> {
    let standard = self::adresse().as_deref() == Some(adresse.trim().trim_end_matches('/'));
    bli_med_som(rot, oppsett, adresse, standard, http, i_dag)
}

/// Som `bli_med`. Er stedet Ekorns eget (`standard`), teller det som alle lagringsstedene
/// som trengs: det tar sin egen sikkerhetskopi av tjeneren.
pub fn bli_med_som(rot: &Path, oppsett: &Oppsett, adresse: &str, standard: bool, http: &dyn Http, i_dag: &str) -> Result<Vec<String>, String> {
    oppsett.sjekk(rot)?;
    let om = om(adresse, http)?;
    if !land_tillatt(&om.land)? {
        return Err(tr!("Lagringsstedet sier at det ligger i {land}, og der kan regnskapet ikke oppbevares. Ingenting er endret.", land = landnavn(&om.land)));
    }
    let konfig = Konfig::les(oppsett)?;
    if let Some(p) = konfig.plasser.iter().find(|p| p.hvor().contains(om.s3.trim_end_matches('/'))) {
        return Err(tr!("Du har allerede en plass der: lagringsstedet {navn}. Ingenting er endret.", navn = p.navn));
    }
    if !om.aapent {
        return Err(tr!("Lagringsstedet er fullt og tar ikke imot flere. Velg et annet lagringssted. Ingenting er endret."));
    }
    let kode = hent_kode(adresse, http)?;
    // Koden skal peke dit stedet sa: ellers er det ikke det eieren valgte.
    let inv = invitasjon::les(&kode)?;
    if inv.endpoint.trim_end_matches('/') != om.s3.trim_end_matches('/') {
        return Err(tr!("Lagringsstedet ga en plass et annet sted enn det sa. Ekorn bruker den ikke. Ingenting er endret."));
    }
    let mut linjer = super::bli_med(rot, oppsett, &kode, i_dag)?;
    if standard {
        let mut konfig = Konfig::les(oppsett)?;
        if let Some(navn) = konfig.plasser.iter().find(|p| p.hvor().contains(om.s3.trim_end_matches('/'))).map(|p| p.navn.clone()) {
            konfig.standard = Some(navn.clone());
            konfig.lagre(oppsett)?;
            // Linjene om at det trengs flere lagringssteder, gjelder ikke lenger.
            let n = konfig.plasser.len();
            if n < super::MINST {
                let flere = tr!("Dette er {n} av minst {minst} lagringssteder. Legg til {mangler} til: med tre kan ett forsvinne uten at du mister noe.", n, minst = super::MINST, mangler = super::MINST - n);
                linjer.retain(|l| *l != flere);
            }
            linjer.push(tr!("{navn} tar sin egen sikkerhetskopi av tjeneren, og teller derfor som de tre lagringsstedene du trenger. Du kan legge til flere, men du må ikke.", navn));
        }
    }
    Ok(linjer)
}
