//! Selskapet i et skjema: det som ellers fylles inn i `selskap.yaml` med et tekstprogram.
//! Kjernen (`ekorn_core::skjema`) sjekker feltene og skriver fila fra malen, så
//! forklaringene står igjen der. Skjemaet åpnes bare når fila mangler eller fortsatt har
//! eksempeldataene: selskapets egne opplysninger rettes i fila.

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;
use ekorn_core::skjema::{self, Skjema};
use ekorn_core::vindu::skjema as vs;
use ekorn_core::{brreg, logg};
use gtk::{gio, glib};

use crate::Ui;

struct Postrader {
    selskap: adw::EntryRow,
    org_nummer: adw::EntryRow,
    eierandel: adw::EntryRow,
    kostpris: adw::EntryRow,
    kjopt_aar: adw::EntryRow,
}

impl Postrader {
    fn verdi(&self, id: &str) -> String {
        match id {
            "selskap" => &self.selskap,
            "org_nummer" => &self.org_nummer,
            "eierandel_prosent" => &self.eierandel,
            "kostpris" => &self.kostpris,
            _ => &self.kjopt_aar,
        }
        .text()
        .to_string()
    }
}

struct Felt {
    navn: adw::EntryRow,
    org_nummer: adw::EntryRow,
    leder: adw::EntryRow,
    adresse: adw::EntryRow,
    epost: adw::EntryRow,
    stiftelsesdato: adw::EntryRow,
    aksjekapital: adw::EntryRow,
    eier: adw::EntryRow,
    fodselsnummer: adw::PasswordEntryRow,
    antall_aksjer: adw::EntryRow,
    bank: adw::EntryRow,
    annen_ek: adw::EntryRow,
    laan: adw::EntryRow,
    avsatt: adw::EntryRow,
    skatt: adw::EntryRow,
    lev: adw::EntryRow,
    poster: RefCell<Vec<Postrader>>,
}

fn rad(gruppe: &adw::PreferencesGroup, tittel: &str) -> adw::EntryRow {
    let r = adw::EntryRow::builder().title(tittel).build();
    gruppe.add(&r);
    r
}

fn tallrad(gruppe: &adw::PreferencesGroup, tittel: &str) -> adw::EntryRow {
    let r = rad(gruppe, tittel);
    r.set_input_purpose(gtk::InputPurpose::Number);
    r
}

impl Felt {
    /// Raden for feltet med denne id-en.
    fn rad(&self, id: &str) -> Option<gtk::Editable> {
        Some(match id {
            "navn" => self.navn.clone().upcast(),
            "org_nummer" => self.org_nummer.clone().upcast(),
            "leder" => self.leder.clone().upcast(),
            "adresse" => self.adresse.clone().upcast(),
            "epost" => self.epost.clone().upcast(),
            "stiftelsesdato" => self.stiftelsesdato.clone().upcast(),
            "aksjekapital" => self.aksjekapital.clone().upcast(),
            "eier" => self.eier.clone().upcast(),
            "fodselsnummer" => self.fodselsnummer.clone().upcast(),
            "antall_aksjer" => self.antall_aksjer.clone().upcast(),
            "bankinnskudd" => self.bank.clone().upcast(),
            "annen_egenkapital" => self.annen_ek.clone().upcast(),
            "laan_fra_aksjonaer" => self.laan.clone().upcast(),
            "avsatt_utbytte" => self.avsatt.clone().upcast(),
            "betalbar_skatt" => self.skatt.clone().upcast(),
            "leverandoergjeld" => self.lev.clone().upcast(),
            _ => return None,
        })
    }

    /// Skjemaet slik det står, og feltene der teksten ikke er et tall.
    fn les(&self) -> (Skjema, Vec<(&'static str, String)>) {
        let verdi = |id: &str| self.rad(id).map(|r| r.text().to_string()).unwrap_or_default();
        let poster = self.poster.borrow();
        let lesere: Vec<Box<dyn Fn(&str) -> String + '_>> = poster.iter().map(|p| Box::new(move |id: &str| p.verdi(id)) as Box<dyn Fn(&str) -> String>).collect();
        let lesere: Vec<&dyn Fn(&str) -> String> = lesere.iter().map(|b| b.as_ref()).collect();
        vs::les(&verdi, &lesere)
    }

    /// Setter inn det Enhetsregisteret vet. Resten står som eieren skrev det.
    fn fyll(&self, e: &brreg::Enhet) -> (String, bool) {
        let (mut s, _) = self.les();
        let (endret, linje, merk) = vs::fyll(&mut s, e);
        for (id, verdi) in endret {
            if let Some(r) = self.rad(id) {
                r.set_text(&verdi);
            }
        }
        (linje, merk)
    }

    /// Feltene som er feil, merket røde. Resten nullstilles.
    fn merk(&self, feil: &[(&'static str, String)]) {
        let har = |id: &str| feil.iter().any(|(f, _)| *f == id);
        let rader: [(&str, &gtk::Widget); 16] = [
            ("navn", self.navn.upcast_ref()),
            ("org_nummer", self.org_nummer.upcast_ref()),
            ("leder", self.leder.upcast_ref()),
            ("adresse", self.adresse.upcast_ref()),
            ("epost", self.epost.upcast_ref()),
            ("stiftelsesdato", self.stiftelsesdato.upcast_ref()),
            ("aksjekapital", self.aksjekapital.upcast_ref()),
            ("eier", self.eier.upcast_ref()),
            ("fodselsnummer", self.fodselsnummer.upcast_ref()),
            ("antall_aksjer", self.antall_aksjer.upcast_ref()),
            ("bankinnskudd", self.bank.upcast_ref()),
            ("annen_egenkapital", self.annen_ek.upcast_ref()),
            ("laan_fra_aksjonaer", self.laan.upcast_ref()),
            ("avsatt_utbytte", self.avsatt.upcast_ref()),
            ("betalbar_skatt", self.skatt.upcast_ref()),
            ("leverandoergjeld", self.lev.upcast_ref()),
        ];
        for (id, w) in rader {
            if har(id) || feil.iter().any(|(f, _)| vs::merkes(f) == id) {
                w.add_css_class("error");
            } else {
                w.remove_css_class("error");
            }
        }
        for p in self.poster.borrow().iter() {
            for (id, r) in [("eierpost.selskap", &p.selskap), ("eierpost.org_nummer", &p.org_nummer), ("eierpost.eierandel_prosent", &p.eierandel), ("eierpost.kostpris", &p.kostpris), ("eierpost.kjopt_aar", &p.kjopt_aar)] {
                if har(id) {
                    r.add_css_class("error");
                } else {
                    r.remove_css_class("error");
                }
            }
        }
    }
}

/// Åpner skjemaet. Har `selskap.yaml` selskapets egne opplysninger, sier den det i stedet.
pub fn aapne(ui: &Rc<Ui>) {
    if !skjema::kan_fylles(&ui.rot) {
        ui.toast(&vs::allerede_fylt());
        return;
    }
    let tk = vs::tekster();
    let side = adw::PreferencesPage::new();
    let melding = gtk::Label::builder().wrap(true).xalign(0.0).css_classes(["error"]).visible(false).margin_start(12).margin_end(12).build();

    // Søket i Enhetsregisteret: det eneste i skjemaet som går ut av maskinen, og bare når
    // eieren trykker «Søk».
    let finn = adw::PreferencesGroup::builder().title(tk.finn_tittel.as_str()).description(tk.finn_beskrivelse.as_str()).build();
    let sokefelt = adw::EntryRow::builder().title(tk.sokefelt.as_str()).build();
    let sok = gtk::Button::builder().label(tk.sok.as_str()).valign(gtk::Align::Center).css_classes(["pill"]).build();
    sokefelt.add_suffix(&sok);
    finn.add(&sokefelt);
    let sokestatus = gtk::Label::builder().wrap(true).xalign(0.0).css_classes(["caption", "dim-label"]).margin_top(6).visible(false).build();
    finn.add(&sokestatus);
    side.add(&finn);
    // Treffene har sin egen gruppe, så meldingen om søket står over dem og ikke under.
    let treffgruppe = adw::PreferencesGroup::builder().visible(false).build();
    side.add(&treffgruppe);

    // Gruppene og feltene er kjernens, så Mac og Windows spør om det samme.
    let mut rader: std::collections::HashMap<&'static str, gtk::Widget> = std::collections::HashMap::new();
    let mut sum = None;
    for g in vs::grupper() {
        let gruppe = adw::PreferencesGroup::builder().title(g.tittel.as_str()).description(g.beskrivelse.as_str()).build();
        for f in &g.felt {
            let w: gtk::Widget = match f.slag {
                "hemmelig" => {
                    let r = adw::PasswordEntryRow::builder().title(f.ledetekst.as_str()).build();
                    gruppe.add(&r);
                    r.upcast()
                }
                "tall" => tallrad(&gruppe, &f.ledetekst).upcast(),
                "epost" => {
                    let r = rad(&gruppe, &f.ledetekst);
                    r.set_input_purpose(gtk::InputPurpose::Email);
                    r.upcast()
                }
                _ => rad(&gruppe, &f.ledetekst).upcast(),
            };
            rader.insert(f.id, w);
        }
        if g.id == "balanse" {
            let l = gtk::Label::builder().wrap(true).xalign(0.0).css_classes(["caption", "dim-label"]).margin_top(6).build();
            gruppe.add(&l);
            sum = Some(l);
        }
        side.add(&gruppe);
    }
    let sum = sum.expect("åpningsbalansen er en av gruppene");
    let fodselsnummer = rader.remove("fodselsnummer").expect("fødselsnummeret").downcast::<adw::PasswordEntryRow>().expect("en passordrad");
    let ta = |id: &str| rader.get(id).cloned().expect("feltet finnes i kjernens skjema").downcast::<adw::EntryRow>().expect("en tekstrad");
    let (navn, org_nummer, stiftelsesdato, aksjekapital, adresse, leder, epost) = (ta("navn"), ta("org_nummer"), ta("stiftelsesdato"), ta("aksjekapital"), ta("adresse"), ta("leder"), ta("epost"));
    let (eier, antall_aksjer) = (ta("eier"), ta("antall_aksjer"));
    let (bank, annen_ek, laan, avsatt, skatt, lev) = (ta("bankinnskudd"), ta("annen_egenkapital"), ta("laan_fra_aksjonaer"), ta("avsatt_utbytte"), ta("betalbar_skatt"), ta("leverandoergjeld"));

    let postgruppe = adw::PreferencesGroup::builder().title(tk.poster_tittel.as_str()).description(tk.poster_beskrivelse.as_str()).build();
    let ny_post = gtk::Button::builder().label(tk.ny_post.as_str()).css_classes(["pill", "flat"]).halign(gtk::Align::Start).build();
    postgruppe.add(&ny_post);
    side.add(&postgruppe);

    let felt = Rc::new(Felt { navn, org_nummer, leder, adresse, epost, stiftelsesdato, aksjekapital, eier, fodselsnummer, antall_aksjer, bank, annen_ek, laan, avsatt, skatt, lev, poster: RefCell::default() });

    // Summen av åpningsbalansen, mens det skrives.
    let oppdater_sum = {
        let (felt, sum) = (felt.clone(), sum.clone());
        Rc::new(move || {
            let (s, _) = felt.les();
            sum.set_text(&vs::balanse(&s).0);
        })
    };
    {
        let finn = treffgruppe.clone();
        let treffrader: Rc<RefCell<Vec<adw::ActionRow>>> = Rc::default();
        let status = {
            let l = sokestatus.clone();
            Rc::new(move |tekst: &str, feil: bool| {
                l.set_text(tekst);
                if feil {
                    l.remove_css_class("dim-label");
                    l.add_css_class("error");
                } else {
                    l.remove_css_class("error");
                    l.add_css_class("dim-label");
                }
                l.set_visible(!tekst.is_empty());
            })
        };
        let kjor = {
            let (felt, finn, sokefelt, sok, treffrader, status) = (felt.clone(), finn.clone(), sokefelt.clone(), sok.clone(), treffrader.clone(), status.clone());
            Rc::new(move || {
                let tekst = sokefelt.text().to_string();
                for r in treffrader.borrow_mut().drain(..) {
                    finn.remove(&r);
                }
                finn.set_visible(false);
                // Sjekkes før noe sendes: et fødselsnummer går aldri ut, og vises ikke igjen.
                if let Err(e) = vs::kan_soekes(&tekst) {
                    status(&e, true);
                    return;
                }
                status(&vs::soeker(), false);
                sok.set_sensitive(false);
                let (felt, finn, sok, treffrader, status) = (felt.clone(), finn.clone(), sok.clone(), treffrader.clone(), status.clone());
                glib::spawn_future_local(async move {
                    let r = gio::spawn_blocking(move || vs::sok(&tekst)).await.unwrap_or_else(|_| Err(vs::stoppet()));
                    sok.set_sensitive(true);
                    let (linje, treff) = match r {
                        Ok(t) => t,
                        Err(e) => return status(&e, true),
                    };
                    status(&linje, false);
                    for t in treff {
                        let rad = adw::ActionRow::builder().title(glib::markup_escape_text(&t.navn)).subtitle(glib::markup_escape_text(&t.under)).activatable(true).build();
                        rad.add_suffix(&gtk::Label::builder().label(vs::tekster().velg).css_classes(["accent"]).build());
                        let (felt2, finn2, rader2, status2) = (felt.clone(), finn.clone(), treffrader.clone(), status.clone());
                        rad.connect_activated(move |_| {
                            status2(&vs::henter(&t.navn), false);
                            let (felt, finn, treffrader, status, nr) = (felt2.clone(), finn2.clone(), rader2.clone(), status2.clone(), t.org_nummer.clone());
                            glib::spawn_future_local(async move {
                                let r = gio::spawn_blocking(move || brreg::hent(&nr)).await.unwrap_or_else(|_| Err(vs::stoppet()));
                                match r {
                                    Ok(e) => {
                                        let (linje, merk) = felt.fyll(&e);
                                        for r in treffrader.borrow_mut().drain(..) {
                                            finn.remove(&r);
                                        }
                                        finn.set_visible(false);
                                        status(&linje, merk);
                                        felt.epost.grab_focus();
                                    }
                                    Err(e) => status(&e, true),
                                }
                            });
                        });
                        finn.add(&rad);
                        finn.set_visible(true);
                        treffrader.borrow_mut().push(rad);
                    }
                });
            })
        };
        let k = kjor.clone();
        sok.connect_clicked(move |_| k());
        let k = kjor.clone();
        sokefelt.connect_entry_activated(move |_| k());
        // Skjermbildekroken: EKORN_SOK=<tekst> søker med en gang skjemaet åpnes.
        if let Ok(tekst) = std::env::var("EKORN_SOK") {
            sokefelt.set_text(&tekst);
            kjor();
        }
    }

    for r in [&felt.aksjekapital, &felt.bank, &felt.annen_ek, &felt.laan, &felt.avsatt, &felt.skatt, &felt.lev] {
        let o = oppdater_sum.clone();
        r.connect_changed(move |_| o());
    }
    oppdater_sum();

    // Feilene, sjekket på nytt mens det skrives når meldingen allerede vises: et felt som
    // rettes, mister den røde merkingen med en gang, og meldingen forsvinner når alt er rett.
    let vis_feil = {
        let (felt, melding) = (felt.clone(), melding.clone());
        Rc::new(move || -> bool {
            let (s, mut feil) = felt.les();
            feil.extend(skjema::feil(&s));
            felt.merk(&feil);
            match vs::feilmelding(&feil) {
                None => {
                    melding.set_visible(false);
                    true
                }
                Some(tekst) => {
                    melding.set_text(&tekst);
                    melding.set_visible(true);
                    false
                }
            }
        })
    };
    let sjekk_igjen = {
        let (v, melding) = (vis_feil.clone(), melding.clone());
        Rc::new(move || {
            if melding.is_visible() {
                v();
            }
        })
    };
    let editerbare: [&gtk::Editable; 16] = [
        felt.navn.upcast_ref(),
        felt.org_nummer.upcast_ref(),
        felt.leder.upcast_ref(),
        felt.adresse.upcast_ref(),
        felt.epost.upcast_ref(),
        felt.stiftelsesdato.upcast_ref(),
        felt.aksjekapital.upcast_ref(),
        felt.eier.upcast_ref(),
        felt.fodselsnummer.upcast_ref(),
        felt.antall_aksjer.upcast_ref(),
        felt.bank.upcast_ref(),
        felt.annen_ek.upcast_ref(),
        felt.laan.upcast_ref(),
        felt.avsatt.upcast_ref(),
        felt.skatt.upcast_ref(),
        felt.lev.upcast_ref(),
    ];
    for e in editerbare {
        let sj = sjekk_igjen.clone();
        e.connect_changed(move |_| sj());
    }

    {
        let (felt, side, o, sj) = (felt.clone(), side.clone(), oppdater_sum.clone(), sjekk_igjen.clone());
        ny_post.connect_clicked(move |_| {
            let nr = felt.poster.borrow().len() + 1;
            let gruppe = adw::PreferencesGroup::builder().title(vs::post_tittel(nr)).build();
            let mut r: Vec<adw::EntryRow> = vs::postfelt().iter().map(|f| if f.slag == "tall" { tallrad(&gruppe, &f.ledetekst) } else { rad(&gruppe, &f.ledetekst) }).collect();
            let kjopt_aar = r.pop().expect("kjøpsåret");
            let kostpris = r.pop().expect("kostprisen");
            let eierandel = r.pop().expect("eierandelen");
            let org_nummer = r.pop().expect("organisasjonsnummeret");
            let selskap = r.pop().expect("selskapet");
            for r in [&kostpris, &kjopt_aar] {
                let o = o.clone();
                r.connect_changed(move |_| o());
            }
            for r in [&selskap, &org_nummer, &eierandel, &kostpris, &kjopt_aar] {
                let sj = sj.clone();
                r.connect_changed(move |_| sj());
            }
            // Hver post får sin gruppe, under knappen.
            side.add(&gruppe);
            felt.poster.borrow_mut().push(Postrader { selskap, org_nummer, eierandel, kostpris, kjopt_aar });
            o();
        });
    }

    // Knappene står nederst, der eieren er når skjemaet er fylt ut, og er alltid synlige.
    let lagre = gtk::Button::builder().label(tk.lagre.as_str()).css_classes(["pill", "suggested-action"]).build();
    let avbryt = gtk::Button::builder().label(tk.avbryt.as_str()).css_classes(["pill"]).build();
    let bare_malen = gtk::Button::builder().label(tk.bare_malen.as_str()).css_classes(["flat", "lenke"]).hexpand(true).halign(gtk::Align::Start).build();
    let hode = adw::HeaderBar::new();
    let fot = gtk::Box::builder().orientation(gtk::Orientation::Horizontal).spacing(8).margin_top(10).margin_bottom(10).margin_start(24).margin_end(24).build();
    fot.append(&bare_malen);
    fot.append(&avbryt);
    fot.append(&lagre);
    let innhold = gtk::Box::new(gtk::Orientation::Vertical, 6);
    innhold.append(&melding);
    innhold.append(&side);
    let rull = gtk::ScrolledWindow::builder().child(&innhold).hscrollbar_policy(gtk::PolicyType::Never).vexpand(true).build();
    let visning = adw::ToolbarView::new();
    visning.add_top_bar(&hode);
    visning.add_bottom_bar(&fot);
    visning.set_content(Some(&rull));
    let dialog = adw::Dialog::builder().title(tk.tittel.as_str()).content_width(620).content_height(760).child(&visning).focus_widget(&sokefelt).build();

    {
        let d = dialog.clone();
        avbryt.connect_clicked(move |_| {
            d.close();
        });
    }
    {
        let (d, ui) = (dialog.clone(), ui.clone());
        bare_malen.connect_clicked(move |_| {
            d.close();
            ui.lag_selskap();
        });
    }
    {
        let (d, ui, felt, melding, rull, v) = (dialog.clone(), ui.clone(), felt.clone(), melding.clone(), rull.clone(), vis_feil.clone());
        lagre.connect_clicked(move |_| {
            if !v() {
                rull.vadjustment().set_value(0.0);
                return;
            }
            let (s, _) = felt.les();
            let r = vs::lagre(&ui.rot, &s);
            let _ = logg::foer_svar(&ui.rot, "start", None, &r);
            match r {
                Ok(t) => {
                    *ui.startmelding.borrow_mut() = Some((t, false));
                    d.close();
                    ui.oppdater();
                }
                Err(e) => {
                    melding.set_text(&e);
                    melding.set_visible(true);
                }
            }
        });
    }
    dialog.present(Some(&ui.win));
}
