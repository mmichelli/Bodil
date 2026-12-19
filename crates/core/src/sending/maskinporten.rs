//! Innlogging mot Maskinporten med JWT-grant (RFC 7523): Ekorn signerer et kortlevd JWT
//! med selskapets private RSA-nøkkel og får et token tilbake. Nøkkelen forlater aldri
//! maskinen, og vises aldri i feilmeldinger eller Debug-utskrift.

use base64::Engine;
use rsa::pkcs1v15::{SigningKey, VerifyingKey};
use rsa::pkcs8::{DecodePrivateKey, DecodePublicKey, EncodePrivateKey, EncodePublicKey, LineEnding};
use rsa::signature::{SignatureEncoding, Signer, Verifier};
use rsa::{RsaPrivateKey, RsaPublicKey};
use sha2::Sha256;

use super::{bearer, vanlig_forklaring, Feil, Foresporsel, Klient, Miljo};
use crate::tr;

/// Scopes for innsending av instanser via Altinn (årsregnskapet).
pub const SCOPE_ALTINN: &str = "altinn:instances.read altinn:instances.write";
/// Aksjonærregisteroppgaven direkte til Skatteetaten.
pub const SCOPE_AKSJONAER: &str = "skatteetaten:innrapporteringaksjonaerregisteroppgave";
/// Skattemeldingen: Skatteetatens API og Altinn-instansen.
pub const SCOPE_SKATTEMELDING: &str = "skatteetaten:formueinntekt/skattemelding altinn:instances.read altinn:instances.write";

#[derive(Clone)]
pub struct Klientdata {
    /// Klient-ID fra Digdirs selvbetjening.
    pub klient_id: String,
    /// ID-en til nøkkelen som er lastet opp der.
    pub kid: String,
    pub privat_pem: String,
}

impl std::fmt::Debug for Klientdata {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Klientdata {{ klient_id: {:?}, kid: {:?}, privat_pem: <skjult> }}", self.klient_id, self.kid)
    }
}

#[derive(Clone)]
pub struct Noekkelpar {
    pub privat_pem: String,
    pub offentlig_pem: String,
}

impl std::fmt::Debug for Noekkelpar {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Noekkelpar {{ privat_pem: <skjult>, offentlig_pem: <{} tegn> }}", self.offentlig_pem.len())
    }
}

/// Lager et nytt RSA-nøkkelpar. Den offentlige delen lastes opp til Maskinporten-klienten.
pub fn ny_noekkel(biter: usize) -> Result<Noekkelpar, String> {
    let privat = RsaPrivateKey::new(&mut rand::thread_rng(), biter).map_err(|_| tr!("Klarte ikke å lage en nøkkel. Prøv igjen."))?;
    let privat_pem = privat.to_pkcs8_pem(LineEnding::LF).map_err(|_| tr!("Klarte ikke å gjøre nøkkelen om til tekst. Prøv igjen."))?.to_string();
    let offentlig_pem = RsaPublicKey::from(&privat).to_public_key_pem(LineEnding::LF).map_err(|_| tr!("Klarte ikke å gjøre nøkkelen om til tekst. Prøv igjen."))?;
    Ok(Noekkelpar { privat_pem, offentlig_pem })
}

fn les_privat(pem: &str) -> Result<RsaPrivateKey, String> {
    use rsa::pkcs1::DecodeRsaPrivateKey;
    RsaPrivateKey::from_pkcs8_pem(pem).or_else(|_| RsaPrivateKey::from_pkcs1_pem(pem)).map_err(|_| tr!("Den private nøkkelen for Maskinporten kan ikke leses. Den skal være en RSA-nøkkel i PEM-format, slik Ekorn lager den (ekorn maskinporten nokkel)."))
}

fn b64(data: &[u8]) -> String {
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(data)
}

/// Det signerte JWT-et. Med `org_nummer` ber det om et systembruker-token for selskapet.
pub fn lag_jwt(k: &Klientdata, miljo: Miljo, scope: &str, org_nummer: Option<&str>, naa: u64, jti: &str) -> Result<String, String> {
    let mut krav = serde_json::json!({
        "iss": k.klient_id,
        "sub": k.klient_id,
        "aud": miljo.maskinporten_aud(),
        "scope": scope,
        "iat": naa,
        // Maskinporten godtar høyst 120 sekunder.
        "exp": naa + 119,
        "jti": jti,
    });
    if let Some(org) = org_nummer {
        krav["authorization_details"] = serde_json::json!([{ "type": "urn:altinn:systemuser", "systemuser_org": { "authority": "iso6523-actorid-upis", "ID": format!("0192:{org}") } }]);
    }
    let hode = serde_json::json!({ "alg": "RS256", "kid": k.kid });
    let usignert = format!("{}.{}", b64(hode.to_string().as_bytes()), b64(krav.to_string().as_bytes()));
    let signatur = SigningKey::<Sha256>::new(les_privat(&k.privat_pem)?).sign(usignert.as_bytes());
    Ok(format!("{usignert}.{}", b64(&signatur.to_bytes())))
}

/// Kontrollerer signaturen i et JWT mot den offentlige nøkkelen.
pub fn signatur_stemmer(jwt: &str, offentlig_pem: &str) -> Result<bool, String> {
    let (usignert, signatur) = jwt.rsplit_once('.').ok_or_else(|| tr!("Teksten er ikke et JWT."))?;
    let noekkel = RsaPublicKey::from_public_key_pem(offentlig_pem).map_err(|_| tr!("Den offentlige nøkkelen kan ikke leses."))?;
    let bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(signatur).map_err(|_| tr!("Signaturen kan ikke leses."))?;
    let signatur = rsa::pkcs1v15::Signature::try_from(bytes.as_slice()).map_err(|_| tr!("Signaturen kan ikke leses."))?;
    Ok(VerifyingKey::<Sha256>::new(noekkel).verify(usignert.as_bytes(), &signatur).is_ok())
}

fn skjema_kodet(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-._~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// Henter et token fra Maskinporten.
pub fn hent_token(klient: &mut Klient, k: &Klientdata, scope: &str, org_nummer: Option<&str>) -> Result<String, Feil> {
    let steg = tr!("innlogging");
    let miljo = klient.miljo;
    let feil = |forklaring: String| Feil { tjeneste: "Maskinporten", miljo, steg: steg.clone(), status: None, kode: None, korrelasjon: None, forklaring };
    let naa = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let jwt = lag_jwt(k, klient.miljo, scope, org_nummer, naa, &uuid::Uuid::new_v4().to_string()).map_err(|e| feil(tr!("{feil} Ingenting er sendt.", feil = e)))?;
    let kropp = format!("grant_type={}&assertion={jwt}", skjema_kodet("urn:ietf:params:oauth:grant-type:jwt-bearer"));
    let f = Foresporsel { metode: "POST".into(), url: klient.miljo.maskinporten_token().into(), hoder: vec![("Content-Type".into(), "application/x-www-form-urlencoded".into())], kropp: kropp.into_bytes() };
    let svar = klient.kall("Maskinporten", &steg, f, &|status, kode| {
        let hva = match kode {
            Some("invalid_grant") => tr!("Maskinporten godtok ikke signaturen eller klienten. Kontroller at klient-ID-en og nøkkel-ID-en (kid) er riktige, at nøkkelen som er lastet opp i Digdirs selvbetjening er den offentlige delen av denne nøkkelen, og at klokka på maskinen går riktig."),
            Some("invalid_scope") | Some("invalid_request") => tr!("Klienten har ikke fått tilgangen (scopet) det bes om. Skatteetaten og Digdir må gi klienten tilgang før den kan brukes."),
            Some("invalid_client") => tr!("Maskinporten kjenner ikke klienten. Kontroller klient-ID-en, og at den hører til riktig miljø (test eller produksjon)."),
            _ => String::new(),
        };
        format!("{} {}", vanlig_forklaring(status, &hva), tr!("Ingenting er sendt til myndighetene.")).trim().to_string()
    })?;
    svar.json()["access_token"].as_str().map(str::to_string).ok_or_else(|| feil(tr!("Svaret fra Maskinporten hadde ikke noe token. Ingenting er sendt til myndighetene.")))
}

/// Veksler et Maskinporten-token mot et Altinn-token.
pub fn veksle_til_altinn(klient: &mut Klient, maskinporten_token: &str) -> Result<String, Feil> {
    let f = Foresporsel { metode: "GET".into(), url: format!("{}/authentication/api/v1/exchange/maskinporten", klient.miljo.altinn_platform()), hoder: vec![bearer(maskinporten_token)], kropp: Vec::new() };
    let svar = klient.kall("Altinn", &tr!("veksling av token"), f, &|status, _| format!("{} {}", vanlig_forklaring(status, ""), tr!("Ingenting er sendt til myndighetene.")).trim().to_string())?;
    Ok(svar.tekst().trim().trim_matches('"').to_string())
}
