//! `ekorn sjekk <år>` på en ekte mappe: riktig regnskap gir 0, feil regnskap gir 1.

use std::fs;
use std::process::Command;

const FIXTURE: &str = include_str!("../../../tests/fixtures/regnskap/regnskap.2025.md");

fn kjor(regnskap: &str) -> (i32, String) {
    let t = tempfile::tempdir().unwrap();
    fs::create_dir(t.path().join("2025")).unwrap();
    fs::write(t.path().join("2025/regnskap.md"), regnskap).unwrap();
    let ut = Command::new(env!("CARGO_BIN_EXE_ekorn")).args(["--mappe", t.path().to_str().unwrap(), "sjekk", "2025"]).output().unwrap();
    (ut.status.code().unwrap(), String::from_utf8_lossy(&ut.stdout).into_owned() + &String::from_utf8_lossy(&ut.stderr))
}

#[test]
fn riktig_regnskap_gir_ok() {
    let (kode, ut) = kjor(FIXTURE);
    assert_eq!(kode, 0, "{ut}");
    assert!(ut.contains("OK: Alle 8 posteringene"), "{ut}");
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

// --- Utdata: spesifikasjoner.md og saf-t.xml ---------------------------------

const SELSKAP: &str = include_str!("../../../selskap.example.yaml");

fn mappe(regnskap: &str, selskap: bool) -> tempfile::TempDir {
    let t = tempfile::tempdir().unwrap();
    fs::create_dir(t.path().join("2025")).unwrap();
    fs::write(t.path().join("2025/regnskap.md"), regnskap).unwrap();
    if selskap {
        fs::write(t.path().join("selskap.yaml"), SELSKAP).unwrap();
    }
    t
}

fn ekorn(t: &tempfile::TempDir, args: &[&str]) -> (i32, String) {
    let ut = Command::new(env!("CARGO_BIN_EXE_ekorn")).env("EKORN_PROEVE_TASTATUR", "1").args(["--mappe", t.path().to_str().unwrap()]).args(args).env("EKORN_LAGER", t.path().join(".konfig")).output().unwrap();
    (ut.status.code().unwrap(), String::from_utf8_lossy(&ut.stdout).into_owned() + &String::from_utf8_lossy(&ut.stderr))
}

#[test]
fn sjekk_skriver_spesifikasjoner_og_saft() {
    let t = mappe(FIXTURE, true);
    let (kode, ut) = ekorn(&t, &["sjekk", "2025"]);
    assert_eq!(kode, 0, "{ut}");
    let saft = fs::read_to_string(t.path().join("2025/saf-t.xml")).unwrap();
    let spes = fs::read_to_string(t.path().join("2025/spesifikasjoner.md")).unwrap();
    assert!(saft.contains("<AuditFileVersion>1.30</AuditFileVersion>") && saft.contains("<NumberOfEntries>9</NumberOfEntries>"));
    assert!(spes.contains("### 1920 Bankinnskudd") && spes.contains("Utgående saldo | | | 67 413 kr"));
    assert!(!saft.contains("01010112345") && !spes.contains("01010112345"));
    assert!(ut.contains("2025/spesifikasjoner.md") && ut.contains("2025/saf-t.xml"), "{ut}");
    // Steget «Kontrollert» er nå gjort.
    assert!(ekorn(&t, &["status"]).1.contains("✓ Kontrollert"));
}

#[test]
fn uten_selskap_yaml_skrives_spesifikasjoner_men_ikke_saft() {
    let t = mappe(FIXTURE, false);
    let (kode, ut) = ekorn(&t, &["sjekk", "2025"]);
    assert_eq!(kode, 0, "{ut}");
    assert!(t.path().join("2025/spesifikasjoner.md").exists());
    assert!(!t.path().join("2025/saf-t.xml").exists());
    assert!(ut.contains("SAF-T: ikke skrevet"), "{ut}");
}

#[test]
fn avvik_gir_ingen_filer() {
    let t = mappe(&FIXTURE.replace("| Bankinnskudd | 67 413 |", "| Bankinnskudd | 67 400 |"), true);
    assert_eq!(ekorn(&t, &["sjekk", "2025"]).0, 1);
    assert!(!t.path().join("2025/spesifikasjoner.md").exists() && !t.path().join("2025/saf-t.xml").exists());
}

#[test]
fn et_laast_aar_faar_ikke_nye_filer() {
    let t = mappe(FIXTURE, true);
    assert_eq!(ekorn(&t, &["sjekk", "2025"]).0, 0);
    assert_eq!(ekorn(&t, &["laas", "2025", "--ja"]).0, 0);
    let saft = t.path().join("2025/saf-t.xml");
    let foer = fs::read(&saft).unwrap();
    let (kode, ut) = ekorn(&t, &["sjekk", "2025"]);
    assert_eq!(kode, 0, "{ut}");
    assert!(ut.contains("2025 er låst"), "{ut}");
    // En fil som slettes i et låst år er et avvik, og skrives ikke på nytt.
    fs::remove_file(t.path().join("2025/spesifikasjoner.md")).unwrap();
    let (kode, ut) = ekorn(&t, &["sjekk", "2025"]);
    assert_eq!(kode, 1, "{ut}");
    assert!(ut.contains("slettet etter låsing"), "{ut}");
    assert!(!t.path().join("2025/spesifikasjoner.md").exists(), "fila skal ikke skrives på nytt i et låst år");
    assert_eq!(foer, fs::read(&saft).unwrap());
}

#[test]
fn regnskap_for_feil_aar_avvises() {
    let t = mappe(&FIXTURE.replace("# Regnskap 2025,", "# Regnskap 2024,").replace("| 2025-", "| 2024-"), true);
    let (kode, ut) = ekorn(&t, &["sjekk", "2025"]);
    assert_eq!(kode, 2, "{ut}");
    assert!(ut.contains("gjelder 2024, ikke 2025"), "{ut}");
}
