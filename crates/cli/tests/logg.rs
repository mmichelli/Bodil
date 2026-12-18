//! Loggen: hver kommando som kontrollerer eller skriver noe, etterlater en linje i
//! `logg/bodil.jsonl` med tidspunkt, kommando, år, utfall, meldinger og filene som ble
//! skrevet (med sjekksum). `bodil logg` viser den. Loggen skal gjøre det mulig å se hva som
//! har skjedd, uten å inneholde fødselsnummer.

use std::fs;
use std::path::Path;
use std::process::Command;

const GOLDEN: &str = include_str!("../../../tests/fixtures/config.golden.yaml");

fn mappe() -> tempfile::TempDir {
    let t = tempfile::tempdir().unwrap();
    fs::create_dir(t.path().join("2025")).unwrap();
    fs::write(t.path().join("2025/config.yaml"), GOLDEN).unwrap();
    t
}

fn kjor(rot: &Path, args: &[&str]) -> (i32, String) {
    let ut = Command::new(env!("CARGO_BIN_EXE_bodil")).arg("--mappe").arg(rot).args(args).output().unwrap();
    (ut.status.code().unwrap(), String::from_utf8_lossy(&ut.stdout).into_owned() + &String::from_utf8_lossy(&ut.stderr))
}

fn loggfil(rot: &Path) -> String {
    fs::read_to_string(rot.join("logg/bodil.jsonl")).unwrap_or_default()
}

#[test]
fn en_kommando_etterlater_en_linje_med_utfall_og_filer() {
    let t = mappe();
    assert_eq!(kjor(t.path(), &["innsending", "2025"]).0, 0);
    let linjer: Vec<serde_json::Value> = loggfil(t.path()).lines().map(|l| serde_json::from_str(l).unwrap()).collect();
    assert_eq!(linjer.len(), 1);
    let l = &linjer[0];
    assert_eq!(l["kommando"], "innsending");
    assert_eq!(l["aar"], 2025);
    assert_eq!(l["utfall"], "ok");
    assert!(l["tid"].as_str().unwrap().len() >= 19, "{l}");
    assert!(l["versjon"].as_str().is_some_and(|v| !v.is_empty()));
    assert!(l["linjer"].as_array().unwrap().iter().any(|m| m.as_str().is_some_and(|t| t.starts_with("Ingenting er sendt."))));
    let filer = l["filer"].as_array().unwrap();
    assert_eq!(filer.len(), 4);
    assert_eq!(filer[0]["sti"], "2025/innsending/aarsregnskap_2025_123456789_hovedskjema.xml");
    assert_eq!(filer[0]["sha256"].as_str().unwrap().len(), 64);
    assert!(filer[0]["bytes"].as_u64().unwrap() > 100);
}

#[test]
fn avvik_og_feil_logges_med_meldingene() {
    let t = mappe();
    fs::write(t.path().join("2025/config.yaml"), GOLDEN.replace("bankinnskudd: 67413", "bankinnskudd: 67400")).unwrap();
    assert_eq!(kjor(t.path(), &["innsending", "2025"]).0, 1);
    assert_eq!(kjor(t.path(), &["sjekk", "2025"]).0, 2);
    let linjer: Vec<serde_json::Value> = loggfil(t.path()).lines().map(|l| serde_json::from_str(l).unwrap()).collect();
    assert_eq!(linjer.len(), 2);
    assert_eq!(linjer[0]["utfall"], "avvik");
    assert!(linjer[0]["avvik"].as_array().unwrap().iter().any(|a| a.as_str().unwrap().contains("Balansen går ikke opp")), "{}", linjer[0]);
    assert_eq!(linjer[1]["kommando"], "sjekk");
    assert_eq!(linjer[1]["utfall"], "feil");
    assert_eq!(linjer[1]["feil"], "Fant ikke 2025/regnskap.md. Før regnskapet først.");
}

#[test]
fn bodil_logg_viser_det_som_har_skjedd() {
    let t = mappe();
    kjor(t.path(), &["innsending", "2025"]);
    kjor(t.path(), &["sjekk", "2025"]);
    let (kode, ut) = kjor(t.path(), &["logg"]);
    assert_eq!(kode, 0, "{ut}");
    assert!(ut.contains("innsending 2025  OK"), "{ut}");
    assert!(ut.contains("sjekk 2025  KUNNE IKKE KJØRES"), "{ut}");
    assert!(ut.contains("Fant ikke 2025/regnskap.md"), "{ut}");
    assert!(ut.contains("2025/innsending/aarsregnskap_2025_123456789_hovedskjema.xml"), "{ut}");
    // Nyeste først.
    assert!(ut.find("sjekk 2025").unwrap() < ut.find("innsending 2025").unwrap(), "{ut}");
    // Å se på loggen eller status er ikke en hendelse.
    kjor(t.path(), &["status"]);
    assert_eq!(loggfil(t.path()).lines().count(), 2);
}

#[test]
fn logg_kan_avgrenses_til_ett_aar() {
    let t = mappe();
    fs::create_dir(t.path().join("2024")).unwrap();
    kjor(t.path(), &["innsending", "2025"]);
    kjor(t.path(), &["sjekk", "2024"]);
    let (_, ut) = kjor(t.path(), &["logg", "2024"]);
    assert!(ut.contains("sjekk 2024") && !ut.contains("innsending 2025"), "{ut}");
}

#[test]
fn en_tom_logg_sier_det() {
    let t = mappe();
    let (kode, ut) = kjor(t.path(), &["logg"]);
    assert_eq!(kode, 0);
    assert!(ut.contains("Loggen er tom."), "{ut}");
}

#[test]
fn loggen_inneholder_aldri_fodselsnummer() {
    let t = mappe();
    kjor(t.path(), &["innsending", "2025"]);
    // Et ugyldig fødselsnummer gir en feilmelding, som heller ikke skal røpe nummeret.
    fs::write(t.path().join("2025/config.yaml"), GOLDEN.replace("24847799354", "24847799355")).unwrap();
    kjor(t.path(), &["innsending", "2025"]);
    let logg = loggfil(t.path());
    assert_eq!(logg.lines().count(), 2);
    assert!(!logg.contains("24847799354") && !logg.contains("24847799355"), "{logg}");
    let (_, ut) = kjor(t.path(), &["logg"]);
    assert!(!ut.contains("2484779935"), "{ut}");
}

#[test]
fn en_oedelagt_linje_stopper_ikke_visningen() {
    let t = mappe();
    kjor(t.path(), &["innsending", "2025"]);
    let sti = t.path().join("logg/bodil.jsonl");
    fs::write(&sti, format!("ikke json\n{}", fs::read_to_string(&sti).unwrap())).unwrap();
    let (kode, ut) = kjor(t.path(), &["logg"]);
    assert_eq!(kode, 0, "{ut}");
    assert!(ut.contains("innsending 2025  OK"), "{ut}");
    assert!(ut.contains("1 linje i loggen kunne ikke leses"), "{ut}");
}
