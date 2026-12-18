//! Veiviseren som vindu: de samme spørsmålene som `bodil foer`, ett om gangen. Vinduet
//! tegner bare det kjernen gir, og lagrer ingenting selv.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use adw::prelude::*;
use bodil_core::kjerne::{self, Svarutfall};
use bodil_core::regnskap::kr;
use bodil_core::veiviser::{Felt, Feltslag, Spoersmaal, Veiviser};
use bodil_core::{i_dag, laas, logg};
use gtk::{gio, glib};

use crate::{etikett, melding, overskrift, toem};

pub struct Vindu {
    rot: PathBuf,
    aar: i32,
    win: adw::Window,
    innhold: gtk::Box,
    framdrift: gtk::ProgressBar,
    framtekst: gtk::Label,
    /// Det siste som skjedde (svar lagret, angret, skrevet), vist øverst.
    kvittering: RefCell<Option<(String, bool)>>,
    ved_endring: Box<dyn Fn()>,
}

/// Det som trengs for å lese svaret ut av skjemaet når «Svar» trykkes.
struct Valgrad {
    id: String,
    knapp: gtk::CheckButton,
    felt: Vec<(Felt, Feltverdi)>,
}

enum Feltverdi {
    Tekst(gtk::Entry),
    Liste(gtk::DropDown, Vec<String>),
}

impl Feltverdi {
    fn verdi(&self) -> String {
        match self {
            Self::Tekst(e) => e.text().trim().to_string(),
            Self::Liste(d, ider) => ider.get(d.selected() as usize).cloned().unwrap_or_default(),
        }
    }
}

pub fn aapne(forelder: &adw::ApplicationWindow, rot: PathBuf, aar: i32, ved_endring: impl Fn() + 'static) {
    let framdrift = gtk::ProgressBar::builder().hexpand(true).valign(gtk::Align::Center).build();
    let framtekst = gtk::Label::builder().css_classes(["caption", "dim-label"]).build();
    let topp = gtk::Box::builder().orientation(gtk::Orientation::Horizontal).spacing(12).margin_top(10).margin_bottom(4).margin_start(24).margin_end(24).build();
    topp.append(&framdrift);
    topp.append(&framtekst);
    let innhold = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(12).margin_top(14).margin_bottom(24).margin_start(24).margin_end(24).build();
    let rull = gtk::ScrolledWindow::builder().vexpand(true).hscrollbar_policy(gtk::PolicyType::Never).child(&adw::Clamp::builder().maximum_size(720).child(&innhold).build()).build();
    let kropp = gtk::Box::new(gtk::Orientation::Vertical, 0);
    kropp.append(&topp);
    kropp.append(&rull);
    let visning = adw::ToolbarView::new();
    visning.add_top_bar(&adw::HeaderBar::builder().title_widget(&adw::WindowTitle::new(&format!("Før {aar}"), "Veiviseren")).build());
    visning.set_content(Some(&kropp));
    let win = adw::Window::builder().transient_for(forelder).modal(true).title(format!("Før {aar}")).default_width(820).default_height(720).content(&visning).build();
    let v = Rc::new(Vindu { rot, aar, win, innhold, framdrift, framtekst, kvittering: RefCell::default(), ved_endring: Box::new(ved_endring) });
    v.tegn();
    v.win.present();
}

impl Vindu {
    fn oppdater(self: &Rc<Self>) {
        let v = self.clone();
        glib::idle_add_local_once(move || {
            v.tegn();
            (v.ved_endring)();
        });
    }

    /// Fører det som skjedde i loggen og viser det øverst.
    fn kvitter(self: &Rc<Self>, resultat: Result<String, String>) {
        let _ = logg::foer_svar(&self.rot, "foer", Some(self.aar), &resultat);
        *self.kvittering.borrow_mut() = Some(match resultat {
            Ok(t) => (t, false),
            Err(t) => (t, true),
        });
        self.oppdater();
    }

    fn knapperad(&self) -> gtk::Box {
        gtk::Box::builder().orientation(gtk::Orientation::Horizontal).spacing(8).margin_top(8).build()
    }

    fn angreknapp(self: &Rc<Self>, id: Option<String>, tekst: &str) -> gtk::Button {
        let k = gtk::Button::with_label(tekst);
        let v = self.clone();
        k.connect_clicked(move |_| {
            let r = kjerne::veiviser_angre(&v.rot, v.aar, id.as_deref()).map(|angret| match angret {
                Some(id) => format!("Angret: svaret på {id} er tatt tilbake. Spørsmålet stilles på nytt."),
                None => "Ingen svar å angre.".to_string(),
            });
            v.kvitter(r);
        });
        k
    }

    fn tegn(self: &Rc<Self>) {
        let (rot, aar) = (&self.rot, self.aar);
        toem(&self.innhold);
        if let Some((tekst, feil)) = &*self.kvittering.borrow() {
            self.innhold.append(&melding(tekst, *feil));
        }
        self.framdrift.set_fraction(0.0);
        self.framtekst.set_label("");
        if laas::er_laast(rot, aar) {
            self.innhold.append(&etikett(&format!("{aar} er låst"), &["title-2"]));
            self.innhold.append(&etikett("Året er sendt inn og låst, og endres ikke. En feil rettes med et bilag i det åpne året.", &[]));
            return;
        }
        if !rot.join(aar.to_string()).join("bankeksport.csv").exists() {
            self.tegn_bank();
            return;
        }
        match kjerne::veiviser_naa(rot, aar) {
            Err(e) => {
                self.innhold.append(&etikett("Veiviseren kan ikke starte", &["title-2"]));
                self.innhold.append(&melding(&e, true));
            }
            Ok(vv) => {
                let gjort = vv.ferdige.len();
                let alt = vv.steg_i_alt.max(gjort + usize::from(vv.neste.is_some()));
                self.framdrift.set_fraction(if alt == 0 { 0.0 } else { gjort as f64 / alt as f64 });
                self.framtekst.set_label(&format!("{gjort} av {alt} steg"));
                if let Some(grunn) = &vv.utenfor {
                    self.tegn_utenfor(&vv, grunn);
                } else if let Some(s) = &vv.neste {
                    self.tegn_spoersmaal(&vv, s);
                } else {
                    self.tegn_ferdig(&vv);
                }
                self.tegn_ferdige_steg(&vv);
            }
        }
    }

    fn tegn_bank(self: &Rc<Self>) {
        let aar = self.aar;
        self.innhold.append(&etikett("Hent transaksjonene fra banken", &["title-2"]));
        self.innhold.append(&etikett(
            &format!("Logg inn i nettbanken og last ned alle transaksjonene på selskapets konto fra 01.01.{aar} til 31.12.{aar} som CSV-fil. Velg så fila her. Bodil kopierer den inn i mappa for {aar}, og fila fra banken blir stående urørt."),
            &[],
        ));
        self.innhold.append(&etikett("Bodil leser fila på denne maskinen. Ingenting sendes noe sted.", &["caption", "dim-label"]));
        let velg = gtk::Button::builder().label("Velg fila fra banken …").halign(gtk::Align::Start).css_classes(["suggested-action", "pill"]).build();
        let v = self.clone();
        velg.connect_clicked(move |_| {
            let filter = gtk::FileFilter::new();
            filter.set_name(Some("CSV-filer"));
            filter.add_suffix("csv");
            filter.add_suffix("txt");
            let filtre = gio::ListStore::new::<gtk::FileFilter>();
            filtre.append(&filter);
            let dialog = gtk::FileDialog::builder().title("Fila fra banken").modal(true).filters(&filtre).build();
            let v2 = v.clone();
            dialog.open(Some(&v.win), gio::Cancellable::NONE, move |valgt| {
                if let Some(sti) = valgt.ok().and_then(|f| f.path()) {
                    let r = kjerne::veiviser_hent_bank(&v2.rot, v2.aar, &sti).map(|n| format!("{n} linjer er hentet fra {} og lagt i {}/bankeksport.csv.", sti.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), v2.aar));
                    v2.kvitter(r);
                }
            });
        });
        let rad = self.knapperad();
        rad.append(&velg);
        self.innhold.append(&rad);
    }

    fn tegn_utenfor(self: &Rc<Self>, vv: &Veiviser, grunn: &str) {
        self.innhold.append(&etikett(&format!("{} kan ikke føres med Bodil slik det står", self.aar), &["title-2", "warning"]));
        self.innhold.append(&etikett(grunn, &[]));
        let rad = self.knapperad();
        if let Some(id) = &vv.utenfor_svar {
            rad.append(&self.angreknapp(Some(id.clone()), "Ta tilbake svaret"));
        }
        self.innhold.append(&rad);
    }

    fn tegn_spoersmaal(self: &Rc<Self>, vv: &Veiviser, s: &Spoersmaal) {
        self.innhold.append(&etikett(&s.tittel, &["title-2"]));
        self.innhold.append(&etikett(&s.tekst, &["title-4"]));
        for h in &s.hjelp {
            self.innhold.append(&etikett(h, &["dim-label"]));
        }
        if !s.lov.is_empty() {
            self.innhold.append(&etikett(&format!("Lov: {}", s.lov.join(", ")), &["caption", "dim-label"]));
        }

        let feil = melding("", true);
        feil.set_visible(false);
        if let Some(f) = &s.feil {
            feil.set_label(f);
            feil.set_visible(true);
        }

        let svarknapp = gtk::Button::builder().label("Svar").css_classes(["suggested-action", "pill"]).sensitive(false).build();
        let liste = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(8).build();
        let mut rader: Vec<Valgrad> = Vec::new();
        let mut gruppe: Option<gtk::CheckButton> = None;
        for valg in &s.valg {
            let kort = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(4).css_classes(["card", "valg"]).build();
            let knapp = gtk::CheckButton::builder().label(&valg.tekst).css_classes(["heading"]).build();
            if let Some(g) = &gruppe {
                knapp.set_group(Some(g));
            } else {
                gruppe = Some(knapp.clone());
            }
            kort.append(&knapp);
            let forklaring = etikett(&valg.forklaring, &["dim-label"]);
            forklaring.set_margin_start(28);
            kort.append(&forklaring);
            if valg.utenfor {
                let l = etikett("Velger du dette, stopper veiviseren: det er utenfor det Bodil kan føre, og en regnskapsfører må føre året.", &["caption", "warning"]);
                l.set_margin_start(28);
                kort.append(&l);
            }
            if let Some(grunn) = &valg.sperret {
                knapp.set_sensitive(false);
                let l = etikett(&format!("Kan ikke velges: {grunn}"), &["caption", "warning"]);
                l.set_margin_start(28);
                kort.append(&l);
            }
            let feltboks = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(6).margin_start(28).margin_top(6).visible(false).build();
            let mut felt = Vec::new();
            for f in &valg.felt {
                let ledetekst = match (&f.slag, f.valgfritt) {
                    (Feltslag::Belop, true) => format!("{} (kroner, kan stå tomt)", f.ledetekst),
                    (Feltslag::Belop, false) => format!("{} (kroner)", f.ledetekst),
                    (Feltslag::Dato, _) => format!("{} (DD.MM.ÅÅÅÅ)", f.ledetekst),
                    (_, true) => format!("{} (kan stå tomt)", f.ledetekst),
                    _ => f.ledetekst.clone(),
                };
                feltboks.append(&etikett(&ledetekst, &["caption-heading"]));
                let verdi = match &f.slag {
                    Feltslag::Valg(alternativer) => {
                        let tekster: Vec<&str> = alternativer.iter().map(|(_, t)| t.as_str()).collect();
                        let d = gtk::DropDown::from_strings(&tekster);
                        d.set_halign(gtk::Align::Start);
                        feltboks.append(&d);
                        Feltverdi::Liste(d, alternativer.iter().map(|(id, _)| id.clone()).collect())
                    }
                    _ => {
                        let e = gtk::Entry::builder().width_chars(24).halign(gtk::Align::Start).build();
                        if matches!(f.slag, Feltslag::Belop) {
                            e.set_input_purpose(gtk::InputPurpose::Number);
                        }
                        let k = svarknapp.clone();
                        e.connect_activate(move |_| k.emit_clicked());
                        feltboks.append(&e);
                        Feltverdi::Tekst(e)
                    }
                };
                felt.push((f.clone(), verdi));
            }
            if !valg.felt.is_empty() {
                kort.append(&feltboks);
                knapp.bind_property("active", &feltboks, "visible").sync_create().build();
            }
            let k = svarknapp.clone();
            knapp.connect_toggled(move |b| {
                if b.is_active() {
                    k.set_sensitive(true);
                }
            });
            liste.append(&kort);
            rader.push(Valgrad { id: valg.id.clone(), knapp, felt });
        }
        self.innhold.append(&liste);
        self.innhold.append(&feil);

        let (v, s2) = (self.clone(), s.clone());
        svarknapp.connect_clicked(move |_| {
            let Some(rad) = rader.iter().find(|r| r.knapp.is_active()) else { return };
            // Hvert felt kontrolleres før noe sendes, så en skrivefeil vises ved feltet.
            let verdier: Vec<(String, String)> = rad.felt.iter().map(|(f, w)| (f.id.clone(), w.verdi())).collect();
            for ((f, _), (_, verdi)) in rad.felt.iter().zip(&verdier) {
                if let Err(e) = bodil_core::veiviser::kontroller_felt(f, verdi) {
                    feil.set_label(&format!("{}: {e}", f.ledetekst));
                    feil.set_visible(true);
                    return;
                }
            }
            let felt: Vec<(&str, &str)> = verdier.iter().filter(|(_, v)| !v.is_empty()).map(|(k, v)| (k.as_str(), v.as_str())).collect();
            match kjerne::veiviser_svar(&v.rot, v.aar, &s2, &rad.id, &felt) {
                Ok(Svarutfall::Lagret(_)) => {
                    let valgt = s2.valg.iter().find(|x| x.id == rad.id).map(|x| x.tekst.clone()).unwrap_or_default();
                    let med = if verdier.iter().any(|(_, v)| !v.is_empty()) { format!(" ({})", verdier.iter().filter(|(_, v)| !v.is_empty()).map(|(k, v)| format!("{k}: {v}")).collect::<Vec<_>>().join(", ")) } else { String::new() };
                    v.kvitter(Ok(format!("Lagret: «{}» er besvart med «{valgt}»{med}.", s2.tittel)));
                }
                // Et svar som ikke kan brukes lagres ikke, og skjemaet står som det var.
                Ok(Svarutfall::Avvist(grunn)) => {
                    feil.set_label(&format!("Svaret er ikke lagret. {grunn}"));
                    feil.set_visible(true);
                }
                Err(e) => v.kvitter(Err(e)),
            }
        });
        let rad = self.knapperad();
        rad.append(&svarknapp);
        if vv.ferdige.iter().any(|f| !f.automatisk) {
            rad.append(&self.angreknapp(None, "Angre forrige svar"));
        }
        self.innhold.append(&rad);
        self.innhold.append(&etikett("Svarene lagres etter hvert. Du kan lukke vinduet og fortsette senere.", &["caption", "dim-label"]));
    }

    fn tegn_ferdig(self: &Rc<Self>, vv: &Veiviser) {
        let (rot, aar) = (&self.rot, self.aar);
        let sti = rot.join(aar.to_string()).join("regnskap.md");
        let skrevet = std::fs::read_to_string(&sti).ok();
        let i_takt = skrevet.as_deref().is_some_and(|md| kjerne::veiviser_avvik(rot, aar, md).is_none());

        self.innhold.append(&etikett(if i_takt { "Regnskapet er skrevet" } else { "Alle spørsmål er besvart" }, &["title-2"]));
        self.innhold.append(&etikett(
            &if i_takt { format!("{aar}/regnskap.md er skrevet fra disse svarene og kontrollert mot bokføringsmodellen.") } else { format!("Se over tallene. Stemmer de, skriver Bodil {aar}/regnskap.md og kontrollerer det mot bokføringsmodellen.") },
            &[],
        ));

        let tall = gtk::Grid::builder().column_spacing(24).row_spacing(4).css_classes(["card", "valg"]).build();
        for (i, (navn, verdi)) in vv.noekkeltall.iter().enumerate() {
            tall.attach(&etikett(navn, &[]), 0, i as i32, 1, 1);
            tall.attach(&gtk::Label::builder().label(kr(*verdi)).xalign(1.0).hexpand(true).css_classes(["numeric"]).build(), 1, i as i32, 1, 1);
        }
        self.innhold.append(&tall);

        let flagg: Vec<&String> = vv.ferdige.iter().filter_map(|f| f.flagg.as_ref()).collect();
        if !flagg.is_empty() {
            self.innhold.append(&overskrift("Merk særlig"));
            for f in flagg {
                self.innhold.append(&etikett(&format!("•  {f}"), &["warning"]));
            }
        }
        if !vv.merknader.is_empty() {
            self.innhold.append(&overskrift("Merknader"));
            for m in &vv.merknader {
                self.innhold.append(&etikett(&format!("•  {m}"), &[]));
            }
        }

        let rad = self.knapperad();
        if !i_takt {
            let fremmed = skrevet.as_deref().is_some_and(|md| !md.contains("Ført med Bodils veiviser"));
            let skriv = gtk::Button::builder().label(if fremmed { "Erstatt regnskapet som ligger der" } else { "Skriv regnskapet" }).css_classes([if fremmed { "destructive-action" } else { "suggested-action" }, "pill"]).build();
            let v = self.clone();
            skriv.connect_clicked(move |_| {
                let r = kjerne::veiviser_skriv(&v.rot, v.aar, fremmed, &i_dag().to_string()).and_then(|k| {
                    let mut linjer = k.linjer;
                    if k.avvik.is_empty() {
                        Ok(linjer.join("\n"))
                    } else {
                        linjer.push(format!("{} avvik:", k.avvik.len()));
                        linjer.extend(k.avvik.iter().map(|a| format!("- {a}")));
                        Err(linjer.join("\n"))
                    }
                });
                v.kvitter(r);
            });
            if fremmed {
                self.innhold.append(&etikett(&format!("{aar}/regnskap.md finnes fra før og er ikke ført med veiviseren. Det erstattes hvis du skriver."), &["warning"]));
            }
            rad.append(&skriv);
        } else {
            self.tegn_gjenstaar(vv);
            let lukk = gtk::Button::builder().label("Lukk").css_classes(["suggested-action", "pill"]).build();
            let v = self.clone();
            lukk.connect_clicked(move |_| v.win.close());
            rad.append(&lukk);
        }
        rad.append(&self.angreknapp(None, "Angre forrige svar"));
        self.innhold.append(&rad);
    }

    fn tegn_gjenstaar(self: &Rc<Self>, vv: &Veiviser) {
        let aar = self.aar;
        let paakrevd = vv.bilag.iter().filter(|b| b.paakrevd).count();
        self.innhold.append(&overskrift("Dette gjenstår"));
        for (i, linje) in [
            format!("Legg ved bilagene: {paakrevd} påkrevde og {} anbefalte (knappen «Bilag» på årskortet).", vv.bilag.len() - paakrevd),
            "La gjerne regnskapsføreren se over (knappen «Gjennomgang»).".to_string(),
            "Lag protokollen for generalforsamlingen.".to_string(),
            "Lag tallgrunnlaget og filene til myndighetene.".to_string(),
            format!("Lås {aar} når alt er sendt inn og bekreftet."),
        ]
        .iter()
        .enumerate()
        {
            self.innhold.append(&etikett(&format!("{}.  {linje}", i + 1), &[]));
        }
    }

    /// Det som er gjort så langt, og hvorfor: det reglene avgjorde og det eieren svarte.
    fn tegn_ferdige_steg(self: &Rc<Self>, vv: &Veiviser) {
        if vv.ferdige.is_empty() {
            return;
        }
        let boks = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(8).margin_top(8).build();
        for f in &vv.ferdige {
            let rad = gtk::Box::new(gtk::Orientation::Vertical, 1);
            rad.append(&etikett(&f.tittel, &["heading"]));
            rad.append(&etikett(&f.utfall, &[]));
            rad.append(&etikett(&if f.automatisk { format!("Avgjort av regelen: {}", f.grunn) } else { f.grunn.clone() }, &["caption", "dim-label"]));
            if let Some(fl) = &f.flagg {
                rad.append(&etikett(fl, &["caption", "warning"]));
            }
            boks.append(&rad);
        }
        let ekspander = gtk::Expander::builder().label(format!("Det som er gjort så langt ({} steg)", vv.ferdige.len())).child(&boks).margin_top(12).expanded(vv.neste.is_none() && vv.utenfor.is_none()).build();
        self.innhold.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
        self.innhold.append(&ekspander);
    }
}
