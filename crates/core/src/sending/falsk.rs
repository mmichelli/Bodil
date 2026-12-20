//! En transport som svarer som myndighetene, uten å røre nettet: for tester, og for å
//! prøve og avbilde sidene om innsending. Ingenting sendes noe sted. Aldri i en utgave
//! til eieren, der det ville sett ut som om noe var sendt.

use super::{Foresporsel, Svar, Transport};

#[derive(Default)]
pub struct Falsk {
    /// Kallene, som (metode, adresse).
    pub kall: Vec<(String, String)>,
    /// Et kall til en adresse som slutter slik, får ikke svar (for prøving).
    pub uten_svar: Option<&'static str>,
    /// Så lenge hvert svar tar, så en side kan ses mens det sendes.
    pub pause_ms: u64,
}

impl Transport for Falsk {
    fn send(&mut self, f: &Foresporsel) -> Result<Svar, String> {
        self.kall.push((f.metode.clone(), f.url.clone()));
        if self.pause_ms > 0 {
            std::thread::sleep(std::time::Duration::from_millis(self.pause_ms));
        }
        let url = f.url.as_str();
        if self.uten_svar.is_some_and(|slutt| url.split('?').next().unwrap_or("").ends_with(slutt)) {
            return Err("tidsavbrudd".into());
        }
        let kropp = if url.ends_with("/token") {
            r#"{"access_token":"falskt-token"}"#
        } else if url.contains("/exchange/") {
            "\"falskt-altinn-token\""
        } else if url.ends_with("/1086H") {
            r#"{"hovedskjemaid":"h-1"}"#
        } else if url.contains("/bekreft") {
            r#"{"forsendelseId":"f-2025-1","dialogId":"d-1"}"#
        } else if f.metode == "POST" && url.ends_with("/instances") {
            r#"{"id":"50001/abc-1","data":[{"dataType":"Hovedskjema","id":"e-1"},{"dataType":"Underskjema","id":"e-2"}]}"#
        } else {
            ""
        };
        Ok(Svar { status: 200, kropp: kropp.as_bytes().to_vec() })
    }
}
