//! «Drive et lagringssted for venner»: koble til en Garage-tjener én gang, inviter venner,
//! se hvor mye de bruker, lag en ny kode eller steng en venn ute. Alt som kontakter tjeneren
//! kjører i en egen tråd. All logikk bor i `ekorn_core::lager::drift`.
//!
//! Invitasjonskoden og admin-tokenet vises aldri i en melding og føres aldri i loggen. Koden
//! vises én gang, i en egen dialog med en kopieringsknapp.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use adw::prelude::*;
use ekorn_core::lager::drift::{self, Drift, Venn};
use ekorn_core::lager::s3::Nett;
use ekorn_core::lager::{self, Hemmelig, Oppsett};
use ekorn_core::tr;
use gtk::{gio, glib};

use crate::deler::{etikett, melding, overskrift};
use crate::Ui;

struct Side {
    rot: PathBuf,
    oppsett: Oppsett,
    dialog: adw::Dialog,
    innhold: gtk::Box,
    spinner: gtk::Spinner,
    melding: RefCell<Option<(String, bool)>>,
    /// Siste vennelista fra tjeneren, eller feilen.
    venner: RefCell<Option<Result<Vec<Venn>, String>>>,
}

/// Åpner siden over «Lagring».
pub fn aapne(ui: &Rc<Ui>, over: &adw::Dialog) {
    let innhold = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(14).margin_top(18).margin_bottom(24).margin_start(24).margin_end(24).build();
    let rull = gtk::ScrolledWindow::builder().child(&innhold).hscrollbar_policy(gtk::PolicyType::Never).vexpand(true).build();
    let hode = adw::HeaderBar::new();
    let spinner = gtk::Spinner::new();
    hode.pack_end(&spinner);
    let visning = adw::ToolbarView::new();
    visning.add_top_bar(&hode);
    visning.set_content(Some(&rull));
    let dialog = adw::Dialog::builder().title(tr!("Lagringssted for venner")).content_width(620).content_height(720).child(&visning).build();
    let oppsett = match Oppsett::fra_miljo() {
        Ok(o) => o,
        Err(e) => return crate::lager::vis_feil(&e, over),
    };
    let side = Rc::new(Side { rot: ui.rot.clone(), oppsett, dialog, innhold, spinner, melding: RefCell::default(), venner: RefCell::default() });
    side.tegn();
    side.dialog.present(Some(over));
    if matches!(drift::les(&side.oppsett), Ok(Some(_))) {
        side.hent_venner();
    }
}

fn knapp(tekst: &str, framhevet: bool) -> gtk::Button {
    let b = gtk::Button::builder().label(tekst).css_classes(["pill"]).halign(gtk::Align::Start).build();
    if framhevet {
        b.add_css_class("suggested-action");
    }
    b
}

impl Side {
    fn meld(self: &Rc<Self>, tekst: String, feil: bool) {
        *self.melding.borrow_mut() = Some((tekst, feil));
        self.tegn();
    }

    /// Fører resultatet i loggen. Bare linjene: koden og tokenet er aldri med i dem.
    fn foer(&self, r: &Result<Vec<String>, String>) {
        let _ = ekorn_core::logg::foer_svar(&self.rot, "lager-drift", None, &r.clone().map(|l| l.join("\n")));
        let d = lager::ta_detaljer();
        if !d.is_empty() {
            let _ = ekorn_core::logg::foer(&self.rot, "lager-detaljer", None, &ekorn_core::logg::Utfall::Ok, &d, &[]);
        }
    }

    fn bak<T: Send + 'static>(self: &Rc<Self>, arbeid: impl FnOnce() -> T + Send + 'static, ferdig: impl FnOnce(&Rc<Self>, T) + 'static) {
        self.spinner.start();
        self.innhold.set_sensitive(false);
        let s = self.clone();
        glib::spawn_future_local(async move {
            let r = gio::spawn_blocking(arbeid).await;
            s.spinner.stop();
            s.innhold.set_sensitive(true);
            match r {
                Ok(v) => ferdig(&s, v),
                Err(_) => s.meld(tr!("Arbeidet stoppet uventet. Prøv igjen."), true),
            }
        });
    }

    fn hent_venner(self: &Rc<Self>) {
        let oppsett = self.oppsett.clone();
        self.bak(move || drift::venner(&oppsett, &Nett::default()), |s, r| {
            if let Err(e) = &r {
                s.foer(&Err(e.clone()));
            }
            *s.venner.borrow_mut() = Some(r);
            s.tegn();
        });
    }

    fn koble_til(self: &Rc<Self>, d: Drift, token: Hemmelig) {
        let oppsett = self.oppsett.clone();
        self.bak(move || drift::koble_til(&oppsett, &d, &token, &Nett::default()), |s, r| {
            s.foer(&r);
            match r {
                Ok(l) => {
                    s.meld(l.join("\n"), false);
                    s.hent_venner();
                }
                Err(e) => s.meld(e, true),
            }
        });
    }

    fn sjekk(self: &Rc<Self>) {
        let oppsett = self.oppsett.clone();
        self.bak(move || drift::helse(&oppsett, &Nett::default()), |s, r| {
            let r = r.map(|l| vec![l]);
            s.foer(&r);
            match r {
                Ok(l) => s.meld(l.join("\n"), false),
                Err(e) => s.meld(e, true),
            }
        });
    }

    /// Lager koden i en egen tråd og viser den én gang.
    fn kode(self: &Rc<Self>, venn: String, ny: bool) {
        let oppsett = self.oppsett.clone();
        let v = venn.clone();
        self.bak(
            move || {
                let http = Nett::default();
                if ny {
                    drift::ny_kode(&oppsett, &v, &http)
                } else {
                    drift::inviter(&oppsett, &v, &http)
                }
            },
            move |s, r| {
                // Loggen får at det skjedde, aldri koden.
                let logglinje = r.as_ref().map(|_| vec![if ny { tr!("Ny kode laget til {venn}.", venn) } else { tr!("{venn} er invitert.", venn) }]).map_err(Clone::clone);
                s.foer(&logglinje);
                match r {
                    Ok(kode) => {
                        *s.melding.borrow_mut() = None;
                        s.vis_kode(&venn, kode, ny);
                        s.hent_venner();
                    }
                    Err(e) => s.meld(e, true),
                }
            },
        );
    }

    fn vis_kode(self: &Rc<Self>, venn: &str, kode: String, ny: bool) {
        let tittel = if ny { tr!("Ny kode til {venn}", venn) } else { tr!("Invitasjonen til {venn}", venn) };
        let boks = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(12).build();
        boks.append(&etikett(&tr!("Ekorn viser koden bare nå. Kopier den og gi den til vennen."), &[]));
        let felt = gtk::Label::builder().label(&kode).wrap(true).wrap_mode(gtk::pango::WrapMode::Char).xalign(0.0).css_classes(["monospace", "card"]).build();
        felt.set_margin_top(4);
        boks.append(&felt);
        let kopier = knapp(&tr!("Kopier koden"), true);
        let k = kode.clone();
        kopier.connect_clicked(move |b| {
            b.clipboard().set_text(&k);
            b.set_label(&tr!("Kopiert"));
        });
        boks.append(&kopier);
        boks.append(&etikett(&tr!("Koden er et passord: den som har den, kan legge filer i vennens bøtte, hente dem og slette dem (men ikke lese dem). Send den som et passord, i en passordbehandler, en melding som slettes etterpå, eller ansikt til ansikt. Ikke i en vanlig e-post eller en gruppechat."), &["dim-label"]));
        if ny {
            boks.append(&etikett(&tr!("Den gamle koden virker ikke lenger. Vennen fjerner det gamle lagringsstedet og limer inn den nye koden."), &["dim-label"]));
        } else {
            boks.append(&etikett(&tr!("Vennen limer den inn under Lagring i Ekorn («En invitasjon»). Dette blir ett av minst tre lagringssteder vennen trenger."), &["dim-label"]));
        }
        let d = adw::AlertDialog::builder().heading(tittel).extra_child(&boks).build();
        d.add_response("ok", &tr!("Ferdig"));
        // Utklippstavla tømmes når dialogen lukkes, så koden ikke blir liggende der.
        let dialog = self.dialog.clone();
        d.connect_response(None, move |_, _| {
            let tavle = dialog.clipboard();
            let k = kode.clone();
            tavle.read_text_async(gio::Cancellable::NONE, move |t| {
                if t.ok().flatten().is_some_and(|t| t == k) {
                    tavle_tom();
                }
            });
        });
        d.present(Some(&self.dialog));
    }

    fn steng(self: &Rc<Self>, venn: String) {
        let d = adw::AlertDialog::new(Some(&tr!("Stenge {venn} ute?", venn = &venn)), Some(&tr!("Koden til {venn} slutter å virke. Bøtta med kopiene står: Ekorn sletter den ikke. Vennen trenger et annet lagringssted.", venn = &venn)));
        d.add_response("nei", &tr!("Avbryt"));
        d.add_response("ja", &tr!("Steng ute"));
        d.set_response_appearance("ja", adw::ResponseAppearance::Destructive);
        d.set_default_response(Some("nei"));
        let s = self.clone();
        d.connect_response(None, move |_, svar| {
            if svar != "ja" {
                return;
            }
            let (oppsett, v) = (s.oppsett.clone(), venn.clone());
            s.bak(move || drift::steng(&oppsett, &v, &Nett::default()), |s, r| {
                s.foer(&r);
                match r {
                    Ok(l) => {
                        s.meld(l.join("\n"), false);
                        s.hent_venner();
                    }
                    Err(e) => s.meld(e, true),
                }
            });
        });
        d.present(Some(&self.dialog));
    }

    fn tilkobling(self: &Rc<Self>, b: &gtk::Box, forrige: Option<&Drift>) {
        let gruppe = adw::PreferencesGroup::builder().title(tr!("Tjeneren")).description(tr!("En lagringstjener på en maskin i Norge, satt opp etter veiledningen. Adressene og tokenet står i oppsettet til tjeneren. Tokenet lagres bare på denne maskinen, og vises ikke igjen.")).build();
        let felt = |navn: String, verdi: &str| {
            let r = adw::EntryRow::builder().title(navn).text(verdi).build();
            gruppe.add(&r);
            r
        };
        let f = forrige.cloned().unwrap_or(Drift { navn: String::new(), admin: String::new(), s3: String::new(), region: "garage".into(), land: "NO".into(), kontakt: String::new(), kvote_mb: drift::KVOTE_MB });
        let navn = felt(tr!("Navnet vennene ser, for eksempel «Hos Ola»"), &f.navn);
        let s3 = felt(tr!("S3-adressen vennene bruker (https://…)"), &f.s3);
        let admin = felt(tr!("Admin-adressen (https://…)"), &f.admin);
        let region = felt(tr!("Region"), &f.region);
        let kontakt = felt(tr!("Hvordan vennene når deg"), &f.kontakt);
        let kvote = felt(tr!("Kvote per venn, i MB"), &f.kvote_mb.to_string());
        let token = adw::PasswordEntryRow::builder().title(tr!("Admin-token")).build();
        gruppe.add(&token);
        b.append(&gruppe);
        let k = knapp(&tr!("Koble til og sjekk"), true);
        let s = self.clone();
        k.connect_clicked(move |_| {
            let t = token.text().trim().to_string();
            token.set_text("");
            if t.is_empty() {
                s.meld(tr!("Skriv inn admin-tokenet fra oppsettet til tjeneren (admin_token)."), true);
                return;
            }
            let d = Drift {
                navn: navn.text().trim().into(),
                admin: admin.text().trim().trim_end_matches('/').into(),
                s3: s3.text().trim().trim_end_matches('/').into(),
                region: region.text().trim().into(),
                land: "NO".into(),
                kontakt: kontakt.text().trim().into(),
                kvote_mb: kvote.text().trim().parse().ok().filter(|k| *k > 0).unwrap_or(drift::KVOTE_MB),
            };
            s.koble_til(d, Hemmelig::ny(t));
        });
        b.append(&k);
    }

    fn tegn(self: &Rc<Self>) {
        let b = &self.innhold;
        while let Some(c) = b.first_child() {
            b.remove(&c);
        }
        let oppsett = drift::les(&self.oppsett);
        let d = match &oppsett {
            Ok(Some(d)) => Some(d.clone()),
            _ => None,
        };
        b.append(&etikett(&match &d {
            Some(d) => tr!("Du driver «{navn}»", navn = d.navn),
            None => tr!("Driv et lagringssted for venner"),
        }, &["title-3"]));
        if let Some((tekst, feil)) = &*self.melding.borrow() {
            b.append(&melding(tekst, *feil));
        }
        if let Err(e) = &oppsett {
            b.append(&melding(e, true));
        }
        let Some(d) = d else {
            b.append(&etikett(&tr!("Har du en maskin i Norge, kan venner legge kopiene av regnskapet sitt hos deg. Hver venn får sin egen bøtte, nøkkel og kvote, og en kode å lime inn. Kopiene er kryptert før de forlater vennens maskin, så du kan ikke lese dem."), &[]));
            b.append(&etikett(&tr!("Du lover å holde maskinen i gang, ikke slette noe før vennen ber om det, og si fra i god tid hvis du slutter. Oppsettet av tjeneren står i docs/lager-drift.md."), &["dim-label"]));
            self.tilkobling(b, None);
            return;
        };
        b.append(&etikett(&tr!("{s3}, i {land}. Kvote per venn: {kvote}.", s3 = d.s3, land = lager::landnavn(&d.land), kvote = drift::storrelse(d.kvote_mb * 1024 * 1024)), &["dim-label"]));

        b.append(&overskrift(&tr!("Inviter en venn")));
        let rad = gtk::Box::builder().spacing(8).build();
        let navn = gtk::Entry::builder().placeholder_text(tr!("Vennens navn")).hexpand(true).build();
        let inviter = knapp(&tr!("Lag invitasjon"), true);
        let (s, n) = (self.clone(), navn.clone());
        let lag = move || {
            let v = n.text().trim().to_string();
            if v.is_empty() {
                s.meld(tr!("Skriv vennens navn først. Det blir navnet på bøtta."), true);
            } else {
                s.kode(v, false);
            }
        };
        let l = lag.clone();
        navn.connect_activate(move |_| l());
        inviter.connect_clicked(move |_| lag());
        rad.append(&navn);
        rad.append(&inviter);
        b.append(&rad);

        let gruppe = adw::PreferencesGroup::builder().title(tr!("Venner")).build();
        let oppdater = gtk::Button::builder().icon_name("view-refresh-symbolic").tooltip_text(tr!("Hent lista på nytt fra tjeneren")).css_classes(["flat"]).valign(gtk::Align::Center).build();
        let s = self.clone();
        oppdater.connect_clicked(move |_| s.hent_venner());
        gruppe.set_header_suffix(Some(&oppdater));
        match &*self.venner.borrow() {
            None => gruppe.add(&adw::ActionRow::builder().title(tr!("Henter lista fra tjeneren …")).build()),
            Some(Err(e)) => gruppe.add(&adw::ActionRow::builder().title(tr!("Fikk ikke lista")).subtitle(glib::markup_escape_text(e).as_str()).build()),
            Some(Ok(v)) if v.is_empty() => gruppe.add(&adw::ActionRow::builder().title(tr!("Ingen venner ennå. Inviter den første over.")).build()),
            Some(Ok(venner)) => {
                for v in venner {
                    let rad = adw::ActionRow::builder().title(&v.navn).subtitle(glib::markup_escape_text(&drift::vennelinje(v)).as_str()).build();
                    let ny = gtk::Button::builder().label(tr!("Ny kode")).tooltip_text(tr!("Når vennen har mistet koden, eller den kan ha kommet på avveie. Den gamle slutter å virke.")).valign(gtk::Align::Center).css_classes(["flat"]).build();
                    let (s, n) = (self.clone(), v.navn.clone());
                    ny.connect_clicked(move |_| s.kode(n.clone(), true));
                    rad.add_suffix(&ny);
                    if v.aapen {
                        let steng = gtk::Button::builder().label(tr!("Steng ute")).valign(gtk::Align::Center).css_classes(["flat"]).build();
                        let (s, n) = (self.clone(), v.navn.clone());
                        steng.connect_clicked(move |_| s.steng(n.clone()));
                        rad.add_suffix(&steng);
                    }
                    gruppe.add(&rad);
                }
            }
        }
        b.append(&gruppe);
        let sjekk = knapp(&tr!("Sjekk tjeneren"), false);
        let s = self.clone();
        sjekk.connect_clicked(move |_| s.sjekk());
        b.append(&sjekk);

        let endre = gtk::Expander::builder().label(tr!("Endre oppsettet eller koble til på nytt")).build();
        let indre = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(10).margin_top(10).build();
        self.tilkobling(&indre, Some(&d));
        endre.set_child(Some(&indre));
        b.append(&endre);
    }
}

/// Tømmer utklippstavla.
fn tavle_tom() {
    if let Some(skjerm) = gtk::gdk::Display::default() {
        skjerm.clipboard().set_text("");
    }
}
