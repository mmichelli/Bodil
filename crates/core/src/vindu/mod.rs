//! Det et vindu viser, uansett plattform: årskortet med stegene, siden «Send inn»,
//! kvitteringene etter hvert steg, Markdown til lesing, fargene og kommandolista.
//! Vinduet på Linux (`crates/gtk`) og hjelpeprogrammet til appene for Mac og Windows
//! (`crates/tjeneste`) tegner begge fra dette, så de tar de samme avgjørelsene og sier
//! det med de samme ordene.

pub mod aarskort;
pub mod farger;
pub mod innsending;
pub mod kommandoer;
pub mod lager;
pub mod markdown;
pub mod oversikt;
pub mod regnskapsforer;
pub mod sider;
pub mod skjema;
pub mod steg;
pub mod tekst;
pub mod veiviser;

use crate::utseende::{fyll, Utseende};

/// «Lukk», på knappen som lukker en melding.
pub fn lukk() -> String {
    crate::tr!("Lukk")
}

/// Teksten med denne id-en i [`crate::utseende::TEKSTER`], på språket som brukes nå, eller
/// eierens egen ordlyd fra `look.json`.
pub fn t(u: &Utseende, id: &str) -> String {
    u.tekst_paa_spraaket(id)
}

/// Som [`t`], med `{navn}` byttet ut.
pub fn tf(u: &Utseende, id: &str, verdier: &[(&str, &str)]) -> String {
    fyll(&u.tekst_paa_spraaket(id), verdier)
}
