//! Et regnskapsår fra start til sikret kopi, prøvd mot ekte filer i en midlertidig mappe.

use std::fs;
use std::path::{Path, PathBuf};

use ekorn_core::{kjerne, laas, sikre};

const REGNSKAP: &str = include_str!("../../../tests/fixtures/regnskap/regnskap.2025.md");

fn selskap() -> tempfile::TempDir {
    tempfile::tempdir().unwrap()
}

fn skriv(rot: &Path, sti: &str, innhold: &str) -> PathBuf {
    let f = rot.join(sti);
    fs::create_dir_all(f.parent().unwrap()).unwrap();
    fs::write(&f, innhold).unwrap();
    f
}

fn foert_aar(rot: &Path, aar: i32) {
    skriv(rot, &format!("{aar}/bankeksport.csv"), "dato,beskrivelse,belop\n");
    skriv(rot, &format!("{aar}/regnskap.md"), REGNSKAP);
}

#[test]
fn neste_steg_foelger_filene() {
    let t = selskap();
    let rot = t.path();
    fs::create_dir(rot.join("2025")).unwrap();
    let neste = |r: &Path| kjerne::status(r, 2025).neste.unwrap();
    assert!(neste(rot).contains("bankeksport.csv"));
    skriv(rot, "2025/bankeksport.csv", "");
    assert!(neste(rot).starts_with("Før regnskapet"));
    for f in ["regnskap.md", "spesifikasjoner.md", "protokoll.md", "config.yaml"] {
        skriv(rot, &format!("2025/{f}"), REGNSKAP);
    }
    assert!(neste(rot).starts_with("Lag filene til myndighetene"));
    laas::laas(rot, 2025, "2026-06-01").unwrap();
    let s = kjerne::status(rot, 2025);
    assert!(s.laast && !s.sikret);
    assert!(s.neste.unwrap().starts_with("Sikre"));
}

#[test]
fn et_aar_uten_regnskap_kan_ikke_laases() {
    let t = selskap();
    fs::create_dir(t.path().join("2025")).unwrap();
    assert!(laas::laas(t.path(), 2025, "2026-06-01").unwrap_err().contains("ikke ført ferdig"));
    assert!(!laas::er_laast(t.path(), 2025));
}

#[test]
fn en_laas_skrives_aldri_paa_nytt() {
    let t = selskap();
    foert_aar(t.path(), 2025);
    laas::laas(t.path(), 2025, "2026-06-01").unwrap();
    let foer = fs::read(t.path().join("2025/laast.json")).unwrap();
    assert!(laas::laas(t.path(), 2025, "2026-06-02").unwrap_err().contains("allerede låst"));
    assert_eq!(foer, fs::read(t.path().join("2025/laast.json")).unwrap());
}

#[test]
fn endring_sletting_og_tillegg_oppdages() {
    let t = selskap();
    let rot = t.path();
    foert_aar(rot, 2025);
    skriv(rot, "2025/bilag/faktura.pdf", "pdf");
    laas::laas(rot, 2025, "2026-06-01").unwrap();
    assert!(laas::kontroller(rot, true).0.is_empty());

    let regnskap = rot.join("2025/regnskap.md");
    fs::write(&regnskap, REGNSKAP.replacen('1', "2", 1)).unwrap();
    let funn = laas::kontroller(rot, true).0;
    assert!(funn.iter().any(|f| f.contains("2025/regnskap.md er endret etter låsing 2026-06-01")), "{funn:?}");
    fs::write(&regnskap, REGNSKAP).unwrap();
    assert!(laas::kontroller(rot, true).0.is_empty(), "tilbakeført fil skal gi ren kontroll");

    skriv(rot, "2025/ekstra.md", "ny");
    assert!(laas::kontroller(rot, true).0.iter().any(|f| f.contains("2025/ekstra.md er lagt til")));
    fs::remove_file(rot.join("2025/ekstra.md")).unwrap();

    fs::remove_file(rot.join("2025/bilag/faktura.pdf")).unwrap();
    assert!(laas::kontroller(rot, true).0.iter().any(|f| f.contains("2025/bilag/faktura.pdf er slettet")));
    // Mappa ligger ikke i git, så den er den eneste kopien: da er fila slettet, også uten streng kontroll.
    let (funn, _) = laas::kontroller(rot, false);
    assert!(funn.iter().any(|f| f.contains("faktura.pdf")), "{funn:?}");
    // I git er en fil utenfor git som mangler bare en merknad: den kan ligge på en annen maskin.
    if std::process::Command::new("git").arg("-C").arg(rot).args(["init", "-q"]).status().is_ok_and(|s| s.success()) {
        let (funn, merknader) = laas::kontroller(rot, false);
        assert!(funn.is_empty(), "{funn:?}");
        assert!(merknader.iter().any(|m| m.contains("faktura.pdf")));
    }
}

#[test]
fn aar_laases_i_rekkefoelge_og_kjedes() {
    let t = selskap();
    let rot = t.path();
    foert_aar(rot, 2025);
    foert_aar(rot, 2026);
    assert!(laas::laas(rot, 2026, "2027-06-01").unwrap_err().contains("2025 er ikke låst"));
    laas::laas(rot, 2025, "2026-06-01").unwrap();
    // Fjorårets fil brukt som 2026 har ikke 2025s utgående som inngående balanse.
    let funn = laas::kontroller(rot, false).0;
    assert!(funn.iter().any(|f| f.starts_with("2026: inngående")), "{funn:?}");
    assert!(laas::laas(rot, 2026, "2027-06-01").unwrap_err().contains("Et tidligere låst år er endret"));
}

#[test]
fn laasen_inneholder_utgaaende_balanse_i_oere() {
    let t = selskap();
    foert_aar(t.path(), 2025);
    laas::laas(t.path(), 2025, "2026-06-01").unwrap();
    let l: serde_json::Value = serde_json::from_str(&fs::read_to_string(t.path().join("2025/laast.json")).unwrap()).unwrap();
    let b = l["utgaaende_balanse"].as_object().unwrap();
    assert_eq!(b.len(), 12);
    assert!(b.values().all(|v| v.is_i64()));
    assert!(l["forrige"].is_null());
    assert_eq!(l["filer"]["regnskap.md"]["sha256"].as_str().unwrap().len(), 64);
}

/// Én test for hele sikringen: nøkkelstien styres av en miljøvariabel, og den deles av hele prosessen.
#[test]
fn sikring_fra_noekkel_til_kontrollert_kopi() {
    let t = selskap();
    let rot = t.path().join("selskap");
    let maal = t.path().join("kopier");
    let nokkel = t.path().join("hemmelig/nokkel.txt");
    std::env::set_var("EKORN_NOKKEL", &nokkel);
    foert_aar(&rot, 2025);
    skriv(&rot, "2025/bilag/faktura.pdf", "pdf");

    assert!(sikre::sikre(&rot, 2025, &maal, "2026-06-02").unwrap_err().contains("ikke sendt inn og låst"));
    laas::laas(&rot, 2025, "2026-06-01").unwrap();
    assert!(sikre::sikre(&rot, 2025, &maal, "2026-06-02").unwrap_err().contains("Lag en nøkkel først"));

    let (sti, offentlig) = sikre::ny_nokkel(&rot, "2026-06-02").unwrap();
    assert_eq!(sti, nokkel);
    assert!(offentlig.starts_with("age1"));
    let privat = fs::read_to_string(&nokkel).unwrap();
    let hemmelig = privat.lines().find(|l| l.starts_with("AGE-SECRET-KEY-")).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(fs::metadata(&nokkel).unwrap().permissions().mode() & 0o777, 0o600);
    }
    assert!(sikre::ny_nokkel(&rot, "2026-06-03").unwrap_err().contains("skriver aldri over en nøkkel"));
    assert_eq!(privat, fs::read_to_string(&nokkel).unwrap());

    let svar = sikre::sikre(&rot, 2025, &maal, "2026-06-02").unwrap();
    assert!(svar.contains("Lest tilbake og kontrollert"), "{svar}");
    let kopi = maal.join("2025.tar.gz.age");
    assert!(sikre::er_sikret(&rot, 2025));
    assert!(kjerne::status(&rot, 2025).neste.is_none());

    // Den private nøkkelen skal ikke stå noe sted i regnskapsmappa eller i kopien.
    let mottakere = fs::read_to_string(rot.join("mottakere.txt")).unwrap();
    let kvittering = fs::read_to_string(rot.join("sikring/2025.json")).unwrap();
    assert!(mottakere.contains(&offentlig));
    assert!(!mottakere.contains(hemmelig) && !kvittering.contains(hemmelig));
    let bytes = fs::read(&kopi).unwrap();
    assert!(!String::from_utf8_lossy(&bytes).contains("Resultatregnskap"), "kopien skal være kryptert");

    assert!(sikre::sikre(&rot, 2025, &maal, "2026-06-03").unwrap_err().contains("skriver ikke over en sikret kopi"));
    assert_eq!(sikre::kontroller(&rot, &kopi).unwrap(), Vec::<String>::new());

    // Én bit endret i kopien: den skal ikke kunne leses.
    let mut skadet = bytes.clone();
    let midt = skadet.len() / 2;
    skadet[midt] ^= 1;
    let skadet_fil = maal.join("skadet.age");
    fs::write(&skadet_fil, skadet).unwrap();
    assert!(sikre::kontroller(&rot, &skadet_fil).is_err());

    // Feil nøkkel: kopien skal ikke kunne leses.
    std::env::set_var("EKORN_NOKKEL", t.path().join("annen.txt"));
    sikre::ny_nokkel(&t.path().join("annet-selskap-finnes-ikke").parent().unwrap().to_path_buf(), "2026-06-02").unwrap();
    assert!(sikre::kontroller(&rot, &kopi).is_err());
}

#[test]
fn kalenderfila_har_fire_frister_med_varsler_og_brettede_linjer() {
    let ics = kjerne::frister_ics(2027, "Blåbær & Sønn Holding AS, avd. 1", "20261218T120000Z");
    assert!(ics.starts_with("BEGIN:VCALENDAR\r\nVERSION:2.0\r\n") && ics.ends_with("END:VCALENDAR\r\n"));
    assert_eq!(ics.matches("BEGIN:VEVENT").count(), 5);
    assert_eq!(ics.matches("BEGIN:VALARM").count(), 15);
    assert!(ics.contains("DTSTART;VALUE=DATE:20270731\r\nDTEND;VALUE=DATE:20270801\r\nRRULE:FREQ=YEARLY"));
    assert!(ics.contains("Holding AS\\, avd. 1"), "komma skal være beskyttet");
    assert!(ics.split("\r\n").all(|l| l.len() <= 75), "linjer over 75 oktetter skal brettes");
    assert!(!ics.contains("python") && !ics.contains("/bokforing"));
}
