//! Oppbevaringen: lagre, sikring, årskontroll, fortegnelse og regnskapsfører
//! (docs/lager-plan.md, tla/Lager.tla). Bare mapper i en midlertidig mappe og en falsk
//! S3-tjener i testen: ingenting går ut på nettet.

use std::collections::HashMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use chrono::NaiveDate;
use ekorn_core::lager::s3::{self, Http, Nokler, Svar};
use ekorn_core::lager::{self, invitasjon, Hemmelig, Konfig, Kontroll, Oppsett, Plass, Slag, Tilstand};
use ekorn_core::laas;

const REGNSKAP: &str = include_str!("../../../tests/fixtures/regnskap/regnskap.2025.md");
const I_DAG: &str = "2026-06-02";
const S3_HEMMELIG: &str = "hemmeligS3nokkel+/abcdefghijklmnopqrstuvwxyz0123";

struct Miljo {
    _t: tempfile::TempDir,
    rot: PathBuf,
    oppsett: Oppsett,
    base: PathBuf,
    eier_hemmelig: String,
}

fn skriv(rot: &Path, sti: &str, innhold: &str) {
    let f = rot.join(sti);
    fs::create_dir_all(f.parent().unwrap()).unwrap();
    fs::write(&f, innhold).unwrap();
}

fn laast_aar(rot: &Path, aar: i32) {
    skriv(rot, &format!("{aar}/bankeksport.csv"), "dato,beskrivelse,belop\n");
    skriv(rot, &format!("{aar}/regnskap.md"), REGNSKAP);
    skriv(rot, &format!("{aar}/bilag/faktura.pdf"), "pdf");
    laas::laas(rot, aar, I_DAG).unwrap();
}

/// Et selskap med 2025 låst, eierens nøkkel i konfigurasjonsmappa, og ingen lagre.
fn miljo() -> Miljo {
    use age::secrecy::ExposeSecret;
    let t = tempfile::tempdir().unwrap();
    let base = t.path().canonicalize().unwrap();
    let rot = base.join("selskap");
    skriv(&rot, "selskap.yaml", "selskap:\n  navn: \"Test Holding AS\"\n  org_nummer: \"123456785\"\n  forretningsadresse: \"Gata 1, 0001 Oslo\"\n");
    laast_aar(&rot, 2025);
    let konfig = base.join("konfig");
    fs::create_dir_all(&konfig).unwrap();
    let id = age::x25519::Identity::generate();
    let eier_hemmelig = id.to_string().expose_secret().to_string();
    // Nøkkelfila er bare eierens, som `ekorn ny-nokkel` lager den.
    ekorn_core::privat::skriv(&konfig.join("nokkel.txt"), format!("# public key: {}\n{eier_hemmelig}\n", id.to_public()).as_bytes(), true).unwrap();
    fs::write(rot.join("mottakere.txt"), format!("{}  # eier\n", id.to_public())).unwrap();
    let oppsett = Oppsett { mappe: konfig.clone(), nokkel: konfig.join("nokkel.txt") };
    // Eieren har godkjent lista.
    ekorn_core::mottakere::godkjenn(&rot, &oppsett, &ekorn_core::mottakere::avtrykk(&rot)).unwrap();
    Miljo { _t: t, rot, oppsett, base, eier_hemmelig }
}

fn mappe(m: &Miljo, navn: &str) -> Plass {
    let sti = m.base.join(navn);
    fs::create_dir_all(&sti).unwrap();
    Plass { navn: navn.into(), slag: Slag::Mappe { sti }, land: "NO".into(), drift: String::new() }
}

fn med_mapper(m: &Miljo, navn: &[&str]) -> Konfig {
    for n in navn {
        lager::legg_til(&m.rot, &m.oppsett, mappe(m, n), None, I_DAG).unwrap();
    }
    Konfig::les(&m.oppsett).unwrap()
}

fn kopi(m: &Miljo, lager: &str, aar: i32) -> PathBuf {
    m.base.join(lager).join("ekorn/123456785").join(format!("{aar}.tar.gz.age"))
}

fn dag(s: &str) -> NaiveDate {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
}

fn tilstand(m: &Miljo, aar: i32, i_dag: &str) -> Tilstand {
    let konfig = Konfig::les(&m.oppsett).unwrap();
    lager::tilstand(lager::les_liste(&m.rot, &m.oppsett).as_ref(), &Kontroll::les(&m.rot), &konfig, aar, dag(i_dag))
}

fn sikre(m: &Miljo, aar: i32) -> Vec<String> {
    lager::sikre(&m.rot, &m.oppsett, aar, I_DAG).unwrap()
}

#[test]
fn ekorns_eget_lagringssted_teller_som_to_og_holder_ikke_alene() {
    let m = miljo();
    let mut k = med_mapper(&m, &["ekorn"]);
    // Ett vanlig sted er ikke nok.
    assert!(lager::minst_tekst(&m.oppsett).is_some());
    assert_eq!(k.teller(), 1);
    k.standard = Some("ekorn".into());
    k.lagre(&m.oppsett).unwrap();
    let k = Konfig::les(&m.oppsett).unwrap();
    assert_eq!((k.standard.as_deref(), k.teller()), (Some("ekorn"), 2));
    // Ekorn sier hva som mangler: ett sted som ikke hviler på Ekorn.
    assert!(lager::minst_tekst(&m.oppsett).unwrap().contains("ikke hviler på Ekorn"));
    let ut = sikre(&m, 2025);
    assert!(ut.iter().any(|l| l.contains("ikke hviler på Ekorn")) && !ut.iter().any(|l| l.contains("av minst")), "{ut:?}");
    // Én kopi er sett: året er ikke sikret, selv om stedet tar sin egen sikkerhetskopi.
    assert_eq!(tilstand(&m, 2025, I_DAG), Tilstand::ForFaaKopier(1));
    assert!(!lager::er_sikret(&m.rot, &m.oppsett, 2025, dag(I_DAG)));
    assert!(lager::statuslinje(&m.rot, &m.oppsett, dag(I_DAG)).unwrap().contains("ikke hviler på Ekorn"));
    assert_eq!(lager::steg(&m.rot, &m.oppsett, dag(I_DAG)), lager::Steg::VelgUavhengig);
    // Med ett sted til er det nok, og årskontrollen legger kopien der.
    med_mapper(&m, &["usb"]);
    assert_eq!(Konfig::les(&m.oppsett).unwrap().teller(), 3);
    assert!(lager::minst_tekst(&m.oppsett).is_none());
    lager::kontroller(&m.rot, &m.oppsett, I_DAG).unwrap();
    assert_eq!(tilstand(&m, 2025, I_DAG), Tilstand::Sikret(2));
    assert!(lager::er_sikret(&m.rot, &m.oppsett, 2025, dag(I_DAG)));
    assert_eq!(lager::steg(&m.rot, &m.oppsett, dag(I_DAG)), lager::Steg::Ferdig);
    lager::fjern(&m.rot, &m.oppsett, "usb", I_DAG).unwrap();
    // Fjernes stedet, gjelder kravet om tre igjen, og et nytt sted med samme navn arver ikke vekten.
    lager::fjern(&m.rot, &m.oppsett, "ekorn", I_DAG).unwrap();
    med_mapper(&m, &["ekorn"]);
    assert_eq!(Konfig::les(&m.oppsett).unwrap().teller(), 1);
}

/// To plasser på den samme tjeneren er ett sted: forsvinner den, er begge borte.
#[test]
fn en_plass_til_paa_ekorns_tjener_er_ikke_uavhengig() {
    let s3 = |navn: &str, endpoint: &str| Plass { navn: navn.into(), slag: Slag::S3 { endpoint: endpoint.into(), bucket: navn.into(), region: "garage".into(), nokkel_id: "id".into() }, land: "NO".into(), drift: String::new() };
    let mut k = Konfig { plasser: vec![s3("ekorn", "https://s3.example.no"), s3("til", "https://S3.example.no/")], original_land: "NO".into(), standard: Some("ekorn".into()) };
    assert_eq!(k.teller(), 2);
    k.plasser.push(s3("venn", "https://s3.example.org"));
    assert_eq!(k.teller(), 3);
    // Uten Ekorns eget sted teller hver plass som ett, som før.
    k.standard = None;
    assert_eq!(k.teller(), 3);
}

#[test]
fn tre_lagre_gir_et_sikret_aar_og_neste_aarskontroll() {
    let m = miljo();
    med_mapper(&m, &["usb", "nas", "jotta"]);
    let ut = sikre(&m, 2025);
    assert!(ut.iter().any(|l| l.contains("2025: sikret, 3 hele kopier")), "{ut:?}");
    for l in ["usb", "nas", "jotta"] {
        assert!(kopi(&m, l, 2025).exists());
        assert!(m.base.join(l).join("ekorn/123456785/lager.json.sig").exists());
    }
    assert_eq!(tilstand(&m, 2025, I_DAG), Tilstand::Sikret(3));
    let linje = lager::statuslinje(&m.rot, &m.oppsett, dag(I_DAG)).unwrap();
    assert_eq!(linje, "Lagring: 3 lagringssteder. Neste årskontroll innen 02.06.2027.");
    assert!(lager::er_sikret(&m.rot, &m.oppsett, 2025, dag(I_DAG)));
}

#[test]
fn to_lagre_virker_men_gir_tydelig_advarsel() {
    let m = miljo();
    let ut = lager::legg_til(&m.rot, &m.oppsett, mappe(&m, "usb"), None, I_DAG).unwrap();
    assert!(ut.iter().any(|l| l.contains("1 av minst 3 lagringssteder")), "{ut:?}");
    med_mapper(&m, &["nas"]);
    let ut = sikre(&m, 2025);
    assert!(ut.iter().any(|l| l.contains("Bare 2 av minst 3 lagringssteder")), "{ut:?}");
    let linje = lager::statuslinje(&m.rot, &m.oppsett, dag(I_DAG)).unwrap();
    assert!(linje.starts_with("Lagring: bare 2 av minst 3 lagringssteder"), "{linje}");
    let o = lager::oversikt(&m.rot, &m.oppsett, dag(I_DAG));
    assert!(o.advarsler.iter().any(|a| a.contains("og da er året tapt")), "{:?}", o.advarsler);
}

#[test]
fn ingen_lagre_og_et_laast_aar_gir_statuslinje() {
    let m = miljo();
    let linje = lager::statuslinje(&m.rot, &m.oppsett, dag(I_DAG)).unwrap();
    assert!(linje.contains("ingen lagringssteder er satt opp"), "{linje}");
    assert!(lager::sikre(&m.rot, &m.oppsett, 2025, I_DAG).unwrap_err().contains("Ingen lagringssteder er satt opp"));
}

#[test]
fn en_endret_kopi_oppdages_og_erstattes() {
    let m = miljo();
    med_mapper(&m, &["usb", "nas", "jotta"]);
    sikre(&m, 2025);
    let god = fs::read(kopi(&m, "nas", 2025)).unwrap();
    let mut endret = god.clone();
    let midt = endret.len() / 2;
    endret[midt] ^= 1;
    fs::write(kopi(&m, "usb", 2025), &endret).unwrap();
    let r = lager::kontroller(&m.rot, &m.oppsett, "2026-12-01").unwrap();
    assert!(r.funn.iter().any(|f| f == "Kopien av 2025 i usb var endret. Den er erstattet med en hel kopi."), "{:?}", r.funn);
    assert_eq!(fs::read(kopi(&m, "usb", 2025)).unwrap(), god);
    assert_eq!(tilstand(&m, 2025, "2026-12-01"), Tilstand::Sikret(3));
    // Neste kontroll finner ingenting.
    let r = lager::kontroller(&m.rot, &m.oppsett, "2026-12-02").unwrap();
    assert!(r.funn.is_empty(), "{:?}", r.funn);
}

#[test]
fn en_manglende_kopi_kopieres_paa_nytt() {
    let m = miljo();
    med_mapper(&m, &["usb", "nas", "jotta"]);
    sikre(&m, 2025);
    fs::remove_file(kopi(&m, "jotta", 2025)).unwrap();
    let r = lager::kontroller(&m.rot, &m.oppsett, "2026-12-01").unwrap();
    assert!(r.funn.iter().any(|f| f == "Kopien av 2025 i jotta manglet. Den er erstattet med en hel kopi."), "{:?}", r.funn);
    assert!(kopi(&m, "jotta", 2025).exists());
}

#[test]
fn et_nytt_lager_faar_kopiene_ved_aarskontrollen() {
    let m = miljo();
    med_mapper(&m, &["usb", "nas"]);
    sikre(&m, 2025);
    let ut = lager::legg_til(&m.rot, &m.oppsett, mappe(&m, "venn"), None, I_DAG).unwrap();
    assert!(ut.iter().any(|l| l.contains("neste årskontroll")), "{ut:?}");
    lager::kontroller(&m.rot, &m.oppsett, "2026-12-01").unwrap();
    assert!(kopi(&m, "venn", 2025).exists());
    assert_eq!(tilstand(&m, 2025, "2026-12-01"), Tilstand::Sikret(3));
}

#[test]
fn uten_hel_kopi_lages_en_ny_fra_originalen_og_uten_original_er_aaret_tapt() {
    let m = miljo();
    med_mapper(&m, &["usb", "nas", "jotta"]);
    sikre(&m, 2025);
    for l in ["usb", "nas", "jotta"] {
        fs::remove_file(kopi(&m, l, 2025)).unwrap();
    }
    let r = lager::kontroller(&m.rot, &m.oppsett, "2026-12-01").unwrap();
    assert!(r.funn.iter().any(|f| f.contains("laget en ny kopi fra originalen")), "{:?}", r.funn);
    assert_eq!(tilstand(&m, 2025, "2026-12-01"), Tilstand::Sikret(3));

    for l in ["usb", "nas", "jotta"] {
        fs::remove_file(kopi(&m, l, 2025)).unwrap();
    }
    skriv(&m.rot, "2025/regnskap.md", "endret");
    let r = lager::kontroller(&m.rot, &m.oppsett, "2026-12-02").unwrap();
    assert!(r.funn.iter().any(|f| f.contains("Året kan være tapt")), "{:?}", r.funn);
    assert_eq!(tilstand(&m, 2025, "2026-12-02"), Tilstand::Tapt);
}

/// SikretErSant: «sikret» bare når to hele kopier ble sett ved siste kontroll, og ingen av
/// dem har sviktet siden.
#[test]
fn sikret_vises_ikke_etter_svikt_foer_neste_kontroll() {
    let m = miljo();
    med_mapper(&m, &["usb", "nas", "jotta"]);
    laast_aar(&m.rot, 2027);
    sikre(&m, 2025);
    // To av lagrene blir borte. Sikringen av 2026 merker det.
    let usb = m.base.join("usb");
    let nas = m.base.join("nas");
    fs::rename(&usb, m.base.join("usb-borte")).unwrap();
    fs::rename(&nas, m.base.join("nas-borte")).unwrap();
    let ut = lager::sikre(&m.rot, &m.oppsett, 2027, I_DAG).unwrap();
    assert!(ut.iter().any(|l| l.starts_with("usb: fikk ikke lagt kopien der")), "{ut:?}");
    assert_eq!(tilstand(&m, 2025, I_DAG), Tilstand::ForFaaKopier(1));
    assert_eq!(tilstand(&m, 2027, I_DAG), Tilstand::ForFaaKopier(1));
    let tekst = lager::tilstandstekst(2025, &tilstand(&m, 2025, I_DAG));
    assert!(tekst.contains("ikke sikret"), "{tekst}");
    assert!(lager::oversikt(&m.rot, &m.oppsett, dag(I_DAG)).advarsler.iter().any(|a| a.starts_with("usb sviktet")));
    assert!(lager::statuslinje(&m.rot, &m.oppsett, dag(I_DAG)).unwrap().contains("2 år er ikke sikret"));
    // Lagrene kommer tilbake, og kontrollen kopierer det som mangler.
    fs::rename(m.base.join("usb-borte"), &usb).unwrap();
    fs::rename(m.base.join("nas-borte"), &nas).unwrap();
    lager::kontroller(&m.rot, &m.oppsett, "2026-07-01").unwrap();
    assert_eq!(tilstand(&m, 2025, "2026-07-01"), Tilstand::Sikret(3));
    assert_eq!(tilstand(&m, 2027, "2026-07-01"), Tilstand::Sikret(3));
}

#[test]
fn ingenting_slettes_foer_fristen() {
    let m = miljo();
    med_mapper(&m, &["usb", "nas", "jotta"]);
    sikre(&m, 2025);
    assert!(!lager::kan_slettes(2025, dag("2030-12-31")));
    assert!(lager::kan_slettes(2025, dag("2031-01-01")));
    let feil = lager::rydd(&m.rot, &m.oppsett, 2025, "2030-12-31").unwrap_err();
    assert!(feil.contains("skal oppbevares til 31.12.2030") && feil.contains("Ingenting er slettet"), "{feil}");
    assert!(kopi(&m, "usb", 2025).exists());
    // Årskontrollen sletter heller ikke en fil den ikke kjenner.
    let fremmed = m.base.join("usb/ekorn/123456785/2019.tar.gz.age");
    fs::write(&fremmed, "gammel").unwrap();
    lager::kontroller(&m.rot, &m.oppsett, "2030-12-31").unwrap();
    assert!(fremmed.exists() && kopi(&m, "usb", 2025).exists());
    // Etter fristen: kontrollen sier at året kan slettes, og rydd sletter.
    let r = lager::kontroller(&m.rot, &m.oppsett, "2031-01-02").unwrap();
    assert!(r.linjer.iter().any(|l| l.contains("oppbevaringstiden gikk ut 31.12.2030")), "{:?}", r.linjer);
    assert!(kopi(&m, "usb", 2025).exists());
    lager::rydd(&m.rot, &m.oppsett, 2025, "2031-01-02").unwrap();
    assert!(!kopi(&m, "usb", 2025).exists());
}

#[test]
fn fjern_sletter_ikke_kopiene() {
    let m = miljo();
    med_mapper(&m, &["usb", "nas", "jotta"]);
    sikre(&m, 2025);
    let ut = lager::fjern(&m.rot, &m.oppsett, "usb", I_DAG).unwrap();
    assert!(ut[0].contains("er ikke slettet"), "{ut:?}");
    assert!(kopi(&m, "usb", 2025).exists());
    assert_eq!(tilstand(&m, 2025, I_DAG), Tilstand::Sikret(2));
    assert!(lager::fjern(&m.rot, &m.oppsett, "finnes-ikke", I_DAG).unwrap_err().contains("Ingenting er endret"));
}

fn aapne_med_age(kryptert: &[u8], hemmelig: &str) -> Result<Vec<u8>, String> {
    let id: age::x25519::Identity = hemmelig.parse().unwrap();
    let dec = age::Decryptor::new(kryptert).map_err(|e| e.to_string())?;
    let mut r = dec.decrypt(std::iter::once(&id as &dyn age::Identity)).map_err(|e| e.to_string())?;
    let mut ut = Vec::new();
    r.read_to_end(&mut ut).map_err(|e| e.to_string())?;
    Ok(ut)
}

fn filer_i_tar(data: &[u8]) -> HashMap<String, Vec<u8>> {
    let mut a = tar::Archive::new(flate2::read::GzDecoder::new(data));
    a.entries().unwrap().map(|e| {
        let mut e = e.unwrap();
        let mut b = Vec::new();
        e.read_to_end(&mut b).unwrap();
        (e.path().unwrap().to_string_lossy().into_owned(), b)
    }).collect()
}

#[test]
fn regnskapsfoereren_kan_lese_nye_kopier_men_ikke_endre_lista_uten_at_det_oppdages() {
    use age::secrecy::ExposeSecret;
    let m = miljo();
    med_mapper(&m, &["usb", "nas", "jotta"]);
    let rf = age::x25519::Identity::generate();
    let rf_hemmelig = rf.to_string().expose_secret().to_string();
    let rf_offentlig = rf.to_public().to_string();
    sikre(&m, 2025);
    // Det gamle året kan regnskapsføreren ikke lese.
    assert!(aapne_med_age(&fs::read(kopi(&m, "usb", 2025)).unwrap(), &rf_hemmelig).is_err());

    let ut = lager::regnskapsforer(&m.rot, &m.oppsett, &rf_offentlig, false, I_DAG).unwrap();
    assert!(ut.iter().any(|l| l.contains("--eldre")), "{ut:?}");
    assert!(lager::regnskapsforer(&m.rot, &m.oppsett, "ikke-en-nokkel", false, I_DAG).unwrap_err().contains("age1"));
    laast_aar(&m.rot, 2027);
    sikre(&m, 2027);
    let tar = aapne_med_age(&fs::read(kopi(&m, "nas", 2027)).unwrap(), &rf_hemmelig).unwrap();
    assert!(filer_i_tar(&tar).contains_key("2027/regnskap.md"));
    // Eldre år på forespørsel.
    let ut = lager::krypter_paa_nytt(&m.rot, &m.oppsett, I_DAG).unwrap();
    assert!(ut.iter().any(|l| l.starts_with("2025: kryptert på nytt til 2 nøkler")), "{ut:?}");
    assert!(aapne_med_age(&fs::read(kopi(&m, "usb", 2025)).unwrap(), &rf_hemmelig).is_ok());
    assert_eq!(tilstand(&m, 2025, I_DAG), Tilstand::Sikret(3));

    // Regnskapsføreren endrer lista og signerer med sin egen nøkkel.
    let fil = m.rot.join("sikring/lager.json");
    let mut liste: serde_json::Value = serde_json::from_str(&fs::read_to_string(&fil).unwrap()).unwrap();
    liste["aar"][0]["sha256"] = serde_json::json!("0".repeat(64));
    let ny = serde_json::to_string_pretty(&liste).unwrap();
    use ed25519_dalek::Signer;
    let annen = ed25519_dalek::SigningKey::generate(&mut rand::rngs::OsRng);
    let sig: String = annen.sign(ny.as_bytes()).to_bytes().iter().map(|b| format!("{b:02x}")).collect();
    fs::write(&fil, &ny).unwrap();
    fs::write(m.rot.join("sikring/lager.json.sig"), sig).unwrap();
    let o = lager::oversikt(&m.rot, &m.oppsett, dag(I_DAG));
    assert!(o.advarsler.iter().any(|a| a.contains("er ikke signert med din nøkkel")), "{:?}", o.advarsler);
    assert_eq!(tilstand(&m, 2025, I_DAG), Tilstand::ForFaaKopier(0));
    // Årskontrollen henter den signerte lista fra lagrene.
    let r = lager::kontroller(&m.rot, &m.oppsett, "2026-12-01").unwrap();
    assert!(r.funn.iter().any(|f| f.contains("byttet ut med den signerte lista")), "{:?}", r.funn);
    assert_eq!(tilstand(&m, 2025, "2026-12-01"), Tilstand::Sikret(3));
    // En ny kopi bygger heller ikke på den endrede lista.
    fs::write(&fil, &ny).unwrap();
    let ut = sikre(&m, 2025);
    assert!(ut[0].contains("ikke signert med din nøkkel") && ut[0].contains("byttet ut"), "{ut:?}");
    assert_ne!(lager::les_liste(&m.rot, &m.oppsett).unwrap().0.finn(2025).unwrap().sha256, "0".repeat(64));

    // Fjernet: ærlig om det som ikke kan tas tilbake.
    let ut = lager::regnskapsforer(&m.rot, &m.oppsett, &rf_offentlig, true, I_DAG).unwrap();
    assert!(ut.iter().any(|l| l.contains("kan ikke tas tilbake")), "{ut:?}");
    assert!(!fs::read_to_string(m.rot.join("mottakere.txt")).unwrap().contains(&rf_offentlig));
    // Eierens egen nøkkel fjernes ikke.
    let eier = fs::read_to_string(&m.oppsett.nokkel).unwrap().lines().next().unwrap().trim_start_matches("# public key: ").to_string();
    assert!(lager::regnskapsforer(&m.rot, &m.oppsett, &eier, true, I_DAG).unwrap_err().contains("din egen nøkkel"));
    // En kopi signert lista ikke stemmer for, kan eieren låse opp.
    assert!(aapne_med_age(&fs::read(kopi(&m, "usb", 2025)).unwrap(), &m.eier_hemmelig).is_ok());
}

#[test]
fn en_liste_i_et_lager_som_ikke_er_eierens_oppdages() {
    let m = miljo();
    med_mapper(&m, &["usb", "nas", "jotta"]);
    sikre(&m, 2025);
    fs::write(m.base.join("nas/ekorn/123456785/lager.json"), "{}").unwrap();
    let r = lager::kontroller(&m.rot, &m.oppsett, "2026-12-01").unwrap();
    assert!(r.funn.iter().any(|f| f == "Lista i nas er ikke signert med din nøkkel. Den er erstattet med den signerte."), "{:?}", r.funn);
    assert_eq!(fs::read(m.base.join("nas/ekorn/123456785/lager.json")).unwrap(), fs::read(m.rot.join("sikring/lager.json")).unwrap());
}

#[test]
fn fortegnelsen_sier_hva_hvor_hvor_ofte_og_siste_test_og_ligger_i_kopien() {
    let m = miljo();
    med_mapper(&m, &["usb", "nas", "jotta"]);
    sikre(&m, 2025);
    let f = fs::read_to_string(m.rot.join("fortegnelse.md")).unwrap();
    for del in ["# Fortegnelse over sikkerhetskopier", "Test Holding AS (org.nr. 123456785)", "bokføringsforskriften § 7-2", "## Hva som er sikkerhetskopiert", "| 2025 | 02.06.2026 | 31.12.2030 | usb, nas, jotta |", "## Hvor ofte", "minst en gang i året", "## Hvor originalen og kopiene oppbevares", "| Original | Regnskapsmappa", "| Kopi: usb |", "| mappe | Norge |", "## Siste test", "ikke testet i en årskontroll ennå", "kryptert til 1 mottaker: eieren."] {
        assert!(f.contains(del), "mangler «{del}» i\n{f}");
    }
    let tar = aapne_med_age(&fs::read(kopi(&m, "usb", 2025)).unwrap(), &m.eier_hemmelig).unwrap();
    let filer = filer_i_tar(&tar);
    let i_kopien = String::from_utf8(filer["fortegnelse.md"].clone()).unwrap();
    assert!(i_kopien.contains("| 2025 |"), "{i_kopien}");
    assert!(filer.contains_key("2025/bilag/faktura.pdf"));

    fs::remove_file(kopi(&m, "nas", 2025)).unwrap();
    lager::kontroller(&m.rot, &m.oppsett, "2026-12-01").unwrap();
    let f = fs::read_to_string(m.rot.join("fortegnelse.md")).unwrap();
    assert!(f.contains("Dato: 01.12.2026.") && f.contains("- Kopien av 2025 i nas manglet."), "{f}");
    lager::kontroller(&m.rot, &m.oppsett, "2026-12-02").unwrap();
    let f = fs::read_to_string(m.rot.join("fortegnelse.md")).unwrap();
    assert!(f.contains("Resultat: Alle kopiene ble hentet, låst opp og stemte med den signerte lista."), "{f}");
}

#[test]
fn et_lager_utenfor_norge_gir_advarsel_og_brev_og_utenfor_eoes_avvises() {
    let m = miljo();
    let mut p = mappe(&m, "stockholm");
    p.land = "se".into();
    let ut = lager::legg_til(&m.rot, &m.oppsett, p, None, I_DAG).unwrap();
    assert!(ut.iter().any(|l| l.starts_with("MERK: stockholm ligger i Sverige, ikke i Norge")), "{ut:?}");
    let brev = fs::read_to_string(m.rot.join("brev-til-skattekontoret-stockholm.md")).unwrap();
    for del in ["Til: Skatteetaten, skattekontoret", "Test Holding AS, org.nr. 123456785", "bokføringsforskriften § 7-5", "**Hvilket regnskapsmateriale:**", "**Hvor:** Lageret «stockholm»", "i Sverige", "**Hvordan kontrollmyndighetene får tilgang:**", "Ekorn sender det ikke"] {
        assert!(brev.contains(del), "mangler «{del}» i\n{brev}");
    }
    let o = lager::oversikt(&m.rot, &m.oppsett, dag(I_DAG));
    assert!(o.advarsler.iter().any(|a| a.contains("stockholm ligger i Sverige")));
    let fortegnelse = fs::read_to_string(m.rot.join("fortegnelse.md")).unwrap();
    assert!(fortegnelse.contains("| mappe | Sverige |"), "{fortegnelse}");

    let mut p = mappe(&m, "amerika");
    p.land = "US".into();
    assert!(lager::legg_til(&m.rot, &m.oppsett, p, None, I_DAG).unwrap_err().contains("kan ikke oppbevares i US"));
    let mut p = mappe(&m, "feil");
    p.land = "Norge".into();
    assert!(lager::legg_til(&m.rot, &m.oppsett, p, None, I_DAG).unwrap_err().contains("ikke en landkode"));
    assert_eq!(Konfig::les(&m.oppsett).unwrap().plasser.len(), 1);
}

#[test]
fn lagrene_ligger_aldri_i_regnskapsmappa_og_kopien_er_adskilt_fra_originalen() {
    let m = miljo();
    let inni = Oppsett { mappe: m.rot.join(".config"), nokkel: m.oppsett.nokkel.clone() };
    assert!(lager::legg_til(&m.rot, &inni, mappe(&m, "usb"), None, I_DAG).unwrap_err().contains("ligger i regnskapsmappa"));
    assert!(!m.rot.join(".config").exists());
    let p = Plass { navn: "inni".into(), slag: Slag::Mappe { sti: m.rot.join("2025") }, land: "NO".into(), drift: String::new() };
    assert!(lager::legg_til(&m.rot, &m.oppsett, p, None, I_DAG).unwrap_err().contains("ikke adskilt fra regnskapsmappa"));
    assert!(lager::legg_til(&m.rot, &m.oppsett, mappe(&m, "Store Bokstaver"), None, I_DAG).unwrap_err().contains("kan ikke brukes som navn"));
}

#[test]
fn konfigurasjonen_leses_slik_den_ble_skrevet() {
    let m = miljo();
    let k = Konfig {
        standard: None,
        original_land: "NO".into(),
        plasser: vec![
            Plass { navn: "usb".into(), slag: Slag::Mappe { sti: PathBuf::from("/media/\"usb\" disk") }, land: "NO".into(), drift: String::new() },
            Plass { navn: "venn".into(), slag: Slag::S3 { endpoint: "https://s3.example.no".into(), bucket: "kari".into(), region: "no-1".into(), nokkel_id: "GK123".into() }, land: "NO".into(), drift: "Ola, ola@example.no".into() },
        ],
    };
    k.lagre(&m.oppsett).unwrap();
    assert_eq!(Konfig::les(&m.oppsett).unwrap(), k);
}

// ---------------------------------------------------------------------------------------
// S3, mot en falsk tjener i testen.

/// En falsk S3-tjener: sjekker signaturen på hver forespørsel og holder objektene i minnet.
struct FalskS3 {
    objekter: Mutex<HashMap<String, Vec<u8>>>,
    hemmelig: String,
    logg: Mutex<Vec<String>>,
}

impl FalskS3 {
    fn ny() -> Arc<FalskS3> {
        Arc::new(FalskS3 { objekter: Mutex::default(), hemmelig: S3_HEMMELIG.into(), logg: Mutex::default() })
    }
}

impl Http for FalskS3 {
    fn send(&self, metode: &str, url: &str, hoder: &[(String, String)], kropp: &[u8]) -> Result<Svar, String> {
        let hode = |n: &str| hoder.iter().find(|(k, _)| k == n).map(|(_, v)| v.clone()).unwrap_or_default();
        let uten = url.strip_prefix("https://s3.example.no").unwrap();
        let (sti, sporring) = uten.split_once('?').unwrap_or((uten, ""));
        let sp: Vec<(String, String)> = sporring.split('&').filter(|s| !s.is_empty()).map(|s| {
            let (k, v) = s.split_once('=').unwrap();
            (k.to_string(), v.replace("%2F", "/"))
        }).collect();
        let signerte: Vec<(String, String)> = hoder.iter().filter(|(k, _)| k != "authorization").cloned().collect();
        let n = Nokler { nokkel_id: "GK-test", hemmelig: &self.hemmelig, region: "no-1", tjeneste: "s3" };
        let ventet = s3::signer(&n, metode, sti, &sp, &signerte, &hode("x-amz-content-sha256"));
        self.logg.lock().unwrap().push(format!("{metode} {url}"));
        if hode("authorization") != ventet || hode("x-amz-content-sha256") != s3::sha256_hex(kropp) {
            return Ok(Svar { status: 403, kropp: b"<Error><Code>SignatureDoesNotMatch</Code></Error>".to_vec() });
        }
        let nokkel = sti.trim_start_matches("/kari").trim_start_matches('/').to_string();
        let mut o = self.objekter.lock().unwrap();
        Ok(match metode {
            "PUT" => {
                o.insert(nokkel, kropp.to_vec());
                Svar { status: 200, kropp: Vec::new() }
            }
            "GET" if nokkel.is_empty() => {
                let prefiks = sp.iter().find(|(k, _)| k == "prefix").map(|(_, v)| v.clone()).unwrap_or_default();
                let mut navn: Vec<&String> = o.keys().filter(|k| k.starts_with(&prefiks)).collect();
                navn.sort();
                let innhold: String = navn.iter().map(|k| format!("<Contents><Key>{k}</Key></Contents>")).collect();
                Svar { status: 200, kropp: format!("<ListBucketResult><IsTruncated>false</IsTruncated>{innhold}</ListBucketResult>").into_bytes() }
            }
            "GET" | "HEAD" => match o.get(&nokkel) {
                Some(b) => Svar { status: 200, kropp: if metode == "GET" { b.clone() } else { Vec::new() } },
                None => Svar { status: 404, kropp: Vec::new() },
            },
            _ => Svar { status: 405, kropp: Vec::new() },
        })
    }
}

fn s3_plass() -> Plass {
    Plass { navn: "venn".into(), slag: Slag::S3 { endpoint: "https://s3.example.no".into(), bucket: "kari".into(), region: "no-1".into(), nokkel_id: "GK-test".into() }, land: "NO".into(), drift: "Ola".into() }
}

#[test]
fn s3_lager_med_falsk_tjener_sikres_kontrolleres_og_repareres_uten_at_hemmeligheten_vises() {
    let m = miljo();
    let mut utdata: Vec<String> = Vec::new();
    utdata.extend(lager::legg_til(&m.rot, &m.oppsett, s3_plass(), Some(Hemmelig::ny(S3_HEMMELIG)), I_DAG).unwrap());
    med_mapper(&m, &["usb", "nas"]);
    let konfig = Konfig::les(&m.oppsett).unwrap();
    let tjener = FalskS3::ny();
    let aapne = || lager::aapne_med(&m.oppsett, &konfig, tjener.clone());
    utdata.extend(lager::sikre_med(&m.rot, &m.oppsett, &konfig, &aapne(), 2025, I_DAG).unwrap());
    assert!(utdata.iter().any(|l| l == "venn: kopien er lagt der, lest tilbake og stemmer."), "{utdata:?}");
    assert!(tjener.objekter.lock().unwrap().contains_key("ekorn/123456785/2025.tar.gz.age"));
    assert_eq!(tilstand(&m, 2025, I_DAG), Tilstand::Sikret(3));

    // LIST og HEAD.
    let s3 = aapne().into_iter().find(|a| a.plass.navn == "venn").unwrap();
    let mut navn = s3.lager.liste("ekorn/123456785/").unwrap();
    navn.sort();
    assert_eq!(navn, ["ekorn/123456785/2025.tar.gz.age", "ekorn/123456785/lager.json", "ekorn/123456785/lager.json.sig"]);
    assert!(s3.lager.finnes("ekorn/123456785/2025.tar.gz.age").unwrap());
    assert!(!s3.lager.finnes("ekorn/123456785/1999.tar.gz.age").unwrap());

    // Tjeneren endrer kopien i det stille: kontrollen oppdager og erstatter den.
    tjener.objekter.lock().unwrap().get_mut("ekorn/123456785/2025.tar.gz.age").unwrap()[100] ^= 1;
    let r = lager::kontroller_med(&m.rot, &m.oppsett, &konfig, &aapne(), "2026-12-01").unwrap();
    assert!(r.funn.iter().any(|f| f == "Kopien av 2025 i venn var endret. Den er erstattet med en hel kopi."), "{:?}", r.funn);
    assert_eq!(s3::sha256_hex(&tjener.objekter.lock().unwrap()["ekorn/123456785/2025.tar.gz.age"]), s3::sha256_hex(&fs::read(kopi(&m, "usb", 2025)).unwrap()));
    utdata.extend(r.linjer);
    utdata.extend(r.funn);

    // Feil nøkkel: tjeneren avviser, og feilen sier ikke hva nøkkelen er.
    let feil_nokkel = Arc::new(FalskS3 { objekter: Mutex::default(), hemmelig: "noe-annet".into(), logg: Mutex::default() });
    let lagre = lager::aapne_med(&m.oppsett, &konfig, feil_nokkel);
    let feil = lagre.iter().find(|a| a.plass.navn == "venn").unwrap().lager.hent("x").unwrap_err();
    assert!(feil.contains("403") && feil.contains("SignatureDoesNotMatch"), "{feil}");
    utdata.push(feil);

    // Hemmeligheten står ingen steder: ikke i utdata, Debug, lager.yaml, regnskapsmappa eller i det som ble sendt.
    let s3_debug = format!("{:?}", lager::aapne_med(&m.oppsett, &konfig, tjener.clone()).iter().map(|a| format!("{:?}", a.plass)).collect::<Vec<_>>());
    utdata.push(s3_debug);
    utdata.push(format!("{:?}", Hemmelig::ny(S3_HEMMELIG)));
    utdata.push(fs::read_to_string(m.oppsett.konfigfil()).unwrap());
    utdata.extend(tjener.logg.lock().unwrap().iter().cloned());
    for fil in walk(&m.rot) {
        utdata.push(String::from_utf8_lossy(&fs::read(fil).unwrap()).into_owned());
    }
    let o = lager::oversikt(&m.rot, &m.oppsett, dag(I_DAG));
    utdata.push(format!("{o:?}"));
    let signering = fs::read_to_string(m.oppsett.mappe.join("lager-signering.txt")).unwrap();
    let frø = signering.lines().find(|l| !l.starts_with('#')).unwrap().to_string();
    for u in &utdata {
        assert!(!u.contains(S3_HEMMELIG), "S3-nøkkelen står i: {u}");
        assert!(!u.contains(&m.eier_hemmelig), "age-nøkkelen står i: {u}");
        assert!(!u.contains(&frø), "signeringsnøkkelen står i: {u}");
    }
    // Hemmeligheten står bare i fila for den, og den kan bare eieren lese.
    let hfil = lager::hemmelig_fil(&m.oppsett, "venn");
    assert!(fs::read_to_string(&hfil).unwrap().contains(S3_HEMMELIG));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(fs::metadata(&hfil).unwrap().permissions().mode() & 0o777, 0o600);
        assert_eq!(fs::metadata(m.oppsett.mappe.join("lager-signering.txt")).unwrap().permissions().mode() & 0o777, 0o600);
        // En fil andre kan lese, brukes ikke.
        fs::set_permissions(&hfil, fs::Permissions::from_mode(0o644)).unwrap();
        let lagre = lager::aapne_med(&m.oppsett, &konfig, tjener.clone());
        assert!(lagre.iter().find(|a| a.plass.navn == "venn").unwrap().lager.hent("x").unwrap_err().contains("hemmelige nøkkelen"));
    }
}

fn walk(m: &Path) -> Vec<PathBuf> {
    let mut ut = Vec::new();
    for e in fs::read_dir(m).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            ut.extend(walk(&p));
        } else {
            ut.push(p);
        }
    }
    ut
}

#[test]
fn s3_adressen_maa_vaere_https_og_trenger_hemmeligheten() {
    let m = miljo();
    let mut p = s3_plass();
    p.slag = Slag::S3 { endpoint: "http://s3.example.no".into(), bucket: "b".into(), region: "r".into(), nokkel_id: "i".into() };
    assert!(lager::legg_til(&m.rot, &m.oppsett, p, Some(Hemmelig::ny("x")), I_DAG).unwrap_err().contains("https://"));
    assert!(lager::legg_til(&m.rot, &m.oppsett, s3_plass(), None, I_DAG).unwrap_err().contains("hemmelige nøkkelen"));
}

// AWS sine egne eksempler på Signature Version 4.

#[test]
fn sigv4_signeringsnokkelen_fra_aws_eksempelet() {
    let k = s3::signeringsnokkel("wJalrXUtnFEMI/K7MDENG+bPxRfiCYEXAMPLEKEY", "20120215", "us-east-1", "iam");
    let hex: String = k.iter().map(|b| format!("{b:02x}")).collect();
    assert_eq!(hex, "f4780e2d9f65fa895f9c67b32ce1baf0b0d8a43505a000a1a9e090d414db404d");
}

#[test]
fn sigv4_testsuitens_get_vanilla() {
    let n = Nokler { nokkel_id: "AKIDEXAMPLE", hemmelig: "wJalrXUtnFEMI/K7MDENG+bPxRfiCYEXAMPLEKEY", region: "us-east-1", tjeneste: "service" };
    let hoder = vec![("Host".to_string(), "example.amazonaws.com".to_string()), ("X-Amz-Date".to_string(), "20150830T123600Z".to_string())];
    let auth = s3::signer(&n, "GET", "/", &[], &hoder, &s3::sha256_hex(b""));
    assert_eq!(auth, "AWS4-HMAC-SHA256 Credential=AKIDEXAMPLE/20150830/us-east-1/service/aws4_request, SignedHeaders=host;x-amz-date, Signature=5fa00fa31553b73ebf1942676e86291e8372ff2a2260956d9b8aae1d763fbf31");
}

#[test]
fn sigv4_s3_eksempelet_get_object() {
    // S3-eksemplene bruker en annen eksempelnøkkel enn testsuiten: «/b», ikke «+b».
    let n = Nokler { nokkel_id: "AKIAIOSFODNN7EXAMPLE", hemmelig: "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY", region: "us-east-1", tjeneste: "s3" };
    let tom = s3::sha256_hex(b"");
    let hoder = vec![
        ("host".to_string(), "examplebucket.s3.amazonaws.com".to_string()),
        ("range".to_string(), "bytes=0-9".to_string()),
        ("x-amz-content-sha256".to_string(), tom.clone()),
        ("x-amz-date".to_string(), "20130524T000000Z".to_string()),
    ];
    let auth = s3::signer(&n, "GET", "/test.txt", &[], &hoder, &tom);
    assert!(auth.ends_with("Signature=f0e8bdb87c964420e857bd35b5d6ed310bd44f0170aba48dd91039c6036bdb41"), "{auth}");
    assert!(auth.contains("SignedHeaders=host;range;x-amz-content-sha256;x-amz-date"));
}

#[test]
fn uri_koding_som_sigv4_vil_ha_den() {
    assert_eq!(s3::uri_kod("ekorn/123/2025.tar.gz.age", true), "ekorn/123/2025.tar.gz.age");
    assert_eq!(s3::uri_kod("a b/æ", false), "a%20b%2F%C3%A6");
}

// ---------------------------------------------------------------------------------------
// Invitasjonen.

fn invitasjon() -> invitasjon::Invitasjon {
    invitasjon::Invitasjon { navn: "Hos Ola".into(), endpoint: "https://s3.example.no".into(), bucket: "kari".into(), region: "no-1".into(), nokkel_id: "GK-test".into(), hemmelig: Hemmelig::ny(S3_HEMMELIG), land: "NO".into(), drift: "Ola, ola@example.no".into() }
}

#[test]
fn invitasjonen_leses_tilbake_og_en_skrivefeil_oppdages() {
    let kode = invitasjon::lag(&invitasjon());
    assert!(kode.starts_with("ekorn-lager:") && !kode.contains(char::is_whitespace));
    let inv = invitasjon::les(&kode).unwrap();
    assert_eq!((inv.navn.as_str(), inv.bucket.as_str(), inv.land.as_str(), inv.drift.as_str()), ("Hos Ola", "kari", "NO", "Ola, ola@example.no"));
    assert!(!format!("{inv:?}").contains(S3_HEMMELIG));
    // Delt over to linjer ved innliming: virker.
    let (a, b) = kode.split_at(30);
    assert!(invitasjon::les(&format!("  {a}\n{b}\n")).is_ok());
    // Ett tegn byttet ut, eller kuttet: oppdages, og feilen gjengir ikke koden.
    let i = 40;
    let mut feil = kode.clone().into_bytes();
    feil[i] = if feil[i] == b'A' { b'B' } else { b'A' };
    let feil = String::from_utf8(feil).unwrap();
    let melding = invitasjon::les(&feil).unwrap_err();
    assert!(melding.contains("skrivefeil"), "{melding}");
    assert!(!melding.contains(&kode[12..30]));
    assert!(invitasjon::les(&kode[..kode.len() - 3]).is_err());
    assert!(invitasjon::les("hei").is_err());
}

#[test]
fn bli_med_legger_til_lageret_med_hemmeligheten_bare_i_fila() {
    let m = miljo();
    let kode = invitasjon::lag(&invitasjon());
    let ut = lager::bli_med(&m.rot, &m.oppsett, &kode, I_DAG).unwrap();
    let k = Konfig::les(&m.oppsett).unwrap();
    assert_eq!(k.plasser[0].navn, "hos-ola");
    assert_eq!(k.plasser[0].drift, "Ola, ola@example.no");
    let yaml = fs::read_to_string(m.oppsett.konfigfil()).unwrap();
    for u in ut.iter().chain([&yaml]) {
        assert!(!u.contains(S3_HEMMELIG) && !u.contains(&kode) && !u.contains(&kode[12..40]), "{u}");
    }
    assert!(fs::read_to_string(lager::hemmelig_fil(&m.oppsett, "hos-ola")).unwrap().contains(S3_HEMMELIG));
    // Samme kode to ganger: lageret finnes allerede.
    assert!(lager::bli_med(&m.rot, &m.oppsett, &kode, I_DAG).unwrap_err().contains("finnes allerede"));
}

// ---------------------------------------------------------------------------------------
// Første gang, og det eieren kan stole på.

#[test]
fn oppsettet_gaar_i_tre_steg_ut_fra_det_som_ligger_paa_disk() {
    use lager::Steg;
    let m = miljo();
    let steg = || lager::steg(&m.rot, &m.oppsett, dag(I_DAG));
    assert_eq!(steg(), Steg::VelgSted { har: 0 });
    assert_eq!(lager::stegtekst(&steg()).0, 1);
    med_mapper(&m, &["usb"]);
    assert_eq!(steg(), Steg::Proev { navn: "usb".into() });
    // Et sted som ikke virker, blir stående på steg 2.
    let borte = m.base.join("usb");
    fs::rename(&borte, m.base.join("usb-borte")).unwrap();
    let feil = lager::proev_navn(&m.rot, &m.oppsett, "usb", I_DAG).unwrap_err();
    assert!(feil.contains("Ingenting er tapt: originalen ligger på maskinen din") && feil.contains("Sjekk at disken er koblet til"), "{feil}");
    assert_eq!(steg(), Steg::Proev { navn: "usb".into() });
    fs::rename(m.base.join("usb-borte"), &borte).unwrap();
    let ok = lager::proev_navn(&m.rot, &m.oppsett, "usb", I_DAG).unwrap();
    assert!(ok.starts_with("usb virker"), "{ok}");
    // Prøvefila er slettet igjen.
    assert!(!m.base.join("usb/ekorn/123456785/ekorn-test.age").exists());
    assert_eq!(steg(), Steg::ForsteKopi { aar: 2025 });
    assert_eq!(lager::stegtekst(&steg()).0, 3);
    sikre(&m, 2025);
    assert_eq!(steg(), Steg::VelgSted { har: 1 });
    med_mapper(&m, &["nas", "jotta"]);
    assert_eq!(steg(), Steg::Proev { navn: "nas".into() });
    lager::proev_navn(&m.rot, &m.oppsett, "nas", I_DAG).unwrap();
    lager::proev_navn(&m.rot, &m.oppsett, "jotta", I_DAG).unwrap();
    assert_eq!(steg(), Steg::Ferdig);
    // Ingen tekst på skjermen bruker ord eieren ikke trenger å kunne.
    for s in [Steg::VelgSted { har: 0 }, Steg::VelgSted { har: 2 }, Steg::VelgUavhengig, Steg::Proev { navn: "usb".into() }, Steg::ForsteKopi { aar: 2025 }, Steg::Ferdig] {
        let (_, t, setning) = lager::stegtekst(&s);
        for ord in ["bucket", "bøtte", "SigV4", "mottaker", "recipient"] {
            assert!(!t.contains(ord) && !setning.contains(ord), "{t} {setning}");
        }
    }
}

#[test]
fn proev_trenger_noekkelen() {
    let m = miljo();
    med_mapper(&m, &["usb"]);
    fs::remove_file(&m.oppsett.nokkel).unwrap();
    let feil = lager::proev_navn(&m.rot, &m.oppsett, "usb", I_DAG).unwrap_err();
    assert!(feil.contains("ekorn ny-nokkel"), "{feil}");
}

#[test]
fn sammendraget_og_fargene_sier_hvor_trygt_det_er() {
    use lager::Farge;
    let m = miljo();
    let sammendrag = |d: &str| lager::sammendrag(&m.rot, &m.oppsett, dag(d));
    assert_eq!(sammendrag(I_DAG), "Ingen kopier ennå. Velg hvor de skal ligge.");
    med_mapper(&m, &["usb", "nas", "jotta"]);
    assert_eq!(sammendrag(I_DAG), "3 lagringssteder er lagt til, men ikke prøvd ennå. Ingen år er kopiert ennå.");
    assert!(lager::plasstatus(&m.rot, &m.oppsett, dag(I_DAG)).iter().all(|s| s.farge == Farge::Gul && s.tekst == "Ikke prøvd ennå."));
    sikre(&m, 2025);
    assert_eq!(sammendrag(I_DAG), "3 kopier, alle kontrollert 02.06.2026. Ingen kan lese dem uten nøkkelen din.");
    assert!(lager::plasstatus(&m.rot, &m.oppsett, dag(I_DAG)).iter().all(|s| s.farge == Farge::Gronn && s.gjor.is_none()));
    // Over et år etter: gult, med hva som må gjøres.
    let s = lager::plasstatus(&m.rot, &m.oppsett, dag("2027-07-01"));
    assert!(s.iter().all(|s| s.farge == Farge::Gul && s.hva_vindu().as_deref() == Some("Trykk Kontroller nå.")), "{s:?}");
    // Et sted som svikter: rødt, og sammendraget sier det.
    fs::rename(m.base.join("usb"), m.base.join("usb-borte")).unwrap();
    laast_aar(&m.rot, 2027);
    sikre(&m, 2027);
    let s = lager::plasstatus(&m.rot, &m.oppsett, dag(I_DAG));
    assert_eq!(s[0].farge, Farge::Rod);
    assert!(s[0].gjor.as_deref().unwrap().contains("Koble til disken"));
    assert_eq!(sammendrag(I_DAG), "2 av 3 kopier er i orden. Se under hva som trengs. Ingen kan lese dem uten nøkkelen din.");
    // Med regnskapsføreren.
    let rf = age::x25519::Identity::generate().to_public().to_string();
    lager::regnskapsforer(&m.rot, &m.oppsett, &rf, false, I_DAG).unwrap();
    let linje = sammendrag(I_DAG);
    assert!(linje.ends_with(&format!("De kan leses med nøkkelen din og med: regnskapsfører, {I_DAG} ({}).", ekorn_core::mottakere::kort(&rf))), "{linje}");
}

#[test]
fn hent_tilbake_pakker_ut_i_en_egen_mappe_og_endrer_ingenting() {
    let m = miljo();
    let konfig = med_mapper(&m, &["usb", "nas", "jotta"]);
    sikre(&m, 2025);
    let foer = fs::read(m.rot.join("2025/regnskap.md")).unwrap();
    fs::remove_file(kopi(&m, "usb", 2025)).unwrap();
    let lagre = lager::aapne(&m.oppsett, &konfig);
    // En prøve: ingenting opplåst blir liggende igjen.
    let (mappe, filer, fra) = lager::hent_tilbake_med(&m.rot, &m.oppsett, &lagre, 2025, None).unwrap();
    assert_eq!((fra.as_str(), mappe), ("nas", None));
    assert!(filer.contains(&"regnskap.md".to_string()) && filer.contains(&"bilag/faktura.pdf".to_string()), "{filer:?}");
    // Til en mappe eieren ber om: den lages, bare eieren kan lese den, og den finnes ikke fra før.
    let til = m.base.join("hentet");
    let (mappe, _, _) = lager::hent_tilbake_med(&m.rot, &m.oppsett, &lagre, 2025, Some(&til)).unwrap();
    assert_eq!(mappe.as_deref(), Some(til.as_path()));
    assert_eq!(fs::read(til.join("2025/regnskap.md")).unwrap(), foer);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(fs::metadata(&til).unwrap().permissions().mode() & 0o777, 0o700);
    }
    let feil = lager::hent_tilbake_med(&m.rot, &m.oppsett, &lagre, 2025, Some(&til)).unwrap_err();
    assert!(feil.terminal().contains("finnes fra før"), "{feil:?}");
    assert_eq!(fs::read(m.rot.join("2025/regnskap.md")).unwrap(), foer);
    let feil = lager::hent_tilbake_med(&m.rot, &m.oppsett, &lagre, 2019, None).unwrap_err();
    assert!(feil.terminal().contains("2019 står ikke i noen liste over kopier") && !feil.terminal().contains("riginalen"), "{feil:?}");
}

#[test]
fn gjenopprettingsarket_har_noekkelen_men_ligger_ikke_i_regnskapsmappa() {
    let m = miljo();
    med_mapper(&m, &["usb", "nas", "jotta"]);
    sikre(&m, 2025);
    let fil = lager::gjenopprettingsark(&m.rot, &m.oppsett, I_DAG, Some(&m.base)).unwrap();
    assert!(!fil.starts_with(&m.rot));
    let ark = fs::read_to_string(&fil).unwrap();
    assert!(ark.contains(&m.eier_hemmelig) && ark.contains("age -d -i nokkel.txt") && ark.contains("- usb:"), "{ark}");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(fs::metadata(&fil).unwrap().permissions().mode() & 0o777, 0o600);
    }
    fs::remove_file(fil).unwrap();
    for f in walk(&m.rot) {
        assert!(!String::from_utf8_lossy(&fs::read(&f).unwrap()).contains(&m.eier_hemmelig), "{}", f.display());
    }
}

// ---------------------------------------------------------------------------------------
// Brukertestene av lagringen.

#[test]
fn uten_noekkel_er_stedet_lagt_til_og_noekkelen_er_neste_steg() {
    let m = miljo();
    med_mapper(&m, &["usb"]);
    fs::remove_file(&m.oppsett.nokkel).unwrap();
    // Etter legg-til og bli-med: stedet er lagt til, og neste steg er krypteringsnøkkelen.
    let neste = lager::etter_legg_til(&m.rot, &m.oppsett, "usb", I_DAG);
    assert!(neste.contains("usb er lagt til") && neste.contains("krypteringsnøkkelen") && neste.contains("ekorn ny-nokkel") && neste.contains("ekorn lager test usb"), "{neste}");
    for ord in ["virker ikke", "Ingenting er tapt", "Sjekk", ".."] {
        assert!(!neste.contains(ord), "{neste}");
    }
    // Et sted som ikke er prøvd, er ikke et sted som har sviktet.
    let feil = lager::proev_navn(&m.rot, &m.oppsett, "usb", I_DAG).unwrap_err();
    assert!(feil.contains("krypteringsnøkkelen finnes ikke ennå") && !feil.contains("Sjekk at disken") && !feil.contains(".."), "{feil}");
    assert_eq!(lager::plasstatus(&m.rot, &m.oppsett, dag(I_DAG))[0].tekst, "Ikke prøvd ennå.");
}

#[test]
fn en_feil_sier_aldri_punktum_to_ganger() {
    let m = miljo();
    med_mapper(&m, &["usb"]);
    fs::rename(m.base.join("usb"), m.base.join("usb-borte")).unwrap();
    let feil = lager::proev_navn(&m.rot, &m.oppsett, "usb", I_DAG).unwrap_err();
    assert!(!feil.contains("..") && !feil.contains("?."), "{feil}");
}

#[test]
fn bare_steder_som_virker_telles_som_klare_og_steget_peker_ikke_paa_et_som_svikter() {
    use lager::Steg;
    let m = miljo();
    med_mapper(&m, &["usb", "nas"]);
    lager::proev_navn(&m.rot, &m.oppsett, "nas", I_DAG).unwrap();
    fs::rename(m.base.join("usb"), m.base.join("usb-borte")).unwrap();
    lager::proev_navn(&m.rot, &m.oppsett, "usb", I_DAG).unwrap_err();
    assert_eq!(lager::sammendrag(&m.rot, &m.oppsett, dag(I_DAG)), "1 av 2 lagringssteder er klare. Ett virker ikke. Ingen år er kopiert ennå.");
    // nas virker: da er neste steg den første kopien, ikke å prøve usb igjen.
    assert_eq!(lager::steg(&m.rot, &m.oppsett, dag(I_DAG)), Steg::ForsteKopi { aar: 2025 });
    // Et sted som ikke er prøvd, prøves før noe annet.
    med_mapper(&m, &["jotta"]);
    assert_eq!(lager::steg(&m.rot, &m.oppsett, dag(I_DAG)), Steg::Proev { navn: "jotta".into() });
    assert_eq!(lager::sammendrag(&m.rot, &m.oppsett, dag(I_DAG)), "1 av 3 lagringssteder er klare. Ett virker ikke. Ett er ikke prøvd ennå. Ingen år er kopiert ennå.");
}

/// En tjener som aldri nås: feilen er den klienten gir når en proxy avviser forbindelsen.
struct Utilgjengelig;

impl Http for Utilgjengelig {
    fn send(&self, _: &str, _: &str, _: &[(String, String)], _: &[u8]) -> Result<Svar, String> {
        Err("CONNECT proxy failed: proxy server responded 403/403".into())
    }
}

#[test]
fn en_feil_i_forbindelsen_sies_med_vanlige_ord_og_detaljen_staar_bare_i_loggen() {
    let m = miljo();
    let konfig = Konfig { plasser: vec![s3_plass()], original_land: "NO".into(), standard: None };
    konfig.lagre(&m.oppsett).unwrap();
    fs::write(lager::hemmelig_fil(&m.oppsett, "venn"), format!("{S3_HEMMELIG}\n")).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(lager::hemmelig_fil(&m.oppsett, "venn"), fs::Permissions::from_mode(0o600)).unwrap();
    }
    let lagre = lager::aapne_med(&m.oppsett, &konfig, Arc::new(Utilgjengelig));
    let feil = lager::proev(&m.rot, &m.oppsett, &lagre[0], I_DAG).unwrap_err();
    assert!(feil.contains("Ekorn fikk ikke kontakt med s3.example.no"), "{feil}");
    for ord in ["proxy", "CONNECT", "403", ".."] {
        assert!(!feil.contains(ord), "{feil}");
    }
    assert!(lager::ta_detaljer().iter().any(|d| d.contains("s3.example.no") && d.contains("proxy server responded 403")));
}

#[test]
fn ekorn_maser_ikke_om_kopier_av_et_aar_som_ikke_er_laast() {
    let m = miljo();
    med_mapper(&m, &["usb", "nas", "jotta"]);
    // Et selskap der ingenting er låst ennå.
    let rot = m.base.join("nytt");
    skriv(&rot, "selskap.yaml", "selskap:\n  navn: \"Ny Holding AS\"\n  org_nummer: \"923609016\"\n");
    skriv(&rot, "2026/regnskap.md", REGNSKAP);
    let linje = lager::statuslinje(&rot, &m.oppsett, dag(I_DAG)).unwrap();
    assert_eq!(linje, "Lagring: 3 lagringssteder er klare. Den første kopien lages når et år er sendt inn og låst.");
    let feil = lager::sikre(&rot, &m.oppsett, 2026, I_DAG).unwrap_err();
    assert!(feil.contains("sendt inn og låst") && feil.contains("du trenger ikke gjøre noe"), "{feil}");
    assert!(!feil.contains("Lås året først") && !feil.contains("ekorn laas"), "{feil}");
    assert!(lager::oversikt(&rot, &m.oppsett, dag(I_DAG)).advarsler.is_empty());
}

#[test]
fn aarskontrollen_uten_kopier_sier_at_ingenting_er_kopiert_ennaa() {
    let m = miljo();
    med_mapper(&m, &["usb", "nas", "jotta"]);
    let r = lager::kontroller(&m.rot, &m.oppsett, I_DAG).unwrap();
    assert_eq!(r.kontrollert, 0);
    assert!(r.funn.is_empty(), "{:?}", r.funn);
    assert!(r.linjer[0].starts_with("Ingen år er kopiert ennå, så det er ingenting å kontrollere."), "{:?}", r.linjer);
    assert!(r.linjer.iter().any(|l| l.contains("ekorn lager sikre 2025")), "{:?}", r.linjer);
    // Det teller ikke som en årskontroll.
    assert_eq!(Kontroll::les(&m.rot).sist, None);
}

#[test]
fn hva_du_gjoer_sies_med_knappen_i_vinduet_og_kommandoen_i_terminalen() {
    let m = miljo();
    let konfig = med_mapper(&m, &["usb", "nas", "jotta"]);
    sikre(&m, 2025);
    let lagre = lager::aapne(&m.oppsett, &konfig);
    // Året er kopiert, men ingen hel kopi finnes lenger: da er årskontrollen neste steg.
    for sted in ["usb", "nas", "jotta"] {
        fs::remove_file(kopi(&m, sted, 2025)).unwrap();
    }
    let stopp = lager::hent_tilbake_med(&m.rot, &m.oppsett, &lagre, 2025, None).unwrap_err();
    assert!(stopp.vindu().contains("Trykk Kontroller nå"), "{}", stopp.vindu());
    assert!(stopp.terminal().contains("ekorn lager kontroller") && !stopp.terminal().contains("Trykk"), "{}", stopp.terminal());
    let s = lager::plasstatus(&m.rot, &m.oppsett, dag("2027-07-01"));
    assert_eq!(s[0].hva_vindu().as_deref(), Some("Trykk Kontroller nå."));
    assert_eq!(s[0].hva_terminal().as_deref(), Some("Kjør årskontrollen med ekorn lager kontroller."));
}

#[test]
fn gjenopprettingsarket_kan_legges_i_en_valgt_mappe_men_aldri_i_regnskapsmappa() {
    let m = miljo();
    med_mapper(&m, &["usb", "nas", "jotta"]);
    let ut = m.base.join("papir");
    fs::create_dir_all(&ut).unwrap();
    let fil = lager::gjenopprettingsark(&m.rot, &m.oppsett, I_DAG, Some(&ut)).unwrap();
    assert_eq!(fil.parent().unwrap(), ut);
    assert!(fs::read_to_string(&fil).unwrap().contains(&m.eier_hemmelig));
    let feil = lager::gjenopprettingsark(&m.rot, &m.oppsett, I_DAG, Some(&m.rot.join("2025"))).unwrap_err();
    assert!(feil.contains("regnskapsmappa") && feil.contains("git") && feil.contains("Ingenting er skrevet"), "{feil}");
    let feil = lager::gjenopprettingsark(&m.rot, &m.oppsett, I_DAG, Some(&m.base.join("finnes-ikke"))).unwrap_err();
    assert!(feil.contains("Fant ikke mappa"), "{feil}");
    for f in walk(&m.rot) {
        assert!(!String::from_utf8_lossy(&fs::read(&f).unwrap()).contains(&m.eier_hemmelig), "{}", f.display());
    }
}

#[test]
fn konfigurasjonen_i_regnskapsmappa_avvises_med_en_grunn() {
    let m = miljo();
    let inni = Oppsett { mappe: m.rot.join(".config/ekorn"), nokkel: m.oppsett.nokkel.clone() };
    let feil = lager::legg_til(&m.rot, &inni, mappe(&m, "usb"), None, I_DAG).unwrap_err();
    assert!(feil.contains("git") && feil.contains("Ingenting er endret"), "{feil}");
}

/// Et år sikret til lagringsstedene er sikret også i årsstatusen, ikke bare et år med en
/// kryptert kopi fra `ekorn sikre`.
#[test]
fn et_aar_sikret_til_lagringsstedene_er_sikret_i_statusen() {
    let m = miljo();
    assert!(!lager::er_sikret(&m.rot, &m.oppsett, 2025, dag(I_DAG)));
    med_mapper(&m, &["usb", "nas", "jotta"]);
    sikre(&m, 2025);
    assert!(lager::er_sikret(&m.rot, &m.oppsett, 2025, dag(I_DAG)));
    // Uten lagringssteder i oppsettet teller ikke lista.
    let tom = Oppsett { mappe: m.base.join("annen"), nokkel: m.base.join("annen/nokkel.txt") };
    assert!(!lager::er_sikret(&m.rot, &tom, 2025, dag(I_DAG)));
}

/// Gjenopprettingsarket følger språket: en eier som bruker Ekorn på engelsk får det på engelsk.
#[test]
fn gjenopprettingsarket_paa_engelsk() {
    let m = miljo();
    med_mapper(&m, &["usb", "nas", "jotta"]);
    sikre(&m, 2025);
    let til = m.base.join("ark-en");
    fs::create_dir_all(&til).unwrap();
    let fil = ekorn_core::sprak::med(ekorn_core::sprak::Sprak::En, || lager::gjenopprettingsark(&m.rot, &m.oppsett, I_DAG, Some(&til))).unwrap();
    let ark = fs::read_to_string(&fil).unwrap();
    assert!(ark.contains("# Recovery sheet for") && ark.contains("Your key") && ark.contains("age -d -i nokkel.txt") && ark.contains(&m.eier_hemmelig), "{ark}");
    assert!(!ark.contains("Hente et år") && !ark.contains("Nøkkelen din"), "{ark}");
}

#[test]
fn en_mappe_paa_samme_disk_som_regnskapet_gir_beskjed() {
    let m = miljo();
    for mappe in ["kopier", "Jottacloud"] {
        fs::create_dir_all(m.base.join(mappe)).unwrap();
    }
    let ny = |navn: &str, mappe: &str| Plass { navn: navn.into(), slag: Slag::Mappe { sti: m.base.join(mappe) }, land: "NO".into(), drift: String::new() };
    let svar = |p: Plass| lager::legg_til(&m.rot, &m.oppsett, p, None, I_DAG).unwrap().join("\n");
    assert!(svar(ny("kopier", "kopier")).contains("samme disk som regnskapet"));
    assert!(!svar(ny("jotta", "Jottacloud")).contains("samme disk"));
}
