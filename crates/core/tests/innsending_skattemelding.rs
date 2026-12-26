//! Skattemeldingen for AS: skatteberegning, næringsspesifikasjon (RF-1167), skattemelding
//! (RF-1028) og konvolutten de sendes i. Fasiten i tests/fixtures/innsending/skattemelding/
//! er skrevet av Wenche 1.19.0 (MIT), som har fått hver post rundet til hele kroner slik
//! Ekorn gjør før noe regnes (se scripts-notatet i skjema/skattemelding/README.md), og der
//! configen ikke har egne poster, har renteinntektene kode 8050 «Annen renteinntekt» i stedet
//! for Wenches 8079, som i SAF-T-fila. Beregnet skatt i `<navn>.skatt.txt` er rundet ned til
//! hel krone (skattebetalingsforskriften § 10-4-4), der Wenche runder opp, og underskuddet til
//! fremføring er uten øre, som i skattemeldingen. For hver `<navn>.yaml` står feilmeldingene i
//! `<navn>.feil.txt` og, når det ikke er feil, de tre dokumentene og tallene fra
//! skatteberegningen i `<navn>.skatt.txt`. Rust skal gi det samme, og dokumentene skal være
//! gyldige etter Skatteetatens skjema i skjema/skattemelding/.

use std::path::{Path, PathBuf};
use std::process::Command;

use ekorn_core::innsending::config::{Resultatregnskap, SkattemeldingKonfig};
use ekorn_core::innsending::kodelister::{self, Liste};
use ekorn_core::innsending::skattemelding::Skjema;
use ekorn_core::innsending::{skatt, skattemelding as sm};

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

/// Wenche 1.19.0 skriver skjemaene for inntektsår 2025 uansett år, så sammenligningen
/// gjøres mot dem.
fn bygg(navn: &str) -> Result<sm::Bygg, Vec<String>> {
    bygg_etter(Skjema::Aar2025, navn)
}

fn bygg_etter(skjema: Skjema, navn: &str) -> Result<sm::Bygg, Vec<String>> {
    // Wenche leser 0 som at formuesverdien ikke er oppgitt. For Ekorn er 0 et tall, og det
    // som mangler, er ikke der. Formuen med 0 kroner i aksjer testes i formue_og_salg.rs.
    let yaml = les(&mappe().join(format!("{navn}.yaml"))).replace("  formuesverdi_aksjer: 0\n", "");
    sm::bygg_etter(skjema, &yaml, PARTSNUMMER, Some("dok-1"), navn.ends_with("skjoenn"))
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
/// mindre EKORN_XSD=1 (som CI setter), da er manglende xmllint en feil.
#[test]
fn dokumentene_er_gyldige_etter_skatteetatens_skjema() {
    let paakrevd = std::env::var("EKORN_XSD").is_ok_and(|v| v == "1");
    if Command::new("xmllint").arg("--version").output().is_err() {
        assert!(!paakrevd, "EKORN_XSD=1, men xmllint er ikke installert");
        eprintln!("xmllint mangler, hopper over XSD-valideringen");
        return;
    }
    let tmp = tempfile::tempdir().unwrap();
    let mut antall = 0;
    for (skjema, ns_xsd, sm_xsd) in [
        (Skjema::Aar2025, "naeringsspesifikasjon_v6_ekstern.xsd", "skattemeldingUpersonlig_v5_ekstern.xsd"),
        (Skjema::Aar2026, "naeringsspesifikasjon_v7_ekstern.xsd", "skattemeldingUpersonlig_v6_ekstern.xsd"),
    ] {
        for navn in tilfeller() {
            let Ok(b) = bygg_etter(skjema, &navn) else { continue };
            for (slag, innhold, xsd) in [("ns", &b.naeringsspesifikasjon, ns_xsd), ("sm", &b.skattemelding, sm_xsd), ("konv", &b.konvolutt, "skattemeldingognaeringsspesifikasjonrequest_v2.xsd")] {
                let fil = tmp.path().join(format!("{navn}.{slag}.xml"));
                std::fs::write(&fil, innhold).unwrap();
                let ut = Command::new("xmllint").arg("--noout").arg("--schema").arg(rot().join("skjema/skattemelding").join(xsd)).arg(&fil).output().unwrap();
                assert!(ut.status.success(), "{navn}, {slag}, {skjema:?}: {}", String::from_utf8_lossy(&ut.stderr));
                antall += 1;
            }
        }
    }
    assert_eq!(antall, 2 * 41 * 3);
}

// --- Skjemaene skifter med inntektsåret ----------------------------------------------

fn for_aar(aar: i32) -> Result<sm::Bygg, Vec<String>> {
    sm::bygg(&golden().replace("regnskapsaar: 2025", &format!("regnskapsaar: {aar}")), PARTSNUMMER, Some("dok-1"), false)
}

#[test]
fn inntektsaaret_velger_skjema() {
    let b = for_aar(2025).unwrap();
    assert!(b.skattemelding.contains("skattemelding:upersonlig:ekstern:v5\""));
    assert!(b.naeringsspesifikasjon.contains("naeringsspesifikasjon:ekstern:v6\""));
    let b = for_aar(2026).unwrap();
    assert!(b.skattemelding.contains("skattemelding:upersonlig:ekstern:v6\""));
    assert!(b.naeringsspesifikasjon.contains("naeringsspesifikasjon:ekstern:v7\""));
    assert!(b.naeringsspesifikasjon.contains("<inntektsaar>2026</inntektsaar>"));
}

#[test]
fn et_aar_uten_skjema_stoppes_i_stedet_for_aa_gjette() {
    for aar in [2024, 2027] {
        let feil = for_aar(aar).err().unwrap();
        assert_eq!(feil, vec![format!("Ekorn har ikke Skatteetatens skjemaer for inntektsår {aar} (bare 2025 og 2026). Oppdater Ekorn, eller lever skattemeldingen i Altinn.")]);
    }
}

fn posisjon(xml: &str, tagg: &str) -> usize {
    xml.find(&format!("<{tagg}>")).unwrap_or_else(|| panic!("mangler <{tagg}>"))
}

#[test]
fn i_2026_staar_sum_egenkapital_etter_egenkapitalen() {
    let gammel = bygg_etter(Skjema::Aar2025, "golden").unwrap().naeringsspesifikasjon;
    assert!(posisjon(&gammel, "sumEgenkapital") < posisjon(&gammel, "egenkapital"));
    let ny = bygg_etter(Skjema::Aar2026, "golden").unwrap().naeringsspesifikasjon;
    assert!(posisjon(&ny, "sumKortsiktigGjeld") < posisjon(&ny, "langsiktigGjeld"));
    assert!(posisjon(&ny, "egenkapital") < posisjon(&ny, "sumEgenkapital"));
    assert!(posisjon(&ny, "sumEgenkapital") < posisjon(&ny, "sumBalanseverdiForEiendel"));
}

#[test]
fn i_2026_er_permanente_forskjeller_delt_i_oekende_og_reduserende() {
    let gammel = bygg_etter(Skjema::Aar2025, "golden").unwrap().naeringsspesifikasjon;
    assert!(gammel.contains("<permanentForskjell>") && !gammel.contains("inntektsoekende"));
    let ny = bygg_etter(Skjema::Aar2026, "golden").unwrap().naeringsspesifikasjon;
    assert!(!ny.contains("<permanentForskjell>"));
    // Skattekostnaden øker inntekten, tilbakeført utbytte reduserer den.
    assert!(ny.contains("<inntektsoekendePermanentForskjell><id>positivSkattekostnad</id>"));
    assert!(ny.contains("<inntektsreduserendePermanentForskjell><id>tilbakefoeringAvInntektsfoertUtbytte</id>"));
    assert!(posisjon(&ny, "inntektsoekendePermanentForskjell") < posisjon(&ny, "sumTilleggINaeringsinntekt"));
    assert!(posisjon(&ny, "sumFradragINaeringsinntekt") < posisjon(&ny, "inntektsreduserendePermanentForskjell"));
    // Bare rekkefølge og navn er endret: tallene er de samme.
    let tall = |xml: &str| -> Vec<String> { xml.split("<beloep>").skip(1).map(|d| d.split("</beloep>").next().unwrap().to_string()).collect::<std::collections::BTreeSet<_>>().into_iter().collect() };
    assert_eq!(tall(&gammel), tall(&ny));
}

// --- Skjemaet leter etter kanttilfeller ----------------------------------------------

/// Liten, fast tilfeldighetsgenerator: samme tilfeller hver gang, ingen avhengighet.
struct Terning(u64);

impl Terning {
    fn kast(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((self.0 >> 33) as usize) % n
    }
}

/// Bytter ut hvert tall i regnskapet og skatteseksjonen i en config med en verdi fra
/// en liste med kantverdier: null, øre som runder hver vei, negative tall, og beløp som er
/// større enn et 32-bits heltall.
fn kanttilfelle(t: &mut Terning, grunnlag: &str) -> String {
    const VERDIER: [&str; 14] = ["0", "0", "0", "1", "-1", "0.49", "0.5", "1.5", "-0.5", "125", "-50000", "12500", "2147483648", "999999999999"];
    let mut ut = String::new();
    let mut seksjon = "";
    // Fire av fem tilfeller får annen egenkapital satt slik at balansen går opp i hele
    // kroner. Resten blir stående i ubalanse, og skal avvises.
    let balanser = t.kast(5) != 0;
    let (mut eiendeler, mut ek_og_gjeld, mut side) = (0.0, 0.0, "");
    for linje in grunnlag.lines() {
        if !linje.starts_with(' ') && !linje.starts_with('#') && linje.contains(':') {
            seksjon = ["resultatregnskap", "balanse", "skattemelding"].into_iter().find(|s| linje.starts_with(&format!("{s}:"))).unwrap_or("");
        }
        if seksjon == "balanse" && (linje == "  eiendeler:" || linje == "  egenkapital_og_gjeld:") {
            side = linje.trim();
        }
        let (noekkel, verdi) = linje.split_once(": ").unwrap_or((linje, ""));
        let verdi = verdi.split('#').next().unwrap().trim();
        let ny = if seksjon.is_empty() || verdi.is_empty() {
            None
        } else if verdi == "true" || verdi == "false" {
            Some(["true", "false"][t.kast(2)].to_string())
        } else if noekkel.trim() == "eierandel_for_fritaksmetoden" {
            Some(["0", "20", "89.99", "90", "90.01", "100"][t.kast(6)].to_string())
        } else if verdi.parse::<f64>().is_ok() {
            let v = VERDIER[t.kast(VERDIER.len())];
            let kroner = v.parse::<f64>().unwrap().round_ties_even();
            if seksjon == "balanse" && noekkel.trim() == "annen_egenkapital" && balanser {
                Some("PLUGG".to_string())
            } else {
                match (seksjon, side) {
                    ("balanse", "eiendeler:") => eiendeler += kroner,
                    ("balanse", _) => ek_og_gjeld += kroner,
                    _ => {}
                }
                Some(v.to_string())
            }
        } else {
            None
        };
        match ny {
            Some(v) => ut += &format!("{noekkel}: {v}\n"),
            None => ut += &format!("{linje}\n"),
        }
    }
    ut.replace("PLUGG", &format!("{}", eiendeler - ek_og_gjeld))
}

/// Første beløp under `<tagg>`, 0 når taggen mangler (Ekorn utelater summer som er null).
fn sum(xml: &str, tagg: &str) -> i64 {
    let Some(start) = xml.find(&format!("<{tagg}><beloep><beloep>")) else { return 0 };
    let rest = &xml[start + tagg.len() + 2 + "<beloep><beloep>".len()..];
    rest.split(".00<").next().unwrap().parse().unwrap()
}

/// Regnestykkene Skatteetaten kontrollerer, og som skjemaet ikke kan uttrykke.
fn regnefeil(ns: &str) -> Vec<String> {
    let mut feil = Vec::new();
    let mut krev = |navn: &str, venstre: i64, hoeyre: i64| {
        if venstre != hoeyre {
            feil.push(format!("{navn}: {venstre} != {hoeyre}"));
        }
    };
    krev("eiendeler = egenkapital og gjeld", sum(ns, "sumBalanseverdiForEiendel"), sum(ns, "sumGjeldOgEgenkapital"));
    krev("anleggsmidler + omløpsmidler = eiendeler", sum(ns, "sumBalanseverdiForAnleggsmiddel") + sum(ns, "sumBalanseverdiForOmloepsmiddel"), sum(ns, "sumBalanseverdiForEiendel"));
    krev("gjeld + egenkapital = sum", sum(ns, "sumLangsiktigGjeld") + sum(ns, "sumKortsiktigGjeld") + sum(ns, "sumEgenkapital"), sum(ns, "sumGjeldOgEgenkapital"));
    krev("egenkapitalavstemmingen", sum(ns, "inngaaendeEgenkapital") + sum(ns, "sumTilleggIEgenkapital") - sum(ns, "sumFradragIEgenkapital"), sum(ns, "utgaaendeEgenkapital"));
    krev("utgående egenkapital = egenkapital i balansen", sum(ns, "utgaaendeEgenkapital"), sum(ns, "sumEgenkapital"));
    if ns.contains("<beregnetNaeringsinntekt>") {
        krev("årsresultat + tillegg - fradrag = skattemessig resultat", sum(ns, "aarsresultat") + sum(ns, "sumTilleggINaeringsinntekt") - sum(ns, "sumFradragINaeringsinntekt"), sum(ns, "skattemessigResultat"));
    }
    feil
}

/// Egenskapen: alt Ekorn går med på å bygge, er gyldig etter Skatteetatens skjema for begge
/// år, bruker bare koder som finnes, og går opp i regnestykkene Skatteetaten kontrollerer. Det som ikke kan bli gyldig, skal avvises med en
/// melding, aldri bygges.
#[test]
fn kanttilfeller_er_enten_avvist_eller_gyldige_etter_skjemaet() {
    proev_kanttilfeller(&golden(), 20261218, 100, 200);
}

/// Det samme for et år med børsnoterte aksjer på konto hos megler: nedskrivning, reversering,
/// aksjene i balansen, innskuddet hos megleren og markedsverdien får også kantverdier.
#[test]
fn kanttilfeller_med_megler_er_enten_avvist_eller_gyldige_etter_skjemaet() {
    proev_kanttilfeller(&les(&rot().join("tests/fixtures/config.megler.yaml")), 20261226, 300, 60);
}

fn proev_kanttilfeller(grunnlag: &str, froe: u64, minst_avvist: usize, minst_bygget: usize) {
    let paakrevd = std::env::var("EKORN_XSD").is_ok_and(|v| v == "1");
    let har_xmllint = Command::new("xmllint").arg("--version").output().is_ok();
    assert!(har_xmllint || !paakrevd, "EKORN_XSD=1, men xmllint er ikke installert");
    let tmp = tempfile::tempdir().unwrap();
    let mut t = Terning(froe);
    let (mut bygget, mut avvist) = (0, 0);
    let tilfeller: Vec<String> = (0..400).map(|_| kanttilfelle(&mut t, grunnlag)).collect();
    for (skjema, ns_xsd, sm_xsd) in [
        (Skjema::Aar2025, "naeringsspesifikasjon_v6_ekstern.xsd", "skattemeldingUpersonlig_v5_ekstern.xsd"),
        (Skjema::Aar2026, "naeringsspesifikasjon_v7_ekstern.xsd", "skattemeldingUpersonlig_v6_ekstern.xsd"),
    ] {
        let mappe = tmp.path().join(format!("{skjema:?}"));
        for slag in ["ns", "sm", "konv"] {
            std::fs::create_dir_all(mappe.join(slag)).unwrap();
        }
        for (nr, yaml) in tilfeller.iter().enumerate() {
            match sm::bygg_etter(skjema, yaml, PARTSNUMMER, Some("dok-1"), nr % 7 == 0) {
                Err(feil) => {
                    assert!(!feil.is_empty() && feil.iter().all(|f| !f.trim().is_empty()), "tilfelle {nr}: avvist uten melding");
                    avvist += 1;
                }
                Ok(b) => {
                    for (slag, innhold) in [("ns", &b.naeringsspesifikasjon), ("sm", &b.skattemelding), ("konv", &b.konvolutt)] {
                        std::fs::write(mappe.join(slag).join(format!("{nr}.xml")), innhold).unwrap();
                    }
                    std::fs::write(mappe.join(format!("{nr}.yaml")), yaml).unwrap();
                    for (tagg, liste) in [("resultatOgBalanseregnskapstype", Liste::ResultatregnskapOgBalanse), ("permanentForskjellstype", Liste::PermanentForskjellstype), ("egenkapitalendringstype", Liste::Egenkapitalendringstype)] {
                        for kode in koder(&b.naeringsspesifikasjon, tagg) {
                            assert!(kodelister::finnes(skjema, liste, kode), "tilfelle {nr}, {skjema:?}: {kode}");
                        }
                    }
                    let feil = regnefeil(&b.naeringsspesifikasjon);
                    assert!(feil.is_empty(), "tilfelle {nr}, {skjema:?}: {feil:#?}\n{yaml}");
                    bygget += 1;
                }
            }
        }
        if !har_xmllint {
            continue;
        }
        for (slag, xsd) in [("ns", ns_xsd), ("sm", sm_xsd), ("konv", "skattemeldingognaeringsspesifikasjonrequest_v2.xsd")] {
            let filer: Vec<PathBuf> = std::fs::read_dir(mappe.join(slag)).unwrap().map(|f| f.unwrap().path()).collect();
            let ut = Command::new("xmllint").arg("--noout").arg("--schema").arg(rot().join("skjema/skattemelding").join(xsd)).args(&filer).output().unwrap();
            let feil: Vec<&str> = std::str::from_utf8(&ut.stderr).unwrap().lines().filter(|l| !l.ends_with(" validates")).take(6).collect();
            assert!(ut.status.success(), "{skjema:?}, {slag}: {feil:#?}");
        }
    }
    eprintln!("kanttilfeller: {bygget} bygget, {avvist} avvist");
    assert!(avvist >= minst_avvist, "for få tilfeller ble avvist: {avvist}");
    assert!(bygget >= minst_bygget, "for få tilfeller ble bygget til at letingen sier noe: {bygget}");
}

// --- Kodelistene ---------------------------------------------------------------------

fn koder<'a>(xml: &'a str, tagg: &str) -> Vec<&'a str> {
    let (start, slutt) = (format!("<{tagg}>"), format!("</{tagg}>"));
    xml.split(&start).skip(1).filter_map(|d| d.split(&slutt).next()).filter(|k| !k.is_empty() && !k.contains('<')).collect()
}

#[test]
fn hver_kode_ekorn_skriver_finnes_i_skatteetatens_kodeliste() {
    let mut antall = 0;
    for skjema in [Skjema::Aar2025, Skjema::Aar2026] {
        for navn in tilfeller() {
            let Ok(b) = bygg_etter(skjema, &navn) else { continue };
            for (tagg, liste) in [("resultatOgBalanseregnskapstype", Liste::ResultatregnskapOgBalanse), ("permanentForskjellstype", Liste::PermanentForskjellstype), ("egenkapitalendringstype", Liste::Egenkapitalendringstype)] {
                for kode in koder(&b.naeringsspesifikasjon, tagg) {
                    assert!(kodelister::finnes(skjema, liste, kode), "{navn}, {skjema:?}: {kode} mangler i {liste:?}");
                    antall += 1;
                }
            }
        }
    }
    assert!(antall > 500, "{antall}");
}

#[test]
fn kodelistene_har_tekst_og_riktig_omfang() {
    assert_eq!(kodelister::tekst(Skjema::Aar2025, Liste::ResultatregnskapOgBalanse, "7700"), Some("Annen kostnad"));
    assert_eq!(kodelister::tekst(Skjema::Aar2026, Liste::ResultatregnskapOgBalanse, "7790"), None);
    assert!(!kodelister::finnes(Skjema::Aar2025, Liste::PermanentForskjellstype, "skattepliktigDelAvUtbytteIVerdipapirfond"));
    assert!(kodelister::finnes(Skjema::Aar2026, Liste::PermanentForskjellstype, "skattepliktigDelAvUtbytteIVerdipapirfond"));
}

#[test]
fn en_kode_som_ikke_finnes_avvises_foer_noe_bygges() {
    let yaml = les(&mappe().join("v-egne-poster.yaml")).replace("7701", "7790");
    let feil = sm::bygg(&yaml, PARTSNUMMER, None, false).err().unwrap();
    assert_eq!(feil, vec!["naeringsspesifikasjon.poster: koden «7790» (annenDriftskostnad) finnes ikke i Skatteetatens kodeliste for inntektsår 2025.".to_string()]);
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
    // 3 % av 1001 er 30,03, som rundes opp. 22 % av 31 er 6,82, og skatten rundes ned.
    assert_eq!(b.skattepliktig_utbytte, 31.0);
    assert_eq!(b.beregnet_skatt, 6.0);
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

/// «Ved beregning av skatte- og avgiftskrav avrundes beløpet ned til nærmeste hele krone»
/// (skattebetalingsforskriften § 10-4-4). Beløp der 22 % er et helt tall, skal ikke falle
/// en krone for lavt på grunn av flyttall.
#[test]
fn skatten_rundes_ned_til_hel_krone() {
    let skatt = |inntekt: f64| skatt::beregn_skatt(&Resultatregnskap { andre_finansinntekter: inntekt, ..Default::default() }, &konfig(100.0)).beregnet_skatt;
    assert_eq!(skatt(1.0), 0.0);
    assert_eq!(skatt(288.0), 63.0);
    assert_eq!(skatt(4.54), 0.0);
    for (inntekt, forventet) in [(50.0, 11.0), (100.0, 22.0), (150.0, 33.0), (350.0, 77.0), (450.0, 99.0), (12_345.50, 2716.0), (1_000_000.0, 220_000.0)] {
        assert_eq!(skatt(inntekt), forventet, "{inntekt}");
    }
}

/// Skatten i regnskapet og skatten Skatteetaten regner av skattemeldingen, er det samme tallet,
/// også når postene har øre.
#[test]
fn regnskapet_og_skattemeldingen_gir_samme_skatt() {
    use ekorn_core::modell::{Aapning, Hendelse, Tilstand};
    let mut t = Terning(17);
    let mut oere = |n: usize| t.kast(n) as i64;
    let (mut med_skatt, mut med_underskudd) = (0, 0);
    for _ in 0..20_000 {
        let (rente, gebyr, debetrente, ubetalt) = (oere(3_000_000) + 1, oere(1_500_000) + 1, oere(300_000) + 1, oere(100_000));
        let (utbytte, andre) = (oere(40_000_000) + 1, oere(3_000_000) + 1);
        // Eierandel 25, 90 eller 100 %, eller ikke noe utbytte.
        let andel = [0, 2500, 9000, 10_000][oere(4) as usize];
        let fremfoert = oere(4) * oere(500_000);
        let aapning = Aapning { bank: 200_000_000, aksjekapital: 200_000_000, fremfoert, ..Default::default() };
        let mut hendelser = vec![Hendelse::Renteinntekt { belop: rente }, Hendelse::Driftskostnad { belop: gebyr }, Hendelse::Debetrente { belop: debetrente }];
        if andel > 0 {
            hendelser.extend([Hendelse::UtbytteMottatt { belop: utbytte, andel }, Hendelse::UtbytteMottatt { belop: andre, andel: 500 }]);
        }
        hendelser.push(Hendelse::Aarsslutt { ubetalt, avsetning: 0 });
        let slutt = hendelser.iter().fold(Tilstand::ny(&aapning), |t, h| t.utfoer(h).unwrap().0);

        let kr = |v: i64| v as f64 / 100.0;
        let resultat = Resultatregnskap {
            andre_driftskostnader: kr(gebyr + ubetalt),
            andre_finansinntekter: kr(rente),
            rentekostnader: kr(debetrente),
            utbytte_fra_datterselskap: if andel > 0 { kr(utbytte) } else { 0.0 },
            utbytte_fra_andre_aksjer: if andel > 0 { kr(andre) } else { 0.0 },
            ..Default::default()
        };
        let k = SkattemeldingKonfig { underskudd_til_fremfoering: kr(fremfoert), ..konfig(andel as f64 / 100.0) };
        let b = skatt::beregn_skatt(&resultat.i_hele_kroner(), &k);
        assert_eq!((kr(slutt.fjor.skattekostnad), kr(slutt.fjor.skl_inntekt), kr(slutt.fremfoert)), (b.beregnet_skatt, b.skattepliktig_inntekt_brutto, b.nytt_underskudd), "{hendelser:?}, fremført {fremfoert}");
        med_skatt += i32::from(b.beregnet_skatt > 0.0);
        med_underskudd += i32::from(b.nytt_underskudd > 0.0);
    }
    assert!(med_skatt > 5_000 && med_underskudd > 1_000, "{med_skatt} med skatt, {med_underskudd} med underskudd");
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
