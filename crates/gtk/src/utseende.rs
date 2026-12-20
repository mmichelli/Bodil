//! Utseendet eieren, eller eierens assistent, har satt (`ekorn_core::utseende`), båret av
//! vinduet og fulgt mens appen kjører. Hentet fra Elg (crates/gtk/src/look.rs).

use std::cell::RefCell;
use std::rc::Rc;
use std::time::SystemTime;

use ekorn_core::sprak::Sprak;
use ekorn_core::utseende::{mappe, Utseende, FIL};
use adw::prelude::*;
use gtk::glib;

use crate::farger::{kjenner_variabler, kontrast};
use crate::Ui;

thread_local! {
    static PAA: gtk::CssProvider = gtk::CssProvider::new();
    static NAA: RefCell<Utseende> = RefCell::new(Utseende::default());
    /// Kolonnene teksten er satt i, på hver side.
    static KOLONNER: RefCell<Vec<adw::Clamp>> = const { RefCell::new(Vec::new()) };
}

/// Les noe ut av utseendet som gjelder nå.
pub fn uts<R>(f: impl FnOnce(&Utseende) -> R) -> R {
    NAA.with_borrow(f)
}

/// En kolonne med tekst: så bred som utseendet sier, nå og når utseendet endres.
pub fn kolonne(clamp: &adw::Clamp) {
    clamp.set_maximum_size(uts(|u| u.column) as i32);
    KOLONNER.with_borrow_mut(|alle| alle.push(clamp.clone()));
}

/// Utseendet som stilark. `system` er størrelsen på systemets tekst i punkter: appens
/// størrelser gis mot den, så tekst brukeren har bedt maskinen forstørre også blir større
/// her. `variabler` er om denne GTK-en kjenner CSS-variabler.
fn css(u: &Utseende, system: f64, variabler: bool) -> String {
    let em = u.text / system;
    let [h3, h2, h1] = u.overskrifter();
    let px = |n: f64| (n * u.luft()).round() as i32;
    // GTK regner linjeavstanden mot skriftens egen linjehøyde (om lag 1,2 ganger størrelsen),
    // ikke mot størrelsen. Uten omregningen ble 1,5 til nesten 1,8 på skjermen.
    let linje = (u.line / 1.2).max(1.0);
    let mut css = format!(".side {{ font-size: {em:.4}em; }}\n.les, .notepad {{ line-height: {:.3}; }}\n.doc-title {{ font-size: {h1:.3}em; }}\n.aarstall {{ font-size: {h2:.3}em; }}\n.section {{ font-size: {h3:.3}em; }}\n", linje);
    css += &format!(".kort {{ padding: {}px; }}\n.valg {{ padding: {}px {}px; }}\n.melding {{ padding: {}px {}px; }}\n", px(18.0), px(12.0), px(14.0), px(12.0), px(16.0));
    if !u.font.is_empty() {
        css += &format!("window, popover, dialog, toast, tooltip {{ font-family: \"{}\"; }}\n", u.font);
    }
    if !u.accent.is_empty() {
        let a = &u.accent;
        // Teksten oppå aksenten er den av lys og mørk som leses best.
        let paa = if kontrast("#FFFFFF", a).unwrap_or(0.0) >= kontrast("#12161E", a).unwrap_or(0.0) { "#FFFFFF" } else { "#12161E" };
        css += &format!("@define-color accent_bg_color {a};\n@define-color accent_color {a};\n@define-color accent_fg_color {paa};\n");
        if variabler {
            css += &format!(":root {{ --accent-bg-color: {a}; --accent-color: {a}; --accent-fg-color: {paa}; }}\n");
        }
    }
    if !u.keys {
        css += ".key { font-size: 0; opacity: 0; }\n";
    }
    css
}

/// Størrelsen på systemets tekst, i punkter på skjermen.
fn systemtekst() -> f64 {
    let navngitt = gtk::Settings::default().and_then(|s| s.gtk_font_name()).map(|n| gtk::pango::FontDescription::from_string(&n));
    let punkter = navngitt.map(|d| f64::from(d.size()) / f64::from(gtk::pango::SCALE)).filter(|p| *p > 4.0).unwrap_or(12.0);
    punkter * 4.0 / 3.0
}

fn ha_paa(ui: &Rc<Ui>, u: &Utseende) {
    PAA.with(|p| p.load_from_string(&css(u, systemtekst(), kjenner_variabler())));
    KOLONNER.with_borrow(|alle| {
        for k in alle {
            k.set_maximum_size(u.column as i32);
        }
    });
    let foer = NAA.replace(u.clone());
    let byttet = ekorn_core::sprak::naa() != spraak(u);
    ekorn_core::sprak::sett(spraak(u));
    if foer.sidebar != u.sidebar {
        ui.sett_sidefelt(u.sidebar);
    }
    crate::farger::ta_paa(u);
    if !u.tips {
        ui.skjul_tips();
    }
    // Ordlyd, knapper og taster står i det som tegnes: alt tegnes på nytt.
    ui.tegn();
    // Står innstillingene oppe, er de skrevet på det gamle språket: åpne dem på nytt.
    if byttet {
        if let Some(dialog) = ui.win.visible_dialog().filter(|d| d.is::<adw::PreferencesDialog>()) {
            let ui = ui.clone();
            glib::idle_add_local_once(move || {
                dialog.close();
                crate::oppsett::aapne(&ui);
            });
        }
    }
}

/// Språket vinduet skal snakke: `EKORN_SPRAK` først, så `language` i utseendet, så maskinens
/// språk. Samme rekkefølge som i `ekorn_core::sprak`, men med utseendet som nettopp er lest.
fn spraak(u: &Utseende) -> Sprak {
    let miljo = |navn: &str| std::env::var(navn).ok().filter(|v| !v.is_empty());
    if let Some(s) = miljo(ekorn_core::sprak::MILJO).as_deref().and_then(Sprak::fra_kode) {
        return s;
    }
    if let Some(s) = Sprak::fra_kode(&u.language) {
        return s;
    }
    match ["LC_ALL", "LC_MESSAGES", "LANG"].iter().find_map(|n| miljo(n)) {
        Some(v) if Sprak::fra_kode(&v) == Some(Sprak::En) => Sprak::En,
        _ => Sprak::Nb,
    }
}

/// Les fila nå og ha på det som står der. Det som er galt med fila sies som en melding.
pub fn les(ui: &Rc<Ui>) {
    let (u, galt) = Utseende::les(&mappe());
    ha_paa(ui, &u);
    if let Some(galt) = galt {
        ui.toast(&galt);
    }
}

/// Utseendet i fila før vinduet finnes: størrelsen vinduet åpnes i står der.
pub fn foer_vinduet() {
    let u = Utseende::les(&mappe()).0;
    ekorn_core::sprak::sett(spraak(&u));
    NAA.set(u);
}

/// Ha på utseendet i fila, og følg fila når den endres.
pub fn foelg(ui: &Rc<Ui>) {
    let fil = mappe().join(FIL);
    let endret = move || std::fs::metadata(&fil).and_then(|m| m.modified()).ok();
    // Over appens egne stiler og fargene: dette er det brukeren ba om.
    PAA.with(|p| gtk::style_context_add_provider_for_display(&gtk::prelude::WidgetExt::display(&ui.win), p, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION + 1));
    les(ui);
    let (ui, mut sett): (Rc<Ui>, Option<SystemTime>) = (ui.clone(), endret());
    glib::timeout_add_seconds_local(1, move || {
        let naa = endret();
        if naa != sett {
            sett = naa;
            les(&ui);
        }
        glib::ControlFlow::Continue
    });
}

#[cfg(test)]
mod tester {
    use super::*;

    #[test]
    fn utseendet_baeres_som_stiler_og_ingenting_legges_til_som_ikke_er_bedt_om() {
        // Ekorns eget utseende, der systemets tekst er 16 punkter: størrelsene appen kommer med.
        assert_eq!(
            css(&Utseende::default(), 16.0, true),
            ".side { font-size: 1.0625em; }\n.les, .notepad { line-height: 1.250; }\n.doc-title { font-size: 1.728em; }\n.aarstall { font-size: 1.440em; }\n.section { font-size: 1.200em; }\n.kort { padding: 18px; }\n.valg { padding: 12px 14px; }\n.melding { padding: 12px 16px; }\n"
        );
        let u = Utseende { text: 20.0, font: "Atkinson Hyperlegible".into(), accent: "#aa3355".into(), keys: false, density: "compact".into(), ..Utseende::default() };
        let paa = css(&u, 16.0, false);
        assert!(paa.contains(".side { font-size: 1.2500em;"));
        assert!(paa.contains("font-family: \"Atkinson Hyperlegible\";"));
        assert!(paa.contains("@define-color accent_bg_color #aa3355;") && paa.contains("@define-color accent_fg_color #FFFFFF;") && !paa.contains(":root"));
        assert!(paa.contains(".key { font-size: 0;"));
        assert!(paa.contains(".kort { padding: 13px; }"));
        assert!(css(&u, 16.0, true).contains(":root { --accent-bg-color: #aa3355;"));
        // En lys aksent får mørk tekst oppå seg.
        assert!(css(&Utseende { accent: "#eeddc0".into(), ..Utseende::default() }, 16.0, false).contains("accent_fg_color #12161E;"));
        // Der systemets tekst er mindre, er de samme punktene mer av den.
        assert!(css(&Utseende::default(), 14.0, true).starts_with(".side { font-size: 1.2143em;"));
    }
}
