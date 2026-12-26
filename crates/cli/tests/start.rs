//! Det `ekorn start` skriver: malen for selskap.yaml og .gitignore, på språket Ekorn snakker.
//! Malene på de to språkene har de samme nøklene og verdiene, bare forklaringene er ulike.

use std::path::Path;
use std::process::Command;

const NB: &str = include_str!("../../../selskap.example.yaml");
const EN: &str = include_str!("../../../selskap.example.en.yaml");
const IGNORER_NB: &str = include_str!("../../core/maler/gitignore.nb");
const IGNORER_EN: &str = include_str!("../../core/maler/gitignore.en");

/// Linjene uten kommentarer: nøklene, verdiene og innrykket. En nøkkel som er kommentert
/// ut (`# kjopt_aar: 2025`) tas med, uten kommentaren etter.
fn struktur(yaml: &str) -> Vec<String> {
    yaml.lines()
        .filter_map(|l| {
            let inn = &l[..l.len() - l.trim_start().len()];
            let rest = l.trim_start();
            // En nøkkel som er kommentert ut: «# navn: verdi», med innrykk.
            let (ut, rest) = match rest.strip_prefix("# ") {
                Some(r) if !inn.is_empty() && r.split_once(':').is_some_and(|(k, _)| !k.is_empty() && k.chars().all(|c| c.is_ascii_lowercase() || c == '_')) => ("# ", r),
                _ => ("", rest),
            };
            // Ingen av verdiene har # i seg, så alt etter # er en kommentar.
            let uten = rest.split('#').next().unwrap_or("").trim_end();
            (!uten.is_empty()).then(|| format!("{inn}{ut}{uten}"))
        })
        .collect()
}

#[test]
fn malene_paa_bokmaal_og_engelsk_har_de_samme_noeklene_og_verdiene() {
    let (nb, en) = (struktur(NB), struktur(EN));
    assert!(nb.len() > 30, "{nb:?}");
    assert_eq!(nb, en, "selskap.example.yaml og selskap.example.en.yaml skal ha de samme nøklene og verdiene");
    assert!(nb.iter().any(|l| l.contains("# kjopt_aar: 2025")) && nb.iter().any(|l| l.contains("# datterselskap: true")));
    // Og de leses likt.
    let les = |y: &str| format!("{:?}", ekorn_core::spor::Selskap::les(y).unwrap());
    assert_eq!(les(NB), les(EN));
    // Den engelske forklarer hver norske nøkkel med ordlistas ord.
    for (noekkel, forklaring) in [("annen_egenkapital", "other equity"), ("laan_fra_aksjonaer", "shareholder loan"), ("avsatt_utbytte", "dividend payable"), ("betalbar_skatt", "tax payable"), ("leverandoergjeld", "accounts payable"), ("aapningsbalanse", "Opening balance"), ("eierposter", "Shareholdings"), ("fodselsnummer", "national identity number")] {
        assert!(EN.lines().any(|l| l.contains(noekkel) && l.contains(forklaring)) || EN.contains(&format!("{forklaring} ({noekkel})")), "{noekkel}: {forklaring}");
    }
}

#[test]
fn malen_sier_ikke_at_den_skal_kopieres_naar_start_alt_har_laget_den() {
    for mal in [NB, EN] {
        let topp: String = mal.lines().take(3).collect::<Vec<_>>().join("\n");
        assert!(topp.contains("selskap.yaml") && topp.contains("ekorn start"), "{topp}");
        assert!(!topp.starts_with("# Stamdata for selskapet. Kopier denne til selskap.yaml"), "{topp}");
    }
    // Åpningsbalansen gjelder det første året Ekorn fører, og brukes ikke når fjoråret finnes.
    assert!(NB.contains("det første året Ekorn fører") && NB.contains("utgående balanse 31.12 året før") && NB.contains("tallene her brukes ikke"));
    assert!(EN.contains("the first year\n# Ekorn does the books for") && EN.contains("closing balance on 31.12 of the year\n# before") && EN.contains("the figures here are not used"));
}

#[test]
fn gitignore_for_regnskapsmappa_har_bare_det_brukeren_trenger() {
    // Alt den gamle fila holdt utenfor git av brukerens egne opplysninger, er med på begge språk.
    let vern = ["selskap.yaml", "*/config.yaml", "aksjonaerregister_*.xml", "*.pem", ".env", "*/bilag/*", "!*/bilag/.gitkeep", "*/bankeksport.csv", "*/megler.csv", "*/saf-t.xml", ".lovdata/", "frister.ics", "regnskapsforer-*/", "regnskapsforer-*.zip"];
    for mal in [IGNORER_NB, IGNORER_EN] {
        let regler: Vec<&str> = mal.lines().filter(|l| !l.starts_with('#') && !l.trim().is_empty()).collect();
        assert_eq!(regler, vern, "{mal}");
        for internt in ["TLA", "tla", "scripts/", ".claude", "STATUS.md", "target/", "Rust", "__pycache__", "Python"] {
            assert!(!mal.contains(internt), "{internt}: {mal}");
        }
    }
}

fn start(sprak: &str) -> (tempfile::TempDir, String) {
    let (rot, uts) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let ut = Command::new(env!("CARGO_BIN_EXE_ekorn")).arg("--mappe").arg(rot.path()).arg("start").env("EKORN_SPRAK", sprak).env("EKORN_UTSEENDE", uts.path()).output().unwrap();
    assert!(ut.status.success());
    (rot, String::from_utf8_lossy(&ut.stdout).into_owned())
}

fn les(rot: &Path, fil: &str) -> String {
    std::fs::read_to_string(rot.join(fil)).unwrap()
}

#[test]
fn start_skriver_malene_paa_spraaket_ekorn_snakker() {
    let (rot, ut) = start("nb");
    assert!(ut.contains("Laget selskap.yaml"), "{ut}");
    assert_eq!(les(rot.path(), "selskap.yaml"), NB);
    assert_eq!(les(rot.path(), ".gitignore"), IGNORER_NB);
    let (rot, ut) = start("en");
    assert!(ut.contains("Created selskap.yaml") || ut.contains("selskap.yaml"), "{ut}");
    assert_eq!(les(rot.path(), "selskap.yaml"), EN);
    assert_eq!(les(rot.path(), ".gitignore"), IGNORER_EN);
}
