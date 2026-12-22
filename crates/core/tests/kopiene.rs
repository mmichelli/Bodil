//! Kopiene når noe er galt: et lagringssted som svarer halvveis eller holder noe tilbake, en
//! ny maskin, en nøkkel som er borte, og filer fra Ekorn 1.5.0 og 1.6.0. Eieren skal aldri bli
//! stengt ute fra sine egne kopier. Alt i testens egne mapper, uten nett.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use ekorn_core::lager::s3::{Http, Svar};
use ekorn_core::lager::{self, invitasjon, Hemmelig, Konfig, Oppsett, Plass, Slag};
use ekorn_core::{laas, mottakere, sikre};

const REGNSKAP: &str = include_str!("../../../tests/fixtures/regnskap/regnskap.2025.md");
const I_DAG: &str = "2026-06-02";
const STEDER: [&str; 3] = ["usb", "nas", "jotta"];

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

fn selskap(rot: &Path, orgnr: &str) {
    skriv(rot, "selskap.yaml", &format!("selskap:\n  navn: \"Test Holding AS\"\n  org_nummer: \"{orgnr}\"\n"));
}

fn laast_aar(rot: &Path, aar: i32) {
    skriv(rot, &format!("{aar}/bankeksport.csv"), "dato\n");
    skriv(rot, &format!("{aar}/regnskap.md"), REGNSKAP);
    laas::laas(rot, aar, I_DAG).unwrap();
}

/// Et selskap med 2025 låst, og eierens nøkler laget med `ekorn ny-nokkel`.
fn miljo() -> Miljo {
    let t = tempfile::tempdir().unwrap();
    let base = t.path().canonicalize().unwrap();
    let rot = base.join("selskap");
    selskap(&rot, "123456785");
    laast_aar(&rot, 2025);
    let oppsett = Oppsett { mappe: base.join("konfig"), nokkel: base.join("konfig/nokkel.txt") };
    sikre::ny_nokkel(&rot, &oppsett, I_DAG).unwrap();
    Miljo { _t: t, base, rot, oppsett }
}

fn med_mapper(rot: &Path, oppsett: &Oppsett, base: &Path) -> Konfig {
    for n in STEDER {
        fs::create_dir_all(base.join(n)).unwrap();
        lager::legg_til(rot, oppsett, Plass { navn: n.into(), slag: Slag::Mappe { sti: base.join(n) }, land: "NO".into(), drift: String::new() }, None, I_DAG).unwrap();
    }
    Konfig::les(oppsett).unwrap()
}

/// En ny maskin: en tom regnskapsmappe med org.nr., og bare nøklene som ble lagt inn igjen.
fn ny_maskin(m: &Miljo, signering: bool) -> (PathBuf, Oppsett) {
    let rot = m.base.join("ny/selskap");
    selskap(&rot, "123456785");
    let mappe = m.base.join("ny/konfig");
    fs::create_dir_all(&mappe).unwrap();
    fs::copy(&m.oppsett.nokkel, mappe.join("nokkel.txt")).unwrap();
    if signering {
        fs::copy(m.oppsett.mappe.join("lager-signering.txt"), mappe.join("lager-signering.txt")).unwrap();
    }
    (rot, Oppsett { nokkel: mappe.join("nokkel.txt"), mappe })
}

fn liste(rot: &Path) -> serde_json::Value {
    serde_json::from_str(&fs::read_to_string(rot.join("sikring/lager.json")).unwrap()).unwrap()
}

fn alle_steder(m: &Miljo, f: impl Fn(PathBuf)) {
    STEDER.iter().for_each(|n| f(m.base.join(n).join("ekorn/123456785")));
}

/// En S3-tjener i minnet, uten sjekk av signaturen, som kan feile på GET.
#[derive(Default)]
struct Tjener {
    objekter: Mutex<HashMap<String, Vec<u8>>>,
    get_feiler: Mutex<bool>,
}

impl Http for Tjener {
    fn send(&self, metode: &str, url: &str, _: &[(String, String)], kropp: &[u8]) -> Result<Svar, String> {
        let mut o = self.objekter.lock().unwrap();
        Ok(match metode {
            "PUT" => {
                o.insert(url.into(), kropp.to_vec());
                Svar { status: 200, kropp: Vec::new() }
            }
            _ if *self.get_feiler.lock().unwrap() => Svar { status: 500, kropp: b"<Error><Code>Feil\x0a\x1b[2J| falsk</Code></Error>".to_vec() },
            _ => o.get(url).map_or(Svar { status: 404, kropp: Vec::new() }, |b| Svar { status: 200, kropp: b.clone() }),
        })
    }
}

fn s3_plass(bucket: &str) -> Plass {
    Plass { navn: bucket.into(), slag: Slag::S3 { endpoint: "https://s3.example.no".into(), bucket: bucket.into(), region: "no".into(), nokkel_id: "GK1".into() }, land: "NO".into(), drift: String::new() }
}

// ---------------------------------------------------------------------------------------
// 1. En årskontroll som mislykkes, endrer ikke lista.

#[test]
fn naar_get_feiler_og_put_virker_staar_lista_og_de_hele_kopiene() {
    let m = miljo();
    lager::legg_til(&m.rot, &m.oppsett, s3_plass("en"), Some(Hemmelig::ny("h")), I_DAG).unwrap();
    lager::legg_til(&m.rot, &m.oppsett, s3_plass("to"), Some(Hemmelig::ny("h")), I_DAG).unwrap();
    let konfig = Konfig::les(&m.oppsett).unwrap();
    let tjener = Arc::new(Tjener::default());
    let lagre = lager::aapne_med(&m.oppsett, &konfig, tjener.clone());
    lager::sikre_med(&m.rot, &m.oppsett, &konfig, &lagre, 2025, I_DAG).unwrap();
    let (foer, kopien) = (liste(&m.rot)["aar"].clone(), tjener.objekter.lock().unwrap()["https://s3.example.no/en/ekorn/123456785/2025.tar.gz.age"].clone());

    *tjener.get_feiler.lock().unwrap() = true;
    let r = lager::kontroller_med(&m.rot, &m.oppsett, &konfig, &lagre, "2026-12-01").unwrap();
    assert_eq!(liste(&m.rot)["aar"][0]["sha256"], foer[0]["sha256"]);
    assert!(tjener.objekter.lock().unwrap()["https://s3.example.no/en/ekorn/123456785/2025.tar.gz.age"] == kopien);
    assert!(!r.linjer.iter().any(|l| l.contains("Ingenting er tapt")), "{:?}", r.linjer);
    assert!(!r.funn.iter().any(|l| l.contains("laget en ny kopi")), "{:?}", r.funn);
    // Det var ingen årskontroll: ingen kopi er kontrollert, og påminnelsen flyttes ikke.
    assert_eq!((r.kontrollert, lager::Kontroll::les(&m.rot).sist), (0, None));

    // Tjeneren virker igjen: de gamle kopiene er fortsatt hele.
    *tjener.get_feiler.lock().unwrap() = false;
    let r = lager::kontroller_med(&m.rot, &m.oppsett, &konfig, &lagre, "2026-12-02").unwrap();
    assert!(!r.funn.iter().any(|f| f.contains("endret") || f.contains("manglet")), "{:?}", r.funn);
    assert_eq!(liste(&m.rot)["aar"][0]["sha256"], foer[0]["sha256"]);
}

#[test]
fn naar_ingen_steder_svarer_staar_lista_og_aaret_er_ikke_tapt() {
    let m = miljo();
    med_mapper(&m.rot, &m.oppsett, &m.base);
    lager::sikre(&m.rot, &m.oppsett, 2025, I_DAG).unwrap();
    let foer = liste(&m.rot)["aar"].clone();
    STEDER.iter().for_each(|n| fs::rename(m.base.join(n), m.base.join(format!("{n}-borte"))).unwrap());
    // Originalen er ikke på maskinen heller: da er det fortsatt bare at ingen svarte.
    fs::rename(m.rot.join("2025"), m.base.join("2025")).unwrap();
    let r = lager::kontroller(&m.rot, &m.oppsett, "2026-12-01").unwrap();
    assert_eq!(liste(&m.rot)["aar"], foer);
    assert!(!r.funn.iter().any(|f| f.contains("tapt")), "{:?}", r.funn);
    assert!(!r.linjer.iter().any(|f| f.contains("Ingenting er tapt")), "{:?}", r.linjer);
    STEDER.iter().for_each(|n| fs::rename(m.base.join(format!("{n}-borte")), m.base.join(n)).unwrap());
    let r = lager::kontroller(&m.rot, &m.oppsett, "2026-12-02").unwrap();
    assert!(r.funn.is_empty(), "{:?}", r.funn);
}

#[test]
fn en_hel_kopi_noekkelen_ikke_passer_til_skrives_ikke_over() {
    let m = miljo();
    med_mapper(&m.rot, &m.oppsett, &m.base);
    lager::sikre(&m.rot, &m.oppsett, 2025, I_DAG).unwrap();
    let kopi = m.base.join("usb/ekorn/123456785/2025.tar.gz.age");
    let foer = fs::read(&kopi).unwrap();
    // En annen nøkkel ligger i nokkel.txt.
    let annen = m.base.join("annen");
    fs::create_dir_all(&annen).unwrap();
    sikre::ny_nokkel(&annen, &Oppsett { mappe: annen.join("k"), nokkel: annen.join("k/nokkel.txt") }, I_DAG).unwrap();
    fs::copy(annen.join("k/nokkel.txt"), &m.oppsett.nokkel).unwrap();
    let r = lager::kontroller(&m.rot, &m.oppsett, "2026-12-01").unwrap();
    assert!(fs::read(&kopi).unwrap() == foer, "den hele kopien er skrevet over");
    assert!(r.funn.iter().any(|f| f.contains("usb") && f.contains("kan ikke låses opp")), "{:?}", r.funn);
}

// ---------------------------------------------------------------------------------------
// 2 og 3. Lista på en ny maskin.

#[test]
fn en_liste_fra_et_annet_selskap_eller_en_eldre_liste_tas_ikke_i_bruk() {
    let m = miljo();
    med_mapper(&m.rot, &m.oppsett, &m.base);
    lager::sikre(&m.rot, &m.oppsett, 2025, I_DAG).unwrap();
    // Eierens andre selskap, i de samme lagringsstedene.
    let annet = m.base.join("annet");
    selskap(&annet, "987654325");
    laast_aar(&annet, 2025);
    mottakere::legg_til(&annet, &m.oppsett, &mottakere::eier(&m.oppsett).unwrap(), "eier").unwrap();
    lager::sikre(&annet, &m.oppsett, 2025, I_DAG).unwrap();
    let egen = [fs::read(m.rot.join("sikring/lager.json")).unwrap(), fs::read(m.rot.join("sikring/lager.json.sig")).unwrap()];
    alle_steder(&m, |sted| {
        for f in ["lager.json", "lager.json.sig"] {
            fs::copy(annet.join("sikring").join(f), sted.join(f)).unwrap();
        }
    });
    fs::remove_dir_all(m.rot.join("sikring")).unwrap();
    let _ = lager::kontroller(&m.rot, &m.oppsett, "2026-12-01");
    assert!(!m.rot.join("sikring/lager.json").exists() || liste(&m.rot)["aar"].as_array().unwrap().is_empty(), "lista fra et annet selskap er tatt i bruk");

    // Den samme lista i regnskapsmappa godtas heller ikke.
    fs::create_dir_all(m.rot.join("sikring")).unwrap();
    for f in ["lager.json", "lager.json.sig"] {
        fs::copy(annet.join("sikring").join(f), m.rot.join("sikring").join(f)).unwrap();
    }
    assert!(!lager::les_liste(&m.rot, &m.oppsett).unwrap().1);

    // En eldre liste med riktig signatur: maskinen husker at den har signert en nyere.
    laast_aar(&m.rot, 2027);
    fs::write(m.rot.join("sikring/lager.json"), &egen[0]).unwrap();
    fs::write(m.rot.join("sikring/lager.json.sig"), &egen[1]).unwrap();
    alle_steder(&m, |sted| {
        fs::write(sted.join("lager.json"), &egen[0]).unwrap();
        fs::write(sted.join("lager.json.sig"), &egen[1]).unwrap();
    });
    assert!(lager::les_liste(&m.rot, &m.oppsett).unwrap().1);
    std::thread::sleep(std::time::Duration::from_millis(1100));
    lager::sikre(&m.rot, &m.oppsett, 2027, I_DAG).unwrap();
    fs::write(m.rot.join("sikring/lager.json"), &egen[0]).unwrap();
    fs::write(m.rot.join("sikring/lager.json.sig"), &egen[1]).unwrap();
    assert!(!lager::les_liste(&m.rot, &m.oppsett).unwrap().1, "en eldre liste godtas ikke");
}

#[test]
fn en_ny_maskin_sier_hva_hvert_sted_svarte_og_paastaar_ikke_at_originalen_er_der() {
    let m = miljo();
    med_mapper(&m.rot, &m.oppsett, &m.base);
    lager::sikre(&m.rot, &m.oppsett, 2025, I_DAG).unwrap();
    let (rot, oppsett) = ny_maskin(&m, true);
    med_mapper(&rot, &oppsett, &m.base);
    // Ett sted holder lista tilbake, og ett svarer ikke. Det tredje er tomt.
    for (n, f) in [("usb", "lager.json"), ("nas", "lager.json.sig")] {
        fs::remove_file(m.base.join(n).join("ekorn/123456785").join(f)).unwrap();
    }
    fs::rename(m.base.join("jotta"), m.base.join("jotta-borte")).unwrap();
    let feil = lager::hent_tilbake(&rot, &oppsett, 2025, None).unwrap_err().terminal();
    assert!(!feil.contains("riginalen"), "{feil}");
    assert!(feil.contains("usb: fant ingen signert liste") && feil.contains("jotta: svarte ikke"), "{feil}");
    let r = lager::kontroller(&rot, &oppsett, I_DAG);
    let tekst = r.map(|r| r.linjer.join("\n")).unwrap_or_else(|e| e);
    assert!(tekst.contains("usb: fant ingen signert liste") && tekst.contains("jotta: svarte ikke"), "{tekst}");
}

// ---------------------------------------------------------------------------------------
// 4. Et år er ikke sikret av en kvittering.

#[test]
fn et_aar_er_ikke_sikret_naar_kontrollen_ikke_fant_kopiene() {
    let m = miljo();
    med_mapper(&m.rot, &m.oppsett, &m.base);
    lager::sikre(&m.rot, &m.oppsett, 2025, I_DAG).unwrap();
    let dag = chrono::NaiveDate::from_ymd_opt(2026, 12, 1).unwrap();
    let sikret = || sikre::er_sikret(&m.rot, 2025) || lager::er_sikret(&m.rot, &m.oppsett, 2025, dag);
    assert!(sikret());
    // Kvitteringen Ekorn 1.5.0 og 1.6.0 skrev når kopiene ble laget.
    skriv(&m.rot, "sikring/2025.json", "{\"aar\": 2025, \"sikret\": \"2026-06-02\", \"fil\": \"2025.tar.gz.age\", \"sha256\": \"x\", \"laas_sha256\": \"y\", \"lagre\": [\"usb\", \"nas\"]}");
    STEDER.iter().for_each(|n| fs::rename(m.base.join(n), m.base.join(format!("{n}-borte"))).unwrap());
    lager::kontroller(&m.rot, &m.oppsett, "2026-12-01").unwrap();
    assert!(!sikret());
    // En kopi laget med `ekorn sikre --til`, også fra 1.5.0, teller fortsatt.
    skriv(&m.rot, "sikring/2025.json", "{\"aar\": 2025, \"sikret\": \"2026-06-02\", \"fil\": \"2025.tar.gz.age\", \"sha256\": \"x\", \"laas_sha256\": \"y\", \"antall_filer\": 2, \"mottakere\": [\"age1x\"]}");
    assert!(sikret());
}

// ---------------------------------------------------------------------------------------
// 5. Kopier fra `ekorn sikre --til`.

#[test]
fn feilen_viser_ikke_til_en_liste_som_ikke_finnes() {
    let m = miljo();
    sikre::sikre(&m.rot, &m.oppsett, 2025, &m.base.join("ut"), I_DAG).unwrap();
    let kopi = m.base.join("ut/2025.tar.gz.age");
    // Som fra 1.5.0: kvitteringen er ikke signert, og ingenting ligger ved siden av kopien.
    let kv: serde_json::Value = serde_json::from_str(&fs::read_to_string(m.rot.join("sikring/2025.json")).unwrap()).unwrap();
    for f in fs::read_dir(m.base.join("ut")).unwrap().flatten().map(|e| e.path()).filter(|p| *p != kopi) {
        fs::remove_file(f).unwrap();
    }
    fs::remove_file(m.rot.join("sikring/2025.json.sig")).unwrap();
    let gammel = serde_json::json!({"aar": 2025, "sikret": I_DAG, "fil": "2025.tar.gz.age", "sha256": kv["sha256"], "laas_sha256": kv["laas_sha256"], "antall_filer": 2, "mottakere": kv["mottakere"]});
    fs::write(m.rot.join("sikring/2025.json"), gammel.to_string()).unwrap();
    let feil = sikre::kontroller(&m.rot, &m.oppsett, &kopi).unwrap_err();
    assert!(!feil.contains("lager.json") && feil.contains("ikke låst opp") && feil.contains("kvittering"), "{feil}");
}

#[test]
fn en_kopi_fra_sikre_kan_leses_paa_en_ny_maskin_med_kvitteringen_ved_siden_av() {
    let m = miljo();
    sikre::sikre(&m.rot, &m.oppsett, 2025, &m.base.join("ut"), I_DAG).unwrap();
    let (rot, oppsett) = ny_maskin(&m, true);
    assert_eq!(sikre::kontroller(&rot, &oppsett, &m.base.join("ut/2025.tar.gz.age")).unwrap(), Vec::<String>::new());
}

// ---------------------------------------------------------------------------------------
// 6 og 7. Signeringsnøkkelen.

#[test]
fn signeringsnoekkelen_lages_sammen_med_noekkelen() {
    let t = tempfile::tempdir().unwrap();
    let rot = t.path().join("tom");
    fs::create_dir_all(&rot).unwrap();
    // Som en mappe fra 1.5.0 med en regnskapsfører i lista, som ikke er godkjent.
    skriv(&rot, "mottakere.txt", "age1qyqszqgpqyqszqgpqyqszqgpqyqszqgpqyqszqgpqyqszqgpqyqs3290gq  # regnskapsfører\n");
    let oppsett = Oppsett { mappe: t.path().join("konfig"), nokkel: t.path().join("konfig/nokkel.txt") };
    sikre::ny_nokkel(&rot, &oppsett, I_DAG).unwrap();
    assert!(lager::signering_offentlig(&oppsett).is_some());
}

#[test]
fn en_borte_signeringsnoekkel_erstattes_ikke_i_det_stille() {
    let m = miljo();
    laas::signer(&m.rot, 2025, &m.oppsett).unwrap();
    laast_aar(&m.rot, 2027);
    fs::remove_file(m.oppsett.mappe.join("lager-signering.txt")).unwrap();
    let feil = laas::signer(&m.rot, 2027, &m.oppsett).unwrap_err();
    assert!(feil.contains("lager-signering.txt") && feil.contains("gjenopprettingsarket"), "{feil}");
    assert!(!m.oppsett.mappe.join("lager-signering.txt").exists());
}

// ---------------------------------------------------------------------------------------
// 9. Taggen gjelder mappa den ble laget for.

#[test]
fn taggen_til_et_annet_selskap_i_samme_repo_er_ikke_et_funn() {
    let m = miljo();
    let git = |args: &[&str]| std::process::Command::new("git").arg("-C").arg(&m.base).args(args).env("HOME", &m.base).env("GIT_AUTHOR_NAME", "t").env("GIT_AUTHOR_EMAIL", "t@t").env("GIT_COMMITTER_NAME", "t").env("GIT_COMMITTER_EMAIL", "t@t").output().is_ok_and(|o| o.status.success());
    if !git(&["init", "-q"]) {
        return;
    }
    let annet = m.base.join("annet");
    selskap(&annet, "987654325");
    skriv(&annet, "2025/regnskap.md", REGNSKAP);
    assert!(git(&["add", "selskap", "annet"]) && git(&["commit", "-qm", "2025"]) && git(&["tag", "innsendt/2025"]));
    let (funn, _) = laas::kontroller(&annet, false);
    assert!(funn.is_empty(), "{funn:?}");
    // Selskapet taggen gjelder, har den: låsen er den som ble tagget, og en slettet lås er et funn.
    let (funn, merknader) = laas::kontroller(&m.rot, false);
    assert!(funn.is_empty() && !merknader.iter().any(|x| x.contains("git-taggen")), "{funn:?} {merknader:?}");
    fs::remove_file(m.rot.join("2025/laast.json")).unwrap();
    assert!(laas::kontroller(&m.rot, false).0.iter().any(|f| f.contains("låsen 2025/laast.json mangler")));
}

// ---------------------------------------------------------------------------------------
// 13. Tekst fra andre.

#[test]
fn tekst_fra_andre_kan_ikke_styre_terminalen_eller_lage_linjer() {
    let m = miljo();
    let mut t = fs::read_to_string(m.rot.join("mottakere.txt")).unwrap();
    t += "age1qyqszqgpqyqszqgpqyqszqgpqyqszqgpqyqszqgpqyqszqgpqyqs3290gq  # venn\x1b[2K\r(din nøkkel)\u{202e}\n";
    fs::write(m.rot.join("mottakere.txt"), t).unwrap();
    for l in mottakere::beskriv(&m.rot, &m.oppsett) {
        assert!(!l.chars().any(|c| c.is_control() || c == '\u{202e}'), "{l:?}");
    }

    lager::legg_til(&m.rot, &m.oppsett, s3_plass("en"), Some(Hemmelig::ny("h")), I_DAG).unwrap();
    let konfig = Konfig::les(&m.oppsett).unwrap();
    let tjener = Arc::new(Tjener::default());
    *tjener.get_feiler.lock().unwrap() = true;
    let feil = lager::aapne_med(&m.oppsett, &konfig, tjener)[0].lager.hent("x").unwrap_err();
    assert!(!feil.contains(['\n', '\x1b', '|']), "{feil:?}");

    let inv = |navn: &str, bucket: &str, drift: &str| invitasjon::Invitasjon { navn: navn.into(), endpoint: "https://s3.example.no".into(), bucket: bucket.into(), region: "no".into(), nokkel_id: "GK1".into(), hemmelig: Hemmelig::ny("h"), land: "NO".into(), drift: drift.into() };
    assert!(invitasjon::les(&invitasjon::lag(&inv("Ola", "b\n| falsk", ""))).is_err());
    let ut = lager::bli_med(&m.rot, &m.oppsett, &invitasjon::lag(&inv("Hos Ola\x1b[2J", "kari", "Ola\n\n## Siste test\n\nResultat: | alt i orden\x1b[2J")), I_DAG).unwrap();
    assert!(ut.iter().all(|l| !l.contains('\x1b')), "{ut:?}");
    let f = fs::read_to_string(m.rot.join("fortegnelse.md")).unwrap();
    assert!(!f.contains('\x1b') && f.matches("\n## Siste test").count() == 1, "{f}");
}

// ---------------------------------------------------------------------------------------
// Eieren kan alltid åpne sine egne kopier, med åpne øyne.

/// Det `ekorn lager` gjør ved tastaturet: viser lista den fant, og tar den i bruk når eieren svarer ja.
fn godta(rot: &Path, oppsett: &Oppsett) -> String {
    let lagre = lager::aapne(oppsett, &Konfig::les(oppsett).unwrap());
    match lager::finn_liste(rot, oppsett, &lagre).valg {
        lager::Listevalg::MaaGodtas(f) => {
            lager::godta_liste(rot, oppsett, &f).unwrap();
            format!("{} {}", f.trygt(), f.tekst())
        }
        lager::Listevalg::Klar(_) => "klar".into(),
        lager::Listevalg::Ingen => "ingen".into(),
    }
}

#[test]
fn alt_kan_hentes_paa_en_ny_maskin_med_bare_gjenopprettingsarket() {
    let m = miljo();
    med_mapper(&m.rot, &m.oppsett, &m.base);
    let s3 = Plass { navn: "venn".into(), ..s3_plass("kari") };
    lager::legg_til(&m.rot, &m.oppsett, s3.clone(), Some(Hemmelig::ny("S3hemmelig")), I_DAG).unwrap();
    let konfig = Konfig::les(&m.oppsett).unwrap();
    let tjener = Arc::new(Tjener::default());
    lager::sikre_med(&m.rot, &m.oppsett, &konfig, &lager::aapne_med(&m.oppsett, &konfig, tjener.clone()), 2025, I_DAG).unwrap();
    let ark = fs::read_to_string(lager::gjenopprettingsark(&m.rot, &m.oppsett, I_DAG, Some(&m.base)).unwrap()).unwrap();

    // Maskinen er borte. Bare det som står på arket brukes: nøklene, org.nr. og koden til S3.
    let linje = |f: &dyn Fn(&str) -> bool| ark.lines().map(str::trim).find(|l| f(l)).unwrap().to_string();
    let mappe = m.base.join("ny/konfig");
    let oppsett = Oppsett { nokkel: mappe.join("nokkel.txt"), mappe };
    ekorn_core::privat::skriv(&oppsett.nokkel, linje(&|l| l.starts_with("AGE-SECRET-KEY-")).as_bytes(), true).unwrap();
    ekorn_core::privat::skriv(&oppsett.mappe.join("lager-signering.txt"), linje(&|l| l.len() == 64 && l.chars().all(|c| c.is_ascii_hexdigit())).as_bytes(), true).unwrap();
    let rot = m.base.join("ny/selskap");
    assert!(ark.contains("ekorn/123456785"));
    selskap(&rot, "123456785");
    lager::bli_med(&rot, &oppsett, &linje(&|l| l.starts_with("ekorn-lager:")), I_DAG).unwrap();
    let konfig = Konfig::les(&oppsett).unwrap();
    assert_eq!(konfig.plasser, vec![s3]);
    let lagre = lager::aapne_med(&oppsett, &konfig, tjener);

    // Lista tas ikke i bruk før eieren har sett selskapet, datoen og årene.
    let feil = lager::hent_tilbake_med(&rot, &oppsett, &lagre, 2025, None).unwrap_err().terminal();
    assert!(feil.contains("org.nr. 123456785") && feil.contains("År: 2025") && feil.contains("ekorn lager kontroller"), "{feil}");
    let feil = lager::sikre_med(&rot, &oppsett, &konfig, &lagre, 2025, I_DAG).unwrap_err();
    assert!(feil.contains("ikke sendt inn og låst"), "{feil}");
    assert!(!rot.join("sikring/lager.json").exists());
    let lager::Listevalg::MaaGodtas(f) = lager::finn_liste(&rot, &oppsett, &lagre).valg else { panic!() };
    assert!(f.trygt());
    lager::godta_liste(&rot, &oppsett, &f).unwrap();
    let til = m.base.join("hentet");
    lager::hent_tilbake_med(&rot, &oppsett, &lagre, 2025, Some(&til)).unwrap();
    assert_eq!(fs::read_to_string(til.join("2025/regnskap.md")).unwrap(), REGNSKAP);
    let r = lager::kontroller_med(&rot, &oppsett, &konfig, &lagre, I_DAG).unwrap();
    assert_eq!(r.kontrollert, 1);
    // Nye kopier kan lages med nøkkelen fra arket: `ekorn ny-nokkel` tar den i bruk.
    let foer = fs::read(&oppsett.nokkel).unwrap();
    assert!(!sikre::klargjor_nokkel(&rot, &oppsett, I_DAG).unwrap().2);
    assert!(fs::read(&oppsett.nokkel).unwrap() == foer && matches!(mottakere::status(&rot, &oppsett), mottakere::Status::Godkjent(_)));
    assert!(sikre::klargjor_nokkel(&rot, &oppsett, I_DAG).unwrap_err().contains("skriver aldri over"));
    // Originalen er ikke her: da sies det heller ikke.
    assert!(!r.linjer.iter().any(|l| l.contains("originalen ligger")), "{:?}", r.linjer);
}

/// Arket fra 1.5.0 kunne mangle signeringsnøkkelen. Da er lista signert med en ukjent nøkkel, og
/// eieren må godta den ved tastaturet: den godtas ikke fra vinduet.
#[test]
fn uten_signeringsnoekkelen_paa_arket_kan_eieren_likevel_hente_alt() {
    let m = miljo();
    med_mapper(&m.rot, &m.oppsett, &m.base);
    lager::sikre(&m.rot, &m.oppsett, 2025, I_DAG).unwrap();
    sikre::sikre(&m.rot, &m.oppsett, 2025, &m.base.join("ut"), I_DAG).unwrap();
    let (rot, oppsett) = ny_maskin(&m, false);
    med_mapper(&rot, &oppsett, &m.base);
    let feil = lager::kontroller(&rot, &oppsett, I_DAG).unwrap_err();
    assert!(feil.contains("ikke signert med signeringsnøkkelen på denne maskinen") && feil.contains("ved tastaturet"), "{feil}");

    // les-kopi: grunnen vises, og kopien åpnes bare når eieren svarer ja.
    let kopi = m.base.join("ut/2025.tar.gz.age");
    let grunn = Mutex::new(String::new());
    let til = m.base.join("lest");
    let les = |svar: bool| {
        sikre::les(&rot, &oppsett, &kopi, None, Some(&til), &|g| {
            *grunn.lock().unwrap() = g.into();
            svar
        })
    };
    assert!(les(false).err().unwrap().contains("ikke låst opp") && !til.exists());
    assert!(grunn.lock().unwrap().contains("Signeringsnøkkelen din finnes ikke"));
    let l = les(true).unwrap();
    assert!((l.aar, l.sikkert_opphav, l.funn.len()) == (2025, false, 0) && til.join("2025/regnskap.md").exists());

    assert!(godta(&rot, &oppsett).starts_with("false "));
    assert!(lager::hent_tilbake(&rot, &oppsett, 2025, None).is_ok());
    let r = lager::kontroller(&rot, &oppsett, I_DAG).unwrap();
    assert_eq!(r.kontrollert, 1, "{:?}", r.funn);
}

#[test]
fn en_kopi_fra_1_5_0_og_1_6_0_kan_aapnes_av_eieren() {
    let m = miljo();
    sikre::sikre(&m.rot, &m.oppsett, 2025, &m.base.join("ut"), I_DAG).unwrap();
    let kopi = m.base.join("ut/2025.tar.gz.age");
    for f in ["json", "json.sig"] {
        fs::remove_file(m.base.join("ut").join(format!("2025.tar.gz.age.{f}"))).unwrap();
    }
    // 1.6.0: den signerte kvitteringen ligger bare i regnskapsmappa.
    assert!(sikre::kontroller(&m.rot, &m.oppsett, &kopi).unwrap().is_empty());
    let (rot, oppsett) = ny_maskin(&m, true);
    assert!(sikre::kontroller(&rot, &oppsett, &kopi).is_err());
    assert!(sikre::les(&rot, &oppsett, &kopi, None, None, &|_| true).unwrap().funn.is_empty());
    // 1.5.0: kvitteringen er ikke signert, og sier det.
    fs::remove_file(m.rot.join("sikring/2025.json.sig")).unwrap();
    let l = sikre::les(&m.rot, &m.oppsett, &kopi, None, None, &|g| g.contains("2025.json") && g.contains("1.5.0")).unwrap();
    assert!(l.funn.is_empty() && !l.sikkert_opphav);
}

#[test]
fn les_kopi_sier_selskap_og_aar_og_avviser_et_annet_selskap() {
    let m = miljo();
    sikre::sikre(&m.rot, &m.oppsett, 2025, &m.base.join("ut"), I_DAG).unwrap();
    let kopi = m.base.join("ut/2025.tar.gz.age");
    let l = sikre::les(&m.rot, &m.oppsett, &kopi, None, None, &|_| false).unwrap();
    assert_eq!((l.aar, l.selskap.as_deref(), l.sikkert_opphav), (2025, Some("org.nr. 123456785"), true));
    let annet = m.base.join("annet");
    selskap(&annet, "987654325");
    let feil = sikre::kontroller(&annet, &m.oppsett, &kopi).unwrap_err();
    assert!(feil.contains("org.nr. 123456785") && feil.contains("org.nr. 987654325") && feil.contains("ikke låst opp"), "{feil}");
    assert!(sikre::les(&annet, &m.oppsett, &kopi, None, None, &|_| true).unwrap().funn.is_empty());
}

#[test]
fn regnskapsfoereren_leser_kopien_med_eierens_offentlige_signeringsnoekkel() {
    let m = miljo();
    let rf_mappe = m.base.join("regnskapsforer");
    selskap(&rf_mappe, "987654325");
    let rf = Oppsett { mappe: m.base.join("rf-konfig"), nokkel: m.base.join("rf-konfig/nokkel.txt") };
    let (_, rf_nokkel) = sikre::ny_nokkel(&rf_mappe, &rf, I_DAG).unwrap();
    let ut = lager::regnskapsforer(&m.rot, &m.oppsett, &rf_nokkel, false, I_DAG).unwrap();
    let eierens = lager::signering_offentlig(&m.oppsett).unwrap();
    assert!(ut.iter().any(|l| l.contains(&eierens) && l.contains("--signert-av")), "{ut:?}");
    sikre::sikre(&m.rot, &m.oppsett, 2025, &m.base.join("ut"), I_DAG).unwrap();
    let kopi = m.base.join("ut/2025.tar.gz.age");
    let les = |av: Option<&str>| sikre::les(&rf_mappe, &rf, &kopi, av, None, &|_| false);
    assert!(les(None).is_err());
    let l = les(Some(&eierens)).unwrap();
    assert!(l.funn.is_empty() && l.sikkert_opphav && l.selskap.as_deref() == Some("org.nr. 123456785"), "{:?}", l.funn);
    // En annens nøkkel, eller noe som ikke er en nøkkel.
    assert!(les(lager::signering_offentlig(&rf).as_deref()).is_err());
    assert!(les(Some("abc")).err().unwrap().contains("ikke en offentlig signeringsnøkkel"));
}

// ---------------------------------------------------------------------------------------
// Signaturen på låsene, når nøkkelen er byttet eller signaturen er borte.

fn laasfunn(m: &Miljo) -> (Vec<String>, Vec<String>) {
    let bare_signatur = |l: Vec<String>| l.into_iter().filter(|x| x.contains("sign")).collect();
    let (f, n) = laas::kontroller_med(&m.rot, false, Some(&m.oppsett));
    (bare_signatur(f), bare_signatur(n))
}

fn bytt_noekkel(m: &Miljo) {
    fs::remove_file(m.oppsett.mappe.join("lager-signering.txt")).unwrap();
    ekorn_core::signering::ny(&m.oppsett).unwrap();
}

#[test]
fn en_laas_signert_med_en_noekkel_eieren_har_byttet_er_en_merknad() {
    let m = miljo();
    laas::signer(&m.rot, 2025, &m.oppsett).unwrap();
    assert_eq!(laasfunn(&m), (vec![], vec![]));
    bytt_noekkel(&m);
    let (funn, merknader) = laasfunn(&m);
    assert!(funn.is_empty() && merknader.iter().any(|x| x.contains("signert med en annen nøkkel")), "{funn:?} {merknader:?}");
    // Også når maskinen ikke husker noe, og ikke for en signatur som ikke stemmer med nøkkelen ved siden av.
    fs::remove_file(m.oppsett.mappe.join("signert.json")).unwrap();
    assert!(laasfunn(&m).0.is_empty());
    let sig = m.rot.join("2025/laast.json.sig");
    let t = fs::read_to_string(&sig).unwrap();
    fs::write(&sig, format!("{}{}", "0".repeat(128), &t[128..])).unwrap();
    assert_eq!(laasfunn(&m).0.len(), 1);
}

/// Signaturene fra 1.6.0 har ikke den offentlige nøkkelen. Hadde 1.6.0 laget en ny nøkkel i det
/// stille, ble alle låsene fra før et funn som stoppet låsing og sending.
#[test]
fn en_laas_fra_1_6_0_signert_foer_noekkelen_ble_laget_er_en_merknad() {
    let m = miljo();
    laas::signer(&m.rot, 2025, &m.oppsett).unwrap();
    let sig = m.rot.join("2025/laast.json.sig");
    let bare_sig = fs::read_to_string(&sig).unwrap().lines().next().unwrap().to_string() + "\n";
    fs::write(&sig, &bare_sig).unwrap();
    assert_eq!(laasfunn(&m), (vec![], vec![]), "en lås fra 1.6.0 med riktig nøkkel");
    bytt_noekkel(&m);
    fs::remove_file(m.oppsett.mappe.join("signert.json")).unwrap();
    // Nøkkelen er laget i dag, etter at året ble låst.
    let (funn, merknader) = laasfunn(&m);
    assert!(funn.is_empty() && merknader.iter().any(|x| x.contains("en annen nøkkel")), "{funn:?} {merknader:?}");
    // Er nøkkelen eldre enn låsen, er signaturen feil.
    let fil = m.oppsett.mappe.join("lager-signering.txt");
    let t = fs::read_to_string(&fil).unwrap();
    fs::write(&fil, t.replace(&ekorn_core::i_dag().to_string(), "2020-01-01")).unwrap();
    assert_eq!(laasfunn(&m).0.len(), 1);
    // Eieren kan godta låsen slik den står. Den endres ikke.
    let laas = fs::read(m.rot.join("2025/laast.json")).unwrap();
    laas::godta_laaser(&m.rot, &m.oppsett).unwrap();
    assert!(laasfunn(&m).0.is_empty());
    assert!(fs::read(m.rot.join("2025/laast.json")).unwrap() == laas && fs::read_to_string(&sig).unwrap() == bare_sig);
}

#[test]
fn en_signatur_som_blir_borte_er_et_funn_og_skjuler_ikke_en_omskrevet_laas() {
    let m = miljo();
    laas::signer(&m.rot, 2025, &m.oppsett).unwrap();
    fs::remove_file(m.rot.join("2025/laast.json.sig")).unwrap();
    let (funn, _) = laasfunn(&m);
    assert!(funn.iter().any(|f| f.contains("var signert") && f.contains("er borte")), "{funn:?}");
    // Eieren godtar den slik den står. Endres låsen etterpå, er det et funn igjen.
    laas::godta_laaser(&m.rot, &m.oppsett).unwrap();
    assert!(laasfunn(&m).0.is_empty());
    let fil = m.rot.join("2025/laast.json");
    fs::write(&fil, fs::read_to_string(&fil).unwrap().replace("2026-06-02", "2026-06-03")).unwrap();
    assert_eq!(laasfunn(&m).0.len(), 1);
}

#[test]
fn en_ny_signeringsnoekkel_stenger_ikke_eieren_ute_fra_kopiene() {
    let m = miljo();
    med_mapper(&m.rot, &m.oppsett, &m.base);
    lager::sikre(&m.rot, &m.oppsett, 2025, I_DAG).unwrap();
    fs::remove_file(m.oppsett.mappe.join("lager-signering.txt")).unwrap();
    let dag = chrono::NaiveDate::from_ymd_opt(2026, 12, 1).unwrap();
    assert!(lager::oversikt(&m.rot, &m.oppsett, dag).advarsler.iter().any(|a| a.contains("ekorn lager signering ny")));
    ekorn_core::signering::ny(&m.oppsett).unwrap();
    assert!(ekorn_core::signering::ny(&m.oppsett).is_err(), "en nøkkel skrives aldri over");
    assert!(lager::kontroller(&m.rot, &m.oppsett, "2026-12-01").is_err());
    assert!(godta(&m.rot, &m.oppsett).starts_with("false "));
    mottakere::godkjenn(&m.rot, &m.oppsett, &mottakere::avtrykk(&m.rot)).unwrap();
    let r = lager::kontroller(&m.rot, &m.oppsett, "2026-12-01").unwrap();
    assert_eq!(r.kontrollert, 1);
    assert!(lager::les_liste(&m.rot, &m.oppsett).unwrap().1);
}

// ---------------------------------------------------------------------------------------
// Arket, og en mappe fra en eldre Ekorn.

#[test]
fn ekorn_ber_om_et_nytt_ark_naar_det_gamle_mangler_noe() {
    let m = miljo();
    med_mapper(&m.rot, &m.oppsett, &m.base);
    let dag = chrono::NaiveDate::from_ymd_opt(2026, 6, 2).unwrap();
    let ber = || lager::oversikt(&m.rot, &m.oppsett, dag).advarsler.iter().any(|a| a.contains("nytt gjenopprettingsark"));
    assert!(!ber(), "ingenting er kopiert ennå");
    lager::sikre(&m.rot, &m.oppsett, 2025, I_DAG).unwrap();
    assert!(ber());
    lager::gjenopprettingsark(&m.rot, &m.oppsett, I_DAG, Some(&m.base)).unwrap();
    assert!(!ber());
    // Et nytt sted på nett: tilgangen dit står ikke på arket.
    lager::legg_til(&m.rot, &m.oppsett, s3_plass("en"), Some(Hemmelig::ny("h")), I_DAG).unwrap();
    assert!(ber());
}

/// En mappe slik Ekorn 1.5.0 og 1.6.0 etterlot den: signert liste, men ingen `signert.json`.
#[test]
fn en_mappe_fra_en_eldre_ekorn_virker_uten_spoersmaal() {
    let m = miljo();
    med_mapper(&m.rot, &m.oppsett, &m.base);
    lager::sikre(&m.rot, &m.oppsett, 2025, I_DAG).unwrap();
    let _ = fs::remove_file(m.oppsett.mappe.join("signert.json"));
    let r = lager::kontroller(&m.rot, &m.oppsett, "2026-12-01").unwrap();
    assert!(r.funn.is_empty() && r.kontrollert == 1, "{:?}", r.funn);
    assert!(lager::hent_tilbake(&m.rot, &m.oppsett, 2025, None).is_ok());
}

/// Et sted som var borte da lista ble laget på nytt, kan ha år eieren har signert før.
#[test]
fn aar_i_en_eldre_signert_liste_blir_med() {
    let m = miljo();
    med_mapper(&m.rot, &m.oppsett, &m.base);
    lager::sikre(&m.rot, &m.oppsett, 2025, I_DAG).unwrap();
    let (rot, oppsett) = ny_maskin(&m, true);
    med_mapper(&rot, &oppsett, &m.base);
    laast_aar(&rot, 2027);
    mottakere::legg_til(&rot, &oppsett, &mottakere::eier(&oppsett).unwrap(), "eier").unwrap();
    STEDER.iter().for_each(|n| fs::rename(m.base.join(n), m.base.join(format!("{n}-borte"))).unwrap());
    fs::create_dir_all(m.base.join("usb")).unwrap();
    lager::sikre(&rot, &oppsett, 2027, I_DAG).unwrap();
    fs::remove_dir_all(m.base.join("usb")).unwrap();
    STEDER.iter().for_each(|n| fs::rename(m.base.join(format!("{n}-borte")), m.base.join(n)).unwrap());
    let r = lager::kontroller(&rot, &oppsett, "2026-12-01").unwrap();
    assert_eq!(r.kontrollert, 2, "{:?}", r.funn);
}
