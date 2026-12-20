//! Fargene appen har på seg: Ekorns egne, de samme som på nettsiden og i søsterappen Elg,
//! eller maskinens. Hentet fra Elg (crates/gtk/src/colours.rs) og tilpasset.
//!
//! På Omarchy er maskinens farger de fra temaet som gjelder nå, og de følger temaet når
//! det byttes. Ellers er de skrivebordets, som libadwaita følger av seg selv.

use std::path::PathBuf;

use adw::prelude::*;
use gtk::{gio, glib};

use ekorn_core::utseende::Utseende;
use ekorn_core::vindu::farger::Palett;

/// Paletten bor i kjernen (`ekorn_core::vindu::farger`), så Mac og Windows har de samme
/// fargene. Her blir den til CSS.
trait Css {
    fn css(&self, variabler: bool) -> String;
}

impl Css for Palett {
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
    fn et_omarchy_tema_blir_til_css() {
        let p = Palett::omarchy(NORD).unwrap();
        assert!(p.css(true).contains("@define-color accent_bg_color #81a1c1;") && p.css(true).contains("--window-bg-color: #2e3440;"));
    }

    #[test]
    fn en_eldre_gtk_faar_bare_de_navngitte_fargene() {
        let css = Palett::ekorn(false).css(false);
        assert!(css.contains("@define-color window_bg_color #F5F6F3;") && !css.contains("--"), "{css}");
    }
}
