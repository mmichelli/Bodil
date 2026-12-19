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

/// Hvor mange ganger Ekorn spør om virusskanningen av vedlegget er ferdig, med et sekund
/// mellom hver gang.
const SKANNING_FORSOK: usize = 60;

/// Returnerer adressen til Altinn-innboksen, der eieren signerer. `vedlegg` er aksjenoten
/// (filnavn og PDF), som Regnskapsregisteret krever når selskapet har andre aksjer.
pub fn send_aarsregnskap(klient: &mut Klient, altinn_token: &str, org_nummer: &str, hovedskjema: &str, underskjema: &str, vedlegg: Option<(&str, &str)>) -> Result<String, Feil> {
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
    if let Some((filnavn, pdf)) = vedlegg {
        // Altinn lager ikke et Vedlegg-element selv: det legges til med POST, og skal være
        // virusskannet før instansen går videre.
        let steg = tr!("opplasting av aksjenoten");
        let filnavn: String = filnavn.chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.')).collect();
        let f = Foresporsel {
            metode: "POST".into(),
            url: format!("{base}/{id}/data?dataType=Vedlegg"),
            hoder: vec![bearer(altinn_token), ("Accept".into(), "application/json".into()), ("Content-Type".into(), "application/pdf".into()), ("Content-Disposition".into(), format!("attachment; filename=\"{filnavn}\""))],
            kropp: pdf.as_bytes().to_vec(),
        };
        let svar = klient.kall("Altinn", &steg, f, &|status, _| vanlig_forklaring(status, &ikke_ferdig))?;
        let element = svar.json()["id"].as_str().filter(|i| trygg(i)).map(str::to_string);
        let skanning = tr!("virusskanning av aksjenoten i Altinn");
        let feil = |svar_status: Option<u16>, forklaring: String| Feil { tjeneste: "Altinn", miljo, steg: skanning.clone(), status: svar_status, kode: None, korrelasjon: None, forklaring };
        let mut ferdig = false;
        for forsok in 0..SKANNING_FORSOK {
            if forsok > 0 {
                std::thread::sleep(std::time::Duration::from_secs(1));
            }
            let svar = kall(klient, altinn_token, &skanning, "GET", format!("{base}/{id}"), "application/json", b"", &ikke_ferdig)?;
            let data = svar.json();
            let resultat = data["data"].as_array().and_then(|d| d.iter().find(|e| element.as_deref().map_or(e["dataType"] == "Vedlegg", |i| e["id"] == i))).and_then(|e| e["fileScanResult"].as_str()).map(str::to_string);
            match resultat.as_deref() {
                Some("Clean") => {
                    ferdig = true;
                    break;
                }
                Some("Infected") => return Err(feil(Some(svar.status), tr!("Altinns virusskanning avviste aksjenoten. {ikke_ferdig}", ikke_ferdig))),
                _ => {}
            }
        }
        if !ferdig {
            return Err(feil(None, tr!("Altinns virusskanning av aksjenoten ble ikke ferdig på {s} sekunder. {ikke_ferdig}", s = SKANNING_FORSOK, ikke_ferdig)));
        }
    }
    kall(klient, altinn_token, &tr!("klargjøring for signering"), "PUT", format!("{base}/{id}/process/next"), "application/json", b"", &ikke_ferdig)?;
    Ok(klient.miljo.altinn_innboks().to_string())
}
