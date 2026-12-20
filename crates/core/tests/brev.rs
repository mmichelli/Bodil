//! «Jeg har fått et brev om gebyr eller tvangsmulkt. Hva betyr det, og hva gjør jeg i dag?»
//! Svaret bygger på mappa: hvilke år som ikke er levert, og hva som er neste steg.

use std::fs;
use std::path::Path;

use chrono::NaiveDate;
use ekorn_core::kjerne;

fn d(s: &str) -> NaiveDate {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
}

fn selskap() -> tempfile::TempDir {
    let t = tempfile::tempdir().unwrap();
    fs::write(t.path().join("selskap.yaml"), include_str!("../../../selskap.example.yaml")).unwrap();
    t
}

fn tekst(rot: &Path, hva: Option<&str>) -> String {
    kjerne::brev(rot, hva, d("2026-12-19")).unwrap().join("\n")
}

#[test]
fn uten_brev_vises_de_to_brevene_ekorn_kjenner() {
    let t = selskap();
    let ut = tekst(t.path(), None);
    assert!(ut.contains("ekorn brev gebyr"), "{ut}");
    assert!(ut.contains("ekorn brev tvangsmulkt"), "{ut}");
    assert!(ut.contains("Regnskapsregisteret") && ut.contains("Skatteetaten"), "{ut}");
}

#[test]
fn gebyr_sier_hva_det_er_og_hva_som_gjoeres_i_dag_for_aaret_som_ikke_er_levert() {
    let t = selskap();
    let ut = tekst(t.path(), Some("gebyr"));
    // Hva det er, med loven det bygger på.
    assert!(ut.contains("regnskapsloven § 8-3"), "{ut}");
    assert!(ut.contains("26 uker"), "{ut}");
    // Hva som gjøres i dag: året som ikke er levert, og første steg i Ekorn.
    assert!(ut.contains("2025"), "{ut}");
    assert!(ut.contains("ekorn foer 2025"), "{ut}");
    // Styreansvaret og ettergivelsen, i den rekkefølgen de kommer.
    let (betal, soek) = (ut.find("tre uker").expect("fristen for å betale"), ut.find("slippe").expect("søknaden"));
    assert!(betal < soek, "betal først, søk etterpå:\n{ut}");
    // Hvordan det sendes, og at en lås ikke kan angres.
    assert!(ut.contains("ekorn send") && ut.contains("«Send inn»") && ut.contains("kan ikke angres"), "{ut}");
    // Og hvordan betalingen føres når den kommer i bankfila.
    assert!(ut.contains("regnskapsfører"), "{ut}");
}

#[test]
fn tvangsmulkt_gjelder_skattemeldingen_og_aksjonaerregisteroppgaven() {
    let t = selskap();
    let ut = tekst(t.path(), Some("tvangsmulkt"));
    assert!(ut.contains("skatteforvaltningsloven § 14-1"), "{ut}");
    assert!(ut.contains("50 ganger rettsgebyret"), "{ut}");
    assert!(ut.contains("Skattemeldingen") || ut.contains("skattemeldingen"), "{ut}");
    assert!(ut.contains("ksjonærregisteroppgaven"), "{ut}");
    assert!(ut.contains("ekorn foer 2025"), "{ut}");
}

#[test]
fn et_dokument_som_er_sendt_fra_ekorn_sies_det_fra_om() {
    let t = selskap();
    let rot = t.path();
    fs::create_dir_all(rot.join("2025/innsending")).unwrap();
    fs::write(rot.join("2025/bankeksport.csv"), "dato,beskrivelse,belop\n").unwrap();
    fs::write(rot.join("2025/innsending/kvittering_aarsregnskap.json"), "{}").unwrap();
    let ut = tekst(rot, Some("gebyr"));
    // Årsregnskapet er bare lastet opp: det er ikke levert før det er signert i Altinn.
    assert!(ut.contains("er lastet opp fra Ekorn") && ut.contains("signert i Altinn") && !ut.contains("er sendt fra Ekorn"), "{ut}");
    assert!(!ut.contains("ekorn foer 2025"), "{ut}");
    // Tvangsmulkten gjelder andre dokumenter, som ikke er sendt.
    let ut = tekst(rot, Some("tvangsmulkt"));
    assert!(ut.contains("ikke sendt fra Ekorn"), "{ut}");
}

#[test]
fn engelske_og_vanlige_ord_for_brevene_virker_ogsaa() {
    let t = selskap();
    for (ord, lov) in [("forsinkelsesgebyr", "§ 8-3"), ("late-fee", "§ 8-3"), ("mulkt", "§ 14-1"), ("fine", "§ 14-1")] {
        assert!(tekst(t.path(), Some(ord)).contains(lov), "{ord}");
    }
}

#[test]
fn et_ukjent_brev_gir_valgene() {
    let t = selskap();
    let feil = kjerne::brev(t.path(), Some("purring"), d("2026-12-19")).unwrap_err();
    assert!(feil.contains("gebyr") && feil.contains("tvangsmulkt"), "{feil}");
    let feil = kjerne::brev(t.path(), Some("gebyrr"), d("2026-12-19")).unwrap_err();
    assert!(feil.contains("Mente du ekorn brev gebyr?"), "{feil}");
}

#[test]
fn et_laast_aar_er_levert_og_nevnes_ikke() {
    let t = selskap();
    let rot = t.path();
    fs::create_dir_all(rot.join("2025")).unwrap();
    fs::write(rot.join("2025/laast.json"), "{}").unwrap();
    let ut = tekst(rot, Some("gebyr"));
    assert!(!ut.contains("ekorn foer 2025"), "{ut}");
    assert!(ut.contains("Ekorn finner ikke noe år"), "{ut}");
}

#[test]
fn aarsregnskapet_er_lastet_opp_ikke_sendt_til_det_er_signert() {
    use ekorn_core::kjerne::{self, Sendes};
    let t = selskap();
    let rot = t.path();
    fs::create_dir_all(rot.join("2025/innsending")).unwrap();
    assert_eq!(kjerne::sendestatus_vist(rot, 2025, Sendes::Aarsregnskap), "ikke sendt");
    fs::write(rot.join("2025/innsending/kvittering_aarsregnskap.json"), "{}").unwrap();
    fs::write(rot.join("2025/innsending/kvittering_aksjonaerregister.json"), "{}").unwrap();
    assert_eq!(kjerne::sendestatus_vist(rot, 2025, Sendes::Aarsregnskap), "lastet opp, venter på signering i Altinn");
    assert_eq!(kjerne::sendestatus_vist(rot, 2025, Sendes::Aksjonaerregister), "sendt");
}
