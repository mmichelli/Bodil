//! Ekorns kjerne. All logikk bor her, uten `unsafe`, og er den samme på alle
//! plattformer. Appene (`crates/gtk` på Linux) og kommandolinja (`crates/cli`)
//! er tynne skall rundt den.

pub mod bankformater;
pub mod bilagsforslag;
pub mod brreg;
pub mod ehf;
pub mod folio;
pub mod innsending;
pub mod dokumenter;
pub mod doktor;
pub mod gjennomgang;
pub mod kjerne;
pub mod megler;
pub mod modell;
pub mod spor;
pub mod sprak;
pub mod tekstlag;
pub mod tla;
pub mod veiviser;
pub mod yaml;
pub mod laas;
pub mod lager;
pub mod lov;
pub mod logg;
pub mod mapper;
pub mod mottakere;
pub mod privat;
pub mod regnskap;
pub mod regnskapsforer;
pub mod saft;
pub mod sending;
pub mod signering;
pub mod spes;
pub mod sikre;
pub mod skjema;
pub mod trygt;
pub mod utseende;
pub mod vindu;

/// Dagens dato på denne maskinen.
pub fn i_dag() -> chrono::NaiveDate {
    chrono::Local::now().date_naive()
}

/// Tekst fra andre (en invitasjon, en S3-tjener, en merknad) på én linje: uten styretegn,
/// linjeskift og tegn som snur eller skjuler teksten, og høyst `maks` tegn. Uten dette kunne
/// den skrive over det terminalen viser, eller legge til linjer i fortegnelsen.
pub(crate) fn paa_en_linje(tekst: &str, maks: usize) -> String {
    let usynlig = |c: char| matches!(c, '\u{00AD}' | '\u{061C}' | '\u{180E}' | '\u{200B}'..='\u{200F}' | '\u{2028}'..='\u{202E}' | '\u{2060}'..='\u{2069}' | '\u{FEFF}' | '\u{FFF9}'..='\u{FFFB}' | '\u{E0000}'..='\u{E007F}');
    let synlig: String = tekst.chars().filter(|c| !usynlig(*c)).map(|c| if c.is_control() { ' ' } else { c }).collect();
    synlig.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(maks).collect()
}
