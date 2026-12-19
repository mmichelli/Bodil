//! Kontoutskrift i ISO 20022 (camt.053), formatet bankene leverer til regnskapssystemer.

use std::fs;

use bodil_core::{kjerne, veiviser};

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
        // En tilbakeført belastning er penger inn.
        post("50.00", "NOK", "DBIT", "BOOK", "2025-04-01", "<RvslInd>true</RvslInd><AddtlNtryInf>Gebyr tilbakeført</AddtlNtryInf>"),
        // Det som ikke er bokført ennå er ikke en transaksjon.
        post("999.00", "NOK", "DBIT", "PDNG", "2025-12-31", "<AddtlNtryInf>Reservert</AddtlNtryInf>"),
    ].concat());
    let csv = veiviser::camt053_til_csv(&xml).unwrap();
    let linjer = veiviser::les_bankeksport(&csv, 2025).unwrap();
    assert_eq!(linjer.iter().map(|l| (l.dato.as_str(), l.belop)).collect::<Vec<_>>(), [("2025-01-15", -5000), ("2025-03-31", 1_250_000), ("2025-04-01", 5000)]);
    assert_eq!(linjer[0].beskrivelse, "Gebyr kontohold");
    assert_eq!(linjer[1].beskrivelse, "Utbytte, vedtatt \"2025\" Fjordheim Teknologi AS");
    // Kontonummeret hører ikke hjemme i regnskapsfilene.
    assert!(!csv.contains("NO9386011117947"), "{csv}");
}

#[test]
fn det_bodil_ikke_kan_lese_sikkert_stopper_importen() {
    let valuta = veiviser::camt053_til_csv(&utskrift(&post("10.00", "EUR", "CRDT", "BOOK", "2025-02-01", ""))).unwrap_err();
    assert!(valuta.contains("EUR") && valuta.contains("2025-02-01"), "{valuta}");
    let retning = veiviser::camt053_til_csv(&utskrift(&post("10.00", "NOK", "ANNET", "BOOK", "2025-02-01", ""))).unwrap_err();
    assert!(retning.contains("CdtDbtInd"), "{retning}");
    assert!(veiviser::camt053_til_csv(&utskrift(&post("ti", "NOK", "CRDT", "BOOK", "2025-02-01", ""))).is_err());
    assert!(veiviser::camt053_til_csv(&utskrift("")).unwrap_err().contains("ingen bokførte"));
    assert!(veiviser::camt053_til_csv("<a><b></a>").is_err());
    // Andre ISO 20022-meldinger, som en betalingsfil, er ikke en kontoutskrift.
    assert!(veiviser::camt053_til_csv("<Document><CstmrCdtTrfInitn/></Document>").unwrap_err().contains("camt.053"));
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
