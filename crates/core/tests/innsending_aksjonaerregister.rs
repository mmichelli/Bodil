//! Aksjonærregisteroppgaven (RF-1086 og RF-1086-U). Fasiten i
//! tests/fixtures/innsending/aksjonaerregister/ er skrevet av Wenche 1.19.0 (MIT): for hver
//! `<navn>.yaml` står feilmeldingene i `<navn>.feil.txt` og, når det ikke er feil, filene i
//! `<navn>.hovedskjema.xml` og `<navn>.underskjema_<n>.xml`. Rust skal gi det samme, og
//! filene skal være gyldige etter Skatteetatens skjema i skjema/rf-1086/.
//! Fødselsnumrene i fixturene er syntetiske.

use std::path::{Path, PathBuf};
use std::process::Command;

use bodil_core::innsending::{aksjonaerregister as ar, config};

fn rot() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn mappe() -> PathBuf {
    rot().join("tests/fixtures/innsending/aksjonaerregister")
}

fn les(fil: &Path) -> String {
    std::fs::read_to_string(fil).unwrap_or_else(|e| panic!("{}: {e}", fil.display()))
}

/// Navnene på alle tilfellene, sortert.
fn tilfeller() -> Vec<String> {
    let mut navn: Vec<String> = std::fs::read_dir(mappe()).unwrap().filter_map(|f| f.unwrap().file_name().to_str().and_then(|n| n.strip_suffix(".yaml")).map(str::to_string)).collect();
    navn.sort();
    navn
}

fn golden() -> String {
    les(&rot().join("tests/fixtures/config.golden.yaml"))
}

fn like(navn: &str, faktisk: &str, forventet: &str) {
    for (n, (a, b)) in faktisk.lines().zip(forventet.lines()).enumerate() {
        assert_eq!(a, b, "{navn}, linje {}", n + 1);
    }
    assert_eq!(faktisk, forventet, "{navn}");
}

#[test]
fn alle_tilfellene_gir_det_samme_som_wenche() {
    let alle = tilfeller();
    assert!(alle.len() >= 46, "fant bare {} tilfeller", alle.len());
    let (mut gyldige, mut med_feil, mut uleselige) = (0, 0, 0);
    for navn in &alle {
        let forventet_feil = les(&mappe().join(format!("{navn}.feil.txt")));
        let lest = config::les_aksjonaerregisteroppgave(&les(&mappe().join(format!("{navn}.yaml"))));
        if let Some(k) = forventet_feil.strip_prefix("KONFIG: ") {
            let e = lest.err().unwrap_or_else(|| panic!("{navn}: skulle ikke latt seg lese"));
            assert_eq!(format!("{} | {}", e.melding, e.felt), k.trim_end(), "{navn}");
            uleselige += 1;
            continue;
        }
        let o = lest.unwrap_or_else(|e| panic!("{navn}: {e}"));
        let forventet: Vec<&str> = forventet_feil.lines().collect();
        assert_eq!(ar::valider(&o), forventet, "{navn}");
        if !forventet.is_empty() {
            assert_eq!(ar::bygg_filer(&o).err(), Some(ar::valider(&o)), "{navn}: en oppgave med feil skal ikke bygges");
            med_feil += 1;
            continue;
        }
        let filer = ar::bygg_filer(&o).unwrap();
        assert_eq!(filer.len(), 1 + o.aksjonaerer.len(), "{navn}");
        let base = format!("aksjonaerregister_{}_{}", o.regnskapsaar, o.selskap.org_nummer);
        assert_eq!(filer[0].0, format!("{base}_hovedskjema.xml"), "{navn}");
        like(navn, &filer[0].1, &les(&mappe().join(format!("{navn}.hovedskjema.xml"))));
        for (i, (filnavn, innhold)) in filer.iter().enumerate().skip(1) {
            assert_eq!(*filnavn, format!("{base}_underskjema_{i}.xml"), "{navn}");
            like(navn, innhold, &les(&mappe().join(format!("{navn}.underskjema_{i}.xml"))));
        }
        gyldige += 1;
    }
    assert_eq!((gyldige, med_feil, uleselige), (20, 18, 9));
}

/// Validerer med xmllint mot Skatteetatens skjema. Uten xmllint hoppes testen over, med
/// mindre BODIL_XSD=1 (som CI setter), da er manglende xmllint en feil.
#[test]
fn filene_er_gyldige_etter_skatteetatens_skjema() {
    let paakrevd = std::env::var("BODIL_XSD").is_ok_and(|v| v == "1");
    if Command::new("xmllint").arg("--version").output().is_err() {
        assert!(!paakrevd, "BODIL_XSD=1, men xmllint er ikke installert");
        eprintln!("xmllint mangler, hopper over XSD-valideringen");
        return;
    }
    let tmp = tempfile::tempdir().unwrap();
    let mut antall = 0;
    for navn in tilfeller() {
        let Ok(o) = config::les_aksjonaerregisteroppgave(&les(&mappe().join(format!("{navn}.yaml")))) else { continue };
        let Ok(filer) = ar::bygg_filer(&o) else { continue };
        for (i, (_, innhold)) in filer.iter().enumerate() {
            let fil = tmp.path().join(format!("{navn}.{i}.xml"));
            std::fs::write(&fil, innhold).unwrap();
            let skjema = rot().join("skjema/rf-1086").join(if i == 0 { "aksjonaerregisteroppgaveHovedskjema.xsd" } else { "aksjonaerregisteroppgaveUnderskjema.xsd" });
            let ut = Command::new("xmllint").arg("--noout").arg("--schema").arg(&skjema).arg(&fil).output().unwrap();
            assert!(ut.status.success(), "{navn}, fil {i}: {}", String::from_utf8_lossy(&ut.stderr));
            antall += 1;
        }
    }
    assert!(antall >= 44, "validerte bare {antall} filer");
}

#[test]
fn fodselsnummer_vises_ikke_i_feilsoekingsutskrift() {
    let o = config::les_aksjonaerregisteroppgave(&golden()).unwrap();
    assert_eq!(o.aksjonaerer[0].fodselsnummer, "24847799354");
    let utskrift = format!("{o:?}");
    assert!(utskrift.contains("Kari Nordmann"));
    assert!(!utskrift.contains("24847799354"), "{utskrift}");
}

#[test]
fn fodselsnummer_staar_ikke_i_feilmeldingene() {
    let o = config::les_aksjonaerregisteroppgave(&golden().replace("24847799354", "24847799355")).unwrap();
    let feil = ar::valider(&o);
    assert_eq!(feil.len(), 1);
    assert!(!feil[0].contains("24847799355"));
}

#[test]
fn mellomrom_i_fodselsnummeret_godtas_og_skrives_ikke() {
    let o = config::les_aksjonaerregisteroppgave(&golden().replace("24847799354", "248477 99354")).unwrap();
    assert_eq!(ar::valider(&o), Vec::<String>::new());
    let filer = ar::bygg_filer(&o).unwrap();
    assert!(filer[1].1.contains(">24847799354</AksjonarFodselsnummer-datadef-1156>"));
}

/// YAML leser et tall uten anførselstegn som heltall og mister en ledende null.
/// Et tisifret heltall er derfor et fødselsnummer som begynte på 0.
#[test]
fn fodselsnummer_uten_anfoerselstegn_beholder_ledende_null() {
    let o = config::les_aksjonaerregisteroppgave(&golden().replace("\"24847799354\"", "01819010001")).unwrap();
    assert_eq!(o.aksjonaerer[0].fodselsnummer, "01819010001");
    assert_eq!(ar::valider(&o), Vec::<String>::new());
}

#[test]
fn org_nummeret_kontrolleres() {
    for (org, ok) in [("123456789", true), ("12345678", false), ("12345678x", false), ("1234567890", false)] {
        let o = config::les_aksjonaerregisteroppgave(&golden().replace("\"123456789\"", &format!("\"{org}\""))).unwrap();
        let feil = ar::valider(&o);
        assert_eq!(feil.is_empty(), ok, "{org}: {feil:?}");
        if !ok {
            assert_eq!(feil, ["Organisasjonsnummer må være 9 siffer."]);
        }
    }
}

#[test]
fn antall_aksjer_kan_ikke_vaere_negativt() {
    let yaml = golden().replace("antall_aksjer: 1000", "antall_aksjer: -1000");
    let o = config::les_aksjonaerregisteroppgave(&yaml).unwrap();
    assert!(ar::valider(&o).contains(&"Antall aksjer for Kari Nordmann kan ikke være negativt.".to_string()));
}

#[test]
fn tall_rundes_som_i_python() {
    // Halve rundes til partall, og hele tall skrives uten desimaler.
    assert_eq!(ar::desimaltall(0.125, 2, false), "0.12");
    assert_eq!(ar::desimaltall(0.375, 2, false), "0.38");
    assert_eq!(ar::desimaltall(10000.0, 2, false), "10000");
    assert_eq!(ar::desimaltall(10000.5, 2, false), "10000.50");
    assert_eq!(ar::desimaltall(9999.999, 2, false), "10000");
    assert_eq!(ar::desimaltall(0.1, 6, true), "0.1");
    assert_eq!(ar::desimaltall(30000.0 / 7.0, 6, true), "4285.714286");
    assert_eq!(ar::desimaltall(300.0, 6, true), "300");
}

#[test]
fn kontrollsifrene_i_fodselsnummeret() {
    assert!(ar::fnr_modulus11_ok("24847799354"));
    assert!(!ar::fnr_modulus11_ok("24847799355"));
    assert!(!ar::fnr_modulus11_ok("01018000000"));
    assert!(!ar::fnr_modulus11_ok("2484779935"));
    assert!(!ar::fnr_modulus11_ok("2484779935x"));
}
