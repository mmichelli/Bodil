//! Oppbevaringen av regnskapet (docs/lager-plan.md, tla/Lager.tla): krypterte kopier av hvert
//! låst år i flere lagre, en liste over dem signert med eierens nøkkel, årskontrollen som
//! henter, låser opp og sjekker hver kopi og kopierer på nytt der noe mangler, og
//! fortegnelsen bokføringsforskriften § 7-2 krever.
//!
//! Lagrene står i `lager.yaml` i eierens konfigurasjonsmappe (`EKORN_LAGER`, ellers
//! `~/.config/ekorn`), aldri i regnskapsmappa. Hemmelige nøkler til S3-lagring står i en
//! egen fil med rettighetene 0600 i samme mappe, eller i miljøet, og vises aldri.
//!
//! Reglene fra modellsjekken:
//! - Minst tre lagre. Med færre virker sikringen, men Ekorn sier tydelig fra.
//! - Årskontrollen kopierer på nytt der en kopi mangler, og erstatter en endret kopi.
//! - Ingenting slettes før fem år etter regnskapsårets slutt (bokfl. § 13).
//! - «Sikret» vises bare når Ekorn så to hele kopier ved siste kontroll, og ingen av dem har
//!   sviktet siden (`SikretErSant`).

pub mod drift;
pub mod invitasjon;
pub mod paamelding;
pub mod s3;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use chrono::NaiveDate;
use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use serde_json::{json, Value};
use yaml_rust2::{Yaml, YamlLoader};

use crate::laas::{er_laast, sha256, sti_i_aar, LAASFIL};
use crate::{mottakere, privat, sikre, tr};

pub use s3::Hemmelig;

pub const KONFIGFIL: &str = "lager.yaml";
const SIGNERINGSFIL: &str = "lager-signering.txt";
const SIKRING: &str = "sikring";
const LISTE: &str = "lager.json";
const KONTROLL: &str = "kontroll.json";
pub const FORTEGNELSE: &str = "fortegnelse.md";
/// Antall lagre modellsjekken viser at trengs (tla/Lager.tla).
pub const MINST: usize = 3;
/// År etter regnskapsårets slutt regnskapet skal oppbevares (bokfl. § 13 annet ledd).
pub const OPPBEVARING: i32 = 5;

// ---------------------------------------------------------------------------------------
// Oppsettet: hvor konfigurasjonen og nøklene ligger.

/// Hvor Ekorn leter etter lagrene og nøklene. Settes fra miljøet i appene, og fritt i testene.
#[derive(Clone, Debug)]
pub struct Oppsett {
    /// Konfigurasjonsmappa: `lager.yaml`, signeringsnøkkelen og S3-nøklene.
    pub mappe: PathBuf,
    /// Eierens age-nøkkel (fra `ekorn ny-nokkel`).
    pub nokkel: PathBuf,
}

impl Oppsett {
    /// `EKORN_LAGER` for mappa, ellers `~/.config/ekorn`. Nøkkelen er den `ekorn sikre` bruker.
    /// Uten hjemmemappe er det en feil: nøklene skal ikke havne i en mappe relativt til der
    /// programmet startes.
    pub fn fra_miljo() -> Result<Self, String> {
        let mappe = match std::env::var_os("EKORN_LAGER") {
            Some(m) => PathBuf::from(m),
            None => privat::konfigmappe()?,
        };
        Ok(Oppsett { mappe, nokkel: sikre::nokkelsti()? })
    }

    pub fn konfigfil(&self) -> PathBuf {
        self.mappe.join(KONFIGFIL)
    }

    /// Konfigurasjonen og nøklene skal aldri ligge i regnskapsmappa: den kan ligge i git,
    /// og den er originalen kopiene skal være adskilt fra.
    pub fn sjekk(&self, rot: &Path) -> Result<(), String> {
        let rot = rot.canonicalize().unwrap_or_else(|_| rot.to_path_buf());
        // Mappa finnes kanskje ikke ennå: den nærmeste som finnes, og resten av stien.
        let (mut m, mut rest) = (self.mappe.clone(), Vec::new());
        while !m.exists() {
            match (m.file_name().map(|n| n.to_os_string()), m.parent()) {
                (Some(n), Some(p)) => {
                    rest.push(n);
                    m = p.to_path_buf();
                }
                _ => break,
            }
        }
        let mut m = m.canonicalize().unwrap_or(m);
        rest.iter().rev().for_each(|n| m.push(n));
        if m.starts_with(&rot) {
            let fil = self.mappe.display();
            // EKORN_LAGER er bare til testing. Uten den er det regnskapsmappa som ligger feil.
            return Err(if std::env::var_os("EKORN_LAGER").is_some() {
                tr!("Konfigurasjonsmappa {fil} ligger i regnskapsmappa, og der kan nøklene havne ved siden av regnskapet og i git. EKORN_LAGER er bare til testing: fjern den, så bruker Ekorn ~/.config/ekorn. Ingenting er endret.", fil)
            } else {
                tr!("Konfigurasjonsmappa {fil} ligger i regnskapsmappa, og der kan nøklene havne ved siden av regnskapet og i git. Legg regnskapet i en egen mappe, for eksempel ~/regnskap, ikke i hjemmemappa. Ingenting er endret.", fil)
            });
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------------------
// Detaljene til loggen.

/// Feilen klienten ga når et lagringssted ikke svarte, ordrett. Den vises ikke (eieren ser
/// «Ekorn fikk ikke kontakt med …»), men føres i loggen av den som kjørte handlingen.
static DETALJER: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

pub(crate) fn noter_detalj(d: String) {
    let mut v = DETALJER.lock().unwrap_or_else(|e| e.into_inner());
    if v.len() >= 50 {
        v.remove(0);
    }
    v.push(d);
}

/// Detaljene siden sist, til loggen. Tømmer lista.
pub fn ta_detaljer() -> Vec<String> {
    std::mem::take(&mut *DETALJER.lock().unwrap_or_else(|e| e.into_inner()))
}

/// Setter sammen to deler til én tekst, uten å gi punktum to ganger.
fn med_punktum(s: &str) -> String {
    let s = s.trim_end();
    if s.ends_with(['.', '?', ':', '!']) { s.to_string() } else { format!("{s}.") }
}

// ---------------------------------------------------------------------------------------
// Lagrene.

/// Hva slags lager det er.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Slag {
    /// En mappe: USB-disk, NAS, eller en mappe Jottacloud eller Syncthing speiler.
    Mappe { sti: PathBuf },
    /// S3-lagring. Den hemmelige nøkkelen står ikke her.
    S3 { endpoint: String, bucket: String, region: String, nokkel_id: String },
}

/// Et lager, slik det står i `lager.yaml`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plass {
    pub navn: String,
    pub slag: Slag,
    /// Landkode (ISO 3166), for eksempel NO.
    pub land: String,
    /// Den som driver lageret, når det er en venn eller en vi kjenner (fra en invitasjon).
    pub drift: String,
}

impl Plass {
    /// Hvor lageret er, slik folk kjenner det igjen.
    pub fn hvor(&self) -> String {
        match &self.slag {
            Slag::Mappe { sti } => sti.display().to_string(),
            Slag::S3 { endpoint, bucket, .. } => format!("{endpoint} ({bucket})"),
        }
    }

    pub fn slagnavn(&self) -> String {
        match self.slag {
            Slag::Mappe { .. } => tr!("mappe"),
            Slag::S3 { .. } => tr!("S3-lagring"),
        }
    }
}

/// Det som står i `lager.yaml`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Konfig {
    pub plasser: Vec<Plass>,
    /// Landet originalen (regnskapsmappa) ligger i. NO når ingenting er oppgitt.
    pub original_land: String,
    /// Navnet på Ekorns eget lagringssted, når eieren bruker det. Det tar sin egen
    /// sikkerhetskopi av tjeneren, og teller derfor som alle lagringsstedene som trengs.
    pub standard: Option<String>,
}

fn yaml_tekst(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

impl Konfig {
    pub fn les(oppsett: &Oppsett) -> Result<Konfig, String> {
        let fil = oppsett.konfigfil();
        let Ok(tekst) = fs::read_to_string(&fil) else {
            return Ok(Konfig { plasser: Vec::new(), original_land: "NO".into(), standard: None });
        };
        let y = YamlLoader::load_from_str(&tekst).ok().and_then(|d| d.into_iter().next()).ok_or_else(|| tr!("{fil} kan ikke leses som YAML. Rett fila, eller flytt den bort og legg til lagringsstedene på nytt.", fil = fil.display()))?;
        let felt = |p: &Yaml, n: &str| p[n].as_str().map(str::to_string).unwrap_or_default();
        let mut plasser = Vec::new();
        for p in y["lagre"].as_vec().cloned().unwrap_or_default() {
            let slag = match felt(&p, "slag").as_str() {
                "mappe" => Slag::Mappe { sti: PathBuf::from(felt(&p, "sti")) },
                "s3" => Slag::S3 { endpoint: felt(&p, "endpoint"), bucket: felt(&p, "bucket"), region: felt(&p, "region"), nokkel_id: felt(&p, "nokkel_id") },
                annet => return Err(tr!("{fil}: «{slag}» er ikke et slag lagringssted Ekorn kjenner. Bruk mappe eller s3.", fil = fil.display(), slag = annet)),
            };
            plasser.push(Plass { navn: felt(&p, "navn"), slag, land: felt(&p, "land").to_uppercase(), drift: felt(&p, "drift") });
        }
        let original_land = y["original_land"].as_str().unwrap_or("NO").to_uppercase();
        let standard = y["standard"].as_str().map(str::to_string).filter(|n| plasser.iter().any(|p| &p.navn == n));
        Ok(Konfig { plasser, original_land, standard })
    }

    /// Hvor mye et lagringssted teller mot minstekravet: Ekorns eget, som tar sin egen
    /// sikkerhetskopi, teller som alle tre. Alle andre teller som ett.
    pub fn vekt(&self, navn: &str) -> usize {
        if self.standard.as_deref() == Some(navn) && self.plasser.iter().any(|p| p.navn == navn) { MINST } else { 1 }
    }

    /// Lagringsstedene, talt mot minstekravet.
    pub fn teller(&self) -> usize {
        self.plasser.iter().map(|p| self.vekt(&p.navn)).sum()
    }

    pub fn lagre(&self, oppsett: &Oppsett) -> Result<(), String> {
        let mut ut = String::from("# Ekorns lagre (docs/lagring.md). Skrevet av Ekorn: endre med ekorn lager.\n# Ingen hemmeligheter her. Nøkkelen til en S3-lagring står i s3-<navn>.hemmelig.\n");
        ut += &format!("original_land: {}\n", yaml_tekst(&self.original_land));
        if let Some(n) = self.standard.as_ref().filter(|n| self.plasser.iter().any(|p| &p.navn == *n)) {
            ut += &format!("standard: {}\n", yaml_tekst(n));
        }
        ut += "lagre:\n";
        for p in &self.plasser {
            ut += &format!("  - navn: {}\n", yaml_tekst(&p.navn));
            match &p.slag {
                Slag::Mappe { sti } => ut += &format!("    slag: \"mappe\"\n    sti: {}\n", yaml_tekst(&sti.to_string_lossy())),
                Slag::S3 { endpoint, bucket, region, nokkel_id } => {
                    ut += &format!("    slag: \"s3\"\n    endpoint: {}\n    bucket: {}\n    region: {}\n    nokkel_id: {}\n", yaml_tekst(endpoint), yaml_tekst(bucket), yaml_tekst(region), yaml_tekst(nokkel_id))
                }
            }
            ut += &format!("    land: {}\n", yaml_tekst(&p.land));
            if !p.drift.is_empty() {
                ut += &format!("    drift: {}\n", yaml_tekst(&p.drift));
            }
        }
        fs::create_dir_all(&oppsett.mappe).map_err(|e| tr!("Kunne ikke lage mappa {fil}: {e}", fil = oppsett.mappe.display(), e))?;
        fs::write(oppsett.konfigfil(), ut).map_err(|e| tr!("Kunne ikke skrive {fil}: {e}", fil = oppsett.konfigfil().display(), e))
    }
}

/// Et sted Ekorn kan legge en fil og hente den igjen. Navnene har `/` som skille.
pub trait Lager {
    fn legg(&self, navn: &str, data: &[u8]) -> Result<(), String>;
    /// `None` når fila ikke finnes. En feil betyr at lageret ikke svarte.
    fn hent(&self, navn: &str) -> Result<Option<Vec<u8>>, String>;
    fn finnes(&self, navn: &str) -> Result<bool, String>;
    fn liste(&self, prefiks: &str) -> Result<Vec<String>, String>;
    /// Brukes bare når oppbevaringstiden er ute (`rydd`).
    fn slett(&self, _navn: &str) -> Result<(), String> {
        Err(tr!("Ekorn sletter ikke i dette lagringsstedet. Slett kopien selv hos den som driver det."))
    }
}

/// En mappe som lager.
pub struct Mappe {
    pub sti: PathBuf,
}

impl Mappe {
    fn rot(&self) -> Result<&Path, String> {
        if self.sti.is_dir() {
            Ok(&self.sti)
        } else {
            Err(tr!("Fant ikke mappa {sti}. Er disken koblet til?", sti = self.sti.display()))
        }
    }
}

impl Lager for Mappe {
    fn legg(&self, navn: &str, data: &[u8]) -> Result<(), String> {
        let fil = self.rot()?.join(navn);
        let mappe = fil.parent().unwrap_or(&self.sti).to_path_buf();
        fs::create_dir_all(&mappe).map_err(|e| tr!("Kunne ikke lage mappa {fil}: {e}", fil = mappe.display(), e))?;
        // Skrives ved siden av og flyttes på plass: en kopi er aldri halvveis skrevet.
        let tmp = mappe.join(format!(".{}.ekorn-{}", fil.file_name().unwrap_or_default().to_string_lossy(), std::process::id()));
        fs::write(&tmp, data).and_then(|_| fs::rename(&tmp, &fil)).map_err(|e| {
            let _ = fs::remove_file(&tmp);
            tr!("Kunne ikke skrive {fil}: {e}", fil = fil.display(), e)
        })
    }

    fn hent(&self, navn: &str) -> Result<Option<Vec<u8>>, String> {
        let fil = self.rot()?.join(navn);
        if !fil.exists() {
            return Ok(None);
        }
        fs::read(&fil).map(Some).map_err(|e| tr!("Kunne ikke lese {fil}: {e}", fil = fil.display(), e))
    }

    fn finnes(&self, navn: &str) -> Result<bool, String> {
        Ok(self.rot()?.join(navn).exists())
    }

    fn liste(&self, prefiks: &str) -> Result<Vec<String>, String> {
        fn gaa(m: &Path, rot: &Path, ut: &mut Vec<String>) {
            for e in fs::read_dir(m).into_iter().flatten().flatten() {
                let p = e.path();
                if p.is_dir() {
                    gaa(&p, rot, ut);
                } else if let Ok(rel) = p.strip_prefix(rot) {
                    ut.push(rel.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect::<Vec<_>>().join("/"));
                }
            }
        }
        let rot = self.rot()?;
        let mut ut = Vec::new();
        gaa(&rot.join(prefiks), rot, &mut ut);
        ut.sort();
        Ok(ut)
    }

    fn slett(&self, navn: &str) -> Result<(), String> {
        let fil = self.rot()?.join(navn);
        if fil.exists() {
            fs::remove_file(&fil).map_err(|e| tr!("Kunne ikke slette {fil}: {e}", fil = fil.display(), e))?;
        }
        Ok(())
    }
}

/// Et lager som er klart til bruk.
pub struct Aapnet {
    pub plass: Plass,
    pub lager: Box<dyn Lager>,
}

/// Navnet på miljøvariabelen som kan holde den hemmelige nøkkelen til et S3-lager.
pub fn hemmelig_miljo(navn: &str) -> String {
    format!("EKORN_S3_HEMMELIG_{}", navn.to_uppercase().replace(|c: char| !c.is_ascii_alphanumeric(), "_"))
}

pub fn hemmelig_fil(oppsett: &Oppsett, navn: &str) -> PathBuf {
    oppsett.mappe.join(format!("s3-{navn}.hemmelig"))
}

/// Den hemmelige nøkkelen til et S3-lager: fra miljøet, ellers fra fila (som må være 0600).
fn les_hemmelig(oppsett: &Oppsett, navn: &str) -> Result<Option<Hemmelig>, String> {
    if let Ok(v) = std::env::var(hemmelig_miljo(navn)) {
        if !v.trim().is_empty() {
            return Ok(Some(Hemmelig::ny(v.trim())));
        }
    }
    let fil = hemmelig_fil(oppsett, navn);
    if !fil.exists() {
        return Ok(None);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let modus = fs::metadata(&fil).map_err(|e| e.to_string())?.permissions().mode();
        if modus & 0o077 != 0 {
            return Err(tr!("{fil} kan leses av andre enn deg. Ekorn bruker den ikke før den er rettet: chmod 600 {fil}", fil = fil.display()));
        }
    }
    let t = fs::read_to_string(&fil).map_err(|e| tr!("Kunne ikke lese {fil}: {e}", fil = fil.display(), e))?;
    Ok(t.lines().map(str::trim).find(|l| !l.is_empty() && !l.starts_with('#')).map(Hemmelig::ny))
}

/// Åpner hvert lager i konfigurasjonen. Et S3-lager uten nøkkel åpnes likevel, og feiler
/// først når det brukes, så kontrollen kan si hvilket lager som ikke svarte.
pub fn aapne_med(oppsett: &Oppsett, konfig: &Konfig, http: Arc<dyn s3::Http>) -> Vec<Aapnet> {
    konfig
        .plasser
        .iter()
        .map(|p| {
            let lager: Box<dyn Lager> = match &p.slag {
                Slag::Mappe { sti } => Box::new(Mappe { sti: sti.clone() }),
                Slag::S3 { endpoint, bucket, region, nokkel_id } => Box::new(s3::S3 {
                    endpoint: endpoint.clone(),
                    bucket: bucket.clone(),
                    region: region.clone(),
                    nokkel_id: nokkel_id.clone(),
                    hemmelig: les_hemmelig(oppsett, &p.navn).ok().flatten(),
                    http: http.clone(),
                    klokke: s3::naa,
                }),
            };
            Aapnet { plass: p.clone(), lager }
        })
        .collect()
}

pub fn aapne(oppsett: &Oppsett, konfig: &Konfig) -> Vec<Aapnet> {
    aapne_med(oppsett, konfig, Arc::new(s3::Nett::default()))
}

// ---------------------------------------------------------------------------------------
// Land.

/// EØS-landene, Storbritannia og Sveits: der bokff. § 7-5 tillater elektronisk oppbevaring,
/// med skriftlig melding til skattekontoret. (kode, navn på bokmål)
const LAND: &[(&str, &str)] = &[
    ("NO", "Norge"), ("AT", "Østerrike"), ("BE", "Belgia"), ("BG", "Bulgaria"), ("HR", "Kroatia"), ("CY", "Kypros"), ("CZ", "Tsjekkia"),
    ("DK", "Danmark"), ("EE", "Estland"), ("FI", "Finland"), ("FR", "Frankrike"), ("DE", "Tyskland"), ("GR", "Hellas"), ("HU", "Ungarn"),
    ("IE", "Irland"), ("IT", "Italia"), ("LV", "Latvia"), ("LT", "Litauen"), ("LU", "Luxembourg"), ("MT", "Malta"), ("NL", "Nederland"),
    ("PL", "Polen"), ("PT", "Portugal"), ("RO", "Romania"), ("SK", "Slovakia"), ("SI", "Slovenia"), ("ES", "Spania"), ("SE", "Sverige"),
    ("IS", "Island"), ("LI", "Liechtenstein"), ("GB", "Storbritannia"), ("CH", "Sveits"),
];

/// Landets navn på bokmål, eller koden når Ekorn ikke kjenner landet.
pub fn landnavn(kode: &str) -> String {
    LAND.iter().find(|(k, _)| k.eq_ignore_ascii_case(kode)).map_or_else(|| kode.to_uppercase(), |(_, n)| n.to_string())
}

/// Hva loven sier om et land: `Ok(true)` for Norge, `Ok(false)` for land der det krever
/// melding til skattekontoret, og en feil for land der regnskapet ikke kan oppbevares.
pub fn land_tillatt(kode: &str) -> Result<bool, String> {
    let k = kode.trim().to_uppercase();
    if k.len() != 2 || !k.chars().all(|c| c.is_ascii_alphabetic()) {
        return Err(tr!("«{kode}» er ikke en landkode. Skriv to bokstaver, for eksempel --land NO for Norge. Ingenting er endret.", kode));
    }
    if k == "NO" {
        return Ok(true);
    }
    if LAND.iter().any(|(l, _)| *l == k) {
        return Ok(false);
    }
    Err(tr!("Regnskapet kan ikke oppbevares i {land}: bokføringsforskriften § 7-5 tillater bare et annet EØS-land, Storbritannia eller Sveits, og Ekorn foreslår Norge. Ingenting er endret.", land = landnavn(&k)))
}

// ---------------------------------------------------------------------------------------
// Selskapet og kontoen i lagrene.

fn fra_selskap(rot: &Path, felt: &str) -> Option<String> {
    let tekst = fs::read_to_string(rot.join("selskap.yaml")).ok()?;
    tekst.lines().find_map(|l| {
        let v = l.trim().strip_prefix(felt)?.strip_prefix(':')?.split('#').next()?.trim().trim_matches(['"', '\'']).to_string();
        (!v.is_empty()).then_some(v)
    })
}

/// Mappa i hvert lager der selskapets kopier ligger: `ekorn/<org.nr.>`.
pub fn konto(rot: &Path) -> String {
    let orgnr: String = fra_selskap(rot, "org_nummer").unwrap_or_default().chars().filter(char::is_ascii_digit).collect();
    let id = if orgnr.is_empty() { rot.file_name().map(|n| n.to_string_lossy().chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').collect()).unwrap_or_default() } else { orgnr };
    format!("ekorn/{}", if id.is_empty() { "selskap".to_string() } else { id })
}

fn kopinavn(aar: i32) -> String {
    format!("{aar}.tar.gz.age")
}

// ---------------------------------------------------------------------------------------
// Signeringsnøkkelen og den signerte lista.

pub(crate) fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

pub(crate) fn fra_hex(s: &str) -> Option<Vec<u8>> {
    let s = s.trim();
    s.len().is_multiple_of(2).then(|| (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok()).collect::<Option<Vec<u8>>>()).flatten()
}

/// Eierens signeringsnøkkel. Lages første gang den trengs, når `lag` er sann.
pub(crate) fn signeringsnokkel(oppsett: &Oppsett, lag: bool) -> Result<Option<SigningKey>, String> {
    let fil = oppsett.mappe.join(SIGNERINGSFIL);
    if fil.exists() {
        privat::sjekk_bare_eier(&fil)?;
    }
    if let Ok(t) = fs::read_to_string(&fil) {
        let linje = t.lines().map(str::trim).find(|l| !l.is_empty() && !l.starts_with('#')).unwrap_or("");
        let frø: [u8; 32] = fra_hex(linje).and_then(|b| b.try_into().ok()).ok_or_else(|| tr!("{fil} er ikke en signeringsnøkkel Ekorn kan lese. Flytt den ikke: uten den kan lista over sikrede år ikke signeres.", fil = fil.display()))?;
        return Ok(Some(SigningKey::from_bytes(&frø)));
    }
    if !lag {
        return Ok(None);
    }
    let nokkel = SigningKey::generate(&mut rand::rngs::OsRng);
    let innhold = format!(
        "# Ekorns signeringsnøkkel for lista over sikrede år. Laget {}. Del den aldri.\n# offentlig: {}\n{}\n",
        crate::i_dag(),
        hex(nokkel.verifying_key().as_bytes()),
        hex(&nokkel.to_bytes())
    );
    privat::skriv(&fil, innhold.as_bytes(), true)?;
    Ok(Some(nokkel))
}

/// Ett år i lista.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Oppfoering {
    pub aar: i32,
    pub fil: String,
    pub sha256: String,
    pub laas_sha256: String,
    /// Lagrene kopien ble lagt i og lest tilbake fra.
    pub lagre: Vec<String>,
    pub tidspunkt: String,
    pub mottakere: usize,
}

/// Lista over sikrede år, med sjekksummen til hver kopi. Signert med eierens nøkkel.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Liste {
    pub konto: String,
    pub aar: Vec<Oppfoering>,
    pub signert: String,
}

impl Liste {
    fn til_json(&self) -> String {
        let aar: Vec<Value> = self.aar.iter().map(|o| json!({"aar": o.aar, "fil": o.fil, "sha256": o.sha256, "laas_sha256": o.laas_sha256, "lagre": o.lagre, "tidspunkt": o.tidspunkt, "mottakere": o.mottakere})).collect();
        serde_json::to_string_pretty(&json!({"format": 1, "konto": self.konto, "signert": self.signert, "aar": aar})).unwrap() + "\n"
    }

    fn fra_json(t: &str) -> Option<Liste> {
        let v: Value = serde_json::from_str(t).ok()?;
        let s = |v: &Value| v.as_str().unwrap_or_default().to_string();
        let aar = v["aar"]
            .as_array()?
            .iter()
            .map(|o| Oppfoering {
                aar: o["aar"].as_i64().unwrap_or(0) as i32,
                fil: s(&o["fil"]),
                sha256: s(&o["sha256"]),
                laas_sha256: s(&o["laas_sha256"]),
                lagre: o["lagre"].as_array().map(|a| a.iter().map(s).collect()).unwrap_or_default(),
                tidspunkt: s(&o["tidspunkt"]),
                mottakere: o["mottakere"].as_u64().unwrap_or(0) as usize,
            })
            .collect();
        Some(Liste { konto: s(&v["konto"]), aar, signert: s(&v["signert"]) })
    }

    pub fn finn(&self, aar: i32) -> Option<&Oppfoering> {
        self.aar.iter().find(|o| o.aar == aar)
    }

    fn sett(&mut self, o: Oppfoering) {
        self.aar.retain(|x| x.aar != o.aar);
        self.aar.push(o);
        self.aar.sort_by_key(|o| o.aar);
    }
}

/// Er `sig` (hex) eierens signatur på `data`?
fn signatur_stemmer(oppsett: &Oppsett, data: &[u8], sig: &str) -> bool {
    let Ok(Some(n)) = signeringsnokkel(oppsett, false) else { return false };
    let offentlig: VerifyingKey = n.verifying_key();
    let Some(b) = fra_hex(sig).and_then(|b| <[u8; 64]>::try_from(b).ok()) else { return false };
    offentlig.verify(data, &Signature::from_bytes(&b)).is_ok()
}

/// Lista `data` med signaturen `sig`, når den er eierens.
pub(crate) fn signert_liste(oppsett: &Oppsett, data: &[u8], sig: &str) -> Option<Liste> {
    signatur_stemmer(oppsett, data, sig).then(|| Liste::fra_json(&String::from_utf8_lossy(data))).flatten()
}

/// Lista i regnskapsmappa: `None` når ingen år er sikret til lagrene. Den andre verdien
/// sier om signaturen er eierens.
pub fn les_liste(rot: &Path, oppsett: &Oppsett) -> Option<(Liste, bool)> {
    let data = fs::read(rot.join(SIKRING).join(LISTE)).ok()?;
    let sig = fs::read_to_string(rot.join(SIKRING).join(format!("{LISTE}.sig"))).unwrap_or_default();
    let liste = Liste::fra_json(&String::from_utf8_lossy(&data)).unwrap_or_default();
    Some((liste, signatur_stemmer(oppsett, &data, &sig)))
}

/// Signerer lista og skriver den i regnskapsmappa. Gir (lista, signaturen) som lagt i lagrene.
fn skriv_liste(rot: &Path, oppsett: &Oppsett, liste: &mut Liste) -> Result<(Vec<u8>, String), String> {
    let nokkel = signeringsnokkel(oppsett, true)?.expect("lages over");
    liste.signert = chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string();
    let data = liste.til_json().into_bytes();
    let sig = hex(&nokkel.sign(&data).to_bytes());
    let mappe = rot.join(SIKRING);
    fs::create_dir_all(&mappe).map_err(|e| tr!("Kunne ikke lage mappa {fil}: {e}", fil = mappe.display(), e))?;
    fs::write(mappe.join(LISTE), &data).map_err(|e| tr!("Kunne ikke skrive {fil}: {e}", fil = LISTE, e))?;
    fs::write(mappe.join(format!("{LISTE}.sig")), format!("{sig}\n")).map_err(|e| tr!("Kunne ikke skrive {fil}: {e}", fil = LISTE, e))?;
    Ok((data, sig))
}

// ---------------------------------------------------------------------------------------
// Det Ekorn sist så: `sikring/kontroll.json`.

/// En svikt siden siste kontroll: et lager som ikke tok imot eller ga tilbake en kopi.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Svikt {
    pub lager: String,
    pub dato: String,
    pub hva: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Aarssjekk {
    /// Lagrene der Ekorn sist så en hel kopi (`sjekket` i modellen).
    pub sjekket: Vec<String>,
    pub tapt: bool,
    pub dato: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Kontroll {
    /// Datoen for siste årskontroll.
    pub sist: Option<String>,
    /// Funnene ved siste årskontroll. Tom: alt var i orden.
    pub funn: Vec<String>,
    pub aar: BTreeMap<i32, Aarssjekk>,
    pub svikt: Vec<Svikt>,
    /// Per lager: (dato for siste kontakt, gikk det bra).
    pub lagre: BTreeMap<String, (String, bool)>,
}

impl Kontroll {
    pub fn les(rot: &Path) -> Kontroll {
        let Some(v) = fs::read_to_string(rot.join(SIKRING).join(KONTROLL)).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()) else {
            return Kontroll::default();
        };
        let s = |v: &Value| v.as_str().unwrap_or_default().to_string();
        let liste = |v: &Value| v.as_array().map(|a| a.iter().map(s).collect::<Vec<_>>()).unwrap_or_default();
        Kontroll {
            sist: v["sist"].as_str().map(str::to_string),
            funn: liste(&v["funn"]),
            aar: v["aar"].as_object().map(|m| m.iter().filter_map(|(k, a)| Some((k.parse().ok()?, Aarssjekk { sjekket: liste(&a["sjekket"]), tapt: a["tapt"].as_bool().unwrap_or(false), dato: s(&a["dato"]) }))).collect()).unwrap_or_default(),
            svikt: v["svikt"].as_array().map(|a| a.iter().map(|x| Svikt { lager: s(&x["lager"]), dato: s(&x["dato"]), hva: s(&x["hva"]) }).collect()).unwrap_or_default(),
            lagre: v["lagre"].as_object().map(|m| m.iter().map(|(k, x)| (k.clone(), (s(&x["dato"]), x["ok"].as_bool().unwrap_or(false)))).collect()).unwrap_or_default(),
        }
    }

    fn skriv(&self, rot: &Path) -> Result<(), String> {
        let aar: serde_json::Map<String, Value> = self.aar.iter().map(|(a, s)| (a.to_string(), json!({"sjekket": s.sjekket, "tapt": s.tapt, "dato": s.dato}))).collect();
        let lagre: serde_json::Map<String, Value> = self.lagre.iter().map(|(n, (d, ok))| (n.clone(), json!({"dato": d, "ok": ok}))).collect();
        let svikt: Vec<Value> = self.svikt.iter().map(|s| json!({"lager": s.lager, "dato": s.dato, "hva": s.hva})).collect();
        let v = json!({"sist": self.sist, "funn": self.funn, "aar": aar, "svikt": svikt, "lagre": lagre});
        let mappe = rot.join(SIKRING);
        fs::create_dir_all(&mappe).map_err(|e| tr!("Kunne ikke lage mappa {fil}: {e}", fil = mappe.display(), e))?;
        fs::write(mappe.join(KONTROLL), serde_json::to_string_pretty(&v).unwrap() + "\n").map_err(|e| tr!("Kunne ikke skrive {fil}: {e}", fil = KONTROLL, e))
    }

    /// Gikk siste kontakt med lagringsstedet bra, og har det ikke sviktet siden?
    pub fn virker(&self, navn: &str) -> bool {
        matches!(self.lagre.get(navn), Some((_, true))) && !self.svikt.iter().any(|s| s.lager == navn)
    }

    fn meld_svikt(&mut self, lager: &str, dato: &str, hva: &str) {
        self.svikt.push(Svikt { lager: lager.into(), dato: dato.into(), hva: hva.into() });
        self.lagre.insert(lager.into(), (dato.into(), false));
    }
}

// ---------------------------------------------------------------------------------------
// Hva Ekorn viser for et år.

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Tilstand {
    /// Ikke sikret til lagrene.
    IkkeSikret,
    /// To eller flere hele kopier sett ved siste kontroll, og ingen av dem har sviktet siden.
    Sikret(usize),
    /// Færre enn to kopier Ekorn kan stå inne for.
    ForFaaKopier(usize),
    /// Ingen hel kopi funnet, og originalen kunne ikke brukes.
    Tapt,
    /// Oppbevaringstiden er ute.
    Utloept,
}

/// Siste dag et år skal oppbevares: 31.12. fem år etter regnskapsåret.
pub fn oppbevares_til(aar: i32) -> NaiveDate {
    NaiveDate::from_ymd_opt(aar + OPPBEVARING, 12, 31).expect("gyldig dato")
}

/// Kan året slettes? Først når fem år etter regnskapsårets slutt er gått (bokfl. § 13).
pub fn kan_slettes(aar: i32, i_dag: NaiveDate) -> bool {
    i_dag > oppbevares_til(aar)
}

fn dato(s: &str) -> NaiveDate {
    NaiveDate::parse_from_str(s.get(..10).unwrap_or(s), "%Y-%m-%d").unwrap_or_else(|_| crate::i_dag())
}

/// En dato fra fila (`2026-12-19`) slik den vises: 19.12.2026.
pub fn norsk_dato(s: &str) -> String {
    norsk(dato(s))
}

fn norsk(d: NaiveDate) -> String {
    d.format("%d.%m.%Y").to_string()
}

/// Tilstanden til et år, etter `Vist` i tla/Lager.tla, og strengere: et lager som har
/// sviktet siden siste kontroll, eller som ikke lenger er i lista, telles ikke.
pub fn tilstand(liste: Option<&(Liste, bool)>, kontroll: &Kontroll, konfig: &Konfig, aar: i32, i_dag: NaiveDate) -> Tilstand {
    let Some((l, gyldig)) = liste else { return Tilstand::IkkeSikret };
    if l.finn(aar).is_none() {
        return Tilstand::IkkeSikret;
    }
    let sjekk = kontroll.aar.get(&aar).cloned().unwrap_or_default();
    if sjekk.tapt {
        return Tilstand::Tapt;
    }
    if kan_slettes(aar, i_dag) {
        return Tilstand::Utloept;
    }
    let kjente: BTreeSet<&str> = konfig.plasser.iter().map(|p| p.navn.as_str()).collect();
    let sviktet: BTreeSet<&str> = kontroll.svikt.iter().map(|s| s.lager.as_str()).collect();
    let hele: Vec<&String> = sjekk.sjekket.iter().filter(|l| kjente.contains(l.as_str()) && !sviktet.contains(l.as_str())).collect();
    let n = hele.len();
    let vekt: usize = hele.iter().map(|l| konfig.vekt(l)).sum();
    // En liste som ikke er signert av eieren, kan ikke stå inne for noe.
    if *gyldig && vekt >= 2 {
        Tilstand::Sikret(n)
    } else {
        Tilstand::ForFaaKopier(if *gyldig { n } else { 0 })
    }
}

/// Om året er sikret til lagringsstedene: minst to hele kopier ved siste kontroll, i en
/// signert liste. Brukes i årsstatusen sammen med `sikre::er_sikret`.
pub fn er_sikret(rot: &Path, oppsett: &Oppsett, aar: i32, i_dag: NaiveDate) -> bool {
    if !rot.join(SIKRING).join(LISTE).exists() {
        return false;
    }
    let Ok(konfig) = Konfig::les(oppsett) else { return false };
    matches!(tilstand(les_liste(rot, oppsett).as_ref(), &Kontroll::les(rot), &konfig, aar, i_dag), Tilstand::Sikret(_))
}

pub fn tilstandstekst(aar: i32, t: &Tilstand) -> String {
    match t {
        Tilstand::IkkeSikret => tr!("{aar}: ikke sikret til lagringsstedene.", aar),
        Tilstand::Sikret(1) => tr!("{aar}: sikret, én hel kopi ved siste kontroll, hos et lagringssted som tar sin egen sikkerhetskopi.", aar),
        Tilstand::Sikret(n) => tr!("{aar}: sikret, {n} hele kopier ved siste kontroll.", aar, n),
        Tilstand::ForFaaKopier(0) => tr!("{aar}: ikke sikret. Ekorn har ikke sett noen hel kopi siden siste svikt. Kjør årskontrollen (ekorn lager kontroller).", aar),
        Tilstand::ForFaaKopier(n) => tr!("{aar}: ikke sikret. Ekorn har sett {n} hel kopi, og trenger to. Kjør årskontrollen (ekorn lager kontroller).", aar, n),
        Tilstand::Tapt => tr!("{aar}: FINNES IKKE HELT I NOE LAGRINGSSTED. Originalen er endret eller borte. Snakk med regnskapsføreren.", aar),
        Tilstand::Utloept => {
            let til = norsk(oppbevares_til(aar));
            tr!("{aar}: oppbevaringstiden gikk ut {til}. Kopiene kan slettes (ekorn lager rydd {aar}).", aar, til)
        }
    }
}

/// Alt vinduet og `ekorn lager` viser.
#[derive(Clone, Debug)]
pub struct Oversikt {
    pub konfig: Konfig,
    /// Per lager: dato for siste kontakt og om det gikk bra.
    pub sist_kontakt: BTreeMap<String, (String, bool)>,
    pub sist_kontroll: Option<String>,
    pub neste_kontroll: Option<NaiveDate>,
    pub aar: Vec<(i32, Tilstand)>,
    pub advarsler: Vec<String>,
    /// Antall mottakere kopiene krypteres til (eier og eventuelt regnskapsfører).
    pub mottakere: usize,
}

pub fn oversikt(rot: &Path, oppsett: &Oppsett, i_dag: NaiveDate) -> Oversikt {
    let mut advarsler = Vec::new();
    let konfig = Konfig::les(oppsett).unwrap_or_else(|e| {
        advarsler.push(e);
        Konfig::default()
    });
    let liste = les_liste(rot, oppsett);
    let kontroll = Kontroll::les(rot);
    let n = konfig.plasser.len();
    let laaste: Vec<i32> = crate::laas::aarsmapper(rot).into_iter().filter(|a| er_laast(rot, *a)).collect();
    if n == 0 && !laaste.is_empty() {
        advarsler.push(tr!("Ingen lagringssteder er satt opp. Legg til minst tre steder kopiene kan ligge (ekorn lager legg-til mappe <sti> --land NO)."));
    } else if n > 0 && konfig.teller() < MINST {
        advarsler.push(tr!("Bare {n} av minst {minst} lagringssteder er satt opp. Med så få kan ett forsvinne og et annet svikte før du merker det, og da er året tapt. Legg til et lagringssted til (ekorn lager legg-til).", n, minst = MINST));
    }
    for p in konfig.plasser.iter().filter(|p| p.land != "NO") {
        let (navn, land) = (&p.navn, landnavn(&p.land));
        advarsler.push(tr!("{navn} ligger i {land}, ikke i Norge. Da skal skattekontoret ha skriftlig beskjed (bokføringsforskriften § 7-5). Ekorn har skrevet brevet: brev-til-skattekontoret-{navn}.md.", navn, land));
    }
    if let Some((_, false)) = &liste {
        advarsler.push(tr!("Lista over sikrede år ({mappe}/{fil}) er ikke signert med din nøkkel. Den kan være endret av noen andre. Kjør årskontrollen: den henter den signerte lista igjen (ekorn lager kontroller).", mappe = SIKRING, fil = LISTE));
    }
    for s in &kontroll.svikt {
        let (lager, d, hva) = (&s.lager, norsk(dato(&s.dato)), &s.hva);
        advarsler.push(tr!("{lager} sviktet {d}: {hva}", lager, d, hva));
    }
    let i_lista: BTreeSet<i32> = liste.as_ref().map(|(l, _)| l.aar.iter().map(|o| o.aar).collect()).unwrap_or_default();
    for a in laaste.iter().filter(|a| !i_lista.contains(a) && !kan_slettes(**a, i_dag)) {
        if n > 0 {
            advarsler.push(tr!("{aar} er låst, men ikke sikret til lagringsstedene (ekorn lager sikre {aar}).", aar = a));
        }
    }
    let neste_kontroll = kontroll.sist.as_deref().map(dato).or_else(|| liste.as_ref().and_then(|(l, _)| l.aar.iter().map(|o| dato(&o.tidspunkt)).min())).and_then(|d| d.checked_add_months(chrono::Months::new(12)));
    if let Some(neste) = neste_kontroll.filter(|d| *d < i_dag) {
        advarsler.push(tr!("Årskontrollen skulle vært gjort innen {dato}. Bokføringsforskriften § 7-2 krever at kopiene testes minst en gang i året. Kjør den nå (ekorn lager kontroller).", dato = norsk(neste)));
    }
    if !oppsett.nokkel.exists() && !i_lista.is_empty() {
        advarsler.push(tr!("Nøkkelen {fil} finnes ikke på denne maskinen, så kopiene kan ikke låses opp og kontrolleres her. Legg den tilbake fra gjenopprettingsarket eller passordbehandleren.", fil = oppsett.nokkel.display()));
    }
    let mut alle: BTreeSet<i32> = i_lista.clone();
    alle.extend(laaste.iter().copied());
    let aar = alle.into_iter().map(|a| (a, tilstand(liste.as_ref(), &kontroll, &konfig, a, i_dag))).collect();
    Oversikt { konfig, sist_kontakt: kontroll.lagre.clone(), sist_kontroll: kontroll.sist.clone(), neste_kontroll, aar, advarsler, mottakere: mottakere::les(rot).len() }
}

/// Én linje til `ekorn`: neste årskontroll, eller at det er for få lagre. `None` når
/// lagring ikke er tatt i bruk og ingen år er låst.
pub fn statuslinje(rot: &Path, oppsett: &Oppsett, i_dag: NaiveDate) -> Option<String> {
    let o = oversikt(rot, oppsett, i_dag);
    let n = o.konfig.plasser.len();
    let noe_laast = o.aar.iter().any(|(a, _)| er_laast(rot, *a));
    if n == 0 {
        return noe_laast.then(|| tr!("Lagring: ingen lagringssteder er satt opp. Legg til tre (ekorn lager legg-til mappe <sti> --land NO)."));
    }
    let mut deler = Vec::new();
    if !noe_laast && o.aar.is_empty() {
        // Ingenting å kopiere ennå: lagringsstedene venter, og eieren trenger ikke gjøre noe.
        deler.push(if o.konfig.teller() < MINST { tr!("Lagring: {n} av minst {minst} lagringssteder er satt opp", n, minst = MINST) } else if n == 1 { tr!("Lagring: lagringsstedet er klart") } else { tr!("Lagring: {n} lagringssteder er klare", n) });
        deler.push(tr!("Den første kopien lages når et år er sendt inn og låst"));
        return Some(deler.join(". ") + ".");
    }
    if o.konfig.teller() < MINST {
        deler.push(tr!("Lagring: bare {n} av minst {minst} lagringssteder", n, minst = MINST));
    } else {
        deler.push(if n == 1 { tr!("Lagring: ett lagringssted, som tar sin egen sikkerhetskopi") } else { tr!("Lagring: {n} lagringssteder", n) });
    }
    match o.neste_kontroll {
        Some(d) if d < i_dag => deler.push(tr!("Årskontrollen er forfalt (ekorn lager kontroller)")),
        Some(d) => deler.push(tr!("Neste årskontroll innen {dato}", dato = norsk(d))),
        None => {}
    }
    let usikre = o.aar.iter().filter(|(_, t)| matches!(t, Tilstand::ForFaaKopier(_) | Tilstand::Tapt)).count();
    if usikre > 0 {
        deler.push(tr!("{n} år er ikke sikret (ekorn lager)", n = usikre));
    }
    Some(deler.join(". ") + ".")
}

// ---------------------------------------------------------------------------------------
// Fortegnelsen (bokff. § 7-2) og brevet til skattekontoret (bokff. § 7-5).

/// Fortegnelsen over sikkerhetskopiene, på bokmål: den er et dokument for myndighetene.
pub fn fortegnelse(rot: &Path, konfig: &Konfig, liste: &Liste, kontroll: &Kontroll, i_dag: &str) -> String {
    let navn = crate::kjerne::selskapsnavn(rot).unwrap_or_else(|| "Selskapet".into());
    let orgnr = fra_selskap(rot, "org_nummer").map(|o| format!(" (org.nr. {o})")).unwrap_or_default();
    let mut ut = format!("# Fortegnelse over sikkerhetskopier\n\n{navn}{orgnr}. Skrevet av Ekorn {}, etter bokføringsforskriften § 7-2.\n\n", norsk(dato(i_dag)));
    ut += "## Hva som er sikkerhetskopiert\n\n";
    ut += "Hvert låst regnskapsår, med alle filene i årets mappe som står i låsen (`laast.json`): regnskapet, spesifikasjonene, SAF-T-fila, protokollen, bankeksporten, innsendingsfilene og bilagene. Hver kopi er en tar.gz-fil kryptert med age, og har med seg denne fortegnelsen slik den var da kopien ble laget. Sjekksummen til hver kopi står i `sikring/lager.json`, signert med eierens nøkkel.\n\n";
    if liste.aar.is_empty() {
        ut += "Ingen år er sikkerhetskopiert ennå.\n\n";
    } else {
        ut += "| År | Sikkerhetskopiert | Oppbevares til | Kopier i |\n|---|---|---|---|\n";
        for o in &liste.aar {
            ut += &format!("| {} | {} | {} | {} |\n", o.aar, norsk(dato(&o.tidspunkt)), norsk(oppbevares_til(o.aar)), if o.lagre.is_empty() { "ingen".to_string() } else { o.lagre.join(", ") });
        }
        ut += "\n";
    }
    ut += "## Hvor ofte\n\nEt regnskapsår sikkerhetskopieres når det er låst, etter at innsendingen er bekreftet. Alle kopiene testes minst en gang i året (årskontroll): Ekorn henter hver kopi, låser den opp, sjekker den mot den signerte lista og mot låsen, og kopierer på nytt der en kopi mangler eller er endret.\n\n";
    ut += "## Hvor originalen og kopiene oppbevares\n\n| | Hvor | Slag | Land |\n|---|---|---|---|\n";
    ut += &format!("| Original | Regnskapsmappa {} på eierens maskin | mappe | {} |\n", rot.display(), landnavn(&konfig.original_land));
    for p in &konfig.plasser {
        let slag = match p.slag {
            Slag::Mappe { .. } => "mappe",
            Slag::S3 { .. } => "S3-lagring",
        };
        let drift = if p.drift.is_empty() { String::new() } else { format!(", drevet av {}", p.drift) };
        ut += &format!("| Kopi: {} | {}{drift} | {slag} | {} |\n", p.navn, p.hvor(), landnavn(&p.land));
    }
    ut += "\n## Siste test\n\n";
    match &kontroll.sist {
        None => ut += "Kopiene er ikke testet i en årskontroll ennå. Hver kopi ble lest tilbake og sjekket da den ble laget.\n",
        Some(d) => {
            ut += &format!("Dato: {}.\n\n", norsk(dato(d)));
            if kontroll.funn.is_empty() {
                ut += "Resultat: Alle kopiene ble hentet, låst opp og stemte med den signerte lista.\n";
            } else {
                ut += "Resultat: Kontrollen fant dette:\n\n";
                for f in &kontroll.funn {
                    ut += &format!("- {f}\n");
                }
            }
        }
    }
    let mottakere = mottakere::les(rot).len();
    ut += &format!("\n## Hvem kan lese kopiene\n\nKopiene er kryptert til {mottakere} {}: eieren{}. Lagrene ser bare krypterte filer.\n", if mottakere == 1 { "mottaker" } else { "mottakere" }, if mottakere > 1 { " og regnskapsføreren" } else { "" });
    ut
}

fn skriv_fortegnelse(rot: &Path, konfig: &Konfig, liste: &Liste, kontroll: &Kontroll, i_dag: &str) -> Result<String, String> {
    let tekst = fortegnelse(rot, konfig, liste, kontroll, i_dag);
    fs::write(rot.join(FORTEGNELSE), &tekst).map_err(|e| tr!("Kunne ikke skrive {fil}: {e}", fil = FORTEGNELSE, e))?;
    Ok(tekst)
}

/// Brevet til skattekontoret for et lager utenfor Norge, på bokmål. Eieren sender det selv.
pub fn brev(rot: &Path, plass: &Plass, i_dag: &str) -> String {
    let navn = crate::kjerne::selskapsnavn(rot).unwrap_or_else(|| "[selskapets navn]".into());
    let orgnr = fra_selskap(rot, "org_nummer").unwrap_or_else(|| "[org.nr.]".into());
    let adresse = fra_selskap(rot, "forretningsadresse").unwrap_or_default();
    let land = landnavn(&plass.land);
    let drift = if plass.drift.is_empty() { String::new() } else { format!(" Lageret drives av {}.", plass.drift) };
    format!(
        "# Melding om oppbevaring av regnskapsmateriale i {land}\n\n\
         Til: Skatteetaten, skattekontoret\n\
         Fra: {navn}, org.nr. {orgnr}{adr}\n\
         Dato: {dato}\n\n\
         Etter bokføringsforskriften § 7-5 første ledd melder vi at selskapet oppbevarer elektronisk regnskapsmateriale i {land}.\n\n\
         **Hvilket regnskapsmateriale:** Sikkerhetskopier av selskapets låste regnskapsår: årsregnskap, spesifikasjoner, dokumentasjon av bokførte opplysninger og bilag, som krypterte filer. En fortegnelse over kopiene ligger i hver kopi.\n\n\
         **Hvor:** Lageret «{lager}», {hvor}, i {land}.{drift}\n\n\
         **Hvordan kontrollmyndighetene får tilgang:** Selskapet henter kopien, låser den opp og legger den fram i lesbar form i Norge, og kan skrive den ut på papir, når kontrollmyndighetene ber om det. [Rett eller fyll ut: kontaktperson, telefon og e-post.]\n\n\
         Kopiene oppbevares minst så lenge bokføringsloven § 13 annet ledd og bokføringsforskriften krever.\n\n\
         Med hilsen\n\n\n\
         [Underskrift]\n\
         [Navn], daglig leder\n\n\
         ---\n\
         Skrevet av Ekorn. Les gjennom, rett det som står i klammer, og send brevet til skattekontoret selv. Ekorn sender det ikke. Er du i tvil, spør regnskapsføreren.\n",
        adr = if adresse.is_empty() { String::new() } else { format!(", {adresse}") },
        dato = norsk(dato(i_dag)),
        lager = plass.navn,
        hvor = plass.hvor(),
    )
}

pub fn brevfil(plass: &Plass) -> String {
    format!("brev-til-skattekontoret-{}.md", plass.navn)
}

// ---------------------------------------------------------------------------------------
// Legge til og fjerne lagre.

fn gyldig_navn(navn: &str) -> Result<(), String> {
    if navn.is_empty() || navn.len() > 40 || !navn.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_') {
        return Err(tr!("«{navn}» kan ikke brukes som navn på et lagringssted. Bruk små bokstaver a-z, tall og bindestrek, for eksempel usb-hjemme. Ingenting er endret.", navn));
    }
    Ok(())
}

/// Et navn laget av mappenavnet eller bøtta.
pub fn foreslaa_navn(fra: &str) -> String {
    let n: String = fra.to_lowercase().chars().map(|c| match c {
        'æ' => 'e',
        'ø' => 'o',
        'å' => 'a',
        c if c.is_ascii_alphanumeric() => c,
        _ => '-',
    }).collect();
    let n = n.trim_matches('-').chars().take(40).collect::<String>();
    if n.is_empty() { "lager".into() } else { n }
}

/// Legger til et lager. Gir linjene som skal vises.
pub fn legg_til(rot: &Path, oppsett: &Oppsett, plass: Plass, hemmelig: Option<Hemmelig>, i_dag: &str) -> Result<Vec<String>, String> {
    oppsett.sjekk(rot)?;
    gyldig_navn(&plass.navn)?;
    let norge = land_tillatt(&plass.land)?;
    let mut plass = plass;
    plass.land = plass.land.trim().to_uppercase();
    let mut konfig = Konfig::les(oppsett)?;
    if konfig.plasser.iter().any(|p| p.navn == plass.navn) {
        return Err(tr!("Det finnes allerede et lagringssted som heter {navn}. Velg et annet navn (ekorn lager legg-til … --navn <navn>). Ingenting er endret.", navn = plass.navn));
    }
    match &mut plass.slag {
        Slag::Mappe { sti } => {
            if !sti.is_dir() {
                return Err(tr!("Fant ikke mappa {sti}. Koble til disken eller lag mappa, og prøv igjen. Ingenting er endret.", sti = sti.display()));
            }
            *sti = sti.canonicalize().unwrap_or_else(|_| sti.clone());
            let r = rot.canonicalize().unwrap_or_else(|_| rot.to_path_buf());
            if sti.starts_with(&r) || r.starts_with(&*sti) {
                return Err(tr!("{sti} er ikke adskilt fra regnskapsmappa. Sikkerhetskopien skal ligge et annet sted enn originalen (bokføringsforskriften § 7-2). Ingenting er endret.", sti = sti.display()));
            }
        }
        Slag::S3 { endpoint, bucket, region, nokkel_id } => {
            let e = endpoint.trim_end_matches('/').to_string();
            let lokal = ["http://127.0.0.1", "http://localhost", "http://[::1]"].iter().any(|p| e.starts_with(p));
            if !e.starts_with("https://") && !lokal {
                return Err(tr!("Adressen til S3-lagringen må begynne med https://. Ingenting er endret."));
            }
            if bucket.is_empty() || region.is_empty() || nokkel_id.is_empty() {
                return Err(tr!("S3-lagringen trenger adresse, bøtte, region og nøkkel-id. Ingenting er endret."));
            }
            *endpoint = e;
            if hemmelig.is_none() && std::env::var(hemmelig_miljo(&plass.navn)).is_err() {
                return Err(tr!("S3-lagringen trenger den hemmelige nøkkelen. Ingenting er endret."));
            }
        }
    }
    let mut linjer = Vec::new();
    if let Some(h) = hemmelig {
        let fil = hemmelig_fil(oppsett, &plass.navn);
        privat::skriv(&fil, format!("{}\n", h.avslor()).as_bytes(), false)?;
        linjer.push(tr!("Nøkkelen til lagringsstedet er lagret i {fil}, som bare du kan lese.", fil = fil.display()));
    }
    konfig.plasser.push(plass.clone());
    konfig.lagre(oppsett)?;
    let (navn, hvor, land) = (&plass.navn, plass.hvor(), landnavn(&plass.land));
    linjer.insert(0, tr!("La til lagringsstedet {navn}: {hvor}, i {land}. Skrevet i {fil}.", navn, hvor, land, fil = oppsett.konfigfil().display()));
    if !norge {
        let fil = rot.join(brevfil(&plass));
        fs::write(&fil, brev(rot, &plass, i_dag)).map_err(|e| tr!("Kunne ikke skrive {fil}: {e}", fil = fil.display(), e))?;
        linjer.push(tr!("MERK: {navn} ligger i {land}, ikke i Norge. Da skal du skriftlig informere skattekontoret om hva som oppbevares der, hvor, og hvordan kontrollmyndighetene får tilgang (bokføringsforskriften § 7-5, se ekorn lov bokff 7-5). Skattekontoret kan kreve at regnskapet flyttes til Norge.", navn, land));
        linjer.push(tr!("Ekorn har skrevet brevet: {fil}. Les det, fyll inn det som står i klammer, og send det selv.", fil = fil.display()));
    }
    let n = konfig.plasser.len();
    if konfig.teller() < MINST {
        linjer.push(tr!("Dette er {n} av minst {minst} lagringssteder. Legg til {mangler} til: med tre kan ett forsvinne uten at du mister noe.", n, minst = MINST, mangler = MINST - n));
    }
    if let Ok(liste) = Liste::fra_json(&fs::read_to_string(rot.join(SIKRING).join(LISTE)).unwrap_or_default()).ok_or(()) {
        if !liste.aar.is_empty() {
            linjer.push(tr!("Det nye lagringsstedet får kopier av de sikrede årene ved neste årskontroll (ekorn lager kontroller)."));
        }
    }
    let _ = skriv_fortegnelse(rot, &konfig, &les_liste(rot, oppsett).map(|l| l.0).unwrap_or_default(), &Kontroll::les(rot), i_dag);
    Ok(linjer)
}

/// Fjerner et lager fra lista. Kopiene i lageret slettes ikke.
pub fn fjern(rot: &Path, oppsett: &Oppsett, navn: &str, i_dag: &str) -> Result<Vec<String>, String> {
    oppsett.sjekk(rot)?;
    let mut konfig = Konfig::les(oppsett)?;
    let foer = konfig.plasser.len();
    konfig.plasser.retain(|p| p.navn != navn);
    if konfig.plasser.len() == foer {
        let kjente = konfig.plasser.iter().map(|p| p.navn.as_str()).collect::<Vec<_>>().join(", ");
        return Err(tr!("Fant ikke lagringsstedet {navn}. Lagringsstedene er: {kjente}. Ingenting er endret.", navn, kjente));
    }
    konfig.lagre(oppsett)?;
    let mut linjer = vec![tr!("Fjernet {navn} fra lista over lagringssteder. Kopiene som ligger der, er ikke slettet: Ekorn sletter aldri en kopi før fem år er gått.", navn)];
    let n = konfig.plasser.len();
    if konfig.teller() < MINST {
        linjer.push(tr!("Du har {n} av minst {minst} lagringssteder. Legg til {mangler} til.", n, minst = MINST, mangler = MINST - n));
    }
    let _ = skriv_fortegnelse(rot, &konfig, &les_liste(rot, oppsett).map(|l| l.0).unwrap_or_default(), &Kontroll::les(rot), i_dag);
    Ok(linjer)
}

/// Legger til lageret i en invitasjon fra den som driver det. Koden vises aldri igjen.
pub fn bli_med(rot: &Path, oppsett: &Oppsett, kode: &str, i_dag: &str) -> Result<Vec<String>, String> {
    let inv = invitasjon::les(kode)?;
    let navn = foreslaa_navn(&inv.navn);
    let plass = Plass { navn, slag: Slag::S3 { endpoint: inv.endpoint, bucket: inv.bucket, region: inv.region, nokkel_id: inv.nokkel_id }, land: inv.land, drift: inv.drift };
    legg_til(rot, oppsett, plass, Some(inv.hemmelig), i_dag)
}

// ---------------------------------------------------------------------------------------
// Sikring, årskontroll, ny kryptering og rydding.

/// Legger `data` i hvert lager og leser det tilbake. Gir (lagre med en hel kopi, feil).
fn legg_ut(lagre: &[Aapnet], navn: &str, data: &[u8], sha: &str) -> (Vec<String>, Vec<(String, String)>) {
    let (mut gode, mut feil) = (Vec::new(), Vec::new());
    for l in lagre {
        let r = l.lager.legg(navn, data).and_then(|_| l.lager.hent(navn)).and_then(|b| match b {
            Some(b) if s3::sha256_hex(&b) == sha => Ok(()),
            Some(_) => Err(tr!("kopien som ble lest tilbake, er ikke den som ble skrevet")),
            None => Err(tr!("kopien var borte da den ble lest tilbake")),
        });
        match r {
            Ok(()) => gode.push(l.plass.navn.clone()),
            Err(e) => feil.push((l.plass.navn.clone(), e)),
        }
    }
    (gode, feil)
}

/// Legger den signerte lista i hvert lager. Gir lagrene som ikke tok imot den.
fn legg_ut_liste(lagre: &[Aapnet], konto: &str, data: &[u8], sig: &str) -> Vec<(String, String)> {
    let mut feil = Vec::new();
    for l in lagre {
        if let Err(e) = l.lager.legg(&format!("{konto}/{LISTE}"), data).and_then(|_| l.lager.legg(&format!("{konto}/{LISTE}.sig"), format!("{sig}\n").as_bytes())) {
            feil.push((l.plass.navn.clone(), e));
        }
    }
    feil
}

/// Pakker og krypterer det låste året, med fortegnelsen ved siden av.
fn lag_kopi(rot: &Path, oppsett: &Oppsett, aar: i32, fortegnelse: &str) -> Result<(Vec<u8>, usize), String> {
    let mottakere = mottakere::godkjente(rot, oppsett)?;
    let mappe = rot.join(aar.to_string());
    let tar = sikre::pakk_med(&mappe, &[(FORTEGNELSE, fortegnelse.as_bytes())])?;
    Ok((sikre::krypter(&tar, &mottakere)?, mottakere.len()))
}

fn laas_filer_mangler(rot: &Path, aar: i32) -> Result<Vec<String>, String> {
    let mappe = rot.join(aar.to_string());
    let laas: Value = serde_json::from_str(&fs::read_to_string(mappe.join(LAASFIL)).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    Ok(laas["filer"].as_object().map(|f| f.keys().filter(|n| !sti_i_aar(&mappe, n).exists()).cloned().collect()).unwrap_or_default())
}

/// Lista Ekorn bygger på: den i regnskapsmappa når den er eierens, ellers en signert fra et lager.
fn gjeldende_liste(rot: &Path, oppsett: &Oppsett, lagre: &[Aapnet], funn: &mut Vec<String>) -> Liste {
    let konto = konto(rot);
    match les_liste(rot, oppsett) {
        Some((l, true)) => l,
        lokal => {
            let mut beste: Option<Liste> = None;
            for l in lagre {
                let (Ok(Some(data)), Ok(Some(sig))) = (l.lager.hent(&format!("{konto}/{LISTE}")), l.lager.hent(&format!("{konto}/{LISTE}.sig"))) else { continue };
                if signatur_stemmer(oppsett, &data, &String::from_utf8_lossy(&sig)) {
                    if let Some(liste) = Liste::fra_json(&String::from_utf8_lossy(&data)) {
                        if beste.as_ref().is_none_or(|b| liste.signert > b.signert) {
                            beste = Some(liste);
                        }
                    }
                }
            }
            if lokal.is_some() {
                funn.push(match &beste {
                    Some(_) => tr!("Lista over sikrede år i regnskapsmappa var ikke signert med din nøkkel, og er byttet ut med den signerte lista fra lagringsstedene."),
                    None => tr!("Lista over sikrede år i regnskapsmappa er ikke signert med din nøkkel, og ingen lagringssteder har en signert liste. Ekorn stoler ikke på den."),
                });
            }
            beste.unwrap_or_else(|| Liste { konto: konto.clone(), ..Liste::default() })
        }
    }
}

/// Hvorfor et år som ikke er låst, ikke kopieres. Eieren skal aldri låse et år for å få en
/// kopi: låsen er for et år som er sendt inn, og skrives ikke på nytt.
pub fn ikke_laast(aar: i32) -> String {
    tr!("{aar} er ikke sendt inn og låst ennå, så Ekorn lager ingen kopi av det. Et år kopieres når det er sendt inn og låst, for da endres det ikke lenger. Til da er lagringsstedene klare, og du trenger ikke gjøre noe. Ingenting er endret.", aar)
}

/// Sikrer et låst år til alle lagrene, og leser hver kopi tilbake.
pub fn sikre_med(rot: &Path, oppsett: &Oppsett, konfig: &Konfig, lagre: &[Aapnet], aar: i32, i_dag: &str) -> Result<Vec<String>, String> {
    oppsett.sjekk(rot)?;
    if !er_laast(rot, aar) {
        return Err(ikke_laast(aar));
    }
    if lagre.is_empty() {
        return Err(tr!("Ingen lagringssteder er satt opp, så ingenting er sikret. Legg til minst tre (ekorn lager legg-til mappe <sti> --land NO)."));
    }
    let mangler = laas_filer_mangler(rot, aar)?;
    if !mangler.is_empty() {
        return Err(tr!("Disse filene står i låsen, men finnes ikke her: {filer}. Ingenting er sikret. Sikre året fra maskinen som har alle filene.", filer = mangler.join(", ")));
    }
    let liste = match les_liste(rot, oppsett) {
        Some((_, false)) => return Err(tr!("Lista over sikrede år er ikke signert med din nøkkel, så Ekorn bygger ikke videre på den. Kjør årskontrollen først (ekorn lager kontroller). Ingenting er sikret.")),
        Some((l, true)) => l,
        None => Liste { konto: konto(rot), ..Liste::default() },
    };
    let mut kontroll = Kontroll::les(rot);
    let laas_sha = sha256(&rot.join(aar.to_string()).join(LAASFIL))?;
    // Fortegnelsen i kopien viser året slik det sikres nå.
    let mut tenkt = liste.clone();
    tenkt.sett(Oppfoering { aar, fil: kopinavn(aar), lagre: lagre.iter().map(|l| l.plass.navn.clone()).collect(), tidspunkt: i_dag.into(), ..Oppfoering::default() });
    let (kryptert, mottakere) = lag_kopi(rot, oppsett, aar, &fortegnelse(rot, konfig, &tenkt, &kontroll, i_dag))?;
    let mut linjer = Vec::new();
    if oppsett.nokkel.exists() {
        let (_, funn, _) = sikre::les_kopi(&oppsett.nokkel, &kryptert)?;
        if !funn.is_empty() {
            return Err(tr!("Kopien kan ikke leses tilbake riktig, og er ikke lagt i noe lagringssted:\n  - {funn}", funn = funn.join("\n  - ")));
        }
    } else {
        linjer.push(tr!("Merk: nøkkelen {fil} finnes ikke på denne maskinen, så kopien er lest tilbake og sammenlignet, men ikke låst opp.", fil = oppsett.nokkel.display()));
    }
    let sha = s3::sha256_hex(&kryptert);
    let k = konto(rot);
    let (gode, feil) = legg_ut(lagre, &format!("{k}/{}", kopinavn(aar)), &kryptert, &sha);
    for (navn, e) in &feil {
        kontroll.meld_svikt(navn, i_dag, e);
        linjer.push(tr!("{navn}: fikk ikke lagt kopien der: {e}", navn, e));
    }
    if gode.is_empty() {
        kontroll.skriv(rot)?;
        return Err(tr!("Ingen lagringssteder tok imot kopien, så {aar} er ikke sikret. Ingenting er tapt: originalen ligger på maskinen din. Sjekk lagringsstedene og prøv igjen:\n  - {feil}", aar, feil = linjer.join("\n  - ")));
    }
    for g in &gode {
        kontroll.lagre.insert(g.clone(), (i_dag.into(), true));
        linjer.push(tr!("{navn}: kopien er lagt der, lest tilbake og stemmer.", navn = g));
    }
    let mut liste = liste;
    liste.konto = k.clone();
    liste.sett(Oppfoering { aar, fil: kopinavn(aar), sha256: sha, laas_sha256: laas_sha, lagre: gode.clone(), tidspunkt: i_dag.to_string(), mottakere });
    let (data, sig) = skriv_liste(rot, oppsett, &mut liste)?;
    for (navn, e) in legg_ut_liste(lagre, &k, &data, &sig) {
        kontroll.meld_svikt(&navn, i_dag, &e);
    }
    kontroll.aar.insert(aar, Aarssjekk { sjekket: gode.clone(), tapt: false, dato: i_dag.into() });
    kontroll.skriv(rot)?;
    // Kvitteringen `ekorn` ser etter, når to hele kopier finnes (som `ekorn sikre`).
    let kvittering = rot.join(SIKRING).join(format!("{aar}.json"));
    if gode.iter().map(|g| konfig.vekt(g)).sum::<usize>() >= 2 && !kvittering.exists() {
        let k = json!({"aar": aar, "sikret": i_dag, "fil": kopinavn(aar), "sha256": liste.finn(aar).map(|o| o.sha256.clone()), "laas_sha256": liste.finn(aar).map(|o| o.laas_sha256.clone()), "lagre": gode});
        fs::write(&kvittering, serde_json::to_string_pretty(&k).unwrap() + "\n").map_err(|e| e.to_string())?;
    }
    skriv_fortegnelse(rot, konfig, &liste, &kontroll, i_dag)?;
    let t = tilstand(Some(&(liste, true)), &kontroll, konfig, aar, dato(i_dag));
    linjer.push(tilstandstekst(aar, &t));
    if konfig.teller() < MINST {
        linjer.push(tr!("Bare {n} av minst {minst} lagringssteder er satt opp. Med så få kan ett forsvinne og et annet svikte før du merker det, og da er året tapt. Legg til et lagringssted til (ekorn lager legg-til).", n = konfig.plasser.len(), minst = MINST));
    }
    Ok(linjer)
}

pub fn sikre(rot: &Path, oppsett: &Oppsett, aar: i32, i_dag: &str) -> Result<Vec<String>, String> {
    let konfig = Konfig::les(oppsett)?;
    sikre_med(rot, oppsett, &konfig, &aapne(oppsett, &konfig), aar, i_dag)
}

/// Resultatet av årskontrollen.
#[derive(Clone, Debug, Default)]
pub struct Rapport {
    /// Det som ble gjort, linje for linje.
    pub linjer: Vec<String>,
    /// Det som var galt. Tom: alt var i orden.
    pub funn: Vec<String>,
    /// Hvor mange år som ble kontrollert. 0: ingen år er kopiert ennå.
    pub kontrollert: usize,
}

#[derive(PartialEq)]
enum Funnet {
    Hel,
    Mangler,
    Endret,
    Svarer(String),
}

/// Årskontrollen: henter hver kopi fra hvert lager, låser den opp, sjekker den mot den
/// signerte lista, og kopierer på nytt der den mangler eller er endret. Sletter ingenting.
pub fn kontroller_med(rot: &Path, oppsett: &Oppsett, konfig: &Konfig, lagre: &[Aapnet], i_dag: &str) -> Result<Rapport, String> {
    oppsett.sjekk(rot)?;
    let idag = dato(i_dag);
    let mut r = Rapport::default();
    let mut liste = gjeldende_liste(rot, oppsett, lagre, &mut r.funn);
    if liste.aar.is_empty() && r.funn.is_empty() {
        // Ingenting er kopiert: det er ingen kontroll, og den skrives ikke ned som en.
        r.linjer.push(tr!("Ingen år er kopiert ennå, så det er ingenting å kontrollere."));
        let laast = crate::laas::aarsmapper(rot).into_iter().find(|a| er_laast(rot, *a) && !kan_slettes(*a, idag));
        r.linjer.push(match laast {
            Some(aar) => tr!("{aar} er låst og kan kopieres nå (ekorn lager sikre {aar}).", aar),
            None => tr!("Den første kopien lages når et år er sendt inn og låst. Til da er lagringsstedene klare, og du trenger ikke gjøre noe."),
        });
        return Ok(r);
    }
    if !oppsett.nokkel.exists() {
        return Err(tr!("Årskontrollen låser opp hver kopi, og trenger nøkkelen {fil}. Den finnes ikke på denne maskinen. Ingenting er kontrollert. Legg nøkkelen tilbake fra gjenopprettingsarket eller passordbehandleren, og prøv igjen.", fil = oppsett.nokkel.display()));
    }
    let k = konto(rot);
    let mut kontroll = Kontroll::les(rot);
    kontroll.svikt.clear();
    // Lister i lagrene som ikke er eierens, nevnes: de erstattes under.
    for l in lagre {
        if let (Ok(Some(data)), sig) = (l.lager.hent(&format!("{k}/{LISTE}")), l.lager.hent(&format!("{k}/{LISTE}.sig"))) {
            let sig = sig.ok().flatten().map(|s| String::from_utf8_lossy(&s).into_owned()).unwrap_or_default();
            if !signatur_stemmer(oppsett, &data, &sig) {
                r.funn.push(tr!("Lista i {navn} er ikke signert med din nøkkel. Den er erstattet med den signerte.", navn = l.plass.navn));
            }
        }
    }
    let mut nye = Vec::new();
    for o in liste.aar.clone() {
        let aar = o.aar;
        if kan_slettes(aar, idag) {
            r.linjer.push(tilstandstekst(aar, &Tilstand::Utloept));
            continue;
        }
        let navn = format!("{k}/{}", o.fil);
        let mut funnet = Vec::new();
        let mut god: Option<Vec<u8>> = None;
        for l in lagre {
            let f = match l.lager.hent(&navn) {
                Err(e) => Funnet::Svarer(e),
                Ok(None) => Funnet::Mangler,
                Ok(Some(b)) if s3::sha256_hex(&b) != o.sha256 => Funnet::Endret,
                Ok(Some(b)) => match sikre::les_kopi(&oppsett.nokkel, &b) {
                    Ok((laas, f, _)) if f.is_empty() && laas == o.laas_sha256 => {
                        god.get_or_insert(b);
                        Funnet::Hel
                    }
                    _ => Funnet::Endret,
                },
            };
            funnet.push(f);
        }
        let mut oppf = o.clone();
        if god.is_none() {
            // Ingen hel kopi: originalen brukes, når den er den samme som ble sikret.
            let lokal = rot.join(aar.to_string()).join(LAASFIL);
            let original_hel = lokal.exists() && sha256(&lokal).ok().as_deref() == Some(o.laas_sha256.as_str()) && laas_filer_mangler(rot, aar).map(|m| m.is_empty()).unwrap_or(false) && crate::laas::kontroller(rot, false).0.iter().all(|f| !f.starts_with(&format!("{aar}")));
            if original_hel {
                let (b, m) = lag_kopi(rot, oppsett, aar, &fortegnelse(rot, konfig, &liste, &kontroll, i_dag))?;
                oppf.sha256 = s3::sha256_hex(&b);
                oppf.mottakere = m;
                god = Some(b);
                funnet.iter_mut().for_each(|f| if *f == Funnet::Hel { *f = Funnet::Endret });
                r.funn.push(tr!("Ingen lagringssteder hadde en hel kopi av {aar}. Ekorn laget en ny kopi fra originalen i regnskapsmappa.", aar));
            } else {
                r.funn.push(tr!("{aar} finnes ikke helt i noe lagringssted, og originalen er endret eller borte. Året kan være tapt. Snakk med regnskapsføreren.", aar));
                kontroll.aar.insert(aar, Aarssjekk { sjekket: Vec::new(), tapt: true, dato: i_dag.into() });
                continue;
            }
        }
        let god = god.expect("satt over");
        let mut hele = Vec::new();
        for (l, f) in lagre.iter().zip(funnet) {
            let lnavn = l.plass.navn.clone();
            match f {
                Funnet::Hel => {
                    hele.push(lnavn.clone());
                    kontroll.lagre.insert(lnavn, (i_dag.into(), true));
                }
                Funnet::Svarer(e) => {
                    r.funn.push(tr!("{navn} svarte ikke: {e}", navn = lnavn, e));
                    kontroll.lagre.insert(lnavn, (i_dag.into(), false));
                }
                f => {
                    let hva = if f == Funnet::Mangler { tr!("manglet") } else { tr!("var endret") };
                    let ut = legg_ut(std::slice::from_ref(l), &navn, &god, &oppf.sha256);
                    if ut.0.is_empty() {
                        let e = ut.1.first().map(|x| x.1.clone()).unwrap_or_default();
                        r.funn.push(tr!("Kopien av {aar} i {navn} {hva}, og kunne ikke erstattes: {e}", aar, navn = lnavn, hva, e));
                        kontroll.lagre.insert(lnavn, (i_dag.into(), false));
                    } else {
                        r.funn.push(tr!("Kopien av {aar} i {navn} {hva}. Den er erstattet med en hel kopi.", aar, navn = lnavn, hva));
                        hele.push(lnavn.clone());
                        kontroll.lagre.insert(lnavn, (i_dag.into(), true));
                    }
                }
            }
        }
        oppf.lagre = hele.clone();
        nye.push(oppf);
        kontroll.aar.insert(aar, Aarssjekk { sjekket: hele.clone(), tapt: false, dato: i_dag.into() });
        r.kontrollert += 1;
        let t = tilstand(Some(&(Liste { aar: vec![o.clone()], ..Liste::default() }, true)), &kontroll, konfig, aar, idag);
        r.linjer.push(tilstandstekst(aar, &t));
    }
    for o in nye {
        liste.sett(o);
    }
    liste.konto = k.clone();
    if !liste.aar.is_empty() {
        let (data, sig) = skriv_liste(rot, oppsett, &mut liste)?;
        for (navn, e) in legg_ut_liste(lagre, &k, &data, &sig) {
            r.funn.push(tr!("{navn} tok ikke imot lista over sikrede år: {e}", navn, e));
            kontroll.lagre.insert(navn, (i_dag.into(), false));
        }
    }
    if konfig.teller() < MINST {
        r.funn.push(tr!("Bare {n} av minst {minst} lagringssteder er satt opp. Med så få kan ett forsvinne og et annet svikte før du merker det, og da er året tapt. Legg til et lagringssted til (ekorn lager legg-til).", n = konfig.plasser.len(), minst = MINST));
    }
    if !r.funn.is_empty() && !kontroll.aar.values().any(|a| a.tapt) {
        r.linjer.push(tr!("Ingenting er tapt: originalen ligger på maskinen din, og hvert år finnes helt i minst ett lagringssted."));
    }
    kontroll.sist = Some(i_dag.into());
    kontroll.funn = r.funn.clone();
    kontroll.skriv(rot)?;
    skriv_fortegnelse(rot, konfig, &liste, &kontroll, i_dag)?;
    let neste = norsk(idag.checked_add_months(chrono::Months::new(12)).unwrap_or(idag));
    r.linjer.push(tr!("Resultatet står i {fil}. Neste årskontroll innen {neste}.", fil = FORTEGNELSE, neste));
    Ok(r)
}

pub fn kontroller(rot: &Path, oppsett: &Oppsett, i_dag: &str) -> Result<Rapport, String> {
    let konfig = Konfig::les(oppsett)?;
    let mut r = kontroller_med(rot, oppsett, &konfig, &aapne(oppsett, &konfig), i_dag)?;
    if r.kontrollert > 0 {
        // Stedene som er en Ekorn-påmelding, sier også når tjeneren sist tok sikkerhetskopi.
        r.linjer.extend(paamelding::kopilinjer(&konfig, &s3::Nett::default(), dato(i_dag)));
    }
    Ok(r)
}

/// Krypterer hvert sikret år på nytt til mottakerne eieren har godkjent i `mottakere.txt`
/// (når regnskapsføreren er lagt til eller fjernet), fra en hel kopi i et lager.
pub fn krypter_paa_nytt_med(rot: &Path, oppsett: &Oppsett, konfig: &Konfig, lagre: &[Aapnet], i_dag: &str) -> Result<Vec<String>, String> {
    oppsett.sjekk(rot)?;
    if !oppsett.nokkel.exists() {
        return Err(tr!("Nøkkelen {fil} finnes ikke på denne maskinen, så kopiene kan ikke låses opp og krypteres på nytt. Ingenting er endret.", fil = oppsett.nokkel.display()));
    }
    let mut liste = match les_liste(rot, oppsett) {
        Some((l, true)) => l,
        Some((_, false)) => return Err(tr!("Lista over sikrede år er ikke signert med din nøkkel. Kjør årskontrollen først (ekorn lager kontroller). Ingenting er endret.")),
        None => return Ok(vec![tr!("Ingen år er sikret til lagringsstedene ennå. Ingenting er endret.")]),
    };
    let mottakere = mottakere::godkjente(rot, oppsett)?;
    let k = konto(rot);
    let mut kontroll = Kontroll::les(rot);
    let mut linjer = Vec::new();
    for o in liste.aar.clone() {
        if kan_slettes(o.aar, dato(i_dag)) {
            continue;
        }
        let navn = format!("{k}/{}", o.fil);
        let tar = lagre.iter().find_map(|l| l.lager.hent(&navn).ok().flatten().filter(|b| s3::sha256_hex(b) == o.sha256).and_then(|b| sikre::les_kopi(&oppsett.nokkel, &b).ok()).filter(|(_, f, _)| f.is_empty()).map(|(_, _, tar)| tar));
        let Some(tar) = tar else {
            linjer.push(tr!("{aar}: fant ingen hel kopi å kryptere på nytt. Kjør ekorn lager kontroller.", aar = o.aar));
            continue;
        };
        let ny = sikre::krypter(&tar, &mottakere)?;
        let sha = s3::sha256_hex(&ny);
        let (gode, feil) = legg_ut(lagre, &navn, &ny, &sha);
        for (n, e) in &feil {
            kontroll.meld_svikt(n, i_dag, e);
        }
        if gode.is_empty() {
            linjer.push(tr!("{aar}: ingen lagringssteder tok imot den nye kopien. Den gamle ligger der fortsatt.", aar = o.aar));
            continue;
        }
        let aar = o.aar;
        liste.sett(Oppfoering { sha256: sha, lagre: gode.clone(), mottakere: mottakere.len(), ..o });
        kontroll.aar.insert(aar, Aarssjekk { sjekket: gode.clone(), tapt: false, dato: i_dag.into() });
        linjer.push(tr!("{aar}: kryptert på nytt til {n} nøkler, i {lagre}.", aar, n = mottakere.len(), lagre = gode.join(", ")));
    }
    let (data, sig) = skriv_liste(rot, oppsett, &mut liste)?;
    for (n, e) in legg_ut_liste(lagre, &k, &data, &sig) {
        kontroll.meld_svikt(&n, i_dag, &e);
    }
    kontroll.skriv(rot)?;
    skriv_fortegnelse(rot, konfig, &liste, &kontroll, i_dag)?;
    Ok(linjer)
}

pub fn krypter_paa_nytt(rot: &Path, oppsett: &Oppsett, i_dag: &str) -> Result<Vec<String>, String> {
    let konfig = Konfig::les(oppsett)?;
    krypter_paa_nytt_med(rot, oppsett, &konfig, &aapne(oppsett, &konfig), i_dag)
}

/// Sletter kopiene av et år, men først når oppbevaringstiden er ute.
pub fn rydd_med(rot: &Path, oppsett: &Oppsett, konfig: &Konfig, lagre: &[Aapnet], aar: i32, i_dag: &str) -> Result<Vec<String>, String> {
    oppsett.sjekk(rot)?;
    if !kan_slettes(aar, dato(i_dag)) {
        return Err(tr!("{aar} skal oppbevares til {til} (bokføringsloven § 13). Ekorn sletter ikke før det. Ingenting er slettet.", aar, til = norsk(oppbevares_til(aar))));
    }
    let mut liste = match les_liste(rot, oppsett) {
        Some((l, true)) => l,
        _ => return Err(tr!("Lista over sikrede år er ikke signert med din nøkkel. Ingenting er slettet. Kjør årskontrollen først (ekorn lager kontroller).")),
    };
    let k = konto(rot);
    let mut linjer = Vec::new();
    for l in lagre {
        match l.lager.slett(&format!("{k}/{}", kopinavn(aar))) {
            Ok(()) => linjer.push(tr!("{navn}: kopien av {aar} er slettet.", navn = l.plass.navn, aar)),
            Err(e) => linjer.push(format!("{}: {e}", l.plass.navn)),
        }
    }
    liste.aar.retain(|o| o.aar != aar);
    let (data, sig) = skriv_liste(rot, oppsett, &mut liste)?;
    legg_ut_liste(lagre, &k, &data, &sig);
    let mut kontroll = Kontroll::les(rot);
    kontroll.aar.remove(&aar);
    kontroll.skriv(rot)?;
    skriv_fortegnelse(rot, konfig, &liste, &kontroll, i_dag)?;
    Ok(linjer)
}

pub fn rydd(rot: &Path, oppsett: &Oppsett, aar: i32, i_dag: &str) -> Result<Vec<String>, String> {
    let konfig = Konfig::les(oppsett)?;
    rydd_med(rot, oppsett, &konfig, &aapne(oppsett, &konfig), aar, i_dag)
}

// ---------------------------------------------------------------------------------------
// Regnskapsføreren.

/// Legger til eller fjerner regnskapsføreren som mottaker i `mottakere.txt`, og signerer
/// lista med eierens nøkkel. Det er eierens handling, og nøkkelen vises.
pub fn regnskapsforer(rot: &Path, oppsett: &Oppsett, nokkel: &str, fjern: bool, i_dag: &str) -> Result<Vec<String>, String> {
    let nokkel = nokkel.trim();
    nokkel.parse::<age::x25519::Recipient>().map_err(|_| tr!("«{nokkel}» er ikke en offentlig age-nøkkel. Den begynner med age1. Regnskapsføreren lager den med ekorn ny-nokkel. Ingenting er endret.", nokkel))?;
    let fil = mottakere::FIL;
    let er_med = mottakere::les(rot).iter().any(|m| m.nokkel == nokkel);
    if fjern {
        if mottakere::eier(oppsett).as_deref() == Some(nokkel) {
            return Err(tr!("Det er din egen nøkkel. Uten den kan du ikke lese kopiene, så den fjernes ikke. Ingenting er endret."));
        }
        if !er_med {
            return Err(tr!("Nøkkelen står ikke i {fil}. Ingenting er endret.", fil));
        }
        mottakere::fjern(rot, oppsett, nokkel)?;
        return Ok(vec![
            tr!("Regnskapsføreren er fjernet fra {fil}. Nye kopier krypteres uten regnskapsføreren.", fil),
            tr!("En kopi regnskapsføreren allerede har hentet, kan ikke tas tilbake. Det kan ingen gjøre."),
            tr!("Kopiene som ligger i lagringsstedene nå, kan fortsatt leses med nøkkelen til regnskapsføreren til de er kryptert på nytt (ekorn lager regnskapsforer <nøkkel> --fjern --eldre)."),
        ]);
    }
    if er_med {
        return Ok(vec![tr!("Nøkkelen står allerede i {fil}. Ingenting er endret.", fil)]);
    }
    if mottakere::les(rot).is_empty() {
        return Err(tr!("Lag din egen nøkkel først (ekorn ny-nokkel), så du selv kan lese kopiene. Ingenting er endret."));
    }
    mottakere::legg_til(rot, oppsett, nokkel, &tr!("regnskapsfører, {dato}", dato = i_dag))?;
    Ok(vec![
        tr!("Regnskapsføreren er lagt til i {fil} med nøkkelen {nokkel}. Sjekk at det er den regnskapsføreren ga deg. Nye kopier kan leses av regnskapsføreren, men ikke endres uten at det oppdages: lista over kopiene og lista over mottakere er signert med din nøkkel.", fil, nokkel),
        tr!("Eldre år kan regnskapsføreren lese når de er kryptert på nytt (ekorn lager regnskapsforer <nøkkel> --eldre)."),
    ])
}

// ---------------------------------------------------------------------------------------
// Første gang, og det eieren kan stole på.

/// Stegene første gang. Høyst tre: velg hvor, prøv det, lag den første kopien.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Steg {
    /// Velg hvor kopiene skal ligge. `har` er hvor mange som er valgt.
    VelgSted { har: usize },
    /// Prøv lagringsstedet med en gang: skriv, les tilbake, lås opp og slett en prøvefil.
    Proev { navn: String },
    /// Lag den første kopien av et låst år.
    ForsteKopi { aar: i32 },
    /// Alt er på plass.
    Ferdig,
}

/// Hvor eieren står, regnet ut fra det som ligger på disk.
pub fn steg(rot: &Path, oppsett: &Oppsett, i_dag: NaiveDate) -> Steg {
    let konfig = Konfig::les(oppsett).unwrap_or_default();
    if konfig.plasser.is_empty() {
        return Steg::VelgSted { har: 0 };
    }
    let kontroll = Kontroll::les(rot);
    // Et sted som ikke er prøvd, prøves først. Et sted som har sviktet, prøves på nytt bare
    // når ingen andre virker: ellers står det som skal rettes, ved stedet.
    if let Some(p) = konfig.plasser.iter().find(|p| !kontroll.lagre.contains_key(&p.navn)) {
        return Steg::Proev { navn: p.navn.clone() };
    }
    let virker: usize = konfig.plasser.iter().filter(|p| kontroll.virker(&p.navn)).map(|p| konfig.vekt(&p.navn)).sum();
    if virker == 0 {
        return Steg::Proev { navn: konfig.plasser[0].navn.clone() };
    }
    let i_lista: BTreeSet<i32> = les_liste(rot, oppsett).map(|(l, _)| l.aar.iter().map(|o| o.aar).collect()).unwrap_or_default();
    if let Some(aar) = crate::laas::aarsmapper(rot).into_iter().find(|a| er_laast(rot, *a) && !i_lista.contains(a) && !kan_slettes(*a, i_dag)) {
        return Steg::ForsteKopi { aar };
    }
    if virker < MINST {
        return Steg::VelgSted { har: virker };
    }
    Steg::Ferdig
}

/// At det trengs minst tre lagringssteder, sagt med en gang så lenge det er færre.
pub fn minst_tekst(oppsett: &Oppsett) -> Option<String> {
    let (n, teller) = Konfig::les(oppsett).map(|k| (k.plasser.len(), k.teller())).unwrap_or((0, 0));
    (teller < MINST).then(|| tr!("Du trenger minst {minst} lagringssteder, så ett kan forsvinne uten at du mister noe. Du har {n}.", minst = MINST, n))
}

/// Stegets nummer (av tre), tittel og én setning.
pub fn stegtekst(s: &Steg) -> (usize, String, String) {
    match s {
        Steg::VelgSted { har: 0 } => (1, tr!("Velg hvor kopiene skal ligge"), tr!("Lim inn en invitasjon du har fått, velg en mappe som Jottacloud, Syncthing eller en USB-disk, eller legg inn en S3-lagring.")),
        Steg::VelgSted { har } => (1, tr!("Legg til et lagringssted til"), tr!("Du har {har} som virker, og trenger minst {minst}. Med tre kan ett forsvinne uten at du mister noe.", har, minst = MINST)),
        Steg::Proev { navn } => (2, tr!("Prøv {navn}", navn), tr!("Ekorn skriver en prøvefil, leser den tilbake, låser den opp og sletter den, så du vet at det virker.")),
        Steg::ForsteKopi { aar } => (3, tr!("Lag den første kopien"), tr!("Ekorn krypterer {aar} og legger en kopi i hvert lagringssted. Ingen kan lese den uten nøkkelen din.", aar)),
        Steg::Ferdig => (3, tr!("Lagringen er på plass"), tr!("Kontroller kopiene en gang i året. Ekorn minner deg på det, og sier fra hvis noe er galt.")),
    }
}

/// Prøver et lagringssted: skriver en kryptert prøvefil, leser den tilbake, låser den opp og
/// sletter den. Rører ingen kopier.
pub fn proev(rot: &Path, oppsett: &Oppsett, a: &Aapnet, i_dag: &str) -> Result<String, String> {
    let navn = a.plass.navn.clone();
    // Uten krypteringsnøkkelen prøves ingenting: stedet har ikke sviktet, og ingen kontaktes.
    if mangler_noekkel(rot, oppsett) {
        return Err(tr!("{navn} er ikke prøvd: krypteringsnøkkelen finnes ikke ennå. Ekorn prøver med den, så du vet at kopiene kan låses opp. Lag den med ekorn ny-nokkel, og prøv igjen (ekorn lager test {navn}). Ingenting er endret.", navn));
    }
    let mut kontroll = Kontroll::les(rot);
    let raad = match a.plass.slag {
        Slag::Mappe { .. } => tr!("Sjekk at disken er koblet til og at du kan skrive i mappa."),
        Slag::S3 { .. } => tr!("Sjekk nettet, adressen og nøkkelen, eller spør den som driver lagringsstedet."),
    };
    let resultat = (|| {
        // Prøvefila krypteres bare til din egen nøkkel: den skal bare vise at stedet virker.
        let mottakere = vec![mottakere::eier(oppsett).ok_or_else(|| tr!("nøkkelfila {fil} kan ikke leses", fil = oppsett.nokkel.display()))?];
        let innhold = format!("ekorn-test {i_dag} {}", std::process::id()).into_bytes();
        let kryptert = sikre::krypter(&innhold, &mottakere)?;
        let fil = format!("{}/ekorn-test.age", konto(rot));
        a.lager.legg(&fil, &kryptert)?;
        let tilbake = a.lager.hent(&fil)?.ok_or_else(|| tr!("prøvefila var borte da den ble lest tilbake"))?;
        if tilbake != kryptert {
            return Err(tr!("prøvefila som ble lest tilbake, er ikke den som ble skrevet"));
        }
        if sikre::dekrypter_med(&oppsett.nokkel, &tilbake)? != innhold {
            return Err(tr!("prøvefila kunne ikke låses opp riktig"));
        }
        // S3-lagring sletter Ekorn ikke i: der blir den lille prøvefila liggende, og skrives over neste gang.
        let _ = a.lager.slett(&fil);
        Ok(())
    })();
    match resultat {
        Ok(()) => {
            kontroll.lagre.insert(navn.clone(), (i_dag.into(), true));
            kontroll.skriv(rot)?;
            Ok(tr!("{navn} virker: Ekorn skrev en prøvefil, leste den tilbake og låste den opp.", navn))
        }
        Err(e) => {
            kontroll.lagre.insert(navn.clone(), (i_dag.into(), false));
            kontroll.skriv(rot)?;
            let e = med_punktum(&e);
            Err(tr!("{navn} virker ikke ennå: {e} Ingenting er tapt: originalen ligger på maskinen din. {raad}", navn, e, raad))
        }
    }
}

/// Mangler krypteringsnøkkelen (fra `ekorn ny-nokkel`), eller står den ikke i `mottakere.txt`?
pub fn mangler_noekkel(rot: &Path, oppsett: &Oppsett) -> bool {
    !oppsett.nokkel.exists() || mottakere::les(rot).is_empty()
}

/// Det som vises etter at et lagringssted er lagt til (legg-til og bli-med): resultatet av
/// prøven, eller, før krypteringsnøkkelen finnes, at den er neste steg. Da prøves ingenting.
pub fn etter_legg_til(rot: &Path, oppsett: &Oppsett, navn: &str, i_dag: &str) -> String {
    if mangler_noekkel(rot, oppsett) {
        return tr!("{navn} er lagt til. Neste steg er krypteringsnøkkelen: den låser kopiene, så bare du kan lese dem. Den er ikke det samme som passordet eller nøkkelen til selve lagringsstedet. Lag den med ekorn ny-nokkel, og prøv så lagringsstedet med ekorn lager test {navn}.", navn);
    }
    proev_navn(rot, oppsett, navn, i_dag).unwrap_or_else(|e| e)
}

pub fn proev_navn(rot: &Path, oppsett: &Oppsett, navn: &str, i_dag: &str) -> Result<String, String> {
    let konfig = Konfig::les(oppsett)?;
    let lagre = aapne(oppsett, &konfig);
    let a = lagre.iter().find(|a| a.plass.navn == navn).ok_or_else(|| tr!("Fant ikke lagringsstedet {navn}. Ingenting er endret.", navn))?;
    proev(rot, oppsett, a, i_dag)
}

/// Fargen et lagringssted vises med.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Farge {
    /// I orden, kontrollert innen et år.
    Gronn,
    /// Trenger en kontroll eller en kopi, men ingenting er galt.
    Gul,
    /// Svarte ikke, eller sviktet siden siste kontroll.
    Rod,
}

/// Det eieren gjør til slutt. Vinduet sier knappen, terminalen kommandoen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Handling {
    /// Prøv lagringsstedet (knappen «Prøv», `ekorn lager test <navn>`).
    Proev(String),
    /// Årskontrollen (knappen «Kontroller nå», `ekorn lager kontroller`).
    Kontroller,
}

impl Handling {
    pub fn vindu(&self) -> String {
        match self {
            Handling::Proev(_) => tr!("Trykk Prøv."),
            Handling::Kontroller => tr!("Trykk Kontroller nå."),
        }
    }

    pub fn terminal(&self) -> String {
        match self {
            Handling::Proev(navn) => tr!("Prøv det med ekorn lager test {navn}.", navn = navn),
            Handling::Kontroller => tr!("Kjør årskontrollen med ekorn lager kontroller."),
        }
    }
}

fn sammen(foer: Option<&String>, h: &str) -> String {
    match foer {
        Some(f) => format!("{f} {h}"),
        None => h.to_string(),
    }
}

/// Et lagringssted slik eieren ser det: farge, når det sist ble sjekket, og hva som må gjøres.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plasstatus {
    pub navn: String,
    pub farge: Farge,
    pub dato: Option<String>,
    pub tekst: String,
    /// Hva som må rettes før handlingen, når det ikke er grønt.
    pub gjor: Option<String>,
    /// Handlingen til slutt, når det ikke er grønt.
    pub handling: Option<Handling>,
}

impl Plasstatus {
    /// Hva eieren gjør, slik vinduet sier det.
    pub fn hva_vindu(&self) -> Option<String> {
        self.handling.as_ref().map(|h| sammen(self.gjor.as_ref(), &h.vindu()))
    }

    /// Hva eieren gjør, slik terminalen sier det.
    pub fn hva_terminal(&self) -> Option<String> {
        self.handling.as_ref().map(|h| sammen(self.gjor.as_ref(), &h.terminal()))
    }
}

/// Når et år ikke kan hentes tilbake: hva som er galt, og handlingen som hjelper.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stopp {
    pub tekst: String,
    pub handling: Option<Handling>,
}

impl Stopp {
    pub fn vindu(&self) -> String {
        self.handling.as_ref().map_or_else(|| self.tekst.clone(), |h| format!("{} {}", self.tekst, h.vindu()))
    }

    pub fn terminal(&self) -> String {
        self.handling.as_ref().map_or_else(|| self.tekst.clone(), |h| format!("{} {}", self.tekst, h.terminal()))
    }
}

impl From<String> for Stopp {
    fn from(tekst: String) -> Self {
        Stopp { tekst, handling: None }
    }
}

/// Fargen og teksten for hvert lagringssted.
pub fn plasstatus(rot: &Path, oppsett: &Oppsett, i_dag: NaiveDate) -> Vec<Plasstatus> {
    let konfig = Konfig::les(oppsett).unwrap_or_default();
    let kontroll = Kontroll::les(rot);
    let liste = les_liste(rot, oppsett).map(|(l, _)| l).unwrap_or_default();
    let aarene: Vec<i32> = liste.aar.iter().map(|o| o.aar).filter(|a| !kan_slettes(*a, i_dag)).collect();
    konfig
        .plasser
        .iter()
        .map(|p| {
            let navn = p.navn.clone();
            let sviktet = kontroll.svikt.iter().find(|s| s.lager == navn);
            let kontakt = kontroll.lagre.get(&navn).cloned();
            let sist = kontakt.as_ref().map(|(d, _)| d.clone());
            let raad = match p.slag {
                Slag::Mappe { .. } => tr!("Koble til disken, eller sjekk at mappa finnes."),
                Slag::S3 { .. } => tr!("Sjekk nettet, eller spør den som driver lagringsstedet."),
            };
            // Har ingen år kopier ennå, er det prøven som viser at stedet virker igjen.
            let paa_nytt = if aarene.is_empty() { Handling::Proev(navn.clone()) } else { Handling::Kontroller };
            if let Some(s) = sviktet {
                let d = norsk(dato(&s.dato));
                return Plasstatus { navn, farge: Farge::Rod, dato: sist.clone(), tekst: tr!("Sviktet {d}.", d), gjor: Some(raad), handling: Some(paa_nytt) };
            }
            match kontakt {
                None => Plasstatus { navn: navn.clone(), farge: Farge::Gul, dato: sist.clone(), tekst: tr!("Ikke prøvd ennå."), gjor: None, handling: Some(Handling::Proev(navn)) },
                Some((d, false)) => {
                    let d = norsk(dato(&d));
                    Plasstatus { navn, farge: Farge::Rod, dato: sist.clone(), tekst: tr!("Svarte ikke {d}.", d), gjor: Some(raad), handling: Some(paa_nytt) }
                }
                Some((d, true)) => {
                    let mangler: Vec<String> = aarene.iter().filter(|a| !kontroll.aar.get(a).is_some_and(|s| s.sjekket.contains(&navn))).map(|a| a.to_string()).collect();
                    let gammel = dato(&d).checked_add_months(chrono::Months::new(12)).is_some_and(|f| f < i_dag);
                    let dn = norsk(dato(&d));
                    if !mangler.is_empty() {
                        Plasstatus { navn, farge: Farge::Gul, dato: sist.clone(), tekst: tr!("Mangler kopi av {aar}.", aar = mangler.join(", ")), gjor: Some(tr!("Årskontrollen kopierer den dit.")), handling: Some(Handling::Kontroller) }
                    } else if gammel {
                        Plasstatus { navn, farge: Farge::Gul, dato: sist.clone(), tekst: tr!("Sist kontrollert {d}, for over et år siden.", d = dn), gjor: None, handling: Some(Handling::Kontroller) }
                    } else {
                        Plasstatus { navn, farge: Farge::Gronn, dato: sist.clone(), tekst: tr!("I orden, kontrollert {d}.", d = dn), gjor: None, handling: None }
                    }
                }
            }
        })
        .collect()
}

/// Én linje som sier hvor trygt regnskapet er, slik eieren forstår det.
pub fn sammendrag(rot: &Path, oppsett: &Oppsett, i_dag: NaiveDate) -> String {
    let status = plasstatus(rot, oppsett, i_dag);
    let liste = les_liste(rot, oppsett);
    let lese = mottakere::hvem_kan_lese(rot, oppsett);
    if status.is_empty() {
        return tr!("Ingen kopier ennå. Velg hvor de skal ligge.");
    }
    if liste.as_ref().is_none_or(|(l, _)| l.aar.is_empty()) {
        // Bare steder der siste prøve gikk bra, er klare.
        let kontroll = Kontroll::les(rot);
        let konfig = Konfig::les(oppsett).unwrap_or_default();
        let n = konfig.plasser.len();
        let ok = konfig.plasser.iter().filter(|p| kontroll.virker(&p.navn)).count();
        let uproevd = konfig.plasser.iter().filter(|p| !kontroll.lagre.contains_key(&p.navn)).count();
        let feil = n - ok - uproevd;
        let ingen = tr!("Ingen år er kopiert ennå.");
        if ok == n {
            return format!("{} {ingen}", if n == 1 { tr!("Lagringsstedet er klart.") } else { tr!("{n} lagringssteder er klare.", n) });
        }
        if uproevd == n {
            return format!("{} {ingen}", if n == 1 { tr!("Lagringsstedet er lagt til, men ikke prøvd ennå.") } else { tr!("{n} lagringssteder er lagt til, men ikke prøvd ennå.", n) });
        }
        let mut deler = vec![tr!("{ok} av {n} lagringssteder er klare.", ok, n)];
        match feil {
            0 => {}
            1 => deler.push(tr!("Ett virker ikke.")),
            _ => deler.push(tr!("{feil} virker ikke.", feil)),
        }
        match uproevd {
            0 => {}
            1 => deler.push(tr!("Ett er ikke prøvd ennå.")),
            _ => deler.push(tr!("{n} er ikke prøvd ennå.", n = uproevd)),
        }
        deler.push(ingen);
        return deler.join(" ");
    }
    if let Some((_, false)) = liste {
        return tr!("Lista over kopiene er ikke signert med din nøkkel, og kan være endret av andre. Kjør årskontrollen: den henter den signerte lista igjen (ekorn lager kontroller).");
    }
    let gronne: Vec<&Plasstatus> = status.iter().filter(|s| s.farge == Farge::Gronn).collect();
    let n = status.len();
    if gronne.len() == n {
        let eldst = gronne.iter().filter_map(|s| s.dato.as_deref()).map(dato).min().map(norsk).unwrap_or_default();
        if n == 1 {
            return format!("{} {lese}", tr!("Én kopi, kontrollert {dato}, hos et lagringssted som tar sin egen sikkerhetskopi.", dato = eldst));
        }
        return format!("{} {lese}", tr!("{n} kopier, alle kontrollert {dato}.", n, dato = eldst));
    }
    let ok = gronne.len();
    format!("{} {lese}", tr!("{ok} av {n} kopier er i orden. Se under hva som trengs.", ok, n))
}

/// Henter et år tilbake: henter en hel kopi (sjekket mot den signerte lista), låser den opp
/// og pakker den ut. Uten `til` er det en prøve: kopien pakkes ut i en midlertidig mappe bare
/// eieren kan lese, og den slettes igjen. Med `til` lages den mappa (bare lesbar for eieren),
/// og filene blir liggende der; finnes den fra før, stopper Ekorn. Skriver ingenting i
/// regnskapsmappa. Gir (mappa filene ligger i, når de ble liggende, filene, lagringsstedet).
pub fn hent_tilbake_med(rot: &Path, oppsett: &Oppsett, lagre: &[Aapnet], aar: i32, til: Option<&Path>) -> Result<(Option<PathBuf>, Vec<String>, String), Stopp> {
    let ingen = || Stopp { tekst: tr!("Fant ingen hel kopi av {aar} å hente. Ingenting er endret, og originalen ligger fortsatt på maskinen din.", aar), handling: Some(Handling::Kontroller) };
    // Er året aldri kopiert, er det ingenting å kontrollere heller: si hvorfor i stedet.
    let aldri = || Stopp {
        tekst: if crate::laas::er_laast(rot, aar) {
            tr!("{aar} er ikke kopiert ennå. Lag kopiene nå (ekorn lager sikre {aar}). Originalen ligger fortsatt på maskinen din.", aar)
        } else {
            tr!("{aar} er ikke kopiert ennå: et år kopieres når det er sendt inn og låst. Originalen ligger på maskinen din, og ingenting er endret.", aar)
        },
        handling: None,
    };
    let Some((liste, true)) = les_liste(rot, oppsett) else { return Err(aldri()) };
    let o = liste.finn(aar).ok_or_else(aldri)?;
    let fil = format!("{}/{}", konto(rot), o.fil);
    for l in lagre {
        let Ok(Some(b)) = l.lager.hent(&fil) else { continue };
        if s3::sha256_hex(&b) != o.sha256 {
            continue;
        }
        let Ok((_, funn, tar)) = sikre::les_kopi(&oppsett.nokkel, &b) else { continue };
        if !funn.is_empty() {
            continue;
        }
        let filer = match til {
            Some(til) => {
                privat::ny_mappe(til)?;
                let mappe = sikre::pakk_ut_data(&tar, til).map_err(|_| ingen())?;
                crate::laas::filer_i_aar(&mappe)
            }
            None => {
                // Prøven: den opplåste kopien blir ikke liggende igjen.
                let tmp = privat::midlertidig()?;
                let mappe = sikre::pakk_ut_data(&tar, tmp.path()).map_err(|_| ingen())?;
                crate::laas::filer_i_aar(&mappe)
            }
        };
        return Ok((til.map(Path::to_path_buf), filer, l.plass.navn.clone()));
    }
    Err(ingen())
}

pub fn hent_tilbake(rot: &Path, oppsett: &Oppsett, aar: i32, til: Option<&Path>) -> Result<(Option<PathBuf>, Vec<String>, String), Stopp> {
    let konfig = Konfig::les(oppsett)?;
    hent_tilbake_med(rot, oppsett, &aapne(oppsett, &konfig), aar, til)
}

/// Mappa gjenopprettingsarket legges i når eieren ikke velger: hjemmemappa, der eieren finner
/// det igjen. Den midlertidige mappa kan tømmes når som helst.
pub fn standardmappe_for_ark() -> Option<PathBuf> {
    privat::hjem().ok().filter(|h| h.is_dir())
}

/// Den offentlige delen av signeringsnøkkelen (hex), regnet ut fra den hemmelige.
pub fn signering_offentlig(oppsett: &Oppsett) -> Option<String> {
    signeringsnokkel(oppsett, false).ok().flatten().map(|n| hex(n.verifying_key().as_bytes()))
}

/// Den offentlige signeringsnøkkelen som PEM, slik `openssl pkeyutl -verify` leser den.
fn signering_pem(oppsett: &Oppsett) -> Option<String> {
    use base64::Engine;
    let n = signeringsnokkel(oppsett, false).ok().flatten()?;
    // SubjectPublicKeyInfo for Ed25519 (RFC 8410): et fast hode og de 32 bytene.
    let mut der = vec![0x30, 0x2a, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x03, 0x21, 0x00];
    der.extend_from_slice(n.verifying_key().as_bytes());
    Some(format!("-----BEGIN PUBLIC KEY-----\n{}\n-----END PUBLIC KEY-----", base64::engine::general_purpose::STANDARD.encode(der)))
}

/// Skriver gjenopprettingsarket: nøkkelen og hvordan et år hentes tilbake uten Ekorn. Det
/// legges i `til` (appen sender hjemmemappa når eieren ikke velger), ellers i hjemmemappa, aldri i regnskapsmappa (den kan
/// ligge i git), og bare eieren kan lese det. Gir stien. Selve nøkkelen vises aldri på skjermen.
pub fn gjenopprettingsark(rot: &Path, oppsett: &Oppsett, i_dag: &str, til: Option<&Path>) -> Result<PathBuf, String> {
    let r = rot.canonicalize().unwrap_or_else(|_| rot.to_path_buf());
    let mappe = match til {
        Some(m) => {
            if !m.is_dir() {
                return Err(tr!("Fant ikke mappa {sti}. Lag den, eller velg en annen. Ingenting er skrevet.", sti = m.display()));
            }
            m.canonicalize().unwrap_or_else(|_| m.to_path_buf())
        }
        // Aldri i den delte midlertidige mappa: der kan andre brukere se og lage filer.
        None => privat::hjem()?,
    };
    if mappe.starts_with(&r) {
        return Err(tr!("Gjenopprettingsarket har den hemmelige nøkkelen din, og skal ikke ligge i regnskapsmappa: den kan havne i git. Velg en mappe utenfor, for eksempel ~/Dokumenter. Ingenting er skrevet."));
    }
    let nokkel = fs::read_to_string(&oppsett.nokkel).map_err(|_| tr!("Nøkkelen din finnes ikke ennå. Lag den først (ekorn ny-nokkel)."))?;
    let hemmelig = nokkel.lines().map(str::trim).find(|l| l.starts_with("AGE-SECRET-KEY-")).ok_or_else(|| tr!("Fant ikke nøkkelen i {fil}.", fil = oppsett.nokkel.display()))?;
    let offentlig = mottakere::offentlig_fra_hemmelig(&nokkel).unwrap_or_default();
    let signering = signeringsnokkel(oppsett, false)?.map(|n| hex(&n.to_bytes()));
    let konfig = Konfig::les(oppsett).unwrap_or_default();
    let navn = crate::kjerne::selskapsnavn(rot).unwrap_or_else(|| "Selskapet".into());
    let dato = norsk(dato(i_dag));
    let mut ut = format!("# {}\n\n{}\n\n", tr!("Gjenopprettingsark for {navn}", navn), tr!("Skrevet {dato}. Skriv det ut, og legg det et trygt sted, adskilt fra maskinen. Slett fila etterpå.", dato));
    ut += &format!("{}\n\n", tr!("Mister du maskinen, er dette alt du trenger for å lese kopiene. Mister du arket og maskinen, kan ingen lese dem: heller ikke Ekorn."));
    ut += &format!("## {}\n\n    {hemmelig}\n\n{}\n\n", tr!("Nøkkelen din"), tr!("Offentlig del (ikke hemmelig): {offentlig}", offentlig));
    if let Some(s) = signering {
        ut += &format!("## {}\n\n{}\n\n    {s}\n\n", tr!("Signeringsnøkkelen"), tr!("Brukes til å signere lista over kopiene. Legg den i lager-signering.txt i konfigurasjonsmappa på en ny maskin."));
        let (o, pem) = (signering_offentlig(oppsett).unwrap_or_default(), signering_pem(oppsett).unwrap_or_default());
        ut += &format!("{}\n\n    {o}\n\n{}\n\n", tr!("Offentlig del (ikke hemmelig), som viser at en liste over kopiene er din:"), tr!("Den samme som PEM, til openssl (lagre den som signering.pem):"));
        ut += &pem.lines().map(|l| format!("    {l}\n")).collect::<String>();
        ut += "\n";
    }
    ut += &format!("## {}\n\n", tr!("Hvor kopiene ligger"));
    for p in &konfig.plasser {
        ut += &format!("- {}: {} ({})\n", p.navn, p.hvor(), landnavn(&p.land));
    }
    ut += &format!("\n{}\n\n", tr!("Kopiene ligger i mappa `{mappe}` på hvert lagringssted, en fil per år: `<år>.tar.gz.age`.", mappe = konto(rot)));
    ut += &format!(
        "## {}\n\n1. {}\n2. {}\n3. {}\n4. {}\n5. {}\n6. {}\n\n{}\n\n{}\n",
        tr!("Hente et år tilbake uten Ekorn"),
        tr!("Skriv nøkkelen over i en fil, `nokkel.txt`."),
        tr!("Hent `2025.tar.gz.age` (eller året du trenger), `lager.json` og `lager.json.sig` fra samme mappe i et lagringssted."),
        tr!("Sjekk at lista er din: lagre den offentlige signeringsnøkkelen over som `signering.pem`, og kjør `xxd -r -p lager.json.sig > lager.sig.bin` og `openssl pkeyutl -verify -pubin -inkey signering.pem -rawin -in lager.json -sigfile lager.sig.bin`. Det skal stå «Signature Verified Successfully»."),
        tr!("Sjekk at kopien er den som står i lista: `sha256sum 2025.tar.gz.age` skal gi det samme som `sha256` for 2025 i `lager.json`."),
        tr!("Stemmer ikke en av dem, er kopien eller lista ikke din: bruk en kopi fra et annet lagringssted."),
        tr!("Kjør `age -d -i nokkel.txt 2025.tar.gz.age | tar xz`. Programmet age finnes på age-encryption.org."),
        tr!("Kopien er kryptert, men age viser ikke hvem som laget den. Det er lista med signaturen din som viser at den er din."),
        tr!("Med Ekorn: legg nøkkelen i `~/.config/ekorn/nokkel.txt` og signeringsnøkkelen i `~/.config/ekorn/lager-signering.txt`, og kjør `ekorn les-kopi 2025.tar.gz.age`. Ekorn sjekker kopien mot den signerte lista før den låses opp.")
    );
    let fil = mappe.join(format!("ekorn-gjenopprettingsark-{}.md", konto(rot).replace('/', "-")));
    privat::skriv(&fil, ut.as_bytes(), false)?;
    Ok(fil)
}
