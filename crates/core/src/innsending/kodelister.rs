//! Skatteetatens kodelister for næringsspesifikasjonen, per inntektsår. Listene ligger i
//! `skjema/skattemelding/kodelister/` (én kode per linje: kode, tabulator, norsk tekst) og
//! bygges inn i appen. De brukes til å avvise en kode som ikke finnes, før noe sendes.

use super::skattemelding::Skjema;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Liste {
    ResultatregnskapOgBalanse,
    PermanentForskjellstype,
    Egenkapitalendringstype,
}

macro_rules! liste {
    ($fil:literal) => {
        include_str!(concat!("../../../../skjema/skattemelding/kodelister/", $fil))
    };
}

fn innhold(skjema: Skjema, liste: Liste) -> &'static str {
    match (skjema, liste) {
        (Skjema::Aar2025, Liste::ResultatregnskapOgBalanse) => liste!("2025_resultatregnskapOgBalanse.txt"),
        (Skjema::Aar2025, Liste::PermanentForskjellstype) => liste!("2025_permanentForskjellstype.txt"),
        (Skjema::Aar2025, Liste::Egenkapitalendringstype) => liste!("2025_egenkapitalendringstype.txt"),
        (Skjema::Aar2026, Liste::ResultatregnskapOgBalanse) => liste!("2026_resultatregnskapOgBalanse.txt"),
        (Skjema::Aar2026, Liste::PermanentForskjellstype) => liste!("2026_permanentForskjellstype.txt"),
        (Skjema::Aar2026, Liste::Egenkapitalendringstype) => liste!("2026_egenkapitalendringstype.txt"),
    }
}

/// Den norske teksten til koden, eller `None` når koden ikke finnes i lista.
pub fn tekst(skjema: Skjema, liste: Liste, kode: &str) -> Option<&'static str> {
    innhold(skjema, liste).lines().find_map(|linje| {
        let (k, t) = linje.split_once('\t').unwrap_or((linje, ""));
        (k == kode).then_some(t)
    })
}

pub fn finnes(skjema: Skjema, liste: Liste, kode: &str) -> bool {
    tekst(skjema, liste, kode).is_some()
}
