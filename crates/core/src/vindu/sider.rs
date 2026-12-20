//! Skjermene som bare viser noe: gjennomgangen, bilagene og loggen. Alt et vindu trenger
//! for å tegne dem, med teksten ferdig.

use std::path::Path;

use crate::utseende::Utseende;
use crate::{gjennomgang, kjerne, logg, tr, veiviser};

use super::{t, tf};

/// Gjennomgangen til regnskapsføreren, til lesing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gjennomgang {
    /// Dokumentets egen overskrift, eller sidens.
    pub tittel: String,
    pub undertittel: String,
    /// Funnene: de står øverst, og kan ikke skjules. `None` når det ikke er noen.
    pub funn: Option<String>,
    /// Resten av dokumentet, som Markdown (se [`super::markdown::linjer`]).
    pub markdown: String,
    /// Hele dokumentet, til kopiering. Uten fødselsnummer.
    pub tekst: String,
    /// `Err`: gjennomgangen kunne ikke lages, og hvorfor.
    pub feil: Option<String>,
}

pub fn gjennomgang(rot: &Path, aar: i32, u: &Utseende, i_dag: &str) -> Gjennomgang {
    let undertittel = t(u, "gjennomgang.undertittel");
    let sidens = tf(u, "gjennomgang.tittel", &[("aar", &aar.to_string())]);
    match gjennomgang::bygg(rot, aar, i_dag) {
        Err(e) => Gjennomgang { tittel: sidens, undertittel, funn: None, markdown: String::new(), tekst: String::new(), feil: Some(e) },
        Ok(g) => {
            // Dokumentets egen overskrift er sidens tittel.
            let (egen, resten) = g.tekst.strip_prefix("# ").and_then(|t| t.split_once('\n')).map_or((None, g.tekst.as_str()), |(tittel, resten)| (Some(tittel), resten.trim_start()));
            Gjennomgang {
                tittel: egen.map_or(sidens, super::tekst::uten_fnr),
                undertittel,
                funn: (!g.funn.is_empty()).then(|| super::steg::funnliste(&g.funn)),
                markdown: resten.to_string(),
                tekst: super::tekst::uten_fnr(&g.tekst),
                feil: None,
            }
        }
    }
}

/// Ett bilagskrav på skjermen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bilag {
    /// Nummeret som brukes når en fil legges ved.
    pub nr: String,
    /// Hva bilaget gjelder: transaksjonen eller posten.
    pub gjelder: String,
    pub lagt_ved: bool,
    pub paakrevd: bool,
    /// «Påkrevd» eller «Anbefalt».
    pub merke: String,
    /// Påkrevd og mangler: merket er en advarsel.
    pub mangler: bool,
    pub dokument: String,
    pub hvorfor: String,
    /// «Lagt ved: 2025/bilag/…», én per fil.
    pub filer: Vec<String>,
    pub feil: Option<String>,
    /// «Legg ved …» eller «Legg ved en fil til …».
    pub knapp: String,
}

/// Bilagsskjermen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bilagsside {
    pub tittel: String,
    pub undertittel: String,
    /// Loven og hva Ekorn gjør med fila: bakgrunn.
    pub om: String,
    /// «Alle påkrevde bilag er lagt ved.» eller hva som mangler, og om det er i orden.
    /// `None` når året ikke har noen bilag ennå.
    pub status: Option<(String, bool)>,
    /// Når det ikke er noen bilag ennå.
    pub ingen: Option<String>,
    pub bilag: Vec<Bilag>,
    pub til_veiviseren: String,
    pub til_veiviseren_hjelp: String,
    pub finn: String,
    pub finn_hjelp: String,
    /// Grunnen til at lista ikke kunne leses.
    pub feil: Option<String>,
}

pub fn bilag(rot: &Path, aar: i32, u: &Utseende) -> Bilagsside {
    let aar_tekst = aar.to_string();
    let mut side = Bilagsside {
        tittel: tf(u, "bilag.tittel", &[("aar", &aar_tekst)]),
        undertittel: t(u, "bilag.undertittel"),
        om: format!("{} {}", t(u, "bilag.lov"), tf(u, "bilag.kopieres", &[("aar", &aar_tekst)])),
        status: None,
        ingen: None,
        bilag: Vec::new(),
        til_veiviseren: t(u, "bilag.veiviser"),
        til_veiviseren_hjelp: t(u, "kort.veiviser.hjelp"),
        finn: tr!("Finn bilag i en mappe …"),
        finn_hjelp: tr!("Ekorn leser PDF-ene og de elektroniske fakturaene (EHF) i mappa, og foreslår hvilket bilag hver hører til. Ingenting legges ved før du velger."),
        feil: None,
    };
    let rader = match kjerne::bilag(rot, aar) {
        Ok(r) => r,
        Err(e) => {
            side.feil = Some(e);
            return side;
        }
    };
    if rader.is_empty() {
        side.ingen = Some(t(u, "bilag.ingen"));
    } else {
        // Det som mangler står alltid, med kjernens egne ord.
        let mangler = rader.iter().filter(|r| r.krav.paakrevd && r.filer.is_empty()).count();
        side.status = Some(if mangler == 0 { (t(u, "bilag.alle"), true) } else { (format!("{}.", kjerne::bilag_mangler(mangler)), false) });
    }
    side.bilag = rader
        .into_iter()
        .map(|r| Bilag {
            nr: r.nr.to_string(),
            gjelder: veiviser::vis_gjelder(&r.krav.gjelder),
            lagt_ved: !r.filer.is_empty(),
            paakrevd: r.krav.paakrevd,
            merke: if r.krav.paakrevd { t(u, "bilag.paakrevd") } else { t(u, "bilag.anbefalt") },
            mangler: r.krav.paakrevd && r.filer.is_empty(),
            dokument: r.krav.dokument.clone(),
            hvorfor: r.krav.hvorfor.clone(),
            filer: r.filer.iter().map(|f| tf(u, "bilag.lagt_ved", &[("fil", &format!("{aar}/bilag/{f}"))])).collect(),
            feil: r.feil.clone(),
            knapp: if r.filer.is_empty() { t(u, "bilag.legg_ved") } else { t(u, "bilag.legg_ved_til") },
        })
        .collect();
    side
}

/// Et forslag fra en mappe med bilag: fila, og hvilke bilag den kan høre til.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Funn {
    /// Hele stien, som sendes tilbake når fila legges ved.
    pub fil: std::path::PathBuf,
    pub navn: String,
    pub merknad: Option<String>,
    /// (bilagsnummeret, knappen, om den er framhevet)
    pub forslag: Vec<(String, String, bool)>,
}

/// Forslagene fra en mappe: (innledningen, tittelen på dialogen, hver fil).
pub fn bilagsfunn(funn: &[kjerne::Bilagsfunn]) -> (String, String, Vec<Funn>) {
    let filer = funn
        .iter()
        .map(|f| Funn {
            fil: f.fil.clone(),
            navn: f.fil.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
            merknad: f.merknad.clone(),
            forslag: f.forslag.iter().map(|fo| {
                let (tekst, framhevet) = super::steg::forslagsknapp(fo);
                (fo.nr.to_string(), tekst, framhevet)
            }).collect(),
        })
        .collect();
    (super::steg::bilagsfunn_innledning(funn), tr!("Bilag i mappa"), filer)
}

/// Tittelen på dialogen der mappa med bilag velges.
pub fn velg_bilagsmappe() -> String {
    tr!("Velg mappa med bilagene")
}

/// Når lesingen av mappa stoppet uten svar.
pub fn bilagsmappe_stoppet() -> String {
    tr!("Lesingen av mappa stoppet uventet. Ingenting er lagt ved. Prøv igjen.")
}

/// Loggen: (tittel, undertittel, Markdown, teksten til kopiering).
pub fn logg(rot: &Path, u: &Utseende) -> (String, String, String, String) {
    let tekst = logg::vis(rot, None, 200);
    (t(u, "logg.tittel"), tf(u, "logg.undertittel", &[("fil", logg::LOGGFIL)]), super::markdown::logg_som_markdown(&tekst), super::tekst::uten_fnr(&tekst))
}
