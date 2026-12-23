//! Arbeidskopien: det som ikke er låst ennå, kopiert til lagringsstedene. Bare mapper i en
//! midlertidig mappe: ingenting går ut på nettet.

use std::fs;
use std::path::{Path, PathBuf};

use chrono::NaiveDateTime;
use ekorn_core::lager::{self, arbeidskopi, Konfig, Oppsett, Plass, Slag};

const FNR: &str = "24847799354";

struct Miljo {
    _t: tempfile::TempDir,
    base: PathBuf,
    rot: PathBuf,
    oppsett: Oppsett,
}

fn skriv(rot: &Path, sti: &str, innhold: &str) {
    let f = rot.join(sti);
    fs::create_dir_all(f.parent().unwrap()).unwrap();
    fs::write(&f, innhold).unwrap();
}

fn kl(s: &str) -> NaiveDateTime {
    NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M").unwrap()
}

fn miljo(steder: &[&str]) -> Miljo {
    let t = tempfile::tempdir().unwrap();
    let base = t.path().canonicalize().unwrap();
    let rot = base.join("selskap");
    skriv(&rot, "selskap.yaml", &format!("selskap:\n  navn: \"Test Holding AS\"\n  org_nummer: \"123456785\"\n  aksjekapital: 30000\naksjonaerer:\n  - navn: \"Kari\"\n    fodselsnummer: \"{FNR}\"\n"));
    skriv(&rot, "2025/svar.yaml", "svar: []\n");
    skriv(&rot, "2025/bilag/01 faktura.pdf", "pdf");
    skriv(&rot, "logg/ekorn.jsonl", "{}\n");
    let konfig = base.join("konfig");
    fs::create_dir_all(&konfig).unwrap();
    let oppsett = Oppsett { nokkel: konfig.join("nokkel.txt"), mappe: konfig };
    ekorn_core::sikre::klargjor_nokkel(&rot, &oppsett, "2026-03-01").unwrap();
    for n in steder {
        let sti = base.join(n);
        fs::create_dir_all(&sti).unwrap();
        lager::legg_til(&rot, &oppsett, Plass { navn: (*n).into(), slag: Slag::Mappe { sti }, land: "NO".into(), drift: String::new() }, None, "2026-03-01").unwrap();
    }
    Miljo { _t: t, base, rot, oppsett }
}

fn lag(m: &Miljo, naa: &str) -> Vec<String> {
    let konfig = Konfig::les(&m.oppsett).unwrap();
    arbeidskopi::lag_med(&m.rot, &m.oppsett, &lager::aapne(&m.oppsett, &konfig), kl(naa), false).unwrap()
}

fn hent(m: &Miljo, rot: &Path, til: &str) -> Result<arbeidskopi::Hentet, String> {
    let konfig = Konfig::les(&m.oppsett).unwrap();
    arbeidskopi::hent_med(rot, &m.oppsett, &lager::aapne(&m.oppsett, &konfig), &m.base.join(til))
}

fn kopier(m: &Miljo, sted: &str) -> usize {
    fs::read_dir(m.base.join(sted).join("ekorn/123456785")).map(|d| d.flatten().filter(|e| e.file_name().to_string_lossy().ends_with(".age") && !e.file_name().to_string_lossy().contains("bilag")).count()).unwrap_or(0)
}

/// Pakken med bilag i en av de to plassene, slik den ligger i lagringsstedet.
fn bilagspakke(m: &Miljo, sted: &str, plass: u8) -> Option<Vec<u8>> {
    fs::read(m.base.join(sted).join(format!("ekorn/123456785/arbeid-bilag-{plass}.tar.gz.age"))).ok()
}

#[test]
fn bilagene_sendes_bare_naar_de_er_endret() {
    let m = miljo(&["usb"]);
    lag(&m, "2026-03-02 10:00");
    let foerste = bilagspakke(&m, "usb", 1).expect("bilagene er med");
    // Et nytt svar sender kopien på nytt, men ikke bilagene.
    lag_endret(&m, "2026-03-03 10:00", "ny");
    assert!(bilagspakke(&m, "usb", 1).unwrap() == foerste && bilagspakke(&m, "usb", 2).is_none());
    // Et nytt bilag gir en ny pakke ved siden av den forrige.
    skriv(&m.rot, "2025/bilag/02 avtale.pdf", "avtale");
    lag(&m, "2026-03-03 12:00");
    assert!(bilagspakke(&m, "usb", 1).unwrap() == foerste && bilagspakke(&m, "usb", 2).is_some());
    let h = hent(&m, &m.rot, "hentet").unwrap();
    assert!(h.mangler.is_empty() && h.filer.contains(&"2025/bilag/02 avtale.pdf".to_string()), "{h:?}");
    assert_eq!(fs::read(m.base.join("hentet/2025/bilag/01 faktura.pdf")).unwrap(), b"pdf");
}

#[test]
fn et_sted_som_er_nytt_faar_ogsaa_bilagene() {
    let m = miljo(&["usb", "nas"]);
    fs::rename(m.base.join("usb"), m.base.join("borte")).unwrap();
    lag(&m, "2026-03-02 10:00");
    fs::rename(m.base.join("borte"), m.base.join("usb")).unwrap();
    lag_endret(&m, "2026-03-04 10:00", "ny");
    assert!(bilagspakke(&m, "usb", 1).is_some() && bilagspakke(&m, "nas", 2).is_none());
}

#[test]
fn bilag_som_er_byttet_ut_i_lagringsstedet_hentes_ikke() {
    let m = miljo(&["usb"]);
    lag(&m, "2026-03-02 10:00");
    let (gammel, sig) = (bilagspakke(&m, "usb", 1).unwrap(), fs::read(m.base.join("usb/ekorn/123456785/arbeid-bilag-1.tar.gz.age.sig")).unwrap());
    skriv(&m.rot, "2025/bilag/01 faktura.pdf", "ny pdf");
    lag(&m, "2026-03-03 10:00");
    // En eldre pakke, ekte signert, legges tilbake over den nye.
    let plass2 = m.base.join("usb/ekorn/123456785/arbeid-bilag-2.tar.gz.age");
    fs::write(&plass2, gammel).unwrap();
    fs::write(plass2.with_file_name("arbeid-bilag-2.tar.gz.age.sig"), sig).unwrap();
    let h = hent(&m, &m.rot, "hentet").unwrap();
    assert_eq!(h.mangler, ["2025/bilag/01 faktura.pdf"]);
    assert!(!m.base.join("hentet/2025/bilag/01 faktura.pdf").exists());
}

#[test]
fn arbeidskopien_har_alt_som_ikke_er_laast_og_kan_hentes_uten_regnskapsmappa() {
    let m = miljo(&["usb", "nas"]);
    skriv(&m.rot, "2024/regnskap.md", include_str!("../../../tests/fixtures/regnskap/regnskap.2025.md"));
    ekorn_core::laas::laas(&m.rot, 2024, "2026-03-01").unwrap();
    lag(&m, "2026-03-02 10:00");
    let foer = fs::read(m.rot.join("selskap.yaml")).unwrap();
    // Maskinen er borte: bare organisasjonsnummeret, nøklene og lagringsstedene er igjen.
    fs::remove_dir_all(&m.rot).unwrap();
    let tom = m.base.join("ny");
    skriv(&tom, "selskap.yaml", "selskap:\n  org_nummer: \"123456785\"\n");
    let h = hent(&m, &tom, "hentet").unwrap();
    assert_eq!((h.sted.as_str(), h.tid), ("usb", kl("2026-03-02 10:00")));
    let les = |f: &str| fs::read(m.base.join("hentet").join(f));
    assert_eq!(les("selskap.yaml").unwrap(), foer);
    assert_eq!(les("2025/bilag/01 faktura.pdf").unwrap(), b"pdf");
    assert!(les("logg/ekorn.jsonl").is_ok());
    assert!(les("2024/regnskap.md").is_err(), "et låst år har sin egen kopi");
    let feil = hent(&m, &tom, "hentet").unwrap_err();
    assert!(feil.contains("finnes fra før"), "{feil}");
}

#[test]
fn arbeidskopien_er_kryptert_og_bare_eieren_kan_lese_den() {
    let m = miljo(&["usb"]);
    // En regnskapsfører som kan lese kopiene av låste år.
    let annen = age::x25519::Identity::generate();
    ekorn_core::mottakere::legg_til(&m.rot, &m.oppsett, &annen.to_public().to_string(), "regnskapsfører").unwrap();
    lag(&m, "2026-03-02 10:00");
    let mappe = m.base.join("usb/ekorn/123456785");
    let fil = fs::read_dir(&mappe).unwrap().flatten().map(|e| e.path()).find(|p| p.extension().is_some_and(|x| x == "age")).unwrap();
    let kryptert = fs::read(fil).unwrap();
    assert!(!String::from_utf8_lossy(&kryptert).contains(FNR));
    let dec = age::Decryptor::new(&kryptert[..]).unwrap();
    assert!(dec.decrypt(std::iter::once(&annen as &dyn age::Identity)).is_err());
}

#[test]
fn det_kopieres_bare_naar_noe_er_endret_og_de_tre_siste_dagene_staar() {
    let m = miljo(&["usb"]);
    assert!(!lag(&m, "2026-03-02 10:00").is_empty());
    assert!(lag(&m, "2026-03-05 10:00").is_empty(), "ingenting er endret");
    // Loggen alene er ikke en endring.
    skriv(&m.rot, "logg/ekorn.jsonl", "{}\n{}\n");
    assert!(lag(&m, "2026-03-05 11:00").is_empty());
    for (i, dag) in ["2026-03-06 10:00", "2026-03-06 12:00", "2026-03-07 10:00", "2026-03-08 10:00", "2026-03-09 10:00"].iter().enumerate() {
        skriv(&m.rot, "2025/svar.yaml", &format!("svar: [{i}]\n"));
        assert!(!lag(&m, dag).is_empty());
        assert!(kopier(&m, "usb") <= 3);
    }
    assert_eq!(kopier(&m, "usb"), 3);
    hent(&m, &m.rot, "hentet").unwrap();
    assert_eq!(fs::read_to_string(m.base.join("hentet/2025/svar.yaml")).unwrap(), "svar: [4]\n", "den nyeste hentes");
}

#[test]
fn et_sted_som_var_borte_faar_kopien_neste_gang_uten_at_de_andre_skrives_paa_nytt() {
    let m = miljo(&["usb", "nas"]);
    fs::rename(m.base.join("usb"), m.base.join("borte")).unwrap();
    let linjer = lag(&m, "2026-03-02 10:00").join("\n");
    assert!(linjer.contains("usb") && linjer.contains("nas"), "{linjer}");
    let status = arbeidskopi::linje(&m.rot, &m.oppsett).unwrap();
    assert!(status.contains("nas") && status.contains("usb"), "{status}");
    let nas = || fs::read(m.base.join("nas/ekorn/123456785/arbeid-1.tar.gz.age")).unwrap();
    let foer = nas();
    fs::rename(m.base.join("borte"), m.base.join("usb")).unwrap();
    lag(&m, "2026-03-04 10:00");
    assert_eq!((kopier(&m, "usb"), nas() == foer), (1, true));
}

#[test]
fn en_kopi_som_ikke_er_eierens_hentes_ikke() {
    let m = miljo(&["usb"]);
    lag(&m, "2026-03-02 10:00");
    let sig = m.base.join("usb/ekorn/123456785/arbeid-1.tar.gz.age.sig");
    fs::write(&sig, "00".repeat(64)).unwrap();
    let feil = hent(&m, &m.rot, "hentet").unwrap_err();
    assert!(feil.contains("ikke signert"), "{feil}");
    assert!(!m.base.join("hentet").exists());
}

#[test]
fn av_seg_selv_kopieres_hoeyst_en_gang_i_timen_og_aldri_eksempelet() {
    let m = miljo(&["usb"]);
    // Appen kontakter ingen av seg selv: eieren må be om det først.
    assert!(arbeidskopi::ved_behov(&m.rot, &m.oppsett, kl("2026-03-02 09:00")).is_none());
    assert_eq!(kopier(&m, "usb"), 0);
    arbeidskopi::slaa_paa(&m.rot, &m.oppsett, kl("2026-03-02 10:00")).unwrap();
    skriv(&m.rot, "2025/svar.yaml", "svar: [1]\n");
    assert!(arbeidskopi::ved_behov(&m.rot, &m.oppsett, kl("2026-03-02 10:30")).is_none());
    assert!(arbeidskopi::ved_behov(&m.rot, &m.oppsett, kl("2026-03-02 11:01")).is_some());
    arbeidskopi::slaa_av(&m.rot, &m.oppsett).unwrap();
    skriv(&m.rot, "2025/svar.yaml", "svar: [2]\n");
    assert!(arbeidskopi::ved_behov(&m.rot, &m.oppsett, kl("2026-03-04 10:00")).is_none());
    assert_eq!(kopier(&m, "usb"), 1, "kopien som finnes, blir liggende");

    let e = miljo(&["usb"]);
    arbeidskopi::slaa_paa(&e.rot, &e.oppsett, kl("2026-03-01 10:00")).unwrap();
    fs::write(e.rot.join("selskap.yaml"), include_str!("../../../selskap.example.yaml")).unwrap();
    assert!(arbeidskopi::ved_behov(&e.rot, &e.oppsett, kl("2026-03-02 10:00")).is_none());
    // Uten lagringssteder skjer det ingenting, og det sies ingenting.
    let uten = miljo(&[]);
    assert!(arbeidskopi::ved_behov(&uten.rot, &uten.oppsett, kl("2026-03-02 10:00")).is_none());
    assert!(arbeidskopi::linje(&uten.rot, &uten.oppsett).is_none());
}

#[test]
fn en_ny_maskin_skriver_ikke_over_kopien_som_ligger_der() {
    let m = miljo(&["usb", "nas"]);
    skriv(&m.rot, "2025/svar.yaml", "svar: [gammel]\n");
    lag(&m, "2026-03-02 10:00");
    // Den nye maskinen har nøklene og stedene, men ikke det den gamle husket.
    fs::remove_file(m.oppsett.mappe.join("arbeidskopi-123456785.json")).unwrap();
    skriv(&m.rot, "2025/svar.yaml", "svar: [ny]\n");
    lag(&m, "2026-03-02 12:00");
    assert_eq!(kopier(&m, "usb"), 2, "den forrige kopien står");

    // Er alle plassene brukt, er det den eldste som går.
    lag_endret(&m, "2026-03-03 10:00", "tredje");
    assert_eq!(kopier(&m, "usb"), 3);
    fs::remove_file(m.oppsett.mappe.join("arbeidskopi-123456785.json")).unwrap();
    lag_endret(&m, "2026-03-04 10:00", "fjerde");
    let husket = fs::read_to_string(m.oppsett.mappe.join("arbeidskopi-123456785.json")).unwrap();
    assert!(husket.contains("\"plass\":1"), "{husket}");
}

#[test]
fn kom_kopien_ingen_steder_sier_ekorn_ikke_at_den_holdes_oppdatert() {
    let m = miljo(&["usb"]);
    fs::remove_dir_all(m.base.join("usb")).unwrap();
    fs::write(m.base.join("usb"), "ikke en mappe").unwrap();
    let feil = arbeidskopi::slaa_paa(&m.rot, &m.oppsett, kl("2026-03-02 10:00")).unwrap_err();
    assert!(feil.contains("usb"), "{feil}");
    assert!(!arbeidskopi::er_paa(&m.rot, &m.oppsett));
}

fn lag_endret(m: &Miljo, naa: &str, svar: &str) {
    skriv(&m.rot, "2025/svar.yaml", &format!("svar: [{svar}]\n"));
    lag(m, naa);
}
