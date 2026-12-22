//! Å drive et lagringssted for venner: Ekorn snakker med Garage sitt admin-API
//! (docs/lager-drift.md). Testene kjører mot en falsk Garage med egen tilstand, og
//! `ekte_garage_*` mot en ekte Garage når `EKORN_GARAGE` peker på programmet.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use ekorn_core::lager::drift::{self, Drift};
use ekorn_core::lager::s3::{Http, Svar};
use ekorn_core::lager::{invitasjon, Hemmelig, Oppsett};
use serde_json::{json, Value};

const TOKEN: &str = "admin-token-som-aldri-vises";

#[derive(Default)]
struct Tilstand {
    bøtter: BTreeMap<String, Value>,
    nokler: BTreeMap<String, (String, String)>,
    /// bucket-id → nøkkel-id-er med lese- og skrivetilgang
    tilgang: BTreeMap<String, Vec<String>>,
    kall: Vec<String>,
    neste: u32,
    /// Feiler dette kallet (sti), med denne statusen.
    feil_paa: Option<(String, u16)>,
    helse: String,
}

#[derive(Clone, Default)]
struct FalskGarage(Arc<Mutex<Tilstand>>);

fn svar(status: u16, v: Value) -> Result<Svar, String> {
    Ok(Svar { status, kropp: v.to_string().into_bytes() })
}

impl Http for FalskGarage {
    fn send(&self, metode: &str, url: &str, hoder: &[(String, String)], kropp: &[u8]) -> Result<Svar, String> {
        let mut t = self.0.lock().unwrap();
        let rest = url.strip_prefix("https://admin.example.no/v2/").expect("bare admin-adressen");
        let (sti, sporring) = rest.split_once('?').unwrap_or((rest, ""));
        let q: BTreeMap<&str, &str> = sporring.split('&').filter_map(|p| p.split_once('=')).collect();
        t.kall.push(format!("{metode} {sti}"));
        if !hoder.iter().any(|(k, v)| k == "authorization" && v == &format!("Bearer {TOKEN}")) {
            return svar(403, json!({"code": "AccessDenied", "message": "Forbidden"}));
        }
        if t.feil_paa.as_ref().is_some_and(|(s, _)| s == sti) {
            let status = t.feil_paa.as_ref().unwrap().1;
            return svar(status, json!({"code": "InternalError", "message": "disk full"}));
        }
        let b: Value = serde_json::from_slice(kropp).unwrap_or(Value::Null);
        t.neste += 1;
        let n = t.neste;
        match (metode, sti) {
            ("GET", "GetClusterHealth") => {
                let s = if t.helse.is_empty() { "healthy".to_string() } else { t.helse.clone() };
                svar(200, json!({"status": s, "knownNodes": 1, "connectedNodes": 1, "storageNodes": 1, "storageNodesUp": 1, "partitions": 256, "partitionsQuorum": 256, "partitionsAllOk": 256}))
            }
            ("GET", "ListBuckets") => svar(200, Value::Array(t.bøtter.values().map(|b| json!({"id": b["id"], "created": "2026-12-19T10:00:00Z", "globalAliases": b["globalAliases"], "localAliases": []})).collect())),
            ("GET", "GetBucketInfo") => {
                let funnet = if let Some(a) = q.get("globalAlias") {
                    t.bøtter.values().find(|b| b["globalAliases"][0] == *a).cloned()
                } else {
                    q.get("id").and_then(|id| t.bøtter.get(*id).cloned())
                };
                match funnet {
                    None => svar(404, json!({"code": "NoSuchBucket", "message": "Bucket not found"})),
                    Some(mut b) => {
                        let id = b["id"].as_str().unwrap().to_string();
                        let keys: Vec<Value> = t.tilgang.get(&id).cloned().unwrap_or_default().iter().map(|k| json!({"accessKeyId": k, "name": t.nokler[k].0, "permissions": {"read": true, "write": true, "owner": false}, "bucketLocalAliases": []})).collect();
                        b["keys"] = Value::Array(keys);
                        svar(200, b)
                    }
                }
            }
            ("POST", "CreateBucket") => {
                let alias = b["globalAlias"].as_str().unwrap().to_string();
                if t.bøtter.values().any(|x| x["globalAliases"][0] == alias.as_str()) {
                    return svar(409, json!({"code": "BucketAlreadyExists", "message": "Bucket already exists"}));
                }
                let id = format!("b{n:062}");
                let bøtte = json!({"id": id, "created": "2026-12-19T10:00:00Z", "globalAliases": [alias], "websiteAccess": false, "keys": [], "objects": 3, "bytes": 52_428_800, "unfinishedUploads": 0, "unfinishedMultipartUploads": 0, "unfinishedMultipartUploadParts": 0, "unfinishedMultipartUploadBytes": 0, "quotas": {"maxSize": null, "maxObjects": null}});
                t.bøtter.insert(id, bøtte.clone());
                svar(200, bøtte)
            }
            ("POST", "CreateKey") => {
                let id = format!("GK{n:024}");
                let hemmelig = format!("hemmelig-{n}");
                t.nokler.insert(id.clone(), (b["name"].as_str().unwrap_or_default().to_string(), hemmelig.clone()));
                svar(200, json!({"accessKeyId": id, "name": b["name"], "expired": false, "permissions": {"createBucket": false}, "buckets": [], "secretAccessKey": hemmelig}))
            }
            ("POST", "AllowBucketKey") => {
                assert_eq!(b["permissions"], json!({"read": true, "write": true, "owner": false}), "vennen skal ikke eie bøtta");
                let (bid, kid) = (b["bucketId"].as_str().unwrap().to_string(), b["accessKeyId"].as_str().unwrap().to_string());
                t.tilgang.entry(bid.clone()).or_default().push(kid);
                svar(200, t.bøtter[&bid].clone())
            }
            ("POST", "UpdateBucket") => {
                let id = q["id"].to_string();
                let bøtte = t.bøtter.get_mut(&id).unwrap();
                bøtte["quotas"] = b["quotas"].clone();
                let kopi = bøtte.clone();
                svar(200, kopi)
            }
            ("POST", "DeleteKey") => {
                let id = q["id"].to_string();
                t.nokler.remove(&id);
                t.tilgang.values_mut().for_each(|v| v.retain(|k| k != &id));
                svar(200, json!({}))
            }
            ("POST", "DeleteBucket") => {
                let id = q["id"].to_string();
                t.bøtter.remove(&id);
                svar(200, json!({}))
            }
            _ => panic!("ukjent kall {metode} {sti}"),
        }
    }
}

struct Miljo {
    _t: tempfile::TempDir,
    oppsett: Oppsett,
    garage: FalskGarage,
}

fn drift_oppsett() -> Drift {
    Drift { navn: "Hos Ola".into(), admin: "https://admin.example.no".into(), s3: "https://s3.example.no".into(), region: "garage".into(), land: "NO".into(), kontakt: "Ola, 900 00 000".into(), kvote_mb: 1024 }
}

fn miljo() -> Miljo {
    let t = tempfile::tempdir().unwrap();
    let oppsett = Oppsett { mappe: t.path().join("konfig"), nokkel: t.path().join("konfig/nokkel.txt") };
    Miljo { _t: t, oppsett, garage: FalskGarage::default() }
}

fn tilkoblet() -> Miljo {
    let m = miljo();
    drift::koble_til(&m.oppsett, &drift_oppsett(), &Hemmelig::ny(TOKEN), &m.garage).unwrap();
    m
}

#[test]
fn tilkoblingen_sjekker_tjeneren_og_lagrer_tokenet_privat() {
    let m = miljo();
    let linjer = drift::koble_til(&m.oppsett, &drift_oppsett(), &Hemmelig::ny(TOKEN), &m.garage).unwrap();
    assert!(linjer.join(" ").contains("Hos Ola"), "{linjer:?}");
    let lagret = drift::les(&m.oppsett).unwrap().unwrap();
    assert_eq!(lagret, drift_oppsett());
    // Tokenet ligger i en egen fil bare eieren kan lese, aldri i drift.yaml.
    let yaml = std::fs::read_to_string(m.oppsett.mappe.join(drift::DRIFTFIL)).unwrap();
    assert!(!yaml.contains(TOKEN));
    let fil = m.oppsett.mappe.join(drift::TOKENFIL);
    assert!(std::fs::read_to_string(&fil).unwrap().contains(TOKEN));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(std::fs::metadata(&fil).unwrap().permissions().mode() & 0o777, 0o600);
    }
}

#[test]
fn et_feil_token_lagres_ikke_og_vises_ikke() {
    let m = miljo();
    let feil = drift::koble_til(&m.oppsett, &drift_oppsett(), &Hemmelig::ny("feil-token-123"), &m.garage).unwrap_err();
    assert!(feil.contains("tokenet"), "{feil}");
    assert!(!feil.contains("feil-token-123"));
    assert!(drift::les(&m.oppsett).unwrap().is_none());
}

#[test]
fn en_tjener_uten_https_eller_utenfor_norge_avvises() {
    let m = miljo();
    let mut d = drift_oppsett();
    d.s3 = "http://s3.example.no".into();
    assert!(drift::koble_til(&m.oppsett, &d, &Hemmelig::ny(TOKEN), &m.garage).unwrap_err().contains("https"));
    let mut d = drift_oppsett();
    d.land = "US".into();
    assert!(drift::koble_til(&m.oppsett, &d, &Hemmelig::ny(TOKEN), &m.garage).is_err());
    assert!(m.garage.0.lock().unwrap().kall.is_empty(), "ingenting skal sendes før oppsettet er sjekket");
}

#[test]
fn en_utilgjengelig_klynge_sies_rett_ut() {
    let m = miljo();
    m.garage.0.lock().unwrap().helse = "unavailable".into();
    let feil = drift::koble_til(&m.oppsett, &drift_oppsett(), &Hemmelig::ny(TOKEN), &m.garage).unwrap_err();
    assert!(feil.contains("unavailable") || feil.contains("svarer ikke"), "{feil}");
}

#[test]
fn en_invitasjon_gir_egen_boette_nokkel_og_kvote() {
    let m = tilkoblet();
    let kode = drift::inviter(&m.oppsett, "Kari Ås", &m.garage).unwrap();
    let inv = invitasjon::les(&kode).unwrap();
    assert_eq!(inv.bucket, "ekorn-kari-aas");
    assert_eq!(inv.endpoint, "https://s3.example.no");
    assert_eq!(inv.region, "garage");
    assert_eq!(inv.land, "NO");
    assert_eq!(inv.navn, "Hos Ola");
    assert_eq!(inv.drift, "Ola, 900 00 000");
    let t = m.garage.0.lock().unwrap();
    let (navn, hemmelig) = &t.nokler[&inv.nokkel_id];
    assert_eq!(navn, "ekorn-kari-aas");
    assert_eq!(format!("{:?}", inv.hemmelig), "***");
    assert!(!hemmelig.is_empty());
    let bøtte = t.bøtter.values().next().unwrap();
    assert_eq!(bøtte["quotas"], json!({"maxSize": 1024u64 * 1024 * 1024, "maxObjects": 200}));
    assert_eq!(t.tilgang[bøtte["id"].as_str().unwrap()], vec![inv.nokkel_id.clone()]);
}

#[test]
fn samme_venn_to_ganger_gir_ingen_ny_boette() {
    let m = tilkoblet();
    drift::inviter(&m.oppsett, "Kari", &m.garage).unwrap();
    let feil = drift::inviter(&m.oppsett, "kari", &m.garage).unwrap_err();
    assert!(feil.contains("ny kode"), "{feil}");
    assert_eq!(m.garage.0.lock().unwrap().bøtter.len(), 1);
}

#[test]
fn feiler_et_steg_underveis_ryddes_det_som_ble_laget() {
    let m = tilkoblet();
    m.garage.0.lock().unwrap().feil_paa = Some(("UpdateBucket".into(), 500));
    let feil = drift::inviter(&m.oppsett, "Kari", &m.garage).unwrap_err();
    assert!(feil.contains("disk full") && feil.contains("Ingen invitasjon"), "{feil}");
    let t = m.garage.0.lock().unwrap();
    assert!(t.bøtter.is_empty(), "den tomme bøtta skal bort igjen");
    assert!(t.nokler.is_empty(), "nøkkelen skal bort igjen");
}

#[test]
fn vennelista_viser_bruk_og_kvote() {
    let m = tilkoblet();
    drift::inviter(&m.oppsett, "Kari", &m.garage).unwrap();
    drift::inviter(&m.oppsett, "Per", &m.garage).unwrap();
    let venner = drift::venner(&m.oppsett, &m.garage).unwrap();
    assert_eq!(venner.iter().map(|v| v.navn.as_str()).collect::<Vec<_>>(), ["kari", "per"]);
    assert_eq!(venner[0].bytes, 52_428_800);
    assert_eq!(venner[0].kvote, Some(1024 * 1024 * 1024));
    assert!(venner[0].aapen);
    let linje = drift::vennelinje(&venner[0]);
    assert!(linje.contains("50 MB") && linje.contains("1 GB"), "{linje}");
}

#[test]
fn ny_kode_bytter_nokkelen_og_den_gamle_slutter_aa_virke() {
    let m = tilkoblet();
    let gammel = invitasjon::les(&drift::inviter(&m.oppsett, "Kari", &m.garage).unwrap()).unwrap();
    let ny = invitasjon::les(&drift::ny_kode(&m.oppsett, "kari", &m.garage).unwrap()).unwrap();
    assert_ne!(gammel.nokkel_id, ny.nokkel_id);
    let t = m.garage.0.lock().unwrap();
    assert!(!t.nokler.contains_key(&gammel.nokkel_id));
    assert_eq!(t.bøtter.len(), 1, "bøtta og kopiene står");
}

#[test]
fn aa_stenge_tar_nokkelen_men_aldri_boetta() {
    let m = tilkoblet();
    drift::inviter(&m.oppsett, "Kari", &m.garage).unwrap();
    let linjer = drift::steng(&m.oppsett, "kari", &m.garage).unwrap();
    assert!(linjer.join(" ").contains("fem år"), "{linjer:?}");
    let t = m.garage.0.lock().unwrap();
    assert!(t.nokler.is_empty());
    assert_eq!(t.bøtter.len(), 1);
    assert!(!t.kall.iter().any(|k| k.contains("DeleteBucket")));
    drop(t);
    assert!(!drift::venner(&m.oppsett, &m.garage).unwrap()[0].aapen);
}

#[test]
fn en_ukjent_venn_gir_en_klar_melding() {
    let m = tilkoblet();
    assert!(drift::steng(&m.oppsett, "ingen", &m.garage).unwrap_err().contains("ingen"));
}

#[test]
fn uten_oppsett_sier_ekorn_hva_som_er_neste_steg() {
    let m = miljo();
    assert!(drift::inviter(&m.oppsett, "Kari", &m.garage).unwrap_err().contains("Koble til"));
}

#[test]
fn navnet_blir_et_gyldig_boettenavn() {
    assert_eq!(drift::boette("Kari Ås"), "ekorn-kari-aas");
    assert_eq!(drift::boette("  Bjørn & Æsa!! "), "ekorn-bjoern-aesa");
    assert_eq!(drift::boette("x".repeat(80).as_str()).len(), 63);
    assert!(drift::boette("!!").starts_with("ekorn-"));
}

// ---------------------------------------------------------------------------------------
// ---------------------------------------------------------------------------------------
// Et lagringssted alle kan bruke: påmeldingen ved siden av Garage.

use ekorn_core::lager::paamelding::{self, Regler, Teller};

fn spor(m: &Miljo, regler: &Regler, teller: &mut Teller, metode: &str, sti: &str, adresse: &str, naa: u64) -> (u16, Value) {
    let u = paamelding::svar(&m.oppsett, regler, teller, metode, sti, adresse, naa, &m.garage);
    (u.status, serde_json::from_str(&u.kropp).unwrap())
}

#[test]
fn paameldingen_sier_hvem_stedet_er_uten_aa_roere_tjeneren() {
    let m = tilkoblet();
    let for_kall = m.garage.0.lock().unwrap().kall.len();
    let (status, v) = spor(&m, &Regler::default(), &mut Teller::default(), "GET", "/ekorn/lager", "203.0.113.7", 1000);
    assert_eq!(status, 200);
    assert_eq!(v, json!({"v": 1, "navn": "Hos Ola", "s3": "https://s3.example.no", "land": "NO", "kontakt": "Ola, 900 00 000", "kvote_mb": 1024, "aapent": true, "kopi": null}));
    assert_eq!(m.garage.0.lock().unwrap().kall.len(), for_kall);
}

#[test]
fn stedet_sier_naar_det_sist_tok_sikkerhetskopi() {
    let m = tilkoblet();
    let p = Paamelding { m: &m, regler: Regler::default(), teller: Mutex::default(), sett: Mutex::default() };
    let i_dag = chrono::NaiveDate::from_ymd_opt(2027, 3, 1).unwrap();
    // Uten sikkerhetskopi: stedet sier det ikke, og Ekorn sier at det ikke er oppgitt.
    let om = paamelding::om("https://lager.example.no", &p).unwrap();
    assert_eq!(om.kopi, None);
    assert!(!paamelding::omlinje(&om).contains("sikkerhetskopi"));
    let linje = paamelding::kopilinje("Hos Ola", &om, i_dag);
    assert!(linje.contains("Hos Ola") && linje.contains("sier ikke") && linje.contains("andre lagringsstedene"), "{linje}");
    // Skriptet på tjeneren skriver datoen. Bare en dato slipper gjennom.
    std::fs::write(m.oppsett.mappe.join("kopi.json"), r#"{"dato": "2027-02-28"}"#).unwrap();
    let om = paamelding::om("https://lager.example.no", &p).unwrap();
    assert_eq!(om.kopi.as_deref(), Some("2027-02-28"));
    assert!(paamelding::omlinje(&om).contains("28.02.2027"), "{}", paamelding::omlinje(&om));
    let linje = paamelding::kopilinje("Hos Ola", &om, i_dag);
    assert!(linje.contains("28.02.2027") && !linje.contains("Spør"), "{linje}");
    // En gammel sikkerhetskopi sies fra om.
    let sent = chrono::NaiveDate::from_ymd_opt(2027, 6, 1).unwrap();
    let linje = paamelding::kopilinje("Hos Ola", &om, sent);
    assert!(linje.contains("28.02.2027") && linje.contains("Spør"), "{linje}");
    std::fs::write(m.oppsett.mappe.join("kopi.json"), r#"{"dato": "<b>i går</b>"}"#).unwrap();
    assert_eq!(paamelding::om("https://lager.example.no", &p).unwrap().kopi, None);
}

#[test]
fn en_paamelding_gir_en_egen_boette_med_tilfeldig_navn() {
    let m = tilkoblet();
    let mut teller = Teller::default();
    let (status, v) = spor(&m, &Regler::default(), &mut teller, "POST", "/ekorn/lager/bli-med", "203.0.113.7", 1000);
    assert_eq!(status, 201, "{v}");
    let en = invitasjon::les(v["kode"].as_str().unwrap()).unwrap();
    let (_, v) = spor(&m, &Regler::default(), &mut teller, "POST", "/ekorn/lager/bli-med/", "203.0.113.7", 1001);
    let to = invitasjon::les(v["kode"].as_str().unwrap()).unwrap();
    assert!(en.bucket.starts_with("ekorn-p") && en.bucket.len() == 27, "{}", en.bucket);
    assert_ne!(en.bucket, to.bucket);
    assert_ne!(en.nokkel_id, to.nokkel_id);
    let t = m.garage.0.lock().unwrap();
    assert_eq!(t.bøtter.len(), 2);
    assert!(t.bøtter.values().all(|b| b["quotas"]["maxSize"] == json!(1024u64 * 1024 * 1024)));
}

#[test]
fn grensene_holder_per_adresse_per_dogn_og_i_alt() {
    let m = tilkoblet();
    let regler = Regler { per_adresse: 2, per_dogn: 3, i_alt: 4 };
    let mut teller = Teller::default();
    let mut be = |adresse: &str, naa: u64| spor(&m, &regler, &mut teller, "POST", "/ekorn/lager/bli-med", adresse, naa);
    assert_eq!(be("a", 0).0, 201);
    assert_eq!(be("a", 10).0, 201);
    // Samme adresse en tredje gang: nei, og ingen ny bøtte.
    let (status, v) = be("a", 20);
    assert_eq!((status, v["feil"].as_str()), (429, Some("for_mange_fra_deg")));
    assert_eq!(be("b", 30).0, 201);
    // Tre i dag: nok for døgnet, også for en ny adresse.
    assert_eq!(be("c", 40).1["feil"], "for_mange_i_dag");
    assert_eq!(m.garage.0.lock().unwrap().bøtter.len(), 3);
    // Et døgn senere er tellingen glemt, og det er plass til én til før tjeneren er full.
    let dogn = 24 * 60 * 60;
    assert_eq!(be("a", dogn + 31).0, 201);
    let (status, v) = be("c", dogn + 32);
    assert_eq!((status, v["feil"].as_str()), (503, Some("fullt")));
    let (_, om) = spor(&m, &regler, &mut teller, "GET", "/ekorn/lager", "c", dogn + 33);
    assert_eq!(om["aapent"], false);
    assert_eq!(m.garage.0.lock().unwrap().bøtter.len(), 4);
}

/// Én IPv6-kunde får et helt /64, så adressene i det teller som én.
#[test]
fn et_ipv6_nett_teller_som_en_adresse() {
    let m = tilkoblet();
    let regler = Regler { per_adresse: 1, per_dogn: 100, i_alt: 100 };
    let mut teller = Teller::default();
    let mut be = |adresse: &str| spor(&m, &regler, &mut teller, "POST", "/ekorn/lager/bli-med", adresse, 0).0;
    assert_eq!(be("2001:db8:1:2::1"), 201);
    assert_eq!(be("2001:db8:1:2:ffff::9"), 429);
    assert_eq!(be("2001:db8:1:3::1"), 201);
    assert_eq!(be("192.0.2.1"), 201);
    assert_eq!(be("::ffff:192.0.2.1"), 429);
    assert_eq!(be("192.0.2.2"), 201);
}

#[test]
fn paameldingen_roper_ikke_ut_tjenerens_feil() {
    let m = tilkoblet();
    m.garage.0.lock().unwrap().feil_paa = Some(("CreateKey".into(), 500));
    let u = paamelding::svar(&m.oppsett, &Regler::default(), &mut Teller::default(), "POST", "/ekorn/lager/bli-med", "a", 0, &m.garage);
    assert_eq!(u.status, 502);
    assert_eq!(u.kropp, r#"{"v":1,"feil":"tjeneren_svarer_ikke"}"#);
    assert!(m.garage.0.lock().unwrap().bøtter.is_empty(), "bøtta som ble laget underveis, er tatt bort");
    // Andre stier og metoder.
    let mut t = Teller::default();
    assert_eq!(spor(&m, &Regler::default(), &mut t, "GET", "/ekorn/lager/bli-med", "a", 0).0, 405);
    assert_eq!(spor(&m, &Regler::default(), &mut t, "GET", "/v2/ListBuckets", "a", 0).0, 404);
    // Uten oppsett: ikke satt opp.
    let tom = miljo();
    assert_eq!(spor(&tom, &Regler::default(), &mut t, "GET", "/ekorn/lager", "a", 0).0, 503);
}

/// Ekorn hos eieren snakker med påmeldingen gjennom den samme `Http`: her rett inn i `svar`.
struct Paamelding<'a> {
    m: &'a Miljo,
    regler: Regler,
    teller: Mutex<Teller>,
    sett: Mutex<Vec<String>>,
}

impl Http for Paamelding<'_> {
    fn send(&self, metode: &str, url: &str, _hoder: &[(String, String)], kropp: &[u8]) -> Result<Svar, String> {
        assert!(kropp.is_empty(), "ingenting om selskapet sendes");
        self.sett.lock().unwrap().push(format!("{metode} {url}"));
        let sti = url.strip_prefix("https://lager.example.no").expect("bare påmeldingen");
        let u = paamelding::svar(&self.m.oppsett, &self.regler, &mut self.teller.lock().unwrap(), metode, sti, "203.0.113.7", 0, &self.m.garage);
        Ok(Svar { status: u.status, kropp: u.kropp.into_bytes() })
    }
}

#[test]
fn ekorn_spor_hvem_stedet_er_og_henter_en_kode() {
    let m = tilkoblet();
    let p = Paamelding { m: &m, regler: Regler { per_adresse: 1, ..Regler::default() }, teller: Mutex::default(), sett: Mutex::default() };
    let om = paamelding::om("https://lager.example.no", &p).unwrap();
    assert_eq!((om.navn.as_str(), om.land.as_str(), om.kvote_mb, om.aapent), ("Hos Ola", "NO", 1024, true));
    let linje = paamelding::omlinje(&om);
    assert!(linje.contains("Hos Ola") && linje.contains("Norge") && linje.contains("1 GB") && linje.contains("krypteres"), "{linje}");
    let kode = paamelding::hent_kode("https://lager.example.no", &p).unwrap();
    assert_eq!(invitasjon::les(&kode).unwrap().endpoint, "https://s3.example.no");
    // Grensen sies på norsk, uten koder.
    let feil = paamelding::hent_kode("https://lager.example.no", &p).unwrap_err();
    assert!(feil.contains("i morgen") && feil.contains("Ingenting er endret"), "{feil}");
    assert_eq!(*p.sett.lock().unwrap(), ["GET https://lager.example.no/ekorn/lager", "POST https://lager.example.no/ekorn/lager/bli-med", "POST https://lager.example.no/ekorn/lager/bli-med"]);
    // Uten https sendes ingenting.
    let feil = paamelding::om("http://lager.example.no", &p).unwrap_err();
    assert!(feil.contains("https://"), "{feil}");
    assert_eq!(p.sett.lock().unwrap().len(), 3);
}

// Mot en ekte Garage. Kjøres bare når EKORN_GARAGE peker på programmet.

#[test]
fn ekte_garage_inviter_bli_med_og_sikre() {
    let Some(program) = std::env::var_os("EKORN_GARAGE") else { return };
    let ekte = EkteGarage::start(std::path::Path::new(&program));
    let t = tempfile::tempdir().unwrap();
    let oppsett = Oppsett { mappe: t.path().join("konfig"), nokkel: t.path().join("konfig/nokkel.txt") };
    let nett = ekorn_core::lager::s3::Nett::default();
    let d = Drift { navn: "Hos Ola".into(), admin: ekte.admin.clone(), s3: ekte.s3.clone(), region: "garage".into(), land: "NO".into(), kontakt: "Ola".into(), kvote_mb: 10 };
    drift::koble_til(&oppsett, &d, &Hemmelig::ny(ekte.token.clone()), &nett).unwrap();
    let kode = drift::inviter(&oppsett, "Kari", &nett).unwrap();
    // Vennen, på sin maskin: egen konfigurasjonsmappe og egen nøkkel.
    let rot = t.path().join("regnskap");
    std::fs::create_dir_all(&rot).unwrap();
    let venn = Oppsett { mappe: t.path().join("venn"), nokkel: t.path().join("venn/nokkel.txt") };
    std::fs::create_dir_all(&venn.mappe).unwrap();
    {
        use age::secrecy::ExposeSecret;
        let id = age::x25519::Identity::generate();
        std::fs::write(&venn.nokkel, format!("# public key: {}\n{}\n", id.to_public(), id.to_string().expose_secret())).unwrap();
        #[cfg(unix)]
        std::os::unix::fs::PermissionsExt::set_mode(&mut std::fs::metadata(&venn.nokkel).unwrap().permissions(), 0o600);
        ekorn_core::privat::skriv(&venn.nokkel, std::fs::read(&venn.nokkel).unwrap().as_slice(), false).unwrap();
        std::fs::write(rot.join("mottakere.txt"), format!("{}  # eier\n", id.to_public())).unwrap();
        std::fs::write(rot.join("selskap.yaml"), "selskap:\n  navn: \"Test Holding AS\"\n  org_nummer: \"123456785\"\n").unwrap();
    }
    let linjer = ekorn_core::lager::bli_med(&rot, &venn, &kode, "2026-12-19").unwrap();
    assert!(linjer.join(" ").contains("hos-ola") && !linjer.join(" ").contains("ikke prøvd"), "{linjer:?}");
    let k = ekorn_core::lager::Konfig::les(&venn).unwrap();
    let aapnet = ekorn_core::lager::aapne(&venn, &k);
    let p = ekorn_core::lager::proev(&rot, &venn, &aapnet[0], "2026-12-19");
    assert!(p.is_ok(), "{p:?} {:?}", ekorn_core::lager::ta_detaljer());
    let venner = drift::venner(&oppsett, &nett).unwrap();
    assert_eq!(venner.len(), 1);
    assert!(venner[0].aapen);
    // Ny kode: den gamle virker ikke lenger, den nye gjør.
    let ny = drift::ny_kode(&oppsett, "kari", &nett).unwrap();
    assert!(ekorn_core::lager::proev(&rot, &venn, &aapnet[0], "2026-12-19").is_err());
    let venn2 = Oppsett { mappe: t.path().join("venn2"), nokkel: venn.nokkel.clone() };
    ekorn_core::lager::bli_med(&rot, &venn2, &ny, "2026-12-19").unwrap();
    drift::steng(&oppsett, "kari", &nett).unwrap();
    assert!(!drift::venner(&oppsett, &nett).unwrap()[0].aapen);
}

/// Hele veien: en ekte Garage, påmeldingen på en ekte port, og en Ekorn som spør, blir med
/// og skriver, leser og låser opp en prøvefil.
#[test]
fn ekte_garage_paamelding_over_nettet() {
    let Some(program) = std::env::var_os("EKORN_GARAGE") else { return };
    let ekte = EkteGarage::start(std::path::Path::new(&program));
    let t = tempfile::tempdir().unwrap();
    let oppsett = Oppsett { mappe: t.path().join("konfig"), nokkel: t.path().join("konfig/nokkel.txt") };
    let nett = ekorn_core::lager::s3::Nett::default();
    let d = Drift { navn: "Ekorns lager".into(), admin: ekte.admin.clone(), s3: ekte.s3.clone(), region: "garage".into(), land: "NO".into(), kontakt: "Ola".into(), kvote_mb: 10 };
    drift::koble_til(&oppsett, &d, &Hemmelig::ny(ekte.token.clone()), &nett).unwrap();
    let lytter = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let adresse = format!("http://127.0.0.1:{}", lytter.local_addr().unwrap().port());
    let tjener = oppsett.clone();
    std::thread::spawn(move || {
        let (nett, regler, mut teller) = (ekorn_core::lager::s3::Nett::default(), Regler { per_adresse: 1, ..Regler::default() }, Teller::default());
        for strom in lytter.incoming().flatten() {
            paamelding::betjen(strom, &tjener, &regler, &mut teller, 0, &nett);
        }
    });
    let rot = t.path().join("regnskap");
    std::fs::create_dir_all(&rot).unwrap();
    let venn = Oppsett { mappe: t.path().join("venn"), nokkel: t.path().join("venn/nokkel.txt") };
    std::fs::create_dir_all(&venn.mappe).unwrap();
    {
        use age::secrecy::ExposeSecret;
        let id = age::x25519::Identity::generate();
        ekorn_core::privat::skriv(&venn.nokkel, format!("# public key: {}\n{}\n", id.to_public(), id.to_string().expose_secret()).as_bytes(), true).unwrap();
        std::fs::write(rot.join("mottakere.txt"), format!("{}  # eier\n", id.to_public())).unwrap();
        std::fs::write(rot.join("selskap.yaml"), "selskap:\n  navn: \"Test Holding AS\"\n  org_nummer: \"123456785\"\n").unwrap();
    }
    assert!(ekorn_core::lager::minst_tekst(&venn).is_some());
    let linjer = paamelding::bli_med_som(&rot, &venn, &adresse, true, &nett, "2026-12-20").unwrap();
    assert!(linjer.join(" ").contains("ekorns-lager") && !linjer.join(" ").contains("ikke prøvd"), "{linjer:?}");
    // Ekorns eget sted teller som to av de tre som trengs, og det sies hva som mangler.
    assert!(linjer.join(" ").contains("teller som to av de tre") && !linjer.join(" ").contains("av minst"), "{linjer:?}");
    assert!(ekorn_core::lager::minst_tekst(&venn).unwrap().contains("ikke hviler på Ekorn"));
    let k = ekorn_core::lager::Konfig::les(&venn).unwrap();
    assert_eq!(k.teller(), 2);
    let aapnet = ekorn_core::lager::aapne(&venn, &k);
    let p = ekorn_core::lager::proev(&rot, &venn, &aapnet[0], "2026-12-20");
    assert!(p.is_ok(), "{p:?} {:?}", ekorn_core::lager::ta_detaljer());
    // En gang til: eieren har plassen allerede, og påmeldingen spørres ikke om en ny.
    let feil = paamelding::bli_med(&rot, &venn, &adresse, &nett, "2026-12-20").unwrap_err();
    assert!(feil.contains("allerede"), "{feil}");
    assert_eq!(drift::antall(&oppsett, &nett).unwrap(), 1);
    // En annen Ekorn bak samme adresse får nei: grensen er én.
    let feil = paamelding::hent_kode(&adresse, &nett).unwrap_err();
    assert!(feil.contains("i morgen"), "{feil}");
    // Søppel på porten gir et svar, ikke en heng.
    use std::io::{Read, Write};
    let mut s = std::net::TcpStream::connect(adresse.trim_start_matches("http://")).unwrap();
    s.write_all(b"tull\r\n\r\n").unwrap();
    let mut svar = String::new();
    s.read_to_string(&mut svar).unwrap();
    assert!(svar.starts_with("HTTP/1.1 400"), "{svar}");
}

use std::path::Path;
use std::process::{Child, Command, Stdio};

struct EkteGarage {
    prosess: Child,
    _mappe: tempfile::TempDir,
    admin: String,
    s3: String,
    token: String,
}

fn ledig_port() -> u16 {
    std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port()
}

impl EkteGarage {
    /// Starter én node, tildeler den lagring og venter til den svarer.
    fn start(program: &Path) -> Self {
        let mappe = tempfile::tempdir().unwrap();
        let (rpc, s3, admin) = (ledig_port(), ledig_port(), ledig_port());
        let token = format!("test-token-{}", std::process::id());
        let rpc_hemmelig: String = (0..64).map(|i| char::from(b"0123456789abcdef"[(i * 7 + 3) % 16])).collect();
        let m = mappe.path().display();
        let oppsett = format!(
            "metadata_dir = \"{m}/meta\"\ndata_dir = \"{m}/data\"\ndb_engine = \"sqlite\"\nreplication_factor = 1\nrpc_bind_addr = \"127.0.0.1:{rpc}\"\nrpc_public_addr = \"127.0.0.1:{rpc}\"\nrpc_secret = \"{rpc_hemmelig}\"\n\n[s3_api]\ns3_region = \"garage\"\napi_bind_addr = \"127.0.0.1:{s3}\"\n\n[admin]\napi_bind_addr = \"127.0.0.1:{admin}\"\nadmin_token = \"{token}\"\n"
        );
        let fil = mappe.path().join("garage.toml");
        std::fs::write(&fil, oppsett).unwrap();
        let prosess = Command::new(program).arg("-c").arg(&fil).arg("server").stdout(Stdio::null()).stderr(Stdio::null()).spawn().expect("kunne ikke starte Garage");
        let g = EkteGarage { prosess, _mappe: mappe, admin: format!("http://127.0.0.1:{admin}"), s3: format!("http://127.0.0.1:{s3}"), token };
        g.tildel();
        g
    }

    fn kall(&self, metode: &str, sti: &str, kropp: Option<serde_json::Value>) -> Result<serde_json::Value, String> {
        let agent: ureq::Agent = ureq::Agent::config_builder().http_status_as_error(false).build().into();
        let url = format!("{}/v2/{sti}", self.admin);
        let auth = format!("Bearer {}", self.token);
        let mut svar = match kropp {
            Some(k) => agent.post(&url).header("authorization", &auth).header("content-type", "application/json").send(k.to_string()),
            None if metode == "GET" => agent.get(&url).header("authorization", &auth).call(),
            None => agent.post(&url).header("authorization", &auth).send_empty(),
        }
        .map_err(|e| e.to_string())?;
        let status = svar.status().as_u16();
        let tekst = svar.body_mut().read_to_string().unwrap_or_default();
        if status >= 300 {
            return Err(format!("{status} {tekst}"));
        }
        Ok(serde_json::from_str(&tekst).unwrap_or(serde_json::Value::Null))
    }

    fn tildel(&self) {
        let mut status = None;
        for _ in 0..100 {
            if let Ok(s) = self.kall("GET", "GetClusterStatus", None) {
                status = Some(s);
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        let status = status.expect("Garage svarte ikke");
        let id = status["nodes"][0]["id"].as_str().unwrap().to_string();
        self.kall("POST", "UpdateClusterLayout", Some(serde_json::json!({"roles": [{"id": id, "zone": "dc1", "capacity": 1_000_000_000u64, "tags": []}]}))).unwrap();
        self.kall("POST", "ApplyClusterLayout", Some(serde_json::json!({"version": 1}))).unwrap();
        for _ in 0..100 {
            if self.kall("GET", "GetClusterHealth", None).is_ok_and(|h| h["status"] == "healthy") {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        panic!("Garage ble ikke frisk");
    }
}

impl Drop for EkteGarage {
    fn drop(&mut self) {
        let _ = self.prosess.kill();
        let _ = self.prosess.wait();
    }
}
