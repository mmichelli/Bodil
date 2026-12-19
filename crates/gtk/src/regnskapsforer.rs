//! Regnskapsføreren på årskortet: merknadene som står åpne, om året er gjennomgått, og
//! knappen «Send til regnskapsføreren», som lager pakken i en mappe eieren velger.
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
    let knapp = gtk::Button::builder().label(tr!("Send til regnskapsføreren")).tooltip_text(tr!("Lag en pakke til regnskapsføreren i en mappe du velger: regnskapet, SAF-T, saldobalanse, hovedbok, bilag, protokoll, innsendingsstatus og et utkast til uttalelse fra styret. Filer med fødselsnummer er ikke med.")).css_classes(["pill", "flat"]).halign(gtk::Align::Start).build();
    let (ui, aar) = (ui.clone(), a.aar);
    knapp.connect_clicked(move |_| {
        let dialog = gtk::FileDialog::builder().title(tr!("Velg mappa pakken skal i")).modal(true).build();
        let ui2 = ui.clone();
        dialog.select_folder(Some(&ui.win), gio::Cancellable::NONE, move |valgt| {
            let Some(mappe) = valgt.ok().and_then(|f| f.path()) else { return };
            let til = mappe.join(format!("regnskapsforer-{aar}"));
            let r = regnskapsforer::skriv_pakke(&ui2.rot, aar, regnskapsforer::Maal::Mappe(&til), &i_dag().to_string(), false).map(|k| k.linjer.join("\n"));
            ui2.meld("regnskapsforer", aar, r);
        });
    });
    kort.append(&knapp);
}
