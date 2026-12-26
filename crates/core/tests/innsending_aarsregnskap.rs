//! Årsregnskapet til Brønnøysund (RR-0002 og RR-0002U). Fasiten i tests/fixtures/innsending/
//! er skrevet av Wenche 1.19.0 (MIT) fra de samme config-filene. Rust skal gi de samme filene,
//! med tre unntak: linjen for utbytte heter «Utbytte fra datterselskap og tilknyttet selskap»,
//! som posten i regnskapsloven § 6-1 nr. 11 (Wenche skriver bare «datterselskap»),
//! underskjemaet har `versjon="1.1"`, som Brønnøysunds skjema krever, og rentekostnadene
//! står som «Annen rentekostnad» (Wenche skriver dem på linjen for renter til foretak i samme
//! konsern). Se innsending_aarsregnskap_skjema.rs.

use ekorn_core::innsending::{aarsregnskap, config};

const GOLDEN: &str = include_str!("../../../tests/fixtures/config.golden.yaml");

macro_rules! tilfelle {
    ($navn:literal) => {
        ($navn, include_str!(concat!("../../../tests/fixtures/config.", $navn, ".yaml")), include_str!(concat!("../../../tests/fixtures/innsending/", $navn, ".aarsregnskap.hovedskjema.xml")), include_str!(concat!("../../../tests/fixtures/innsending/", $navn, ".aarsregnskap.underskjema.xml")))
    };
}

const TILFELLER: [(&str, &str, &str, &str); 9] = [tilfelle!("golden"), tilfelle!("aksjesalg"), tilfelle!("andre-aksjer"), tilfelle!("avsatt-utbytte"), tilfelle!("datterselskap"), tilfelle!("foerste-aar"), tilfelle!("fremfoert-underskudd"), tilfelle!("leverandoergjeld"), tilfelle!("tinginnskudd")];

fn like(navn: &str, faktisk: &str, forventet: &str) {
    for (n, (a, b)) in faktisk.lines().zip(forventet.lines()).enumerate() {
        assert_eq!(a, b, "{navn}, linje {}", n + 1);
    }
    assert_eq!(faktisk, forventet, "{navn}");
}

fn filer(yaml: &str) -> Vec<(String, String)> {
    let r = config::les_aarsregnskap(yaml).unwrap();
    let mut n = 0;
    aarsregnskap::bygg_filer(&r, "2026-01-02", &mut || {
        n += 1;
        format!("rad-{n}")
    })
}

#[test]
fn alle_tilfellene_gir_de_samme_filene_som_wenche() {
    for (navn, yaml, hoved, under) in TILFELLER {
        let r = config::les_aarsregnskap(yaml).unwrap_or_else(|e| panic!("{navn}: {e}"));
        assert_eq!(aarsregnskap::valider(&r), Vec::<String>::new(), "{navn}");
        let f = filer(yaml);
        // Med «andre aksjer» kommer aksjenoten som et tredje dokument, som hos Wenche.
        let med_note = config::les_aarsregnskap(yaml).unwrap().balanse.andre_aksjer > 0.0;
        assert_eq!(f.len(), if med_note { 3 } else { 2 }, "{navn}");
        like(navn, &f[0].1, hoved);
        like(navn, &f[1].1, under);
    }
}

#[test]
fn filnavnene_har_aar_og_org_nummer() {
    let f = filer(GOLDEN);
    assert_eq!((f[0].0.as_str(), f[1].0.as_str()), ("aarsregnskap_2025_123456789_hovedskjema.xml", "aarsregnskap_2025_123456789_underskjema.xml"));
}

#[test]
fn tegn_i_selskapsnavnet_gir_gyldig_xml() {
    let f = filer(&GOLDEN.replace("navn: \"Eksempel Holding AS\"", "navn: \"Smith & Sønn <Holding> AS\""));
    assert!(f[0].1.contains("<navn orid=\"1\">Smith &amp; Sønn &lt;Holding&gt; AS</navn>"));
}

#[test]
fn uten_daglig_leder_fastsetter_styreleder() {
    let f = filer(&GOLDEN.replace("daglig_leder: \"Kari Nordmann\"", "daglig_leder: \"\"").replace("styreleder: \"Kari Nordmann\"", "styreleder: \"Ola Styre\""));
    assert!(f[0].1.contains(">Ola Styre</bekreftendeSelskapsrepresentant>"));
}

#[test]
fn radnumre_er_unike_uuid_er_i_vanlig_bruk() {
    let r = config::les_aarsregnskap(GOLDEN).unwrap();
    let f = aarsregnskap::bygg_filer(&r, "2026-01-02", &mut aarsregnskap::ny_rad_id);
    let ider: Vec<&str> = f[1].1.split("altinnRowId=\"").skip(1).map(|s| &s[..36]).collect();
    assert!(ider.len() > 5);
    let unike: std::collections::BTreeSet<&&str> = ider.iter().collect();
    assert_eq!(unike.len(), ider.len());
    assert!(ider.iter().all(|i| i.len() == 36 && i.as_bytes()[14] == b'4' && i.matches('-').count() == 4), "{ider:?}");
}

#[test]
fn halve_kroner_rundes_som_i_wenche() {
    // Python runder halve til nærmeste partall: 0,5 -> 0, 1,5 -> 2, 2,5 -> 2.
    assert_eq!([0.5, 1.5, 2.5, -0.5, -1.5, 124.5, 125.5].map(aarsregnskap::heltall), [0, 2, 2, 0, -2, 124, 126]);
}

// --- Validering: meldingene er Wenches, med Ekorn som navn på verktøyet ---------

fn feil(endring: impl Fn(&str) -> String) -> Vec<String> {
    aarsregnskap::valider(&config::les_aarsregnskap(&endring(GOLDEN)).unwrap())
}

fn bytt<'a>(gammel: &'a str, ny: &'a str) -> impl Fn(&str) -> String + 'a {
    move |t| {
        assert!(t.contains(gammel), "fixturet har ikke lenger: {gammel}");
        t.replacen(gammel, ny, 1)
    }
}

#[test]
fn balanse_som_ikke_gaar_opp() {
    assert_eq!(feil(bytt("      bankinnskudd: 67413", "      bankinnskudd: 67414.5")), ["Balansen går ikke opp: eiendeler og egenkapital+gjeld avviker med +1.50 NOK."]);
}

#[test]
fn org_nummer_maa_vaere_ni_siffer() {
    assert_eq!(feil(bytt("org_nummer: \"123456789\"", "org_nummer: \"12345\"")), ["Organisasjonsnummeret må være 9 siffer."]);
}

#[test]
fn regnskapsperioden_kontrolleres() {
    let med = |linjer: &str| feil(|t| format!("{t}\n{linjer}\n"));
    assert_eq!(med("regnskapsstart: 2025-06-01\nregnskapsslutt: 2025-03-01"), ["Regnskapsperioden slutter før den starter (2025-06-01 til 2025-03-01). Kontroller regnskapsstart og regnskapsslutt."]);
    assert_eq!(
        med("regnskapsstart: \"2024-06-01\"\nregnskapsslutt: \"2025-12-31\""),
        ["Regnskapsperioden går over to kalenderår (2024-06-01 til 2025-12-31). Ekorn støtter ikke forlenget første regnskapsår, fordi skattemeldingen skal leveres for hvert kalenderår. Bruk et kort første regnskapsår fra stiftelsesdatoen til 31. desember samme år."]
    );
    assert_eq!(med("regnskapsslutt: 2025-06-30"), ["Regnskapsperioden slutter 2025-06-30, ikke 31. desember. Ekorn støtter bare regnskapsår som avsluttes ved kalenderårets slutt."]);
    assert_eq!(med("regnskapsstart: 2025-03-14"), Vec::<String>::new(), "kort første regnskapsår er lov");
    assert_eq!(feil(bytt("regnskapsaar: 2025", "regnskapsaar: 2024")), ["Regnskapsåret er oppgitt som 2024, men perioden avsluttes i 2025. Regnskapsåret skal være året perioden avsluttes."][..0].to_vec(), "uten oppgitt periode følger perioden året");
    assert_eq!(feil(|t| format!("{}\nregnskapsstart: 2025-01-01\nregnskapsslutt: 2025-12-31\n", t.replacen("regnskapsaar: 2025", "regnskapsaar: 2024", 1))), ["Regnskapsåret er oppgitt som 2024, men perioden avsluttes i 2025. Regnskapsåret skal være året perioden avsluttes."]);
}

#[test]
fn tinginnskudd_kontrolleres() {
    assert_eq!(feil(bytt("  aksjekapital: 30000\n", "  aksjekapital: 30000\n  tinginnskudd_ved_stiftelse: -5\n")), ["Tinginnskudd ved stiftelse kan ikke være negativt (-5.00 NOK)."]);
    let foerste = include_str!("../../../tests/fixtures/config.foerste-aar.yaml");
    let r = config::les_aarsregnskap(&foerste.replacen("  aksjekapital: 30000\n", "  aksjekapital: 30000\n  tinginnskudd_ved_stiftelse: 40000\n", 1)).unwrap();
    assert_eq!(aarsregnskap::valider(&r), ["Tinginnskudd ved stiftelse (40,000.00 NOK) er større enn økningen i innskutt egenkapital (30,000.00 NOK). Tinginnskuddet er den delen av aksjekapital og overkursfond som ble skutt inn som ting, ikke et beløp i tillegg til den."]);
    // Båret videre til et senere år: ignoreres, innsendingen skal gå.
    assert_eq!(feil(bytt("  aksjekapital: 30000\n", "  aksjekapital: 30000\n  tinginnskudd_ved_stiftelse: 40000\n")), Vec::<String>::new());
}

#[test]
fn config_som_ikke_kan_leses_gir_lesbar_feil_med_feltet() {
    let les = |endring: &dyn Fn(&str) -> String| config::les_aarsregnskap(&endring(GOLDEN)).unwrap_err();
    let uten_seksjon = |navn: &'static str| {
        move |t: &str| {
            let start = t.find(&format!("\n{navn}:")).unwrap() + 1;
            let slutt = t[start + 1..].find("\n\n").map(|i| start + 1 + i).unwrap_or(t.len());
            format!("{}{}", &t[..start], &t[slutt..])
        }
    };
    let e = les(&uten_seksjon("selskap"));
    assert_eq!((e.melding.as_str(), e.felt.as_str()), ("Selskapsopplysningene mangler i configen.", "selskap"));
    let e = les(&bytt("  navn: \"Eksempel Holding AS\"\n", ""));
    assert_eq!((e.melding.as_str(), e.felt.as_str()), ("Feltet «selskap.navn» mangler i configen.", "selskap.navn"));
    let e = les(&bytt("stiftelsesaar: 2022", "stiftelsesaar: i fjor"));
    assert_eq!((e.melding.as_str(), e.felt.as_str()), ("Stiftelsesår må være et tall (fikk «i fjor»).", "selskap.stiftelsesaar"));
    let e = les(&bytt("regnskapsaar: 2025", "regnskapsaar: 2025.5"));
    assert_eq!((e.melding.as_str(), e.felt.as_str()), ("Regnskapsår må være et tall (fikk «2025.5»).", "regnskapsaar"));
    let e = les(&bytt("regnskapsaar: 2025", "regnskapsaar:"));
    assert_eq!((e.melding.as_str(), e.felt.as_str()), ("Regnskapsår mangler i configen.", "regnskapsaar"));
    let e = les(&|t| format!("{t}\nregnskapsstart: 1. juni\n"));
    assert_eq!((e.melding.as_str(), e.felt.as_str()), ("«1. juni» er ikke en gyldig dato. Bruk formatet ÅÅÅÅ-MM-DD.", "regnskapsstart"));
    let e = les(&bytt("      bankinnskudd: 67413", "      bankinnskudd: mye"));
    assert_eq!((e.melding.as_str(), e.felt.as_str()), ("balanse.eiendeler.omloepmidler.bankinnskudd må være et tall (fikk «mye»).", "balanse.eiendeler.omloepmidler.bankinnskudd"));
    let e = config::les_aarsregnskap("- en\n- liste\n").unwrap_err();
    assert!(e.melding.contains("inneholder ikke en config"), "{}", e.melding);
}

#[test]
fn foedselsnummer_leses_ikke_inn_for_aarsregnskapet() {
    assert!(GOLDEN.contains("fodselsnummer"));
    let r = config::les_aarsregnskap(GOLDEN).unwrap();
    let fnr = GOLDEN.lines().find(|l| l.contains("fodselsnummer")).unwrap().split('"').nth(1).unwrap();
    assert!(!format!("{r:?}").contains(fnr));
    assert!(filer(GOLDEN).iter().all(|(_, innhold)| !innhold.contains(fnr)));
}

/// Regnskapsregisteret krever en note som vedlegg når selskapet har andre aksjer (Wenche lager
/// den som PDF). Ekorn lager den samme, i ren ASCII så den kan ligge som tekst.
#[test]
fn andre_aksjer_gir_en_aksjenote_som_pdf() {
    let yaml = TILFELLER.iter().find(|t| t.0 == "andre-aksjer").unwrap().1;
    let f = filer(yaml);
    let (navn, pdf) = f.iter().find(|(n, _)| n.ends_with("_aksjenote.pdf")).expect("aksjenoten");
    assert!(navn.starts_with("aarsregnskap_"), "{navn}");
    assert!(pdf.starts_with("%PDF-1.4\n") && pdf.trim_end().ends_with("%%EOF"), "{pdf}");
    assert!(pdf.is_ascii(), "PDF-en skal være ASCII");
    assert!(pdf.contains("Andre aksjer og andeler") && pdf.contains("Bokf\\370rt verdi"), "{pdf}");
    // xref-tabellen peker på objektene.
    let start: usize = pdf.rsplit("startxref\n").next().unwrap().lines().next().unwrap().parse().unwrap();
    assert!(pdf[start..].starts_with("xref"), "startxref peker feil");
    for l in pdf[start..].lines().skip(3).take(5) {
        let off: usize = l[..10].parse().unwrap();
        assert!(pdf[off..].split_once(" 0 obj").is_some(), "{l}");
    }
    // Uten andre aksjer: ingen note.
    let uten = TILFELLER.iter().find(|t| t.0 == "datterselskap").unwrap().1;
    assert!(!filer(uten).iter().any(|(n, _)| n.ends_with(".pdf")));
}

/// Skriver aksjenoten til en fil når EKORN_PDF_UT er satt, så den kan sjekkes med en PDF-leser.
#[test]
fn aksjenoten_kan_skrives_ut_for_kontroll() {
    let Ok(ut) = std::env::var("EKORN_PDF_UT") else { return };
    let yaml = TILFELLER.iter().find(|t| t.0 == "andre-aksjer").unwrap().1;
    let f = filer(yaml);
    std::fs::write(ut, &f.iter().find(|(n, _)| n.ends_with(".pdf")).unwrap().1).unwrap();
}
