//! Oppslag i Enhetsregisteret (Brønnøysundregistrenes åpne API), mot svar formet som de ekte.
//! Selskapene og personene i `tests/data/brreg/` er oppdiktet. Ingen test går på nettet.

use ekorn_core::brreg::{self, Sok};
use ekorn_core::skjema::Skjema;

const SOK: &str = include_str!("data/brreg/sok.json");
const TOMT: &str = include_str!("data/brreg/tomt.json");
const ENHET: &str = include_str!("data/brreg/enhet.json");
const ROLLER: &str = include_str!("data/brreg/roller.json");

#[test]
fn et_navn_sokes_og_ni_siffer_slaas_opp() {
    assert_eq!(brreg::tolk_sporsmaal("Fjellbekk Invest"), Ok(Sok::Navn("Fjellbekk Invest".into())));
    assert_eq!(brreg::tolk_sporsmaal(" 915 429 882 "), Ok(Sok::OrgNummer("915429882".into())));
    // For kort til å søke på, og et nummer med feil kontrollsiffer sendes ikke.
    assert!(brreg::tolk_sporsmaal("F").unwrap_err().contains("minst to tegn"));
    assert!(brreg::tolk_sporsmaal("915429883").unwrap_err().contains("kontrollsiffer"));
    // Elleve siffer kan være et fødselsnummer: det sendes aldri, og gjentas ikke i meldingen.
    let feil = brreg::tolk_sporsmaal("24847799354").unwrap_err();
    assert!(feil.contains("fødselsnummer") && !feil.contains("24847799354"), "{feil}");
}

#[test]
fn adressene_er_brregs_og_navnet_er_kodet() {
    assert_eq!(brreg::sok_url("Fjellbekk & Sønn AS"), "https://data.brreg.no/enhetsregisteret/api/enheter?navn=Fjellbekk%20%26%20S%C3%B8nn%20AS&navnMetodeForSoek=FORTLOEPENDE&size=10");
    assert_eq!(brreg::loest_sok_url("Fjellbekk"), "https://data.brreg.no/enhetsregisteret/api/enheter?navn=Fjellbekk&size=10");
    assert_eq!(brreg::enhet_url("915429882"), "https://data.brreg.no/enhetsregisteret/api/enheter/915429882");
    assert_eq!(brreg::roller_url("915429882"), "https://data.brreg.no/enhetsregisteret/api/enheter/915429882/roller");
}

#[test]
fn treffene_leses_med_form_sted_og_det_som_boer_stoppe_en() {
    let (treff, i_alt) = brreg::tolk_sok(SOK).unwrap();
    assert_eq!((treff.len(), i_alt), (2, 37));
    assert_eq!((treff[0].org_nummer.as_str(), treff[0].navn.as_str(), treff[0].form.as_str(), treff[0].sted.as_str()), ("915429882", "FJELLBEKK INVEST AS", "AS", "OSLO"));
    assert_eq!(treff[0].merknad, None);
    // Uten forretningsadresse brukes postadressen, og en konkurs står på treffet.
    assert_eq!((treff[1].form.as_str(), treff[1].sted.as_str()), ("ENK", "BERGEN"));
    assert!(treff[1].merknad.as_deref().unwrap().contains("konkurs"));
    assert_eq!(brreg::linje(&treff[0]), "915 429 882 · AS · OSLO");
    assert_eq!(brreg::tolk_sok(TOMT).unwrap(), (vec![], 0));
    assert!(brreg::tolk_sok("<html>").is_err());
}

#[test]
fn selskapet_leses_med_kapital_adresse_og_dato() {
    let e = brreg::tolk_enhet(ENHET).unwrap();
    assert_eq!((e.navn.as_str(), e.org_nummer.as_str(), e.form.as_str()), ("FJELLBEKK INVEST AS", "915429882", "AS"));
    assert_eq!(e.adresse, "c/o Kari Nordmann, Storgata 1, 0155 OSLO");
    assert_eq!((e.stiftelsesdato.as_deref(), e.aksjekapital, e.antall_aksjer), (Some("2019-02-11"), Some(30_000), Some(300)));
    // Et selskap uten kapital og dato (et enkeltpersonforetak) leses også.
    let e = brreg::tolk_enhet(r#"{"organisasjonsnummer":"920000010","navn":"X","organisasjonsform":{"kode":"ENK"}}"#).unwrap();
    assert_eq!((e.aksjekapital, e.antall_aksjer, e.stiftelsesdato, e.adresse.as_str()), (None, None, None, ""));
    // Kapital i annen valuta enn kroner settes ikke inn.
    let e = brreg::tolk_enhet(&ENHET.replace("\"NOK\"", "\"EUR\"")).unwrap();
    assert_eq!(e.aksjekapital, None);
}

#[test]
fn styrets_leder_hentes_og_foedselsdatoen_blir_igjen() {
    assert_eq!(brreg::tolk_leder(ROLLER).as_deref(), Some("Kari Anne Nordmann"));
    // Uten styreleder brukes daglig leder. En som har fratrådt, regnes ikke.
    let uten = ROLLER.replace("\"LEDE\"", "\"NEST\"");
    assert_eq!(brreg::tolk_leder(&uten).as_deref(), Some("Ola Hansen"));
    let fratraadt = uten.replace(r#""navn":{"fornavn":"Ola","etternavn":"Hansen"},"erDoed":false},"fratraadt":false"#, r#""navn":{"fornavn":"Ola","etternavn":"Hansen"},"erDoed":false},"fratraadt":true"#);
    assert_eq!(brreg::tolk_leder(&fratraadt), None);
    assert_eq!(brreg::tolk_leder("{}"), None);
}

#[test]
fn skjemaet_fylles_uten_aa_roere_det_eieren_har_skrevet_selv() {
    let mut e = brreg::tolk_enhet(ENHET).unwrap();
    e.leder = brreg::tolk_leder(ROLLER);
    let mut s = Skjema { epost: "kari@example.no".into(), eier: "Kari Nordmann".into(), bankinnskudd: 30_000, ..Skjema::default() };
    let merknader = brreg::fyll(&mut s, &e);
    assert_eq!((s.navn.as_str(), s.org_nummer.as_str(), s.adresse.as_str()), ("FJELLBEKK INVEST AS", "915429882", "c/o Kari Nordmann, Storgata 1, 0155 OSLO"));
    assert_eq!((s.stiftelsesdato.as_str(), s.aksjekapital, s.antall_aksjer, s.leder.as_str()), ("11.02.2019", 30_000, 300, "Kari Anne Nordmann"));
    // Det registeret ikke vet, står som det sto.
    assert_eq!((s.epost.as_str(), s.eier.as_str(), s.bankinnskudd), ("kari@example.no", "Kari Nordmann", 30_000));
    assert!(merknader.is_empty(), "{merknader:?}");
    // Et selskap som ikke er et AS, eller som er under avvikling, fylles, men det sies fra.
    let mut enk = brreg::tolk_enhet(r#"{"organisasjonsnummer":"920000010","navn":"X","organisasjonsform":{"kode":"ENK"},"underAvvikling":true}"#).unwrap();
    enk.leder = None;
    let merknader = brreg::fyll(&mut Skjema::default(), &enk);
    assert!(merknader.iter().any(|m| m.contains("ikke et aksjeselskap")) && merknader.iter().any(|m| m.contains("avvikling")), "{merknader:?}");
}

/// Navnet søkes først slik det er skrevet, ordene etter hverandre: da kommer «Ferd Holding»
/// som ett treff og ikke som alle selskaper med «holding» i navnet. Gir det ingenting,
/// søkes det løsere.
#[test]
fn navnet_sokes_strengt_forst_og_loest_bare_uten_treff() {
    let sett = std::cell::RefCell::new(Vec::new());
    let strengt = |url: &str| -> Result<(u16, String), String> {
        sett.borrow_mut().push(url.contains("FORTLOEPENDE"));
        Ok((200, SOK.to_string()))
    };
    assert_eq!(brreg::sok_med("fjellbekk invest", strengt).unwrap().0.len(), 2);
    assert_eq!(*sett.borrow(), [true]);
    sett.borrow_mut().clear();
    let tomt_forst = |url: &str| -> Result<(u16, String), String> {
        sett.borrow_mut().push(url.contains("FORTLOEPENDE"));
        Ok((200, if url.contains("FORTLOEPENDE") { TOMT.to_string() } else { SOK.to_string() }))
    };
    assert_eq!(brreg::sok_med("invest fjellbekk", tomt_forst).unwrap().0.len(), 2);
    assert_eq!(*sett.borrow(), [true, false]);
}

#[test]
fn et_oppslag_gaar_gjennom_hentingen_det_faar() {
    // Hentingen er et argument, så oppslaget kan prøves uten nett.
    let hent = |url: &str| -> Result<(u16, String), String> {
        Ok(match url {
            u if u.ends_with("/roller") => (200, ROLLER.to_string()),
            u if u.contains("?navn=") => (200, SOK.to_string()),
            u if u.ends_with("/915429882") => (200, ENHET.to_string()),
            _ => (404, String::new()),
        })
    };
    let (treff, i_alt) = brreg::sok_med("fjellbekk", hent).unwrap();
    assert_eq!((treff.len(), i_alt), (2, 37));
    // Et organisasjonsnummer gir ett treff, og et som ikke finnes sier det.
    let (treff, _) = brreg::sok_med("915429882", hent).unwrap();
    assert_eq!(treff.len(), 1);
    assert!(brreg::sok_med("920000010", hent).unwrap_err().contains("Fant ikke"));
    let e = brreg::hent_med("915429882", hent).unwrap();
    assert_eq!((e.navn.as_str(), e.leder.as_deref()), ("FJELLBEKK INVEST AS", Some("Kari Anne Nordmann")));
    // Feiler rollene, kommer selskapet likevel.
    let uten_roller = |url: &str| if url.ends_with("/roller") { Err("nede".to_string()) } else { hent(url) };
    assert_eq!(brreg::hent_med("915429882", uten_roller).unwrap().leder, None);
    // Er registeret nede, sier feilen hva en gjør i stedet.
    let nede = |_: &str| -> Result<(u16, String), String> { Err("timeout".into()) };
    assert!(brreg::sok_med("fjellbekk", nede).unwrap_err().contains("Fyll inn selv"));
}
