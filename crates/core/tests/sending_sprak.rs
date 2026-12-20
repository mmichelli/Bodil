//! Innsendingen på engelsk: meldingene til eieren følger språket, men filene som sendes
//! til myndighetene er de samme byte for byte, og nøklene i kvitteringen endres ikke.
//! Ingen test går ut på nettet. Fødselsnumrene i fixturene er syntetiske.

use std::path::Path;

use ekorn_core::innsending::{aarsregnskap, aksjonaerregister, config, skattemelding};
use ekorn_core::sending::{maskinporten, skd, Foresporsel, Klient, Miljo, Svar, Transport};
use ekorn_core::sprak::{self, Sprak};

fn golden() -> String {
    std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/config.golden.yaml")).unwrap()
}

fn uten_norske_bokstaver(tekst: &str) -> bool {
    !tekst.contains(['æ', 'ø', 'å', 'Æ', 'Ø', 'Å'])
}

/// Alle filene til myndighetene, med navn, for et språk.
fn alle_filer(s: Sprak) -> Vec<(String, String)> {
    sprak::med(s, || {
        let yaml = golden();
        let r = config::les_aarsregnskap(&yaml).unwrap();
        let mut n = 0;
        let mut filer = aarsregnskap::bygg_filer(&r, "2026-01-02", &mut || {
            n += 1;
            format!("rad-{n}")
        });
        filer.extend(aksjonaerregister::bygg_filer(&config::les_aksjonaerregisteroppgave(&yaml).unwrap()).unwrap());
        let b = skattemelding::bygg(&yaml, 123456, Some("dok-1"), false).unwrap();
        filer.extend([("skattemelding".to_string(), b.skattemelding), ("naeringsspesifikasjon".to_string(), b.naeringsspesifikasjon), ("konvolutt".to_string(), b.konvolutt)]);
        filer
    })
}

#[test]
fn filene_til_myndighetene_er_de_samme_paa_engelsk() {
    let (nb, en) = (alle_filer(Sprak::Nb), alle_filer(Sprak::En));
    assert_eq!(nb.len(), en.len());
    assert!(nb.len() >= 6, "{}", nb.len());
    for ((navn_nb, innhold_nb), (navn_en, innhold_en)) in nb.iter().zip(&en) {
        assert_eq!(navn_nb, navn_en);
        assert_eq!(innhold_nb.as_bytes(), innhold_en.as_bytes(), "{navn_nb} er ikke lik på engelsk");
    }
}

#[test]
fn feil_i_configen_vises_paa_engelsk_uten_foedselsnummer() {
    let feil = sprak::med(Sprak::En, || aksjonaerregister::valider(&config::les_aksjonaerregisteroppgave(&golden().replace("24847799354", "24847799355")).unwrap()));
    assert_eq!(feil.len(), 1);
    assert!(feil[0].contains("national identity number") && feil[0].contains("check digits"), "{}", feil[0]);
    assert!(!feil[0].contains("24847799355"), "{}", feil[0]);
    let e = sprak::med(Sprak::En, || config::les_aarsregnskap(&golden().replace("regnskapsaar: 2025", "regnskapsaar: i fjor")).unwrap_err());
    assert_eq!(e.felt, "regnskapsaar", "feltet er en nøkkel og oversettes ikke");
    assert!(e.melding.starts_with("The financial year must be a number"), "{}", e.melding);
    let e = sprak::med(Sprak::En, || config::les_aarsregnskap("regnskapsaar: 2025\n").unwrap_err());
    assert_eq!(e.melding, "Missing from the config: the company details.");
}

struct Opptak(Vec<(u16, &'static str)>);

impl Transport for Opptak {
    fn send(&mut self, f: &Foresporsel) -> Result<Svar, String> {
        if self.0.is_empty() {
            panic!("uventet kall: {} {}", f.metode, f.url);
        }
        let (status, kropp) = self.0.remove(0);
        Ok(Svar { status, kropp: kropp.as_bytes().to_vec() })
    }
}

#[test]
fn en_avvist_innlogging_sier_miljoet_og_at_ingenting_er_sendt() {
    let k = maskinporten::Klientdata { klient_id: "k".into(), kid: "kid".into(), privat_pem: maskinporten::ny_noekkel(2048).unwrap().privat_pem };
    let mut o = Opptak(vec![(400, r#"{"error":"invalid_grant"}"#)]);
    let (m, journal) = sprak::med(Sprak::En, || {
        let mut klient = Klient::ny(&mut o, Miljo::Test);
        let e = maskinporten::hent_token(&mut klient, &k, maskinporten::SCOPE_AKSJONAER, None).unwrap_err();
        (e.melding(), klient.journal.iter().map(|j| j.linje()).collect::<Vec<_>>().join("\n"))
    });
    assert!(m.starts_with("Maskinporten (the test environment): login failed (HTTP 400, invalid_grant)."), "{m}");
    assert!(m.contains("Nothing was sent to the authorities."), "{m}");
    assert!(uten_norske_bokstaver(&m), "{m}");
    assert!(journal.contains("Maskinporten: login (POST https://test.maskinporten.no/token,") && journal.contains("bytes sent): HTTP 400, invalid_grant"), "{journal}");
    assert!(!m.contains(&k.privat_pem[40..80]) && !journal.contains(&k.privat_pem[40..80]));
    // Produksjon sies like tydelig.
    let mut o = Opptak(vec![(401, "")]);
    let m = sprak::med(Sprak::En, || {
        let mut klient = Klient::ny(&mut o, Miljo::Prod);
        maskinporten::hent_token(&mut klient, &k, maskinporten::SCOPE_AKSJONAER, None).unwrap_err().melding()
    });
    assert!(m.starts_with("Maskinporten (production):") && m.contains("Nothing was sent to the authorities."), "{m}");
    let m = sprak::med(Sprak::Nb, || {
        let mut o = Opptak(vec![(401, "")]);
        let mut klient = Klient::ny(&mut o, Miljo::Prod);
        maskinporten::hent_token(&mut klient, &k, maskinporten::SCOPE_AKSJONAER, None).unwrap_err().melding()
    });
    assert!(m.starts_with("Maskinporten (produksjon):") && m.contains("Ingenting er sendt til myndighetene."), "{m}");
}

#[test]
fn en_oppgave_som_stopper_halvveis_sies_ikke_levert_paa_engelsk() {
    let mut o = Opptak(vec![(200, r#"{"hovedskjemaid":"h1"}"#), (400, r#"{"kode":"AKSJ-012","korrelasjonsid":"k-1","fnr":"24847799354"}"#)]);
    let m = sprak::med(Sprak::En, || {
        let mut klient = Klient::ny(&mut o, Miljo::Test);
        skd::send_aksjonaerregister(&mut klient, "mp", 2025, "<a/>", &["<u/>".to_string()]).unwrap_err().melding()
    });
    assert!(m.starts_with("Skatteetaten (the test environment): submitting sub-form 1 of 1 failed (HTTP 400, AKSJ-012)."), "{m}");
    assert!(m.contains("not confirmed and does not count as delivered") && m.contains("Quote the reference k-1 if you contact Skatteetaten."), "{m}");
    assert!(!m.contains("24847799354") && !m.contains("mp"), "{m}");
    assert!(uten_norske_bokstaver(&m), "{m}");
}
