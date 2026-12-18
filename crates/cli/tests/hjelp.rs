//! Det en ny bruker møter: hva `bodil` sier uten argumenter, hjelpen, og at ingenting
//! ugjenkallelig skjer uten et spørsmål.

use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

const SELSKAP: &str = include_str!("../../../selskap.example.yaml");
const BANK: &str = include_str!("../../../bankeksport.example.csv");

fn kjor(rot: &Path, args: &[&str], inn: &str) -> (i32, String) {
    let mut barn = Command::new(env!("CARGO_BIN_EXE_bodil")).arg("--mappe").arg(rot).args(args).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    barn.stdin.take().unwrap().write_all(inn.as_bytes()).unwrap();
    let ut = barn.wait_with_output().unwrap();
    (ut.status.code().unwrap(), String::from_utf8_lossy(&ut.stdout).into_owned() + &String::from_utf8_lossy(&ut.stderr))
}

#[test]
fn en_tom_mappe_faar_en_start_her() {
    let t = tempfile::tempdir().unwrap();
    let (kode, ut) = kjor(t.path(), &[], "");
    assert_eq!(kode, 0, "{ut}");
    assert!(ut.contains("Start her") && ut.contains("selskap.yaml") && ut.contains("bodil foer"), "{ut}");
    // Med selskapet på plass, men ingen år: neste steg er bankeksporten.
    fs::write(t.path().join("selskap.yaml"), SELSKAP).unwrap();
    let (_, ut) = kjor(t.path(), &[], "");
    assert!(ut.contains("--bank"), "{ut}");
    assert!(!ut.contains("Start her: lag selskap.yaml"), "{ut}");
}

#[test]
fn hjelpen_forklarer_kommandoene_i_rekkefoelge() {
    let t = tempfile::tempdir().unwrap();
    for arg in ["hjelp", "--help", "-h", "help"] {
        let (kode, ut) = kjor(t.path(), &[arg], "");
        assert_eq!(kode, 0, "{arg}: {ut}");
        let (foer, laas) = (ut.find("bodil foer").unwrap(), ut.find("bodil laas").unwrap());
        assert!(foer < laas, "{ut}");
        for del in ["--angre", "--skriv", "--bank", "bodil gjennomgang", "bodil logg", "kan ikke angres"] {
            assert!(ut.contains(del), "mangler {del}: {ut}");
        }
    }
}

#[test]
fn en_ukjent_kommando_sier_det_og_foreslaar_den_naermeste() {
    let t = tempfile::tempdir().unwrap();
    let (kode, ut) = kjor(t.path(), &["fore", "2025"], "");
    assert_eq!(kode, 2);
    assert!(ut.contains("Ukjent kommando «fore»") && ut.contains("bodil foer"), "{ut}");
    let (_, ut) = kjor(t.path(), &["las"], "");
    assert!(ut.contains("bodil laas"), "{ut}");
}

#[test]
fn aa_laase_krever_en_bekreftelse() {
    let t = tempfile::tempdir().unwrap();
    fs::create_dir(t.path().join("2025")).unwrap();
    fs::write(t.path().join("selskap.yaml"), SELSKAP).unwrap();
    fs::write(t.path().join("2025/bankeksport.csv"), BANK).unwrap();
    assert_eq!(kjor(t.path(), &["foer", "2025"], "1\n2\n100\n\n\n\n\n\n\n\n2\n01.06.2025\n67413\n1\n1\nj\n").0, 0);
    // Uten svar, eller med noe annet enn årstallet, låses ingenting.
    for inn in ["", "j\n", "2024\n"] {
        let (kode, ut) = kjor(t.path(), &["laas", "2025"], inn);
        assert_eq!(kode, 2, "{ut}");
        assert!(ut.contains("kan ikke angres") && ut.contains("Skriv 2025 for å låse"), "{ut}");
        assert!(ut.contains("protokoll.md finnes ikke"), "advarselen skal komme før spørsmålet: {ut}");
        assert!(!t.path().join("2025/laast.json").exists());
    }
    let (kode, ut) = kjor(t.path(), &["laas", "2025"], "2025\n");
    assert_eq!(kode, 0, "{ut}");
    assert!(t.path().join("2025/laast.json").exists());
}

#[test]
fn status_sier_fra_om_frister_som_har_gaatt_ut() {
    let t = tempfile::tempdir().unwrap();
    fs::create_dir(t.path().join("2020")).unwrap();
    fs::write(t.path().join("selskap.yaml"), SELSKAP).unwrap();
    fs::write(t.path().join("2020/bankeksport.csv"), "dato,beskrivelse,belop\n2020-01-15,Gebyr,-50\n").unwrap();
    let (_, ut) = kjor(t.path(), &[], "");
    assert!(ut.contains("Fristene for 2020 har gått ut") && ut.contains("31.07.2021"), "{ut}");
}

#[test]
fn innsending_uten_config_sier_hvordan_den_lages() {
    let t = tempfile::tempdir().unwrap();
    fs::create_dir(t.path().join("2025")).unwrap();
    let (kode, ut) = kjor(t.path(), &["innsending", "2025"], "");
    assert_eq!(kode, 2, "{ut}");
    assert!(ut.contains("Fant ikke 2025/config.yaml") && ut.contains("bodil config 2025"), "{ut}");
}
