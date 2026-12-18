//! Veiviseren mot disk: det terminalen og appen har felles. Et svar lagres bare når det
//! kan brukes, og et avvist svar endrer ingenting.

use std::fs;

use bodil_core::kjerne::{self, Svarutfall};
use bodil_core::veiviser as v;

const SELSKAP: &str = include_str!("../../../selskap.example.yaml");
const BANK: &str = include_str!("../../../bankeksport.example.csv");

fn mappe() -> tempfile::TempDir {
    let t = tempfile::tempdir().unwrap();
    fs::create_dir(t.path().join("2025")).unwrap();
    fs::write(t.path().join("selskap.yaml"), SELSKAP).unwrap();
    fs::write(t.path().join("2025/bankeksport.csv"), BANK).unwrap();
    t
}

fn svar(rot: &std::path::Path, valg: &str, felt: &[(&str, &str)]) -> Svarutfall {
    let vv = kjerne::veiviser_naa(rot, 2025).unwrap();
    let s = vv.neste.expect("et spørsmål venter");
    kjerne::veiviser_svar(rot, 2025, &s, valg, felt).unwrap()
}

fn lagret(u: Svarutfall) -> v::Veiviser {
    match u {
        Svarutfall::Lagret(vv) => vv,
        Svarutfall::Avvist(f) => panic!("avvist: {f}"),
    }
}

fn til_saldo(rot: &std::path::Path) {
    lagret(svar(rot, "ingen", &[]));
    lagret(svar(rot, "tall", &[("andre_driftskostnader", "100")]));
    let vv = lagret(svar(rot, "vedtatt", &[("vedtaksdato", "2025-06-01")]));
    assert_eq!(vv.neste.unwrap().id, "saldo");
}

#[test]
fn et_svar_lagres_og_neste_spoersmaal_kommer() {
    let t = mappe();
    let vv = lagret(svar(t.path(), "ingen", &[]));
    assert_eq!(vv.neste.unwrap().id, "fjor");
    assert!(fs::read_to_string(t.path().join("2025/svar.yaml")).unwrap().contains("fremfoert"));
}

#[test]
fn et_svar_som_ikke_kan_brukes_avvises_og_lagres_ikke() {
    let t = mappe();
    til_saldo(t.path());
    let foer = fs::read_to_string(t.path().join("2025/svar.yaml")).unwrap();
    match svar(t.path(), "oppgi", &[("belop", "1")]) {
        Svarutfall::Avvist(f) => assert!(f.contains("67 413"), "{f}"),
        Svarutfall::Lagret(_) => panic!("feil saldo ble godtatt"),
    }
    assert_eq!(fs::read_to_string(t.path().join("2025/svar.yaml")).unwrap(), foer);
    match svar(t.path(), "oppgi", &[("belop", "sekstisju")]) {
        Svarutfall::Avvist(f) => assert!(!f.is_empty()),
        Svarutfall::Lagret(_) => panic!("bokstaver ble godtatt som beløp"),
    }
}

#[test]
fn et_sperret_eller_ukjent_valg_avvises() {
    let t = mappe();
    let vv = kjerne::veiviser_naa(t.path(), 2025).unwrap();
    let s = vv.neste.unwrap();
    assert!(matches!(kjerne::veiviser_svar(t.path(), 2025, &s, "finnes-ikke", &[]).unwrap(), Svarutfall::Avvist(_)));
    assert!(!t.path().join("2025/svar.yaml").exists());
}

#[test]
fn angre_tar_bare_det_siste_svaret() {
    let t = mappe();
    til_saldo(t.path());
    lagret(svar(t.path(), "oppgi", &[("belop", "67413")]));
    lagret(svar(t.path(), "legg_til", &[("leverandoer", "A AS"), ("fakturadato", "2025-12-01"), ("belop", "100")]));
    lagret(svar(t.path(), "legg_til", &[("leverandoer", "B AS"), ("fakturadato", "2025-12-02"), ("belop", "200")]));
    assert_eq!(kjerne::veiviser_angre(t.path(), 2025, None).unwrap().as_deref(), Some("ubetalte"));
    let y = fs::read_to_string(t.path().join("2025/svar.yaml")).unwrap();
    assert!(y.contains("A AS") && !y.contains("B AS"), "{y}");
    // Med id: alle svar på det spørsmålet.
    assert_eq!(kjerne::veiviser_angre(t.path(), 2025, Some("linje-4")).unwrap().as_deref(), Some("linje-4"));
    assert_eq!(kjerne::veiviser_naa(t.path(), 2025).unwrap().neste.unwrap().id, "linje-4");
    assert_eq!(kjerne::veiviser_angre(t.path(), 2025, Some("tull")).unwrap(), None);
}

#[test]
fn et_laast_aar_tar_verken_svar_eller_angring() {
    let t = mappe();
    let vv = kjerne::veiviser_naa(t.path(), 2025).unwrap();
    let s = vv.neste.unwrap();
    fs::write(t.path().join("2025/laast.json"), "{}").unwrap();
    assert!(kjerne::veiviser_svar(t.path(), 2025, &s, "ingen", &[]).is_err());
    assert!(kjerne::veiviser_angre(t.path(), 2025, None).is_err());
}
