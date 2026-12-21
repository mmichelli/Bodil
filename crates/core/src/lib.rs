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
pub mod modell;
pub mod spor;
pub mod sprak;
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
pub mod spes;
pub mod sikre;
pub mod skjema;
pub mod utseende;
pub mod vindu;

/// Dagens dato på denne maskinen.
pub fn i_dag() -> chrono::NaiveDate {
    chrono::Local::now().date_naive()
}
