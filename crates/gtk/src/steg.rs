//! Stegene etter at året er ført: bilag, gjennomgang, protokoll, tallgrunnlag og filene
//! til myndighetene. Hvert steg er et kall til kjernen, og svaret vises på årskortet.

use std::rc::Rc;

use adw::prelude::*;
use bodil_core::{gjennomgang, i_dag, kjerne};
use gtk::{gio, glib};

use crate::{etikett, melding, toem, Ui};

fn tekst_av(k: kjerne::Kontroll) -> Result<String, String> {
    let mut linjer = k.linjer;
    if k.avvik.is_empty() {
        return Ok(linjer.join("\n"));
    }
    linjer.push(format!("{} avvik:", k.avvik.len()));
    linjer.extend(k.avvik.iter().map(|a| format!("- {a}")));
    Err(linjer.join("\n"))
}

/// Spør om én verdi, med forklaring, og gir den til `ferdig` når brukeren bekrefter.
fn spoer(ui: &Rc<Ui>, tittel: &str, forklaring: &str, ledetekst: &str, knapp: &str, ferdig: impl Fn(String) + 'static) {
    let felt = gtk::Entry::builder().placeholder_text(ledetekst).activates_default(true).build();
    let dialog = adw::AlertDialog::new(Some(tittel), Some(forklaring));
    dialog.set_extra_child(Some(&felt));
    dialog.add_responses(&[("avbryt", "Avbryt"), ("ok", knapp)]);
    dialog.set_response_appearance("ok", adw::ResponseAppearance::Suggested);
    dialog.set_default_response(Some("ok"));
    dialog.set_close_response("avbryt");
    dialog.connect_response(None, move |_, svar| {
        if svar == "ok" {
            ferdig(felt.text().trim().to_string());
        }
    });
    dialog.present(Some(&ui.win));
}

pub fn protokoll(ui: &Rc<Ui>, aar: i32) {
    let u = ui.clone();
    spoer(
        ui,
        &format!("Protokoll for {aar}"),
        &format!("Protokollen godkjenner årsregnskapet for {aar} og vedtar hva som skjer med resultatet. Den bygger på det kontrollerte regnskapet. Det eneste Bodil ikke vet, er når generalforsamlingen ble holdt. Fristen er 30.06.{}.", aar + 1),
        "Møtedato (DD.MM.ÅÅÅÅ)",
        "Lag protokollen",
        move |dato| u.meld("protokoll", aar, if dato.is_empty() { Err("Ingen dato oppgitt. Protokollen er ikke skrevet.".into()) } else { kjerne::skriv_protokoll(&u.rot, aar, &dato).and_then(tekst_av) }),
    );
}

pub fn config(ui: &Rc<Ui>, aar: i32) {
    let u = ui.clone();
    spoer(
        ui,
        &format!("Tallgrunnlag for {aar}"),
        &format!("Tallene til innsendingen hentes fra det kontrollerte regnskapet. Ett tall står ikke der: formuesverdien av aksjene selskapet eier per 31.12.{aar}. Den står i aksjeoppgaven (RF-1088) fra hvert selskap det eier aksjer i. Eier selskapet ingen aksjer, er den 0. Er du usikker, spør regnskapsfører: ikke gjett."),
        "Formuesverdi i kroner",
        "Lag tallgrunnlaget",
        move |verdi| {
            let r = match bodil_core::regnskap::til_ore(&verdi).filter(|v| *v >= 0) {
                None => Err(format!("«{verdi}» er ikke et beløp. Skriv formuesverdien i kroner, for eksempel 50000. config.yaml er ikke skrevet.")),
                Some(ore) => kjerne::skriv_config(&u.rot, aar, Some(ore), None).and_then(tekst_av),
            };
            u.meld("config", aar, r);
        },
    );
}

pub fn innsending(ui: &Rc<Ui>, aar: i32) {
    ui.meld("innsending", aar, kjerne::skriv_innsending(&ui.rot, aar, None, None, &i_dag().to_string()).and_then(tekst_av));
}

/// Skriver gjennomgangen til en fil brukeren velger, så den kan sendes til regnskapsfører.
pub fn gjennomgang_til_fil(ui: &Rc<Ui>, aar: i32) {
    let dialog = gtk::FileDialog::builder().title("Lagre gjennomgangen").modal(true).initial_name(format!("gjennomgang-{aar}.md")).build();
    let u = ui.clone();
    dialog.save(Some(&ui.win), gio::Cancellable::NONE, move |valgt| {
        let Some(sti) = valgt.ok().and_then(|f| f.path()) else { return };
        let r = gjennomgang::bygg(&u.rot, aar, &i_dag().to_string()).and_then(|g| {
            std::fs::write(&sti, &g.tekst).map_err(|e| format!("{}: {e}", sti.display()))?;
            let hode = format!("Gjennomgangen er skrevet til {}. Den inneholder ikke fødselsnummer.", sti.display());
            if g.funn.is_empty() {
                Ok(hode)
            } else {
                Err(format!("{hode}\n{} funn:\n{}", g.funn.len(), g.funn.iter().map(|f| format!("- {f}")).collect::<Vec<_>>().join("\n")))
            }
        });
        u.meld("gjennomgang", aar, r);
    });
}

/// Bilagene i et eget vindu: hva året trenger, hva som er lagt ved, og en knapp per bilag.
pub fn bilag(ui: &Rc<Ui>, aar: i32) {
    let innhold = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(10).margin_top(16).margin_bottom(24).margin_start(24).margin_end(24).build();
    let rull = gtk::ScrolledWindow::builder().vexpand(true).hscrollbar_policy(gtk::PolicyType::Never).child(&adw::Clamp::builder().maximum_size(720).child(&innhold).build()).build();
    let visning = adw::ToolbarView::new();
    visning.add_top_bar(&adw::HeaderBar::builder().title_widget(&adw::WindowTitle::new(&format!("Bilag for {aar}"), "Dokumentasjonen bak regnskapet")).build());
    visning.set_content(Some(&rull));
    let win = adw::Window::builder().transient_for(&ui.win).modal(true).title(format!("Bilag for {aar}")).default_width(800).default_height(700).content(&visning).build();
    tegn_bilag(ui, aar, &win, &innhold, None);
    win.present();
}

fn tegn_bilag(ui: &Rc<Ui>, aar: i32, win: &adw::Window, innhold: &gtk::Box, kvittering: Option<(String, bool)>) {
    toem(innhold);
    innhold.append(&etikett(
        "Det som er bokført skal kunne dokumenteres (bokføringsloven § 10), og bilagene skal oppbevares i 5 år etter regnskapsårets slutt (§ 13). Bankgebyrer og bankrenter er dokumentert av bankens utskrifter, og trenger ikke eget bilag.",
        &[],
    ));
    innhold.append(&etikett(&format!("Bodil kopierer fila til {aar}/bilag/. Den mappa ligger ikke i git, men blir med i låsen og i den sikrede kopien. Originalen røres ikke."), &["caption", "dim-label"]));
    if let Some((tekst, feil)) = &kvittering {
        innhold.append(&melding(tekst, *feil));
    }
    let rader = match kjerne::bilag(&ui.rot, aar) {
        Ok(r) => r,
        Err(e) => return innhold.append(&melding(&e, true)),
    };
    if rader.is_empty() {
        innhold.append(&etikett("Ingen bilag å vise: året er ikke ført med veiviseren ennå.", &["dim-label"]));
    }
    let mangler = rader.iter().filter(|r| r.krav.paakrevd && r.filer.is_empty()).count();
    if !rader.is_empty() {
        innhold.append(&etikett(&if mangler == 0 { "Alle påkrevde bilag er lagt ved.".to_string() } else { format!("{}.", kjerne::bilag_mangler(mangler)) }, &["heading", if mangler == 0 { "success" } else { "warning" }]));
    }
    for r in rader {
        let kort = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(4).css_classes(["card", "valg"]).build();
        let hode = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let tittel = etikett(&format!("{}  {}", if !r.filer.is_empty() { "●" } else { "○" }, r.krav.gjelder), &["heading"]);
        tittel.set_hexpand(true);
        hode.append(&tittel);
        hode.append(&gtk::Label::builder().label(if r.krav.paakrevd { "Påkrevd" } else { "Anbefalt" }).valign(gtk::Align::Start).css_classes(["caption", if r.krav.paakrevd && r.filer.is_empty() { "warning" } else { "dim-label" }]).build());
        kort.append(&hode);
        kort.append(&etikett(&r.krav.dokument, &[]));
        kort.append(&etikett(&r.krav.hvorfor, &["caption", "dim-label"]));
        for f in &r.filer {
            kort.append(&etikett(&format!("Lagt ved: {aar}/bilag/{f}"), &["caption", "ferdig"]));
        }
        if let Some(f) = &r.feil {
            kort.append(&etikett(f, &["caption", "error"]));
        }
        let knapp = gtk::Button::builder().label(if r.filer.is_empty() { "Legg ved …" } else { "Legg ved en fil til …" }).halign(gtk::Align::Start).margin_top(4).build();
        let (u, w, i, nr) = (ui.clone(), win.clone(), innhold.clone(), r.nr.to_string());
        knapp.connect_clicked(move |_| {
            let dialog = gtk::FileDialog::builder().title("Velg bilaget").modal(true).build();
            let (u, w2, i, nr) = (u.clone(), w.clone(), i.clone(), nr.clone());
            dialog.open(Some(&w), gio::Cancellable::NONE, move |valgt| {
                let Some(sti) = valgt.ok().and_then(|f| f.path()) else { return };
                let r = kjerne::legg_ved_bilag(&u.rot, aar, &nr, &sti).and_then(tekst_av);
                let _ = bodil_core::logg::foer_svar(&u.rot, "bilag", Some(aar), &r);
                let kvittering = match r {
                    Ok(t) => (t, false),
                    Err(t) => (t, true),
                };
                // Tegnes på nytt når GTK er ledig, så knappen ikke fjernes midt i et trykk.
                let (u2, w3, i2) = (u.clone(), w2.clone(), i.clone());
                glib::idle_add_local_once(move || {
                    tegn_bilag(&u2, aar, &w3, &i2, Some(kvittering));
                    u2.tegn();
                });
            });
        });
        kort.append(&knapp);
        innhold.append(&kort);
    }
}
