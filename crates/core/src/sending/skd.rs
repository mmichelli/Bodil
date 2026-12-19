//! Aksjonærregisteroppgaven (RF-1086) til Skatteetatens API: hovedskjema, ett underskjema
//! per aksjonær, og en bekreftelse. Først når bekreftelsen er godtatt er oppgaven levert.

use super::{bearer, vanlig_forklaring, Feil, Foresporsel, Klient};

#[derive(Debug, Clone)]
pub struct Kvittering {
    pub forsendelse_id: String,
    pub dialog_id: Option<String>,
}

fn post(klient: &mut Klient, token: &str, steg: &str, url: String, xml: Option<&str>, ellers: &str) -> Result<super::Svar, Feil> {
    // Hvert kall har sin egen idempotencyKey, som API-et krever.
    let mut hoder = vec![bearer(token), ("Accept".into(), "application/json".into()), ("idempotencyKey".into(), uuid::Uuid::new_v4().to_string())];
    if xml.is_some() {
        hoder.push(("Content-Type".into(), "application/xml".into()));
    }
    let f = Foresporsel { metode: "POST".into(), url, hoder, kropp: xml.unwrap_or("").as_bytes().to_vec() };
    klient.kall("Skatteetaten", steg, f, &|status, _| vanlig_forklaring(status, ellers))
}

pub fn send_aksjonaerregister(klient: &mut Klient, maskinporten_token: &str, aar: i32, hovedskjema: &str, underskjema: &[String]) -> Result<Kvittering, Feil> {
    let base = format!("{}/api/aksjonaerregister/v1/{aar}", klient.miljo.skd_api());
    let svar = post(klient, maskinporten_token, "innsending av hovedskjemaet (RF-1086)", format!("{base}/1086H"), Some(hovedskjema), "Ingenting er levert.")?;
    let j = svar.json();
    // Dokumentasjonen skriver «hovedskjemaid», og svar med «hovedskjemaId» er også sett.
    let Some(id) = j["hovedskjemaid"].as_str().or_else(|| j["hovedskjemaId"].as_str()).filter(|i| !i.is_empty() && i.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')) else {
        return Err(Feil { tjeneste: "Skatteetaten", steg: "innsending av hovedskjemaet (RF-1086)".into(), status: Some(svar.status), kode: None, korrelasjon: None, forklaring: "Svaret manglet id-en til hovedskjemaet, så resten kan ikke sendes. Oppgaven er ikke bekreftet og regnes ikke som levert.".into() });
    };
    for (n, xml) in underskjema.iter().enumerate() {
        let steg = format!("innsending av underskjema {} av {}", n + 1, underskjema.len());
        post(klient, maskinporten_token, &steg, format!("{base}/{id}/1086U"), Some(xml), "Hovedskjemaet er mottatt, men oppgaven er ikke bekreftet og regnes ikke som levert. Rett feilen og send på nytt.")?;
    }
    let svar = post(klient, maskinporten_token, "bekreftelse av aksjonærregisteroppgaven", format!("{base}/{id}/bekreft?antall_underskjema={}", underskjema.len()), None, "Skjemaene er mottatt, men oppgaven er ikke bekreftet og regnes ikke som levert. Send på nytt.")?;
    let j = svar.json();
    let Some(forsendelse) = j["forsendelseId"].as_str() else {
        return Err(Feil { tjeneste: "Skatteetaten", steg: "bekreftelse av aksjonærregisteroppgaven".into(), status: Some(svar.status), kode: None, korrelasjon: None, forklaring: "Svaret manglet forsendelses-id, så Ekorn kan ikke si at oppgaven er levert. Kontroller i Altinn-innboksen.".into() });
    };
    Ok(Kvittering { forsendelse_id: forsendelse.to_string(), dialog_id: j["dialogId"].as_str().map(str::to_string) })
}
