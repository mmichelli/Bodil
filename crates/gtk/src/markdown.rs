//! Markdown vist formatert, til lesing: gjennomgangen og loggen. Stilene er de samme som
//! i notatene i Elg (crates/gtk/src/markdown.rs): tre overskrifter på utseendets skala,
//! fet, kursiv, kode, sitat og punktlister med hengende innrykk. Merkene tas bort og
//! blir til stiler i kjernen (`ekorn_core::vindu::markdown`); her blir stilene til tagger.

use gtk::prelude::*;

use ekorn_core::vindu::markdown::linjer;

use crate::utseende::uts;

/// Plassen et punktmerke tar, og dermed hvor langt inn linjene under det starter.
const PUNKT: i32 = 18;

/// En tekstvisning med Markdown-teksten formatert. Den kan merkes og kopieres, men ikke
/// endres. Elleve sifre på rad vises aldri.
pub fn vis(tekst: &str) -> gtk::TextView {
    let view = gtk::TextView::builder().editable(false).cursor_visible(false).wrap_mode(gtk::WrapMode::WordChar).top_margin(8).bottom_margin(8).css_classes(["notepad"]).build();
    let b = view.buffer();
    let graa = gtk::gdk::RGBA::new(0.5, 0.5, 0.5, 1.0);
    // Skalaen fra utseendet: hver overskrift så mye større enn den under, satt tettere
    // enn teksten, med luft over.
    let [h3, h2, h1] = uts(|u| u.overskrifter());
    b.create_tag(Some("h1"), &[("weight", &800), ("scale", &h1), ("line-height", &1.15f32), ("pixels-below-lines", &4)]);
    b.create_tag(Some("h2"), &[("weight", &700), ("scale", &h2), ("line-height", &1.2f32), ("pixels-above-lines", &6), ("pixels-below-lines", &2)]);
    b.create_tag(Some("h3"), &[("weight", &700), ("scale", &h3), ("line-height", &1.25f32), ("pixels-above-lines", &2)]);
    b.create_tag(Some("bold"), &[("weight", &650)]);
    b.create_tag(Some("gap"), &[("scale", &0.5)]);
    b.create_tag(Some("italic"), &[("style", &gtk::pango::Style::Italic)]);
    b.create_tag(Some("code"), &[("family", &"monospace"), ("scale", &0.92)]);
    b.create_tag(Some("quote"), &[("style", &gtk::pango::Style::Italic), ("foreground-rgba", &graa), ("left-margin", &14)]);
    b.create_tag(Some("list"), &[("left-margin", &PUNKT), ("indent", &-PUNKT)]);
    b.create_tag(Some("table"), &[("scale", &0.92), ("left-margin", &PUNKT), ("indent", &-PUNKT), ("pixels-above-lines", &3), ("pixels-below-lines", &3)]);
    let mut tabs = gtk::pango::TabArray::new(1, true);
    tabs.set_tab(0, gtk::pango::TabAlign::Left, PUNKT);
    view.set_tabs(&tabs);
    let mut slutt = b.end_iter();
    for (n, linje) in linjer(tekst).iter().enumerate() {
        if n > 0 {
            b.insert(&mut slutt, "\n");
        }
        for bit in linje {
            b.insert_with_tags_by_name(&mut slutt, &bit.tekst, &bit.stiler);
        }
    }
    view
}
