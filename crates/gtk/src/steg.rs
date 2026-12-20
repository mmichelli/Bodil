//! Stegene etter at året er ført: bilag, gjennomgang, protokoll, tallgrunnlag og filene
//! til myndighetene. Hvert steg er et kall til kjernen, og svaret vises og føres i loggen.

use std::rc::Rc;

use adw::prelude::*;
use ekorn_core::{gjennomgang, i_dag, kjerne, tr, veiviser};
use gtk::{gio, glib};

use crate::deler::{alle_aar, etikett, framhev, luft, melding, pille, tittel};
use crate::{markdown, t, tf, Skjerm, Ui};

fn tekst_av(k: kjerne::Kontroll) -> Result<String, String> {
    let mut linjer = k.linjer;
    if k.avvik.is_empty() {
        return Ok(linjer.join("\n"));
    }
    linjer.push(tr!("{n} avvik:", n = k.avvik.len()));
    linjer.extend(k.avvik.iter().map(|a| format!("- {a}")));
    Err(linjer.join("\n"))
}

/// Spør om én verdi, med forklaring, og gir den til `ferdig` når brukeren bekrefter.
fn spoer(ui: &Rc<Ui>, tittel: &str, forklaring: &str, ledetekst: &str, knapp: &str, ferdig: impl Fn(String) + 'static) {
    let felt = gtk::Entry::builder().placeholder_text(ledetekst).activates_default(true).build();
    let dialog = adw::AlertDialog::new(Some(tittel), Some(forklaring));
    dialog.set_extra_child(Some(&felt));
    dialog.add_responses(&[("avbryt", &t("felles.avbryt")), ("ok", knapp)]);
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
    let (aar_tekst, neste) = (aar.to_string(), (aar + 1).to_string());
    spoer(ui, &tf("protokoll.tittel", &[("aar", &aar_tekst)]), &tf("protokoll.tekst", &[("aar", &aar_tekst), ("neste", &neste)]), &t("protokoll.felt"), &t("protokoll.knapp"), move |dato| {
        u.meld("protokoll", aar, if dato.is_empty() { Err(tr!("Ingen møtedato er skrevet inn. Protokollen er ikke laget.")) } else { kjerne::skriv_protokoll(&u.rot, aar, &dato).and_then(tekst_av) })
    });
}

pub fn config(ui: &Rc<Ui>, aar: i32) {
    let u = ui.clone();
    let aar_tekst = aar.to_string();
    // Uten aksjer per 31.12 er formuesverdien 0: ingenting å spørre om.
    let poster = match kjerne::aksjeposter_i_aar(&ui.rot, aar) {
        Ok(p) if p.is_empty() => return ui.meld("config", aar, kjerne::skriv_config(&ui.rot, aar, None, None).and_then(tekst_av)),
        Ok(p) => p.join(", "),
        Err(e) => return ui.meld("config", aar, Err(e)),
    };
    spoer(ui, &tf("tallgrunnlag.tittel", &[("aar", &aar_tekst)]), &tf("tallgrunnlag.tekst", &[("aar", &aar_tekst), ("poster", &poster)]), &t("tallgrunnlag.felt"), &t("tallgrunnlag.knapp"), move |verdi| {
        let r = match ekorn_core::regnskap::til_ore(&verdi).filter(|v| *v >= 0) {
            None => Err(tr!("«{verdi}» er ikke et beløp. Skriv formuesverdien i kroner, for eksempel 50000. Ingenting er laget.", verdi)),
            Some(ore) => kjerne::skriv_config(&u.rot, aar, Some(ore), None).and_then(tekst_av),
        };
        u.meld("config", aar, r);
    });
}

pub fn innsending(ui: &Rc<Ui>, aar: i32) {
    ui.meld("innsending", aar, kjerne::skriv_innsending(&ui.rot, aar, None, None, &i_dag().to_string()).and_then(tekst_av));
}

/// Gjennomgangen som en egen skjerm: det en regnskapsfører trenger for å se over året.
/// Bare lesing. Den skrives til en fil først når brukeren ber om det.
pub fn tegn_gjennomgang(ui: &Rc<Ui>) {
    let (aar, side) = (ui.aar.get(), &ui.gjennomgang);
    side.toem();
    let bygget = gjennomgang::bygg(&ui.rot, aar, &i_dag().to_string());
    // Dokumentets egen overskrift er sidens tittel.
    let (egen_tittel, resten) = match &bygget {
        Ok(g) => g.tekst.strip_prefix("# ").and_then(|t| t.split_once('\n')).map_or((None, g.tekst.as_str()), |(tittel, resten)| (Some(tittel), resten.trim_start())),
        Err(_) => (None, ""),
    };
    side.legg(&tittel(&egen_tittel.map_or_else(|| tf("gjennomgang.tittel", &[("aar", &aar.to_string())]), crate::deler::uten_fnr)));
    side.legg(&etikett(&t("gjennomgang.undertittel"), &["dim-label"]));
    if let Some((tekst, feil)) = &*ui.kvittering.borrow() {
        side.legg(&melding(tekst, *feil));
    }
    match &bygget {
        Err(e) => {
            side.legg(&melding(e, true));
            side.knapper(&[alle_aar()]);
        }
        Ok(g) => {
            // Funnene står øverst, og kan ikke skjules.
            if !g.funn.is_empty() {
                side.legg(&melding(&format!("{}\n{}", tr!("{n} funn:", n = g.funn.len()), g.funn.iter().map(|f| format!("- {f}")).collect::<Vec<_>>().join("\n")), true));
            }
            side.legg(&markdown::vis(resten));
            let lagre = framhev(pille(&t("gjennomgang.lagre"), &t("gjennomgang.lagre.hjelp")));
            let u = ui.clone();
            lagre.connect_clicked(move |_| gjennomgang_til_fil(&u, aar));
            side.knapper(&[alle_aar(), ui.kopier_knapp(&g.tekst, &t("gjennomgang.kopier.hjelp")), lagre]);
        }
    }
}

/// Skriver gjennomgangen til en fil brukeren velger, så den kan sendes til regnskapsfører.
fn gjennomgang_til_fil(ui: &Rc<Ui>, aar: i32) {
    let dialog = gtk::FileDialog::builder().title(t("gjennomgang.lagre.dialog")).modal(true).initial_name(format!("gjennomgang-{aar}.md")).build();
    let u = ui.clone();
    dialog.save(Some(&ui.win), gio::Cancellable::NONE, move |valgt| {
        let Some(sti) = valgt.ok().and_then(|f| f.path()) else { return };
        let r = kjerne::skriv_gjennomgang(&u.rot, aar, &sti, &i_dag().to_string()).and_then(|g| {
            let hode = tr!("Gjennomgangen er skrevet til {sti}. Den inneholder ikke fødselsnummer.", sti = sti.display());
            if g.funn.is_empty() {
                Ok(hode)
            } else {
                Err(format!("{hode}\n{}\n{}", tr!("{n} funn:", n = g.funn.len()), g.funn.iter().map(|f| format!("- {f}")).collect::<Vec<_>>().join("\n")))
            }
        });
        // Det som skjedde står både her og på årskortet.
        *u.kvittering.borrow_mut() = Some(match &r {
            Ok(t) => (t.clone(), false),
            Err(t) => (t.clone(), true),
        });
        u.gjennomgang.til_toppen();
        u.meld("gjennomgang", aar, r);
    });
}

/// Bilagene som en egen skjerm: hva året trenger, hva som er lagt ved, og en knapp per bilag.
pub fn tegn_bilag(ui: &Rc<Ui>) {
    let (aar, side) = (ui.aar.get(), &ui.bilag);
    let aar_tekst = aar.to_string();
    side.toem();
    side.legg(&tittel(&tf("bilag.tittel", &[("aar", &aar_tekst)])));
    side.legg(&etikett(&t("bilag.undertittel"), &["dim-label"]));
    // Loven og hva Ekorn gjør med fila er bakgrunn: det som mangler, er det siden handler om.
    side.legg(&etikett(&format!("{} {}", t("bilag.lov"), tf("bilag.kopieres", &[("aar", &aar_tekst)])), &["caption", "dim-label"]));
    if let Some((tekst, feil)) = &*ui.kvittering.borrow() {
        side.legg(&melding(tekst, *feil));
    }
    let veiviser = pille(&t("bilag.veiviser"), &t("kort.veiviser.hjelp"));
    let u = ui.clone();
    veiviser.connect_clicked(move |_| u.vis(Skjerm::Veiviser, aar));
    let finn = pille(&tr!("Finn bilag i en mappe …"), &tr!("Ekorn leser PDF-ene og de elektroniske fakturaene (EHF) i mappa, og foreslår hvilket bilag hver hører til. Ingenting legges ved før du velger."));
    let u = ui.clone();
    finn.connect_clicked(move |_| finn_bilag(&u, aar));
    side.knapper(&[alle_aar(), veiviser, finn]);
    let rader = match kjerne::bilag(&ui.rot, aar) {
        Ok(r) => r,
        Err(e) => return side.legg(&melding(&e, true)),
    };
    if rader.is_empty() {
        side.legg(&etikett(&t("bilag.ingen"), &["dim-label"]));
    }
    // Det som mangler står alltid, med kjernens egne ord.
    let mangler = rader.iter().filter(|r| r.krav.paakrevd && r.filer.is_empty()).count();
    if !rader.is_empty() {
        let status = etikett(&if mangler == 0 { t("bilag.alle") } else { format!("{}.", kjerne::bilag_mangler(mangler)) }, &["heading", if mangler == 0 { "success" } else { "warning" }]);
        status.set_margin_top(luft(8));
        side.legg(&status);
    }
    for r in rader {
        let kort = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(4).css_classes(["card", "valg"]).build();
        let hode = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let navn = etikett(&format!("{}  {}", if !r.filer.is_empty() { "✓" } else { "○" }, veiviser::vis_gjelder(&r.krav.gjelder)), &["navn"]);
        navn.set_hexpand(true);
        hode.append(&navn);
        let paakrevd_mangler = r.krav.paakrevd && r.filer.is_empty();
        hode.append(&gtk::Label::builder().label(if r.krav.paakrevd { t("bilag.paakrevd") } else { t("bilag.anbefalt") }).valign(gtk::Align::Start).css_classes(["caption", if paakrevd_mangler { "warning" } else { "dim-label" }]).build());
        kort.append(&hode);
        kort.append(&etikett(&r.krav.dokument, &[]));
        kort.append(&etikett(&r.krav.hvorfor, &["caption", "dim-label"]));
        for f in &r.filer {
            kort.append(&etikett(&tf("bilag.lagt_ved", &[("fil", &format!("{aar}/bilag/{f}"))]), &["caption", "ferdig"]));
        }
        if let Some(f) = &r.feil {
            kort.append(&etikett(f, &["caption", "error"]));
        }
        let knapp = gtk::Button::builder().label(if r.filer.is_empty() { t("bilag.legg_ved") } else { t("bilag.legg_ved_til") }).halign(gtk::Align::Start).margin_top(6).css_classes(["pill"]).build();
        // Hvert kort har sin knapp, og ingen av dem er viktigere enn de andre: ingen er framhevet.
        let (u, nr) = (ui.clone(), r.nr.to_string());
        knapp.connect_clicked(move |_| {
            let dialog = gtk::FileDialog::builder().title(t("bilag.velg")).modal(true).build();
            let (u, nr) = (u.clone(), nr.clone());
            dialog.open(Some(&u.win.clone()), gio::Cancellable::NONE, move |valgt| {
                let Some(sti) = valgt.ok().and_then(|f| f.path()) else { return };
                let r = kjerne::legg_ved_bilag(&u.rot, aar, &nr, &sti).and_then(tekst_av);
                let _ = ekorn_core::logg::foer_svar(&u.rot, "bilag", Some(aar), &r);
                *u.kvittering.borrow_mut() = Some(match r {
                    Ok(t) => (t, false),
                    Err(t) => (t, true),
                });
                // Tegnes på nytt når GTK er ledig, så knappen ikke fjernes midt i et trykk.
                let u2 = u.clone();
                glib::idle_add_local_once(move || {
                    u2.bilag.til_toppen();
                    u2.tegn();
                });
            });
        });
        kort.append(&knapp);
        side.legg(&kort);
    }
}

/// Velg en mappe, og se hvilke filer i den som passer til bilag som mangler. Leser i en egen
/// tråd. Hvert forslag har en knapp som legger fila ved; ingenting legges ved av seg selv.
fn finn_bilag(ui: &Rc<Ui>, aar: i32) {
    let dialog = gtk::FileDialog::builder().title(tr!("Velg mappa med bilagene")).modal(true).build();
    if let Some(ned) = glib::user_special_dir(glib::UserDirectory::Downloads).filter(|d| d.is_dir()) {
        dialog.set_initial_folder(Some(&gio::File::for_path(ned)));
    }
    let u = ui.clone();
    dialog.select_folder(Some(&ui.win), gio::Cancellable::NONE, move |valgt| {
        if let Some(mappe) = valgt.ok().and_then(|f| f.path()) {
            les_bilagsmappe(&u, aar, mappe);
        }
    });
}

/// Leser mappa i en egen tråd og viser det som passer. Også for skjermbilder
/// (`EKORN_SKJERM=finn-bilag:<år>` med `EKORN_BILAGSMAPPE`).
pub(crate) fn les_bilagsmappe(ui: &Rc<Ui>, aar: i32, mappe: std::path::PathBuf) {
    let (rot, u) = (ui.rot.clone(), ui.clone());
    glib::spawn_future_local(async move {
        let r = gio::spawn_blocking(move || kjerne::foreslaa_bilag(&rot, aar, &mappe)).await.unwrap_or_else(|_| Err(tr!("Lesingen av mappa stoppet uventet. Ingenting er lagt ved. Prøv igjen.")));
        match r {
            Ok(funn) => vis_funn(&u, aar, funn),
            Err(e) => {
                *u.kvittering.borrow_mut() = Some((e, true));
                u.tegn();
            }
        }
    });
}

fn vis_funn(ui: &Rc<Ui>, aar: i32, funn: Vec<kjerne::Bilagsfunn>) {
    use ekorn_core::bilagsforslag::Styrke;
    let innhold = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(12).margin_top(12).margin_bottom(24).margin_start(24).margin_end(24).build();
    let med_forslag = funn.iter().filter(|f| !f.forslag.is_empty()).count();
    let innledning = match (med_forslag, funn.len()) {
        (1, 1) => tr!("Fila kan høre til et bilag som mangler. Se over, og legg den ved hvis det stemmer."),
        (0, _) => tr!("Ingen av filene passer til et bilag som mangler. Merknaden under hver fil sier hvorfor."),
        (n, alle) => tr!("{n} av {alle} filer kan høre til et bilag som mangler. Se over, og legg ved det som stemmer.", n, alle),
    };
    innhold.append(&etikett(&innledning, &[]));
    let rull = gtk::ScrolledWindow::builder().child(&innhold).hscrollbar_policy(gtk::PolicyType::Never).vexpand(true).build();
    let visning = adw::ToolbarView::new();
    visning.add_top_bar(&adw::HeaderBar::new());
    visning.set_content(Some(&rull));
    let dialog = adw::Dialog::builder().title(tr!("Bilag i mappa")).content_width(640).content_height((220 + 150 * funn.len() as i32).min(640)).child(&visning).build();
    for f in funn {
        let kort = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(4).css_classes(["card", "valg"]).build();
        let navn = f.fil.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        kort.append(&etikett(&navn, &["navn"]));
        if let Some(m) = &f.merknad {
            kort.append(&etikett(m, &["caption", "dim-label"]));
        }
        for forslag in &f.forslag {
            let (tekst, framhevet) = match forslag.styrke {
                Styrke::Sikkert => (tr!("Legg ved bilag {nr}: {gjelder}", nr = forslag.nr, gjelder = veiviser::vis_gjelder(&forslag.gjelder)), true),
                Styrke::Mulig => (tr!("Kan passe til bilag {nr}: {gjelder}", nr = forslag.nr, gjelder = veiviser::vis_gjelder(&forslag.gjelder)), false),
                Styrke::DatoPasserIkke => (tr!("Samme beløp som bilag {nr}, men datoen passer ikke: {gjelder}", nr = forslag.nr, gjelder = veiviser::vis_gjelder(&forslag.gjelder)), false),
            };
            let knapp = gtk::Button::builder().label(&tekst).halign(gtk::Align::Start).css_classes(["pill"]).build();
            if let Some(l) = knapp.child().and_downcast::<gtk::Label>() {
                l.set_wrap(true);
                l.set_xalign(0.0);
            }
            if framhevet {
                knapp.add_css_class("suggested-action");
            }
            let (u, nr, sti, d, k) = (ui.clone(), forslag.nr.to_string(), f.fil.clone(), dialog.clone(), kort.clone());
            knapp.connect_clicked(move |_| {
                let r = kjerne::legg_ved_bilag(&u.rot, aar, &nr, &sti).and_then(tekst_av);
                let _ = ekorn_core::logg::foer_svar(&u.rot, "bilag", Some(aar), &r);
                let ok = r.is_ok();
                *u.kvittering.borrow_mut() = Some(match r {
                    Ok(t) => (t, false),
                    Err(t) => (t, true),
                });
                if ok {
                    // Fila er lagt ved: kortet går bort, og resten står.
                    k.set_sensitive(false);
                    k.set_opacity(0.5);
                }
                let (u2, d2) = (u.clone(), d.clone());
                glib::idle_add_local_once(move || {
                    u2.tegn();
                    if !ok {
                        d2.close();
                    }
                });
            });
            kort.append(&knapp);
        }
        innhold.append(&kort);
    }
    dialog.present(Some(&ui.win));
}
