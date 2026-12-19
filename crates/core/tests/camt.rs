//! Kontoutskrift i ISO 20022 (camt.053), formatet bankene leverer til regnskapssystemer.

use std::fs;

use ekorn_core::{kjerne, veiviser};

fn utskrift(poster: &str) -> String {
    format!(r#"<?xml version="1.0" encoding="UTF-8"?>
<Document xmlns="urn:iso:std:iso:20022:tech:xsd:camt.053.001.02"><BkToCstmrStmt><GrpHdr><MsgId>1</MsgId></GrpHdr>
<Stmt><Id>1</Id><Acct><Id><IBAN>NO9386011117947</IBAN></Id><Ccy>NOK</Ccy></Acct>{poster}</Stmt></BkToCstmrStmt></Document>"#)
}

fn post(belop: &str, valuta: &str, retning: &str, status: &str, dato: &str, resten: &str) -> String {
    format!("<Ntry><Amt Ccy=\"{valuta}\">{belop}</Amt><CdtDbtInd>{retning}</CdtDbtInd><Sts>{status}</Sts><BookgDt><Dt>{dato}</Dt></BookgDt>{resten}</Ntry>")
}

#[test]
fn bokfoerte_poster_blir_banklinjer_med_fortegn_og_tekst() {
    let xml = utskrift(&[
        post("50.00", "NOK", "DBIT", "BOOK", "2025-01-15", "<AddtlNtryInf>Gebyr kontohold</AddtlNtryInf>"),
        post("12500.00", "NOK", "CRDT", "BOOK", "2025-03-31", "<NtryDtls><TxDtls><RltdPties><Dbtr><Nm>Fjordheim Teknologi AS</Nm></Dbtr></RltdPties><RmtInf><Ustrd>Utbytte, vedtatt \"2025\"</Ustrd></RmtInf></TxDtls></NtryDtls>"),
        // CdtDbtInd er retningen pengene faktisk gikk. RvslInd sier bare at posten er en
        // tilbakeføring: en tilbakeført belastning står som CRDT, og er penger inn.
        post("50.00", "NOK", "CRDT", "BOOK", "2025-04-01", "<RvslInd>true</RvslInd><AddtlNtryInf>Gebyr tilbakeført</AddtlNtryInf>"),
        // Det som ikke er bokført ennå er ikke en transaksjon.
        post("999.00", "NOK", "DBIT", "PDNG", "2025-12-31", "<AddtlNtryInf>Reservert</AddtlNtryInf>"),
    ].concat());
    let (csv, merknader) = veiviser::camt053_til_csv(&xml, 2025).unwrap();
    assert!(merknader.iter().any(|m| m.contains("1 post") && m.contains("ikke bokført")), "det som utelates sies: {merknader:?}");
    let linjer = veiviser::les_bankeksport(&csv, 2025).unwrap();
    assert_eq!(linjer.iter().map(|l| (l.dato.as_str(), l.belop)).collect::<Vec<_>>(), [("2025-01-15", -5000), ("2025-03-31", 1_250_000), ("2025-04-01", 5000)]);
    assert_eq!(linjer[0].beskrivelse, "Gebyr kontohold");
    assert_eq!(linjer[1].beskrivelse, "Utbytte, vedtatt \"2025\" Fjordheim Teknologi AS");
    // Kontonummeret hører ikke hjemme i regnskapsfilene.
    assert!(!csv.contains("NO9386011117947"), "{csv}");
}

#[test]
fn det_ekorn_ikke_kan_lese_sikkert_stopper_importen() {
    let valuta = veiviser::camt053_til_csv(&utskrift(&post("10.00", "EUR", "CRDT", "BOOK", "2025-02-01", "")), 2025).unwrap_err();
    assert!(valuta.contains("EUR") && valuta.contains("2025-02-01"), "{valuta}");
    let retning = veiviser::camt053_til_csv(&utskrift(&post("10.00", "NOK", "ANNET", "BOOK", "2025-02-01", "")), 2025).unwrap_err();
    assert!(retning.contains("CdtDbtInd"), "{retning}");
    assert!(veiviser::camt053_til_csv(&utskrift(&post("ti", "NOK", "CRDT", "BOOK", "2025-02-01", "")), 2025).is_err());
    assert!(veiviser::camt053_til_csv(&utskrift(""), 2025).unwrap_err().contains("ingen bokførte"));
    assert!(veiviser::camt053_til_csv("<a><b></a>", 2025).is_err());
    // Andre ISO 20022-meldinger, som en betalingsfil, er ikke en kontoutskrift.
    assert!(veiviser::camt053_til_csv("<Document><CstmrCdtTrfInitn/></Document>", 2025).unwrap_err().contains("camt.053"));
}

#[test]
fn veiviseren_tar_imot_fila_rett_fra_banken() {
    let t = tempfile::tempdir().unwrap();
    let fil = t.path().join("utskrift.xml");
    let xml = utskrift(&post("50.00", "NOK", "DBIT", "BOOK", "2025-01-15", "<AddtlNtryInf>Gebyr kontohold</AddtlNtryInf>"));
    fs::write(&fil, &xml).unwrap();
    assert_eq!(kjerne::veiviser_hent_bank(t.path(), 2025, &fil).unwrap(), 1);
    assert_eq!(fs::read_to_string(t.path().join("2025/bankeksport.csv")).unwrap(), "dato,beskrivelse,belop\n2025-01-15,Gebyr kontohold,-50.00\n");
    assert_eq!(fs::read_to_string(&fil).unwrap(), xml, "fila fra banken står urørt");
    // En utskrift for et annet år avvises som før.
    let t2 = tempfile::tempdir().unwrap();
    assert!(kjerne::veiviser_hent_bank(t2.path(), 2024, &fil).is_err());
    assert!(!t2.path().join("2024/bankeksport.csv").exists());
}

fn saldo(slag: &str, belop: &str) -> String {
    format!("<Bal><Tp><CdOrPrtry><Cd>{slag}</Cd></CdOrPrtry></Tp><Amt Ccy=\"NOK\">{belop}</Amt><CdtDbtInd>CRDT</CdtDbtInd><Dt><Dt>2025-12-31</Dt></Dt></Bal>")
}

/// Fjerde runde brukertester.
#[test]
fn en_tilbakefoering_snur_ikke_fortegnet() {
    let xml = utskrift(&[post("500.00", "NOK", "CRDT", "BOOK", "2025-03-03", "<RvslInd>true</RvslInd><AddtlNtryInf>Reversering</AddtlNtryInf>"), post("75.00", "NOK", "DBIT", "BOOK", "2025-03-04", "<RvslInd>true</RvslInd><AddtlNtryInf>Rettet rente</AddtlNtryInf>")].concat());
    let (csv, _) = veiviser::camt053_til_csv(&xml, 2025).unwrap();
    assert_eq!(csv, "dato,beskrivelse,belop\n2025-03-03,Reversering,500.00\n2025-03-04,Rettet rente,-75.00\n");
}

#[test]
fn to_kontoer_i_samme_fil_blandes_ikke() {
    let en = "<Stmt><Acct><Id><IBAN>NO1</IBAN></Id></Acct>".to_string() + &post("1.00", "NOK", "CRDT", "BOOK", "2025-01-01", "") + "</Stmt>";
    let xml = format!("<Document><BkToCstmrStmt>{en}{}</BkToCstmrStmt></Document>", en.replace("NO1", "NO2"));
    let e = veiviser::camt053_til_csv(&xml, 2025).unwrap_err();
    assert!(e.contains("to kontoer") || e.contains("2 kontoer"), "{e}");
    assert!(!e.contains("NO1"), "kontonummer vises ikke: {e}");
    // To utskrifter for samme konto (f.eks. én per måned) er greit.
    assert!(veiviser::camt053_til_csv(&format!("<Document><BkToCstmrStmt>{en}{en}</BkToCstmrStmt></Document>"), 2025).is_ok());
}

#[test]
fn utskriften_kontrolleres_mot_sin_egen_saldo_og_poster_utenfor_aaret_utelates_med_beskjed() {
    let poster = [post("100.00", "NOK", "CRDT", "BOOK", "2024-12-30", "<AddtlNtryInf>I fjor</AddtlNtryInf>"), post("50.00", "NOK", "DBIT", "BOOK", "2025-01-15", "<AddtlNtryInf>Gebyr</AddtlNtryInf>")].concat();
    let (csv, merknader) = veiviser::camt053_til_csv(&utskrift(&poster), 2025).unwrap();
    assert_eq!(csv, "dato,beskrivelse,belop\n2025-01-15,Gebyr,-50.00\n");
    assert!(merknader.iter().any(|m| m.contains("1 post") && m.contains("utenfor 2025")), "{merknader:?}");
    // Inngående saldo pluss postene skal gi utgående saldo. Hvis ikke mangler det noe i fila.
    let stemmer = utskrift(&format!("{}{}{poster}", saldo("OPBD", "1000.00"), saldo("CLBD", "1050.00")));
    let (_, m) = veiviser::camt053_til_csv(&stemmer, 2025).unwrap();
    assert!(m.iter().any(|m| m.contains("henger sammen")), "{m:?}");
    let feil = utskrift(&format!("{}{}{poster}", saldo("OPBD", "1000.00"), saldo("CLBD", "99999.00")));
    assert!(veiviser::camt053_til_csv(&feil, 2025).unwrap_err().contains("henger ikke sammen"));
    // Bare poster utenfor året: ingenting å legge inn.
    assert!(veiviser::camt053_til_csv(&utskrift(&post("100.00", "NOK", "CRDT", "BOOK", "2024-12-30", "")), 2025).unwrap_err().contains("2025"));
    assert!(veiviser::camt053_til_csv(&utskrift(&post("0.00", "NOK", "CRDT", "BOOK", "2025-02-01", "")), 2025).unwrap_err().contains("beløpet 0"));
}

#[test]
fn utf16_leses_og_en_fil_uten_transaksjoner_legges_ikke_inn() {
    let t = tempfile::tempdir().unwrap();
    let xml = utskrift(&post("50.00", "NOK", "DBIT", "BOOK", "2025-01-15", "<AddtlNtryInf>Gebyr</AddtlNtryInf>")).replace("encoding=\"UTF-8\"", "encoding=\"UTF-16\"");
    let mut bytes = vec![0xff, 0xfe];
    bytes.extend(xml.encode_utf16().flat_map(u16::to_le_bytes));
    fs::write(t.path().join("u16.xml"), bytes).unwrap();
    let h = kjerne::veiviser_hent_bankfil(t.path(), 2025, &t.path().join("u16.xml")).unwrap();
    assert_eq!((h.antall, h.merknader.len()), (1, 0), "{:?}", h.merknader);
    let t2 = tempfile::tempdir().unwrap();
    fs::write(t2.path().join("tom.csv"), "dato,beskrivelse,belop\n").unwrap();
    let e = kjerne::veiviser_hent_bankfil(t2.path(), 2025, &t2.path().join("tom.csv")).unwrap_err();
    assert!(e.contains("ingen transaksjoner"), "{e}");
    assert!(!t2.path().join("2025/bankeksport.csv").exists());
    let e = kjerne::veiviser_hent_bankfil(t2.path(), 2025, &t2.path().join("finnes-ikke.csv")).unwrap_err();
    assert!(e.contains("Fant ikke") && !e.contains("os error"), "{e}");
}
