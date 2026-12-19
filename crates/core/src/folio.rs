//! Henter et regnskapsårs transaksjoner fra banken Folio, som Ekorns egen bankeksport
//! (`dato,beskrivelse,belop`). Bare lesing: hvert kall er en GET mot `/accounts`, og
//! ingenting her kan flytte penger. Nøkkelen leses fra miljøet eller `.env` i
//! regnskapsmappa (som ikke ligger i git), og vises aldri.

use std::path::Path;

use crate::sending::{Foresporsel, Transport};

pub const BASIS: &str = "https://api.folio.no/v2";
pub const NOEKKELNAVN: &str = "FOLIO_API_NOKKEL";

#[derive(Debug)]
pub struct Folio {
    pub csv: String,
    /// Kontoen, antallet og krysskontrollen mot saldoen.
    pub linjer: Vec<String>,
}

/// Nøkkelen fra miljøet (`fra_miljo`), ellers fra `.env` i regnskapsmappa.
pub fn les_noekkel(rot: &Path, fra_miljo: Option<String>) -> Result<String, String> {
    if let Some(n) = fra_miljo.map(|n| n.trim().to_string()).filter(|n| !n.is_empty()) {
        return Ok(n);
    }
    let tekst = std::fs::read_to_string(rot.join(".env")).unwrap_or_default();
    tekst
        .lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .filter_map(|l| l.split_once('='))
        .find(|(navn, _)| navn.trim() == NOEKKELNAVN)
        .map(|(_, v)| v.trim().trim_matches(['"', '\'']).to_string())
        .filter(|v| !v.is_empty())
        .ok_or_else(|| format!("Fant ingen {NOEKKELNAVN}. Lag en API-nøkkel med lesetilgang hos Folio (app.folio.no/til/api-tilgang), og legg linja {NOEKKELNAVN}=<nøkkelen> i en fil som heter .env i regnskapsmappa. Fila ligger ikke i git."))
}

fn get(t: &mut dyn Transport, noekkel: &str, sti: &str) -> Result<Result<serde_json::Value, u16>, String> {
    let f = Foresporsel { metode: "GET".into(), url: format!("{BASIS}{sti}"), hoder: vec![("Authorization".into(), format!("Bearer {noekkel}")), ("Accept".into(), "application/json".into())], kropp: Vec::new() };
    let svar = t.send(&f).map_err(|_| "Fikk ikke kontakt med Folio. Kontroller nettforbindelsen og prøv igjen.".to_string())?;
    if !(200..300).contains(&svar.status) {
        return Ok(Err(svar.status));
    }
    serde_json::from_slice(&svar.kropp).map(Ok).map_err(|_| "Svaret fra Folio kunne ikke leses.".to_string())
}

fn maa(svar: Result<serde_json::Value, u16>, hva: &str) -> Result<serde_json::Value, String> {
    svar.map_err(|kode| match kode {
        401 | 403 => format!("Folio godtok ikke API-nøkkelen (HTTP {kode}) ved henting av {hva}. Kontroller at nøkkelen i .env er riktig og har lesetilgang."),
        _ => format!("Folio svarte HTTP {kode} ved henting av {hva}."),
    })
}

/// En desimalstreng i kroner, med fortegn, til øre. `None` når den ikke kan leses sikkert.
fn til_ore(v: &serde_json::Value) -> Option<i64> {
    let s: String = match v {
        serde_json::Value::String(s) => s.chars().filter(|c| !c.is_whitespace()).collect(),
        serde_json::Value::Number(n) => n.to_string(),
        _ => return None,
    };
    let (negativ, tall) = match s.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, s.as_str()),
    };
    let (kr, des) = tall.split_once('.').unwrap_or((tall, ""));
    if kr.is_empty() || kr.len() > 13 || des.len() > 2 || !kr.chars().chain(des.chars()).all(|c| c.is_ascii_digit()) {
        return None;
    }
    let ore = kr.parse::<i64>().ok()? * 100 + format!("{des:0<2}").parse::<i64>().ok()?;
    Some(if negativ { -ore } else { ore })
}

fn kr(ore: i64) -> String {
    format!("{}{},{:02}", if ore < 0 { "-" } else { "" }, ore.abs() / 100, ore.abs() % 100)
}

fn sifre(s: &str) -> String {
    s.chars().filter(char::is_ascii_digit).collect()
}

/// Henter kontoen, årets bokførte transaksjoner og saldoen 1.1 og 31.12.
pub fn hent(t: &mut dyn Transport, noekkel: &str, aar: i32, konto: Option<&str>) -> Result<Folio, String> {
    let kontoer = maa(get(t, noekkel, "/accounts")?, "kontoene")?;
    let kontoer = kontoer["accounts"].as_array().cloned().unwrap_or_default();
    let nr_av = |k: &serde_json::Value| k["accountNumber"].as_str().unwrap_or("").to_string();
    let navn_av = |k: &serde_json::Value| k["name"].as_str().unwrap_or("").to_string();
    let valgt = match (konto, kontoer.as_slice()) {
        (_, []) => return Err("Folio ga ingen kontoer for denne nøkkelen.".into()),
        (Some(v), alle) => alle.iter().find(|k| navn_av(k) == v || (!sifre(v).is_empty() && sifre(&nr_av(k)) == sifre(v))).ok_or_else(|| format!("Fant ingen konto som heter eller har nummeret «{v}»."))?,
        (None, [en]) => en,
        (None, alle) => return Err(format!("Selskapet har flere kontoer i Folio. Velg én med --konto <nummer eller navn>:\n{}", alle.iter().map(|k| format!("  {}  {}", nr_av(k), navn_av(k))).collect::<Vec<_>>().join("\n"))),
    };
    let nr = nr_av(valgt);
    // Nummeret settes inn i adressen, og skal ikke kunne peke et annet sted.
    if nr.is_empty() || !nr.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Err("Kontonummeret fra Folio har et uventet format, og brukes ikke.".into());
    }
    let (fra, til) = (format!("{aar}-01-01"), format!("{aar}-12-31"));
    let svar = maa(get(t, noekkel, &format!("/accounts/{nr}/transactions?startDate={fra}&endDate={til}"))?, "transaksjonene")?;
    let mut rader: Vec<(String, String, i64)> = Vec::new();
    for (n, tx) in svar["transactions"]["booked"].as_array().into_iter().flatten().enumerate() {
        let dato: String = tx["bookingDate"].as_str().unwrap_or("").chars().take(10).collect();
        if chrono::NaiveDate::parse_from_str(&dato, "%Y-%m-%d").is_err() {
            return Err(format!("Transaksjon {} fra Folio mangler en gyldig dato.", n + 1));
        }
        let ore = til_ore(&tx["transactionAmount"]["amount"]).ok_or_else(|| format!("Transaksjonen {dato} fra Folio har et beløp Ekorn ikke kan lese. Ingenting er skrevet."))?;
        if !dato.starts_with(&aar.to_string()) {
            continue;
        }
        let tekst = [tx["description"].as_str(), tx["creditor"]["name"].as_str(), tx["debtor"]["name"].as_str()].into_iter().flatten().map(|s| s.split_whitespace().collect::<Vec<_>>().join(" ")).find(|s| !s.is_empty()).unwrap_or_else(|| "Uten tekst fra banken".into());
        rader.push((dato, tekst, ore));
    }
    if rader.is_empty() {
        return Err(format!("Folio har ingen transaksjoner på kontoen i {aar}. Ingenting er skrevet."));
    }
    rader.sort_by(|a, b| a.0.cmp(&b.0));
    let mut csv = String::from("dato,beskrivelse,belop\n");
    for (dato, tekst, ore) in &rader {
        let tekst = if tekst.contains([',', '"', ';']) { format!("\"{}\"", tekst.replace('"', "\"\"")) } else { tekst.clone() };
        csv += &format!("{dato},{tekst},{}{}.{:02}\n", if *ore < 0 { "-" } else { "" }, ore.abs() / 100, ore.abs() % 100);
    }
    let netto: i64 = rader.iter().map(|r| r.2).sum();
    let mut linjer = vec![
        format!("Konto i Folio: {} ({})", navn_av(valgt), nr),
        format!("{} transaksjoner i {aar}. Inn {}, ut {}, netto {}.", rader.len(), kr(rader.iter().map(|r| r.2.max(0)).sum()), kr(rader.iter().map(|r| r.2.min(0)).sum()), kr(netto)),
    ];
    // Krysskontroll: saldo 1.1 + netto skal bli saldo 31.12. Saldoen er en kontroll, ikke et krav.
    let mut saldo = |dato: &str, felt: &str| get(t, noekkel, &format!("/accounts/{nr}/balance/{dato}")).ok().and_then(Result::ok).and_then(|j| til_ore(&j[felt]));
    match (saldo(&fra, "incomingBalance"), saldo(&til, "outgoingBalance")) {
        (Some(inn), Some(ut)) if inn + netto == ut => linjer.push(format!("OK: saldo 01.01 ({}) pluss netto er saldo 31.12 ({}).", kr(inn), kr(ut))),
        (Some(inn), Some(ut)) => linjer.push(format!("AVVIK: saldo 01.01 ({}) pluss netto gir {}, men Folio oppgir {} per 31.12. Forskjellen er {}. En transaksjon mangler eller har et uventet beløp: kontroller mot kontoutskriften før du fører.", kr(inn), kr(inn + netto), kr(ut), kr((inn + netto - ut).abs()))),
        _ => linjer.push("Saldoen er ikke tilgjengelig fra Folio (kontoen var ikke åpen på datoen, eller året er ikke over). Kontroller mot kontoutskriften selv.".into()),
    }
    Ok(Folio { csv, linjer })
}
