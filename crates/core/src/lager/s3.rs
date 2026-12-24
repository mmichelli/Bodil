//! S3-lagring: Jottacore eller en annen leverandør i Norge, eller en S3-tjener venner kjører
//! (Garage, MinIO). Bare PUT, GET, HEAD og LIST, signert med AWS Signature Version 4 over
//! Ekorns egen HTTP-klient. Ingenting sletter: Ekorn sletter ikke kopier i S3-lagring.
//!
//! Den hemmelige nøkkelen står aldri i feilmeldinger, i `Debug` eller i noe som skrives.

use std::sync::Arc;
use std::time::Duration;

use hmac::{Hmac, Mac};
use sha2::{Digest, Sha256};

use super::Lager;
use crate::tr;

/// Et svar fra tjeneren.
pub struct Svar {
    pub status: u16,
    pub kropp: Vec<u8>,
}

/// Måten Ekorn snakker HTTP på. I testene er det en falsk S3-tjener, ellers `Nett`.
pub trait Http: Send + Sync {
    fn send(&self, metode: &str, url: &str, hoder: &[(String, String)], kropp: &[u8]) -> Result<Svar, String>;
}

/// Så lenge kan tjeneren være stille før Ekorn gir opp.
const STILLE: Duration = Duration::from_secs(120);
/// Så lenge kan én opplasting eller nedlasting vare, også når det går sakte hele tiden.
const LENGST: Duration = Duration::from_secs(2 * 3600);

/// HTTP over `ureq`. Tidsavbruddet gjelder stillhet, ikke hele overføringen: en stor kopi over en
/// treg linje skal komme fram.
pub struct Nett {
    agent: ureq::Agent,
}

impl Default for Nett {
    fn default() -> Self {
        Nett::med_frist(STILLE)
    }
}

impl Nett {
    /// Med en annen frist for stillhet enn den vanlige.
    pub fn med_frist(stille: Duration) -> Self {
        let frist = Some(stille);
        let agent = ureq::Agent::config_builder().timeout_resolve(frist).timeout_connect(frist).timeout_per_read(frist).timeout_per_write(frist).timeout_global(Some(LENGST)).http_status_as_error(false).build().into();
        Nett { agent }
    }
}

impl Http for Nett {
    fn send(&self, metode: &str, url: &str, hoder: &[(String, String)], kropp: &[u8]) -> Result<Svar, String> {
        let mut bygger = ureq::http::Request::builder().method(metode).uri(url);
        for (navn, verdi) in hoder {
            // Host settes av klienten selv, fra adressen, slik den er signert.
            if navn != "host" {
                bygger = bygger.header(navn.as_str(), verdi.as_str());
            }
        }
        let foresporsel = bygger.body(kropp.to_vec()).map_err(|e| e.to_string())?;
        let mut svar = self.agent.run(foresporsel).map_err(|e| e.to_string())?;
        let status = svar.status().as_u16();
        let kropp = if metode == "HEAD" { Vec::new() } else { svar.body_mut().with_config().limit(1 << 30).read_to_vec().map_err(|e| e.to_string())? };
        Ok(Svar { status, kropp })
    }
}

/// Den hemmelige nøkkelen. Vises aldri: `Debug` skriver stjerner.
#[derive(Clone)]
pub struct Hemmelig(String);

impl Hemmelig {
    pub fn ny(s: impl Into<String>) -> Self {
        Hemmelig(s.into())
    }
    pub(crate) fn avslor(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for Hemmelig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("***")
    }
}

/// Alt som trengs for å signere en forespørsel.
pub struct Nokler<'a> {
    pub nokkel_id: &'a str,
    pub hemmelig: &'a str,
    pub region: &'a str,
    pub tjeneste: &'a str,
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

pub fn sha256_hex(data: &[u8]) -> String {
    hex(&Sha256::digest(data))
}

fn hmac(nokkel: &[u8], data: &[u8]) -> Vec<u8> {
    let mut m = <Hmac<Sha256> as Mac>::new_from_slice(nokkel).expect("HMAC tar alle nøkkellengder");
    m.update(data);
    m.finalize().into_bytes().to_vec()
}

/// Signeringsnøkkelen for en dag, region og tjeneste (SigV4).
pub fn signeringsnokkel(hemmelig: &str, dato: &str, region: &str, tjeneste: &str) -> Vec<u8> {
    let k = hmac(format!("AWS4{hemmelig}").as_bytes(), dato.as_bytes());
    let k = hmac(&k, region.as_bytes());
    let k = hmac(&k, tjeneste.as_bytes());
    hmac(&k, b"aws4_request")
}

/// URI-koding slik SigV4 vil ha den: alt utenom A-Z, a-z, 0-9, `-`, `_`, `.`, `~`.
pub fn uri_kod(s: &str, behold_skraastrek: bool) -> String {
    let mut ut = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => ut.push(b as char),
            b'/' if behold_skraastrek => ut.push('/'),
            _ => ut.push_str(&format!("%{b:02X}")),
        }
    }
    ut
}

/// Signerer en forespørsel. `hoder` må ha `host` og `x-amz-date`; alle hodene signeres.
/// `sti` er URI-kodet allerede, og `sporring` er (navn, verdi) ukodet.
/// Gir verdien til `Authorization`.
pub fn signer(n: &Nokler, metode: &str, sti: &str, sporring: &[(String, String)], hoder: &[(String, String)], kropp_sha: &str) -> String {
    let mut sp: Vec<(String, String)> = sporring.iter().map(|(k, v)| (uri_kod(k, false), uri_kod(v, false))).collect();
    sp.sort();
    let kanonisk_sporring = sp.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join("&");
    let mut h: Vec<(String, String)> = hoder.iter().map(|(k, v)| (k.to_lowercase(), v.split_whitespace().collect::<Vec<_>>().join(" "))).collect();
    h.sort();
    let kanoniske_hoder: String = h.iter().map(|(k, v)| format!("{k}:{v}\n")).collect();
    let signerte = h.iter().map(|(k, _)| k.as_str()).collect::<Vec<_>>().join(";");
    let forespoersel = format!("{metode}\n{sti}\n{kanonisk_sporring}\n{kanoniske_hoder}\n{signerte}\n{kropp_sha}");
    let tid = h.iter().find(|(k, _)| k == "x-amz-date").map(|(_, v)| v.clone()).unwrap_or_default();
    let dato = &tid[..tid.len().min(8)];
    let omfang = format!("{dato}/{}/{}/aws4_request", n.region, n.tjeneste);
    let aa_signere = format!("AWS4-HMAC-SHA256\n{tid}\n{omfang}\n{}", sha256_hex(forespoersel.as_bytes()));
    let signatur = hex(&hmac(&signeringsnokkel(n.hemmelig, dato, n.region, n.tjeneste), aa_signere.as_bytes()));
    format!("AWS4-HMAC-SHA256 Credential={}/{omfang}, SignedHeaders={signerte}, Signature={signatur}", n.nokkel_id)
}

/// Et S3-lager: én bøtte, adressert med sti (`https://tjener/bøtte/nøkkel`), som Garage,
/// MinIO og de fleste leverandører tar.
pub struct S3 {
    pub endpoint: String,
    pub bucket: String,
    pub region: String,
    pub nokkel_id: String,
    pub hemmelig: Option<Hemmelig>,
    pub http: Arc<dyn Http>,
    /// Klokka, `YYYYMMDDTHHMMSSZ`. Fast i testene.
    pub klokke: fn() -> String,
}

impl std::fmt::Debug for S3 {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("S3").field("endpoint", &self.endpoint).field("bucket", &self.bucket).field("region", &self.region).field("nokkel_id", &self.nokkel_id).field("hemmelig", &self.hemmelig).finish()
    }
}

pub fn naa() -> String {
    chrono::Utc::now().format("%Y%m%dT%H%M%SZ").to_string()
}

/// Vertsnavnet slik det står i adressen (med port når den er oppgitt).
fn vert(endpoint: &str) -> String {
    let uten = endpoint.split_once("://").map_or(endpoint, |(_, r)| r);
    uten.split('/').next().unwrap_or("").to_string()
}

impl S3 {
    fn foresporsel(&self, metode: &str, nokkel: &str, sporring: &[(String, String)], kropp: &[u8]) -> Result<Svar, String> {
        let hemmelig = self.hemmelig.as_ref().ok_or_else(|| tr!("Fant ikke den hemmelige nøkkelen til S3-lagringen {bucket}. Legg lagringsstedet til på nytt (ekorn lager legg-til s3), eller sett den i miljøet.", bucket = self.bucket))?;
        let sti = format!("/{}/{}", uri_kod(&self.bucket, false), uri_kod(nokkel, true));
        let sti = if nokkel.is_empty() { format!("/{}", uri_kod(&self.bucket, false)) } else { sti };
        let kropp_sha = sha256_hex(kropp);
        let tid = (self.klokke)();
        let hoder = vec![("host".to_string(), vert(&self.endpoint)), ("x-amz-content-sha256".to_string(), kropp_sha.clone()), ("x-amz-date".to_string(), tid)];
        let n = Nokler { nokkel_id: &self.nokkel_id, hemmelig: hemmelig.avslor(), region: &self.region, tjeneste: "s3" };
        let auth = signer(&n, metode, &sti, sporring, &hoder, &kropp_sha);
        let mut alle = hoder;
        alle.push(("authorization".to_string(), auth));
        let sp = sporring.iter().map(|(k, v)| format!("{}={}", uri_kod(k, false), uri_kod(v, false))).collect::<Vec<_>>().join("&");
        let url = format!("{}{sti}{}", self.endpoint.trim_end_matches('/'), if sp.is_empty() { String::new() } else { format!("?{sp}") });
        // Feilen fra klienten (en proxy, et tidsavbrudd, et sertifikat) sier eieren lite. Den
        // føres i loggen; eieren får vite hvilken adresse som ikke svarte. Feilen kan
        // inneholde adressen, aldri nøkkelen: den står bare i et hode.
        self.http.send(metode, &url, &alle, kropp).map_err(|e| {
            let vert = vert(&self.endpoint);
            super::noter_detalj(format!("{metode} {}: {e}", self.endpoint));
            tr!("Ekorn fikk ikke kontakt med {vert}.", vert)
        })
    }

    fn feil(&self, hva: &str, svar: &Svar) -> String {
        // Bare feilkoden fra tjeneren, ikke resten av svaret. S3-kodene er ett ord med bokstaver.
        let kode = std::str::from_utf8(&svar.kropp).ok().and_then(|t| roxmltree::Document::parse(t).ok().and_then(|d| d.descendants().find(|n| n.has_tag_name("Code")).and_then(|n| n.text()).map(|k| k.chars().filter(char::is_ascii_alphanumeric).take(60).collect::<String>()))).unwrap_or_default();
        let status = svar.status;
        tr!("S3-lagringen {bucket} svarte {status} {kode} på {hva}.", bucket = self.bucket, status, kode, hva)
    }
}

impl Lager for S3 {
    fn legg(&self, navn: &str, data: &[u8]) -> Result<(), String> {
        let svar = self.foresporsel("PUT", navn, &[], data)?;
        if (200..300).contains(&svar.status) {
            Ok(())
        } else {
            Err(self.feil(&format!("PUT {navn}"), &svar))
        }
    }

    fn hent(&self, navn: &str) -> Result<Option<Vec<u8>>, String> {
        let svar = self.foresporsel("GET", navn, &[], &[])?;
        match svar.status {
            200 => Ok(Some(svar.kropp)),
            404 => Ok(None),
            _ => Err(self.feil(&format!("GET {navn}"), &svar)),
        }
    }

    fn finnes(&self, navn: &str) -> Result<bool, String> {
        let svar = self.foresporsel("HEAD", navn, &[], &[])?;
        match svar.status {
            200 => Ok(true),
            404 => Ok(false),
            _ => Err(self.feil(&format!("HEAD {navn}"), &svar)),
        }
    }

    fn liste(&self, prefiks: &str) -> Result<Vec<String>, String> {
        let mut ut = Vec::new();
        let mut fortsett: Option<String> = None;
        loop {
            let mut sp = vec![("list-type".to_string(), "2".to_string()), ("prefix".to_string(), prefiks.to_string())];
            if let Some(t) = &fortsett {
                sp.push(("continuation-token".to_string(), t.clone()));
            }
            let svar = self.foresporsel("GET", "", &sp, &[])?;
            if svar.status != 200 {
                return Err(self.feil("LIST", &svar));
            }
            let tekst = String::from_utf8_lossy(&svar.kropp).into_owned();
            let dok = roxmltree::Document::parse(&tekst).map_err(|e| tr!("S3-lagringen {bucket} ga en liste Ekorn ikke kan lese: {e}", bucket = self.bucket, e = crate::paa_en_linje(&e.to_string(), 200)))?;
            for k in dok.descendants().filter(|n| n.has_tag_name("Contents")) {
                if let Some(n) = k.children().find(|c| c.has_tag_name("Key")).and_then(|c| c.text()) {
                    ut.push(n.to_string());
                }
            }
            let avkortet = dok.descendants().find(|n| n.has_tag_name("IsTruncated")).and_then(|n| n.text()) == Some("true");
            fortsett = dok.descendants().find(|n| n.has_tag_name("NextContinuationToken")).and_then(|n| n.text()).map(str::to_string);
            if !avkortet || fortsett.is_none() {
                break;
            }
        }
        Ok(ut)
    }
}
