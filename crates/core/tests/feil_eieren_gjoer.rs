//! Feil en eier lett gjør, og det Ekorn sier før de blir til feil i skatten.

use ekorn_core::spor::Selskap;
use ekorn_core::veiviser::{self as v, Grunnlag, Spoersmaal, Svar, Svarliste};

const SELSKAP: &str = include_str!("../../../selskap.example.yaml");

fn grunnlag(tekst: &str, belop: i64) -> Grunnlag {
    let bank = format!("dato,beskrivelse,belop\n2025-06-10,{tekst},{belop}\n");
    Grunnlag { aar: 2025, selskap: Selskap::les(SELSKAP).unwrap(), bank: v::les_bankeksport(&bank, 2025).unwrap(), fjor_md: None, svar: Svarliste::default() }
}

/// Spørsmålet om banklinja, og grunnlaget slik det er når det stilles.
fn spoersmaal(tekst: &str, belop: i64) -> (Grunnlag, Spoersmaal) {
    let mut g = grunnlag(tekst, belop);
    for _ in 0..10 {
        let s = v::kjor(&g).unwrap().neste.expect("et spørsmål");
        if s.tekst.contains(tekst) {
            return (g, s);
        }
        let valg = if s.id == "fremfoert_kontroll" { "stemmer" } else { "ingen" };
        g.svar.legg_til(Svar::ny(&s, valg, &[]));
    }
    panic!("linja ble ikke spurt om");
}

/// Flagget linja får når eieren svarer `valg`.
fn flagg(mut g: Grunnlag, s: &Spoersmaal, valg: &str) -> String {
    g.svar.legg_til(Svar::ny(s, valg, &[]));
    let vv = v::kjor(&g).unwrap();
    vv.ferdige.iter().find(|f| f.id == s.id).and_then(|f| f.flagg.clone()).unwrap_or_default()
}

#[test]
fn penger_til_eieren_er_bare_en_kostnad_som_utlegg() {
    let (g, s) = spoersmaal("Overføring til Kari Nordmann", -6_000);
    let kostnad = s.valg.iter().find(|v| v.id == "kostnad").unwrap();
    assert!(kostnad.tekst.contains("kvittering"), "{}", kostnad.tekst);
    assert!(s.valg.iter().any(|v| v.id == "loenn" && v.utenfor));
    let f = flagg(g, &s, "kostnad");
    assert!(f.contains("Pengene gikk til eieren"), "{f}");
}

#[test]
fn en_faktura_er_ikke_utbytte_selv_om_betaleren_staar_paa_lista() {
    let (g, s) = spoersmaal("Fjordheim Teknologi AS faktura 1002", 100_000);
    let hjelp = s.hjelp.join(" ");
    assert!(hjelp.contains("skattepliktig") && !hjelp.contains("tyder på utbytte"), "{hjelp}");
    let utbytte = s.valg.iter().find(|v| v.id.starts_with("utbytte:")).unwrap().id.clone();
    let f = flagg(g, &s, &utbytte);
    assert!(f.contains("arbeid, leie"), "{f}");
}

#[test]
fn utbytte_foeres_fortsatt_uten_spoersmaal() {
    let mut g = grunnlag("Utbytte Fjordheim Teknologi AS", 100_000);
    for _ in 0..4 {
        let s = v::kjor(&g).unwrap().neste.expect("årsslutten gjenstår");
        assert!(!s.tekst.contains("Utbytte Fjordheim"), "{}", s.tekst);
        let valg = match s.id.as_str() { "fremfoert_kontroll" => "stemmer", "kontoer" => "nei", "fremfoert" | "fjor" => "ingen", _ => break };
        g.svar.legg_til(Svar::ny(&s, valg, &[]));
    }
}
