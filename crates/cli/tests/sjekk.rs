//! `bodil sjekk <år>` på en ekte mappe: riktig regnskap gir 0, feil regnskap gir 1.

use std::fs;
use std::process::Command;

const FIXTURE: &str = include_str!("../../../tests/fixtures/regnskap/regnskap.2025.md");

fn kjor(regnskap: &str) -> (i32, String) {
    let t = tempfile::tempdir().unwrap();
    fs::create_dir(t.path().join("2025")).unwrap();
    fs::write(t.path().join("2025/regnskap.md"), regnskap).unwrap();
    let ut = Command::new(env!("CARGO_BIN_EXE_bodil")).args(["--mappe", t.path().to_str().unwrap(), "sjekk", "2025"]).output().unwrap();
    (ut.status.code().unwrap(), String::from_utf8_lossy(&ut.stdout).into_owned() + &String::from_utf8_lossy(&ut.stderr))
}

#[test]
fn riktig_regnskap_gir_ok() {
    let (kode, ut) = kjor(FIXTURE);
    assert_eq!(kode, 0, "{ut}");
    assert!(ut.contains("OK: 8 hendelser"), "{ut}");
}

#[test]
fn feil_tall_gir_avvik_og_kode_1() {
    let (kode, ut) = kjor(&FIXTURE.replace("| Bankinnskudd | 67 413 |", "| Bankinnskudd | 67 400 |"));
    assert_eq!(kode, 1, "{ut}");
    assert!(ut.contains("Bankinnskudd: regnskap.md har 67 400 kr, modellen gir 67 413 kr."), "{ut}");
}

#[test]
fn uleselig_regnskap_gir_kode_2() {
    let (kode, ut) = kjor("ingenting her");
    assert_eq!(kode, 2, "{ut}");
    assert!(ut.contains("overskriften"), "{ut}");
}
