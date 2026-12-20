//! Regnskapsføreren på årskortet: merknadene som står åpne, om året er gjennomgått, og
//! knappen «Lag pakke til regnskapsføreren», som lager pakken i en mappe eieren velger.
//! Filene med fødselsnummer er ikke med herfra: de tas med i terminalen, med
//! `ekorn regnskapsforer <år> --med-fodselsnummer`.

use std::rc::Rc;

use adw::prelude::*;
use ekorn_core::{i_dag, kjerne, regnskapsforer, tr};
use gtk::gio;

use crate::{deler, Ui};

/// Linjene om regnskapsføreren, og knappen, under knappene på kortet for et ført år.
pub fn paa_kortet(ui: &Rc<Ui>, a: &kjerne::Aar, kort: &gtk::Box) {
    if !a.foert {
        return;
    }
    // Alt er en advarsel, utenom at regnskapsføreren har gått gjennom året og ingenting er endret.
    let uendret = regnskapsforer::les(&ui.rot, a.aar).ok().flatten().and_then(|t| t.gjennomgatt).is_some_and(|g| regnskapsforer::endret_siden(&ui.rot, a.aar, &g.versjon) == Ok(None));
    let linjer = regnskapsforer::statuslinjer(&ui.rot, a.aar);
    for (n, linje) in linjer.iter().enumerate() {
        let advarsel = !(uendret && n + 1 == linjer.len());
        kort.append(&deler::etikett(&crate::uten_kommandoer(linje.trim_start_matches("  - ")), &["caption", if advarsel { "warning" } else { "dim-label" }]));
    }
    let knapp = gtk::Button::builder().label(tr!("Lag pakke til regnskapsføreren")).tooltip_text(tr!("Lag en pakke til regnskapsføreren i en mappe du velger: regnskapet, SAF-T, saldobalanse, hovedbok, bilag, protokoll, innsendingsstatus og et utkast til uttalelse fra styret. Filer med fødselsnummer er ikke med.")).css_classes(["pill", "flat"]).halign(gtk::Align::Start).build();
    let (u, aar) = (ui.clone(), a.aar);
    knapp.connect_clicked(move |_| {
        let dialog = gtk::FileDialog::builder().title(tr!("Velg mappa pakken skal i")).modal(true).build();
        let ui2 = u.clone();
        dialog.select_folder(Some(&u.win), gio::Cancellable::NONE, move |valgt| {
            let Some(mappe) = valgt.ok().and_then(|f| f.path()) else { return };
            let til = mappe.join(format!("regnskapsforer-{aar}"));
            let r = regnskapsforer::skriv_pakke(&ui2.rot, aar, regnskapsforer::Maal::Mappe(&til), &i_dag().to_string(), false).map(|k| k.linjer.join("\n"));
            ui2.meld("regnskapsforer", aar, r);
        });
    });
    kort.append(&knapp);
    if ekorn_core::laas::er_laast(&ui.rot, a.aar) {
        return;
    }
    let rad = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    // Fila regnskapsføreren sender tilbake.
    let inn = gtk::Button::builder().label(tr!("Legg inn svaret fra regnskapsføreren …")).tooltip_text(tr!("Velg fila regnskapsføreren sendte tilbake (regnskapsforer.yaml). Ekorn sier fra om noe i den ikke kan leses.")).css_classes(["pill", "flat"]).build();
    let (ui, aar) = (ui.clone(), a.aar);
    inn.connect_clicked(move |_| {
        // Bare YAML-filer, så en annen fil ikke velges ved et uhell.
        let filter = gtk::FileFilter::new();
        filter.set_name(Some(&tr!("Svaret fra regnskapsføreren (regnskapsforer.yaml)")));
        filter.add_pattern("*.yaml");
        filter.add_pattern("*.yml");
        let filtre = gio::ListStore::new::<gtk::FileFilter>();
        filtre.append(&filter);
        let dialog = gtk::FileDialog::builder().title(tr!("Fila fra regnskapsføreren")).modal(true).filters(&filtre).default_filter(&filter).build();
        // I nedlastingsmappa, der et vedlegg fra e-post havner, og ikke i «Nylige», der en
        // eldre regnskapsforer.yaml kan stå først.
        if let Some(ned) = gtk::glib::user_special_dir(gtk::glib::UserDirectory::Downloads).filter(|d| d.is_dir()) {
            dialog.set_initial_folder(Some(&gio::File::for_path(ned)));
        }
        let ui2 = ui.clone();
        dialog.open(Some(&ui.win), gio::Cancellable::NONE, move |valgt| {
            let Some(fil) = valgt.ok().and_then(|f| f.path()) else { return };
            let r = regnskapsforer::legg_inn(&ui2.rot, aar, &fil).map(|k| k.linjer.join("\n"));
            ui2.meld("regnskapsforer", aar, r);
        });
    });
    rad.append(&inn);
    kort.append(&rad);
}

/// Merknadene som står åpne, med det eieren kan gjøre med hver, i en dialog. En merknad på
/// et svar har knappen «Ta tilbake svaret», så runden kan gjøres uten terminalen.
pub fn vis_merknader(ui: &Rc<Ui>, aar: i32) {
    let aapne = regnskapsforer::aapne(&ui.rot, aar).unwrap_or_default();
    let side = adw::PreferencesPage::new();
    let dialog = adw::Dialog::builder().title(tr!("Merknader fra regnskapsføreren for {aar}", aar)).content_width(600).content_height(620).build();
    for m in &aapne {
        let mut l = regnskapsforer::utfyllende(m, aar).into_iter().map(|x| crate::uten_kommandoer(&x));
        // Merknaden i sin helhet, også kommentaren: en tittel på gruppen ville kuttet den.
        let gruppe = adw::PreferencesGroup::new();
        let forste = format!("{}. {}", m.nr, l.next().unwrap_or_default());
        gruppe.add(&gtk::Label::builder().label(&forste).wrap(true).xalign(0.0).css_classes(["heading"]).margin_bottom(6).build());
        let tekst = l.collect::<Vec<_>>().join("\n\n");
        gruppe.add(&gtk::Label::builder().label(&tekst).wrap(true).xalign(0.0).selectable(true).css_classes(["dim-label"]).build());
        if let regnskapsforer::Gjelder::Svar { id, tittel, .. } = &m.gjelder {
            let k = gtk::Button::builder().label(tr!("Ta tilbake svaret")).tooltip_text(tr!("Spørsmålet stilles på nytt i veiviseren, så du kan svare annerledes.")).css_classes(["pill"]).halign(gtk::Align::Start).margin_top(8).build();
            let (u, d, id, tittel) = (ui.clone(), dialog.clone(), id.clone(), tittel.clone());
            k.connect_clicked(move |_| {
                let r = kjerne::veiviser_angre(&u.rot, aar, Some(&id)).map(|angret| match angret {
                    Some(_) => tr!("Angret: svaret på «{hva}» er tatt tilbake. Spørsmålet stilles på nytt.", hva = tittel),
                    None => tr!("Det er ingen svar å angre. Ingenting er endret."),
                });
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
