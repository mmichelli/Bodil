//! Fargene: Ekorns egne, de samme som på nettsiden og i søsterappen Elg, og et
//! Omarchy-tema lest fra `colors.toml`. Hvert vindu bærer dem på sin egen måte.

use crate::utseende::er_farge;

/// En palett: `#rrggbb` hver, og ingenting annet.
#[derive(Debug, Clone, PartialEq)]
pub struct Palett {
    pub mork: bool,
    /// Bakgrunnen i vinduet.
    pub grunn: String,
    /// Bakgrunnen der det leses (siden).
    pub side: String,
    /// Kort, lister og dialoger som ligger over siden.
    pub hevet: String,
    /// Teksten.
    pub blekk: String,
    /// Knapper, lenker og merker.
    pub aksent: String,
    /// Teksten oppå aksenten.
    pub paa_aksent: String,
}

impl Palett {
    /// Nettsidens farger: snø, papir, blekk og én blå aksent.
    pub fn ekorn(mork: bool) -> Self {
        let [grunn, side, hevet, blekk, aksent, paa_aksent] = if mork { ["#12161E", "#1A2030", "#232B3D", "#EEF1F6", "#8FB1EA", "#12161E"] } else { ["#F5F6F3", "#FFFFFF", "#FFFFFF", "#18233A", "#2F63B0", "#FFFFFF"] }.map(String::from);
        Palett { mork, grunn, side, hevet, blekk, aksent, paa_aksent }
    }

    /// Fargene i et Omarchy-tema, fra colors.toml. `None` når en som trengs mangler
    /// eller ikke er en farge.
    pub fn omarchy(toml: &str) -> Option<Self> {
        let farge = |nokkel: &str| toml.lines().filter_map(|l| l.split_once('=')).find(|(k, _)| k.trim() == nokkel).map(|(_, v)| v.trim().trim_matches('"').to_string()).filter(|v| lys(v).is_some());
        let (grunn, blekk, aksent) = (farge("background")?, farge("foreground")?, farge("accent")?);
        let hevet = farge("lighter_background").unwrap_or_else(|| grunn.clone());
        let mork = lys(&grunn)? < lys(&blekk)?;
        // Den av de to som leses best oppå aksenten.
        let paa_aksent = if kontrast(&grunn, &aksent)? > kontrast(&blekk, &aksent)? { &grunn } else { &blekk }.clone();
        Some(Palett { mork, side: grunn.clone(), grunn, hevet, blekk, aksent, paa_aksent })
    }

    /// Med eierens egen aksent fra `look.json`, og teksten oppå den som leses best.
    pub fn med_aksent(mut self, aksent: &str) -> Self {
        if er_farge(aksent) {
            self.paa_aksent = paa(aksent).to_string();
            self.aksent = aksent.to_string();
        }
        self
    }
}

/// Teksten oppå en farge: den av lys og mørk som leses best.
pub fn paa(farge: &str) -> &'static str {
    if kontrast("#FFFFFF", farge).unwrap_or(0.0) >= kontrast("#12161E", farge).unwrap_or(0.0) {
        "#FFFFFF"
    } else {
        "#12161E"
    }
}

/// Hvor lys `#rrggbb` er, fra 0 til 1 (WCAGs relative luminans). `None` for alt annet.
pub fn lys(farge: &str) -> Option<f64> {
    let hex = farge.strip_prefix('#').filter(|_| er_farge(farge))?;
    let del = |i: usize| {
        let c = f64::from(u8::from_str_radix(&hex[i..i + 2], 16).expect("to heksadesimale sifre")) / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    Some(0.2126 * del(0) + 0.7152 * del(2) + 0.0722 * del(4))
}

/// Hvor godt to farger kan skilles, fra 1 til 21 (WCAG).
pub fn kontrast(a: &str, b: &str) -> Option<f64> {
    let (a, b) = (lys(a)?, lys(b)?);
    Some((a.max(b) + 0.05) / (a.min(b) + 0.05))
}

#[cfg(test)]
mod tester {
    use super::*;

    const NORD: &str = "mode = \"dark\"\n\naccent = \"#81a1c1\"\nbackground = \"#2e3440\"\ndark_background = \"#222730\"\nlighter_background = \"#3b4252\"\nforeground = \"#d8dee9\"\n";

    #[test]
    fn et_omarchy_tema_gir_sine_egne_farger() {
        let p = Palett::omarchy(NORD).unwrap();
        assert_eq!((p.mork, p.grunn.as_str(), p.blekk.as_str(), p.aksent.as_str(), p.hevet.as_str()), (true, "#2e3440", "#d8dee9", "#81a1c1", "#3b4252"));
    }

    #[test]
    fn et_lyst_tema_er_lyst_uansett_hva_det_sier() {
        let p = Palett::omarchy("background = \"#eff1f5\"\nforeground = \"#4c4f69\"\naccent = \"#1e66f5\"").unwrap();
        assert!(!p.mork);
        assert_eq!((p.paa_aksent.as_str(), p.hevet.as_str()), ("#eff1f5", "#eff1f5"));
    }

    #[test]
    fn bare_farger_kommer_inn() {
        assert_eq!(Palett::omarchy(""), None);
        assert_eq!(Palett::omarchy(&NORD.replace("#81a1c1", "#81a1c1; } * { opacity: 0")), None);
        assert_eq!(Palett::omarchy(&NORD.replace("#2e3440", "#ééé")), None);
        assert_eq!(Palett::ekorn(false).med_aksent("rød").aksent, "#2F63B0");
    }

    #[test]
    fn ekorns_egne_farger_kan_leses() {
        for mork in [false, true] {
            let p = Palett::ekorn(mork);
            for (tekst, paa) in [(&p.blekk, &p.grunn), (&p.blekk, &p.side), (&p.blekk, &p.hevet), (&p.paa_aksent, &p.aksent), (&p.aksent, &p.grunn), (&p.aksent, &p.hevet)] {
                assert!(kontrast(tekst, paa).unwrap() >= 4.5, "{tekst} på {paa}");
            }
        }
        assert_eq!(paa("#eeddc0"), "#12161E");
        assert_eq!(Palett::ekorn(false).med_aksent("#aa3355").paa_aksent, "#FFFFFF");
    }
}
