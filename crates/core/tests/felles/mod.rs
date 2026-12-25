//! Felles for testene som fører et år ved å svare på veiviserens spørsmål i tur og orden.

use std::path::Path;

use ekorn_core::kjerne::{self, Svarutfall};

/// Sjekklista over det Ekorn ikke fører («utenfor_ekorn») kommer rett etter spørsmålet om
/// andre bankkontoer. Årene testene fører har ingenting av det, så den svares «nei» her, og
/// testene svarer på det de alltid har svart på. Testen av selve spørsmålet står i veiviser.rs.
pub fn forbi_sjekklista(rot: &Path, aar: i32, utfall: Svarutfall) -> Svarutfall {
    match kjerne::veiviser_naa(rot, aar).ok().and_then(|vv| vv.neste).filter(|s| s.id == "utenfor_ekorn") {
        Some(s) => kjerne::veiviser_svar(rot, aar, &s, "nei", &[]).unwrap(),
        None => utfall,
    }
}
