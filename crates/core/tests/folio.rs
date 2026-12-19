//! Henting av årets transaksjoner fra Folio, mot opptak av svar. Bare lesing.

use std::fs;

use ekorn_core::folio;
use ekorn_core::sending::{Foresporsel, Svar, Transport};

struct Opptak(Vec<(u16, String)>, Vec<Foresporsel>);

impl Transport for Opptak {
    fn send(&mut self, f: &Foresporsel) -> Result<Svar, String> {
        self.1.push(f.clone());
        let (status, kropp) = if self.0.is_empty() { panic!("uventet kall: {}", f.url) } else { self.0.remove(0) };
        Ok(Svar { status, kropp: kropp.into_bytes() })
    }
}

const KONTO: &str = r#"{"accounts":[{"accountNumber":"36061234567","name":"Drift","type":"current"}]}"#;
const TRANS: &str = r#"{"transactions":{"booked":[
 {"id":"b","bookingDate":"2025-06-03T00:00:00","description":"Til:   Kari, eier","transactionAmount":{"amount":"-1000.00"}},
 {"id":"a","bookingDate":"2025-02-01","description":"","creditor":{"name":"Datter AS"},"transactionAmount":{"amount":"1 626.50"}},
 {"id":"c","bookingDate":"2026-01-01","description":"neste år","transactionAmount":{"amount":"5.00"}}]}}"#;

fn opptak(svar: &[(u16, &str)]) -> Opptak {
    Opptak(svar.iter().map(|(s, k)| (*s, k.to_string())).collect(), Vec::new())
}

#[test]
fn aarets_transaksjoner_blir_en_bankeksport_og_saldoen_krysskontrolleres() {
    let mut o = opptak(&[(200, KONTO), (200, TRANS), (200, r#"{"incomingBalance":"100.00"}"#), (200, r#"{"outgoingBalance":"726.50"}"#)]);
    let f = folio::hent(&mut o, "hemmelig-n0kkel", 2025, None).unwrap();
    assert_eq!(f.csv, "dato,beskrivelse,belop\n2025-02-01,Datter AS,1626.50\n2025-06-03,\"Til: Kari, eier\",-1000.00\n");
    let tekst = f.linjer.join("\n");
    assert!(tekst.contains("2 transaksjoner") && tekst.contains("OK") && tekst.contains("726,50"), "{tekst}");
    assert!(!tekst.contains("hemmelig"), "{tekst}");
    // Bare lesing, mot Folio, med nøkkelen i hodet og aldri i adressen.
    assert!(o.1.iter().all(|k| k.metode == "GET" && k.url.starts_with("https://api.folio.no/v2/accounts") && !k.url.contains("hemmelig") && k.kropp.is_empty()));
    assert!(o.1[1].url.ends_with("/accounts/36061234567/transactions?startDate=2025-01-01&endDate=2025-12-31"), "{}", o.1[1].url);
    assert!(ekorn_core::veiviser::les_bankeksport(&f.csv, 2025).is_ok());
}

#[test]
fn avvik_i_saldoen_og_manglende_saldo_sies_tydelig() {
    let mut o = opptak(&[(200, KONTO), (200, TRANS), (200, r#"{"incomingBalance":"100.00"}"#), (200, r#"{"outgoingBalance":"700.00"}"#)]);
    let f = folio::hent(&mut o, "n", 2025, None).unwrap();
    assert!(f.linjer.iter().any(|l| l.contains("AVVIK") && l.contains("26,50")), "{:?}", f.linjer);
    let mut o = opptak(&[(200, KONTO), (200, TRANS), (404, ""), (404, "")]);
    let f = folio::hent(&mut o, "n", 2025, None).unwrap();
    assert!(f.linjer.iter().any(|l| l.contains("ikke tilgjengelig")), "{:?}", f.linjer);
}

#[test]
fn det_som_ikke_kan_leses_sikkert_stopper() {
    // Flere kontoer: eieren velger.
    let to = r#"{"accounts":[{"accountNumber":"1","name":"Drift"},{"accountNumber":"2","name":"Spare"}]}"#;
    let e = folio::hent(&mut opptak(&[(200, to)]), "n", 2025, None).unwrap_err();
    assert!(e.contains("--konto") && e.contains("Spare"), "{e}");
    let mut o = opptak(&[(200, to), (200, r#"{"transactions":{"booked":[]}}"#)]);
    let e = folio::hent(&mut o, "n", 2025, Some("Spare")).unwrap_err();
    assert!(e.contains("ingen transaksjoner"), "{e}");
    assert!(o.1[1].url.contains("/accounts/2/"));
    // Et beløp som mangler gjettes ikke til null.
    let uten = r#"{"transactions":{"booked":[{"bookingDate":"2025-02-01","description":"x","transactionAmount":{}}]}}"#;
    assert!(folio::hent(&mut opptak(&[(200, KONTO), (200, uten)]), "n", 2025, None).unwrap_err().contains("beløp"));
    // Feil fra Folio vises med koden, uten innholdet i svaret.
    let e = folio::hent(&mut opptak(&[(401, r#"{"detail":"token abc"}"#)]), "n", 2025, None).unwrap_err();
    assert!(e.contains("401") && e.contains("API-nøkkel") && !e.contains("abc"), "{e}");
    // Et kontonummer med tegn som ikke hører hjemme i en adresse brukes ikke.
    let rar = r#"{"accounts":[{"accountNumber":"1/../payments","name":"x"}]}"#;
    assert!(folio::hent(&mut opptak(&[(200, rar)]), "n", 2025, None).is_err());
}

#[test]
fn noekkelen_leses_fra_env_fila_og_vises_aldri() {
    let t = tempfile::tempdir().unwrap();
    let e = folio::les_noekkel(t.path(), None).unwrap_err();
    assert!(e.contains("FOLIO_API_NOKKEL") && e.contains(".env"), "{e}");
    fs::write(t.path().join(".env"), "# kommentar\nANNET=1\nFOLIO_API_NOKKEL = \"abc123\"\n").unwrap();
    assert_eq!(folio::les_noekkel(t.path(), None).unwrap(), "abc123");
    assert_eq!(folio::les_noekkel(t.path(), Some("fra-miljoet".into())).unwrap(), "fra-miljoet");
}

#[test]
fn paa_engelsk_er_linjene_engelske_og_fila_den_samme() {
    use ekorn_core::sprak::{self, Sprak};
    let svar = [(200, KONTO), (200, TRANS), (200, r#"{"incomingBalance":"100.00"}"#), (200, r#"{"outgoingBalance":"700.00"}"#)];
    let nb = sprak::med(Sprak::Nb, || folio::hent(&mut opptak(&svar), "n", 2025, None).unwrap());
    let en = sprak::med(Sprak::En, || folio::hent(&mut opptak(&svar), "n", 2025, None).unwrap());
    assert_eq!(nb.csv, en.csv, "bankeksport.csv er den samme på alle språk");
    let tekst = en.linjer.join("\n");
    assert!(tekst.contains("Account in Folio: Drift (36061234567)") && tekst.contains("2 transactions in 2025. Money in 1626,50, money out -1000,00, net 626,50."), "{tekst}");
    // Avviket kan ikke overses: det står først i linja, og i `avvik`, på begge språk.
    assert_eq!(en.avvik.len(), 1);
    assert!(en.avvik[0].starts_with("AVVIK") && en.avvik[0].contains("26,50") && en.linjer.contains(&en.avvik[0]), "{:?}", en.avvik);
    assert!(nb.avvik[0].starts_with("AVVIK"), "{:?}", nb.avvik);
    assert!(!tekst.contains(['æ', 'ø', 'å']), "{tekst}");
    let e = sprak::med(Sprak::En, || folio::hent(&mut opptak(&[(401, "")]), "hemmelig", 2025, None).unwrap_err());
    assert!(e.contains("HTTP 401") && e.contains("Nothing was written") && !e.contains("hemmelig"), "{e}");
}
