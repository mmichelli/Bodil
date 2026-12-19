//! Innstillinger: hvordan appen ser ut og hva som vises. Hver endring skrives til
//! `look.json` med en gang den gjøres, og appen har den på seg i samme øyeblikk. Det er
//! den samme fila en AI-assistent endrer, og de samme reglene gjelder: en verdi som ikke
//! kan brukes skrives ikke.

use std::rc::Rc;

use adw::prelude::*;
use ekorn_core::tr;
use ekorn_core::utseende::{mappe, Utseende, FIL};
use ekorn_core::sprak::Sprak;
use gtk::{gio, glib};
use serde_json::{json, Value};

use crate::utseende::uts;
use crate::{t, Ui};

/// Gjør én endring i fila og ha den på. Det som er galt sies som en melding.
fn endre(ui: &Rc<Ui>, endring: Value) {
    let mappe = mappe();
    let endring = endring.as_object().cloned().unwrap_or_default();
    // En fil som er gal bygges det ikke på: endringen starter fra Ekorns eget utseende.
    match Utseende::les(&mappe).0.med(&endring) {
        Ok(u) => match u.lagre(&mappe) {
            Ok(()) => crate::utseende::les(ui),
            Err(e) => ui.toast(&tr!("Utseendet kunne ikke skrives: {e}. Ingenting er endret.", e)),
        },
        Err(e) => ui.toast(&tr!("{e} Ingenting er endret.", e)),
    }
}

fn valg(ui: &Rc<Ui>, gruppe: &adw::PreferencesGroup, felt: &'static str, navn: &str, hjelp: &str, verdier: &'static [&'static str], tekster: &[String], naa: &str) {
    let tekster: Vec<&str> = tekster.iter().map(String::as_str).collect();
    let rad = adw::ComboRow::builder().title(navn).subtitle(hjelp).model(&gtk::StringList::new(&tekster)).selected(verdier.iter().position(|v| *v == naa).unwrap_or(0) as u32).build();
    let u = ui.clone();
    rad.connect_selected_notify(move |r| endre(&u, json!({ felt: verdier[r.selected() as usize % verdier.len()] })));
    gruppe.add(&rad);
}

fn bryter(ui: &Rc<Ui>, gruppe: &adw::PreferencesGroup, navn: &str, hjelp: &str, paa: bool, endring: impl Fn(bool) -> Value + 'static) {
    let rad = adw::SwitchRow::builder().title(navn).subtitle(hjelp).active(paa).build();
    let u = ui.clone();
    rad.connect_active_notify(move |r| endre(&u, endring(r.is_active())));
    gruppe.add(&rad);
}

fn tall(ui: &Rc<Ui>, gruppe: &adw::PreferencesGroup, felt: &'static str, navn: &str, hjelp: &str, (minst, mest, steg): (f64, f64, f64), naa: f64) {
    let rad = adw::SpinRow::with_range(minst, mest, steg);
    rad.set_title(navn);
    rad.set_subtitle(hjelp);
    rad.set_digits(if steg < 1.0 { 2 } else { 0 });
    rad.set_value(naa);
    let u = ui.clone();
    rad.connect_value_notify(move |r| endre(&u, json!({ felt: (r.value() * 100.0).round() / 100.0 })));
    gruppe.add(&rad);
}

fn tekstfelt(ui: &Rc<Ui>, gruppe: &adw::PreferencesGroup, felt: &'static str, navn: &str, naa: &str) {
    let rad = adw::EntryRow::builder().title(navn).use_markup(false).text(naa).show_apply_button(true).build();
    let u = ui.clone();
    rad.connect_apply(move |r| endre(&u, json!({ felt: r.text().trim() })));
    gruppe.add(&rad);
}

/// Skjul eller vis én av de tingene som kan skjules.
fn skjul(id: &'static str, vis: bool) -> Value {
    let mut skjult = uts(|u| u.hide.clone());
    skjult.retain(|s| s != id);
    if !vis {
        skjult.push(id.into());
    }
    json!({ "hide": skjult })
}

pub fn aapne(ui: &Rc<Ui>) {
    let naa = uts(Clone::clone);
    let dialog = adw::PreferencesDialog::builder().title(t("oppsett.tittel")).build();
    let side = adw::PreferencesPage::new();

    // Språket: hele vinduet, også denne siden, tegnes på nytt med en gang.
    let g = adw::PreferencesGroup::new();
    let spraak: &'static [&'static str] = &["system", "nb", "en"];
    let navn = [t("oppsett.spraak.system"), Sprak::Nb.navn().to_string(), Sprak::En.navn().to_string()];
    let navn: Vec<&str> = navn.iter().map(String::as_str).collect();
    let rad = adw::ComboRow::builder().title(t("oppsett.spraak")).subtitle(t("oppsett.spraak.hjelp")).model(&gtk::StringList::new(&navn)).selected(spraak.iter().position(|v| *v == naa.language).unwrap_or(0) as u32).build();
    let (u, d) = (ui.clone(), dialog.clone());
    rad.connect_selected_notify(move |r| {
        let valgt = spraak[r.selected() as usize % spraak.len()];
        if uts(|uts| uts.language == valgt) {
            return;
        }
        endre(&u, json!({ "language": valgt }));
        // Siden selv er tegnet på det gamle språket: åpne den på nytt, når GTK er ledig.
        let (u, d) = (u.clone(), d.clone());
        glib::idle_add_local_once(move || {
            d.close();
            aapne(&u);
        });
    });
    g.add(&rad);
    side.add(&g);

    let g = adw::PreferencesGroup::builder().title(t("oppsett.utseende")).build();
    valg(ui, &g, "colours", &t("oppsett.farger"), &t("oppsett.farger.hjelp"), &["ekorn", "computer"], &[t("oppsett.farger.ekorn"), t("oppsett.farger.maskinen")], &naa.colours);
    valg(ui, &g, "theme", &t("oppsett.tema"), "", &["system", "light", "dark"], &[t("oppsett.tema.system"), t("oppsett.tema.lys"), t("oppsett.tema.mork")], &naa.theme);
    tekstfelt(ui, &g, "accent", &t("oppsett.aksent"), &naa.accent);
    side.add(&g);

    let g = adw::PreferencesGroup::builder().title(t("oppsett.tekst")).description(t("oppsett.tekst.hjelp")).build();
    tall(ui, &g, "text", &t("oppsett.storrelse"), &t("oppsett.storrelse.hjelp"), (13.0, 26.0, 1.0), naa.text);
    tall(ui, &g, "line", &t("oppsett.linje"), &t("oppsett.linje.hjelp"), (1.2, 2.0, 0.05), naa.line);
    tall(ui, &g, "scale", &t("oppsett.skala"), &t("oppsett.skala.hjelp"), (1.1, 1.5, 0.05), naa.scale);
    tall(ui, &g, "column", &t("oppsett.kolonne"), &t("oppsett.kolonne.hjelp"), (420.0, 1100.0, 20.0), naa.column);
    tekstfelt(ui, &g, "font", &t("oppsett.skrift"), &naa.font);
    valg(ui, &g, "density", &t("oppsett.tetthet"), &t("oppsett.tetthet.hjelp"), &["compact", "normal", "airy"], &[t("oppsett.tetthet.kompakt"), t("oppsett.tetthet.normal"), t("oppsett.tetthet.luftig")], &naa.density);
    side.add(&g);

    let g = adw::PreferencesGroup::builder().title(t("oppsett.vises")).description(t("oppsett.vises.hjelp")).build();
    bryter(ui, &g, &t("oppsett.vis.taster"), "", naa.keys, |paa| json!({ "keys": paa }));
    bryter(ui, &g, &t("oppsett.vis.tips"), &t("oppsett.vis.tips.hjelp"), naa.tips, |paa| json!({ "tips": paa }));
    bryter(ui, &g, &t("oppsett.vis.frister"), &t("oppsett.vis.frister.hjelp"), naa.sidebar, |paa| json!({ "sidebar": paa }));
    bryter(ui, &g, &t("oppsett.vis.gjennomgang"), &t("oppsett.vis.gjennomgang.hjelp"), !naa.skjult("gjennomgang"), |paa| skjul("gjennomgang", paa));
    bryter(ui, &g, &t("oppsett.vis.kontroller"), &t("oppsett.vis.kontroller.hjelp"), !naa.skjult("kontroller"), |paa| skjul("kontroller", paa));
    bryter(ui, &g, &t("oppsett.vis.mappe"), "", !naa.skjult("mappe"), |paa| skjul("mappe", paa));
    bryter(ui, &g, &t("oppsett.vis.ferdige"), "", naa.done_open, |paa| json!({ "done_open": paa }));
    side.add(&g);

    let g = adw::PreferencesGroup::builder().title(t("oppsett.fil")).description(t("oppsett.fil.hjelp")).build();
    let sti = mappe().join(FIL);
    let rad = adw::ActionRow::builder().title(t("oppsett.fil.rad")).subtitle(sti.display().to_string()).subtitle_selectable(true).build();
    let aapne = gtk::Button::builder().label(t("oppsett.fil.aapne")).valign(gtk::Align::Center).css_classes(["flat"]).build();
    let u = ui.clone();
    aapne.connect_clicked(move |_| {
        // Første gang finnes ikke fila: den lages med det som gjelder nå.
        if !sti.exists() {
            if let Err(e) = uts(|uts| uts.lagre(&mappe())) {
                return u.toast(&tr!("Utseendet kunne ikke skrives: {e}. Ingenting er endret.", e));
            }
        }
        let (u2, sti2) = (u.clone(), sti.clone());
        gtk::FileLauncher::new(Some(&gio::File::for_path(&sti))).launch(Some(&u.win), gio::Cancellable::NONE, move |aapnet| {
            if aapnet.is_err() {
                u2.toast(&sti2.display().to_string());
            }
        });
    });
    rad.add_suffix(&aapne);
    g.add(&rad);
    g.add(&adw::ActionRow::builder().title(t("oppsett.fil.forklaring")).subtitle(t("oppsett.fil.terminal")).subtitle_selectable(true).build());
    side.add(&g);

    dialog.add(&side);
    dialog.present(Some(&ui.win));
}
