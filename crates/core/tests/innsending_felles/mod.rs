//! Felles for testene av innsendingen: byggene kontrollert mot Skatteetatens og
//! Brønnøysundregistrenes skjemaer, og oppslag i det som er bygget.
#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::process::Command;

use ekorn_core::innsending::aarsregnskap;
use ekorn_core::innsending::config;
use ekorn_core::innsending::kodelister::{self, Liste};
use ekorn_core::innsending::skattemelding::{self as sm, Skjema};

use crate::brreg_skjema;

pub fn rot() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

pub fn sum(xml: &str, tagg: &str) -> i64 {
    let Some(start) = xml.find(&format!("<{tagg}><beloep><beloep>")) else { return 0 };
    xml[start + tagg.len() + 2 + "<beloep><beloep>".len()..].split(".00<").next().unwrap().parse().unwrap()
}

/// Beløpet på posten med denne koden: i resultatregnskapet, i balansen eller blant de
/// permanente forskjellene. Skatteetaten krever at id er lik koden.
pub fn post(xml: &str, kode: &str) -> Option<i64> {
    let dok = roxmltree::Document::parse(xml).unwrap();
    let navn = |n: &roxmltree::Node, navn: &str| n.tag_name().name() == navn;
    let el = dok.descendants().find(|n| n.children().any(|b| navn(&b, "id") && b.text() == Some(kode)))?;
    let beloep = el.descendants().find(|n| navn(n, "beloep") && n.children().all(|b| b.is_text()))?;
    beloep.text()?.strip_suffix(".00")?.parse().ok()
}

pub fn koder<'a>(xml: &'a str, tagg: &str) -> Vec<&'a str> {
    let (start, slutt) = (format!("<{tagg}>"), format!("</{tagg}>"));
    xml.split(&start).skip(1).filter_map(|d| d.split(&slutt).next()).filter(|k| !k.is_empty() && !k.contains('<')).collect()
}

/// Gyldig etter Skatteetatens skjema, med koder som finnes, og med regnestykkene Skatteetaten
/// kontrollerer.
pub fn kontroller(navn: &str, yaml: &str) -> sm::Bygg {
    let har_xmllint = Command::new("xmllint").arg("--version").output().is_ok();
    assert!(har_xmllint || !std::env::var("EKORN_XSD").is_ok_and(|v| v == "1"), "EKORN_XSD=1, men xmllint er ikke installert");
    let tmp = tempfile::tempdir().unwrap();
    let mut bygget = None;
    for (skjema, ns_xsd, sm_xsd) in [(Skjema::Aar2025, "naeringsspesifikasjon_v6_ekstern.xsd", "skattemeldingUpersonlig_v5_ekstern.xsd"), (Skjema::Aar2026, "naeringsspesifikasjon_v7_ekstern.xsd", "skattemeldingUpersonlig_v6_ekstern.xsd")] {
        let b = sm::bygg_etter(skjema, yaml, 123456, Some("dok-1"), false).unwrap_or_else(|e| panic!("{navn}: {e:?}"));
        let ns = &b.naeringsspesifikasjon;
        for (slag, innhold, xsd) in [("ns", ns, ns_xsd), ("sm", &b.skattemelding, sm_xsd)] {
            if !har_xmllint {
                continue;
            }
            let fil = tmp.path().join(format!("{slag}.xml"));
            std::fs::write(&fil, innhold).unwrap();
            let ut = Command::new("xmllint").arg("--noout").arg("--schema").arg(rot().join("skjema/skattemelding").join(xsd)).arg(&fil).output().unwrap();
            assert!(ut.status.success(), "{navn}, {slag}, {skjema:?}: {}", String::from_utf8_lossy(&ut.stderr));
        }
        for kode in koder(ns, "resultatOgBalanseregnskapstype") {
            assert!(kodelister::finnes(skjema, Liste::ResultatregnskapOgBalanse, kode), "{navn}: {kode} finnes ikke for {skjema:?}");
        }
        for (tagg, liste) in [("permanentForskjellstype", Liste::PermanentForskjellstype), ("egenkapitalendringstype", Liste::Egenkapitalendringstype)] {
            for kode in koder(ns, tagg) {
                assert!(kodelister::finnes(skjema, liste, kode), "{navn}: {kode} finnes ikke for {skjema:?}");
            }
        }
        assert_eq!(sum(ns, "sumBalanseverdiForEiendel"), sum(ns, "sumGjeldOgEgenkapital"), "{navn}");
        assert_eq!(sum(ns, "sumBalanseverdiForAnleggsmiddel") + sum(ns, "sumBalanseverdiForOmloepsmiddel"), sum(ns, "sumBalanseverdiForEiendel"), "{navn}");
        assert_eq!(sum(ns, "utgaaendeEgenkapital"), sum(ns, "sumEgenkapital"), "{navn}");
        assert_eq!(sum(ns, "aarsresultat") + sum(ns, "sumTilleggINaeringsinntekt") - sum(ns, "sumFradragINaeringsinntekt"), sum(ns, "skattemessigResultat"), "{navn}");
        bygget = Some(b);
    }
    bygget.unwrap()
}

pub fn underskjema(yaml: &str) -> String {
    let r = config::les_aarsregnskap(yaml).unwrap();
    let mut n = 0;
    let filer = aarsregnskap::bygg_filer(&r, "2028-01-02", &mut || {
        n += 1;
        format!("rad-{n}")
    });
    let hoved = &filer.iter().find(|(navn, _)| navn.ends_with("_hovedskjema.xml")).unwrap().1;
    assert_eq!(brreg_skjema::avvik(hoved, &brreg_skjema::skjema("RR0002H_M.schema.json")), Vec::<String>::new());
    let under = filer.into_iter().find(|(navn, _)| navn.ends_with("_underskjema.xml")).unwrap().1;
    assert_eq!(brreg_skjema::avvik(&under, &brreg_skjema::skjema("RR0002U_M.schema.json")), Vec::<String>::new());
    under
}
