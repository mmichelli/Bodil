//! Loggen over det Ekorn har gjort: én linje per kommando i `logg/ekorn.jsonl`, med
//! tidspunkt, kommando, år, utfall, meldingene og filene som ble skrevet (sti, størrelse og
//! SHA-256). Linjer legges bare til, aldri endret. Loggen inneholder meldingene brukeren
//! fikk se, og dermed aldri fødselsnummer.

use std::io::Write;
use std::path::{Path, PathBuf};

use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use crate::tr;

pub const LOGGFIL: &str = "logg/ekorn.jsonl";

/// Hvordan en kommando endte.
pub enum Utfall<'a> {
    /// Kjørt uten avvik.
    Ok,
    /// Kjørt, men fant avvik.
    Avvik(&'a [String]),
    /// Kunne ikke kjøres.
    Feil(&'a str),
}

fn fil(rot: &Path, sti: &Path) -> Value {
    let vist = sti.strip_prefix(rot).unwrap_or(sti).to_string_lossy().replace('\\', "/");
    match std::fs::read(sti) {
        Ok(innhold) => json!({"sti": vist, "bytes": innhold.len(), "sha256": format!("{:x}", Sha256::digest(&innhold))}),
        Err(_) => json!({"sti": vist}),
    }
}

/// Legger en linje til loggen. At loggen ikke kan skrives, stopper aldri kommandoen:
/// feilen returneres så den kan vises som en merknad.
pub fn foer(rot: &Path, kommando: &str, aar: Option<i32>, utfall: &Utfall, linjer: &[String], filer: &[PathBuf]) -> Result<(), String> {
    let mut linje = json!({
        "tid": chrono::Local::now().format("%Y-%m-%dT%H:%M:%S%:z").to_string(),
        "versjon": env!("CARGO_PKG_VERSION"),
        "kommando": kommando,
    });
    if let Some(a) = aar {
        linje["aar"] = json!(a);
    }
    match utfall {
        Utfall::Ok => linje["utfall"] = json!("ok"),
        Utfall::Avvik(avvik) => {
            linje["utfall"] = json!("avvik");
            linje["avvik"] = json!(avvik);
        }
        Utfall::Feil(melding) => {
            linje["utfall"] = json!("feil");
            linje["feil"] = json!(melding);
        }
    }
    linje["linjer"] = json!(linjer);
    linje["filer"] = Value::Array(filer.iter().map(|f| fil(rot, f)).collect());
    let sti = rot.join(LOGGFIL);
    let skriv = || -> std::io::Result<()> {
        std::fs::create_dir_all(sti.parent().expect("loggfila ligger i en mappe"))?;
        let mut f = std::fs::OpenOptions::new().create(true).append(true).open(&sti)?;
        writeln!(f, "{linje}")
    };
    skriv().map_err(|e| tr!("Loggen kunne ikke skrives ({fil}): {e}. Det som ble gjort, er gjort, men står ikke i loggen.", fil = LOGGFIL, e))
}

/// For appen, som viser ett tekstsvar per handling: `Ok` er det som ble vist, `Err` er
/// avvikene eller grunnen til at handlingen ikke kunne kjøres.
pub fn foer_svar(rot: &Path, kommando: &str, aar: Option<i32>, svar: &Result<String, String>) -> Result<(), String> {
    let linjer = |t: &str| t.lines().map(str::to_string).collect::<Vec<_>>();
    match svar {
        Ok(t) => foer(rot, kommando, aar, &Utfall::Ok, &linjer(t), &[]),
        Err(t) => foer(rot, kommando, aar, &Utfall::Avvik(&linjer(t)), &[], &[]),
    }
}

fn tekster(v: &Value) -> Vec<&str> {
    v.as_array().map(|a| a.iter().filter_map(Value::as_str).collect()).unwrap_or_default()
}

/// Loggen som tekst, nyeste først. `aar` avgrenser til ett regnskapsår, `antall` til de
/// siste oppføringene.
pub fn vis(rot: &Path, aar: Option<i32>, antall: usize) -> String {
    let innhold = std::fs::read_to_string(rot.join(LOGGFIL)).unwrap_or_default();
    let (mut oppfoeringer, mut uleselige) = (Vec::new(), 0);
    for linje in innhold.lines().filter(|l| !l.trim().is_empty()) {
        match serde_json::from_str::<Value>(linje) {
            Ok(v) if v.is_object() => oppfoeringer.push(v),
            _ => uleselige += 1,
        }
    }
    let i_alt = oppfoeringer.iter().filter(|v| aar.is_none_or(|a| v["aar"].as_i64() == Some(i64::from(a)))).count();
    let valgte: Vec<&Value> = oppfoeringer.iter().rev().filter(|v| aar.is_none_or(|a| v["aar"].as_i64() == Some(i64::from(a)))).take(antall).collect();
    let mut ut = String::new();
    if i_alt > valgte.len() {
        ut += &tr!("Viser de {antall} nyeste av {i_alt} oppføringer. Hele loggen ligger i {fil}.", antall = valgte.len(), i_alt, fil = LOGGFIL);
        ut += "\n\n";
    }
    for v in &valgte {
        // Nøklene i loggen («ok», «avvik», «feil») er de samme på alle språk. Bare visningen oversettes.
        let utfall = match v["utfall"].as_str() {
            Some("ok") => "OK".to_string(),
            Some("avvik") => tr!("AVVIK"),
            _ => tr!("KUNNE IKKE KJØRES"),
        };
        let aar = v["aar"].as_i64().map(|a| format!(" {a}")).unwrap_or_default();
        ut += &format!("{}  {}{aar}  {utfall}\n", v["tid"].as_str().unwrap_or("?").replace('T', " "), v["kommando"].as_str().unwrap_or("?"));
        if let Some(feil) = v["feil"].as_str() {
            ut += &format!("    {feil}\n");
        }
        for l in tekster(&v["linjer"]).into_iter().chain(tekster(&v["avvik"]).into_iter().filter(|a| !tekster(&v["linjer"]).iter().any(|l| l.trim_start_matches([' ', '-']) == *a))) {
            ut += &format!("    {l}\n");
        }
        for f in v["filer"].as_array().map(Vec::as_slice).unwrap_or_default() {
            let sha = f["sha256"].as_str().map(|s| format!("  sha256 {}", &s[..s.len().min(12)])).unwrap_or_default();
            ut += &format!("    {}\n", tr!("fil: {sti}{sha}", sti = f["sti"].as_str().unwrap_or("?"), sha));
        }
        ut.push('\n');
    }
    if valgte.is_empty() {
        ut += &tr!("Loggen er tom.");
        ut.push('\n');
    }
    if uleselige > 0 {
        ut += &if uleselige == 1 { tr!("1 linje i loggen kunne ikke leses.") } else { tr!("{n} linjer i loggen kunne ikke leses.", n = uleselige) };
        ut.push('\n');
    }
    ut
}

/// Loggen slik den står i gjennomgangen til regnskapsføreren: tidspunkt, kommando, utfall og
/// filene som ble skrevet, nyeste først. Meldingene er på språket eieren brukte og kan ha
/// stier fra eierens maskin, så de tas ikke med. Forsøk som ikke kunne kjøres, telles.
/// Alltid bokmål.
pub fn vis_for_gjennomgang(rot: &Path, aar: i32, antall: usize) -> String {
    let innhold = std::fs::read_to_string(rot.join(LOGGFIL)).unwrap_or_default();
    let aarets: Vec<Value> = innhold.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok()).filter(|v| v["aar"].as_i64() == Some(i64::from(aar))).collect();
    let (feilet, kjoert): (Vec<&Value>, Vec<&Value>) = aarets.iter().partition(|v| !matches!(v["utfall"].as_str(), Some("ok" | "avvik")));
    let mut ut = String::new();
    if kjoert.len() > antall {
        ut += &format!("Viser de {antall} nyeste av {} kommandoer som ble kjørt. Hele loggen ligger i {LOGGFIL}.\n\n", kjoert.len());
    }
    for v in kjoert.iter().rev().take(antall) {
        let utfall = if v["utfall"].as_str() == Some("ok") { "OK" } else { "AVVIK" };
        ut += &format!("{}  {} {aar}  {utfall}\n", v["tid"].as_str().unwrap_or("?").replace('T', " "), v["kommando"].as_str().unwrap_or("?"));
        for f in v["filer"].as_array().map(Vec::as_slice).unwrap_or_default() {
            let sti = f["sti"].as_str().unwrap_or("?");
            // En fil utenfor regnskapsmappa vises bare med navnet.
            let sti = if Path::new(sti).is_absolute() { Path::new(sti).file_name().map(|n| format!("{} (utenfor regnskapsmappa)", n.to_string_lossy())).unwrap_or_default() } else { sti.to_string() };
            let sha = f["sha256"].as_str().map(|s| format!("  sha256 {}", &s[..s.len().min(12)])).unwrap_or_default();
            ut += &format!("    fil: {sti}{sha}\n");
        }
    }
    if kjoert.is_empty() {
        ut += "Ingen kommandoer er kjørt for året.\n";
    }
    match feilet.len() {
        0 => {}
        1 => ut += "\n1 forsøk som ikke kunne kjøres, er ikke vist.\n",
        n => ut += &format!("\n{n} forsøk som ikke kunne kjøres, er ikke vist.\n"),
    }
    ut
}

#[cfg(test)]
mod tester {
    use super::*;

    #[test]
    fn appens_svar_foeres_med_utfall() {
        let t = tempfile::tempdir().unwrap();
        foer_svar(t.path(), "sikre", Some(2025), &Ok("Sikret.\nKopi skrevet.".into())).unwrap();
        foer_svar(t.path(), "sjekk", Some(2025), &Err("2 avvik:\n- Banken stemmer ikke".into())).unwrap();
        let vist = vis(t.path(), None, 10);
        assert!(vist.contains("sikre 2025  OK") && vist.contains("    Kopi skrevet."), "{vist}");
        assert!(vist.contains("sjekk 2025  AVVIK") && vist.contains("    - Banken stemmer ikke"), "{vist}");
    }

    #[test]
    fn antall_begrenser_til_de_nyeste() {
        let t = tempfile::tempdir().unwrap();
        for a in 2020..2025 {
            foer(t.path(), "sjekk", Some(a), &Utfall::Ok, &[], &[]).unwrap();
        }
        let vist = vis(t.path(), None, 2);
        assert!(vist.contains("sjekk 2024") && vist.contains("sjekk 2023") && !vist.contains("sjekk 2022"), "{vist}");
    }
}
