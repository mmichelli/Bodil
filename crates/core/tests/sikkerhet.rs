//! Det Ekorn gjør når lagringsstedet, regnskapsmappa eller maskinen ikke er til å stole på:
//! hvem kopiene krypteres til, nøkler andre kan lese, opplåste kopier, filer med
//! fødselsnummer og låser som er skrevet om. Alt i testens egne mapper.

use std::fs;
use std::path::{Path, PathBuf};

use ekorn_core::lager::{self, Oppsett, Plass, Slag};
use ekorn_core::mottakere::{self, Status};
use ekorn_core::{laas, privat, sikre};

const REGNSKAP: &str = include_str!("../../../tests/fixtures/regnskap/regnskap.2025.md");
const I_DAG: &str = "2026-06-02";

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

/// Et selskap med 2025 låst, og eierens nøkkel laget med `ekorn ny-nokkel`.
fn miljo() -> Miljo {
    let t = tempfile::tempdir().unwrap();
    let base = t.path().canonicalize().unwrap();
    let rot = base.join("selskap");
    skriv(&rot, "selskap.yaml", "selskap:\n  navn: \"Test Holding AS\"\n  org_nummer: \"123456785\"\n");
    skriv(&rot, "2025/bankeksport.csv", "dato\n");
    skriv(&rot, "2025/regnskap.md", REGNSKAP);
    laas::laas(&rot, 2025, I_DAG).unwrap();
    let oppsett = Oppsett { mappe: base.join("konfig"), nokkel: base.join("konfig/nokkel.txt") };
    sikre::ny_nokkel(&rot, &oppsett, I_DAG).unwrap();
    Miljo { _t: t, base, rot, oppsett }
}

fn med_mapper(m: &Miljo) -> (lager::Konfig, Vec<lager::Aapnet>) {
    for n in ["usb", "nas", "jotta"] {
        fs::create_dir_all(m.base.join(n)).unwrap();
        lager::legg_til(&m.rot, &m.oppsett, Plass { navn: n.into(), slag: Slag::Mappe { sti: m.base.join(n) }, land: "NO".into(), drift: String::new() }, None, I_DAG).unwrap();
    }
    let k = lager::Konfig::les(&m.oppsett).unwrap();
    let a = lager::aapne(&m.oppsett, &k);
    (k, a)
}

fn ny_offentlig() -> String {
    age::x25519::Identity::generate().to_public().to_string()
}

fn chmod(sti: &Path, modus: u32) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(sti, fs::Permissions::from_mode(modus)).unwrap();
    }
    #[cfg(not(unix))]
    let _ = (sti, modus);
}

#[cfg(unix)]
fn modus(sti: &Path) -> u32 {
    use std::os::unix::fs::PermissionsExt;
    fs::metadata(sti).unwrap().permissions().mode() & 0o777
}

// ---------------------------------------------------------------------------------------
// 1. Hvem kopiene krypteres til.

#[test]
fn en_noekkel_lagt_til_i_mottakere_txt_faar_ingen_kopier_foer_eieren_har_godkjent_den() {
    let m = miljo();
    let (konfig, lagre) = med_mapper(&m);
    assert!(matches!(mottakere::status(&m.rot, &m.oppsett), Status::Godkjent(_)));
    // Noen med skrivetilgang til regnskapsmappa legger til sin egen nøkkel.
    let angriper = ny_offentlig();
    let mut f = fs::OpenOptions::new().append(true).open(m.rot.join("mottakere.txt")).unwrap();
    std::io::Write::write_all(&mut f, format!("{angriper}  # eier\n").as_bytes()).unwrap();

    let Status::IkkeGodkjent { nye, .. } = mottakere::status(&m.rot, &m.oppsett) else { panic!("lista skal ikke være godkjent") };
    assert_eq!(nye, vec![angriper.clone()]);
    let feil = lager::sikre_med(&m.rot, &m.oppsett, &konfig, &lagre, 2025, I_DAG).unwrap_err();
    assert!(feil.contains("Ekorn krypterer ikke kopiene før du har godkjent") && feil.contains(&angriper) && feil.contains("ekorn lager mottakere godkjenn"), "{feil}");
    assert!(!m.base.join("usb/ekorn/123456785/2025.tar.gz.age").exists());
    let feil = sikre::sikre(&m.rot, &m.oppsett, 2025, &m.base.join("kopi"), I_DAG).unwrap_err();
    assert!(feil.contains("godkjent"), "{feil}");
    // Å legge til regnskapsføreren godkjenner ikke nøkkelen som står der fra før.
    assert!(lager::regnskapsforer(&m.rot, &m.oppsett, &ny_offentlig(), false, I_DAG).unwrap_err().contains("godkjent"));
    // Sammendraget sier hvem som kan lese, ikke «bare du».
    assert!(mottakere::hvem_kan_lese(&m.rot, &m.oppsett).contains("Du har ikke godkjent hvem som kan lese dem"));
    // Lista vises med hver nøkkel, og den nye er merket.
    let linjer = mottakere::beskriv(&m.rot, &m.oppsett);
    assert!(linjer.iter().any(|l| l.starts_with(&angriper) && l.contains("NY: ikke godkjent før")), "{linjer:?}");
    assert!(linjer.iter().any(|l| l.contains("(din nøkkel)")), "{linjer:?}");
    let side = ekorn_core::vindu::lager::side(&m.rot, &m.oppsett, ekorn_core::i_dag());
    assert!(side.mottakere.as_ref().is_some_and(|s| s.nokler.iter().any(|n| n.starts_with(&angriper))), "{:?}", side.mottakere);

    // Byttes lista ut mens eieren ser på den, godkjennes ingenting.
    let (sett, vist) = (mottakere::avtrykk(&m.rot), fs::read(m.rot.join("mottakere.txt")).unwrap());
    let mut byttet = vist.clone();
    byttet.extend(format!("{}  # regnskapsfører\n", ny_offentlig()).bytes());
    fs::write(m.rot.join("mottakere.txt"), &byttet).unwrap();
    assert!(mottakere::godkjenn(&m.rot, &m.oppsett, &sett).unwrap_err().contains("endret etter at du så den"));
    assert!(matches!(mottakere::status(&m.rot, &m.oppsett), Status::IkkeGodkjent { .. }));
    fs::write(m.rot.join("mottakere.txt"), &vist).unwrap();

    // Eieren ser lista og godkjenner den: da krypteres det til den.
    mottakere::godkjenn(&m.rot, &m.oppsett, &mottakere::avtrykk(&m.rot)).unwrap();
    assert!(lager::sikre_med(&m.rot, &m.oppsett, &konfig, &lagre, 2025, I_DAG).is_ok());
    assert!(ekorn_core::vindu::lager::side(&m.rot, &m.oppsett, ekorn_core::i_dag()).mottakere.is_none());
}

#[test]
fn en_eldre_godkjent_liste_eller_en_fra_et_annet_selskap_godtas_ikke() {
    let m = miljo();
    let rf = ny_offentlig();
    lager::regnskapsforer(&m.rot, &m.oppsett, &rf, false, I_DAG).unwrap();
    let (gammel, gammel_sig) = (fs::read(m.rot.join("mottakere.txt")).unwrap(), fs::read(m.rot.join("mottakere.txt.sig")).unwrap());
    lager::regnskapsforer(&m.rot, &m.oppsett, &rf, true, I_DAG).unwrap();
    assert!(mottakere::godkjente(&m.rot, &m.oppsett).unwrap().iter().all(|n| *n != rf));
    // Den gamle lista med regnskapsføreren, og signaturen den hadde, legges tilbake.
    fs::write(m.rot.join("mottakere.txt"), &gammel).unwrap();
    fs::write(m.rot.join("mottakere.txt.sig"), &gammel_sig).unwrap();
    let Status::IkkeGodkjent { grunn, .. } = mottakere::status(&m.rot, &m.oppsett) else { panic!("en eldre liste skal ikke godtas") };
    assert!(grunn.contains("eldre utgave"), "{grunn}");

    // Den samme eieren har et annet selskap. Lista derfra gjelder ikke her.
    let annet = m.base.join("annet");
    skriv(&annet, "selskap.yaml", "selskap:\n  navn: \"Annet AS\"\n  org_nummer: \"987654325\"\n");
    mottakere::legg_til(&annet, &m.oppsett, &ny_offentlig(), "regnskapsfører").unwrap();
    fs::copy(annet.join("mottakere.txt"), m.rot.join("mottakere.txt")).unwrap();
    fs::copy(annet.join("mottakere.txt.sig"), m.rot.join("mottakere.txt.sig")).unwrap();
    assert!(matches!(mottakere::status(&m.rot, &m.oppsett), Status::IkkeGodkjent { .. }));
}

#[test]
fn sammendraget_sier_hvem_som_kan_lese() {
    let m = miljo();
    assert_eq!(mottakere::hvem_kan_lese(&m.rot, &m.oppsett), "Ingen kan lese dem uten nøkkelen din.");
    let rf = ny_offentlig();
    lager::regnskapsforer(&m.rot, &m.oppsett, &rf, false, I_DAG).unwrap();
    assert_eq!(mottakere::hvem_kan_lese(&m.rot, &m.oppsett), format!("De kan leses med nøkkelen din og med: regnskapsfører, {I_DAG} ({}).", mottakere::kort(&rf)));
}

#[test]
fn en_mappe_fra_foer_signaturen_maa_godkjennes_av_eieren() {
    let m = miljo();
    // Som en mappe fra 1.5.0: mottakere.txt uten signatur.
    fs::remove_file(m.rot.join("mottakere.txt.sig")).unwrap();
    let Status::IkkeGodkjent { grunn, nye, .. } = mottakere::status(&m.rot, &m.oppsett) else { panic!() };
    assert!(grunn.contains("ikke godkjent lista ennå") && nye.is_empty(), "{grunn} {nye:?}");
    mottakere::godkjenn(&m.rot, &m.oppsett, &mottakere::avtrykk(&m.rot)).unwrap();
    assert!(matches!(mottakere::status(&m.rot, &m.oppsett), Status::Godkjent(_)));
}

// ---------------------------------------------------------------------------------------
// 3. Opplåste kopier.

#[cfg(unix)]
#[test]
fn den_midlertidige_mappa_er_bare_eierens() {
    let tmp = privat::midlertidig().unwrap();
    assert_eq!(modus(tmp.path()), 0o700);
    let sti = tmp.path().to_path_buf();
    drop(tmp);
    assert!(!sti.exists());
}

// ---------------------------------------------------------------------------------------
// 4. Filer med fødselsnummer.

#[cfg(unix)]
#[test]
fn private_filer_skrives_bare_lesbare_for_eieren_ogsaa_naar_de_fantes_fra_foer() {
    let t = tempfile::tempdir().unwrap();
    let f = t.path().join("config.yaml");
    fs::write(&f, "gammel").unwrap();
    chmod(&f, 0o644);
    privat::skriv(&f, b"fodselsnummer: 01010112345", false).unwrap();
    assert_eq!(modus(&f), 0o600);
    let g = t.path().join("selskap.yaml");
    privat::skriv(&g, b"x", false).unwrap();
    assert_eq!(modus(&g), 0o600);
    let ny = t.path().join("hentet");
    privat::ny_mappe(&ny).unwrap();
    assert_eq!(modus(&ny), 0o700);
    assert!(privat::ny_mappe(&ny).unwrap_err().contains("finnes fra før"));
}

// ---------------------------------------------------------------------------------------
// 6. Nøkler andre kan lese.

#[cfg(unix)]
#[test]
fn en_noekkel_andre_kan_lese_brukes_ikke() {
    let m = miljo();
    sikre::sikre(&m.rot, &m.oppsett, 2025, &m.base.join("kopi"), I_DAG).unwrap();
    let kopi = m.base.join("kopi/2025.tar.gz.age");
    chmod(&m.oppsett.nokkel, 0o644);
    let feil = sikre::kontroller(&m.rot, &m.oppsett, &kopi).unwrap_err();
    assert!(feil.contains("kan leses av andre enn deg") && feil.contains(&format!("chmod 600 {}", m.oppsett.nokkel.display())), "{feil}");
    chmod(&m.oppsett.nokkel, 0o600);
    let signering = m.oppsett.mappe.join("lager-signering.txt");
    chmod(&signering, 0o640);
    let (konfig, lagre) = med_mapper(&m);
    let feil = lager::sikre_med(&m.rot, &m.oppsett, &konfig, &lagre, 2025, I_DAG).unwrap_err();
    assert!(feil.contains("lager-signering.txt kan leses av andre enn deg"), "{feil}");
    chmod(&signering, 0o600);
    // Maskinporten-nøkkelen.
    let mp = m.base.join("mp");
    ekorn_core::sending::oppsett::lagre_klient(&mp, "klient", "kid").unwrap();
    fs::write(mp.join("maskinporten_privat.pem"), "nøkkel").unwrap();
    chmod(&mp.join("maskinporten_privat.pem"), 0o644);
    assert!(ekorn_core::sending::oppsett::les(&mp).unwrap_err().contains("chmod 600"));
}

// ---------------------------------------------------------------------------------------
// 8. Nøkkelringen.

#[test]
fn en_noekkel_fra_noekkelringen_maa_hoere_til_regnskapet_ut_fra_den_hemmelige_delen() {
    use age::secrecy::ExposeSecret;
    let m = miljo();
    let ekte = fs::read_to_string(&m.oppsett.nokkel).unwrap();
    let eier = mottakere::eier(&m.oppsett).unwrap();
    fs::remove_file(&m.oppsett.nokkel).unwrap();
    // En annen nøkkel med eierens offentlige nøkkel i kommentaren.
    let falsk = format!("# public key: {eier}\n{}\n", age::x25519::Identity::generate().to_string().expose_secret());
    let feil = ekorn_core::vindu::lager::legg_tilbake_noekkel(&m.rot, &m.oppsett, &falsk).unwrap_err();
    assert!(feil.contains("hører ikke til"), "{feil}");
    assert!(!m.oppsett.nokkel.exists());
    ekorn_core::vindu::lager::legg_tilbake_noekkel(&m.rot, &m.oppsett, &ekte).unwrap();
    assert_eq!(fs::read_to_string(&m.oppsett.nokkel).unwrap(), ekte);
}

// ---------------------------------------------------------------------------------------
// 9. Låsene.

fn git(rot: &Path, args: &[&str]) -> bool {
    std::process::Command::new("git").arg("-C").arg(rot).args(args).env("HOME", rot).env("GIT_AUTHOR_NAME", "t").env("GIT_AUTHOR_EMAIL", "t@t").env("GIT_COMMITTER_NAME", "t").env("GIT_COMMITTER_EMAIL", "t@t").output().is_ok_and(|o| o.status.success())
}

#[test]
fn et_aar_med_innsendt_tagg_men_uten_laas_er_et_funn() {
    let m = miljo();
    if !git(&m.rot, &["init", "-q"]) {
        return;
    }
    assert!(git(&m.rot, &["add", "-A"]) && git(&m.rot, &["commit", "-qm", "2025"]) && git(&m.rot, &["tag", "innsendt/2025"]));
    fs::remove_file(m.rot.join("2025/laast.json")).unwrap();
    let (funn, _) = laas::kontroller(&m.rot, false);
    assert!(funn.iter().any(|f| f.contains("2025 har git-taggen innsendt/2025, men låsen 2025/laast.json mangler")), "{funn:?}");
}

#[test]
fn en_pycache_mappe_i_et_aar_er_et_funn_og_stopper_laasingen() {
    let m = miljo();
    skriv(&m.rot, "2025/__pycache__/skjult.pyc", "ikke i låsen");
    let (funn, _) = laas::kontroller(&m.rot, false);
    assert!(funn.iter().any(|f| f.contains("2025/__pycache__ er en mappe låsen ikke dekker")), "{funn:?}");
    // Et år som ikke er låst ennå, låses ikke med en slik mappe.
    let annen = tempfile::tempdir().unwrap();
    skriv(annen.path(), "2025/bankeksport.csv", "dato\n");
    skriv(annen.path(), "2025/regnskap.md", REGNSKAP);
    skriv(annen.path(), "2025/bilag/__pycache__/x.pyc", "x");
    let feil = laas::laas(annen.path(), 2025, I_DAG).unwrap_err();
    assert!(feil.contains("bilag/__pycache__") && feil.contains("2025 er ikke låst"), "{feil}");
    assert!(!annen.path().join("2025/laast.json").exists());
}

#[test]
fn en_signert_laas_som_er_skrevet_om_oppdages() {
    let m = miljo();
    let sjekk = || laas::kontroller_med(&m.rot, false, Some(&m.oppsett));
    let (funn, merknader) = sjekk();
    assert!(funn.is_empty() && merknader.iter().any(|x| x.contains("2025/laast.json er ikke signert") && x.contains("før Ekorn 1.6.0")), "{funn:?} {merknader:?}");
    assert_eq!(laas::signert(&m.rot, 2025, &m.oppsett), None);
    laas::signer(&m.rot, 2025, &m.oppsett).unwrap();
    assert!(laas::signer(&m.rot, 2025, &m.oppsett).is_err(), "en signatur skrives aldri på nytt");
    assert_eq!(laas::signert(&m.rot, 2025, &m.oppsett), Some(Some(true)));
    let (funn, merknader) = sjekk();
    assert!(funn.is_empty() && !merknader.iter().any(|x| x.contains("signert")), "{funn:?} {merknader:?}");
    // Den som kan skrive i mappa, endrer regnskapet og skriver låsen om så sjekksummene stemmer.
    fs::write(m.rot.join("2025/regnskap.md"), REGNSKAP.replace("67 413", "67 400")).unwrap();
    let laasfil = m.rot.join("2025/laast.json");
    let mut l: serde_json::Value = serde_json::from_str(&fs::read_to_string(&laasfil).unwrap()).unwrap();
    l["filer"]["regnskap.md"]["sha256"] = serde_json::json!(laas::sha256(&m.rot.join("2025/regnskap.md")).unwrap());
    fs::write(&laasfil, serde_json::to_string_pretty(&l).unwrap()).unwrap();
    assert_eq!(laas::signert(&m.rot, 2025, &m.oppsett), Some(Some(false)));
    // Uten signeringsnøkkelen kan det ikke sjekkes.
    let uten = Oppsett { mappe: m.base.join("tom"), nokkel: m.oppsett.nokkel.clone() };
    assert_eq!(laas::signert(&m.rot, 2025, &uten), Some(None));
    // Signaturen er med i kopien, og ikke en fil «lagt til etter låsing».
    assert!(laas::kontroller(&m.rot, false).0.iter().all(|f| !f.contains("laast.json.sig")));
}
