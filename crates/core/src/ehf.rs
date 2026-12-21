//! Elektronisk faktura: EHF og Peppol BIS Billing 3.0 (UBL 2.1 Invoice og CreditNote), med
//! eller uten konvolutten (StandardBusinessDocument) et aksesspunkt legger rundt.
//!
//! Fra 1. januar 2027 skal kjøp fra andre bokføringspliktige mottas i elektronisk
//! fakturaformat (bokføringsloven § 10 annet ledd), og en elektronisk faktura skal oppbevares
//! i sitt opprinnelige format (§ 13 annet ledd). Ekorn leser fakturaen for å foreslå
//! banklinja og vise den lesbart. Fila selv legges ved urørt.

use chrono::NaiveDate;

use crate::bilagsforslag::{Forslag, Kandidat, Styrke};
use crate::tr;

const UBL_FAKTURA: &str = "urn:oasis:names:specification:ubl:schema:xsd:Invoice-2";
const UBL_KREDITNOTA: &str = "urn:oasis:names:specification:ubl:schema:xsd:CreditNote-2";
const CBC: &str = "urn:oasis:names:specification:ubl:schema:xsd:CommonBasicComponents-2";
const CAC: &str = "urn:oasis:names:specification:ubl:schema:xsd:CommonAggregateComponents-2";

/// Så lenge etter fakturadatoen betalingen kan komme.
const DAGER_ETTER: i64 = 90;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slag {
    Faktura,
    Kreditnota,
}

#[derive(Debug, Clone)]
pub struct Ehf {
    pub slag: Slag,
    pub nummer: String,
    pub dato: NaiveDate,
    pub forfall: Option<NaiveDate>,
    pub selger: String,
    pub selger_org: Option<String>,
    pub kjoper_org: Option<String>,
    /// Beløpet å betale (PayableAmount), i øre, uten fortegn.
    pub ore: i64,
    pub valuta: String,
    pub kid: Option<String>,
}

/// Rotelementet til fakturaen, også inne i konvolutten.
fn dokument<'a>(d: &'a roxmltree::Document) -> Option<roxmltree::Node<'a, 'a>> {
    d.descendants().find(|n| n.is_element() && matches!(n.tag_name().namespace(), Some(UBL_FAKTURA | UBL_KREDITNOTA)) && matches!(n.tag_name().name(), "Invoice" | "CreditNote"))
}

/// Om bytene er en EHF-faktura eller -kreditnota. Ser på innholdet, ikke på filnavnet.
pub fn er_ehf(bytes: &[u8]) -> bool {
    std::str::from_utf8(bytes).ok().and_then(|t| roxmltree::Document::parse(t.trim_start_matches('\u{feff}')).ok()).is_some_and(|d| dokument(&d).is_some())
}

fn barn<'a>(n: roxmltree::Node<'a, 'a>, ns: &str, navn: &str) -> Option<roxmltree::Node<'a, 'a>> {
    n.children().find(|c| c.is_element() && c.tag_name().namespace() == Some(ns) && c.tag_name().name() == navn)
}

/// Følger en sti av (cac …, cbc til slutt) og gir teksten.
fn tekst(n: roxmltree::Node, sti: &[&str]) -> Option<String> {
    let mut naa = n;
    for (i, del) in sti.iter().enumerate() {
        let ns = if i + 1 == sti.len() { CBC } else { CAC };
        naa = barn(naa, ns, del)?;
    }
    naa.text().map(str::trim).filter(|t| !t.is_empty()).map(String::from)
}

/// Et beløp i øre, med punktum som desimaltegn og høyst ett minus foran (som `folio::til_ore`).
/// Flere enn to desimaler godtas bare når resten er nuller.
fn ore(s: &str) -> Option<i64> {
    let s = s.trim();
    let (negativ, tall) = match s.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, s),
    };
    let (kr, des) = tall.split_once('.').unwrap_or((tall, ""));
    if kr.is_empty() || kr.len() > 13 || !kr.bytes().chain(des.bytes()).all(|b| b.is_ascii_digit()) || des.bytes().skip(2).any(|b| b != b'0') {
        return None;
    }
    let ore = kr.parse::<i64>().ok()? * 100 + format!("{:0<2}", &des[..des.len().min(2)]).parse::<i64>().ok()?;
    Some(if negativ { -ore } else { ore })
}

/// Leser fakturaen. Feilmeldingen sier hva som mangler, ikke hele fila.
pub fn les(bytes: &[u8]) -> Result<Ehf, String> {
    let ikke = || tr!("Fila er ikke en elektronisk faktura (EHF) Ekorn kan lese.");
    let t = std::str::from_utf8(bytes).map_err(|_| ikke())?;
    let d = roxmltree::Document::parse(t.trim_start_matches('\u{feff}')).map_err(|_| ikke())?;
    let rot = dokument(&d).ok_or_else(ikke)?;
    let slag = if rot.tag_name().name() == "CreditNote" { Slag::Kreditnota } else { Slag::Faktura };
    let mangler = |hva: &str| tr!("Den elektroniske fakturaen mangler {hva}.", hva);
    let nummer = tekst(rot, &["ID"]).ok_or_else(|| mangler(&tr!("fakturanummeret")))?;
    let dato = tekst(rot, &["IssueDate"]).and_then(|d| NaiveDate::parse_from_str(&d, "%Y-%m-%d").ok()).ok_or_else(|| mangler(&tr!("fakturadatoen")))?;
    let forfall = tekst(rot, &["DueDate"]).or_else(|| tekst(rot, &["PaymentMeans", "PaymentDueDate"])).and_then(|d| NaiveDate::parse_from_str(&d, "%Y-%m-%d").ok());
    let betalbar = barn(rot, CAC, "LegalMonetaryTotal").and_then(|m| barn(m, CBC, "PayableAmount")).ok_or_else(|| mangler(&tr!("beløpet å betale")))?;
    let ore = betalbar.text().and_then(ore).ok_or_else(|| mangler(&tr!("beløpet å betale")))?;
    let valuta = betalbar.attribute("currencyID").map(String::from).or_else(|| tekst(rot, &["DocumentCurrencyCode"])).unwrap_or_default();
    let part = |hvem: &str| barn(rot, CAC, hvem).and_then(|p| barn(p, CAC, "Party"));
    let selger_part = part("AccountingSupplierParty");
    let selger = selger_part
        .and_then(|p| tekst(p, &["PartyLegalEntity", "RegistrationName"]).or_else(|| tekst(p, &["PartyName", "Name"])))
        .ok_or_else(|| mangler(&tr!("navnet på selgeren")))?;
    let org = |p: Option<roxmltree::Node>| p.and_then(|p| tekst(p, &["PartyLegalEntity", "CompanyID"]).or_else(|| tekst(p, &["EndpointID"]))).map(|o| o.trim_end_matches("MVA").trim_start_matches("NO").trim().to_string());
    let kid = barn(rot, CAC, "PaymentMeans").and_then(|p| tekst(p, &["PaymentID"]));
    Ok(Ehf { slag, nummer, dato, forfall, selger, selger_org: org(selger_part), kjoper_org: org(part("AccountingCustomerParty")), ore, valuta, kid })
}

fn kr(ore: i64) -> String {
    let heltall = (ore / 100).to_string();
    let mut med = String::new();
    for (i, c) in heltall.chars().enumerate() {
        if i > 0 && (heltall.len() - i).is_multiple_of(3) {
            med.push(' ');
        }
        med.push(c);
    }
    format!("{med},{:02}", ore % 100)
}

/// Én linje om fakturaen, til lista og til den som skal lese den.
pub fn sammendrag(f: &Ehf) -> String {
    let dato = f.dato.format("%d.%m.%Y").to_string();
    let selger = match &f.selger_org {
        Some(o) => format!("{} ({o})", f.selger),
        None => f.selger.clone(),
    };
    let belop = format!("{} {}", kr(f.ore), if f.valuta == "NOK" { "kr".to_string() } else { f.valuta.clone() });
    match f.slag {
        Slag::Faktura => tr!("Faktura {nr} fra {selger}, datert {dato}, {belop}", nr = f.nummer, selger, dato, belop),
        Slag::Kreditnota => tr!("Kreditnota {nr} fra {selger}, datert {dato}, {belop}", nr = f.nummer, selger, dato, belop),
    }
}

fn ord(tekst: &str) -> Vec<String> {
    const VANLIGE: [&str; 6] = ["regnskap", "holding", "norge", "faktura", "konsult", "service"];
    tekst.split(|c: char| !c.is_alphanumeric()).map(str::to_lowercase).filter(|o| o.chars().count() >= 4 && o != "as" && !VANLIGE.contains(&o.as_str())).collect()
}

/// Linjene fakturaen kan høre til. Beløpet må være det samme, og betalingen komme etter
/// fakturadatoen. Sikkert bare når én linje passer, og selgeren eller KID står i bankteksten.
pub fn foreslaa(f: &Ehf, kandidater: &[Kandidat]) -> Vec<Forslag> {
    let med_belop: Vec<&Kandidat> = kandidater.iter().filter(|k| k.ore == f.ore).collect();
    let dato_ok = |k: &Kandidat| k.dato >= f.dato && (k.dato - f.dato).num_days() <= DAGER_ETTER;
    let passer: Vec<&Kandidat> = med_belop.iter().copied().filter(|k| dato_ok(k)).collect();
    if passer.is_empty() {
        return med_belop.iter().map(|k| Forslag { nr: k.nr, styrke: Styrke::DatoPasserIkke }).collect();
    }
    let navn = ord(&f.selger);
    let kjent = |k: &Kandidat| {
        let t = k.tekst.to_lowercase();
        navn.iter().any(|o| t.contains(o.as_str())) || f.kid.as_deref().is_some_and(|kid| k.tekst.contains(kid))
    };
    let sikkert = passer.len() == 1 && kjent(passer[0]) && f.slag == Slag::Faktura;
    passer.into_iter().map(|k| Forslag { nr: k.nr, styrke: if sikkert { Styrke::Sikkert } else { Styrke::Mulig } }).collect()
}

#[cfg(test)]
mod tester {
    use super::ore;

    #[test]
    fn beloepet_leses_med_fortegn_og_uten_aa_gaa_i_stykker() {
        assert_eq!(ore("6250"), Some(625_000));
        assert_eq!(ore(" 6250.5 "), Some(625_050));
        assert_eq!(ore("6250.500"), Some(625_050));
        assert_eq!(ore("-0.50"), Some(-50));
        assert_eq!(ore("-6250.00"), Some(-625_000));
        // Et tegn på flere byte i desimalene, to minus, eller for mange sifre er ikke et beløp.
        assert_eq!(ore("1.5€"), None);
        assert_eq!(ore("1.€5"), None);
        assert_eq!(ore("--5"), None);
        assert_eq!(ore("6250.501"), None);
        assert_eq!(ore("99999999999999999"), None);
        assert_eq!(ore(""), None);
        assert_eq!(ore("-"), None);
    }
}
