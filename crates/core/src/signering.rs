//! Eierens signeringsnøkkel (`lager-signering.txt`), og det denne maskinen husker om det den
//! har signert (`signert.json` i konfigurasjonsmappa, aldri i regnskapsmappa).
//!
//! Den som kan skrive i regnskapsmappa eller i et lagringssted, kan ta bort en signatur eller
//! legge tilbake en eldre liste. Det kan ingen signatur vise. Derfor husker maskinen, per
//! selskap, når lista over kopiene sist ble signert, og hvilke låser som var signert.
//!
//! Er signeringsnøkkelen borte, lager Ekorn ikke en ny i det stille: da ville alt eieren har
//! signert før, sett ut som om noen andre hadde skrevet det. Eieren kan alltid lage en ny selv
//! (`ekorn lager signering ny`).

use std::fs;
use std::path::Path;

use chrono::NaiveDate;
use ed25519_dalek::{Signature, SigningKey, Verifier, VerifyingKey};
use serde_json::{json, Value};

use crate::lager::{fra_hex, hex, konto, Oppsett};
use crate::{laas, privat, tr};

pub const FIL: &str = "lager-signering.txt";
const HUSKET: &str = "signert.json";

/// Eierens signeringsnøkkel, når den finnes på denne maskinen.
pub(crate) fn nokkel(oppsett: &Oppsett) -> Result<Option<SigningKey>, String> {
    let fil = oppsett.mappe.join(FIL);
    if !fil.exists() {
        return Ok(None);
    }
    privat::sjekk_bare_eier(&fil)?;
    let t = fs::read_to_string(&fil).map_err(|e| tr!("Kunne ikke lese {fil}: {e}", fil = fil.display(), e))?;
    let linje = t.lines().map(str::trim).find(|l| !l.is_empty() && !l.starts_with('#')).unwrap_or("");
    let frø: [u8; 32] = fra_hex(linje).and_then(|b| b.try_into().ok()).ok_or_else(|| tr!("{fil} er ikke en signeringsnøkkel Ekorn kan lese. Flytt den ikke: uten den kan lista over sikrede år ikke signeres.", fil = fil.display()))?;
    Ok(Some(SigningKey::from_bytes(&frø)))
}

/// Nøkkelen det signeres med. Den lages første gang, men ikke når noe alt er signert: da er
/// den som ble brukt, borte.
pub(crate) fn nokkel_eller_ny(rot: &Path, oppsett: &Oppsett) -> Result<SigningKey, String> {
    if let Some(n) = nokkel(oppsett)? {
        return Ok(n);
    }
    if har_signert(rot, oppsett) {
        return Err(tr!("Signeringsnøkkelen din ({fil}) finnes ikke på denne maskinen, men noe er alt signert med den. Legg den tilbake fra gjenopprettingsarket. Har du den ikke lenger, lag en ny i en terminal: ekorn lager signering ny. Ingenting er signert.", fil = oppsett.mappe.join(FIL).display()));
    }
    lag(oppsett)
}

fn lag(oppsett: &Oppsett) -> Result<SigningKey, String> {
    let nokkel = SigningKey::generate(&mut rand::rngs::OsRng);
    let innhold = format!(
        "# Ekorns signeringsnøkkel for lista over sikrede år. Laget {}. Del den aldri.\n# offentlig: {}\n{}\n",
        crate::i_dag(),
        hex(nokkel.verifying_key().as_bytes()),
        hex(&nokkel.to_bytes())
    );
    privat::skriv(&oppsett.mappe.join(FIL), innhold.as_bytes(), true)?;
    Ok(nokkel)
}

/// Eieren lager en ny signeringsnøkkel fordi den forrige er borte. En som finnes, står.
pub fn ny(oppsett: &Oppsett) -> Result<String, String> {
    if oppsett.mappe.join(FIL).exists() {
        return Err(tr!("{fil} finnes allerede. Ekorn skriver aldri over en nøkkel, så ingenting er endret.", fil = oppsett.mappe.join(FIL).display()));
    }
    lag(oppsett).map(|n| hex(n.verifying_key().as_bytes()))
}

/// Er noe signert i regnskapsmappa, eller fra denne maskinen?
fn har_signert(rot: &Path, oppsett: &Oppsett) -> bool {
    let i_sikring = fs::read_dir(rot.join("sikring")).into_iter().flatten().flatten().any(|e| e.path().extension().is_some_and(|x| x == "sig"));
    i_sikring
        || rot.join(crate::mottakere::SIGNATUR).exists()
        || laas::aarsmapper(rot).iter().any(|a| rot.join(a.to_string()).join(laas::LAASSIGNATUR).exists())
        || oppsett.mappe.join(HUSKET).exists()
        || oppsett.mappe.join(crate::mottakere::GODKJENT).exists()
}

/// Mangler nøkkelen til det som er signert?
pub fn mangler(rot: &Path, oppsett: &Oppsett) -> bool {
    !oppsett.mappe.join(FIL).exists() && har_signert(rot, oppsett)
}

/// Dagen nøkkelen ble laget, slik den står i fila. `None` når den er skrevet av fra arket.
pub(crate) fn laget(oppsett: &Oppsett) -> Option<NaiveDate> {
    let t = fs::read_to_string(oppsett.mappe.join(FIL)).ok()?;
    let etter = t.lines().next()?.split_once("Laget ")?.1;
    NaiveDate::parse_from_str(etter.get(..10)?, "%Y-%m-%d").ok()
}

/// En offentlig signeringsnøkkel skrevet i hex.
pub(crate) fn les_offentlig(s: &str) -> Option<VerifyingKey> {
    VerifyingKey::from_bytes(&fra_hex(s)?.try_into().ok()?).ok()
}

/// Er `sig` (hex) signaturen på `melding` med denne nøkkelen?
pub(crate) fn stemmer(nokkel: &VerifyingKey, melding: &[u8], sig: &str) -> bool {
    fra_hex(sig).and_then(|b| <[u8; 64]>::try_from(b).ok()).is_some_and(|b| nokkel.verify(melding, &Signature::from_bytes(&b)).is_ok())
}

// ---------------------------------------------------------------------------------------
// Det maskinen husker.

fn husket(oppsett: &Oppsett) -> Value {
    fs::read_to_string(oppsett.mappe.join(HUSKET)).ok().and_then(|t| serde_json::from_str(&t).ok()).filter(Value::is_object).unwrap_or_else(|| json!({}))
}

fn husk(rot: &Path, oppsett: &Oppsett, felt: &str, verdi: Value) -> Result<(), String> {
    let mut v = husket(oppsett);
    let selskap = &mut v[konto(rot)];
    if !selskap.is_object() {
        *selskap = json!({});
    }
    if selskap[felt] == verdi {
        return Ok(());
    }
    selskap[felt] = verdi;
    privat::skriv(&oppsett.mappe.join(HUSKET), (serde_json::to_string_pretty(&v).unwrap_or_default() + "\n").as_bytes(), false)
}

/// Tidspunktet lista over kopiene sist ble signert på denne maskinen.
pub(crate) fn liste_sist(rot: &Path, oppsett: &Oppsett) -> Option<String> {
    husket(oppsett)[konto(rot)]["liste"].as_str().map(str::to_string)
}

pub(crate) fn husk_liste(rot: &Path, oppsett: &Oppsett, signert: &str) -> Result<(), String> {
    husk(rot, oppsett, "liste", json!(signert))
}

/// Det siste gjenopprettingsarket: signeringsnøkkelen og S3-stedene som sto på det.
pub(crate) fn husk_ark(rot: &Path, oppsett: &Oppsett, innhold: &Value) -> Result<(), String> {
    husk(rot, oppsett, "ark", innhold.clone())
}

pub(crate) fn sist_ark(rot: &Path, oppsett: &Oppsett) -> Value {
    husket(oppsett)[konto(rot)]["ark"].clone()
}

/// En lås maskinen har sett signert, eller som eieren har godtatt slik den står.
pub(crate) struct HusketLaas {
    pub sha256: String,
    /// Var den signert? Usann når eieren har godtatt låsen uten en signatur Ekorn kan sjekke.
    pub signert: bool,
}

pub(crate) fn laas(rot: &Path, oppsett: &Oppsett, aar: i32) -> Option<HusketLaas> {
    let v = &husket(oppsett)[konto(rot)][format!("laas-{aar}")];
    Some(HusketLaas { sha256: v["sha256"].as_str()?.to_string(), signert: v["signert"].as_bool()? })
}

pub(crate) fn husk_laas(rot: &Path, oppsett: &Oppsett, aar: i32, l: &HusketLaas) -> Result<(), String> {
    husk(rot, oppsett, &format!("laas-{aar}"), json!({"sha256": l.sha256, "signert": l.signert}))
}
