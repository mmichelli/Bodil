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
    assert_eq!(bøtte["quotas"]["maxSize"], json!(1024u64 * 1024 * 1024));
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
