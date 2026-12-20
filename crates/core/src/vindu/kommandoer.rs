//! Lista over alt som kan gjøres nå, til kommandopaletten: handlingene fra
//! [`crate::utseende::HANDLINGER`], og knappene på hvert åpent årskort.

use std::path::Path;

use crate::kjerne;
use crate::laas;
use crate::utseende::{Utseende, HANDLINGER, KNAPPER};

/// Én ting i paletten.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kommando {
    /// En id fra `HANDLINGER`, eller fra `KNAPPER` når `aar` er satt.
    pub id: &'static str,
    pub aar: Option<i32>,
    pub navn: String,
    /// Tasten slik den vises, eller tom.
    pub tast: String,
}

/// Handlingene (uten paletten selv) og knappene på de åpne årene, nyeste først. Vinduet
/// tar bort handlingene som ikke kan gjøres der eieren står (som «svar» uten et spørsmål).
pub fn kommandoer(rot: &Path, u: &Utseende) -> Vec<Kommando> {
    let mut ut: Vec<Kommando> = HANDLINGER.iter().filter(|(id, ..)| *id != "kommandoer").map(|(id, navn, _)| Kommando { id, aar: None, navn: crate::sprak::tr(navn), tast: u.tast(id).map(|t| t.vist()).unwrap_or_default() }).collect();
    for a in laas::aarsmapper(rot).into_iter().rev().map(|a| kjerne::status(rot, a)).filter(|a| !a.laast) {
        for id in KNAPPER {
            if id != "veiviser" && !a.foert || id == "send" && !super::innsending::har_filer(rot, a.aar) {
                continue;
            }
            ut.push(Kommando { id, aar: Some(a.aar), navn: format!("{}: {}", a.aar, super::aarskort::knappenavn(id, &a, u)), tast: String::new() });
        }
    }
    ut
}
