//! Fargene appen har på seg: Ekorns egne, de samme som på nettsiden og i søsterappen Elg,
//! eller maskinens. Hentet fra Elg (crates/gtk/src/colours.rs) og tilpasset.
//!
//! På Omarchy er maskinens farger de fra temaet som gjelder nå, og de følger temaet når
//! det byttes. Ellers er de skrivebordets, som libadwaita følger av seg selv.

use std::path::PathBuf;

use adw::prelude::*;
use gtk::{gio, glib};

use ekorn_core::utseende::{er_farge, Utseende};

/// En palett: `#rrggbb` hver, og ingenting annet, slik de skrives inn i CSS.
#[derive(Debug, Clone, PartialEq)]
struct Palett {
    mork: bool,
    grunn: String,
    side: String,
    hevet: String,
    blekk: String,
    aksent: String,
    paa_aksent: String,
}

impl Palett {
    /// Nettsidens farger: snø, papir, blekk og én blå aksent.
    fn ekorn(mork: bool) -> Self {
        let [grunn, side, hevet, blekk, aksent, paa_aksent] = if mork { ["#12161E", "#1A2030", "#232B3D", "#EEF1F6", "#8FB1EA", "#12161E"] } else { ["#F5F6F3", "#FFFFFF", "#FFFFFF", "#18233A", "#2F63B0", "#FFFFFF"] }.map(String::from);
        Palett { mork, grunn, side, hevet, blekk, aksent, paa_aksent }
    }

    /// Fargene i et Omarchy-tema, fra colors.toml. `None` når en som trengs mangler
    /// eller ikke er en farge.
    fn omarchy(toml: &str) -> Option<Self> {
        let farge = |nokkel: &str| toml.lines().filter_map(|l| l.split_once('=')).find(|(k, _)| k.trim() == nokkel).map(|(_, v)| v.trim().trim_matches('"').to_string()).filter(|v| lys(v).is_some());
        let (grunn, blekk, aksent) = (farge("background")?, farge("foreground")?, farge("accent")?);
        let hevet = farge("lighter_background").unwrap_or_else(|| grunn.clone());
        let mork = lys(&grunn)? < lys(&blekk)?;
        // Den av de to som leses best oppå aksenten.
        let paa_aksent = if kontrast(&grunn, &aksent)? > kontrast(&blekk, &aksent)? { &grunn } else { &blekk }.clone();
        Some(Palett { mork, side: grunn.clone(), grunn, hevet, blekk, aksent, paa_aksent })
    }

    /// Med `variabler` også for en GTK som kjenner CSS-variabler.
    fn css(&self, variabler: bool) -> String {
        let Palett { grunn, side, hevet, blekk, aksent, paa_aksent, .. } = self;
        let navngitte = [
            ("window-bg", grunn),
            ("window-fg", blekk),
            ("view-bg", side),
            ("view-fg", blekk),
            ("headerbar-bg", grunn),
            ("headerbar-fg", blekk),
            ("headerbar-backdrop", grunn),
            ("sidebar-bg", grunn),
            ("sidebar-fg", blekk),
            ("sidebar-backdrop", grunn),
            ("card-bg", hevet),
            ("card-fg", blekk),
            ("popover-bg", hevet),
            ("popover-fg", blekk),
            ("dialog-bg", grunn),
            ("dialog-fg", blekk),
            ("accent-bg", aksent),
            ("accent-fg", paa_aksent),
            ("accent", aksent),
        ];
        // libadwaita leser variablene fra 1.6. Før det, som på Ubuntu 24.04, leser den de
        // navngitte, og GTK ville klaget på de andre.
        let nyere: String = navngitte.iter().map(|(navn, f)| format!("--{navn}-color: {f}; ")).collect();
        let eldre: String = navngitte.iter().map(|(navn, f)| format!("@define-color {}_color {f};\n", navn.replace('-', "_"))).collect();
        if variabler {
            format!("{eldre}:root {{ {nyere}}}\n")
        } else {
            eldre
        }
    }
}

/// Om denne GTK-en kjenner CSS-variabler: 4.16 og nyere.
pub fn kjenner_variabler() -> bool {
    (gtk::major_version(), gtk::minor_version()) >= (4, 16)
}

/// Hvor lys `#rrggbb` er, fra 0 til 1 (WCAGs relative luminans). `None` for alt annet.
fn lys(farge: &str) -> Option<f64> {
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

/// Der Omarchy holder det som gjelder nå, på en maskin som har det.
fn omarchy() -> Option<PathBuf> {
    Some(glib::home_dir().join(".local/state/omarchy/current")).filter(|d| d.join("theme/colors.toml").exists())
}

thread_local! {
    static PAA: gtk::CssProvider = gtk::CssProvider::new();
}

/// Ta på fargene brukeren har valgt, nå.
pub fn ta_paa(u: &Utseende) {
    let styrer = adw::StyleManager::default();
    let maskinens = u.colours == "computer";
    let tema = omarchy().filter(|_| maskinens).and_then(|d| std::fs::read_to_string(d.join("theme/colors.toml")).ok()).and_then(|t| Palett::omarchy(&t));
    styrer.set_color_scheme(match (u.theme.as_str(), &tema) {
        ("light", _) => adw::ColorScheme::ForceLight,
        ("dark", _) => adw::ColorScheme::ForceDark,
        (_, Some(t)) if t.mork => adw::ColorScheme::ForceDark,
        (_, Some(_)) => adw::ColorScheme::ForceLight,
        (_, None) => adw::ColorScheme::Default,
    });
    let mork = styrer.is_dark();
    // Et Omarchy-tema gjelder bare når det har samme lys som det brukeren ba om.
    let palett = tema.filter(|t| t.mork == mork).or_else(|| (!maskinens).then(|| Palett::ekorn(mork)));
    PAA.with(|p| p.load_from_string(&palett.map(|p| p.css(kjenner_variabler())).unwrap_or_default()));
}

/// Ha på fargene fra starten, og bytt når maskinen gjør det.
pub fn foelg(skjerm: &gtk::gdk::Display, ved_endring: impl Fn() + Clone + 'static) {
    PAA.with(|p| gtk::style_context_add_provider_for_display(skjerm, p, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION));
    let v = ved_endring.clone();
    adw::StyleManager::default().connect_dark_notify(move |_| v());
    // Omarchy legger et nytt tema i stedet for det gamle, og sier så fra i theme.name.
    let Some(mappe) = omarchy() else { return };
    let Ok(vakt) = gio::File::for_path(mappe).monitor_directory(gio::FileMonitorFlags::WATCH_MOVES, gio::Cancellable::NONE) else { return };
    vakt.connect_changed(move |_, _, _, _| ved_endring());
    // Den følger med så lenge appen kjører.
    std::mem::forget(vakt);
}

#[cfg(test)]
mod tester {
    use super::*;

    const NORD: &str = "mode = \"dark\"\n\naccent = \"#81a1c1\"\nbackground = \"#2e3440\"\ndark_background = \"#222730\"\nlighter_background = \"#3b4252\"\nforeground = \"#d8dee9\"\n";

    #[test]
    fn et_omarchy_tema_gir_sine_egne_farger() {
        let p = Palett::omarchy(NORD).unwrap();
        assert_eq!((p.mork, p.grunn.as_str(), p.blekk.as_str(), p.aksent.as_str(), p.hevet.as_str()), (true, "#2e3440", "#d8dee9", "#81a1c1", "#3b4252"));
        assert!(p.css(true).contains("@define-color accent_bg_color #81a1c1;") && p.css(true).contains("--window-bg-color: #2e3440;"));
    }

    #[test]
    fn en_eldre_gtk_faar_bare_de_navngitte_fargene() {
        let css = Palett::ekorn(false).css(false);
        assert!(css.contains("@define-color window_bg_color #F5F6F3;") && !css.contains("--"), "{css}");
    }

    #[test]
    fn et_lyst_tema_er_lyst_uansett_hva_det_sier() {
        let p = Palett::omarchy("background = \"#eff1f5\"\nforeground = \"#4c4f69\"\naccent = \"#1e66f5\"").unwrap();
        assert!(!p.mork);
        assert_eq!((p.paa_aksent.as_str(), p.hevet.as_str()), ("#eff1f5", "#eff1f5"));
    }

    #[test]
    fn bare_farger_kommer_inn_i_css() {
        assert_eq!(Palett::omarchy(""), None);
        assert_eq!(Palett::omarchy(&NORD.replace("#81a1c1", "#81a1c1; } * { opacity: 0")), None);
        assert_eq!(Palett::omarchy(&NORD.replace("#2e3440", "#ééé")), None);
    }

    #[test]
    fn ekorns_egne_farger_kan_leses() {
        for mork in [false, true] {
            let p = Palett::ekorn(mork);
            for (tekst, paa) in [(&p.blekk, &p.grunn), (&p.blekk, &p.side), (&p.blekk, &p.hevet), (&p.paa_aksent, &p.aksent), (&p.aksent, &p.grunn), (&p.aksent, &p.hevet)] {
                assert!(kontrast(tekst, paa).unwrap() >= 4.5, "{tekst} på {paa}");
            }
        }
    }
}
