//! Innsendingen for et år der selskapet har lånt penger til et datterselskap: tallgrunnlaget,
//! skattemeldingen med næringsspesifikasjonen og årsregnskapet, kontrollert mot skjemaene.
//! Regnskapet er fixturen fra utlaan.rs (året etter at lånet ble gitt), og tallene er syntetiske.

use ekorn_core::dokumenter::{self as d, ConfigInn};
use ekorn_core::innsending::config::{self, SkattemeldingKonfig};
use ekorn_core::innsending::skatt;

mod brreg_skjema;
mod innsending_felles;

use innsending_felles::{kontroller, post, sum, underskjema};

const SELSKAP: &str = r#"
selskap:
  navn: "Test Holding AS"
  org_nummer: "999999999"
  daglig_leder: "Kari Eier"
  styreleder: "Kari Eier"
  forretningsadresse: "Testgata 1, 0001 Oslo"
  kontakt_epost: "kari@example.no"
  stiftelsesaar: 2020
  stiftelsesdato: "2020-03-14"
  aksjekapital: 30000
aksjonaerer:
  - navn: "Kari Eier"
    fodselsnummer: "24847799354"
    antall_aksjer: 100
    aksjeklasse: "ordinære"
    innbetalt_kapital_per_aksje: 300
aapningsbalanse:
  bankinnskudd: 300000
  annen_egenkapital: 320000
laantakere:
  - selskap: "Fjordheim Teknologi AS"
    org_nummer: "987654321"
eierposter:
  - selskap: "Fjordheim Teknologi AS"
    org_nummer: "987654321"
    eierandel_prosent: 100
    kostpris: 50000
"#;

/// 2027: lånet til datterselskapet er 140 000 kr (186 000 kr året før), og rentene er 9 000 kr
/// (10 000 kr året før).
const MD_2027: &str = include_str!("../../../tests/fixtures/regnskap/regnskap.utlaan.2027.md");

fn config_2027() -> String {
    d::config(MD_2027, SELSKAP, &ConfigInn { formuesverdi_aksjer: Some(5_000_000), ..Default::default() }).unwrap()
}

#[test]
fn tallgrunnlaget_har_laanet_og_rentene_med_fjoraaret() {
    let yaml = config_2027();
    for linje in ["    laan_til_foretak_i_samme_konsern: 140000\n", "  renteinntekt_fra_foretak_i_samme_konsern: 9000\n", "      laan_til_foretak_i_samme_konsern: 186000\n", "    renteinntekt_fra_foretak_i_samme_konsern: 10000\n"] {
        assert!(yaml.contains(linje), "mangler {linje:?}: {yaml}");
    }
    // Uten lån til tilknyttet selskap står ikke den linja der.
    assert!(!yaml.contains("laan_til_tilknyttet_selskap"), "{yaml}");
    let r = config::les_aarsregnskap(&yaml).unwrap();
    assert_eq!(r.balanse.laan_til_foretak_i_samme_konsern, 140_000.0);
    assert_eq!(r.balanse.sum_anleggsmidler(), 190_000.0);
    assert_eq!(r.resultat.sum_finansinntekter(), 9_000.0);
    assert_eq!(r.balanse.sum_eiendeler(), r.balanse.sum_egenkapital_og_gjeld());
}

/// Rentene fra datterselskapet er skattepliktige fullt ut: 22 % av 9 000 - 900.
#[test]
fn rentene_paa_laanet_er_skattepliktige() {
    let r = config::les_aarsregnskap(&config_2027()).unwrap();
    let b = skatt::beregn_skatt(&r.resultat, &SkattemeldingKonfig::default());
    assert_eq!((b.skattepliktig_inntekt_netto, b.beregnet_skatt), (8_100.0, 1_782.0));
}

#[test]
fn skattemeldingen_for_et_aar_med_laan_til_datterselskap() {
    let b = kontroller("utlaan 2027", &config_2027());
    let ns = &b.naeringsspesifikasjon;
    assert_eq!(post(ns, "1320"), Some(140_000));
    assert_eq!(post(ns, "8030"), Some(9_000));
    assert_eq!(post(ns, "8050"), None);
    assert_eq!(sum(ns, "sumBalanseverdiForAnleggsmiddel"), 190_000);
    assert_eq!(sum(ns, "sumFinansinntekt"), 9_000);
    // Formuen bak aksjene: aksjene i datterselskapet (50 000), banken (175 198) og lånet (140 000).
    assert_eq!(b.formue, Some((365_198, 0)));
}

#[test]
fn aarsregnskapet_har_laanet_og_rentene_paa_egne_linjer() {
    let x = underskjema(&config_2027());
    assert!(x.contains(r#"<laanForetakSammeKonsern><aarets orid="6500">140000</aarets><fjoraarets orid="7093">186000</fjoraarets></laanForetakSammeKonsern>"#), "{x}");
    assert!(x.contains(r#"<renteinntektSammeKonsern><aarets orid="149">9000</aarets><fjoraarets orid="7029">10000</fjoraarets></renteinntektSammeKonsern>"#), "{x}");
    assert!(x.contains(r#"<sumFinansielleAnleggsmidler><aarets orid="5267">190000</aarets><fjoraarets orid="8014">236000</fjoraarets></sumFinansielleAnleggsmidler>"#), "{x}");
    assert!(x.contains(r#"<sumFinansinntekter><aarets orid="153">9000</aarets>"#), "{x}");
    assert!(x.contains(r#"<fordringerForfallerMerEnnEttAarEtterRegnskapsaaretsSlutt orid="39938">140000</fordringerForfallerMerEnnEttAarEtterRegnskapsaaretsSlutt>"#), "{x}");
    assert!(!x.contains("laanTilknyttetSelskapFelleskontrollertVirksomhet") && !x.contains("annenFordring"), "{x}");
}

/// Uten lån har verken tallgrunnlaget eller årsregnskapet linjene.
#[test]
fn et_aar_uten_laan_har_ingen_av_linjene() {
    let yaml = include_str!("../../../tests/fixtures/config.golden.yaml");
    assert!(!yaml.contains("laan_til") && !yaml.contains("renteinntekt_fra"), "{yaml}");
    let x = underskjema(yaml);
    assert!(!x.contains("laanForetakSammeKonsern") && !x.contains("renteinntektSammeKonsern") && !x.contains("noteKundefordringer"), "{x}");
}
