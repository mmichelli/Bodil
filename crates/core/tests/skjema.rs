//! Selskapsskjemaet i vinduet: Jonas bruker ikke terminalen og har ikke et tekstprogram
//! for YAML. Skjemaet fyller malen, sjekker tallene før noe skrives, og rører aldri en
//! selskap.yaml med selskapets egne opplysninger.

use std::fs;

use ekorn_core::kjerne;
use ekorn_core::skjema::{self, Eierpost, Skjema};
use ekorn_core::spor::Selskap;

/// Syntetiske numre: org.nr. med riktig kontrollsiffer, og testfødselsnummeret fra malen.
const ORGNR: &str = "915429882";
const FNR: &str = "24847799354";

fn jonas() -> Skjema {
    Skjema {
        navn: "Fjellbekk Invest AS".into(),
        org_nummer: ORGNR.into(),
        leder: "Jonas Fjell".into(),
        adresse: "Bekkveien 2, 0450 Oslo".into(),
        epost: "jonas@example.no".into(),
        stiftelsesdato: "14.03.2025".into(),
        aksjekapital: 30_000,
        eier: "Jonas Fjell".into(),
        fodselsnummer: FNR.into(),
        antall_aksjer: 300,
        bankinnskudd: 30_000,
        annen_egenkapital: 0,
        laan_fra_aksjonaer: 0,
        avsatt_utbytte: 0,
        betalbar_skatt: 0,
        leverandoergjeld: 0,
        eierposter: Vec::new(),
    }
}

#[test]
fn et_utfylt_skjema_gir_en_selskap_yaml_som_leses_og_ikke_har_eksempeldata() {
    let t = tempfile::tempdir().unwrap();
    assert!(skjema::kan_fylles(t.path()));
    let mut s = jonas();
    s.eierposter.push(Eierpost { selskap: "Bekk Design AS".into(), org_nummer: "920000010".into(), eierandel_prosent: "100".into(), kostpris: 30_000, kjopt_aar: Some(2025) });
    assert!(skjema::feil(&s).is_empty(), "{:?}", skjema::feil(&s));
    skjema::skriv(t.path(), &s).unwrap();
    let yaml = fs::read_to_string(t.path().join("selskap.yaml")).unwrap();
    let selskap = Selskap::les(&yaml).unwrap();
    assert_eq!(selskap.navn, "Fjellbekk Invest AS");
    assert_eq!(selskap.org_nummer, ORGNR);
    assert_eq!(selskap.stiftelsesaar, Some(2025));
    assert_eq!(selskap.aksjekapital, 3_000_000, "øre");
    assert_eq!(selskap.aapning.bank, 3_000_000);
    assert_eq!(selskap.eierposter.len(), 1);
    assert_eq!(selskap.eierposter[0].kjopt_aar, Some(2025));
    assert!(kjerne::eksempeldata(&selskap).is_none(), "{:?}", kjerne::eksempeldata(&selskap));
    // Forklaringene i malen står igjen, og ingenting fra eksempelet.
    assert!(yaml.contains("# Åpningsbalanse") && yaml.contains("stiftelsesdato: \"2025-03-14\""), "{yaml}");
    for eksempel in ["Eksempel Holding", "Kari Nordmann", "Fjordheim", "123456789", "Eksempelgata"] {
        assert!(!yaml.contains(&format!("\"{eksempel}")) && !yaml.contains(&format!(": {eksempel}")), "{eksempel} står igjen:\n{yaml}");
    }
    assert!(yaml.contains("innbetalt_kapital_per_aksje: 100"), "{yaml}");
    // .gitignore kommer med, så fødselsnummeret holdes utenfor git.
    assert!(t.path().join(".gitignore").exists());
    // Nå har fila selskapets egne opplysninger, og skjemaet skriver ikke over dem.
    assert!(!skjema::kan_fylles(t.path()));
    let feil = skjema::skriv(t.path(), &jonas()).unwrap_err();
    assert!(feil.contains("selskap.yaml") && feil.contains("Ingenting er endret"), "{feil}");
}

#[test]
fn malen_med_eksempeldata_kan_fylles_ut_fra_skjemaet() {
    let t = tempfile::tempdir().unwrap();
    kjerne::start(t.path()).unwrap();
    assert!(skjema::kan_fylles(t.path()));
    skjema::skriv(t.path(), &jonas()).unwrap();
    let selskap = Selskap::les(&fs::read_to_string(t.path().join("selskap.yaml")).unwrap()).unwrap();
    assert_eq!(selskap.navn, "Fjellbekk Invest AS");
    assert!(selskap.eierposter.is_empty());
}

#[test]
fn feil_i_skjemaet_sies_ved_feltet_og_ingenting_skrives() {
    let t = tempfile::tempdir().unwrap();
    let mut s = jonas();
    s.org_nummer = "915429883".into();
    s.fodselsnummer = "24847799355".into();
    s.stiftelsesdato = "31.02.2025".into();
    s.navn = " ".into();
    s.antall_aksjer = 0;
    s.eierposter.push(Eierpost { selskap: "Bekk Design AS".into(), org_nummer: "12345".into(), eierandel_prosent: "mye".into(), kostpris: 1, kjopt_aar: None });
    let feil = skjema::feil(&s);
    let felt: Vec<&str> = feil.iter().map(|(f, _)| *f).collect();
    for f in ["navn", "org_nummer", "fodselsnummer", "stiftelsesdato", "antall_aksjer", "eierpost.org_nummer", "eierpost.eierandel_prosent"] {
        assert!(felt.contains(&f), "{f} mangler i {feil:?}");
    }
    // Fødselsnummeret står aldri i en melding.
    assert!(feil.iter().all(|(_, m)| !m.contains("24847799355")), "{feil:?}");
    assert!(skjema::skriv(t.path(), &s).is_err());
    assert!(!t.path().join("selskap.yaml").exists());
}

#[test]
fn aapningsbalansen_som_ikke_gaar_opp_sies_med_forskjellen() {
    let mut s = jonas();
    s.betalbar_skatt = 1_820;
    let feil = skjema::feil(&s);
    let (_, m) = feil.iter().find(|(f, _)| *f == "aapningsbalanse").expect("balansen går ikke opp");
    assert!(m.contains("1 820 kr"), "{m}");
    // Kjøpt i et år Ekorn fører: ikke med i åpningsbalansen.
    let mut s = jonas();
    s.eierposter.push(Eierpost { selskap: "Bekk Design AS".into(), org_nummer: "920000010".into(), eierandel_prosent: "40".into(), kostpris: 10_000, kjopt_aar: None });
    assert!(skjema::feil(&s).iter().any(|(f, _)| *f == "aapningsbalanse"));
    s.bankinnskudd = 20_000;
    assert!(skjema::feil(&s).is_empty(), "{:?}", skjema::feil(&s));
}

#[test]
fn et_nummer_med_feil_lengde_sier_hvor_mange_siffer_som_er_skrevet() {
    let mut s = jonas();
    s.org_nummer = "91542988".into();
    s.fodselsnummer = "2484779935".into();
    let feil = skjema::feil(&s);
    let org = &feil.iter().find(|(f, _)| *f == "org_nummer").unwrap().1;
    assert!(org.contains("skrevet 8 siffer") && org.contains("9 siffer"), "{org}");
    let fnr = &feil.iter().find(|(f, _)| *f == "fodselsnummer").unwrap().1;
    assert!(fnr.contains("skrevet 10 siffer") && fnr.contains("11 siffer"), "{fnr}");
    assert!(!fnr.contains("2484779935"), "{fnr}");
    // Mellomrom teller ikke som feil lengde: «915 429 882» er 9 siffer.
    s.org_nummer = "915 429 883".into();
    let org = skjema::feil(&s).into_iter().find(|(f, _)| *f == "org_nummer").unwrap().1;
    assert!(org.contains("kontrollsiffer") && !org.contains("du har skrevet"), "{org}");
    // Et tomt felt ber om nummeret, i stedet for å telle 0 siffer.
    s.fodselsnummer = String::new();
    let fnr = skjema::feil(&s).into_iter().find(|(f, _)| *f == "fodselsnummer").unwrap().1;
    assert!(fnr.starts_with("Skriv") && !fnr.contains("0 siffer"), "{fnr}");
}

#[test]
fn en_balanse_som_ikke_gaar_opp_med_en_eierpost_viser_til_eierpostene() {
    let mut s = jonas();
    s.eierposter.push(Eierpost { selskap: "Bekk Design AS".into(), org_nummer: "920000010".into(), eierandel_prosent: "40".into(), kostpris: 10_000, kjopt_aar: None });
    let m = skjema::feil(&s).into_iter().find(|(f, _)| *f == "aapningsbalanse").unwrap().1;
    assert!(m.contains("Aksjer selskapet eier") && m.contains("kjøpsår"), "{m}");
}

#[test]
fn eksempelets_egne_kommentarer_kommer_ikke_med_i_fila() {
    let t = tempfile::tempdir().unwrap();
    skjema::skriv(t.path(), &jonas()).unwrap();
    let yaml = fs::read_to_string(t.path().join("selskap.yaml")).unwrap();
    for rest in ["her: brukt til", "Bytt ut eksempeldataene", "kopier den", "syntetisk testnummer"] {
        assert!(!yaml.contains(rest), "«{rest}» står igjen:\n{yaml}");
    }
    assert!(yaml.contains("skal IKKE i git"), "{yaml}");
    // Og på engelsk: setningen om lånet slutter fortsatt pent.
    let en = ekorn_core::sprak::med(ekorn_core::sprak::Sprak::En, || skjema::yaml(kjerne::MAL_SELSKAP[1].1, &jonas()));
    for rest in ["here: used", "Replace the example data", "copy it to", "synthetic test number"] {
        assert!(!en.contains(rest), "«{rest}» står igjen:\n{en}");
    }
    assert!(en.contains("start of the\n") && en.contains("# year.\n"), "{en}");
    assert!(en.contains("filled in from the form"), "{en}");
}
