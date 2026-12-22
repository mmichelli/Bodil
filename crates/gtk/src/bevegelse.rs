//! Bevegelsen i vinduet. Den sier hva som skjedde: et svar ble tatt imot, et steg ble ferdig,
//! veien går fram eller tilbake. Den er kort, ingen venter på den (alt kan trykkes med en
//! gang), og en feilmelding står stille. Har eieren bedt maskinen om ro, står alt stille.

use std::time::Duration;

use adw::prelude::*;
use gtk::glib;

/// Skjermbytte, i millisekunder. Resten av tidene står i `CSS`.
const SKJERMBYTTE: u32 = 160;
/// Feltene under et svar foldes ut så lenge, i millisekunder.
pub const FOLD: u32 = 180;
/// Framdriften glir så lenge når et svar er tatt imot, i millisekunder.
const FRAMDRIFT: u32 = 420;
/// Så mange deler av en side kommer etter hverandre. Resten kommer sammen med den siste.
const ETTER_HVERANDRE: usize = 5;

// Ingen «to»: delene skal ende i sin egen stil. Dempet tekst er gjennomsiktig, og en slutt med
// full styrke ville vist den svart til den spratt tilbake til grå.
pub const CSS: &str = "
@keyframes frem { from { opacity: 0; transform: translateX(22px); } }
@keyframes tilbake { from { opacity: 0; transform: translateX(-22px); } }
@keyframes hake { from { opacity: 0; transform: scale(0.2); } 60% { transform: scale(1.35); } }
@keyframes ferdig { from { box-shadow: 0 0 0 0 alpha(@success_color, 0.55); } to { box-shadow: 0 0 0 18px alpha(@success_color, 0); } }
.frem { animation: frem 220ms cubic-bezier(0.2, 0.8, 0.2, 1) backwards; }
.tilbake { animation: tilbake 220ms cubic-bezier(0.2, 0.8, 0.2, 1) backwards; }
.nr1 { animation-delay: 25ms; }
.nr2 { animation-delay: 50ms; }
.nr3 { animation-delay: 75ms; }
.nr4 { animation-delay: 100ms; }
.hake { animation: hake 380ms ease-out 140ms backwards; }
.feires { animation: ferdig 900ms ease-out 140ms; }
.svarkort { transition: box-shadow 140ms ease-out, background-color 140ms ease-out; }
.svarkort.kan-velges:hover { background-color: mix(@card_bg_color, @accent_bg_color, 0.04); }
.svarkort.valgt { box-shadow: 0 0 0 2px @accent_bg_color; background-color: mix(@card_bg_color, @accent_bg_color, 0.07); }
";

/// Veien siden tok: til neste spørsmål, eller tilbake til det forrige.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Vei {
    Frem,
    Tilbake,
}

/// Det veiviseren viste sist: nok til å se om siden er en annen, og hvilken vei den gikk.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Sist {
    pub aar: i32,
    pub gjort: usize,
    pub alt: usize,
    /// Det som skiller én side fra en annen: spørsmålet, eller hva slags side det er.
    pub side: String,
}

impl Sist {
    pub fn andel(&self) -> f64 {
        if self.alt == 0 { 0.0 } else { self.gjort as f64 / self.alt as f64 }
    }

    /// Veien fra `foer` og hit. `None` når det er den samme siden, tegnet på nytt.
    pub fn vei_fra(&self, foer: &Sist) -> Option<Vei> {
        if self.aar != foer.aar || self.side == foer.side {
            return None;
        }
        Some(if self.gjort < foer.gjort { Vei::Tilbake } else { Vei::Frem })
    }
}

/// Har eieren bedt maskinen om mindre bevegelse?
pub fn rolig() -> bool {
    let Some(s) = gtk::Settings::default() else { return true };
    // «Reduser bevegelse» er en egen innstilling fra GTK 4.20. Eldre har bare av og på.
    let redusert = s.find_property("gtk-interface-reduced-motion").is_some_and(|_| {
        let verdi = s.property_value("gtk-interface-reduced-motion");
        glib::EnumValue::from_value(&verdi).is_some_and(|(_, v)| v.nick() == "reduce")
    });
    redusert || !s.is_gtk_enable_animations()
}

/// Lar delene av en side komme inn, tett etter hverandre.
pub fn inn(deler: &[gtk::Widget], vei: Vei) {
    if rolig() {
        return;
    }
    for (i, d) in deler.iter().enumerate() {
        d.add_css_class(match vei {
            Vei::Frem => "frem",
            Vei::Tilbake => "tilbake",
        });
        d.add_css_class(&format!("nr{}", i.min(ETTER_HVERANDRE - 1)));
    }
}

/// Setter framdriften, og lar den gli dit fra der den sto. Linja skal allerede stå på siden.
pub fn framdrift(linje: &gtk::ProgressBar, fra: f64, til: f64) {
    if rolig() || (fra - til).abs() < f64::EPSILON {
        return linje.set_fraction(til);
    }
    linje.set_fraction(fra);
    let glid = adw::TimedAnimation::new(linje, fra, til, FRAMDRIFT, adw::PropertyAnimationTarget::new(linje, "fraction"));
    glid.set_easing(adw::Easing::EaseOutCubic);
    glid.play();
}

/// Ruller mykt til `til`.
pub fn rull(flate: &gtk::ScrolledWindow, til: f64) {
    let plass = flate.vadjustment();
    if rolig() {
        return plass.set_value(til);
    }
    let glid = adw::TimedAnimation::new(flate, plass.value(), til, FRAMDRIFT / 2, adw::PropertyAnimationTarget::new(&plass, "value"));
    glid.set_easing(adw::Easing::EaseOutCubic);
    glid.play();
}

/// Et steg som nettopp ble gjort: haken spretter på plass.
pub fn hake(merke: &impl IsA<gtk::Widget>) {
    engang(merke, "hake", Duration::from_millis(600));
}

/// Et år som nettopp ble låst: en ring av lys rundt kortet, én gang.
pub fn feir(kort: &impl IsA<gtk::Widget>) {
    engang(kort, "feires", Duration::from_millis(1200));
}

fn engang(w: &impl IsA<gtk::Widget>, klasse: &'static str, varighet: Duration) {
    if rolig() {
        return;
    }
    w.add_css_class(klasse);
    let w = w.upcast_ref::<gtk::Widget>().downgrade();
    glib::timeout_add_local_once(varighet, move || {
        if let Some(w) = w.upgrade() {
            w.remove_css_class(klasse);
        }
    });
}

/// Skjermene toner over i hverandre.
pub fn skjermbytte(stabel: &gtk::Stack) {
    stabel.set_transition_duration(SKJERMBYTTE);
    stabel.set_transition_type(if rolig() { gtk::StackTransitionType::None } else { gtk::StackTransitionType::Crossfade });
}

#[cfg(test)]
mod tester {
    use super::*;

    fn s(aar: i32, gjort: usize, side: &str) -> Sist {
        Sist { aar, gjort, alt: 14, side: side.into() }
    }

    #[test]
    fn siden_gaar_fram_ved_et_svar_tilbake_ved_angre_og_staar_stille_ellers() {
        let foer = s(2025, 3, "a");
        assert_eq!(s(2025, 4, "b").vei_fra(&foer), Some(Vei::Frem));
        assert_eq!(s(2025, 2, "c").vei_fra(&foer), Some(Vei::Tilbake));
        // Tegnet på nytt, fordi utseendet ble endret eller mappa lest igjen.
        assert_eq!(s(2025, 3, "a").vei_fra(&foer), None);
        // Et annet år er en annen side, ikke et steg videre.
        assert_eq!(s(2024, 4, "b").vei_fra(&foer), None);
    }

    #[test]
    fn framdriften_er_null_uten_steg() {
        assert_eq!(Sist { aar: 2025, gjort: 0, alt: 0, side: String::new() }.andel(), 0.0);
        assert_eq!(s(2025, 7, "a").andel(), 0.5);
    }
}
