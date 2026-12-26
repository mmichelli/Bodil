//! Til regnskapsføreren og tilbake.
//!
//! `ekorn regnskapsforer <år>` lager en pakke med alt regnskapsføreren trenger for å se over
//! året: gjennomgangen, regnskapet, SAF-T, saldobalanse og hovedbok som CSV, protokollen,
//! filene til myndighetene, bilagene med sjekksummer, en oversikt over hva som er sendt inn,
//! og et utkast til uttalelse fra styret. Filer med fødselsnummer er bare med når eieren ber
//! om det, i en egen mappe. `selskap.yaml` og nøkler er aldri med.
//!
//! Regnskapsføreren svarer i `<år>/regnskapsforer.yaml` (`docs/regnskapsforer.md`). Merknader
//! som ikke er `ok`, stopper `ekorn innsending` og `ekorn send` ([`sperre`]). Regnskapsføreren
//! kan også merke året som gjennomgått, med versjonen av pakken: sjekksummen av
//! `grunnlag.sha256`. Ekorn sier fra når grunnlaget er endret etterpå.
//!
//! Det som går til regnskapsføreren er alltid på bokmål. Det som vises på skjermen følger språket.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use yaml_rust2::Yaml;

use crate::kjerne::{self, Kontroll, Sendes};
use crate::regnskap::kr;
use crate::{laas, saft, spor, tr, trygt};

/// Fila regnskapsføreren skriver, i årsmappa.
pub const MERKNADSFIL: &str = "regnskapsforer.yaml";
/// Sjekksummene av grunnlaget i pakken. Sjekksummen av denne fila er pakkens versjon.
pub const GRUNNLAGSINDEKS: &str = "grunnlag.sha256";
/// Sjekksummene av alle filene i pakken.
pub const SJEKKSUMMER: &str = "sjekksummer.sha256";
/// Undermappa for filer med fødselsnummer.
pub const MED_FNR: &str = "med-fodselsnummer";
/// I årsmappa: grunnlaget for hver pakke som er laget, så Ekorn kan si hva som er endret.
pub const PAKKER: &str = "regnskapsforer-pakker";
/// Merket som viser at en mappe er en pakke fra Ekorn, og kan skrives over.
const MERKE: &str = ".ekorn-regnskapsforerpakke";
const ZIPMERKE: &[u8] = b"Ekorn: pakke til regnskapsforeren";

// --- Merknadene ------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Ok,
    Endre,
    ManglerDokument,
    Spoersmaal,
}

impl Status {
    pub const ALLE: [Status; 4] = [Status::Ok, Status::Endre, Status::ManglerDokument, Status::Spoersmaal];

    /// Navnet i `regnskapsforer.yaml`. Det samme på alle språk.
    pub fn navn(self) -> &'static str {
        match self {
            Status::Ok => "ok",
            Status::Endre => "endre",
            Status::ManglerDokument => "mangler_dokument",
            Status::Spoersmaal => "spørsmål",
        }
    }

    pub fn fra_navn(navn: &str) -> Option<Status> {
        match navn.trim().to_lowercase().replace([' ', '-'], "_").as_str() {
            "ok" => Some(Status::Ok),
            "endre" | "endring" => Some(Status::Endre),
            "mangler_dokument" | "mangler_dokumentasjon" => Some(Status::ManglerDokument),
            "spørsmål" | "sporsmal" | "spoersmaal" | "spørsmal" => Some(Status::Spoersmaal),
            _ => None,
        }
    }

    /// Det eieren ser.
    pub fn vist(self) -> String {
        match self {
            Status::Ok => tr!("OK"),
            Status::Endre => tr!("Endre"),
            Status::ManglerDokument => tr!("Mangler dokument"),
            Status::Spoersmaal => tr!("Spørsmål"),
        }
    }
}

/// Det en merknad gjelder, slik Ekorn fant det igjen i året.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Gjelder {
    /// Et svar i veiviseren. `id` er id-en svaret har nå (til `ekorn foer <år> --angre <id>`).
    Svar {
        id: String,
        tittel: String,
        valgt: String,
        /// Valgene på spørsmålet som stopper året (tekst og id), så et forslag om et av dem
        /// kan advares mot.
        stopper: Vec<(String, String)>,
    },
    /// Et bilag, med nummeret fra `ekorn bilag <år>`.
    Bilag { nr: usize, gjelder: String },
    /// En banklinje reglene førte uten å spørre, slik den står i klartekst.
    Linje(String),
    /// En fil i pakken.
    Fil(String),
    Generelt,
    /// Ekorn finner ikke det merknaden gjelder. Merknaden er åpen likevel.
    Ukjent(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Merknad {
    /// Plassen i fila, fra 1.
    pub nr: usize,
    pub gjelder: Gjelder,
    pub status: Status,
    pub kommentar: String,
    /// Regnskapsførerens forslag til svar, når merknaden gjelder et svar.
    pub forslag: Option<String>,
}

impl Merknad {
    pub fn aapen(&self) -> bool {
        self.status != Status::Ok
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gjennomgatt {
    pub dato: String,
    pub navn: String,
    pub versjon: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Tilbakemelding {
    pub merknader: Vec<Merknad>,
    pub gjennomgatt: Option<Gjennomgatt>,
}

/// Det i året en merknad kan gjelde: svarene og bilagene.
#[derive(Debug, Clone, Default)]
pub struct Innhold {
    /// (id, gjelder i svar.yaml, nøkkelen i klartekst, tittel, valgt)
    pub svar: Vec<(String, String, String, String, String)>,
    /// (nr, gjelder)
    pub bilag: Vec<(usize, String)>,
    /// For hvert svar: valgene på spørsmålet som stopper året (id-en til svaret, tekst, valg-id).
    pub stoppende: Vec<(String, String, String)>,
    /// Banklinjene reglene førte uten å spørre: (klartekst, hva de ble ført som).
    pub linjer: Vec<(String, String)>,
}

fn dato_no(iso: &str) -> String {
    match iso.split('-').collect::<Vec<_>>().as_slice() {
        [aa, mm, dd] => format!("{dd}.{mm}.{aa}"),
        _ => iso.to_string(),
    }
}

/// «2025-04-02 20000 Innskudd fra eier» fra svar.yaml som «02.04.2025 Innskudd fra eier (20 000 kr)».
pub(crate) fn linje_fra_gjelder(gjelder: &str) -> Option<String> {
    let mut d = gjelder.splitn(3, ' ');
    let (dato, belop, tekst) = (d.next()?, d.next()?, d.next()?);
    if dato.len() != 10 || dato.chars().filter(|c| *c == '-').count() != 2 {
        return None;
    }
    let ore = (belop.replace(',', ".").parse::<f64>().ok()? * 100.0).round() as i64;
    Some(format!("{} {} ({})", dato_no(dato), tekst.trim(), kr(ore)))
}

fn normalisert(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

impl Innhold {
    /// Leser svarene og bilagene for året. Tomt når året ikke er ført med veiviseren.
    pub fn les(rot: &Path, aar: i32) -> Innhold {
        let mut ut = Innhold::default();
        let svar = trygt::les(rot, rot.join(aar.to_string()).join(kjerne::SVARFIL)).ok().and_then(|t| crate::veiviser::Svarliste::fra_yaml(&t).ok()).unwrap_or_default();
        let vv = kjerne::veiviser_les(rot, aar).and_then(|g| crate::veiviser::kjor(&g)).ok();
        for s in &svar.0 {
            let ferdig = vv.as_ref().and_then(|v| v.ferdige.iter().find(|f| f.id == s.id));
            // Et svar veiviseren ikke kommer til (fordi et svar før stopper året, eller det er
            // svaret som stopper), har ingen tittel derfra. Da brukes banklinja fra svar.yaml.
            let fra_svarfila = (ferdig.is_none()).then(|| linje_fra_gjelder(&s.gjelder)).flatten();
            let tittel = ferdig.map(|f| f.tittel.clone()).or_else(|| fra_svarfila.clone()).unwrap_or_else(|| s.id.clone());
            let klartekst = match ferdig.and_then(|f| f.linje.as_ref()) {
                Some(l) => format!("{} {} ({})", dato_no(&l.dato), l.beskrivelse, kr(l.belop)),
                None => fra_svarfila.unwrap_or_else(|| s.id.clone()),
            };
            let valgt = ferdig.and_then(|f| f.spoersmaal.as_ref().and_then(|q| q.valg.iter().find(|v| v.id == s.valg)).map(|v| v.tekst.clone())).unwrap_or_else(|| s.valg.clone());
            for v in ferdig.and_then(|f| f.spoersmaal.as_ref()).map(|q| q.valg.as_slice()).unwrap_or_default().iter().filter(|v| v.utenfor) {
                ut.stoppende.push((s.id.clone(), v.tekst.clone(), v.id.clone()));
            }
            if !ut.svar.iter().any(|(id, ..)| *id == s.id) {
                ut.svar.push((s.id.clone(), s.gjelder.clone(), klartekst, tittel, valgt));
            }
        }
        for f in vv.iter().flat_map(|v| v.ferdige.iter()).filter(|f| f.automatisk) {
            if let Some(l) = &f.linje {
                ut.linjer.push((format!("{} {} ({})", dato_no(&l.dato), l.beskrivelse, kr(l.belop)), f.utfall.clone()));
            }
        }
        ut.bilag = kjerne::bilag(rot, aar).unwrap_or_default().into_iter().map(|r| (r.nr, r.krav.gjelder)).collect();
        ut
    }

    /// Finner det `tekst` gjelder: et svar, et bilag eller «generelt».
    fn finn(&self, tekst: &str) -> Gjelder {
        let n = normalisert(tekst);
        if n == "generelt" || n.is_empty() {
            return Gjelder::Generelt;
        }
        let svar = |(id, _, _, tittel, valgt): &(String, String, String, String, String)| Gjelder::Svar {
            id: id.clone(),
            tittel: tittel.clone(),
            valgt: valgt.clone(),
            stopper: self.stoppende.iter().filter(|(i, ..)| i == id).map(|(_, t, v)| (t.clone(), v.clone())).collect(),
        };
        // Først nøyaktig: gjelder i svar.yaml, klarteksten, eller en id som ikke er en plass i banken.
        if let Some(s) = self.svar.iter().find(|(id, g, k, ..)| (!g.is_empty() && normalisert(g) == n) || normalisert(k) == n || (!id.starts_with("linje-") && normalisert(id) == n)) {
            return svar(s);
        }
        // En banklinje før bilaget: et bilag har sitt eget felt (`bilag: <nr>`).
        if let Some((k, _)) = self.linjer.iter().find(|(k, _)| normalisert(k) == n) {
            return Gjelder::Linje(k.clone());
        }
        if let Some((nr, g)) = self.bilag.iter().find(|(_, g)| normalisert(g) == n) {
            return Gjelder::Bilag { nr: *nr, gjelder: g.clone() };
        }
        // Så løsere: dato og tekst fra banken står i det regnskapsføreren skrev.
        let treff: Vec<_> = self
            .svar
            .iter()
            .filter(|(_, g, k, ..)| {
                let mut deler = g.splitn(3, ' ');
                let (dato, _belop, beskrivelse) = (deler.next().unwrap_or(""), deler.next().unwrap_or(""), deler.next().unwrap_or(""));
                !dato.is_empty() && !beskrivelse.is_empty() && (n.contains(dato) || n.contains(&dato_no(dato))) && n.contains(&normalisert(beskrivelse)) || normalisert(k) == n
            })
            .collect();
        if let [s] = treff.as_slice() {
            return svar(s);
        }
        Gjelder::Ukjent(tekst.trim().to_string())
    }
}

fn yaml_tekst(y: &Yaml) -> Option<String> {
    match y {
        Yaml::String(s) | Yaml::Real(s) => Some(s.trim().to_string()),
        Yaml::Integer(i) => Some(i.to_string()),
        Yaml::Boolean(b) => Some(b.to_string()),
        _ => None,
    }
}

/// Leser `regnskapsforer.yaml`. `Err` sier hva som er galt, og hvor.
pub fn tolk(yaml: &str, aar: i32, innhold: &Innhold) -> Result<Tilbakemelding, String> {
    let fil = format!("{aar}/{MERKNADSFIL}");
    let dok = crate::yaml::last(yaml).map_err(|e| tr!("{fil} kan ikke leses: {e}. Be regnskapsføreren rette fila (docs/regnskapsforer.md viser formatet). Ingenting er endret.", fil, e))?;
    let Some(rot) = dok.into_iter().next() else { return Ok(Tilbakemelding::default()) };
    if rot.as_hash().is_none() {
        return Err(tr!("{fil} har ikke formatet Ekorn venter: øverst skal det stå «merknader:» og eventuelt «gjennomgatt:» (docs/regnskapsforer.md). Ingenting er endret.", fil));
    }
    let mut ut = Tilbakemelding::default();
    let liste = match &rot["merknader"] {
        Yaml::BadValue | Yaml::Null => Vec::new(),
        Yaml::Array(a) => a.clone(),
        _ => return Err(tr!("{fil}: «merknader» skal være en liste, med «- » foran hver merknad. Ingenting er endret.", fil)),
    };
    let lov = Status::ALLE.iter().map(|s| s.navn()).collect::<Vec<_>>().join(", ");
    for (i, m) in liste.iter().enumerate() {
        let nr = i + 1;
        if m.as_hash().is_none() {
            return Err(tr!("{fil}: merknad {nr} er ikke en merknad med felt (gjelder, status, kommentar). Ingenting er endret.", fil, nr));
        }
        let status_tekst = yaml_tekst(&m["status"]).unwrap_or_default();
        let status = Status::fra_navn(&status_tekst).ok_or_else(|| {
            if status_tekst.is_empty() {
                tr!("{fil}: merknad {nr} mangler status. Status er en av: {lov}. Ingenting er endret.", fil, nr, lov)
            } else {
                tr!("{fil}: merknad {nr} har status «{status}», som Ekorn ikke kjenner. Status er en av: {lov}. Ingenting er endret.", fil, nr, status = status_tekst, lov)
            }
        })?;
        let gjelder = if let Some(b) = yaml_tekst(&m["bilag"]) {
            let tall: usize = b.trim_start_matches('0').parse().map_err(|_| tr!("{fil}: merknad {nr} har bilag «{b}». Oppgi nummeret fra lista over bilag, for eksempel bilag: 3. Ingenting er endret.", fil, nr, b))?;
            match innhold.bilag.iter().find(|(n, _)| *n == tall) {
                Some((n, g)) => Gjelder::Bilag { nr: *n, gjelder: g.clone() },
                None => Gjelder::Ukjent(format!("bilag {tall}")),
            }
        } else if let Some(f) = yaml_tekst(&m["fil"]) {
            Gjelder::Fil(f)
        } else if let Some(g) = yaml_tekst(&m["gjelder"]) {
            innhold.finn(&g)
        } else {
            return Err(tr!("{fil}: merknad {nr} sier ikke hva den gjelder. Skriv gjelder: (et svar, eller «generelt»), bilag: <nr> eller fil: <navn>. Ingenting er endret.", fil, nr));
        };
        let kommentar = yaml_tekst(&m["kommentar"]).unwrap_or_default();
        let forslag = yaml_tekst(&m["forslag"]).filter(|f| !f.is_empty());
        ut.merknader.push(Merknad { nr, gjelder, status, kommentar, forslag });
    }
    match &rot["gjennomgatt"] {
        Yaml::BadValue | Yaml::Null => {}
        g @ Yaml::Hash(_) => {
            let felt = |navn: &str| yaml_tekst(&g[navn]).filter(|v| !v.is_empty()).ok_or_else(|| tr!("{fil}: «gjennomgatt» mangler {navn}. Den trenger dato, navn og versjon (fra pakkens README). Ingenting er endret.", fil, navn));
            let versjon = felt("versjon")?.to_lowercase();
            if versjon.len() != 64 || !versjon.chars().all(|c| c.is_ascii_hexdigit()) {
                return Err(tr!("{fil}: versjonen under «gjennomgatt» skal være sjekksummen fra pakkens README (64 tegn, 0-9 og a-f). Ingenting er endret.", fil));
            }
            ut.gjennomgatt = Some(Gjennomgatt { dato: felt("dato")?, navn: felt("navn")?, versjon });
        }
        _ => return Err(tr!("{fil}: «gjennomgatt» skal ha dato, navn og versjon på hver sin linje. Ingenting er endret.", fil)),
    }
    Ok(ut)
}

/// Tilbakemeldingen for året. `Ok(None)` når regnskapsføreren ikke har svart.
pub fn les(rot: &Path, aar: i32) -> Result<Option<Tilbakemelding>, String> {
    let Some(tekst) = trygt::les_om_finnes(rot, format!("{aar}/{MERKNADSFIL}"))? else { return Ok(None) };
    tolk(&tekst, aar, &Innhold::les(rot, aar)).map(Some)
}

/// Merknadene som ikke er `ok`. `Err` når fila ikke kan leses.
pub fn aapne(rot: &Path, aar: i32) -> Result<Vec<Merknad>, String> {
    Ok(les(rot, aar)?.map(|t| t.merknader.into_iter().filter(Merknad::aapen).collect()).unwrap_or_default())
}

/// Hva merknaden gjelder, i en kort tekst.
pub fn hva(m: &Merknad) -> String {
    match &m.gjelder {
        Gjelder::Svar { tittel, .. } => tr!("svaret på «{tittel}»", tittel),
        Gjelder::Bilag { nr, gjelder } => tr!("bilag {nr}: {gjelder}", nr, gjelder),
        Gjelder::Linje(tekst) => tr!("banklinja {tekst} (ført etter regel)", tekst),
        Gjelder::Fil(fil) => tr!("fila {fil}", fil),
        Gjelder::Generelt => tr!("året generelt"),
        Gjelder::Ukjent(t) => tr!("«{tekst}» (Ekorn finner ikke hva dette gjelder)", tekst = t),
    }
}

/// Én linje per merknad, til en oversikt.
pub fn kort(m: &Merknad) -> String {
    let (status, hva) = (m.status.vist(), hva(m));
    if m.kommentar.is_empty() {
        tr!("{status}: {hva}", status, hva)
    } else {
        // Et spørsmål eller utrop beholder tegnet sitt: ikke «?.».
        let k = m.kommentar.trim();
        let kommentar = if k.ends_with(['.', '?', '!', '…']) { k.to_string() } else { format!("{k}.") };
        tr!("{status}: {hva}. {kommentar}", status, hva, kommentar)
    }
}

/// Merknaden med det eieren kan gjøre: kommandoen som tar tilbake svaret, og forslaget.
pub fn utfyllende(m: &Merknad, aar: i32) -> Vec<String> {
    let mut ut = vec![kort(m)];
    match &m.gjelder {
        Gjelder::Svar { id, valgt, stopper, .. } => {
            ut.push(tr!("Svaret ditt nå: {valgt}", valgt));
            if let Some(f) = &m.forslag {
                ut.push(tr!("Regnskapsførerens forslag: {forslag}", forslag = f));
                let n = normalisert(f);
                if stopper.iter().any(|(tekst, valg)| { let t = normalisert(tekst); n == t || n == normalisert(valg) || (!n.is_empty() && (t.contains(&n) || n.contains(&t))) }) {
                    ut.push(tr!("Forslaget stopper året: med det svaret er {aar} utenfor det Ekorn fører, og en regnskapsfører må føre året. Snakk med regnskapsføreren før du velger det.", aar));
                }
            }
            if m.status == Status::Endre {
                ut.push(tr!("Er du enig, ta tilbake svaret og svar på nytt (ekorn foer {aar} --angre {id}).", aar, id));
            }
        }
        Gjelder::Bilag { nr, .. } if m.status == Status::ManglerDokument => ut.push(tr!("Legg ved dokumentet (ekorn bilag {aar} {nr} <fil>).", aar, nr)),
        Gjelder::Linje(_) => {
            if let Some(f) = &m.forslag {
                ut.push(tr!("Regnskapsførerens forslag: {forslag}", forslag = f));
            }
            if m.status != Status::Ok {
                ut.push(tr!("Linja er ført etter en fast regel, så det er ingen svar å ta tilbake. Den bygger på banklinja og selskap.yaml (eierposter, eierandel, kostpris). Er noe av det feil, rett det i selskap.yaml eller bankeksporten, og kjør veiviseren på nytt (ekorn foer {aar}). Passer ikke linja i Ekorns regler, må regnskapsføreren føre året.", aar));
            }
        }
        _ => {
            if let Some(f) = &m.forslag {
                ut.push(tr!("Regnskapsførerens forslag: {forslag}", forslag = f));
            }
        }
    }
    // Runden tilbake: hva eieren gjør, og hvordan merknaden blir ok.
    match m.status {
        Status::Ok => {}
        Status::Spoersmaal => ut.push(tr!("Svar regnskapsføreren på spørsmålet, i e-post eller på telefon. Må noe rettes, rett det her og lag en ny pakke (ekorn regnskapsforer {aar} --til <mappe>). Når regnskapsføreren har satt status: ok, legger du inn fila du får tilbake (ekorn regnskapsforer {aar} --legg-inn <fil>).", aar)),
        _ => ut.push(tr!("Når det er rettet, lag en ny pakke (ekorn regnskapsforer {aar} --til <mappe>) og send den. Når regnskapsføreren har satt status: ok, legger du inn fila du får tilbake (ekorn regnskapsforer {aar} --legg-inn <fil>).", aar)),
    }
    ut
}

/// Sier fra når innsending og sending skal stoppe: åpne merknader, eller en fil som ikke kan leses.
/// Kalles fra `kjerne::skriv_innsending` og `kjerne::send_klar`.
pub fn sperre(rot: &Path, aar: i32) -> Option<String> {
    if laas::er_laast(rot, aar) {
        return None;
    }
    match aapne(rot, aar) {
        Err(e) => Some(e),
        Ok(a) if a.is_empty() => None,
        Ok(a) => {
            let liste = a.iter().map(kort).collect::<Vec<_>>().join("\n  - ");
            Some(if a.len() == 1 {
                tr!("Regnskapsføreren har 1 åpen merknad til {aar}:\n  - {liste}\nSe den og svar på den (ekorn regnskapsforer {aar} --merknader). Du kan gå videre når regnskapsføreren har satt den til status: ok i {aar}/{fil}.", aar, liste, fil = MERKNADSFIL)
            } else {
                tr!("Regnskapsføreren har {n} åpne merknader til {aar}:\n  - {liste}\nSe dem og svar på dem (ekorn regnskapsforer {aar} --merknader). Du kan gå videre når regnskapsføreren har satt hver av dem til status: ok i {aar}/{fil}.", n = a.len(), aar, liste, fil = MERKNADSFIL)
            })
        }
    }
}

/// Neste steg for året når merknader står åpne. Brukes av `kjerne::status`.
pub fn neste(rot: &Path, aar: i32) -> Option<String> {
    if laas::er_laast(rot, aar) {
        return None;
    }
    match aapne(rot, aar) {
        Err(e) => Some(e),
        Ok(a) if a.is_empty() => None,
        Ok(a) if a.len() == 1 => Some(tr!("Regnskapsføreren har 1 åpen merknad. Se den og svar på den (ekorn regnskapsforer {aar} --merknader).", aar)),
        Ok(a) => Some(tr!("Regnskapsføreren har {n} åpne merknader. Se dem og svar på dem (ekorn regnskapsforer {aar} --merknader).", n = a.len(), aar)),
    }
}

/// Det `ekorn`, `ekorn status` og vinduet viser om regnskapsføreren for året: åpne merknader
/// og om året er gjennomgått, og om grunnlaget er endret etterpå.
pub fn statuslinjer(rot: &Path, aar: i32) -> Vec<String> {
    let venter = venter_paa_svar(rot, aar);
    let t = match les(rot, aar) {
        Ok(None) => return venter.into_iter().collect(),
        Err(e) => return vec![e],
        Ok(Some(t)) => t,
    };
    let mut ut: Vec<String> = venter.into_iter().collect();
    let aapne: Vec<&Merknad> = t.merknader.iter().filter(|m| m.aapen()).collect();
    if !aapne.is_empty() && !laas::er_laast(rot, aar) {
        ut.push(if aapne.len() == 1 { tr!("1 åpen merknad fra regnskapsføreren (ekorn regnskapsforer {aar} --merknader):", aar) } else { tr!("{n} åpne merknader fra regnskapsføreren (ekorn regnskapsforer {aar} --merknader):", n = aapne.len(), aar) });
        ut.extend(aapne.iter().map(|m| format!("  - {}", kort(m))));
    }
    if let Some(g) = &t.gjennomgatt {
        let (navn, dato) = (g.navn.clone(), g.dato.clone());
        // Gjennomgått er ikke godkjent så lenge noe står åpent.
        ut.push(match (aapne.len(), endret_siden(rot, aar, &g.versjon)) {
            (0, _) => gjennomgang_tekst(rot, aar, g),
            (1, Ok(None)) => tr!("Regnskapsføreren ({navn}) har gått gjennom {aar} ({dato}), men 1 merknad er fortsatt åpen, så året er ikke godkjent ennå.", navn, aar, dato),
            (n, Ok(None)) => tr!("Regnskapsføreren ({navn}) har gått gjennom {aar} ({dato}), men {n} merknader er fortsatt åpne, så året er ikke godkjent ennå.", navn, aar, dato, n),
            (_, _) => gjennomgang_tekst(rot, aar, g),
        });
    }
    ut
}

/// Når en pakke er laget etter det siste svaret fra regnskapsføreren: pakken er ute, og
/// svaret ventes.
fn venter_paa_svar(rot: &Path, aar: i32) -> Option<String> {
    if laas::er_laast(rot, aar) {
        return None;
    }
    let mappe = rot.join(aar.to_string());
    let endret = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
    let pakke = std::fs::read_dir(mappe.join(PAKKER)).ok()?.filter_map(Result::ok).filter_map(|e| endret(&e.path())).max()?;
    if endret(&mappe.join(MERKNADSFIL)).is_some_and(|svar| svar >= pakke) {
        return None;
    }
    let dato = chrono::DateTime::<chrono::Local>::from(pakke).format("%d.%m.%Y").to_string();
    Some(tr!("Pakken til regnskapsføreren ble laget {dato}, og svaret er ikke lagt inn ennå. Når det kommer, legg det inn (ekorn regnskapsforer {aar} --legg-inn <fil>).", dato, aar))
}

fn gjennomgang_tekst(rot: &Path, aar: i32, g: &Gjennomgatt) -> String {
    let (navn, dato) = (g.navn.clone(), g.dato.clone());
    match endret_siden(rot, aar, &g.versjon) {
        Ok(None) => tr!("Regnskapsføreren ({navn}) har gått gjennom {aar} ({dato}), og grunnlaget er uendret siden.", navn, aar, dato),
        Ok(Some(filer)) if filer.is_empty() => tr!("Regnskapsføreren ({navn}) gikk gjennom {aar} ({dato}), men grunnlaget er endret etterpå. Send en ny pakke (ekorn regnskapsforer {aar}).", navn, aar, dato),
        Ok(Some(filer)) => tr!("Regnskapsføreren ({navn}) gikk gjennom {aar} ({dato}), men grunnlaget er endret etterpå: {filer}. Send en ny pakke (ekorn regnskapsforer {aar}).", navn, aar, dato, filer = filer.join(", ")),
        Err(e) => e,
    }
}

/// `Ok(None)`: grunnlaget er det samme som i versjonen. `Ok(Some(filer))`: det er endret, med
/// filene som er endret når Ekorn har pakken som ble laget (tom når den ikke finnes).
pub fn endret_siden(rot: &Path, aar: i32, versjon: &str) -> Result<Option<Vec<String>>, String> {
    let naa = grunnlagsindeks(rot, aar)?;
    if crate::sending::tilstand::sha256_av(naa.as_bytes()) == versjon {
        return Ok(None);
    }
    let Ok(da) = trygt::les(rot, rot.join(aar.to_string()).join(PAKKER).join(format!("{versjon}.sha256"))) else { return Ok(Some(Vec::new())) };
    let kart = |t: &str| -> BTreeMap<String, String> { t.lines().filter(|l| !l.starts_with('#')).filter_map(|l| l.split_once("  ")).map(|(s, f)| (f.to_string(), s.to_string())).collect() };
    let (da, naa) = (kart(&da), kart(&naa));
    let mut filer: Vec<String> = da.keys().chain(naa.keys()).filter(|f| da.get(*f) != naa.get(*f)).cloned().collect();
    filer.sort();
    filer.dedup();
    Ok(Some(filer))
}

/// Kopierer en `regnskapsforer.yaml` fra regnskapsføreren inn i årsmappa, når den kan leses.
pub fn legg_inn(rot: &Path, aar: i32, fil: &Path) -> Result<Kontroll, String> {
    if laas::er_laast(rot, aar) {
        return Err(tr!("{aar} er låst, og får ikke nye filer.", aar));
    }
    if !rot.join(aar.to_string()).is_dir() {
        return Err(tr!("Mappa {aar} finnes ikke. Ingenting er endret.", aar));
    }
    let tekst = trygt::les(rot, trygt::oppgitt(fil)).map_err(|e| trygt::lesefeil(&e, || tr!("Fant ikke fila {fil}. Ingenting er lagt ved.", fil = fil.display())))?;
    let t = tolk(&tekst, aar, &Innhold::les(rot, aar))?;
    let maal = rot.join(aar.to_string()).join(MERKNADSFIL);
    trygt::skriv(rot, &maal, &tekst).map_err(|e| tr!("Kunne ikke skrive {fil}: {e}", fil = format!("{aar}/{MERKNADSFIL}"), e))?;
    let aapne = t.merknader.iter().filter(|m| m.aapen()).count();
    let mut linjer = vec![tr!("Svaret fra regnskapsføreren er lagt inn i {aar}/{fil}.", aar, fil = MERKNADSFIL)];
    linjer.push(match aapne {
        0 => tr!("Ingen merknader står åpne."),
        1 => tr!("1 merknad står åpen (ekorn regnskapsforer {aar} --merknader).", aar),
        n => tr!("{n} merknader står åpne (ekorn regnskapsforer {aar} --merknader).", n, aar),
    });
    if let Some(g) = &t.gjennomgatt {
        linjer.push(gjennomgang_tekst(rot, aar, g));
    }
    Ok(Kontroll { linjer, avvik: Vec::new(), filer: vec![maal] })
}

// --- Bistand i årsregnskapet -----------------------------------------------------------

/// Hva en autorisert regnskapsfører har gjort med årsregnskapet (`regnskapsforer.bistand` i
/// `selskap.yaml`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bistand {
    /// Årsregnskapet er utarbeidet av en autorisert regnskapsfører.
    Utarbeidet,
    /// Selskapet har fått tjenestebistand fra en ekstern autorisert regnskapsfører.
    Bistand,
}

/// Leser `regnskapsforer:` i `selskap.yaml`. `Ok(None)` når den ikke står der.
pub fn bistand(rot: &Path) -> Result<Option<Bistand>, String> {
    let Ok(tekst) = trygt::les(rot, "selskap.yaml") else { return Ok(None) };
    let Some(y) = crate::yaml::last(&tekst).ok().and_then(|d| d.into_iter().next()) else { return Ok(None) };
    let r = &y["regnskapsforer"];
    if matches!(r, Yaml::BadValue | Yaml::Null) {
        return Ok(None);
    }
    match yaml_tekst(&r["bistand"]).unwrap_or_default().to_lowercase().as_str() {
        "utarbeidet" => Ok(Some(Bistand::Utarbeidet)),
        "bistand" => Ok(Some(Bistand::Bistand)),
        "" | "nei" | "ingen" => Ok(None),
        annet => Err(tr!("selskap.yaml: regnskapsforer.bistand er «{annet}». Skriv utarbeidet (en autorisert regnskapsfører har laget årsregnskapet) eller bistand (en autorisert regnskapsfører har hjulpet). Ingen filer er skrevet.", annet)),
    }
}

/// Navnet på regnskapsføreren i `selskap.yaml`, om det står der.
pub fn regnskapsforer_navn(rot: &Path) -> Option<String> {
    let tekst = trygt::les(rot, "selskap.yaml").ok()?;
    let y = crate::yaml::last(&tekst).ok()?.into_iter().next()?;
    yaml_tekst(&y["regnskapsforer"]["navn"]).filter(|n| !n.is_empty())
}

/// De to svarene i årsregnskapet (RR-0002): (utarbeidet av autorisert regnskapsfører,
/// tjenestebistand fra ekstern autorisert regnskapsfører).
pub fn bistand_i_aarsregnskap(b: Option<Bistand>) -> (bool, bool) {
    match b {
        None => (false, false),
        Some(Bistand::Utarbeidet) => (true, true),
        Some(Bistand::Bistand) => (false, true),
    }
}

// --- Pakken ----------------------------------------------------------------------------

/// En ferdig pakke, i minnet: (sti i pakken, innhold).
pub struct Pakke {
    pub filer: Vec<(String, Vec<u8>)>,
    /// Sjekksummen av `grunnlag.sha256`.
    pub versjon: String,
    /// Det som er utelatt eller mangler, til skjermen.
    pub merknader: Vec<String>,
}

/// Filene i årsmappa som er grunnlaget for året, i den rekkefølgen de står i pakken.
fn grunnlagsfiler(rot: &Path, aar: i32) -> Vec<String> {
    let mappe = rot.join(aar.to_string());
    let mut ut: Vec<String> = ["regnskap.md", "spesifikasjoner.md", "saf-t.xml", "protokoll.md", "svar.yaml", "bankeksport.csv", kjerne::MEGLERFIL, kjerne::BILAGSLISTE].iter().filter(|f| kjerne::er_vanlig_fil(&mappe.join(f))).map(|f| f.to_string()).collect();
    for under in ["bilag", "innsending"] {
        let mut navn: Vec<String> = std::fs::read_dir(mappe.join(under)).into_iter().flatten().flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_file())).map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| !n.starts_with('.')).collect();
        navn.sort();
        for n in navn {
            if under == "innsending" && !n.ends_with(".xml") {
                continue;
            }
            ut.push(format!("{under}/{n}"));
        }
    }
    ut
}

/// Fødselsnumrene i `selskap.yaml`, så de holdes ute av pakken.
fn foedselsnumre(rot: &Path) -> Vec<String> {
    let Some(y) = trygt::les(rot, "selskap.yaml").ok().and_then(|t| crate::yaml::last(&t).ok()).and_then(|d| d.into_iter().next()) else { return Vec::new() };
    y["aksjonaerer"].as_vec().map(Vec::as_slice).unwrap_or_default().iter().filter_map(|a| yaml_tekst(&a["fodselsnummer"])).filter(|f| f.len() >= 9).collect()
}

/// Har fila fødselsnummer? Aksjonærregisteroppgavens underskjema og config.yaml har det
/// alltid; ellers ser Ekorn etter fødselsnumrene i selskap.yaml.
fn har_fnr(navn: &str, innhold: &[u8], fnr: &[String]) -> bool {
    let base = navn.rsplit('/').next().unwrap_or(navn);
    if base == "config.yaml" || (base.starts_with("aksjonaerregister_") && base.contains("underskjema")) {
        return true;
    }
    let tekst = String::from_utf8_lossy(innhold);
    fnr.iter().any(|f| tekst.contains(f.as_str()))
}

/// Har bilaget et fødselsnummer, også når det er en PDF eller et Office-dokument? `None` når
/// Ekorn ikke kan lese teksten i det.
fn bilag_har_fnr(innhold: &[u8], fnr: &[String]) -> Option<bool> {
    crate::tekstlag::les(innhold).map(|t| crate::tekstlag::har_foedselsnummer(&t, fnr))
}

/// Grunnlaget for året som `grunnlag.sha256`: «<sha256>  <fil>» per fil, uten filene med
/// fødselsnummer. Den samme for de samme filene, så versjonen kan sammenlignes senere.
pub fn grunnlagsindeks(rot: &Path, aar: i32) -> Result<String, String> {
    let mappe = rot.join(aar.to_string());
    let fnr = foedselsnumre(rot);
    let mut ut = format!("# Grunnlaget for regnskapsåret {aar}: filene fra årsmappa, med sjekksum (sha256).\n# Sjekksummen av denne fila er pakkens versjon. Filer med fødselsnummer er ikke med.\n");
    for f in grunnlagsfiler(rot, aar) {
        let innhold = trygt::les_byte(rot, mappe.join(&f)).map_err(|e| tr!("Kunne ikke lese {fil}: {e}", fil = format!("{aar}/{f}"), e))?;
        if har_fnr(&f, &innhold, &fnr) {
            continue;
        }
        ut += &format!("{}  {f}\n", crate::sending::tilstand::sha256_av(&innhold));
    }
    Ok(ut)
}

/// Pakkens versjon nå: sjekksummen av grunnlagsindeksen.
pub fn versjon(rot: &Path, aar: i32) -> Result<String, String> {
    grunnlagsindeks(rot, aar).map(|i| crate::sending::tilstand::sha256_av(i.as_bytes()))
}

/// Beløp med desimalkomma og uten tusenskille, slik Excel på norsk leser det.
fn csv_belop(ore: i64) -> String {
    format!("{}{},{:02}", if ore < 0 { "-" } else { "" }, ore.abs() / 100, ore.abs() % 100)
}

fn csv_felt(s: &str) -> String {
    // En tekst som begynner med = + - @ kan bli en formel i Excel. Beløp («-0,05») er tall og står som de er.
    let tall = |t: &str| {
        let (kr, ore) = t.split_once(',').unwrap_or((t, "0"));
        !kr.is_empty() && !ore.is_empty() && kr.bytes().chain(ore.bytes()).all(|b| b.is_ascii_digit())
    };
    let s = if s.starts_with(['=', '+', '-', '@', '\t', '\r']) && !s.strip_prefix('-').is_some_and(tall) { format!("'{s}") } else { s.to_string() };
    if s.contains([';', '"', '\n', '\r']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s
    }
}

/// CSV med semikolon, CRLF og UTF-8 med BOM, så Excel åpner den riktig.
fn csv(rader: Vec<Vec<String>>) -> Vec<u8> {
    let mut ut = "\u{feff}".to_string();
    for r in rader {
        ut += &r.iter().map(|f| csv_felt(f)).collect::<Vec<_>>().join(";");
        ut += "\r\n";
    }
    ut.into_bytes()
}

/// Bankfila slik banken laget den, bare trygg i et regneark.
const BANK_REGNEARK: &str = "bankeksport-regneark.csv";
const MEGLER_REGNEARK: &str = "megler-regneark.csv";

/// CSV-en `raa` med hver celle gjennom [`csv_felt`].
fn csv_for_regneark(raa: &str) -> Vec<u8> {
    let skille = if raa.lines().next().is_some_and(|l| l.contains(';')) { ';' } else { ',' };
    csv(raa.trim_start_matches('\u{feff}').lines().map(|l| crate::veiviser::csv_felt(l, skille).unwrap_or_else(|| vec![l.to_string()])).collect())
}

/// Saldobalansen: konto, navn, inngående, bevegelse, utgående. Debet positivt, kredit negativt.
pub fn saldobalanse(s: &spor::Sjekk) -> Vec<u8> {
    let mut rader = vec![["konto", "navn", "inngående", "bevegelse", "utgående"].map(String::from).to_vec()];
    let (Some(ib), Some(ub)) = (s.tilstander.first().map(|t| &t.saldo), s.tilstander.last().map(|t| &t.ub)) else { return csv(rader) };
    let saldo = |m: &crate::modell::Saldo, k: u16| m.get(&k).copied().unwrap_or(0);
    let bilag = saft::bilagsliste(s).unwrap_or_default();
    for k in crate::modell::KONTOER {
        let (i, u) = (saldo(ib, k), saldo(ub, k));
        if i == 0 && u == 0 && !bilag.iter().any(|b| b.linjer.iter().any(|(konto, _)| *konto == k)) {
            continue;
        }
        rader.push(vec![k.to_string(), saft::kontonavn(k).to_string(), csv_belop(i), csv_belop(u - i), csv_belop(u)]);
    }
    csv(rader)
}

/// Hovedboken: én rad per postering, med bilagsnummeret i hovedboken og nummeret i `ekorn bilag`.
fn hovedbok(bilag: &[saft::Bilag], dokumentasjon: &BTreeMap<usize, Vec<usize>>) -> Vec<u8> {
    let mut rader = vec![["bilag", "dato", "konto", "kontonavn", "tekst", "debet", "kredit", "referanse", "dokumentasjon (ekorn bilag)"].map(String::from).to_vec()];
    for b in bilag {
        let dok = dokumentasjon.get(&b.nr).map(|v| v.iter().map(|n| n.to_string()).collect::<Vec<_>>().join(", ")).unwrap_or_default();
        for (konto, v) in &b.linjer {
            let (debet, kredit) = if *v > 0 { (csv_belop(*v), String::new()) } else { (String::new(), csv_belop(-v)) };
            rader.push(vec![b.nr.to_string(), b.dato.clone(), konto.to_string(), saft::kontonavn(*konto).to_string(), b.tekst.clone(), debet, kredit, b.referanse.clone(), dok.clone()]);
        }
    }
    csv(rader)
}

/// Hvilke bilag i hovedboken et bilagskrav (`linje-N`, `ubetalt-N`, `saldo`) hører til.
fn hovedboksbilag(id: &str, bilag: &[saft::Bilag], spor: &[spor::Post], bank: &[crate::veiviser::Banklinje]) -> Vec<usize> {
    // En id som er et avtrykk av banklinja: bilaget med samme dato og tekst. Står den samme
    // linja flere ganger, hører den n-te til det n-te bilaget.
    if let Some(i) = crate::veiviser::linje_ider(bank).iter().position(|x| x == id) {
        let l = &bank[i];
        let n = bank[..i].iter().filter(|x| x.dato == l.dato && x.beskrivelse == l.beskrivelse).count();
        return bilag.iter().filter(|b| b.dato == l.dato && b.tekst == l.beskrivelse && !matches!(b.hendelse, crate::modell::Hendelse::Aarsslutt { .. })).nth(n).map(|b| vec![b.nr]).unwrap_or_default();
    }
    if let Some(n) = id.strip_prefix("linje-").and_then(|n| n.parse::<usize>().ok()) {
        // Banklinje n er den n-te transaksjonen fra banken i transaksjonsloggen.
        let fra_banken: Vec<&spor::Post> = spor.iter().filter(|p| !matches!(p.hendelse, crate::modell::Hendelse::Aarsslutt { .. })).collect();
        if let Some(p) = fra_banken.get(n.wrapping_sub(1)) {
            return bilag.iter().filter(|b| b.dato == p.dato && b.tekst == p.beskrivelse && b.referanse == p.bilag).map(|b| b.nr).collect();
        }
        return Vec::new();
    }
    if id.starts_with("ubetalt") {
        return bilag.iter().filter(|b| matches!(b.hendelse, crate::modell::Hendelse::Aarsslutt { .. }) && b.linjer.iter().any(|(k, _)| *k == 2400)).map(|b| b.nr).collect();
    }
    Vec::new()
}

fn md_celle(s: &str) -> String {
    s.replace('|', "\\|").replace('\n', " ")
}

struct Statusrad {
    frist: chrono::NaiveDate,
    linje: String,
}

/// Tabellen over hva som er sendt inn, med fristene. På bokmål.
fn innsendingsstatus(rot: &Path, aar: i32, i_dag: chrono::NaiveDate) -> String {
    let mappe = rot.join(aar.to_string());
    let frister = kjerne::frister_for(aar);
    let frist = |nr: usize| frister.get(nr).map(|f| f.0).unwrap_or(i_dag);
    let frist_tekst = |d: chrono::NaiveDate, ferdig: bool| {
        let dager = (i_dag - d).num_days();
        if ferdig {
            d.format("%d.%m.%Y").to_string()
        } else if dager > 0 {
            format!("{} **(gikk ut for {dager} dager siden)**", d.format("%d.%m.%Y"))
        } else if dager == 0 {
            format!("{} **(i dag)**", d.format("%d.%m.%Y"))
        } else {
            format!("{} (om {} dager)", d.format("%d.%m.%Y"), -dager)
        }
    };
    let mut rader: Vec<Statusrad> = Vec::new();
    for (hva, navn, nr) in [(Sendes::Aksjonaerregister, "Aksjonærregisteroppgaven (RF-1086)", 0), (Sendes::Skattemelding, "Skattemeldingen for AS", 1), (Sendes::Aarsregnskap, "Årsregnskapet til Regnskapsregisteret", 3)] {
        let status = kjerne::sendestatus(rot, aar, hva);
        let kv = crate::sending::tilstand::les_json(&crate::sending::tilstand::kvittering_fil(&mappe.join("innsending"), hva.navn()));
        let miljo = kv.as_ref().and_then(|k| k["miljo"].as_str().map(String::from)).unwrap_or_default();
        let ekte = kv.is_some() && miljo == "produksjon";
        let tid = kv.as_ref().and_then(|k| k["tid"].as_str().map(String::from)).unwrap_or_default();
        let svar = kv.as_ref().and_then(|k| k["svar"].as_array().map(|a| a.iter().filter_map(|s| s.as_str()).collect::<Vec<_>>().join(" "))).unwrap_or_default();
        let statustekst = match (status, miljo.as_str()) {
            (_, "test") if kv.is_some() => "Sendt bare til testmiljøet: ikke levert".to_string(),
            (crate::sending::tilstand::Sendestatus::Sendt, _) if hva == Sendes::Aarsregnskap => "Lastet opp fra Ekorn. Levert først når eieren har signert i Altinn".to_string(),
            (crate::sending::tilstand::Sendestatus::Sendt, _) => "Sendt fra Ekorn".to_string(),
            (crate::sending::tilstand::Sendestatus::SendtMenEndret, _) => "Sendt fra Ekorn, men filene er endret etterpå".to_string(),
            (crate::sending::tilstand::Sendestatus::Usikker, _) => "Usikkert om det kom fram: eieren må se i Altinn-innboksen".to_string(),
            (crate::sending::tilstand::Sendestatus::Sender, _) => "Sendes nå".to_string(),
            (crate::sending::tilstand::Sendestatus::IkkeSendt, _) => "Ingen kvittering i Ekorn. Er det levert i Altinn, be eieren om kvitteringen".to_string(),
        };
        let kvittering = if kv.is_some() { format!("{} {}", tid, md_celle(&svar)).trim().to_string() } else { "–".into() };
        rader.push(Statusrad { frist: frist(nr), linje: format!("| {navn} | {} | {statustekst} | {kvittering} |", frist_tekst(frist(nr), ekte)) });
    }
    let moete = trygt::les(rot, mappe.join("protokoll.md")).ok().and_then(|p| crate::dokumenter::moetedato_i(&p)).and_then(|d| chrono::NaiveDate::parse_from_str(&d, "%Y-%m-%d").ok());
    let gf = frist(2);
    let gf_status = match moete {
        Some(d) if d > gf => format!("Holdt {} (etter fristen)", d.format("%d.%m.%Y")),
        Some(d) => format!("Holdt {} (protokoll.md)", d.format("%d.%m.%Y")),
        None => "Ingen protokoll i Ekorn".into(),
    };
    rader.push(Statusrad { frist: gf, linje: format!("| Ordinær generalforsamling | {} | {gf_status} | – |", frist_tekst(gf, moete.is_some())) });
    rader.sort_by_key(|r| r.frist);
    let mut ut = format!("# Innsendingsstatus for {aar}\n\nLaget av Ekorn {}. Ekorn vet bare om det Ekorn selv har sendt: står det «ingen kvittering», kan dokumentet være sendt på annen måte.\n\n", i_dag.format("%d.%m.%Y"));
    ut += "| Dokument | Frist | Status | Kvittering (tid og referanse) |\n|---|---|---|---|\n";
    for r in &rader {
        ut += &r.linje;
        ut.push('\n');
    }
    if laas::er_laast(rot, aar) {
        ut += &format!("\n{aar} er låst i Ekorn: eieren har bekreftet at året er sendt inn.\n");
    }
    ut
}

fn selskapsfelt(rot: &Path, felt: &str) -> String {
    trygt::les(rot, "selskap.yaml").ok().and_then(|t| crate::yaml::last(&t).ok()).and_then(|d| d.into_iter().next()).and_then(|y| yaml_tekst(&y["selskap"][felt])).unwrap_or_default()
}

/// Utkast til uttalelse fra styret (representasjonsbrev), på bokmål.
fn uttalelse(rot: &Path, aar: i32, s: Option<&spor::Sjekk>, i_dag: chrono::NaiveDate) -> String {
    let (navn, org) = (selskapsfelt(rot, "navn"), selskapsfelt(rot, "org_nummer"));
    let styreleder = Some(selskapsfelt(rot, "styreleder")).filter(|n| !n.is_empty()).unwrap_or_else(|| selskapsfelt(rot, "daglig_leder"));
    let til = regnskapsforer_navn(rot).unwrap_or_else(|| "regnskapsføreren".into());
    let ub = |k: u16| s.and_then(|s| s.tilstander.last()).map(|t| t.ub.get(&k).copied().unwrap_or(0)).unwrap_or(0);
    let mut punkter = vec![
        format!("Styret har ansvaret for årsregnskapet for {aar}, og for at det gir et rettvisende bilde etter regnskapsloven og god regnskapsskikk for små foretak."),
        "Vi har gitt deg alle opplysninger og dokumenter vi kjenner til som har betydning for regnskapet, og svarene i Ekorns veiviser (gjennomgang.md) er riktige og fullstendige.".into(),
        format!("Alle transaksjoner i {aar} er bokført. Selskapet har ingen andre bankkontoer enn den bankeksporten gjelder (kontonummer: ______________), og ingen kontanter."),
        format!("Saldoen på bankkontoen 31.12.{aar} er {}. Vi har sammenlignet den med bankens årsoppgave, og den stemmer: ☐ ja ☐ nei", kr(ub(1920))),
        "Selskapet har ingen andre eiendeler, ingen annen gjeld, og ingen garantier, pantsettelser eller andre forpliktelser enn det som står i balansen.".into(),
        format!("Selskapet har ikke hatt ansatte i {aar}, og har ikke utbetalt lønn eller styrehonorar."),
    ];
    let laan = -ub(2250);
    if laan != 0 {
        punkter.push(format!("Lån fra aksjonær er {} per 31.12.{aar}. Vilkår (rente, forfall, om lånet kan kreves tilbakebetalt når som helst): ______________.", kr(laan)));
    }
    let aksjer = ub(1300) + ub(1330) + ub(1350);
    if aksjer != 0 {
        punkter.push(format!("Aksjene selskapet eier er ført til kostpris, {}. Vi kjenner ikke til noe verdifall som gjør at de må skrives ned.", kr(aksjer)));
    }
    let utbytte = s.and_then(|s| s.beregnet.iter().find(|(felt, _)| *felt == "avsatt_for_aaret")).map_or(0, |(_, v)| *v);
    if utbytte != 0 {
        punkter.push(format!("Styret foreslår utbytte for {aar} på {}. Selskapet har dekning for utbyttet etter aksjeloven § 8-1, og forsvarlig egenkapital og likviditet etter utdelingen.", kr(utbytte)));
    }
    punkter.extend([
        "Alle avtaler og transaksjoner med aksjonærer og nærstående er opplyst til deg.".to_string(),
        "Vi kjenner ikke til hendelser etter 31.12 som påvirker regnskapet, utover: ______________.".into(),
        "Vi kjenner ikke til tvister, krav, eller brudd på lover og regler som kan ha betydning for regnskapet.".into(),
    ]);
    let mut ut = format!("# Uttalelse fra styret\n\n**{navn}** (org.nr. {org}), regnskapsåret {aar}\n\nTil: {til}\n\n*Utkast laget av Ekorn {}. Les gjennom, rett det som ikke stemmer, fyll inn feltene med strek, og signer. Uttalelsen er styrets egen: signer ikke noe dere ikke kan stå inne for.*\n\nI forbindelse med årsregnskapet for {aar} bekrefter styret etter beste skjønn og overbevisning:\n\n", i_dag.format("%d.%m.%Y"));
    for (i, p) in punkter.iter().enumerate() {
        ut += &format!("{}. {p}\n", i + 1);
    }
    ut += &format!("\nSted og dato: ______________________\n\n\n______________________\n{styreleder}, styrets leder\n\n\n______________________\nØvrige styremedlemmer\n");
    ut
}

fn readme(aar: i32, navn: &str, versjon: &str, i_dag: chrono::NaiveDate, filer: &[(String, Vec<u8>)], utelatt: &[String], med_fnr: bool, funn: &[String], merk: usize) -> String {
    let finnes = |f: &str| filer.iter().any(|(n, _)| n == f);
    let mut ut = format!("# Regnskapsåret {aar} for {navn}: til regnskapsføreren\n\nLaget av Ekorn {} den {}. Ekorn er et hjelpeverktøy som fører regnskapet for et passivt holdingselskap fra bankens transaksjoner og eierens svar. Denne pakken er laget for at du skal kunne se over året, si fra om det du vil ha endret, og eventuelt bekrefte at du har gått gjennom det.\n\n**Versjon:** `{versjon}`\n\nVersjonen er sjekksummen (sha256) av `{GRUNNLAGSINDEKS}`, som har sjekksummen av hver fil i grunnlaget. Bruk den når du merker året som gjennomgått: da ser Ekorn om noe er endret etterpå.\n\n", env!("CARGO_PKG_VERSION"), i_dag.format("%d.%m.%Y"));
    ut += "## Innhold\n\n";
    let rader: [(&str, &str); 20] = [
        ("gjennomgang.md", "Start her: hva som bygger på eierens svar, hva reglene avgjorde, og funn."),
        ("regnskap.md", "Resultatregnskap, balanse, skattemessige tall og transaksjonslogg."),
        ("spesifikasjoner.md", "Spesifikasjonene bak tallene."),
        ("saf-t.xml", "Hovedboken i SAF-T Financial."),
        ("saldobalanse.csv", "Saldobalanse: konto, navn, inngående, bevegelse, utgående. Debet positivt, kredit negativt."),
        ("hovedbok.csv", "Hovedboken, én rad per postering, med henvisning til bilagene."),
        ("bilagsoversikt.md", "Bilagene med én nummerering (nummeret i `ekorn bilag`), sjekksum og bilaget i hovedboken."),
        ("protokoll.md", "Protokoll fra generalforsamlingen."),
        ("innsendingsstatus.md", "Hva som er sendt inn, når, med kvittering, og fristene."),
        ("uttalelse-fra-styret.md", "Utkast til uttalelse fra styret, til signering."),
        ("svar.yaml", "Eierens svar i veiviseren, slik Ekorn lagret dem."),
        ("bankeksport.csv", "Transaksjonene fra banken, slik de ble lest inn. Dette er bilaget, og Ekorn endrer det ikke: teksten i det er skrevet av andre, og et regneark kan kjøre en celle som begynner med `=`, `+`, `-` eller `@` som en formel."),
        (BANK_REGNEARK, "Den samme fila, trygg å åpne i et regneark: slike celler har fått `'` foran."),
        (kjerne::MEGLERFIL, "Bevegelsene på kontoen hos megleren, slik de ble lest inn: kjøp, salg, utbytte, gebyrer og overføringer."),
        (MEGLER_REGNEARK, "Den samme fila fra megleren, trygg å åpne i et regneark."),
        ("bilag.yaml", "Lista Ekorn fører over bilagene, med sjekksum."),
        ("innsending/", "Filene til myndighetene (uten aksjonærregisterets underskjema, som har fødselsnummer)."),
        ("regnskapsforer.yaml", "Her svarer du. Se under."),
        (GRUNNLAGSINDEKS, "Sjekksummen av hver fil i grunnlaget. Sjekksummen av denne fila er versjonen over."),
        (SJEKKSUMMER, "Sjekksummen av hver fil i pakken (`sha256sum -c sjekksummer.sha256`)."),
    ];
    for (f, om) in rader {
        let med = if f.ends_with('/') { filer.iter().any(|(n, _)| n.starts_with(f)) } else { finnes(f) || f == SJEKKSUMMER };
        if med {
            ut += &format!("- `{f}`: {om}\n");
        }
    }
    if filer.iter().any(|(n, _)| n.starts_with("bilag/")) {
        ut += "- `bilag/`: bilagene, med nummeret fra `ekorn bilag` først i filnavnet.\n";
    }
    if med_fnr {
        ut += &format!("- `{MED_FNR}/`: filer med fødselsnummer (se README der). Behandle dem deretter.\n");
    }
    if !utelatt.is_empty() {
        ut += "\nIkke med:\n\n";
        for u in utelatt {
            ut += &format!("- {u}\n");
        }
    }
    ut += "\n`selskap.yaml` (stamdata med fødselsnummer) og nøkler er aldri med.\n\n";
    ut += "## Det Ekorn har kontrollert\n\n- Hver postering er kjørt gjennom Ekorns bokføringsmodell, og hvert tall i `regnskap.md` er regnet ut på nytt og sammenlignet.\n- Balansen går opp, og spesifikasjonene og SAF-T-fila er laget fra det samme kontrollerte regnskapet.\n- At protokollen, tallgrunnlaget og filene til myndighetene er laget fra regnskapet slik det står nå.\n- At bilagene er de samme som da de ble lagt ved (sjekksum).\n\n";
    if funn.is_empty() && merk > 0 {
        ut += &format!("Kontrollen fant ingen avvik. Gjennomgangen har {merk} ting du bør se særlig på, under «Merk særlig» i `gjennomgang.md`.\n\n");
    } else if funn.is_empty() {
        ut += "Gjennomgangen har ingen funn.\n\n";
    } else {
        ut += "Funn fra gjennomgangen, som du må ta stilling til:\n\n";
        for f in funn {
            ut += &format!("- {f}\n");
        }
        ut += "\n";
    }
    let megler = if finnes(kjerne::MEGLERFIL) { "- Kontoen hos megleren: innskuddet 31.12 og markedsverdien av hvert verdipapir er oppgitt av eieren. Sammenlign dem med oppgaven fra megleren, og se at verdipapirene er aksjer i norske selskaper.\n" } else { "" };
    ut += "## Det Ekorn ikke har kontrollert\n\n- Bankens saldo: bankeksporten har ingen saldo eller kontonummer. Sammenlign saldoen 31.12 med bankens årsoppgave, og spør om selskapet har andre kontoer.\n- Åpningsbalansen mot fjorårets godkjente årsregnskap og skattemelding.\n- Selskapets opplysninger i Brønnøysundregistrene (aksjekapital, styre, om selskapet har valgt bort revisjon).\n- Eierens svar i veiviseren: om et innskudd er lån eller kapital, vilkårene for lån fra aksjonær, og hvilket år et utbytte gjelder.\n- Formuesverdien av aksjene (fra aksjeoppgaven RF-1088), og utsatt skatt.\n- Notene til årsregnskapet: Ekorn lager dem ikke.\n";
    ut += megler;
    ut += "\n";
    ut += &format!("## Slik svarer du\n\nSkriv i `regnskapsforer.yaml` i denne pakken, og send den tilbake til eieren. Eieren legger den inn med `ekorn regnskapsforer {aar} --legg-inn regnskapsforer.yaml`. Fila forklarer formatet, og lista over det du kan vise til står i den.\n\nHver merknad gjelder ett svar i veiviseren, ett bilag, én fil eller året generelt, og har status `ok`, `endre`, `mangler_dokument` eller `spørsmål`, en kommentar, og eventuelt et forslag til svar. Så lenge en merknad ikke er `ok`, lager ikke Ekorn filene til myndighetene og sender ingenting.\n\nNår du har gått gjennom året, skriv:\n\n```yaml\ngjennomgatt:\n  dato: \"ÅÅÅÅ-MM-DD\"\n  navn: \"Ditt navn\"\n  versjon: \"{versjon}\"\n```\n\nFormatet står i `docs/regnskapsforer.md` i Ekorn.\n");
    ut
}

fn mal(aar: i32, innhold: &Innhold) -> String {
    let mut ut = format!(
        "# Merknader fra regnskapsføreren til regnskapsåret {aar}. Format: docs/regnskapsforer.md i Ekorn.\n\
#\n\
# Hver merknad gjelder én ting. Bruk ett av disse feltene:\n\
#   gjelder: \"<svaret, slik det står i lista under>\" eller \"generelt\"\n\
#   bilag: <nummeret fra bilagsoversikt.md>\n\
#   fil: \"<filnavnet i pakken>\"\n\
# status: ok | endre | mangler_dokument | spørsmål\n\
# kommentar: det du vil eieren skal vite eller gjøre\n\
# forslag: (valgfritt) ditt forslag til svar\n\
#\n\
# Eksempel:\n\
#   - gjelder: \"generelt\"\n\
#     status: mangler_dokument\n\
#     kommentar: \"Send bankens årsoppgave for {aar}.\"\n\
#\n\
# Merknader som ikke er ok stopper innsendingen. Sett status: ok når saken er avklart.\n\
#\n"
    );
    if !innhold.svar.is_empty() {
        ut += "# Svarene i veiviseren (gjelder):\n";
        for (_, _, k, tittel, valgt) in &innhold.svar {
            ut += &format!("#   \"{k}\"  ({tittel}: {valgt})\n");
        }
        ut += "#\n";
    }
    if !innhold.linjer.is_empty() {
        ut += "# Banklinjene reglene førte uten å spørre (gjelder):\n";
        for (k, utfall) in &innhold.linjer {
            ut += &format!("#   \"{k}\"  ({utfall})\n");
        }
        ut += "#\n";
    }
    if !innhold.bilag.is_empty() {
        ut += "# Bilagene (bilag):\n";
        for (nr, g) in &innhold.bilag {
            ut += &format!("#   {nr}: {g}\n");
        }
        ut += "#\n";
    }
    ut += "merknader: []\n\n# Når du har gått gjennom året: ta bort # foran de fire linjene under, og skriv\n# dato og navn. Versjonen er denne pakken (den står også i README.md), og viser\n# eieren om noe er endret etter at du så på det.\n# gjennomgatt:\n#   dato: \"ÅÅÅÅ-MM-DD\"\n#   navn: \"\"\n#   versjon: \"\"\n";
    ut
}

/// Bygger pakken for året i minnet. Leser bare.
pub fn bygg_pakke(rot: &Path, aar: i32, i_dag: &str, med_fnr: bool) -> Result<Pakke, String> {
    if let Some(grunn) = trygt::lenkefeil(rot, aar) {
        return Err(tr!("{grunn} Ingenting er skrevet.", grunn));
    }
    let mappe = rot.join(aar.to_string());
    let md = trygt::les(rot, mappe.join("regnskap.md")).map_err(|_| tr!("Fant ikke {aar}/regnskap.md. Før året først (ekorn foer {aar}). Ingenting er skrevet.", aar))?;
    let dato = chrono::NaiveDate::parse_from_str(i_dag, "%Y-%m-%d").unwrap_or_else(|_| crate::i_dag());
    let selskap = trygt::les(rot, "selskap.yaml").ok().and_then(|t| spor::Selskap::les(&t).ok());
    let sjekk = spor::sjekk(&md, selskap.as_ref()).ok();
    let fnr = foedselsnumre(rot);
    let mut filer: Vec<(String, Vec<u8>)> = Vec::new();
    let mut fnr_filer: Vec<(String, Vec<u8>)> = Vec::new();
    let mut merknader = Vec::new();
    let mut utelatt = Vec::new();
    // Bilag Ekorn ikke kan lese teksten i: eieren må selv se etter fødselsnumre.
    let mut uleste: Vec<String> = Vec::new();

    // Gjennomgangen først: den er der regnskapsføreren begynner.
    let g = crate::sprak::med(crate::sprak::Sprak::Nb, || crate::gjennomgang::bygg(rot, aar, i_dag))?;
    // Punktene under «Merk særlig», så README kan vise til dem.
    let merk = g.tekst.split("## Merk særlig\n\n").nth(1).map_or(0, |d| d.split("\n\n").next().unwrap_or("").lines().filter(|l| l.starts_with("- ")).count());
    filer.push(("gjennomgang.md".into(), g.tekst.into_bytes()));
    let funn = g.funn;

    for f in grunnlagsfiler(rot, aar) {
        let innhold = trygt::les_byte(rot, mappe.join(&f)).map_err(|e| tr!("Kunne ikke lese {fil}: {e}", fil = format!("{aar}/{f}"), e))?;
        let i_bilaget = f.starts_with("bilag/").then(|| bilag_har_fnr(&innhold, &fnr));
        if i_bilaget == Some(None) {
            uleste.push(f.trim_start_matches("bilag/").to_string());
        }
        if har_fnr(&f, &innhold, &fnr) || i_bilaget == Some(Some(true)) {
            fnr_filer.push((f, innhold));
        } else {
            let for_regneark = match f.as_str() {
                "bankeksport.csv" => Some(BANK_REGNEARK),
                kjerne::MEGLERFIL => Some(MEGLER_REGNEARK),
                _ => None,
            };
            if let Some(navn) = for_regneark {
                filer.push((navn.into(), csv_for_regneark(&String::from_utf8_lossy(&innhold))));
            }
            filer.push((f, innhold));
        }
    }
    if let Ok(c) = trygt::les_byte(rot, mappe.join("config.yaml")) {
        fnr_filer.push(("config.yaml".into(), c));
    }
    for (f, hva) in [("spesifikasjoner.md", "spesifikasjonene"), ("saf-t.xml", "SAF-T-fila"), ("protokoll.md", "protokollen")] {
        if !mappe.join(f).is_file() {
            utelatt.push(format!("`{f}`: finnes ikke for {aar} ennå ({hva} er ikke laget)."));
        }
    }
    if !filer.iter().any(|(n, _)| n.starts_with("innsending/")) {
        utelatt.push(format!("`innsending/`: filene til myndighetene er ikke laget for {aar} ennå."));
    }

    if let Some(s) = &sjekk {
        filer.push(("saldobalanse.csv".into(), saldobalanse(s)));
        let hb = saft::bilagsliste(s).unwrap_or_default();
        let rader = kjerne::bilag(rot, aar).unwrap_or_default();
        let bank = kjerne::veiviser_les(rot, aar).map(|g| g.bank).unwrap_or_default();
        let mut dokumentasjon: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        let mut oversikt = format!("# Bilag for {aar}\n\nTo nummer: «Nr» er dokumentets nummer, det samme som i `ekorn bilag {aar}` og først i filnavnet i `bilag/`. «Hovedbok» er bilagsnummeret posteringen har i `hovedbok.csv` og `saf-t.xml`, og siste kolonne i `hovedbok.csv` viser tilbake til «Nr». Bankgebyrer og bankrenter er dokumentert av bankens utskrifter og har ikke eget bilag.\n\n| Nr | Gjelder | Dokument | Krav | Fil | Sha256 | Hovedbok |\n|---|---|---|---|---|---|---|\n");
        for r in &rader {
            let hbnr = hovedboksbilag(&r.krav.id, &hb, &s.spor, &bank);
            for n in &hbnr {
                dokumentasjon.entry(*n).or_default().push(r.nr);
            }
            let hb_tekst = if hbnr.is_empty() { "–".to_string() } else { hbnr.iter().map(|n| n.to_string()).collect::<Vec<_>>().join(", ") };
            let krav = if r.krav.paakrevd { "påkrevd" } else { "anbefalt" };
            if r.filer.is_empty() {
                let mangler = if r.krav.paakrevd { "**mangler**" } else { "ikke lagt ved" };
                oversikt += &format!("| {} | {} | {} | {krav} | {mangler} | – | {hb_tekst} |\n", r.nr, md_celle(&r.krav.gjelder), md_celle(&r.krav.dokument));
            }
            let utenfor = |f: &str| match fnr_filer.iter().any(|(n, _)| n.strip_prefix("bilag/") == Some(f)) {
                true if med_fnr => format!(" (i `{MED_FNR}/`)"),
                true => " (ikke med i pakken: har fødselsnummer)".to_string(),
                false => String::new(),
            };
            for f in &r.filer {
                let sum = kjerne::bilagssum(&mappe.join("bilag"), f).unwrap_or_default();
                oversikt += &format!("| {} | {} | {} | {krav} | `bilag/{}`{} | `{sum}` | {hb_tekst} |\n", r.nr, md_celle(&r.krav.gjelder), md_celle(&r.krav.dokument), md_celle(f), utenfor(f));
            }
        }
        if rader.is_empty() {
            oversikt += "| – | Ingen bilagskrav: året er ikke ført med veiviseren. | | | | | |\n";
        }
        let mangler = rader.iter().filter(|r| r.krav.paakrevd && r.filer.is_empty()).count();
        if mangler > 0 {
            merknader.push(format!("{}.", kjerne::bilag_mangler(mangler)));
        }
        filer.push(("hovedbok.csv".into(), hovedbok(&hb, &dokumentasjon)));
        filer.push(("bilagsoversikt.md".into(), oversikt.into_bytes()));
    } else {
        merknader.push(tr!("Regnskapet gikk ikke gjennom kontrollen, så saldobalanse og hovedbok er ikke med. Se hva kontrollen fant (ekorn sjekk {aar}), rett det, og lag pakken på nytt.", aar));
    }
    filer.push(("innsendingsstatus.md".into(), innsendingsstatus(rot, aar, dato).into_bytes()));
    filer.push(("uttalelse-fra-styret.md".into(), uttalelse(rot, aar, sjekk.as_ref(), dato).into_bytes()));
    let indeks = grunnlagsindeks(rot, aar)?;
    let versjon = crate::sending::tilstand::sha256_av(indeks.as_bytes());
    // Svarfila: den forrige, eller malen. Versjonen i den utkommenterte gjennomgatt-blokken
    // er alltid denne pakken, så regnskapsføreren bare tar blokken i bruk.
    let tilbake = trygt::les(rot, mappe.join(MERKNADSFIL)).unwrap_or_else(|_| mal(aar, &Innhold::les(rot, aar)));
    let tilbake = tilbake.lines().map(|l| if l.starts_with("#   versjon: \"") { format!("#   versjon: \"{versjon}\"") } else { l.to_string() }).collect::<Vec<_>>().join("\n") + "\n";
    filer.push((MERKNADSFIL.into(), tilbake.into_bytes()));
    filer.push((GRUNNLAGSINDEKS.into(), indeks.into_bytes()));

    if med_fnr && !fnr_filer.is_empty() {
        let mut lesmeg = String::from("# Filer med fødselsnummer\n\nFilene i denne mappa inneholder fødselsnumre. De er med fordi eieren ba om det (`--med-fodselsnummer`). Ikke legg dem i e-post uten kryptering, ikke last dem opp andre steder, og slett dem når du er ferdig.\n\n");
        for (f, _) in &fnr_filer {
            lesmeg += &format!("- `{f}`\n");
        }
        filer.push((format!("{MED_FNR}/README.md"), lesmeg.into_bytes()));
        for (f, innhold) in fnr_filer {
            filer.push((format!("{MED_FNR}/{f}"), innhold));
        }
    } else if !fnr_filer.is_empty() {
        let navn = fnr_filer.iter().map(|(f, _)| format!("`{f}`")).collect::<Vec<_>>().join(", ");
        utelatt.push(format!("Filer med fødselsnummer ({navn}). Eieren kan lage pakken med `--med-fodselsnummer` hvis du trenger dem; de legges da i en egen mappe, `{MED_FNR}/`."));
        merknader.push(tr!("Filer med fødselsnummer er ikke med ({antall}). Trenger regnskapsføreren dem, lag pakken i terminalen med --med-fodselsnummer.", antall = fnr_filer.len()));
    }

    if !uleste.is_empty() && !med_fnr {
        merknader.push(tr!("Ekorn kan ikke lese teksten i disse bilagene: {filer}. Se selv om det står et fødselsnummer i dem før du sender pakken.", filer = uleste.join(", ")));
    }

    let navn = selskapsfelt(rot, "navn");
    let mut lesmeg = readme(aar, &navn, &versjon, dato, &filer, &utelatt, med_fnr && filer.iter().any(|(n, _)| n.starts_with(MED_FNR)), &funn, merk);
    // Står eksempeldataene igjen, skal det første regnskapsføreren leser si det.
    if let Some(e) = trygt::les(rot, "selskap.yaml").ok().and_then(|t| crate::spor::Selskap::les(&t).ok()).and_then(|s| crate::sprak::med(crate::sprak::Sprak::Nb, || crate::kjerne::eksempeldata(&s))) {
        let e = e.strip_prefix("Merk: ").unwrap_or(&e);
        let advarsel = format!("> **Merk:** {e} Navn, org.nr. og personer i pakken kan derfor være eksempler, ikke selskapets egne.\n\n");
        let etter_tittel = lesmeg.find("\n\n").map(|i| i + 2).unwrap_or(0);
        lesmeg.insert_str(etter_tittel, &advarsel);
        merknader.push(tr!("Pakken er laget med eksempeldataene i selskap.yaml, ikke selskapets egne opplysninger. README sier fra øverst. Fyll inn selskapets egne opplysninger og lag pakken på nytt."));
    }
    filer.insert(0, ("README.md".into(), lesmeg.into_bytes()));
    let mut summer = format!("# Sjekksummen (sha256) av hver fil i pakken. Kontroller med: sha256sum -c {SJEKKSUMMER}\n");
    for (f, innhold) in &filer {
        summer += &format!("{}  {f}\n", crate::sending::tilstand::sha256_av(innhold));
    }
    filer.push((SJEKKSUMMER.into(), summer.into_bytes()));
    Ok(Pakke { filer, versjon, merknader })
}

/// Hvor pakken skal.
pub enum Maal<'a> {
    Mappe(&'a Path),
    Zip(&'a Path),
}

/// Standardmappa for pakken: `regnskapsforer-<år>` i regnskapsmappa.
pub fn standardmappe(rot: &Path, aar: i32) -> PathBuf {
    rot.join(format!("regnskapsforer-{aar}"))
}

/// Lager pakken og skriver den til en mappe eller en zip-fil. En mappe eller fil som finnes
/// fra før, skrives bare over når den selv er en pakke fra Ekorn. Pakken skrives aldri inn i
/// en årsmappe. Grunnlaget for pakken lagres i `<år>/regnskapsforer-pakker/` (ikke for et
/// låst år), så Ekorn senere kan si hvilke filer som er endret.
pub fn skriv_pakke(rot: &Path, aar: i32, maal: Maal, i_dag: &str, med_fnr: bool) -> Result<Kontroll, String> {
    let sti = match &maal {
        Maal::Mappe(m) | Maal::Zip(m) => m.to_path_buf(),
    };
    let absolutt = if sti.is_absolute() { sti.clone() } else { std::env::current_dir().map(|d| d.join(&sti)).unwrap_or(sti.clone()) };
    let forelder = absolutt.parent().and_then(|p| p.canonicalize().ok());
    let aarsmapper: Vec<PathBuf> = laas::aarsmapper(rot).iter().filter_map(|a| rot.join(a.to_string()).canonicalize().ok()).collect();
    let i_aarsmappe = |p: &Path| aarsmapper.iter().any(|a| p.starts_with(a));
    if forelder.as_deref().is_some_and(i_aarsmappe) || absolutt.canonicalize().ok().as_deref().is_some_and(i_aarsmappe) {
        return Err(tr!("{sti} er inne i en årsmappe. Pakken legges utenfor årsmappene, for eksempel i {forslag}. Ingenting er skrevet.", sti = sti.display(), forslag = standardmappe(rot, aar).display()));
    }
    trygt::uten_lenker(rot, &absolutt).map_err(|e| tr!("{e} Ingenting er skrevet.", e))?;
    let pakke = bygg_pakke(rot, aar, i_dag, med_fnr)?;
    let vist = sti.display().to_string();
    match maal {
        Maal::Mappe(m) => {
            if m.exists() {
                if !m.is_dir() {
                    return Err(tr!("{sti} finnes fra før og er ikke en mappe. Velg et annet sted. Ingenting er skrevet.", sti = vist));
                }
                let tom = std::fs::read_dir(m).map(|mut d| d.next().is_none()).unwrap_or(false);
                if !tom && !m.join(MERKE).is_file() {
                    return Err(tr!("{sti} finnes fra før og er ikke en pakke fra Ekorn. Ekorn skriver ikke over den: velg en annen mappe. Ingenting er skrevet.", sti = vist));
                }
                if !tom {
                    std::fs::remove_dir_all(m).map_err(|e| tr!("Kunne ikke slette {fil}: {e}", fil = vist.clone(), e))?;
                }
            }
            // Pakken har bilagene og alle transaksjonene, og kan ha fødselsnummer: bare eieren
            // kan lese den.
            if !m.exists() {
                crate::privat::ny_mappe(m)?;
            }
            for (f, innhold) in &pakke.filer {
                crate::privat::skriv(&m.join(f), innhold, false)?;
            }
            crate::privat::skriv(&m.join(MERKE), "Ekorn: pakke til regnskapsføreren. Mappa skrives over neste gang pakken lages.\n".as_bytes(), false)?;
        }
        Maal::Zip(z) => {
            if z.is_dir() {
                return Err(tr!("{sti} er en mappe. Oppgi et filnavn, for eksempel regnskapsforer-{aar}.zip. Ingenting er skrevet.", sti = vist, aar));
            }
            if z.exists() && !std::fs::read(z).is_ok_and(|b| b.ends_with(ZIPMERKE)) {
                return Err(tr!("{sti} finnes fra før og er ikke en pakke fra Ekorn. Ekorn skriver ikke over den: velg et annet filnavn. Ingenting er skrevet.", sti = vist));
            }
            let mappenavn = format!("regnskapsforer-{aar}");
            let filer: Vec<(String, &[u8])> = pakke.filer.iter().map(|(f, b)| (format!("{mappenavn}/{f}"), b.as_slice())).collect();
            trygt::skriv_privat(rot, &absolutt, &zip(&filer)?).map_err(|e| tr!("Kunne ikke skrive {fil}: {e}", fil = vist.clone(), e))?;
        }
    }
    let mut skrevet = vec![sti.clone()];
    if !laas::er_laast(rot, aar) {
        let logg = rot.join(aar.to_string()).join(PAKKER);
        let indeks = pakke.filer.iter().find(|(f, _)| f == GRUNNLAGSINDEKS).map(|(_, b)| b.clone()).unwrap_or_default();
        let fil = logg.join(format!("{}.sha256", pakke.versjon));
        trygt::lag_mappe(rot, &logg).and_then(|_| trygt::skriv(rot, &fil, indeks)).map_err(|e| tr!("Kunne ikke skrive {fil}: {e}", fil = format!("{aar}/{PAKKER}"), e))?;
        skrevet.push(fil);
    }
    let antall = pakke.filer.len();
    let mut linjer = vec![tr!("Pakken til regnskapsføreren er skrevet til {sti} ({antall} filer).", sti = vist, antall)];
    linjer.extend(pakke.merknader.iter().map(|m| tr!("Merk: {m}", m)));
    linjer.push(tr!("Versjon: {versjon}", versjon = pakke.versjon));
    linjer.push(tr!("Send pakken til regnskapsføreren på en sikker måte. README.md i pakken forklarer hva den inneholder, og hvordan regnskapsføreren svarer i regnskapsforer.yaml."));
    linjer.push(tr!("Når svaret kommer, legg det inn (ekorn regnskapsforer {aar} --legg-inn <fil>).", aar));
    Ok(Kontroll { linjer, avvik: Vec::new(), filer: skrevet })
}

// --- Zip -------------------------------------------------------------------------------

/// En zip-fil med filene, komprimert med deflate, med fast tidspunkt så samme innhold gir
/// samme fil. Kommentaren til slutt viser at fila er en pakke fra Ekorn.
pub fn zip(filer: &[(String, &[u8])]) -> Result<Vec<u8>, String> {
    use std::io::Write;
    let mut ut: Vec<u8> = Vec::new();
    let mut sentral: Vec<u8> = Vec::new();
    let (tid, dato): (u16, u16) = (0, (1 << 5) | 1); // 1980-01-01 00:00
    for (navn, data) in filer {
        let mut crc = flate2::Crc::new();
        crc.update(data);
        let mut enc = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
        enc.write_all(data).map_err(|e| e.to_string())?;
        let komprimert = enc.finish().map_err(|e| e.to_string())?;
        let (metode, kropp): (u16, &[u8]) = if komprimert.len() < data.len() { (8, &komprimert) } else { (0, data) };
        if data.len() > u32::MAX as usize || ut.len() > u32::MAX as usize {
            return Err(tr!("Pakken er for stor til en zip-fil. Lag den som en mappe med --til <mappe>."));
        }
        let start = ut.len() as u32;
        let navn = navn.as_bytes();
        let felles = |v: &mut Vec<u8>| {
            v.extend(20u16.to_le_bytes()); // versjon som trengs
            v.extend((1u16 << 11).to_le_bytes()); // filnavn i UTF-8
            v.extend(metode.to_le_bytes());
            v.extend(tid.to_le_bytes());
            v.extend(dato.to_le_bytes());
            v.extend(crc.sum().to_le_bytes());
            v.extend((kropp.len() as u32).to_le_bytes());
            v.extend((data.len() as u32).to_le_bytes());
            v.extend((navn.len() as u16).to_le_bytes());
            v.extend(0u16.to_le_bytes()); // ekstrafelt
        };
        ut.extend(0x04034b50u32.to_le_bytes());
        felles(&mut ut);
        ut.extend(navn);
        ut.extend(kropp);
        sentral.extend(0x02014b50u32.to_le_bytes());
        sentral.extend(((3u16 << 8) | 20).to_le_bytes()); // laget på Unix
        felles(&mut sentral);
        sentral.extend(0u16.to_le_bytes()); // kommentar
        sentral.extend(0u16.to_le_bytes()); // disk
        sentral.extend(0u16.to_le_bytes()); // interne attributter
        sentral.extend((0o100644u32 << 16).to_le_bytes()); // vanlig fil, rw-r--r--
        sentral.extend(start.to_le_bytes());
        sentral.extend(navn);
    }
    let (start, lengde) = (ut.len() as u32, sentral.len() as u32);
    ut.extend(sentral);
    ut.extend(0x06054b50u32.to_le_bytes());
    ut.extend([0u8; 4]);
    ut.extend((filer.len() as u16).to_le_bytes());
    ut.extend((filer.len() as u16).to_le_bytes());
    ut.extend(lengde.to_le_bytes());
    ut.extend(start.to_le_bytes());
    ut.extend((ZIPMERKE.len() as u16).to_le_bytes());
    ut.extend(ZIPMERKE);
    Ok(ut)
}

#[cfg(test)]
mod tester {
    use super::*;

    #[test]
    fn beloep_i_csv_har_desimalkomma_uten_tusenskille() {
        assert_eq!(csv_belop(12_345_678), "123456,78");
        assert_eq!(csv_belop(-5), "-0,05");
        assert_eq!(csv_felt("a;b"), "\"a;b\"");
        // Tekst fra banken kan ikke bli en formel i Excel, men beløpene er fortsatt tall.
        assert_eq!(csv_felt("=HYPERLINK(\"x\")"), "\"'=HYPERLINK(\"\"x\"\")\"");
        assert_eq!(csv_felt("+47 123"), "'+47 123");
        assert_eq!(csv_felt("@SUM(A1)"), "'@SUM(A1)");
        assert_eq!(csv_felt("-2+3"), "'-2+3");
        assert_eq!(csv_felt("\tx"), "'\tx");
        assert_eq!(csv_felt("-"), "'-");
        assert_eq!(csv_felt("-0,05"), "-0,05");
        assert_eq!(csv_felt("-2500"), "-2500");
        let c = csv(vec![vec!["konto".into(), "navn".into()]]);
        assert!(c.starts_with("\u{feff}".as_bytes()) && c.ends_with(b"konto;navn\r\n"));
    }

    #[test]
    fn status_leses_med_og_uten_norske_bokstaver() {
        for (t, s) in [("ok", Status::Ok), ("endre", Status::Endre), ("mangler_dokument", Status::ManglerDokument), ("mangler dokument", Status::ManglerDokument), ("spørsmål", Status::Spoersmaal), ("sporsmal", Status::Spoersmaal)] {
            assert_eq!(Status::fra_navn(t), Some(s), "{t}");
        }
        assert_eq!(Status::fra_navn("kanskje"), None);
    }
}
