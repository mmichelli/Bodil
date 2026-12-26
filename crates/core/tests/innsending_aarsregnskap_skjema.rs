//! Årsregnskapet mot Brønnøysunds eget skjema (skjema/aarsregnskap/). Alt Ekorn skriver skal
//! finnes der det står, i skjemaets rekkefølge, med skjemaets orid, og det påkrevde skal
//! være med.

use std::path::{Path, PathBuf};

use ekorn_core::innsending::{aarsregnskap, config};

mod brreg_skjema;
use brreg_skjema::{avvik, skjema};

fn rot() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn configer() -> Vec<(String, String)> {
    let mappe = rot().join("tests/fixtures");
    let mut ut: Vec<(String, String)> = std::fs::read_dir(&mappe)
        .unwrap()
        .filter_map(|f| f.unwrap().file_name().to_str().filter(|n| n.starts_with("config.") && n.ends_with(".yaml")).map(str::to_string))
        .map(|n| (n.clone(), std::fs::read_to_string(mappe.join(&n)).unwrap()))
        .collect();
    ut.sort();
    ut
}

fn filer(yaml: &str) -> Vec<(String, String)> {
    let r = config::les_aarsregnskap(yaml).unwrap();
    let mut n = 0;
    aarsregnskap::bygg_filer(&r, "2027-01-02", &mut || {
        n += 1;
        format!("rad-{n}")
    })
}

fn xml<'a>(filer: &'a [(String, String)], slutt: &str) -> &'a str {
    &filer.iter().find(|(navn, _)| navn.ends_with(slutt)).unwrap().1
}

#[test]
fn alt_ekorn_skriver_foelger_broennoeysunds_skjema() {
    let (hoved, under) = (skjema("RR0002H_M.schema.json"), skjema("RR0002U_M.schema.json"));
    let configer = configer();
    assert!(configer.len() >= 10, "{} configer", configer.len());
    for (navn, yaml) in &configer {
        let f = filer(yaml);
        assert_eq!(avvik(xml(&f, "_hovedskjema.xml"), &hoved), Vec::<String>::new(), "{navn}, hovedskjema");
        assert_eq!(avvik(xml(&f, "_underskjema.xml"), &under), Vec::<String>::new(), "{navn}, underskjema");
    }
}

/// Kontrollen over er ikke tom: den ser feil orid, feil rekkefølge, ukjente elementer, et
/// element som står to ganger, og en påkrevd attributt som mangler.
#[test]
fn kontrollen_mot_skjemaet_ser_feilene() {
    let under = skjema("RR0002U_M.schema.json");
    let (_, yaml) = configer().into_iter().find(|(n, _)| n == "config.golden.yaml").unwrap();
    let f = filer(&yaml);
    let god = xml(&f, "_underskjema.xml");
    assert_eq!(avvik(god, &under), Vec::<String>::new());
    let galt = |fra: &str, til: &str| {
        assert!(god.contains(fra), "{fra} står ikke i dokumentet");
        avvik(&god.replacen(fra, til, 1), &under).join("\n")
    };
    assert!(galt(r#"<aarets orid="219">"#, r#"<aarets orid="218">"#).contains(r#"orid="218", skjemaet har "219""#));
    assert!(galt(r#"<sumEiendeler><aarets orid="219">"#, r#"<sumEiendeler><fjoraarets orid="7127">0</fjoraarets><aarets orid="219">"#).contains("aarets står etter fjoraarets, skjemaet har det foran"));
    assert!(galt("<sumEiendeler>", "<sumAlt>1</sumAlt><sumEiendeler>").contains("elementet sumAlt finnes ikke her"));
    assert!(galt("<sumEiendeler>", "<sumEiendeler><aarets orid=\"219\">1</aarets></sumEiendeler><sumEiendeler>").contains("kan bare stå én gang"));
    assert!(galt(" versjon=\"1.1\"", "").contains("attributtet versjon mangler"));
    assert!(galt(r#"<aarets orid="219">"#, r#"<aarets orid="219">x"#).contains("ikke et helt tall"));
}

/// Renter Ekorn fører er renter til banken eller til en långiver: «Annen rentekostnad».
/// Linjen foran i skjemaet er «Rentekostnad til foretak i samme konsern».
#[test]
fn rentekostnadene_staar_som_annen_rentekostnad() {
    let (_, yaml) = configer().into_iter().find(|(n, _)| n == "config.golden.yaml").unwrap();
    let yaml = yaml.replacen("  rentekostnader: 0", "  rentekostnader: 250", 1);
    let r = config::les_aarsregnskap(&yaml).unwrap();
    assert_eq!(r.resultat.rentekostnader, 250.0);
    let under = aarsregnskap::underskjema(&r.i_hele_kroner(), &mut || "rad".to_string());
    assert!(under.contains(r#"<annenRentekostnad><aarets orid="2216">250</aarets><fjoraarets orid="7039">"#), "{under}");
    assert!(!under.contains("<rentekostnad>"), "{under}");
    assert_eq!(avvik(&under, &skjema("RR0002U_M.schema.json")), Vec::<String>::new());
}

/// Linjer som er 0 begge år, utelates. Skjemaet skal følges uansett hvilke som faller bort:
/// hvert tall i regnskapet får en tilfeldig verdi, også 0 og negative, i et år med megler.
#[test]
fn skjemaet_foelges_uansett_hvilke_linjer_som_faller_bort() {
    let under = skjema("RR0002U_M.schema.json");
    let (_, grunnlag) = configer().into_iter().find(|(n, _)| n == "config.megler.yaml").unwrap();
    let (regnskap, resten) = grunnlag.split_once("\nskattemelding:").unwrap();
    const VERDIER: [&str; 8] = ["0", "0", "0", "0", "125", "3017.40", "-50", "0.5"];
    let mut froe: u64 = 20261226;
    let mut med_investering = 0;
    for nr in 0..300 {
        let mut yaml = String::new();
        for linje in regnskap.lines() {
            match linje.split_once(": ") {
                Some((noekkel, verdi)) if linje.starts_with("    ") && verdi.parse::<f64>().is_ok() => {
                    froe = froe.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                    yaml += &format!("{noekkel}: {}\n", VERDIER[((froe >> 33) as usize) % VERDIER.len()]);
                }
                _ => yaml += &format!("{linje}\n"),
            }
        }
        yaml += &format!("skattemelding:{resten}");
        let r = config::les_aarsregnskap(&yaml).unwrap_or_else(|e| panic!("tilfelle {nr}: {}", e.melding));
        let xml = aarsregnskap::underskjema(&r.i_hele_kroner(), &mut || "rad".to_string());
        assert_eq!(avvik(&xml, &under), Vec::<String>::new(), "tilfelle {nr}:\n{yaml}");
        med_investering += usize::from(xml.contains("<investering>"));
    }
    assert!((50..250).contains(&med_investering), "{med_investering} av 300 har investeringer");
}
