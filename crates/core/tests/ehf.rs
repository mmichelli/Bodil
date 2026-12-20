//! Elektronisk faktura (EHF, Peppol BIS Billing 3.0). Fra 1. januar 2027 skal kjøp fra andre
//! bokføringspliktige mottas i elektronisk fakturaformat (bokføringsloven § 10 annet ledd),
//! og fakturaen oppbevares i sitt opprinnelige format (§ 13 annet ledd). Ekorn leser den,
//! foreslår banklinja, og legger fila ved urørt.

use chrono::NaiveDate;
use ekorn_core::bilagsforslag::{Kandidat, Styrke};
use ekorn_core::ehf::{self, Slag};

fn fil(navn: &str) -> Vec<u8> {
    std::fs::read(format!("{}/tests/data/ehf/{navn}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

fn dag(s: &str) -> NaiveDate {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
}

#[test]
fn en_faktura_leses() {
    let f = ehf::les(&fil("faktura.xml")).unwrap();
    assert_eq!(f.slag, Slag::Faktura);
    assert_eq!(f.nummer, "2027-118");
    assert_eq!(f.dato, dag("2027-01-20"));
    assert_eq!(f.forfall, Some(dag("2027-02-03")));
    assert_eq!(f.selger, "Tallknuser Regnskap AS");
    assert_eq!(f.selger_org.as_deref(), Some("920000010"));
    assert_eq!(f.kjoper_org.as_deref(), Some("915429882"));
    assert_eq!(f.ore, 625_000);
    assert_eq!(f.valuta, "NOK");
    assert_eq!(f.kid.as_deref(), Some("0001234567895"));
}

#[test]
fn konvolutten_fra_aksesspunktet_gjoer_ingen_forskjell() {
    let a = ehf::les(&fil("faktura.xml")).unwrap();
    let b = ehf::les(&fil("faktura_sbd.xml")).unwrap();
    assert_eq!((a.nummer, a.ore, a.selger), (b.nummer, b.ore, b.selger));
}

#[test]
fn en_kreditnota_leses_som_kreditnota() {
    let k = ehf::les(&fil("kreditnota.xml")).unwrap();
    assert_eq!(k.slag, Slag::Kreditnota);
    assert_eq!(k.ore, 125_000);
    assert_eq!(k.forfall, None);
}

#[test]
fn annet_enn_ehf_gir_en_forklaring() {
    assert!(ehf::les(b"%PDF-1.4").unwrap_err().contains("EHF"));
    assert!(ehf::les(b"<?xml version=\"1.0\"?><foo/>").unwrap_err().contains("EHF"));
    let uten_sum = String::from_utf8(fil("faktura.xml")).unwrap().replace("<cbc:PayableAmount currencyID=\"NOK\">6250.00</cbc:PayableAmount>", "");
    assert!(ehf::les(uten_sum.as_bytes()).unwrap_err().contains("beløp"));
}

#[test]
fn er_ehf_ser_paa_innholdet_ikke_navnet() {
    assert!(ehf::er_ehf(&fil("faktura.xml")));
    assert!(ehf::er_ehf(&fil("faktura_sbd.xml")));
    assert!(!ehf::er_ehf(b"%PDF-1.4"));
    assert!(!ehf::er_ehf(b"<html></html>"));
}

#[test]
fn sammendraget_er_lesbart() {
    let s = ehf::sammendrag(&ehf::les(&fil("faktura.xml")).unwrap());
    assert!(s.contains("2027-118") && s.contains("Tallknuser Regnskap AS") && s.contains("20.01.2027") && s.contains("6 250,00"), "{s}");
}

fn linje(nr: usize, ore: i64, dato: &str, tekst: &str) -> Kandidat {
    Kandidat { nr, ore, dato: dag(dato), tekst: tekst.into() }
}

#[test]
fn riktig_belop_dato_og_navn_er_sikkert() {
    let f = ehf::les(&fil("faktura.xml")).unwrap();
    let k = [linje(1, 625_000, "2027-02-02", "Nettgiro til Tallknuser Regnskap"), linje(2, 9_900, "2027-02-02", "Gebyr")];
    let forslag = ehf::foreslaa(&f, &k);
    assert_eq!(forslag.len(), 1);
    assert_eq!((forslag[0].nr, forslag[0].styrke), (1, Styrke::Sikkert));
}

#[test]
fn kid_i_bankteksten_holder_som_navn() {
    let f = ehf::les(&fil("faktura.xml")).unwrap();
    let k = [linje(4, 625_000, "2027-02-03", "Betaling KID 0001234567895")];
    assert_eq!(ehf::foreslaa(&f, &k)[0].styrke, Styrke::Sikkert);
}

#[test]
fn to_linjer_med_samme_belop_er_bare_mulig() {
    let f = ehf::les(&fil("faktura.xml")).unwrap();
    let k = [linje(1, 625_000, "2027-02-02", "Overføring"), linje(2, 625_000, "2027-02-10", "Overføring")];
    let forslag = ehf::foreslaa(&f, &k);
    assert_eq!(forslag.len(), 2);
    assert!(forslag.iter().all(|f| f.styrke == Styrke::Mulig));
}

#[test]
fn betaling_foer_fakturadatoen_passer_ikke() {
    let f = ehf::les(&fil("faktura.xml")).unwrap();
    let k = [linje(1, 625_000, "2027-01-02", "Tallknuser Regnskap")];
    assert_eq!(ehf::foreslaa(&f, &k)[0].styrke, Styrke::DatoPasserIkke);
}

#[test]
fn et_annet_belop_gir_ingen_forslag() {
    let f = ehf::les(&fil("faktura.xml")).unwrap();
    assert!(ehf::foreslaa(&f, &[linje(1, 500_000, "2027-02-02", "Tallknuser Regnskap")]).is_empty());
}

#[test]
fn en_kreditnota_er_aldri_sikker() {
    let k = ehf::les(&fil("kreditnota.xml")).unwrap();
    let forslag = ehf::foreslaa(&k, &[linje(1, 125_000, "2027-02-02", "Tallknuser Regnskap")]);
    assert_eq!(forslag[0].styrke, Styrke::Mulig);
}
