//! Tastene og kommandolista. Hvilken tast som gjør hva står i utseendet
//! (`ekorn_core::utseende::HANDLINGER`, med eierens egne i `look.json`), og vinduets
//! handlinger har de samme navnene. Hentet fra Elg (crates/gtk/src/commands.rs).

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;
use ekorn_core::utseende::{Tast, HANDLINGER, KNAPPER};
use ekorn_core::{kjerne, laas};
use gtk::{gdk, glib, pango};

use crate::utseende::uts;
use crate::{t, Skjerm, Ui};

/// Tasten som ble trykket, navngitt som i `look.json`. Shift endrer ikke navnet: det
/// tasten skriver uten, teller.
fn trykket(tast: gdk::Key, holdt: gdk::ModifierType) -> Option<Tast> {
    use gdk::ModifierType as M;
    let navn = match tast {
        gdk::Key::Return | gdk::Key::KP_Enter => "enter".into(),
        gdk::Key::ISO_Left_Tab => "tab".into(),
        gdk::Key::Page_Up => "pageup".into(),
        gdk::Key::Page_Down => "pagedown".into(),
        gdk::Key::space => "space".into(),
        annen => match annen.to_unicode().filter(|c| !c.is_control()) {
            Some(c) => c.to_lowercase().to_string(),
            None => annen.name()?.to_lowercase(),
        },
    };
    Some(Tast { ctrl: holdt.contains(M::CONTROL_MASK), alt: holdt.contains(M::ALT_MASK), shift: holdt.contains(M::SHIFT_MASK), navn })
}

fn kjoer(ui: &Ui, handling: &str) {
    let _ = WidgetExt::activate_action(&ui.win, &format!("win.{handling}"), None);
}

/// Om handlingen kan gjøres der brukeren står nå.
fn kan(ui: &Ui, handling: &str) -> bool {
    let knapp = |k: &RefCell<Option<gtk::Button>>| k.borrow().as_ref().is_some_and(|k| k.is_sensitive() && k.is_mapped());
    match handling {
        "oversikt" => ui.skjerm() != Skjerm::Oversikt,
        "svar" => knapp(&ui.svarknapp),
        // I et tekstfelt er Ctrl+Z feltets egen angring.
        "angre" => knapp(&ui.angreknapp) && !gtk::prelude::GtkWindowExt::focus(&ui.win).is_some_and(|f| f.is::<gtk::Text>()),
        _ => true,
    }
}

/// La tastene i utseendet kjøre handlingene sine.
pub fn lytt(ui: &Rc<Ui>) {
    let taster = gtk::EventControllerKey::new();
    taster.set_propagation_phase(gtk::PropagationPhase::Capture);
    let u = ui.clone();
    taster.connect_key_pressed(move |_, tast, _, holdt| {
        // En dialog som står oppe har tastene sine selv.
        if u.win.visible_dialog().is_some() {
            return glib::Propagation::Proceed;
        }
        let Some(handling) = trykket(tast, holdt).and_then(|t| uts(|uts| uts.handling(&t))) else { return glib::Propagation::Proceed };
        if !kan(&u, handling) {
            return glib::Propagation::Proceed;
        }
        kjoer(&u, handling);
        glib::Propagation::Stop
    });
    ui.win.add_controller(taster);
}

/// Én ting som kan gjøres nå: navnet, tasten, og det som gjøres.
struct Kommando {
    navn: String,
    tast: String,
    gjoer: Box<dyn Fn(&Rc<Ui>)>,
}

/// Alt som kan gjøres nå: handlingene, og knappene på hvert åpent årskort.
fn kommandoer(ui: &Rc<Ui>) -> Vec<Kommando> {
    let mut ut: Vec<Kommando> = Vec::new();
    for (id, navn, _) in HANDLINGER {
        if id != "kommandoer" && kan(ui, id) {
            ut.push(Kommando { navn: ekorn_core::sprak::tr(navn), tast: uts(|u| u.tast(id)).map(|t| t.vist()).unwrap_or_default(), gjoer: Box::new(move |ui| kjoer(ui, id)) });
        }
    }
    for a in laas::aarsmapper(&ui.rot).into_iter().rev().map(|a| kjerne::status(&ui.rot, a)).filter(|a| !a.laast) {
        for id in KNAPPER {
            if id != "veiviser" && !a.foert || id == "send" && !crate::sende::har_filer(&ui.rot, a.aar) {
                continue;
            }
            let navn = if id == "veiviser" && !a.foert { t("kort.veiviser.ny") } else { t(&format!("kort.{id}")) };
            let aar = a.aar;
            ut.push(Kommando { navn: format!("{aar}: {navn}"), tast: String::new(), gjoer: Box::new(move |ui| ui.kjoer(id, aar)) });
        }
    }
    ut
}

/// Alt som kan gjøres nå, funnet ved å skrive.
pub fn palett(ui: &Rc<Ui>) {
    let felt = gtk::SearchEntry::builder().placeholder_text(t("kommandoer.sok")).hexpand(true).build();
    felt.set_search_delay(0);
    felt.set_margin_top(12);
    felt.set_margin_start(12);
    felt.set_margin_end(12);
    let liste = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::Browse).build();
    let kropp = gtk::Box::new(gtk::Orientation::Vertical, 6);
    kropp.append(&felt);
    let rull = gtk::ScrolledWindow::builder().child(&liste).vexpand(true).hscrollbar_policy(gtk::PolicyType::Never).margin_bottom(8).build();
    kropp.append(&rull);
    let dialog = adw::Dialog::builder().title(t("kommandoer.tittel")).content_width(520).content_height(420).child(&kropp).focus_widget(&felt).css_classes(["spot"]).build();

    let alle = Rc::new(kommandoer(ui));
    let funnet: Rc<RefCell<Vec<usize>>> = Rc::default();
    let fyll = {
        let (liste, funnet, alle) = (liste.clone(), funnet.clone(), alle.clone());
        move |skrevet: &str| {
            let ord: Vec<String> = skrevet.to_lowercase().split_whitespace().map(str::to_string).collect();
            let naa: Vec<usize> = alle.iter().enumerate().filter(|(_, k)| ord.iter().all(|o| k.navn.to_lowercase().contains(o))).map(|(n, _)| n).collect();
            liste.remove_all();
            for n in &naa {
                let rad = gtk::Box::new(gtk::Orientation::Horizontal, 12);
                rad.set_margin_top(9);
                rad.set_margin_bottom(9);
                rad.set_margin_start(8);
                rad.set_margin_end(8);
                rad.append(&gtk::Label::builder().label(&alle[*n].navn).xalign(0.0).hexpand(true).ellipsize(pango::EllipsizeMode::End).build());
                rad.append(&gtk::Label::builder().label(&alle[*n].tast).css_classes(["key"]).build());
                liste.append(&rad);
            }
            liste.select_row(liste.row_at_index(0).as_ref());
            *funnet.borrow_mut() = naa;
        }
    };
    fyll("");
    felt.connect_search_changed(move |e| fyll(&e.text()));

    let velg = {
        let (ui, liste, dialog) = (ui.clone(), liste.clone(), dialog.clone());
        move || {
            let Some(n) = liste.selected_row().and_then(|r| funnet.borrow().get(r.index() as usize).copied()) else { return };
            dialog.close();
            (alle[n].gjoer)(&ui);
        }
    };
    let v = velg.clone();
    felt.connect_activate(move |_| v());
    liste.connect_row_activated(move |_, _| velg());
    let piler = gtk::EventControllerKey::new();
    piler.set_propagation_phase(gtk::PropagationPhase::Capture);
    let d = dialog.clone();
    piler.connect_key_pressed(move |_, tast, _, _| {
        let steg = match tast {
            gdk::Key::Down => 1,
            gdk::Key::Up => -1,
            gdk::Key::Escape => {
                d.close();
                return glib::Propagation::Stop;
            }
            _ => return glib::Propagation::Proceed,
        };
        let her = liste.selected_row().map_or(0, |r| r.index());
        if let Some(rad) = liste.row_at_index((her + steg).max(0)) {
            liste.select_row(Some(&rad));
            // Det skrives videre i feltet, så lista flyttes for hånd.
            if let Some(plass) = rad.compute_bounds(&liste) {
                rull.vadjustment().clamp_page(plass.y().into(), (plass.y() + plass.height()).into());
            }
        }
        glib::Propagation::Stop
    });
    dialog.add_controller(piler);
    dialog.present(Some(&ui.win));
}
