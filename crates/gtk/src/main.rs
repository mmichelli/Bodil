//! Bodil-appen for Linux: GTK 4 og libadwaita. Et tynt skall, all logikk bor i
//! `bodil-core`. Ingenting sendes ut av maskinen.
//!
//! Start i mappa der regnskapet ligger, eller sett `BODIL_MAPPE`.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;

use adw::prelude::*;
use bodil_core::{i_dag, kjerne, laas, logg, sikre};
use gtk::{gio, glib};

mod steg;
mod veiviser;

struct Ui {
    rot: PathBuf,
    win: adw::ApplicationWindow,
    tittel: adw::WindowTitle,
    aarboks: gtk::Box,
    fristboks: gtk::Box,
    /// Siste melding per år: (tekst, er det en feil).
    meldinger: RefCell<HashMap<i32, (String, bool)>>,
    laasmelding: RefCell<Option<(String, bool)>>,
    sikremappe: RefCell<Option<PathBuf>>,
}

fn etikett(tekst: &str, klasser: &[&str]) -> gtk::Label {
    gtk::Label::builder().label(tekst).xalign(0.0).wrap(true).wrap_mode(gtk::pango::WrapMode::WordChar).css_classes(klasser.to_vec()).build()
}

fn overskrift(tekst: &str) -> gtk::Label {
    etikett(&tekst.to_uppercase(), &["caption-heading", "dim-label"])
}

fn melding(tekst: &str, feil: bool) -> gtk::Label {
    let l = etikett(tekst, &["monospace", "caption", "melding", if feil { "error" } else { "success" }]);
    l.set_selectable(true);
    l
}

fn toem(boks: &gtk::Box) {
    while let Some(barn) = boks.first_child() {
        boks.remove(&barn);
    }
}

impl Ui {
    /// Tegner alt på nytt fra det som ligger på disk. Utsatt til GTK er ledig, så
    /// en knapp aldri fjernes mens den selv behandler et trykk.
    fn oppdater(self: &Rc<Self>) {
        let ui = self.clone();
        glib::idle_add_local_once(move || ui.tegn());
    }

    /// Viser svaret på årskortet og fører det i loggen.
    fn meld(self: &Rc<Self>, hva: &str, aar: i32, resultat: Result<String, String>) {
        let mut resultat = resultat;
        if let Err(e) = logg::foer_svar(&self.rot, hva, Some(aar), &resultat) {
            resultat = resultat.map(|t| format!("{t}\nMerk: {e}")).map_err(|t| format!("{t}\nMerk: {e}"));
        }
        let (tekst, feil) = match resultat {
            Ok(t) => (t, false),
            Err(t) => (t, true),
        };
        self.meldinger.borrow_mut().insert(aar, (tekst, feil));
        self.oppdater();
    }

    fn tegn(self: &Rc<Self>) {
        let rot = &self.rot;
        self.tittel.set_title(kjerne::selskapsnavn(rot).as_deref().unwrap_or("Bodil"));
        toem(&self.aarboks);
        toem(&self.fristboks);

        let (funn, _) = laas::kontroller(rot, false);
        if !funn.is_empty() {
            let boks = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(4).css_classes(["card", "kort"]).build();
            boks.append(&etikett("Et låst år er endret", &["heading", "error"]));
            for f in &funn {
                boks.append(&etikett(&format!("•  {f}"), &[]));
            }
            self.aarboks.append(&boks);
        }
        if !rot.join("selskap.yaml").exists() {
            self.aarboks.append(&etikett("Start her: knappen under lager selskap.yaml, en mal med forklaring til hvert felt. Åpne den i et tekstprogram og fyll inn selskapet ditt.", &["warning"]));
            let k = gtk::Button::builder().label("Lag selskap.yaml").halign(gtk::Align::Start).css_classes(["suggested-action"]).build();
            let ui = self.clone();
            k.connect_clicked(move |_| {
                let r = kjerne::start(&ui.rot).map(|k| k.linjer.join("\n"));
                let _ = logg::foer_svar(&ui.rot, "start", None, &r);
                *ui.laasmelding.borrow_mut() = Some(match r {
                    Ok(t) => (t, false),
                    Err(t) => (t, true),
                });
                ui.oppdater();
            });
            self.aarboks.append(&k);
        }
        self.aarboks.append(&overskrift("Regnskapsår"));
        let aar: Vec<kjerne::Aar> = laas::aarsmapper(rot).into_iter().rev().map(|a| kjerne::status(rot, a)).collect();
        if aar.is_empty() {
            self.aarboks.append(&etikett("Ingen regnskapsår ennå. Lag en mappe med årstallet og legg bankeksporten der.", &["dim-label"]));
        }
        for a in &aar {
            self.aarboks.append(&self.aarkort(a));
        }

        self.fristboks.append(&overskrift("Frister"));
        for f in kjerne::frister(i_dag()) {
            let rad = gtk::Box::new(gtk::Orientation::Horizontal, 12);
            let dager = gtk::Label::builder().label(f.dager.to_string()).width_chars(3).xalign(1.0).valign(gtk::Align::Start).css_classes(["title-2", "numeric"]).build();
            if f.dager <= 21 {
                dager.add_css_class("warning");
            }
            dager.set_tooltip_text(Some(&format!("{} dager igjen", f.dager)));
            let tekst = gtk::Box::new(gtk::Orientation::Vertical, 2);
            tekst.append(&etikett(f.navn, &["heading"]));
            tekst.append(&etikett(&format!("{} · for {} · om {} dager", f.dato.format("%d.%m.%Y"), f.for_aar, f.dager), &["caption", "dim-label"]));
            rad.append(&dager);
            rad.append(&tekst);
            self.fristboks.append(&rad);
        }
        self.fristboks.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
        self.fristboks.append(&overskrift("Låste år"));
        let sjekk = gtk::Button::builder().label("Kontroller låste år").halign(gtk::Align::Start).build();
        let ui = self.clone();
        sjekk.connect_clicked(move |_| {
            let (funn, merknader) = laas::kontroller(&ui.rot, false);
            let mut linjer: Vec<String> = merknader.iter().map(|m| format!("Merk: {m}")).collect();
            let feil = !funn.is_empty();
            if feil {
                linjer.extend(funn.iter().map(|f| format!("- {f}")));
            } else {
                linjer.push("OK: låste år er uendret.".into());
            }
            *ui.laasmelding.borrow_mut() = Some((linjer.join("\n"), feil));
            ui.oppdater();
        });
        self.fristboks.append(&sjekk);
        if let Some((tekst, feil)) = &*self.laasmelding.borrow() {
            self.fristboks.append(&melding(tekst, *feil));
        }
    }

    fn aarkort(self: &Rc<Self>, a: &kjerne::Aar) -> gtk::Box {
        let aar = a.aar;
        let kort = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(10).css_classes(["card", "kort"]).build();

        let hode = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        hode.append(&gtk::Label::builder().label(aar.to_string()).xalign(0.0).hexpand(true).css_classes(["title-1", "numeric"]).build());
        let (tekst, klasse) = match (a.laast, a.sikret) {
            (true, true) => ("Låst og sikret", "success"),
            (true, false) => ("Låst", "success"),
            _ => ("Åpent", "dim-label"),
        };
        hode.append(&gtk::Label::builder().label(tekst).css_classes(["caption", klasse]).build());
        kort.append(&hode);

        let steg = gtk::FlowBox::builder().selection_mode(gtk::SelectionMode::None).column_spacing(14).row_spacing(2).max_children_per_line(8).homogeneous(false).build();
        for s in &a.steg {
            let l = gtk::Label::new(Some(&format!("{} {}", if s.ferdig { "●" } else { "○" }, s.navn)));
            l.add_css_class(if s.ferdig { "ferdig" } else { "dim-label" });
            l.set_tooltip_text(Some(if s.ferdig { "Gjort" } else { "Ikke gjort" }));
            let barn = gtk::FlowBoxChild::builder().child(&l).focusable(false).build();
            steg.append(&barn);
        }
        kort.append(&steg);

        kort.append(&overskrift(if a.neste.is_some() { "Neste steg" } else { "Status" }));
        kort.append(&etikett(&a.neste.as_deref().map(uten_kommandoer).unwrap_or_else(|| "Ferdig. Året er låst og sikret.".into()), &[]));
        if a.foert && !a.laast {
            let mangler = kjerne::bilag(&self.rot, aar).unwrap_or_default().iter().filter(|r| r.krav.paakrevd && r.filer.is_empty()).count();
            if mangler > 0 {
                kort.append(&etikett(&format!("{}.", kjerne::bilag_mangler(mangler)), &["caption", "warning"]));
            }
        }
        // Knappen for neste steg er den som er framhevet.
        let neste_knapp = match a.steg.iter().position(|s| !s.ferdig) {
            _ if a.laast => "",
            Some(0..=2) => "veiviser",
            Some(3) => "Protokoll",
            Some(4) if self.rot.join(aar.to_string()).join("config.yaml").exists() => "Filer til myndighetene",
            Some(4) => "Tallgrunnlag",
            _ => "Lås året",
        };

        let knapper = gtk::FlowBox::builder().selection_mode(gtk::SelectionMode::None).column_spacing(8).row_spacing(8).max_children_per_line(6).homogeneous(false).build();
        if !a.laast {
            // Veiviseren er hovedveien inn til et åpent år, enten det er ført eller ikke.
            let k = gtk::Button::builder().label(if a.foert { "Åpne veiviseren" } else { "Før året" }).build();
            if neste_knapp == "veiviser" {
                k.add_css_class("suggested-action");
            }
            let ui = self.clone();
            k.connect_clicked(move |_| {
                let ui2 = ui.clone();
                veiviser::aapne(&ui.win, ui.rot.clone(), aar, move || ui2.tegn());
            });
            knapper.insert(&k, -1);
        }
        if a.foert && !a.laast {
            type Steg = fn(&Rc<Ui>, i32);
            let videre: [(&str, &str, Steg); 5] = [
                ("Bilag", "Se hva året trenger av dokumentasjon, og legg det ved", steg::bilag),
                ("Gjennomgang", "Lag en samlet gjennomgang av året til regnskapsfører", steg::gjennomgang_til_fil),
                ("Protokoll", "Lag protokollen for generalforsamlingen", steg::protokoll),
                ("Tallgrunnlag", "Lag config.yaml med tallene til innsendingen", steg::config),
                ("Filer til myndighetene", "Lag filene som sendes inn", steg::innsending),
            ];
            for (navn, hjelp, handling) in videre {
                let k = gtk::Button::builder().label(navn).tooltip_text(hjelp).build();
                if navn == neste_knapp {
                    k.add_css_class("suggested-action");
                }
                let ui = self.clone();
                k.connect_clicked(move |_| handling(&ui, aar));
                knapper.insert(&k, -1);
            }
            let k = gtk::Button::with_label("Kontroller regnskapet");
            let ui = self.clone();
            k.connect_clicked(move |_| ui.meld("sjekk", aar, kontroller_regnskap(&ui.rot, aar)));
            knapper.insert(&k, -1);
            let k = gtk::Button::with_label("Lås året");
            if neste_knapp == "Lås året" {
                k.add_css_class("suggested-action");
            }
            let ui = self.clone();
            k.connect_clicked(move |_| ui.spor_om_laas(aar));
            knapper.insert(&k, -1);
        }
        if a.laast && !a.sikret {
            if !sikre::nokkelsti().exists() {
                let k = gtk::Button::with_label("Lag nøkkel");
                let ui = self.clone();
                k.connect_clicked(move |_| {
                    let r = sikre::ny_nokkel(&ui.rot, &i_dag().to_string()).map(|(sti, offentlig)| {
                        format!("Nøkkel laget: {}\nOffentlig del: {offentlig}\n\nVIKTIG: Mister du nøkkelfila, kan ingen sikrede år leses igjen.\nSkriv den ut, og lagre den i en passordbehandler.\nLegg den aldri i git eller sammen med kopiene.", sti.display())
                    });
                    ui.meld("ny-nokkel", aar, r);
                });
                knapper.insert(&k, -1);
            } else {
                let velg = gtk::Button::with_label("Velg mappe …");
                let ui = self.clone();
                velg.connect_clicked(move |_| {
                    let dialog = gtk::FileDialog::builder().title("Mappe for sikkerhetskopier").modal(true).build();
                    let ui2 = ui.clone();
                    dialog.select_folder(Some(&ui.win), gio::Cancellable::NONE, move |valgt| {
                        if let Some(sti) = valgt.ok().and_then(|f| f.path()) {
                            *ui2.sikremappe.borrow_mut() = Some(sti);
                            ui2.oppdater();
                        }
                    });
                });
                knapper.insert(&velg, -1);
                let mappe = self.sikremappe.borrow().clone();
                let sikre_knapp = gtk::Button::builder().label("Sikre kryptert kopi").css_classes(["suggested-action"]).sensitive(mappe.is_some()).build();
                if let Some(m) = mappe {
                    sikre_knapp.set_tooltip_text(Some(&format!("Legges i {}", m.display())));
                    let ui = self.clone();
                    sikre_knapp.connect_clicked(move |_| ui.meld("sikre", aar, sikre::sikre(&ui.rot, aar, &m, &i_dag().to_string())));
                }
                knapper.insert(&sikre_knapp, -1);
            }
        }
        if knapper.first_child().is_some() {
            kort.append(&knapper);
        }
        if a.laast && !a.sikret {
            if let Some(m) = &*self.sikremappe.borrow() {
                kort.append(&etikett(&format!("Kopien legges i {}", m.display()), &["caption", "dim-label"]));
            }
        }
        if let Some((tekst, feil)) = self.meldinger.borrow().get(&aar) {
            kort.append(&melding(tekst, *feil));
        }
        kort
    }

    fn spor_om_laas(self: &Rc<Self>, aar: i32) {
        // Samme kontroll som i terminalen: et år med avvik låses ikke, og det som mangler vises først.
        let mangler = match kjerne::foer_laas(&self.rot, aar, &i_dag().to_string()) {
            Ok(m) => m,
            Err(e) => return self.meld("laas", aar, Err(e)),
        };
        let mut tekst = "Gjør dette først når året er sendt inn og bekreftet. En lås kan ikke skrives på nytt: feil rettes etterpå med bilag i det åpne året.".to_string();
        if !mangler.is_empty() {
            tekst += &format!("\n\nMerk:\n{}", mangler.iter().map(|m| format!("•  {m}")).collect::<Vec<_>>().join("\n"));
        }
        let dialog = adw::AlertDialog::new(Some(&format!("Låse {aar}?")), Some(&tekst));
        dialog.add_responses(&[("avbryt", "Avbryt"), ("laas", &format!("Lås {aar}"))]);
        dialog.set_response_appearance("laas", adw::ResponseAppearance::Suggested);
        dialog.set_default_response(Some("avbryt"));
        dialog.set_close_response("avbryt");
        let ui = self.clone();
        dialog.connect_response(None, move |_, svar| {
            if svar == "laas" {
                let r = laas::laas(&ui.rot, aar, &i_dag().to_string()).map(|merknader| {
                    let mut linjer = vec![format!("Låst: {aar}/{}", laas::LAASFIL)];
                    linjer.extend(merknader.iter().map(|m| format!("Merk: {m}")));
                    linjer.push(format!("Gjør låsen varig: commit, tagg innsendt/{aar} og push."));
                    linjer.join("\n")
                });
                ui.meld("laas", aar, r);
            }
        });
        dialog.present(Some(&self.win));
    }
}

/// Teksten for neste steg uten kommandoene fra terminalen: i appen er det knapper.
fn uten_kommandoer(tekst: &str) -> String {
    let mut ut = tekst.replace(", eller knappen i appen", "");
    while let Some(start) = ut.find(" (bodil ") {
        match ut[start..].find(')') {
            Some(slutt) => ut.replace_range(start..start + slutt + 1, ""),
            None => break,
        }
    }
    ut
}

/// Kjører årets regnskap gjennom bokføringsmodellen og skriver spesifikasjoner og SAF-T.
/// `Err` er avvikene, eller grunnen til at kontrollen ikke kunne kjøres.
fn kontroller_regnskap(rot: &std::path::Path, aar: i32) -> Result<String, String> {
    let k = kjerne::kontroller_aar(rot, aar, &i_dag().to_string())?;
    let mut linjer = k.linjer;
    if k.avvik.is_empty() {
        return Ok(linjer.join("\n"));
    }
    linjer.push(format!("{} avvik:", k.avvik.len()));
    linjer.extend(k.avvik.iter().map(|a| format!("- {a}")));
    Err(linjer.join("\n"))
}

/// Loggen i et eget vindu, nyeste først. Teksten kan merkes og kopieres.
fn vis_logg(ui: &Rc<Ui>) {
    let tekst = gtk::Label::builder().label(logg::vis(&ui.rot, None, 200)).selectable(true).xalign(0.0).yalign(0.0).wrap(true).css_classes(["monospace", "caption"]).margin_top(12).margin_bottom(12).margin_start(12).margin_end(12).build();
    let rull = gtk::ScrolledWindow::builder().child(&tekst).vexpand(true).build();
    let visning = adw::ToolbarView::new();
    visning.add_top_bar(&adw::HeaderBar::builder().title_widget(&adw::WindowTitle::new("Logg", logg::LOGGFIL)).build());
    visning.set_content(Some(&rull));
    adw::Window::builder().transient_for(&ui.win).title("Logg").default_width(760).default_height(620).content(&visning).build().present();
}

const CSS: &str = "
.kort { padding: 18px; }
.valg { padding: 12px 14px; }
.ferdig { color: @success_color; }
.melding { padding: 10px; border-radius: 8px; background: alpha(currentColor, 0.07); }
";

fn bygg(app: &adw::Application, rot: PathBuf) {
    let provider = gtk::CssProvider::new();
    provider.load_from_string(CSS);
    gtk::style_context_add_provider_for_display(&gtk::gdk::Display::default().expect("en skjerm"), &provider, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);

    let tittel = adw::WindowTitle::new("Bodil", "Regnskap for passivt holdingselskap");
    let hode = adw::HeaderBar::builder().title_widget(&tittel).build();
    let oppdater = gtk::Button::builder().icon_name("view-refresh-symbolic").tooltip_text("Les mappa på nytt").build();
    oppdater.update_property(&[gtk::accessible::Property::Label("Oppdater")]);
    hode.pack_end(&oppdater);
    let loggknapp = gtk::Button::builder().label("Logg").tooltip_text("Vis hva som er gjort, kontrollert og skrevet").build();
    hode.pack_start(&loggknapp);

    let aarboks = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(12).margin_top(18).margin_bottom(18).margin_start(18).margin_end(18).build();
    let fristboks = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(12).margin_top(18).margin_bottom(18).margin_start(16).margin_end(16).width_request(280).build();
    let hoved = gtk::ScrolledWindow::builder().hexpand(true).hscrollbar_policy(gtk::PolicyType::Never).child(&adw::Clamp::builder().maximum_size(760).child(&aarboks).build()).build();
    let side = gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).child(&fristboks).build();
    let innhold = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    innhold.append(&hoved);
    innhold.append(&gtk::Separator::new(gtk::Orientation::Vertical));
    innhold.append(&side);

    let bunn = gtk::Label::builder().label("Kjører bare på denne maskinen. Ingenting sendes ut. Bodil er et hjelpeverktøy, ikke en regnskapsfører.").wrap(true).css_classes(["caption", "dim-label"]).margin_top(6).margin_bottom(6).build();
    let visning = adw::ToolbarView::new();
    visning.add_top_bar(&hode);
    visning.set_content(Some(&innhold));
    visning.add_bottom_bar(&bunn);

    let win = adw::ApplicationWindow::builder().application(app).title("Bodil").default_width(1080).default_height(760).content(&visning).build();
    let ui = Rc::new(Ui { rot, win, tittel, aarboks, fristboks, meldinger: RefCell::default(), laasmelding: RefCell::default(), sikremappe: RefCell::default() });
    let u = ui.clone();
    oppdater.connect_clicked(move |_| u.oppdater());
    let u = ui.clone();
    loggknapp.connect_clicked(move |_| vis_logg(&u));
    ui.tegn();
    ui.win.present();
    // BODIL_VEIVISER=<år> åpner veiviseren med en gang (brukes til skjermbilder).
    if let Some(aar) = std::env::var("BODIL_BILAG").ok().and_then(|a| a.parse().ok()) {
        steg::bilag(&ui, aar);
    }
    if let Some(aar) = std::env::var("BODIL_VEIVISER").ok().and_then(|a| a.parse().ok()) {
        let ui2 = ui.clone();
        veiviser::aapne(&ui.win, ui.rot.clone(), aar, move || ui2.tegn());
    }
}

fn main() -> glib::ExitCode {
    let rot = std::env::var_os("BODIL_MAPPE").map(PathBuf::from).or_else(|| std::env::current_dir().ok()).and_then(|m| m.canonicalize().ok());
    let Some(rot) = rot else {
        eprintln!("Fant ikke mappa.");
        return glib::ExitCode::FAILURE;
    };
    let app = adw::Application::builder().application_id("no.michelli.Bodil").flags(gio::ApplicationFlags::NON_UNIQUE).build();
    app.connect_activate(move |app| bygg(app, rot.clone()));
    app.run_with_args::<&str>(&[])
}
