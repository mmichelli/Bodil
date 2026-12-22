//! Hvem kopiene krypteres til: nøklene i `mottakere.txt` i regnskapsmappa, godkjent av eieren.
//!
//! Regnskapsmappa kan andre skrive i (git, en delt mappe), så lista alene sier ikke hvem
//! eieren har valgt. Når eieren godkjenner den, signeres den med eierens signeringsnøkkel
//! (`~/.config/ekorn/lager-signering.txt`), og signaturen står i `mottakere.txt.sig`. Ekorn
//! krypterer bare til en liste med eierens signatur. En nøkkel noen har lagt til i fila etterpå,
//! gjør signaturen ugyldig, og da krypteres ingenting før eieren har sett lista og godkjent den.
//!
//! Signaturen dekker kontoen (selskapet) og tidspunktet, så en liste fra et annet selskap
//! ikke kan legges inn. Den siste godkjente lista huskes i konfigurasjonsmappa, så en eldre
//! godkjent liste (for eksempel med en regnskapsfører som er fjernet) ikke tas i bruk igjen
//! på denne maskinen.

use std::fs;
use std::path::Path;

use ed25519_dalek::Signer;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use crate::lager::{self, Oppsett};
use crate::{privat, signering, tr, trygt};

pub const FIL: &str = "mottakere.txt";
pub const SIGNATUR: &str = "mottakere.txt.sig";
/// Den siste lista eieren godkjente, per konto: i konfigurasjonsmappa, aldri i regnskapsmappa.
pub(crate) const GODKJENT: &str = "mottakere-godkjent.json";

/// Én nøkkel i lista, med merknaden etter `#`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mottaker {
    pub nokkel: String,
    pub merknad: String,
}

/// Lista slik den står i fila, uten å si om den er godkjent.
pub fn les(rot: &Path) -> Vec<Mottaker> {
    tolk(&trygt::les(rot, FIL).unwrap_or_default())
}

fn tolk(tekst: &str) -> Vec<Mottaker> {
    tekst
        .lines()
        .filter_map(|l| {
            let (nokkel, merknad) = l.split_once('#').unwrap_or((l, ""));
            // Fila kan andre skrive i, og linjene vises for den som skal godkjenne dem.
            let nokkel = crate::paa_en_linje(nokkel, 200);
            (!nokkel.is_empty()).then(|| Mottaker { nokkel, merknad: crate::paa_en_linje(merknad, 80) })
        })
        .collect()
}

/// Hvor langt eierens godkjenning gjelder lista som står i mappa.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Status {
    /// Ingen mottakere ennå.
    Ingen,
    /// Eieren har godkjent lista slik den står.
    Godkjent(Vec<Mottaker>),
    /// Lista er ikke godkjent slik den står. `grunn` sier hvorfor, og `nye` er nøklene som
    /// ikke var med i den siste lista eieren godkjente på denne maskinen.
    IkkeGodkjent { mottakere: Vec<Mottaker>, grunn: String, nye: Vec<String> },
}

/// Den offentlige delen av eierens egen nøkkel, regnet ut fra den hemmelige (ikke fra
/// kommentaren i fila, som hvem som helst kan skrive).
pub fn eier(oppsett: &Oppsett) -> Option<String> {
    let t = fs::read_to_string(&oppsett.nokkel).ok()?;
    offentlig_fra_hemmelig(&t)
}

/// Den offentlige nøkkelen til den første `AGE-SECRET-KEY-…` i teksten.
pub fn offentlig_fra_hemmelig(tekst: &str) -> Option<String> {
    use std::str::FromStr;
    tekst.lines().map(str::trim).find(|l| l.starts_with("AGE-SECRET-KEY-")).and_then(|l| age::x25519::Identity::from_str(l).ok()).map(|id| id.to_public().to_string())
}

fn melding(konto: &str, tidspunkt: &str, data: &[u8]) -> Vec<u8> {
    let mut m = format!("ekorn-mottakere 1\n{konto}\n{tidspunkt}\n").into_bytes();
    m.extend_from_slice(data);
    m
}

/// (tidspunkt, nøklene) for den siste lista eieren godkjente for kontoen, på denne maskinen.
fn sist_godkjent(oppsett: &Oppsett, konto: &str) -> Option<(String, Vec<String>)> {
    let v: Value = serde_json::from_str(&fs::read_to_string(oppsett.mappe.join(GODKJENT)).ok()?).ok()?;
    let k = &v[konto];
    let nokler = k["nokler"].as_array()?.iter().filter_map(|n| n.as_str().map(str::to_string)).collect();
    Some((k["tidspunkt"].as_str()?.to_string(), nokler))
}

fn husk(oppsett: &Oppsett, konto: &str, tidspunkt: &str, nokler: &[String]) -> Result<(), String> {
    let fil = oppsett.mappe.join(GODKJENT);
    let mut v: Value = fs::read_to_string(&fil).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_else(|| json!({}));
    v[konto] = json!({"tidspunkt": tidspunkt, "nokler": nokler});
    privat::skriv(&fil, (serde_json::to_string_pretty(&v).unwrap_or_default() + "\n").as_bytes(), false)
}

pub fn status(rot: &Path, oppsett: &Oppsett) -> Status {
    let mottakere = les(rot);
    if mottakere.is_empty() {
        return Status::Ingen;
    }
    let konto = lager::konto(rot);
    let sist = sist_godkjent(oppsett, &konto);
    let eier = eier(oppsett);
    let nye: Vec<String> = mottakere
        .iter()
        .map(|m| m.nokkel.clone())
        .filter(|n| match &sist {
            Some((_, kjente)) => !kjente.contains(n),
            None => Some(n) != eier.as_ref(),
        })
        .collect();
    let ikke = |grunn: String| Status::IkkeGodkjent { mottakere: mottakere.clone(), grunn, nye: nye.clone() };
    let nokkel = match signering::nokkel(oppsett) {
        Ok(Some(n)) => n,
        Ok(None) => return ikke(tr!("Signeringsnøkkelen din finnes ikke på denne maskinen, så Ekorn kan ikke se at du har godkjent lista.")),
        Err(e) => return ikke(e),
    };
    let data = trygt::les_byte(rot, FIL).unwrap_or_default();
    let sig = trygt::les(rot, SIGNATUR).unwrap_or_default();
    let Some((tidspunkt, hex)) = sig.trim().split_once(' ') else {
        return ikke(tr!("Du har ikke godkjent lista ennå."));
    };
    let gyldig = signering::stemmer(&nokkel.verifying_key(), &melding(&konto, tidspunkt, &data), hex);
    if !gyldig {
        return ikke(tr!("Lista er endret etter at du godkjente den, eller signaturen er ikke din."));
    }
    if sist.as_ref().is_some_and(|(t, _)| tidspunkt < t.as_str()) {
        return ikke(tr!("Lista er en eldre utgave enn den du sist godkjente på denne maskinen."));
    }
    Status::Godkjent(mottakere)
}

/// Nøklene kopiene kan krypteres til: bare når eieren har godkjent lista slik den står.
pub fn godkjente(rot: &Path, oppsett: &Oppsett) -> Result<Vec<String>, String> {
    match status(rot, oppsett) {
        Status::Ingen => Err(tr!("{fil} har ingen mottakere, så kopien kan ikke krypteres. Lag en nøkkel først (ekorn ny-nokkel).", fil = FIL)),
        Status::IkkeGodkjent { grunn, nye, .. } => {
            let nye = if nye.is_empty() { String::new() } else { format!(" {}", tr!("Nøkler du ikke har godkjent før: {nye}.", nye = nye.join(", "))) };
            Err(tr!("Ekorn krypterer ikke kopiene før du har godkjent hvem som kan lese dem. {grunn}{nye} Se over lista og godkjenn den med ekorn lager mottakere godkjenn, eller under Lagring i vinduet. Ingenting er kopiert.", grunn, nye))
        }
        Status::Godkjent(m) => {
            let nokler: Vec<String> = m.into_iter().map(|m| m.nokkel).collect();
            // Den nyeste godkjente lista huskes, også når den ble godkjent på en annen maskin.
            let konto = lager::konto(rot);
            let tidspunkt = trygt::les(rot, SIGNATUR).unwrap_or_default().split_whitespace().next().unwrap_or_default().to_string();
            if sist_godkjent(oppsett, &konto).is_none_or(|(t, _)| t < tidspunkt) {
                husk(oppsett, &konto, &tidspunkt, &nokler)?;
            }
            Ok(nokler)
        }
    }
}

/// Avtrykket av fila slik den står nå. Hentes før nøklene vises, og følger svaret eieren gir.
pub fn avtrykk(rot: &Path) -> String {
    avtrykk_av(&trygt::les_byte(rot, FIL).unwrap_or_default())
}

fn avtrykk_av(data: &[u8]) -> String {
    lager::hex(&Sha256::digest(data))
}

/// Eieren godkjenner lista: den signeres, og huskes på denne maskinen. Kalles bare når eieren
/// har sett nøklene (ved tastaturet, eller i vinduet). `sett` er [`avtrykk`] fra da de ble
/// vist: er fila endret siden, signeres ingenting.
pub fn godkjenn(rot: &Path, oppsett: &Oppsett, sett: &str) -> Result<Vec<String>, String> {
    let tekst = trygt::les(rot, FIL).unwrap_or_default();
    if avtrykk_av(tekst.as_bytes()) != sett {
        return Err(tr!("Lista over hvem som kan lese kopiene er endret etter at du så den. Ingenting er godkjent. Se over nøklene på nytt, og godkjenn lista da."));
    }
    let mottakere = tolk(&tekst);
    if mottakere.is_empty() {
        return Err(tr!("{fil} har ingen mottakere å godkjenne. Lag en nøkkel først (ekorn ny-nokkel).", fil = FIL));
    }
    for m in &mottakere {
        m.nokkel.parse::<age::x25519::Recipient>().map_err(|e| tr!("{fil} har en mottaker som ikke er en gyldig nøkkel: {m} ({e}). Rett eller fjern linja.", fil = FIL, m = m.nokkel, e))?;
    }
    signer(rot, oppsett, &tekst)?;
    Ok(beskriv(rot, oppsett))
}

/// Signerer `tekst`, som er lista eieren har sett eller Ekorn nettopp skrev. Fila leses ikke på
/// nytt: er den endret i mellomtiden, stemmer ikke signaturen, og lista er ikke godkjent.
fn signer(rot: &Path, oppsett: &Oppsett, tekst: &str) -> Result<(), String> {
    let nokkel = signering::nokkel_eller_ny(rot, oppsett)?;
    let konto = lager::konto(rot);
    // Tidspunktet med nanosekunder: to godkjenninger samme sekund skal kunne skilles.
    let tidspunkt = chrono::Utc::now().format("%Y-%m-%dT%H:%M:%S%.9fZ").to_string();
    let sig = lager::hex(&nokkel.sign(&melding(&konto, &tidspunkt, tekst.as_bytes())).to_bytes());
    trygt::skriv(rot, SIGNATUR, format!("{tidspunkt} {sig}\n")).map_err(|e| tr!("Kunne ikke skrive {fil}: {e}", fil = SIGNATUR, e))?;
    husk(oppsett, &konto, &tidspunkt, &tolk(tekst).into_iter().map(|m| m.nokkel).collect::<Vec<_>>())
}

/// Skriver lista på nytt og signerer den. Bare når den som står der, er godkjent (eller tom):
/// en nøkkel eieren ikke har sett, skal ikke bli godkjent i forbifarten.
fn skriv_og_signer(rot: &Path, oppsett: &Oppsett, linjer: &str) -> Result<(), String> {
    if let Status::IkkeGodkjent { .. } = status(rot, oppsett) {
        godkjente(rot, oppsett)?;
    }
    trygt::skriv(rot, FIL, linjer).map_err(|e| tr!("Kunne ikke skrive {fil}: {e}", fil = FIL, e))?;
    signer(rot, oppsett, linjer)
}

/// Legger til en mottaker og signerer lista. Eierens handling: `ekorn ny-nokkel` og
/// `ekorn lager regnskapsforer <nøkkel>`.
pub fn legg_til(rot: &Path, oppsett: &Oppsett, nokkel: &str, merknad: &str) -> Result<(), String> {
    let mut tekst = trygt::les(rot, FIL).unwrap_or_default();
    if !tekst.is_empty() && !tekst.ends_with('\n') {
        tekst.push('\n');
    }
    tekst += &format!("{nokkel}  # {merknad}\n");
    skriv_og_signer(rot, oppsett, &tekst)
}

/// Tar en mottaker ut av lista og signerer den på nytt.
pub fn fjern(rot: &Path, oppsett: &Oppsett, nokkel: &str) -> Result<(), String> {
    let tekst = trygt::les(rot, FIL).unwrap_or_default();
    let ny: String = tekst.lines().filter(|l| l.split('#').next().unwrap_or("").trim() != nokkel).map(|l| format!("{l}\n")).collect();
    skriv_og_signer(rot, oppsett, &ny)
}

/// Nøkkelen kort, så den kan leses og sammenlignes: `age1abcd…wxyz`.
pub fn kort(nokkel: &str) -> String {
    if nokkel.chars().count() <= 16 {
        return nokkel.to_string();
    }
    let start: String = nokkel.chars().take(9).collect();
    let slutt: String = nokkel.chars().rev().take(6).collect::<Vec<_>>().into_iter().rev().collect();
    format!("{start}…{slutt}")
}

/// Én linje per mottaker, med hele nøkkelen: din egen merket, og nøkler du ikke har godkjent før.
pub fn beskriv(rot: &Path, oppsett: &Oppsett) -> Vec<String> {
    let eier = eier(oppsett);
    let nye = match status(rot, oppsett) {
        Status::IkkeGodkjent { nye, .. } => nye,
        _ => Vec::new(),
    };
    les(rot)
        .iter()
        .map(|m| {
            let hvem = if Some(&m.nokkel) == eier.as_ref() { tr!("din nøkkel") } else if m.merknad.is_empty() { tr!("uten merknad") } else { m.merknad.clone() };
            let ny = if nye.contains(&m.nokkel) { format!("  {}", tr!("NY: ikke godkjent før")) } else { String::new() };
            format!("{}  ({hvem}){ny}", m.nokkel)
        })
        .collect()
}

/// Hvem som kan lese kopiene, med vanlige ord: bare eieren, eller eieren og hvem ellers.
pub fn hvem_kan_lese(rot: &Path, oppsett: &Oppsett) -> String {
    match status(rot, oppsett) {
        Status::Ingen => tr!("Ingen kan lese dem uten nøkkelen din."),
        Status::IkkeGodkjent { .. } => tr!("Du har ikke godkjent hvem som kan lese dem: nye kopier lages ikke før du har gjort det."),
        Status::Godkjent(m) => {
            let eier = eier(oppsett);
            let andre: Vec<String> = m.iter().filter(|m| Some(&m.nokkel) != eier.as_ref()).map(|m| if m.merknad.is_empty() { kort(&m.nokkel) } else { format!("{} ({})", m.merknad, kort(&m.nokkel)) }).collect();
            if andre.is_empty() {
                tr!("Ingen kan lese dem uten nøkkelen din.")
            } else {
                tr!("De kan leses med nøkkelen din og med: {andre}.", andre = andre.join("; "))
            }
        }
    }
}
