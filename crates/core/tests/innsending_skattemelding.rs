//! Skattemeldingen for AS: skatteberegning, næringsspesifikasjon (RF-1167), skattemelding
//! (RF-1028) og konvolutten de sendes i. Fasiten i tests/fixtures/innsending/skattemelding/
//! er skrevet av Wenche 1.19.0 (MIT): for hver `<navn>.yaml` står feilmeldingene i
//! `<navn>.feil.txt` og, når det ikke er feil, de tre dokumentene og tallene fra
//! skatteberegningen i `<navn>.skatt.txt`. Rust skal gi det samme, og dokumentene skal være
//! gyldige etter Skatteetatens skjema i skjema/skattemelding/.

use std::path::{Path, PathBuf};
use std::process::Command;

use bodil_core::innsending::config::{Resultatregnskap, SkattemeldingKonfig};
use bodil_core::innsending::{skatt, skattemelding as sm};

const PARTSNUMMER: u64 = 123456;

fn rot() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn mappe() -> PathBuf {
    rot().join("tests/fixtures/innsending/skattemelding")
}

fn les(fil: &Path) -> String {
    std::fs::read_to_string(fil).unwrap_or_else(|e| panic!("{}: {e}", fil.display()))
}

fn tilfeller() -> Vec<String> {
    let mut navn: Vec<String> = std::fs::read_dir(mappe()).unwrap().filter_map(|f| f.unwrap().file_name().to_str().and_then(|n| n.strip_suffix(".yaml")).map(str::to_string)).collect();
    navn.sort();
    navn
}

fn golden() -> String {
    les(&rot().join("tests/fixtures/config.golden.yaml"))
}

fn bygg(navn: &str) -> Result<sm::Bygg, Vec<String>> {
    sm::bygg(&les(&mappe().join(format!("{navn}.yaml"))), PARTSNUMMER, Some("dok-1"), navn.ends_with("skjoenn"))
}

fn valgfri(v: Option<i64>) -> String {
    v.map_or("None".to_string(), |v| v.to_string())
}

fn skatt_tekst(b: &sm::Bygg) -> String {
    let s = &b.beregning;
    let mut ut = String::new();
    for (navn, v) in [
        ("utbytte", s.utbytte),
        ("fritatt_utbytte", s.fritatt_utbytte),
        ("skattepliktig_utbytte", s.skattepliktig_utbytte),
        ("skattepliktig_inntekt_brutto", s.skattepliktig_inntekt_brutto),
        ("fradrag_underskudd", s.fradrag_underskudd),
        ("skattepliktig_inntekt_netto", s.skattepliktig_inntekt_netto),
        ("nytt_underskudd", s.nytt_underskudd),
        ("beregnet_skatt", s.beregnet_skatt),
        ("fritatt_gevinst_aksjer", s.fritatt_gevinst_aksjer),
        ("ikke_fradragsberettiget_tap_aksjer", s.ikke_fradragsberettiget_tap_aksjer),
    ] {
        ut += &format!("{navn}={v:.2}\n");
    }
    ut += &format!("verdi_foer_rabatt={}\nsamlet_gjeld={}\nverdi_bak_aksjene={}\n", valgfri(b.formue.map(|f| f.0)), valgfri(b.formue.map(|f| f.1)), valgfri(b.verdi_bak_aksjene));
    ut
}

#[test]
fn alle_tilfellene_gir_det_samme_som_wenche() {
    let alle = tilfeller();
    let (mut gyldige, mut med_feil) = (0, 0);
    for navn in &alle {
        let forventet_feil = les(&mappe().join(format!("{navn}.feil.txt")));
        let forventet: Vec<&str> = forventet_feil.lines().collect();
        match bygg(navn) {
            Err(feil) => {
                assert_eq!(feil, forventet, "{navn}");
                assert!(!forventet.is_empty(), "{navn}");
                med_feil += 1;
            }
            Ok(b) => {
                assert!(forventet.is_empty(), "{navn}: skulle gitt {forventet:?}");
                assert_eq!(skatt_tekst(&b), les(&mappe().join(format!("{navn}.skatt.txt"))), "{navn}");
                assert_eq!(b.naeringsspesifikasjon, les(&mappe().join(format!("{navn}.naeringsspesifikasjon.xml"))), "{navn}");
                assert_eq!(b.skattemelding, les(&mappe().join(format!("{navn}.skattemelding.xml"))), "{navn}");
                assert_eq!(b.konvolutt, les(&mappe().join(format!("{navn}.konvolutt.xml"))), "{navn}");
                gyldige += 1;
            }
        }
    }
    assert_eq!((gyldige, med_feil), (41, 19));
}

/// Validerer med xmllint mot Skatteetatens skjema. Uten xmllint hoppes testen over, med
/// mindre BODIL_XSD=1 (som CI setter), da er manglende xmllint en feil.
#[test]
fn dokumentene_er_gyldige_etter_skatteetatens_skjema() {
    let paakrevd = std::env::var("BODIL_XSD").is_ok_and(|v| v == "1");
    if Command::new("xmllint").arg("--version").output().is_err() {
        assert!(!paakrevd, "BODIL_XSD=1, men xmllint er ikke installert");
        eprintln!("xmllint mangler, hopper over XSD-valideringen");
        return;
    }
    let tmp = tempfile::tempdir().unwrap();
    let mut antall = 0;
    for navn in tilfeller() {
        let Ok(b) = bygg(&navn) else { continue };
        for (slag, innhold, skjema) in [
            ("ns", &b.naeringsspesifikasjon, "naeringsspesifikasjon_v6_ekstern.xsd"),
            ("sm", &b.skattemelding, "skattemeldingUpersonlig_v5_ekstern.xsd"),
            ("konv", &b.konvolutt, "skattemeldingognaeringsspesifikasjonrequest_v2.xsd"),
        ] {
            let fil = tmp.path().join(format!("{navn}.{slag}.xml"));
            std::fs::write(&fil, innhold).unwrap();
            let ut = Command::new("xmllint").arg("--noout").arg("--schema").arg(rot().join("skjema/skattemelding").join(skjema)).arg(&fil).output().unwrap();
            assert!(ut.status.success(), "{navn}, {slag}: {}", String::from_utf8_lossy(&ut.stderr));
            antall += 1;
        }
    }
    assert_eq!(antall, 41 * 3);
}

// --- Skatteberegningen, regel for regel ----------------------------------------------

fn konfig(eierandel: f64) -> SkattemeldingKonfig {
    SkattemeldingKonfig { eierandel_for_fritaksmetoden: eierandel, ..SkattemeldingKonfig::default() }
}

#[test]
fn standardvalgene_er_fritaksmetoden_og_full_eierandel() {
    let k = SkattemeldingKonfig::default();
    assert!(k.anvend_fritaksmetoden);
    assert_eq!(k.eierandel_for_fritaksmetoden, 100.0);
    assert!(!k.boersnotert);
}

#[test]
fn noeyaktig_90_prosent_gir_sjablonen_og_over_gir_fullt_fritak() {
    let r = Resultatregnskap { utbytte_fra_datterselskap: 100_000.0, ..Default::default() };
    let paa = skatt::beregn_skatt(&r, &konfig(90.0));
    assert_eq!((paa.skattepliktig_utbytte, paa.fritatt_utbytte, paa.beregnet_skatt), (3000.0, 97_000.0, 660.0));
    let over = skatt::beregn_skatt(&r, &konfig(90.01));
    assert_eq!((over.skattepliktig_utbytte, over.fritatt_utbytte, over.beregnet_skatt), (0.0, 100_000.0, 0.0));
}

#[test]
fn utbytte_fra_andre_aksjer_faar_alltid_sjablonen() {
    let r = Resultatregnskap { utbytte_fra_datterselskap: 100_000.0, utbytte_fra_andre_aksjer: 1001.0, ..Default::default() };
    let b = skatt::beregn_skatt(&r, &konfig(100.0));
    // 3 % av 1001 er 30,03, som rundes opp.
    assert_eq!(b.skattepliktig_utbytte, 31.0);
    assert_eq!(b.beregnet_skatt, 7.0);
}

#[test]
fn uten_fritaksmetoden_er_alt_skattepliktig() {
    let r = Resultatregnskap { utbytte_fra_datterselskap: 1000.0, gevinst_ved_realisasjon_av_aksjer: 500.0, tap_ved_realisasjon_av_aksjer: 200.0, ..Default::default() };
    let k = SkattemeldingKonfig { anvend_fritaksmetoden: false, ..Default::default() };
    let b = skatt::beregn_skatt(&r, &k);
    assert_eq!((b.skattepliktig_inntekt_brutto, b.fritatt_gevinst_aksjer, b.ikke_fradragsberettiget_tap_aksjer), (1300.0, 0.0, 0.0));
    assert_eq!(b.beregnet_skatt, 286.0);
}

#[test]
fn gevinst_er_fritatt_og_tap_gir_ikke_fradrag() {
    let r = Resultatregnskap { gevinst_ved_realisasjon_av_aksjer: 500.0, tap_ved_realisasjon_av_aksjer: 200.0, andre_finansinntekter: 100.0, ..Default::default() };
    let b = skatt::beregn_skatt(&r, &konfig(50.0));
    assert_eq!((b.skattepliktig_inntekt_brutto, b.beregnet_skatt), (100.0, 22.0));
}

#[test]
fn fremfoert_underskudd_brukes_bare_mot_positiv_inntekt() {
    let overskudd = Resultatregnskap { andre_finansinntekter: 1000.0, ..Default::default() };
    let k = SkattemeldingKonfig { underskudd_til_fremfoering: 400.0, ..Default::default() };
    let b = skatt::beregn_skatt(&overskudd, &k);
    assert_eq!((b.fradrag_underskudd, b.skattepliktig_inntekt_netto, b.nytt_underskudd, b.beregnet_skatt), (400.0, 600.0, 0.0, 132.0));
    let stort = SkattemeldingKonfig { underskudd_til_fremfoering: 5000.0, ..Default::default() };
    let b = skatt::beregn_skatt(&overskudd, &stort);
    assert_eq!((b.fradrag_underskudd, b.skattepliktig_inntekt_netto, b.nytt_underskudd, b.beregnet_skatt), (1000.0, 0.0, 4000.0, 0.0));
    let tap = Resultatregnskap { andre_driftskostnader: 300.0, ..Default::default() };
    let b = skatt::beregn_skatt(&tap, &k);
    assert_eq!((b.fradrag_underskudd, b.nytt_underskudd, b.beregnet_skatt), (0.0, 700.0, 0.0));
}

#[test]
fn skatten_rundes_opp_til_hel_krone() {
    let r = Resultatregnskap { andre_finansinntekter: 1.0, ..Default::default() };
    assert_eq!(skatt::beregn_skatt(&r, &konfig(100.0)).beregnet_skatt, 1.0);
}

#[test]
fn skattekostnaden_er_ikke_fradragsberettiget() {
    let r = Resultatregnskap { andre_finansinntekter: 1000.0, skattekostnad: 220.0, ..Default::default() };
    assert_eq!(skatt::beregn_skatt(&r, &konfig(100.0)).skattepliktig_inntekt_brutto, 1000.0);
}

// --- Config --------------------------------------------------------------------------

fn feil_for(yaml: &str) -> Vec<String> {
    sm::bygg(yaml, PARTSNUMMER, None, false).err().unwrap_or_default()
}

/// Et ja/nei-felt som ikke er true eller false stopper, i stedet for å bli tolket.
/// «anvend_fritaksmetoden: nei» som i stillhet ble til ja, ville gitt feil skatt.
#[test]
fn ja_nei_felt_maa_vaere_true_eller_false() {
    for (verdi, ok) in [("true", true), ("false", true), ("True", true), ("no", true), ("Yes", true), ("off", true), ("nei", false), ("\"\"", false), ("2", false), ("", false)] {
        let yaml = golden().replace("anvend_fritaksmetoden: true", &format!("anvend_fritaksmetoden: {verdi}"));
        let feil = feil_for(&yaml);
        assert_eq!(feil.is_empty(), ok, "{verdi:?}: {feil:?}");
        if !ok {
            assert!(feil[0].starts_with("skattemelding.anvend_fritaksmetoden må være true eller false"), "{feil:?}");
        }
    }
}

#[test]
fn nei_til_fritaksmetoden_slaar_den_av() {
    let av = sm::bygg(&golden().replace("anvend_fritaksmetoden: true", "anvend_fritaksmetoden: no"), PARTSNUMMER, None, false).unwrap();
    assert_eq!(av.beregning.fritatt_utbytte, 0.0);
    let paa = sm::bygg(&golden(), PARTSNUMMER, None, false).unwrap();
    assert!(paa.beregning.fritatt_utbytte > 0.0);
}

#[test]
fn skatteseksjonen_maa_vaere_en_seksjon() {
    let yaml = golden().replace("skattemelding:\n", "skattemelding: ja\nannet:\n");
    assert_eq!(feil_for(&yaml), ["skattemelding i configen må være en seksjon med undernøkler."]);
}

#[test]
fn uten_dokument_id_og_skjoenn_er_konvolutten_en_egenfastsetting() {
    let b = sm::bygg(&golden(), PARTSNUMMER, None, false).unwrap();
    assert!(!b.konvolutt.contains("dokumentreferanseTilGjeldendeDokument"));
    assert!(b.konvolutt.contains("<innsendingsformaal>egenfastsetting</innsendingsformaal>"));
    assert!(b.konvolutt.contains("<tin>123456789</tin>"));
    let klage = sm::bygg(&golden(), PARTSNUMMER, Some("abc"), true).unwrap();
    assert!(klage.konvolutt.contains("<innsendingsformaal>klage</innsendingsformaal>"));
    assert!(klage.skattemelding.contains("<gjelderSkjoennsfastsetting>true</gjelderSkjoennsfastsetting>"));
}

#[test]
fn org_nummeret_kontrolleres() {
    let feil = feil_for(&golden().replace("\"123456789\"", "\"12345678\""));
    assert_eq!(feil, ["Organisasjonsnummer må være 9 siffer."]);
}

#[test]
fn skattemeldingen_inneholder_ikke_fodselsnummer() {
    let b = sm::bygg(&golden(), PARTSNUMMER, Some("dok-1"), false).unwrap();
    for dok in [&b.naeringsspesifikasjon, &b.skattemelding, &b.konvolutt] {
        assert!(!dok.contains("24847799354"));
    }
}
