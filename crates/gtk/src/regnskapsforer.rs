//! Regnskapsføreren på årskortet: merknadene som står åpne, om året er gjennomgått, og
//! knappen «Lag pakke til regnskapsføreren», som lager pakken i en mappe eieren velger.
//! Filene med fødselsnummer er ikke med herfra: de tas med i terminalen, med
//! `ekorn regnskapsforer <år> --med-fodselsnummer`. Teksten og avgjørelsene er kjernens
//! (`ekorn_core::vindu::regnskapsforer`).

use std::rc::Rc;

use adw::prelude::*;
use ekorn_core::vindu::{regnskapsforer as vr, steg};
use ekorn_core::{i_dag, kjerne};
use gtk::gio;

use crate::{deler, Ui};

/// Linjene om regnskapsføreren, og knappen, under knappene på kortet for et ført år.
pub fn paa_kortet(ui: &Rc<Ui>, a: &kjerne::Aar, kort: &gtk::Box) {
    let Some(k) = vr::kort(&ui.rot, a.aar, a.foert) else { return };
    for (linje, advarsel) in &k.linjer {
        kort.append(&deler::etikett(linje, &["caption", if *advarsel { "warning" } else { "dim-label" }]));
    }
    let (navn, hjelp, tittel) = k.pakke;
    let knapp = gtk::Button::builder().label(navn).tooltip_text(hjelp).css_classes(["pill", "flat"]).halign(gtk::Align::Start).build();
    let (u, aar) = (ui.clone(), a.aar);
    knapp.connect_clicked(move |k| {
        let dialog = gtk::FileDialog::builder().title(tittel.as_str()).modal(true).build();
        let (ui2, k2) = (u.clone(), k.clone());
        dialog.select_folder(Some(&u.win), gio::Cancellable::NONE, move |valgt| {
            let Some(mappe) = valgt.ok().and_then(|f| f.path()) else { return };
            // Pakken leser alle bilagene, så den lages i en egen tråd, og knappen venter så lenge.
            k2.set_sensitive(false);
            let (rot, k3) = (ui2.rot.clone(), k2.clone());
            gtk::glib::spawn_future_local(async move {
                let r = gio::spawn_blocking(move || steg::regnskapsforer_pakke(&rot, aar, &mappe, &i_dag().to_string())).await;
                k3.set_sensitive(true);
                ui2.meld("regnskapsforer", aar, r.unwrap_or_else(|_| Err(ekorn_core::vindu::lager::stoppet())));
            });
        });
    });
    kort.append(&knapp);
    let Some((navn, hjelp, filternavn, tittel)) = k.svar else { return };
    let rad = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    // Fila regnskapsføreren sender tilbake.
    let inn = gtk::Button::builder().label(navn).tooltip_text(hjelp).css_classes(["pill", "flat"]).build();
    let (ui, aar) = (ui.clone(), a.aar);
    inn.connect_clicked(move |_| {
        // Bare YAML-filer, så en annen fil ikke velges ved et uhell.
        let filter = gtk::FileFilter::new();
        filter.set_name(Some(&filternavn));
        filter.add_pattern("*.yaml");
        filter.add_pattern("*.yml");
        let filtre = gio::ListStore::new::<gtk::FileFilter>();
        filtre.append(&filter);
        let dialog = gtk::FileDialog::builder().title(tittel.as_str()).modal(true).filters(&filtre).default_filter(&filter).build();
        // I nedlastingsmappa, der et vedlegg fra e-post havner, og ikke i «Nylige», der en
        // eldre regnskapsforer.yaml kan stå først.
        if let Some(ned) = gtk::glib::user_special_dir(gtk::glib::UserDirectory::Downloads).filter(|d| d.is_dir()) {
            dialog.set_initial_folder(Some(&gio::File::for_path(ned)));
        }
        let ui2 = ui.clone();
        dialog.open(Some(&ui.win), gio::Cancellable::NONE, move |valgt| {
            let Some(fil) = valgt.ok().and_then(|f| f.path()) else { return };
            ui2.meld("regnskapsforer", aar, steg::regnskapsforer_svar(&ui2.rot, aar, &fil));
        });
    });
    rad.append(&inn);
    kort.append(&rad);
}

/// Merknadene som står åpne, med det eieren kan gjøre med hver, i en dialog. En merknad på
/// et svar har knappen «Ta tilbake svaret», så runden kan gjøres uten terminalen.
pub fn vis_merknader(ui: &Rc<Ui>, aar: i32) {
    let (tittel, merknader) = vr::merknader(&ui.rot, aar);
    let side = adw::PreferencesPage::new();
    let dialog = adw::Dialog::builder().title(tittel).content_width(600).content_height(620).build();
    for m in merknader {
        // Merknaden i sin helhet, også kommentaren: en tittel på gruppen ville kuttet den.
        let gruppe = adw::PreferencesGroup::new();
        gruppe.add(&gtk::Label::builder().label(&m.overskrift).wrap(true).xalign(0.0).css_classes(["heading"]).margin_bottom(6).build());
        gruppe.add(&gtk::Label::builder().label(&m.tekst).wrap(true).xalign(0.0).selectable(true).css_classes(["dim-label"]).build());
        if let Some((id, navn, hjelp)) = m.ta_tilbake {
            let k = gtk::Button::builder().label(navn).tooltip_text(hjelp).css_classes(["pill"]).halign(gtk::Align::Start).margin_top(8).build();
            let (u, d) = (ui.clone(), dialog.clone());
            k.connect_clicked(move |_| {
                let r = steg::merknad_ta_tilbake(&u.rot, aar, &id);
                let _ = ekorn_core::logg::foer_svar(&u.rot, "foer", Some(aar), &r);
                d.close();
                // Skjermbyttet tar bort kvitteringen, så den settes etterpå.
                u.vis(crate::Skjerm::Veiviser, aar);
                *u.kvittering.borrow_mut() = Some(match r {
                    Ok(t) => (t, false),
                    Err(t) => (t, true),
                });
                u.oppdater();
            });
            gruppe.add(&k);
        }
        side.add(&gruppe);
    }
    let hode = adw::HeaderBar::new();
    let visning = adw::ToolbarView::new();
    visning.add_top_bar(&hode);
    visning.set_content(Some(&side));
    dialog.set_child(Some(&visning));
    dialog.present(Some(&ui.win));
}
