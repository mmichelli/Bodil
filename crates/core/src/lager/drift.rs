//! Å drive et lagringssted for venner (docs/lager-drift.md). Ekorn snakker med admin-API-et
//! til Garage (versjon 2, `/v2/…`), og gjør det den som driver ellers gjør for hånd: én bøtte,
//! én nøkkel og en kvote per venn, og en invitasjon vennen limer inn.
//!
//! Ekorn sletter aldri en bøtte med kopier i. Å stenge en venn tar bare nøkkelen. Det eneste
//! som slettes, er en bøtte og en nøkkel Ekorn nettopp laget, når invitasjonen feilet før den
//! ble gitt bort: da er bøtta tom.
//!
//! Admin-tokenet står aldri i `drift.yaml`, i feilmeldinger, i `Debug` eller i loggen.

use std::fs;

use serde_json::{json, Value};

use super::invitasjon::{self, Invitasjon};
use super::s3::Http;
use super::{land_tillatt, Hemmelig, Oppsett};
use crate::privat::skriv as skriv_privat;
use crate::tr;

pub const DRIFTFIL: &str = "drift.yaml";
pub const TOKENFIL: &str = "drift.hemmelig";
/// Miljøvariabelen som kan holde admin-tokenet i stedet for fila.
pub const TOKENMILJO: &str = "EKORN_DRIFT_TOKEN";
/// Alle bøttene Ekorn lager, begynner slik. Andre bøtter på tjeneren røres ikke.
pub const PREFIKS: &str = "ekorn-";
/// Kvoten når ingen er valgt: mye for et holdingselskap.
pub const KVOTE_MB: u64 = 1024;
/// Så mange filer en bøtte kan ha. En eier har én fil per år per selskap og tre til (lista,
/// signaturen og prøvefila): ti selskaper med ti år hver er 130. Uten en grense kunne en bøtte
/// fylles med tomme filer og sprenge databasen til Garage. `sett-opp.sh` har det samme tallet.
pub const MAKS_FILER: u64 = 200;

/// Lagringsstedet du driver, slik vennene ser det.
#[derive(Clone, Debug, PartialEq)]
pub struct Drift {
    /// Navnet vennene ser, for eksempel «Hos Ola».
    pub navn: String,
    /// Adressen til admin-API-et (Garage: `admin_api.api_bind_addr`, bak https).
    pub admin: String,
    /// Adressen vennene bruker (S3-API-et).
    pub s3: String,
    /// Regionen tjeneren er satt opp med (Garage: `s3_api.s3_region`).
    pub region: String,
    /// Landet maskinen står i. Bare Norge foreslås (bokff. § 7-5).
    pub land: String,
    /// Hvem som driver, og hvordan de nås.
    pub kontakt: String,
    /// Kvoten per venn, i MB.
    pub kvote_mb: u64,
}

impl Drift {
    fn yaml(&self) -> String {
        let q = |v: &str| serde_json::to_string(v).unwrap_or_default();
        format!(
            "navn: {}\nadmin: {}\ns3: {}\nregion: {}\nland: {}\nkontakt: {}\nkvote_mb: {}\n",
            q(&self.navn), q(&self.admin), q(&self.s3), q(&self.region), q(&self.land), q(&self.kontakt), self.kvote_mb
        )
    }

    fn fra_yaml(tekst: &str) -> Option<Drift> {
        let y = crate::yaml::last(tekst).ok()?.into_iter().next()?;
        let s = |n: &str| y[n].as_str().map(|v| v.trim().to_string());
        Some(Drift {
            navn: s("navn")?,
            admin: s("admin")?,
            s3: s("s3")?,
            region: s("region")?,
            land: s("land")?,
            kontakt: s("kontakt").unwrap_or_default(),
            kvote_mb: y["kvote_mb"].as_i64().and_then(|k| u64::try_from(k).ok()).filter(|k| *k > 0).unwrap_or(KVOTE_MB),
        })
    }
}

/// En venn, slik tjeneren ser bøtta.
#[derive(Clone, Debug)]
pub struct Venn {
    /// Navnet uten prefikset, slik det står i bøttenavnet.
    pub navn: String,
    pub boette: String,
    pub id: String,
    pub bytes: u64,
    pub objekter: u64,
    pub kvote: Option<u64>,
    /// Om en nøkkel har tilgang. Etter `steng` er den lukket, men bøtta står.
    pub aapen: bool,
    nokler: Vec<String>,
}

/// Bøttenavnet for en venn: `ekorn-` og navnet med små bokstaver, siffer og bindestrek
/// (æ, ø og å skrives ae, oe og aa), høyst 63 tegn som S3 krever.
pub fn boette(venn: &str) -> String {
    let mut s = String::new();
    for c in venn.trim().to_lowercase().chars() {
        match c {
            'æ' => s.push_str("ae"),
            'ø' => s.push_str("oe"),
            'å' => s.push_str("aa"),
            c if c.is_ascii_alphanumeric() => s.push(c),
            _ if !s.ends_with('-') && !s.is_empty() => s.push('-'),
            _ => {}
        }
    }
    let s = s.trim_end_matches('-');
    let s = if s.is_empty() { "venn" } else { s };
    let mut navn = format!("{PREFIKS}{s}");
    navn.truncate(63);
    navn.trim_end_matches('-').to_string()
}

// ---------------------------------------------------------------------------------------
// Oppsettet: drift.yaml og tokenet.

/// Oppsettet, hvis du har koblet til en tjener.
pub fn les(oppsett: &Oppsett) -> Result<Option<Drift>, String> {
    let fil = oppsett.mappe.join(DRIFTFIL);
    if !fil.exists() {
        return Ok(None);
    }
    let t = fs::read_to_string(&fil).map_err(|e| tr!("Kunne ikke lese {fil}: {e}", fil = fil.display(), e))?;
    Drift::fra_yaml(&t).map(Some).ok_or_else(|| tr!("{fil} kan ikke leses som YAML. Rett fila, eller flytt den bort og koble til på nytt.", fil = fil.display()))
}

fn token(oppsett: &Oppsett) -> Result<Hemmelig, String> {
    if let Ok(v) = std::env::var(TOKENMILJO) {
        if !v.trim().is_empty() {
            return Ok(Hemmelig::ny(v.trim()));
        }
    }
    let fil = oppsett.mappe.join(TOKENFIL);
    #[cfg(unix)]
    if let Ok(m) = fs::metadata(&fil) {
        use std::os::unix::fs::PermissionsExt;
        if m.permissions().mode() & 0o077 != 0 {
            return Err(tr!("{fil} kan leses av andre enn deg. Ekorn bruker den ikke før den er rettet: chmod 600 {fil}", fil = fil.display()));
        }
    }
    let t = fs::read_to_string(&fil).map_err(|_| tr!("Fant ikke admin-tokenet. Koble til tjeneren på nytt."))?;
    t.lines().map(str::trim).find(|l| !l.is_empty() && !l.starts_with('#')).map(Hemmelig::ny).ok_or_else(|| tr!("Fant ikke admin-tokenet. Koble til tjeneren på nytt."))
}

fn hent(oppsett: &Oppsett) -> Result<(Drift, Hemmelig), String> {
    let d = les(oppsett)?.ok_or_else(|| tr!("Du driver ikke et lagringssted ennå. Koble til tjeneren først."))?;
    Ok((d, token(oppsett)?))
}

// ---------------------------------------------------------------------------------------
// Admin-API-et.

struct Garage<'a> {
    http: &'a dyn Http,
    admin: String,
    token: &'a Hemmelig,
}

impl Garage<'_> {
    /// Ett kall. `steg` er det eieren ser hvis det feiler.
    fn kall(&self, metode: &str, sti: &str, kropp: Option<Value>, steg: &str) -> Result<Value, (Option<u16>, String)> {
        let url = format!("{}/v2/{sti}", self.admin.trim_end_matches('/'));
        let mut hoder = vec![("authorization".to_string(), format!("Bearer {}", self.token.avslor()))];
        let data = kropp.map(|k| k.to_string().into_bytes()).unwrap_or_default();
        if !data.is_empty() {
            hoder.push(("content-type".into(), "application/json".into()));
        }
        let svar = self.http.send(metode, &url, &hoder, &data).map_err(|e| {
            super::noter_detalj(format!("drift {steg}: {e}"));
            (None, tr!("Fikk ikke kontakt med tjeneren på {adresse} under {steg}. Er adressen rett, og er tjeneren oppe?", adresse = self.admin, steg))
        })?;
        let v: Value = serde_json::from_slice(&svar.kropp).unwrap_or(Value::Null);
        match svar.status {
            200..=299 => Ok(v),
            401 | 403 => Err((Some(svar.status), tr!("Tjeneren godtar ikke admin-tokenet (HTTP {status}). Sjekk admin_token i oppsettet til tjeneren, og koble til på nytt.", status = svar.status))),
            status => {
                // Garage sier hva som er galt i «message». Den har aldri tokenet i seg.
                let hva = v["message"].as_str().or(v["code"].as_str()).unwrap_or("");
                let hva = crate::paa_en_linje(hva, 200);
                Err((Some(status), tr!("Tjeneren svarte HTTP {status} under {steg}: {hva}", status, steg, hva)))
            }
        }
    }
}

fn garage<'a>(http: &'a dyn Http, d: &Drift, token: &'a Hemmelig) -> Garage<'a> {
    Garage { http, admin: d.admin.clone(), token }
}

fn sjekk_adresse(adresse: &str, hva: &str) -> Result<(), String> {
    let lokal = ["http://localhost", "http://127.0.0.1", "http://[::1]"].iter().any(|p| adresse.starts_with(p));
    if adresse.starts_with("https://") || lokal {
        Ok(())
    } else {
        Err(tr!("{hva} må begynne med https://. Bare en adresse på samme maskin kan bruke http://, til testing. Ingenting er lagret.", hva))
    }
}

/// Sjekker oppsettet og at tjeneren svarer med tokenet, og lagrer så begge. Tokenet legges i
/// en fil bare du kan lese.
pub fn koble_til(oppsett: &Oppsett, d: &Drift, token: &Hemmelig, http: &dyn Http) -> Result<Vec<String>, String> {
    if d.navn.trim().is_empty() {
        return Err(tr!("Gi lagringsstedet et navn vennene kjenner igjen, for eksempel «Hos Ola». Ingenting er lagret."));
    }
    sjekk_adresse(&d.admin, &tr!("Admin-adressen"))?;
    sjekk_adresse(&d.s3, &tr!("S3-adressen"))?;
    if d.region.trim().is_empty() {
        return Err(tr!("Oppgi regionen tjeneren er satt opp med (s3_region i oppsettet, ofte garage). Ingenting er lagret."));
    }
    if !land_tillatt(&d.land)? {
        return Err(tr!("Et lagringssted for venner bør stå i Norge. Da slipper vennene å skrive til skattekontoret om hvor kopien ligger (bokføringsforskriften § 7-5). Ingenting er lagret."));
    }
    let g = garage(http, d, token);
    let helse = g.kall("GET", "GetClusterHealth", None, &tr!("helsesjekken")).map_err(|(_, e)| format!("{e} {}", tr!("Ingenting er lagret.")))?;
    let status = helse["status"].as_str().unwrap_or("");
    if status == "unavailable" {
        return Err(tr!("Tjeneren svarer, men klyngen er ikke klar (status unavailable). Er lagringen tildelt noder (garage layout)? Ingenting er lagret."));
    }
    let yaml = d.yaml();
    let hode = tr!("# Lagringsstedet du driver for venner (docs/lager-drift.md). Admin-tokenet ligger i drift.hemmelig, ikke her.");
    skriv_privat(&oppsett.mappe.join(DRIFTFIL), format!("{hode}\n{yaml}").as_bytes(), false)?;
    skriv_privat(&oppsett.mappe.join(TOKENFIL), format!("{}\n", token.avslor()).as_bytes(), false)?;
    let mut ut = vec![tr!("Koblet til «{navn}» på {adresse}. Tjeneren svarer ({status}).", navn = d.navn, adresse = d.admin, status)];
    if status == "degraded" {
        ut.push(tr!("Klyngen er svekket: en node svarer ikke. Vennene kan bruke lagringsstedet, men se på det snart."));
    }
    ut.push(tr!("Neste steg: inviter en venn."));
    Ok(ut)
}

/// Kopien av tjenerens tilstand for en bøtte.
fn venn_fra(info: &Value) -> Option<Venn> {
    let boette = info["globalAliases"].as_array()?.iter().filter_map(Value::as_str).find(|a| a.starts_with(PREFIKS))?.to_string();
    let nokler: Vec<String> = info["keys"].as_array().map(|k| k.iter().filter(|n| n["permissions"]["write"] == true || n["permissions"]["read"] == true).filter_map(|n| n["accessKeyId"].as_str().map(String::from)).collect()).unwrap_or_default();
    Some(Venn {
        navn: boette[PREFIKS.len()..].to_string(),
        id: info["id"].as_str()?.to_string(),
        bytes: info["bytes"].as_u64().unwrap_or(0),
        objekter: info["objects"].as_u64().unwrap_or(0),
        kvote: info["quotas"]["maxSize"].as_u64(),
        aapen: !nokler.is_empty(),
        nokler,
        boette,
    })
}

fn finn(g: &Garage, venn: &str) -> Result<Option<Venn>, String> {
    let alias = if venn.starts_with(PREFIKS) { venn.to_string() } else { boette(venn) };
    match g.kall("GET", &format!("GetBucketInfo?globalAlias={alias}"), None, &tr!("oppslaget")) {
        Ok(v) => Ok(venn_fra(&v)),
        Err((Some(404), _)) => Ok(None),
        Err((_, e)) => Err(e),
    }
}

fn ukjent(venn: &str) -> String {
    tr!("Fant ingen venn som heter «{venn}» på tjeneren. Navnet står i lista over vennene.", venn)
}

/// Lager en nøkkel med lese- og skrivetilgang til bøtta, og gir invitasjonen.
fn ny_nokkel(g: &Garage, d: &Drift, v_boette: &str, id: &str) -> Result<(String, String), String> {
    let n = g.kall("POST", "CreateKey", Some(json!({"name": v_boette})), &tr!("nøkkelen")).map_err(|(_, e)| e)?;
    let (Some(nid), Some(hemmelig)) = (n["accessKeyId"].as_str(), n["secretAccessKey"].as_str()) else {
        return Err(tr!("Tjeneren laget nøkkelen, men ga den ikke tilbake."));
    };
    let nid = nid.to_string();
    let tilgang = json!({"bucketId": id, "accessKeyId": nid, "permissions": {"read": true, "write": true, "owner": false}});
    if let Err((_, e)) = g.kall("POST", "AllowBucketKey", Some(tilgang), &tr!("tilgangen")) {
        let _ = g.kall("POST", &format!("DeleteKey?id={nid}"), None, &tr!("oppryddingen"));
        return Err(e);
    }
    let kode = invitasjon::lag(&Invitasjon { navn: d.navn.clone(), endpoint: d.s3.clone(), bucket: v_boette.to_string(), region: d.region.clone(), nokkel_id: nid.clone(), hemmelig: Hemmelig::ny(hemmelig), land: d.land.to_uppercase(), drift: d.kontakt.clone() });
    Ok((nid, kode))
}

/// Inviterer en venn: egen bøtte, egen nøkkel og kvote. Gir koden. Den er et passord: vis den
/// én gang, og skriv den aldri til en fil eller logg.
pub fn inviter(oppsett: &Oppsett, venn: &str, http: &dyn Http) -> Result<String, String> {
    let (d, token) = hent(oppsett)?;
    let g = garage(http, &d, &token);
    let alias = boette(venn);
    if finn(&g, &alias)?.is_some() {
        return Err(tr!("Det finnes alt en bøtte {alias} for denne vennen. Har vennen mistet koden, lag en ny kode. Ingenting er endret.", alias));
    }
    let ingen = tr!("Ingen invitasjon er laget, og det som ble laget underveis er tatt bort.");
    let b = g.kall("POST", "CreateBucket", Some(json!({"globalAlias": alias})), &tr!("bøtta")).map_err(|(_, e)| format!("{e} {}", tr!("Ingen invitasjon er laget.")))?;
    let id = b["id"].as_str().unwrap_or_default().to_string();
    let rydd = |nokkel: Option<&str>| {
        if let Some(n) = nokkel {
            let _ = g.kall("POST", &format!("DeleteKey?id={n}"), None, &tr!("oppryddingen"));
        }
        // Bøtta er laget nå og er tom: ingen har fått koden.
        let _ = g.kall("POST", &format!("DeleteBucket?id={id}"), None, &tr!("oppryddingen"));
    };
    let (nid, kode) = match ny_nokkel(&g, &d, &alias, &id) {
        Ok(x) => x,
        Err(e) => {
            rydd(None);
            return Err(format!("{e} {ingen}"));
        }
    };
    let kvote = json!({"quotas": {"maxSize": d.kvote_mb * 1024 * 1024, "maxObjects": MAKS_FILER}});
    if let Err((_, e)) = g.kall("POST", &format!("UpdateBucket?id={id}"), Some(kvote), &tr!("kvoten")) {
        rydd(Some(&nid));
        return Err(format!("{e} {ingen}"));
    }
    Ok(kode)
}

/// Alle vennene på tjeneren: bøttene som begynner med `ekorn-`.
pub fn venner(oppsett: &Oppsett, http: &dyn Http) -> Result<Vec<Venn>, String> {
    let (d, token) = hent(oppsett)?;
    let g = garage(http, &d, &token);
    let liste = g.kall("GET", "ListBuckets", None, &tr!("lista over bøttene")).map_err(|(_, e)| e)?;
    let mut ut = Vec::new();
    for b in liste.as_array().into_iter().flatten() {
        let ekorn = b["globalAliases"].as_array().is_some_and(|a| a.iter().any(|x| x.as_str().is_some_and(|s| s.starts_with(PREFIKS))));
        if !ekorn {
            continue;
        }
        let id = b["id"].as_str().unwrap_or_default();
        let info = g.kall("GET", &format!("GetBucketInfo?id={id}"), None, &tr!("oppslaget")).map_err(|(_, e)| e)?;
        ut.extend(venn_fra(&info));
    }
    ut.sort_by(|a, b| a.navn.cmp(&b.navn));
    Ok(ut)
}

/// Hvor mange bøtter Ekorn har laget på tjeneren. Ett kall, uten oppslag per bøtte.
pub fn antall(oppsett: &Oppsett, http: &dyn Http) -> Result<usize, String> {
    let (d, token) = hent(oppsett)?;
    let liste = garage(http, &d, &token).kall("GET", "ListBuckets", None, &tr!("lista over bøttene")).map_err(|(_, e)| e)?;
    Ok(liste.as_array().into_iter().flatten().filter(|b| b["globalAliases"].as_array().is_some_and(|a| a.iter().any(|x| x.as_str().is_some_and(|s| s.starts_with(PREFIKS))))).count())
}

/// Størrelse i MB eller GB, avrundet.
pub fn storrelse(bytes: u64) -> String {
    let mb = bytes as f64 / (1024.0 * 1024.0);
    if mb >= 1024.0 {
        format!("{} GB", (mb / 1024.0 * 10.0).round() / 10.0)
    } else if mb >= 1.0 {
        format!("{} MB", mb.round())
    } else {
        format!("{} kB", (bytes as f64 / 1024.0).ceil())
    }
}

/// Én linje om en venn, under navnet i lista.
pub fn vennelinje(v: &Venn) -> String {
    let brukt = storrelse(v.bytes);
    let linje = match v.kvote {
        Some(k) => tr!("{brukt} av {kvote}, {n} filer", brukt, kvote = storrelse(k), n = v.objekter),
        None => tr!("{brukt}, {n} filer, ingen kvote", brukt, n = v.objekter),
    };
    if v.aapen {
        linje
    } else {
        format!("{linje}. {}", tr!("Stengt: bøtta står, men ingen nøkkel har tilgang."))
    }
}

/// Ny kode til en venn som har mistet den, eller når den kan ha kommet på avveie: en ny
/// nøkkel, og de gamle tas bort så den gamle koden slutter å virke. Bøtta og kopiene står.
pub fn ny_kode(oppsett: &Oppsett, venn: &str, http: &dyn Http) -> Result<String, String> {
    let (d, token) = hent(oppsett)?;
    let g = garage(http, &d, &token);
    let v = finn(&g, venn)?.ok_or_else(|| ukjent(venn))?;
    let (_, kode) = ny_nokkel(&g, &d, &v.boette, &v.id)?;
    for gammel in &v.nokler {
        g.kall("POST", &format!("DeleteKey?id={gammel}"), None, &tr!("den gamle nøkkelen")).map_err(|(_, e)| tr!("Den nye koden er laget, men den gamle nøkkelen kunne ikke tas bort: {e} Prøv igjen før du gir vennen den nye koden.", e))?;
    }
    Ok(kode)
}

/// Stenger en venn ute: nøkkelen tas bort. Bøtta med kopiene står til vennen sier de ligger
/// andre steder, og tidligst fem år etter siste regnskapsår i den. Den sletter du selv.
pub fn steng(oppsett: &Oppsett, venn: &str, http: &dyn Http) -> Result<Vec<String>, String> {
    let (d, token) = hent(oppsett)?;
    let g = garage(http, &d, &token);
    let v = finn(&g, venn)?.ok_or_else(|| ukjent(venn))?;
    for n in &v.nokler {
        g.kall("POST", &format!("DeleteKey?id={n}"), None, &tr!("nøkkelen")).map_err(|(_, e)| e)?;
    }
    Ok(vec![
        tr!("{navn} er stengt ute: koden virker ikke lenger.", navn = v.navn),
        tr!("Bøtta {boette} med kopiene står. Slett den først når vennen sier at kopiene ligger andre steder, og tidligst fem år etter siste regnskapsår i den. Ekorn sletter den ikke.", boette = v.boette),
    ])
}

/// Helsa til tjeneren, i én linje. Kontakter tjeneren.
pub fn helse(oppsett: &Oppsett, http: &dyn Http) -> Result<String, String> {
    let (d, token) = hent(oppsett)?;
    let v = garage(http, &d, &token).kall("GET", "GetClusterHealth", None, &tr!("helsesjekken")).map_err(|(_, e)| e)?;
    let (oppe, alle) = (v["storageNodesUp"].as_u64().unwrap_or(0), v["storageNodes"].as_u64().unwrap_or(0));
    Ok(match v["status"].as_str().unwrap_or("") {
        "healthy" => tr!("Tjeneren er frisk: {oppe} av {alle} lagringsnoder svarer.", oppe, alle),
        "degraded" => tr!("Tjeneren er svekket: {oppe} av {alle} lagringsnoder svarer. Vennene kan bruke den, men se på det snart.", oppe, alle),
        _ => tr!("Tjeneren svarer, men lagringen er ikke tilgjengelig: {oppe} av {alle} lagringsnoder svarer.", oppe, alle),
    })
}
