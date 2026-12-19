//! `ekorn maskinporten` og `ekorn send`: oppsettet og sperrene. Ingen test går ut på nettet.

use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

const GOLDEN: &str = include_str!("../../../tests/fixtures/config.golden.yaml");

fn kjor(rot: &Path, oppsett: &Path, args: &[&str], inn: &str) -> (i32, String) {
    let mut barn = Command::new(env!("CARGO_BIN_EXE_ekorn")).args(["--mappe", rot.to_str().unwrap()]).args(args).env("EKORN_OPPSETT", oppsett).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    let _ = barn.stdin.take().unwrap().write_all(inn.as_bytes());
    let ut = barn.wait_with_output().unwrap();
    (ut.status.code().unwrap(), String::from_utf8_lossy(&ut.stdout).into_owned() + &String::from_utf8_lossy(&ut.stderr))
}

fn klart() -> tempfile::TempDir {
    let t = tempfile::tempdir().unwrap();
    fs::create_dir(t.path().join("2025")).unwrap();
    fs::write(t.path().join("2025/config.yaml"), GOLDEN).unwrap();
    let (kode, ut) = kjor(t.path(), t.path(), &["innsending", "2025"], "");
    assert_eq!(kode, 0, "{ut}");
    t
}

fn oppsett(miljo: &str) -> tempfile::TempDir {
    let o = tempfile::tempdir().unwrap();
    let (kode, ut) = kjor(o.path(), o.path(), &["maskinporten", "nokkel"], "");
    assert_eq!(kode, 0, "{ut}");
    fs::write(o.path().join("maskinporten.yaml"), format!("klient_id: abc\nkid: k1\nmiljo: {miljo}\n")).unwrap();
    o
}

#[test]
fn noekkelen_lages_en_gang_og_vises_aldri() {
    let o = tempfile::tempdir().unwrap();
    let (kode, ut) = kjor(o.path(), o.path(), &["maskinporten", "nokkel"], "");
    assert_eq!(kode, 0, "{ut}");
    assert!(ut.contains("maskinporten_offentlig.pem") && ut.contains("maskinporten.yaml") && ut.contains("docs/maskinporten.md"), "{ut}");
    assert!(!ut.contains("PRIVATE KEY"), "{ut}");
    let privat = fs::read_to_string(o.path().join("maskinporten_privat.pem")).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(fs::metadata(o.path().join("maskinporten_privat.pem")).unwrap().permissions().mode() & 0o777, 0o600);
    }
    let (kode, ut) = kjor(o.path(), o.path(), &["maskinporten", "nokkel"], "");
    assert_ne!(kode, 0, "{ut}");
    assert!(ut.contains("overskrives aldri"), "{ut}");
    assert_eq!(fs::read_to_string(o.path().join("maskinporten_privat.pem")).unwrap(), privat);
}

#[test]
fn uten_oppsett_sies_det_hva_som_mangler() {
    let t = klart();
    let o = tempfile::tempdir().unwrap();
    for args in [&["send", "2025", "aksjonaerregister"][..], &["maskinporten", "test"][..]] {
        let (kode, ut) = kjor(t.path(), o.path(), args, "send\n");
        assert_ne!(kode, 0, "{ut}");
        assert!(ut.contains("ekorn maskinporten nokkel"), "{ut}");
    }
}

#[test]
fn produksjon_er_sperret() {
    let t = klart();
    let o = oppsett("produksjon");
    let (kode, ut) = kjor(t.path(), o.path(), &["send", "2025", "aksjonaerregister"], "send\n");
    assert_ne!(kode, 0, "{ut}");
    assert!(ut.contains("produksjon") && ut.contains("Ingenting er sendt"), "{ut}");
}

#[test]
fn eieren_maa_bekrefte_og_et_nei_sender_ingenting() {
    let t = klart();
    let o = oppsett("test");
    let (kode, ut) = kjor(t.path(), o.path(), &["send", "2025", "aksjonaerregister"], "nei\n");
    assert_eq!(kode, 0, "{ut}");
    assert!(ut.contains("aksjonaerregister_2025_123456789_hovedskjema.xml") && ut.contains("testmiljø"), "det som skal sendes vises først: {ut}");
    assert!(ut.contains("Avbrutt. Ingenting er sendt."), "{ut}");
    assert!(!t.path().join("2025/innsending/kvittering_aksjonaerregister.json").exists());
    // Uten svar (slutt på inndata) sendes heller ingenting.
    let (_, ut) = kjor(t.path(), o.path(), &["send", "2025", "aksjonaerregister"], "");
    assert!(ut.contains("Ingenting er sendt."), "{ut}");
}

#[test]
fn ukjent_dokument_og_manglende_filer_forklares() {
    let t = klart();
    let o = oppsett("test");
    let (kode, ut) = kjor(t.path(), o.path(), &["send", "2025", "skattemelding"], "send\n");
    assert_ne!(kode, 0);
    assert!(ut.contains("aksjonaerregister") && ut.contains("aarsregnskap"), "{ut}");
    fs::remove_dir_all(t.path().join("2025/innsending")).unwrap();
    let (kode, ut) = kjor(t.path(), o.path(), &["send", "2025", "aksjonaerregister"], "send\n");
    assert_ne!(kode, 0);
    assert!(ut.contains("ekorn innsending 2025"), "{ut}");
}
