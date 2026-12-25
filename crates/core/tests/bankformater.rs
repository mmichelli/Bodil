//! Bankenes egne CSV-eksporter, og SAF-T fra et regnskapssystem, som kilde for banklinjene.
//!
//! Oppsettene under er skrevet etter hukommelsen av hvordan bankene eksporterer, ikke
//! hentet fra ekte filer. De prøver det leseren skal tåle: anførselstegn rundt
//! overskriftene, nyeste først, linjer før overskriften, reserverte poster, egne
//! kolonner for inn og ut, og en tom kolonne til slutt.

use std::fs;

use ekorn_core::{bankformater, kjerne, veiviser};

fn les(csv: &str) -> (Vec<(String, String, i64)>, Vec<String>) {
    let (ut, merknader) = bankformater::csv_fra_bank(csv, 2025).unwrap().expect("oppsettet kjennes igjen");
    let linjer = veiviser::les_bankeksport(&ut, 2025).unwrap_or_else(|e| panic!("{e}\n{ut}"));
    (linjer.into_iter().map(|l| (l.dato, l.beskrivelse, l.belop)).collect(), merknader)
}

fn l(dato: &str, tekst: &str, ore: i64) -> (String, String, i64) {
    (dato.to_string(), tekst.to_string(), ore)
}

#[test]
fn dnb_med_anfoerselstegn_og_nyeste_foerst_snus_til_eldste_foerst() {
    let csv = "\"Dato\";\"Forklaring\";\"Rentedato\";\"Ut fra konto\";\"Inn på konto\"\n\
               \"31.12.2025\";\"Kreditrenter\";\"31.12.2025\";\"\";\"163,00\"\n\
               \"31.03.2025\";\"Nettgiro fra Fjordheim Teknologi AS\";\"31.03.2025\";\"\";\"12 500,00\"\n\
               \"15.01.2025\";\"Omkostninger\";\"15.01.2025\";\"50,00\";\"\"\n\
               \"15.01.2025\";\"Årspris bedriftskonto\";\"15.01.2025\";\"1.200,00\";\"\"\n";
    let (linjer, merknader) = les(csv);
    assert_eq!(
        linjer,
        vec![l("2025-01-15", "Årspris bedriftskonto", -120_000), l("2025-01-15", "Omkostninger", -5_000), l("2025-03-31", "Nettgiro fra Fjordheim Teknologi AS", 1_250_000), l("2025-12-31", "Kreditrenter", 16_300)]
    );
    assert!(merknader.iter().any(|m| m.contains("nyeste først")), "{merknader:?}");
}

#[test]
fn sparebank1_med_tom_kolonne_til_slutt_og_minus_i_ut_kolonnen() {
    let csv = "Dato;Beskrivelse;Rentedato;Inn;Ut;Til konto;Fra konto;\n\
               15.01.2025;Gebyr;15.01.2025;;-50,00;;1234.56.78901;\n\
               31.03.2025;Utbytte;31.03.2025;12500,00;;1234.56.78901;;\n";
    let (linjer, merknader) = les(csv);
    assert_eq!(linjer, vec![l("2025-01-15", "Gebyr", -5_000), l("2025-03-31", "Utbytte", 1_250_000)]);
    assert!(merknader.is_empty(), "{merknader:?}");
}

#[test]
fn nordea_med_reservert_post_skraastrek_i_datoen_og_tekst_i_to_kolonner() {
    let csv = "Bokføringsdato;Beløp;Avsender;Mottaker;Navn;Tittel;Valuta;Betalingstype\n\
               Reservert;-999,00;6021 07 12345;;Kiwi;Varekjøp;NOK;Kortkjøp\n\
               2025/03/31;12500,00;;6021 07 12345;Fjordheim Teknologi AS;Utbytte;NOK;Innbetaling\n\
               2025/01/15;-50,00;6021 07 12345;;;Gebyr;NOK;Gebyr\n";
    let (linjer, merknader) = les(csv);
    assert_eq!(linjer, vec![l("2025-01-15", "Gebyr", -5_000), l("2025-03-31", "Utbytte Fjordheim Teknologi AS", 1_250_000)]);
    assert!(merknader.iter().any(|m| m.contains("1 linje") && m.contains("reservert")), "det som utelates sies: {merknader:?}");
}

#[test]
fn danske_bank_med_status_og_saldo() {
    let csv = "\"Dato\";\"Kategori\";\"Underkategori\";\"Tekst\";\"Beløp\";\"Saldo\";\"Status\";\"Avstemt\"\n\
               \"15.01.2025\";\"Gebyrer\";\"\";\"Gebyr\";\"-50,00\";\"44.950,00\";\"Utført\";\"Nei\"\n\
               \"30.12.2025\";\"\";\"\";\"Overføring\";\"-100,00\";\"\";\"Venter\";\"Nei\"\n";
    let (linjer, merknader) = les(csv);
    assert_eq!(linjer, vec![l("2025-01-15", "Gebyr", -5_000)]);
    assert!(merknader.iter().any(|m| m.contains("1 linje")), "{merknader:?}");
}

#[test]
fn linjer_foer_overskriften_og_en_sumlinje_til_slutt() {
    let csv = "Kontoutskrift\nKonto: 1234.56.78901\nPeriode: 01.01.2025 - 31.12.2025\n\n\
               Bokført dato,Rentedato,Tekst,Beløp\n\
               15.01.2025,15.01.2025,Gebyr,\"-50,00\"\n\
               ,,Sum,\"-50,00\"\n";
    let (linjer, merknader) = les(csv);
    assert_eq!(linjer, vec![l("2025-01-15", "Gebyr", -5_000)]);
    assert!(merknader.iter().any(|m| m.contains("Sum")), "{merknader:?}");
}

#[test]
fn annen_valuta_stopper_importen() {
    let csv = "Bokføringsdato;Beløp;Navn;Tittel;Valuta\n2025/03/31;100,00;Acme;Faktura;EUR\n";
    let feil = bankformater::csv_fra_bank(csv, 2025).unwrap_err();
    assert!(feil.contains("linje 2") && feil.contains("EUR"), "{feil}");
}

#[test]
fn det_som_ikke_kan_leses_sikkert_stopper_med_linjenummer() {
    for (csv, ord) in [
        ("Dato;Tekst;Beløp\n15.01.2025;Gebyr;femti\n", "gyldig beløp"),
        ("Dato;Tekst;Beløp\n15.13.2025;Gebyr;-50\n", "gyldig dato"),
        ("Dato;Tekst;Beløp\n15.01.2024;Gebyr;-50\n", "utenfor 2025"),
        ("Dato;Tekst;Inn;Ut\n15.01.2025;Gebyr;50;50\n", "både inn og ut"),
        ("Dato;Tekst;Beløp\n;Gebyr;-50\n", "mangler dato"),
        ("Dato;Tekst;Beløp\n15.01.2025;;-50\n", "mangler beskrivelse"),
    ] {
        let feil = bankformater::csv_fra_bank(csv, 2025).unwrap_err();
        assert!(feil.contains("linje 2") && feil.contains(ord), "{csv:?} ga: {feil}");
    }
}

#[test]
fn en_fil_uten_gjenkjennelig_overskrift_overlates_til_den_vanlige_leseren() {
    assert_eq!(bankformater::csv_fra_bank("a;b;c\n1;2;3\n", 2025).unwrap(), None);
}

// --- SAF-T fra et regnskapssystem (Tripletex, Fiken, Visma, PowerOffice) -------------

const EGEN: &str = include_str!("../../../tests/fixtures/utdata/grunn.saf-t.1.30.xml");

#[test]
fn saf_t_gir_linjene_paa_bankkontoen() {
    let (csv, merknader) = bankformater::saft_til_csv(EGEN, 2025).unwrap();
    let linjer = veiviser::les_bankeksport(&csv, 2025).unwrap();
    assert_eq!(linjer[0].dato, "2025-01-15");
    assert_eq!(linjer[0].beskrivelse, "Gebyr kontohold");
    assert_eq!(linjer[0].belop, -5_000);
    assert_eq!(linjer[1].belop, 1_250_000, "debet på bankkontoen er penger inn");
    // Åpningssaldoen 45 000 og utgående 67 413 står i fila: linjene skal forklare forskjellen.
    assert_eq!(linjer.iter().map(|l| l.belop).sum::<i64>(), 2_241_300);
    assert!(merknader.iter().any(|m| m.contains("1920") && m.contains("67 413")), "{merknader:?}");
}

#[test]
fn saf_t_som_ikke_gaar_opp_mot_egen_saldo_stopper() {
    let xml = EGEN.replace("<ClosingDebitBalance>67413.00</ClosingDebitBalance>", "<ClosingDebitBalance>67000.00</ClosingDebitBalance>");
    let feil = bankformater::saft_til_csv(&xml, 2025).unwrap_err();
    assert!(feil.contains("1920") && feil.contains("går ikke opp"), "{feil}");
}

#[test]
fn saf_t_med_to_bankkontoer_stopper() {
    let xml = EGEN.replacen("<AccountID>1920</AccountID>\n<ValueDate>2025-03-31</ValueDate>", "<AccountID>1930</AccountID>\n<ValueDate>2025-03-31</ValueDate>", 1);
    assert_ne!(xml, EGEN);
    let feil = bankformater::saft_til_csv(&xml, 2025).unwrap_err();
    assert!(feil.contains("1920") && feil.contains("1930") && feil.contains("én bankkonto"), "{feil}");
}

#[test]
fn saf_t_for_et_annet_aar_eller_uten_banklinjer_stopper() {
    let feil = bankformater::saft_til_csv(EGEN, 2024).unwrap_err();
    assert!(feil.contains("2024"), "{feil}");
    let uten = EGEN.replace("<AccountID>1920</AccountID>\n<ValueDate>", "<AccountID>2990</AccountID>\n<ValueDate>");
    let feil = bankformater::saft_til_csv(&uten, 2025).unwrap_err();
    assert!(feil.contains("bankkonto"), "{feil}");
}

#[test]
fn saf_t_i_annen_valuta_stopper() {
    let xml = EGEN.replace("<DefaultCurrencyCode>NOK</DefaultCurrencyCode>", "<DefaultCurrencyCode>SEK</DefaultCurrencyCode>");
    assert!(bankformater::saft_til_csv(&xml, 2025).unwrap_err().contains("SEK"));
}

#[test]
fn skatteetatens_eksempelfil_leses_eller_avvises_med_grunn() {
    // Eksempelfila er ikke et holdingselskap. Den skal enten gi linjer eller en feil som
    // sier hvorfor, aldri krasje.
    let xml = include_str!("../../../tests/fixtures/saf-t/skatteetaten-eksempel.1.30.xml");
    match bankformater::saft_til_csv(xml, 2025) {
        Ok((csv, _)) => assert!(!veiviser::les_bankeksport(&csv, 2025).unwrap().is_empty()),
        Err(e) => assert!(e.len() > 20, "{e}"),
    }
}

// --- Gjennom appen --------------------------------------------------------------------

#[test]
fn appen_tar_imot_bankens_fil_og_skriver_sin_egen() {
    let t = tempfile::tempdir().unwrap();
    fs::write(t.path().join("dnb.csv"), "\"Dato\";\"Forklaring\";\"Rentedato\";\"Ut fra konto\";\"Inn på konto\"\n\"31.03.2025\";\"Utbytte\";\"31.03.2025\";\"\";\"12 500,00\"\n\"15.01.2025\";\"Omkostninger\";\"15.01.2025\";\"50,00\";\"\"\n").unwrap();
    let h = kjerne::veiviser_hent_bankfil(t.path(), 2025, &t.path().join("dnb.csv")).unwrap();
    assert_eq!(h.antall, 2);
    assert!(!h.merknader.is_empty());
    let skrevet = fs::read_to_string(t.path().join("2025/bankeksport.csv")).unwrap();
    assert!(skrevet.starts_with("dato,beskrivelse,belop\n2025-01-15,Omkostninger,-50.00\n"), "{skrevet}");
}

#[test]
fn appen_tar_imot_saf_t_og_lar_en_egen_csv_staa_uroert() {
    let t = tempfile::tempdir().unwrap();
    fs::write(t.path().join("tripletex.xml"), EGEN).unwrap();
    let h = kjerne::veiviser_hent_bankfil(t.path(), 2025, &t.path().join("tripletex.xml")).unwrap();
    assert!(h.antall >= 2);
    let t2 = tempfile::tempdir().unwrap();
    let egen = "dato;beskrivelse;belop;folio_id\n2025-01-15;Gebyr;-50;abc\n";
    fs::write(t2.path().join("b.csv"), egen).unwrap();
    kjerne::veiviser_hent_bankfil(t2.path(), 2025, &t2.path().join("b.csv")).unwrap();
    assert_eq!(fs::read_to_string(t2.path().join("2025/bankeksport.csv")).unwrap(), egen);
}

// --- På engelsk -------------------------------------------------------------------------

fn uten_norske_bokstaver(tekst: &str) -> bool {
    !tekst.contains(['æ', 'ø', 'å', 'Æ', 'Ø', 'Å'])
}

#[test]
fn paa_engelsk_sier_feilen_linja_hva_som_er_galt_og_hva_som_gjoeres() {
    use ekorn_core::sprak::{self, Sprak};
    let feil = sprak::med(Sprak::En, || bankformater::csv_fra_bank("Date;Text;Amount\n15.13.2025;Fee;-50\n", 2025).unwrap_err());
    assert_eq!(feil, "Bank file, line 2: \"15.13.2025\" is not a valid date. Write the date as YYYY-MM-DD or DD.MM.YYYY.");
    let feil = sprak::med(Sprak::En, || bankformater::csv_fra_bank("Date;Text;Amount\n15.01.2024;Fee;-50\n", 2025).unwrap_err());
    assert!(feil.starts_with("Bank file, line 2:") && feil.contains("Download only the transactions for 2025 from the bank."), "{feil}");
    let feil = sprak::med(Sprak::En, || bankformater::csv_fra_bank("Date;Text;Amount;Currency\n15.01.2025;Fee;-50;EUR\n", 2025).unwrap_err());
    assert!(feil.contains("line 2") && feil.contains("EUR") && feil.contains("in NOK") && uten_norske_bokstaver(&feil), "{feil}");
}

#[test]
fn paa_engelsk_er_merknadene_engelske_og_fila_som_skrives_den_samme() {
    use ekorn_core::sprak::{self, Sprak};
    let csv = "Account 1234\nDate;Text;Amount;Status\n31.03.2025;Dividend;12500,00;\n20.03.2025;Card;-10,00;Pending\n15.01.2025;Fee;-50,00;\n";
    let (fil_nb, _) = sprak::med(Sprak::Nb, || bankformater::csv_fra_bank(csv, 2025).unwrap().unwrap());
    let (fil_en, merknader) = sprak::med(Sprak::En, || bankformater::csv_fra_bank(csv, 2025).unwrap().unwrap());
    assert_eq!(fil_nb, fil_en, "bankeksport.csv er Ekorns format, og er det samme på alle språk");
    assert!(fil_en.starts_with("dato,beskrivelse,belop\n2025-01-15,Fee,-50.00\n"), "{fil_en}");
    let tekst = merknader.join("\n");
    assert!(tekst.contains("The header is on line 2") && tekst.contains("newest first") && tekst.contains("1 line is reserved or pending"), "{tekst}");
    assert!(uten_norske_bokstaver(&tekst), "{tekst}");
    // SAF-T: det samme.
    let (saft_nb, _) = sprak::med(Sprak::Nb, || bankformater::saft_til_csv(EGEN, 2025).unwrap());
    let (saft_en, merknader) = sprak::med(Sprak::En, || bankformater::saft_til_csv(EGEN, 2025).unwrap());
    assert_eq!(saft_nb, saft_en);
    assert!(merknader.iter().any(|m| m.starts_with("Account 1920 in the SAF-T file adds up")), "{merknader:?}");
}

/// Kontoutskriften lastet ned som regneark eller PDF: meldingen sier hva fila er, og viser
/// ikke uleselige tegn fra innholdet.
#[test]
fn et_regneark_eller_en_pdf_er_ikke_en_bankeksport() {
    for (innhold, slag) in [("PK\u{3}\u{4}\u{14}\u{0}[Content_Types].xml", "Excel"), ("%PDF-1.4\n1 0 obj", "PDF"), ("\u{d0}\u{cf}\u{11}\u{e0}Workbook", "Excel")] {
        let e = ekorn_core::veiviser::les_bankeksport(innhold, 2025).unwrap_err();
        assert!(e.contains(slag) && e.contains("CSV") && !e.contains("Content_Types") && !e.contains("obj"), "{e}");
    }
}
