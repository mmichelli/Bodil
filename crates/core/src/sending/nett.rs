//! Transporten som faktisk går ut på nettet. Alt annet i `sending` er uavhengig av den.

use super::{Foresporsel, Svar, Transport};

pub struct Nett {
    agent: ureq::Agent,
}

impl Default for Nett {
    fn default() -> Self {
        let agent = ureq::Agent::config_builder().timeout_global(Some(std::time::Duration::from_secs(60))).http_status_as_error(false).build().into();
        Nett { agent }
    }
}

impl Transport for Nett {
    fn send(&mut self, f: &Foresporsel) -> Result<Svar, String> {
        let mut bygger = ureq::http::Request::builder().method(f.metode.as_str()).uri(&f.url);
        for (navn, verdi) in &f.hoder {
            bygger = bygger.header(navn.as_str(), verdi.as_str());
        }
        let forespoersel = bygger.body(f.kropp.clone()).map_err(|e| e.to_string())?;
        let mut svar = self.agent.run(forespoersel).map_err(|e| e.to_string())?;
        let status = svar.status().as_u16();
        let kropp = svar.body_mut().with_config().limit(64 << 20).read_to_vec().map_err(|e| e.to_string())?;
        Ok(Svar { status, kropp })
    }
}
