//! SAF-T Financial og spesifikasjoner. Fasiten i tests/fixtures/utdata/ er skrevet av
//! scripts/tla_sjekk.py (med TLC), og SAF-T-filene der er gyldige mot Skatteetatens XSD.
//! Rust skal gi nøyaktig de samme filene.

use bodil_core::spor::{sjekk, Selskap, Sjekk};
use bodil_core::{saft, spes};

const SELSKAP: &str = include_str!("../../../selskap.example.yaml");
const GRUNN: &str = include_str!("../../../tests/fixtures/utdata/grunn.regnskap.md");
const LEVERANDOR: &str = include_str!("../../../tests/fixtures/utdata/leverandor.regnskap.md");

fn kjor(regnskap: &str) -> (Sjekk, Selskap) {
    let selskap = Selskap::les(SELSKAP).unwrap();
    (sjekk(regnskap, Some(&selskap)).unwrap(), selskap)
}

fn fasit(tekst: &str) -> String {
    tekst.replace("{VERSJON}", env!("CARGO_PKG_VERSION"))
}

/// Første linje som er ulik, så en feil er lett å lese.
fn like(faktisk: &str, forventet: &str) {
    for (n, (a, b)) in faktisk.lines().zip(forventet.lines()).enumerate() {
        assert_eq!(a, b, "linje {}", n + 1);
    }
    assert_eq!(faktisk.lines().count(), forventet.lines().count(), "antall linjer");
    assert_eq!(faktisk, forventet);
}

#[test]
fn saft_1_30_er_lik_fasiten() {
    let (s, selskap) = kjor(GRUNN);
    like(&saft::bygg(&s, &selskap, "1.30", "2026-01-02").unwrap(), &fasit(include_str!("../../../tests/fixtures/utdata/grunn.saf-t.1.30.xml")));
}

#[test]
fn saft_1_40_med_leverandoer_avsetning_og_salg_er_lik_fasiten() {
    let (s, selskap) = kjor(LEVERANDOR);
    like(&saft::bygg(&s, &selskap, "1.40", "2026-01-02").unwrap(), &fasit(include_str!("../../../tests/fixtures/utdata/leverandor.saf-t.1.40.xml")));
}

#[test]
fn spesifikasjoner_er_like_fasiten() {
    like(&spes::bygg(&kjor(GRUNN).0).unwrap(), include_str!("../../../tests/fixtures/utdata/grunn.spesifikasjoner.md"));
    like(&spes::bygg(&kjor(LEVERANDOR).0).unwrap(), include_str!("../../../tests/fixtures/utdata/leverandor.spesifikasjoner.md"));
}

#[test]
fn foedselsnummer_kommer_aldri_ut() {
    assert!(SELSKAP.contains("24847799354"), "eksempelfila skal ha et fødselsnummer å lete etter");
    let (s, selskap) = kjor(LEVERANDOR);
    assert!(!format!("{selskap:?}").contains("24847799354"), "fødselsnummer skal ikke engang leses inn");
    for versjon in ["1.30", "1.40"] {
        let xml = saft::bygg(&s, &selskap, versjon, "2026-01-02").unwrap();
        assert!(!xml.contains("24847799354"));
        assert!(xml.contains("<Name>Kari Nordmann</Name>"));
    }
    assert!(!spes::bygg(&s).unwrap().contains("24847799354"));
}

#[test]
fn eier_som_er_selskap_faar_org_nummer() {
    let yaml = SELSKAP.replace("    fodselsnummer: \"24847799354\"", "    org_nummer: \"999 888 777\"");
    let selskap = Selskap::les(&yaml).unwrap();
    let s = sjekk(GRUNN, Some(&selskap)).unwrap();
    let xml = saft::bygg(&s, &selskap, "1.30", "2026-01-02").unwrap();
    assert!(xml.contains("<Owner>\n<RegistrationNumber>999888777</RegistrationNumber>\n<Name>Kari Nordmann</Name>"), "{xml}");
}

#[test]
fn versjon_1_30_har_en_konto_per_eier_og_1_40_flere() {
    let (s, selskap) = kjor(LEVERANDOR);
    let eier = |v: &str| {
        let xml = saft::bygg(&s, &selskap, v, "2026-01-02").unwrap();
        let (a, b) = (xml.find("<Owner>").unwrap(), xml.find("</Owner>").unwrap());
        xml[a..b].matches("<AccountID>").count()
    };
    assert_eq!((eier("1.30"), eier("1.40")), (1, 2));
}

#[test]
fn ugyldig_org_nummer_stopper() {
    let selskap = Selskap::les(&SELSKAP.replace("org_nummer: \"123456789\"", "org_nummer: \"12345\"")).unwrap();
    let s = sjekk(GRUNN, Some(&selskap)).unwrap();
    assert!(saft::bygg(&s, &selskap, "1.30", "2026-01-02").unwrap_err().contains("org_nummer"));
}

#[test]
fn et_aar_modellen_nekter_gir_ingen_filer() {
    let (s, selskap) = kjor(&GRUNN.replace("| Utbytte til aksjonaer | -10 000 |", "| Utbytte til aksjonaer | -20 000 |"));
    assert!(!s.avvik.is_empty());
    assert!(saft::bygg(&s, &selskap, "1.30", "2026-01-02").is_err());
    assert!(spes::bygg(&s).is_err());
}

#[test]
fn ukjent_versjon_avvises() {
    let (s, selskap) = kjor(GRUNN);
    assert!(saft::bygg(&s, &selskap, "1.20", "2026-01-02").is_err());
    assert_eq!((saft::versjon_for(2026), saft::versjon_for(2027)), ("1.30", "1.40"));
}

#[test]
fn adresse_deles_i_gate_postnummer_og_sted() {
    let d = saft::del_adresse;
    assert_eq!(d("Eksempelgata 1, 0001 Oslo"), ("Eksempelgata 1".into(), "0001".into(), "Oslo".into()));
    assert_eq!(d("  Storgata 12B 7010  Trondheim "), ("Storgata 12B".into(), "7010".into(), "Trondheim".into()));
    assert_eq!(d("Postboks 1"), ("Postboks 1".into(), String::new(), String::new()));
    assert_eq!(d("5003 Bergen"), (String::new(), "5003".into(), "Bergen".into()));
}
