//! Årsregnskapet til Regnskapsregisteret gjennom Altinn 3: opprett en instans, last opp
//! hovedskjema og underskjema, og før instansen fram til signering. Signeringen gjør
//! eieren selv i Altinn med BankID: den kan ikke gjøres av et program.

use super::{bearer, vanlig_forklaring, Feil, Foresporsel, Klient};
use crate::tr;

pub const APP_AARSREGNSKAP: (&str, &str) = ("brg", "aarsregnskap-vanlig-202406");

fn kall(klient: &mut Klient, token: &str, steg: &str, metode: &str, url: String, innholdstype: &str, kropp: &[u8], ellers: &str) -> Result<super::Svar, Feil> {
    let f = Foresporsel { metode: metode.into(), url, hoder: vec![bearer(token), ("Accept".into(), "application/json".into()), ("Content-Type".into(), innholdstype.into())], kropp: kropp.to_vec() };
    klient.kall("Altinn", steg, f, &|status, _| vanlig_forklaring(status, ellers))
}

/// Returnerer adressen til Altinn-innboksen, der eieren signerer.
pub fn send_aarsregnskap(klient: &mut Klient, altinn_token: &str, org_nummer: &str, hovedskjema: &str, underskjema: &str) -> Result<String, Feil> {
    let base = format!("{}/instances", klient.miljo.altinn_app(APP_AARSREGNSKAP.0, APP_AARSREGNSKAP.1));
    let eier = serde_json::json!({ "instanceOwner": { "organisationNumber": org_nummer } }).to_string();
    let opprett = tr!("oppretting av innsendingen");
    let svar = kall(klient, altinn_token, &opprett, "POST", base.clone(), "application/json", eier.as_bytes(), &tr!("Ingenting er lastet opp."))?;
    let instans = svar.json();
    let miljo = klient.miljo;
    let ugyldig = |hva: &str| Feil { tjeneste: "Altinn", miljo, steg: opprett.clone(), status: Some(svar.status), kode: None, korrelasjon: None, forklaring: tr!("{hva} Årsregnskapet er ikke lastet opp og ikke signert.", hva) };
    let trygg = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '/');
    let id = instans["id"].as_str().filter(|i| trygg(i)).ok_or_else(|| ugyldig(&tr!("Svaret manglet id-en til innsendingen.")))?.to_string();
    // Altinn lager dataelementene når instansen opprettes. Begge må finnes før noe lastes opp.
    let element = |slag: &str| instans["data"].as_array().and_then(|d| d.iter().find(|e| e["dataType"] == slag)).and_then(|e| e["id"].as_str()).filter(|i| trygg(i)).map(str::to_string).ok_or_else(|| ugyldig(&tr!("Innsendingen i Altinn mangler dataelementet «{slag}».", slag)));
    let (hoved, under) = (element("Hovedskjema")?, element("Underskjema")?);
    let ikke_ferdig = tr!("Innsendingen ligger uferdig i Altinn, og årsregnskapet er ikke signert eller levert. Prøv igjen, eller fullfør i Altinn.");
    kall(klient, altinn_token, &tr!("opplasting av hovedskjemaet"), "PUT", format!("{base}/{id}/data/{hoved}"), "application/xml", hovedskjema.as_bytes(), &ikke_ferdig)?;
    kall(klient, altinn_token, &tr!("opplasting av underskjemaet"), "PUT", format!("{base}/{id}/data/{under}"), "application/xml", underskjema.as_bytes(), &ikke_ferdig)?;
    kall(klient, altinn_token, &tr!("klargjøring for signering"), "PUT", format!("{base}/{id}/process/next"), "application/json", b"", &ikke_ferdig)?;
    Ok(klient.miljo.altinn_innboks().to_string())
}
