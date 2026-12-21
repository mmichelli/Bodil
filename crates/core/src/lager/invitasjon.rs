//! Invitasjonen til et S3-lager en av oss driver for venner (docs/lager-drift.md).
//!
//! Én linje: `ekorn-lager:` + base64url av en liten JSON + `.` + åtte tegn sjekksum (de fire
//! første bytene av SHA-256 over det som står foran, i hex). Sjekksummen fanger en skrivefeil
//! eller en kode som er kuttet når den limes inn. Koden inneholder den hemmelige nøkkelen og
//! er et passord: den vises bare én gang, hos den som lager den.

use base64::Engine;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use super::Hemmelig;
use crate::tr;

pub const PREFIKS: &str = "ekorn-lager:";

/// Det en invitasjon inneholder.
#[derive(Clone, Debug)]
pub struct Invitasjon {
    pub navn: String,
    pub endpoint: String,
    pub bucket: String,
    pub region: String,
    pub nokkel_id: String,
    pub hemmelig: Hemmelig,
    pub land: String,
    /// Hvem som driver lageret, og hvordan de nås.
    pub drift: String,
}

fn sjekksum(s: &str) -> String {
    Sha256::digest(s.as_bytes())[..4].iter().map(|b| format!("{b:02x}")).collect()
}

/// Lager koden. Vis den én gang, og skriv den aldri til en fil eller logg.
pub fn lag(inv: &Invitasjon) -> String {
    let v = json!({
        "v": 1, "navn": inv.navn, "endpoint": inv.endpoint, "bucket": inv.bucket, "region": inv.region,
        "nokkel_id": inv.nokkel_id, "hemmelig": inv.hemmelig.avslor(), "land": inv.land, "drift": inv.drift,
    });
    let data = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(v.to_string());
    let foran = format!("{PREFIKS}{data}");
    format!("{foran}.{}", sjekksum(&foran))
}

/// Leser en kode. Mellomrom og linjeskift (fra innliming) tas bort. Feilmeldingen gjengir
/// aldri koden.
pub fn les(kode: &str) -> Result<Invitasjon, String> {
    let kode: String = kode.chars().filter(|c| !c.is_whitespace()).collect();
    let feil = || tr!("Koden er ikke en invitasjon Ekorn kan lese. Be den som driver lagringsstedet, om koden på nytt, og lim den inn uten endringer. Ingenting er endret.");
    let Some(rest) = kode.strip_prefix(PREFIKS) else { return Err(feil()) };
    let Some((data, sum)) = rest.rsplit_once('.') else { return Err(feil()) };
    if sjekksum(&format!("{PREFIKS}{data}")) != sum.to_lowercase() {
        return Err(tr!("Koden har en skrivefeil eller er ikke hel. Lim den inn på nytt, helst kopiert, ikke skrevet av. Ingenting er endret."));
    }
    let tekst = base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(data).map_err(|_| feil())?;
    let v: Value = serde_json::from_slice(&tekst).map_err(|_| feil())?;
    if v["v"].as_i64() != Some(1) {
        return Err(tr!("Invitasjonen er laget av en nyere Ekorn. Oppdater Ekorn og prøv igjen. Ingenting er endret."));
    }
    let s = |n: &str| v[n].as_str().unwrap_or_default().trim().to_string();
    // Navnet og hvem som driver, vises og havner i fortegnelsen. Resten er ett ord hver.
    let tekst = |n: &str| crate::paa_en_linje(&s(n), 200);
    if ["endpoint", "bucket", "region", "nokkel_id", "hemmelig", "land"].iter().any(|n| s(n).len() > 300 || !s(n).chars().all(|c| c.is_ascii_graphic() && c != '|')) {
        return Err(feil());
    }
    let inv = Invitasjon { navn: tekst("navn"), endpoint: s("endpoint"), bucket: s("bucket"), region: s("region"), nokkel_id: s("nokkel_id"), hemmelig: Hemmelig::ny(s("hemmelig")), land: s("land"), drift: tekst("drift") };
    if inv.endpoint.is_empty() || inv.bucket.is_empty() || inv.nokkel_id.is_empty() || inv.hemmelig.avslor().is_empty() || inv.land.is_empty() {
        return Err(feil());
    }
    Ok(inv)
}
