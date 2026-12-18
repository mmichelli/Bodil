//! `bodil foer <år>`: veiviseren på kommandolinja. Ett spørsmål om gangen, svar med et
//! tall, svarene lagres underveis, og regnskapet skrives først når alt er besvart.

use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

const SELSKAP: &str = include_str!("../../../selskap.example.yaml");
const BANK: &str = include_str!("../../../bankeksport.example.csv");

fn mappe() -> tempfile::TempDir {
    let t = tempfile::tempdir().unwrap();
    fs::create_dir(t.path().join("2025")).unwrap();
    fs::write(t.path().join("selskap.yaml"), SELSKAP).unwrap();
    fs::write(t.path().join("2025/bankeksport.csv"), BANK).unwrap();
    t
}

/// Kjører `bodil` med `inn` på standard inn.
fn kjor(rot: &Path, args: &[&str], inn: &str) -> (i32, String) {
    let mut barn = Command::new(env!("CARGO_BIN_EXE_bodil")).arg("--mappe").arg(rot).args(args).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    barn.stdin.take().unwrap().write_all(inn.as_bytes()).unwrap();
    let ut = barn.wait_with_output().unwrap();
    (ut.status.code().unwrap(), String::from_utf8_lossy(&ut.stdout).into_owned() + &String::from_utf8_lossy(&ut.stderr))
}

/// Hele eksempelåret: ikke underskudd, fjoråret hadde 100 i kostnader, utbetalingen er
/// utbytte vedtatt i året, saldoen stemmer, ingen ubetalte regninger, ikke utbytte, skriv.
const SVAR: &str = "1\n2\n100\n\n\n\n\n\n\n\n2\n67413\n1\n1\nj\n";

#[test]
fn et_helt_aar_fra_bankeksport_til_kontrollert_regnskap() {
    let t = mappe();
    let (kode, ut) = kjor(t.path(), &["foer", "2025"], SVAR);
    assert_eq!(kode, 0, "{ut}");
    assert!(ut.contains("Regnskapet er skrevet til 2025/regnskap.md."), "{ut}");
    assert!(ut.contains("OK: 8 hendelser i 2025 er ført etter modellen"), "{ut}");
    let md = fs::read_to_string(t.path().join("2025/regnskap.md")).unwrap();
    assert!(md.contains("| **Årsresultat** | 12 349 | -100 |"), "{md}");
    assert!(t.path().join("2025/spesifikasjoner.md").exists() && t.path().join("2025/saf-t.xml").exists());
    // Det som ble avgjort etter regel vises med regelen, og spørsmålene med valg.
    assert!(ut.contains("Gebyr kontohold") && ut.contains("Gebyr fra banken er en driftskostnad."), "{ut}");
    assert!(ut.contains("15.06.2025 gikk det ut 10 000 kr"), "{ut}");
    assert!(ut.contains("  1) Nedbetaling av lånet selskapet har fra deg"), "{ut}");
    assert!(ut.contains("Årsresultat") && ut.contains("12 349 kr"), "{ut}");
    // `bodil sjekk` er enig etterpå.
    assert_eq!(kjor(t.path(), &["sjekk", "2025"], "").0, 0);
}

#[test]
fn svarene_lagres_underveis_og_oekten_kan_fortsette() {
    let t = mappe();
    // Svarer på de to første spørsmålene og avslutter.
    let (kode, ut) = kjor(t.path(), &["foer", "2025"], "1\n1\nq\n");
    assert_eq!(kode, 0, "{ut}");
    assert!(ut.contains("Svarene er lagret"), "{ut}");
    assert!(!t.path().join("2025/regnskap.md").exists());
    let svar = fs::read_to_string(t.path().join("2025/svar.yaml")).unwrap();
    assert!(svar.contains("id: \"fremfoert\"") && svar.contains("id: \"fjor\""), "{svar}");
    // Neste gang fortsetter den på første ubesvarte spørsmål.
    let (_, ut) = kjor(t.path(), &["foer", "2025"], "q\n");
    assert!(ut.contains("15.06.2025 gikk det ut 10 000 kr"), "{ut}");
    assert!(!ut.contains("Hadde selskapet underskudd til fremføring"), "{ut}");
    // Slutten på inndata er det samme som å avslutte: ingenting skrives.
    let (kode, _) = kjor(t.path(), &["foer", "2025"], "");
    assert_eq!(kode, 0);
    assert!(!t.path().join("2025/regnskap.md").exists());
}

#[test]
fn angre_tar_tilbake_forrige_svar() {
    let t = mappe();
    let (_, ut) = kjor(t.path(), &["foer", "2025"], "1\n1\n1\na\nq\n");
    // Etter «a» stilles spørsmålet om utbetalingen på nytt.
    assert_eq!(ut.matches("15.06.2025 gikk det ut 10 000 kr").count(), 2, "{ut}");
    let svar = fs::read_to_string(t.path().join("2025/svar.yaml")).unwrap();
    assert!(!svar.contains("linje-4"), "{svar}");
}

#[test]
fn ugyldig_svar_spoer_paa_nytt_uten_aa_lagre_noe() {
    let t = mappe();
    let (_, ut) = kjor(t.path(), &["foer", "2025"], "9\nhei\nq\n");
    assert!(ut.contains("«9» er ikke et av valgene.") && ut.contains("«hei» er ikke et av valgene."), "{ut}");
    assert!(!t.path().join("2025/svar.yaml").exists());
}

#[test]
fn et_sperret_valg_kan_ikke_velges_og_sier_hvorfor() {
    let t = mappe();
    fs::write(t.path().join("2025/bankeksport.csv"), BANK.replace("-10000", "-16000")).unwrap();
    let (_, ut) = kjor(t.path(), &["foer", "2025"], "1\n1\n2\nq\n");
    assert!(ut.contains("Kan ikke velges:") && ut.contains("Fri egenkapital i sist godkjente balanse er 15 000 kr"), "{ut}");
    assert!(ut.contains("Valg 2 kan ikke brukes"), "{ut}");
    assert!(!fs::read_to_string(t.path().join("2025/svar.yaml")).unwrap().contains("linje-4"));
}

#[test]
fn et_svar_utenfor_modellen_stopper_og_forklarer() {
    let t = mappe();
    let (kode, ut) = kjor(t.path(), &["foer", "2025"], "1\n1\n3\n");
    assert_eq!(kode, 1, "{ut}");
    assert!(ut.contains("utenfor det Bodil kan føre") && ut.contains("regnskapsfører"), "{ut}");
    assert!(ut.contains("bodil foer 2025 --angre linje-4"), "{ut}");
    assert!(!t.path().join("2025/regnskap.md").exists());
    // Angre fra kommandolinja åpner spørsmålet igjen.
    assert_eq!(kjor(t.path(), &["foer", "2025", "--angre", "linje-4"], "").0, 0);
    let (_, ut) = kjor(t.path(), &["foer", "2025"], "q\n");
    assert!(ut.contains("15.06.2025 gikk det ut 10 000 kr"), "{ut}");
}

#[test]
fn feil_saldo_stopper_foer_noe_skrives() {
    let t = mappe();
    let (_, ut) = kjor(t.path(), &["foer", "2025"], "1\n1\n2\n67000\nq\n");
    assert!(ut.contains("Banken sier 67 000 kr") && ut.contains("Forskjellen er 413 kr"), "{ut}");
    assert!(!t.path().join("2025/regnskap.md").exists());
}

#[test]
fn nei_til_aa_skrive_lar_svarene_staa() {
    let t = mappe();
    let (kode, ut) = kjor(t.path(), &["foer", "2025"], &SVAR.replace("j\n", "n\n"));
    assert_eq!(kode, 0, "{ut}");
    assert!(!t.path().join("2025/regnskap.md").exists());
    assert!(ut.contains("bodil foer 2025 --skriv"), "{ut}");
    let (kode, ut) = kjor(t.path(), &["foer", "2025", "--skriv"], "");
    assert_eq!(kode, 0, "{ut}");
    assert!(t.path().join("2025/regnskap.md").exists());
}

#[test]
fn et_haandfoert_regnskap_overskrives_ikke_uten_videre() {
    let t = mappe();
    fs::write(t.path().join("2025/regnskap.md"), "# Regnskap 2025, Mitt eget\n").unwrap();
    let (kode, ut) = kjor(t.path(), &["foer", "2025"], SVAR);
    assert_eq!(kode, 2, "{ut}");
    assert!(ut.contains("--overskriv"), "{ut}");
    assert_eq!(fs::read_to_string(t.path().join("2025/regnskap.md")).unwrap(), "# Regnskap 2025, Mitt eget\n");
    assert_eq!(kjor(t.path(), &["foer", "2025", "--skriv", "--overskriv"], "").0, 0);
}

#[test]
fn mangler_noe_sier_den_hva_og_hvordan() {
    let t = tempfile::tempdir().unwrap();
    fs::write(t.path().join("selskap.example.yaml"), SELSKAP).unwrap();
    let (kode, ut) = kjor(t.path(), &["foer", "2025"], "");
    assert_eq!(kode, 2);
    assert!(ut.contains("Kopier selskap.example.yaml til selskap.yaml"), "{ut}");
    fs::write(t.path().join("selskap.yaml"), SELSKAP).unwrap();
    let (kode, ut) = kjor(t.path(), &["foer", "2025"], "");
    assert_eq!(kode, 2);
    assert!(ut.contains("Fant ikke 2025/bankeksport.csv") && ut.contains("dato, beskrivelse og belop"), "{ut}");
}

#[test]
fn et_laast_aar_kan_ikke_foeres_paa_nytt() {
    let t = mappe();
    assert_eq!(kjor(t.path(), &["foer", "2025"], SVAR).0, 0);
    assert_eq!(kjor(t.path(), &["laas", "2025"], "").0, 0);
    let (kode, ut) = kjor(t.path(), &["foer", "2025"], "");
    assert_eq!(kode, 2);
    assert!(ut.contains("2025 er låst"), "{ut}");
}

#[test]
fn foeringen_staar_i_loggen_uten_fodselsnummer() {
    let t = mappe();
    kjor(t.path(), &["foer", "2025"], SVAR);
    let (_, ut) = kjor(t.path(), &["logg"], "");
    assert!(ut.contains("foer 2025  OK") && ut.contains("fil: 2025/regnskap.md"), "{ut}");
    let alt = ut + &fs::read_to_string(t.path().join("2025/regnskap.md")).unwrap() + &fs::read_to_string(t.path().join("2025/svar.yaml")).unwrap();
    assert!(!alt.contains("01010112345"), "fødselsnummer skal ikke i logg, regnskap eller svar");
}
