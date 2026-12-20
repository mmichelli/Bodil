//! Selskapet i et skjema: det som ellers fylles inn i `selskap.yaml` med et tekstprogram.
//! Kjernen (`ekorn_core::skjema`) sjekker feltene og skriver fila fra malen, så
//! forklaringene står igjen der. Skjemaet åpnes bare når fila mangler eller fortsatt har
//! eksempeldataene: selskapets egne opplysninger rettes i fila.

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;
use ekorn_core::skjema::{self, Eierpost, Skjema};
use ekorn_core::{brreg, logg, mapper, tr};
use gtk::{gio, glib};

use crate::Ui;

/// Et tall i kroner, med mellomrom og «kr» tillatt. Tomt er 0.
fn kroner(tekst: &str) -> Option<i64> {
    let t: String = tekst.chars().filter(|c| !c.is_whitespace() && *c != '\u{a0}').collect();
    let t = t.trim_end_matches("kr").trim_end_matches(",-");
    if t.is_empty() {
        return Some(0);
    }
    t.replace('−', "-").parse().ok()
}

struct Postrader {
    selskap: adw::EntryRow,
    org_nummer: adw::EntryRow,
    eierandel: adw::EntryRow,
    kostpris: adw::EntryRow,
    kjopt_aar: adw::EntryRow,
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
    /// Skjemaet slik det står, og feltene der teksten ikke er et tall.
    fn les(&self) -> (Skjema, Vec<(&'static str, String)>) {
        let feil = RefCell::new(Vec::new());
        let tall = |r: &adw::EntryRow, id: &'static str| {
            kroner(&r.text()).unwrap_or_else(|| {
                feil.borrow_mut().push((id, tr!("«{tekst}» er ikke et tall. Skriv beløpet i hele kroner, for eksempel 30 000.", tekst = r.text())));
                0
            })
        };
        let mut s = Skjema {
            navn: self.navn.text().into(),
            org_nummer: self.org_nummer.text().replace(' ', ""),
            leder: self.leder.text().into(),
            adresse: self.adresse.text().into(),
            epost: self.epost.text().trim().into(),
            stiftelsesdato: self.stiftelsesdato.text().into(),
            aksjekapital: tall(&self.aksjekapital, "aksjekapital"),
            eier: self.eier.text().into(),
            fodselsnummer: self.fodselsnummer.text().replace(' ', ""),
            antall_aksjer: tall(&self.antall_aksjer, "antall_aksjer"),
            bankinnskudd: tall(&self.bank, "bankinnskudd"),
            annen_egenkapital: tall(&self.annen_ek, "annen_egenkapital"),
            laan_fra_aksjonaer: tall(&self.laan, "laan_fra_aksjonaer"),
            avsatt_utbytte: tall(&self.avsatt, "avsatt_utbytte"),
            betalbar_skatt: tall(&self.skatt, "betalbar_skatt"),
            leverandoergjeld: tall(&self.lev, "leverandoergjeld"),
            eierposter: Vec::new(),
        };
        for p in self.poster.borrow().iter() {
            let aar = p.kjopt_aar.text().trim().to_string();
            let kjopt_aar = if aar.is_empty() { None } else { aar.parse().ok() };
            if !aar.is_empty() && kjopt_aar.is_none() {
                feil.borrow_mut().push(("eierpost.kjopt_aar", tr!("Kjøpsåret skal være et årstall, for eksempel 2025, eller tomt.")));
            }
            s.eierposter.push(Eierpost { selskap: p.selskap.text().into(), org_nummer: p.org_nummer.text().replace(' ', ""), eierandel_prosent: p.eierandel.text().into(), kostpris: tall(&p.kostpris, "eierpost.kostpris"), kjopt_aar });
        }
        (s, feil.into_inner())
    }

    /// Setter inn det Enhetsregisteret vet. Resten står som eieren skrev det.
    fn fyll(&self, e: &brreg::Enhet) -> Vec<String> {
        let (mut s, _) = self.les();
        let merknader = brreg::fyll(&mut s, e);
        self.navn.set_text(&s.navn);
        self.org_nummer.set_text(&s.org_nummer);
        if !e.adresse.is_empty() {
            self.adresse.set_text(&s.adresse);
        }
        if e.stiftelsesdato.is_some() {
            self.stiftelsesdato.set_text(&s.stiftelsesdato);
        }
        if e.aksjekapital.is_some() {
            self.aksjekapital.set_text(&s.aksjekapital.to_string());
        }
        if e.antall_aksjer.is_some() {
            self.antall_aksjer.set_text(&s.antall_aksjer.to_string());
        }
        if e.leder.is_some() {
            self.leder.set_text(&s.leder);
        }
        merknader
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
            if har(id) || (id == "bankinnskudd" && har("aapningsbalanse")) {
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
        ui.toast(&tr!("selskap.yaml har allerede selskapets egne opplysninger. Rett dem i fila."));
        return;
    }
    let side = adw::PreferencesPage::new();
    let melding = gtk::Label::builder().wrap(true).xalign(0.0).css_classes(["error"]).visible(false).margin_start(12).margin_end(12).build();

    // Søket i Enhetsregisteret: det eneste i skjemaet som går ut av maskinen, og bare når
    // eieren trykker «Søk».
    let finn = adw::PreferencesGroup::builder().title(tr!("Finn selskapet")).description(tr!("Søk i Brønnøysundregistrene, så fylles navn, nummer, adresse, stiftelsesdato, aksjekapital og leder inn for deg. Søket sender bare det du skriver i søkefeltet. Ingenting annet forlater maskinen.")).build();
    let sokefelt = adw::EntryRow::builder().title(tr!("Navn eller organisasjonsnummer")).build();
    let sok = gtk::Button::builder().label(tr!("Søk")).valign(gtk::Align::Center).css_classes(["pill"]).build();
    sokefelt.add_suffix(&sok);
    finn.add(&sokefelt);
    let sokestatus = gtk::Label::builder().wrap(true).xalign(0.0).css_classes(["caption", "dim-label"]).margin_top(6).visible(false).build();
    finn.add(&sokestatus);
    side.add(&finn);
    // Treffene har sin egen gruppe, så meldingen om søket står over dem og ikke under.
    let treffgruppe = adw::PreferencesGroup::builder().visible(false).build();
    side.add(&treffgruppe);

    let om = adw::PreferencesGroup::builder().title(tr!("Selskapet")).description(tr!("Slik det står i Brønnøysundregistrene (brreg.no).")).build();
    let navn = rad(&om, &tr!("Navn, for eksempel Fjellbekk Invest AS"));
    let org_nummer = tallrad(&om, &tr!("Organisasjonsnummer (9 siffer)"));
    let stiftelsesdato = rad(&om, &tr!("Stiftelsesdato (DD.MM.ÅÅÅÅ)"));
    let aksjekapital = tallrad(&om, &tr!("Aksjekapital i kroner"));
    let adresse = rad(&om, &tr!("Forretningsadresse"));
    let leder = rad(&om, &tr!("Daglig leder og styreleder"));
    let epost = rad(&om, &tr!("E-post"));
    epost.set_input_purpose(gtk::InputPurpose::Email);
    side.add(&om);

    let eiergruppe = adw::PreferencesGroup::builder().title(tr!("Eieren")).description(tr!("Den som eier aksjene i selskapet. Fødselsnummeret lagres bare på denne maskinen, og brukes i aksjonærregisteroppgaven. Aksjene føres som ordinære aksjer.")).build();
    let eier = rad(&eiergruppe, &tr!("Navn"));
    let fodselsnummer = adw::PasswordEntryRow::builder().title(tr!("Fødselsnummer (11 siffer)")).build();
    eiergruppe.add(&fodselsnummer);
    let antall_aksjer = tallrad(&eiergruppe, &tr!("Antall aksjer"));
    side.add(&eiergruppe);

    let balanse = adw::PreferencesGroup::builder()
        .title(tr!("Åpningsbalansen"))
        .description(tr!("Tallene fra balansen i siste innsendte årsregnskap, altså per 31.12 året før det første året du fører i Ekorn. Ble selskapet stiftet i det første året, står bare aksjekapitalen her, som bankinnskudd. Tomt er 0."))
        .build();
    let bank = tallrad(&balanse, &tr!("Bankinnskudd"));
    let annen_ek = tallrad(&balanse, &tr!("Annen egenkapital (minus ved underskudd)"));
    let laan = tallrad(&balanse, &tr!("Lån fra deg til selskapet"));
    let avsatt = tallrad(&balanse, &tr!("Avsatt utbytte, ikke utbetalt"));
    let skatt = tallrad(&balanse, &tr!("Betalbar skatt for året før"));
    let lev = tallrad(&balanse, &tr!("Ubetalte regninger fra året før"));
    let sum = gtk::Label::builder().wrap(true).xalign(0.0).css_classes(["caption", "dim-label"]).margin_top(6).build();
    balanse.add(&sum);
    side.add(&balanse);

    let postgruppe = adw::PreferencesGroup::builder().title(tr!("Aksjer selskapet eier")).description(tr!("Aksjer i andre selskaper, til det de kostet. Kjøpt før det første året du fører i Ekorn? La kjøpsåret stå tomt: da hører aksjene med i åpningsbalansen over. Kjøpt senere? Skriv kjøpsåret, så kommer kjøpet fra fila fra banken.")).build();
    let ny_post = gtk::Button::builder().label(tr!("Legg til aksjer …")).css_classes(["pill", "flat"]).halign(gtk::Align::Start).build();
    postgruppe.add(&ny_post);
    side.add(&postgruppe);

    let felt = Rc::new(Felt { navn, org_nummer, leder, adresse, epost, stiftelsesdato, aksjekapital, eier, fodselsnummer, antall_aksjer, bank, annen_ek, laan, avsatt, skatt, lev, poster: RefCell::default() });

    // Summen av åpningsbalansen, mens det skrives.
    let oppdater_sum = {
        let (felt, sum) = (felt.clone(), sum.clone());
        Rc::new(move || {
            let (s, _) = felt.les();
            let eiendeler = s.bankinnskudd + s.eierposter.iter().filter(|p| p.kjopt_aar.is_none()).map(|p| p.kostpris).sum::<i64>();
            let ek_gjeld = s.aksjekapital + s.annen_egenkapital + s.laan_fra_aksjonaer + s.avsatt_utbytte + s.betalbar_skatt + s.leverandoergjeld;
            let (e, g) = (ekorn_core::regnskap::kr(eiendeler * 100), ekorn_core::regnskap::kr(ek_gjeld * 100));
            sum.set_text(&if eiendeler == ek_gjeld { tr!("Eiendeler {e} = egenkapital og gjeld {g}. Balansen går opp.", e, g) } else { tr!("Eiendeler {e}, egenkapital og gjeld {g}. Balansen går ikke opp ennå.", e, g) });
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
                if let Err(e) = brreg::tolk_sporsmaal(&tekst) {
                    status(&e, true);
                    return;
                }
                status(&tr!("Søker i Brønnøysundregistrene …"), false);
                sok.set_sensitive(false);
                let (felt, finn, sok, treffrader, status) = (felt.clone(), finn.clone(), sok.clone(), treffrader.clone(), status.clone());
                glib::spawn_future_local(async move {
                    let r = gio::spawn_blocking(move || brreg::sok(&tekst)).await.unwrap_or_else(|_| Err(tr!("Søket stoppet uventet. Prøv igjen.")));
                    sok.set_sensitive(true);
                    let (treff, i_alt) = match r {
                        Ok(t) => t,
                        Err(e) => return status(&e, true),
                    };
                    // Tusener med mellomrom: 51 246.
                    let tall = |n: u64| ekorn_core::regnskap::kr(n as i64 * 100).trim_end_matches(" kr").trim_end_matches(",00").to_string();
                    status(
                        &match (treff.len() as u64, i_alt) {
                            (0, _) => tr!("Ingen treff. Prøv færre ord, eller organisasjonsnummeret."),
                            (1, 1) => tr!("Ett treff. Velg det, så fylles feltene under inn."),
                            (n, alle) if n == alle => tr!("{n} treff. Velg selskapet ditt, så fylles feltene under inn.", n),
                            (n, alle) => tr!("Viser {n} av {alle} treff. Finner du ikke selskapet, skriv mer av navnet eller organisasjonsnummeret.", n, alle = tall(alle)),
                        },
                        false,
                    );
                    for t in treff {
                        let under = match &t.merknad {
                            Some(m) => format!("{} · {m}", brreg::linje(&t)),
                            None => brreg::linje(&t),
                        };
                        let rad = adw::ActionRow::builder().title(glib::markup_escape_text(&t.navn)).subtitle(glib::markup_escape_text(&under)).activatable(true).build();
                        rad.add_suffix(&gtk::Label::builder().label(tr!("Velg")).css_classes(["accent"]).build());
                        let (felt2, finn2, rader2, status2) = (felt.clone(), finn.clone(), treffrader.clone(), status.clone());
                        rad.connect_activated(move |_| {
                            status2(&tr!("Henter {navn} …", navn = t.navn), false);
                            let (felt, finn, treffrader, status, nr) = (felt2.clone(), finn2.clone(), rader2.clone(), status2.clone(), t.org_nummer.clone());
                            glib::spawn_future_local(async move {
                                let r = gio::spawn_blocking(move || brreg::hent(&nr)).await.unwrap_or_else(|_| Err(tr!("Søket stoppet uventet. Prøv igjen.")));
                                match r {
                                    Ok(e) => {
                                        let merknader = felt.fyll(&e);
                                        for r in treffrader.borrow_mut().drain(..) {
                                            finn.remove(&r);
                                        }
                                        finn.set_visible(false);
                                        let fylt = tr!("Fylt inn fra Brønnøysundregistrene. Se over feltene, og fyll inn resten selv: e-post, eieren og åpningsbalansen.");
                                        if merknader.is_empty() {
                                            status(&fylt, false);
                                        } else {
                                            status(&format!("{}
{fylt}", merknader.join(" ")), true);
                                        }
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
            if feil.is_empty() {
                melding.set_visible(false);
                return true;
            }
            let mut sett = Vec::new();
            for (_, m) in &feil {
                if !sett.contains(m) {
                    sett.push(m.clone());
                }
            }
            melding.set_text(&format!("{}\n{}", tr!("Ingenting er lagret ennå. Rett feltene som er merket:"), sett.iter().map(|m| format!("•  {m}")).collect::<Vec<_>>().join("\n")));
            melding.set_visible(true);
            false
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
            let gruppe = adw::PreferencesGroup::builder().title(tr!("Aksjer {nr}", nr)).build();
            let selskap = rad(&gruppe, &tr!("Selskapet aksjene er i"));
            let org_nummer = tallrad(&gruppe, &tr!("Organisasjonsnummeret til selskapet"));
            let eierandel = rad(&gruppe, &tr!("Eierandel i prosent"));
            let kostpris = tallrad(&gruppe, &tr!("Kostpris i kroner"));
            let kjopt_aar = tallrad(&gruppe, &tr!("Kjøpsår (tomt hvis kjøpt før det første året i Ekorn)"));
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
    let lagre = gtk::Button::builder().label(tr!("Lagre selskapet")).css_classes(["pill", "suggested-action"]).build();
    let avbryt = gtk::Button::builder().label(tr!("Avbryt")).css_classes(["pill"]).build();
    let bare_malen = gtk::Button::builder().label(tr!("Heller fylle inn fila selv? Lag bare malen")).css_classes(["flat", "lenke"]).hexpand(true).halign(gtk::Align::Start).build();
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
    let dialog = adw::Dialog::builder().title(tr!("Fyll inn selskapet")).content_width(620).content_height(760).child(&visning).focus_widget(&sokefelt).build();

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
            let r = skjema::skriv(&ui.rot, &s).map(|k| k.linjer.join("\n"));
            let _ = logg::foer_svar(&ui.rot, "start", None, &r);
            match r {
                Ok(t) => {
                    mapper::husk(&ui.rot);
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
