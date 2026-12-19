//! Selskapet i et skjema: det som ellers fylles inn i `selskap.yaml` med et tekstprogram.
//! Kjernen (`ekorn_core::skjema`) sjekker feltene og skriver fila fra malen, så
//! forklaringene står igjen der. Skjemaet åpnes bare når fila mangler eller fortsatt har
//! eksempeldataene: selskapets egne opplysninger rettes i fila.

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;
use ekorn_core::skjema::{self, Eierpost, Skjema};
use ekorn_core::{logg, mapper, tr};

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

    let om = adw::PreferencesGroup::builder().title(tr!("Selskapet")).description(tr!("Slik det står i Brønnøysundregistrene (brreg.no). Ekorn lager selskap.yaml av dette, med en forklaring til hvert felt.")).build();
    let navn = rad(&om, &tr!("Navn, for eksempel Fjellbekk Invest AS"));
    let org_nummer = tallrad(&om, &tr!("Organisasjonsnummer (9 siffer)"));
    let stiftelsesdato = rad(&om, &tr!("Stiftelsesdato (DD.MM.ÅÅÅÅ)"));
    let aksjekapital = tallrad(&om, &tr!("Aksjekapital i kroner"));
    let adresse = rad(&om, &tr!("Forretningsadresse"));
    let leder = rad(&om, &tr!("Daglig leder og styreleder"));
    let epost = rad(&om, &tr!("E-post"));
    epost.set_input_purpose(gtk::InputPurpose::Email);
    side.add(&om);

    let eiergruppe = adw::PreferencesGroup::builder().title(tr!("Eieren")).description(tr!("Den som eier aksjene i selskapet. Fødselsnummeret står bare i selskap.yaml, som ikke kommer i git, og brukes i aksjonærregisteroppgaven.")).build();
    let eier = rad(&eiergruppe, &tr!("Navn"));
    let fodselsnummer = adw::PasswordEntryRow::builder().title(tr!("Fødselsnummer (11 siffer)")).build();
    eiergruppe.add(&fodselsnummer);
    let antall_aksjer = tallrad(&eiergruppe, &tr!("Antall aksjer"));
    side.add(&eiergruppe);

    let balanse = adw::PreferencesGroup::builder()
        .title(tr!("Åpningsbalansen"))
        .description(tr!("Balansen 01.01 i det første året du fører i Ekorn, slik den står i siste innsendte årsregnskap. Stiftet selskapet i det året, er det bare aksjekapitalen som bankinnskudd. Tomt er 0."))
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

    let postgruppe = adw::PreferencesGroup::builder().title(tr!("Aksjer selskapet eier")).description(tr!("Aksjer i andre selskaper, til det de kostet. Kjøpt i et år du fører i Ekorn? Skriv kjøpsåret: da kommer kjøpet fra fila fra banken.")).build();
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
    for r in [&felt.aksjekapital, &felt.bank, &felt.annen_ek, &felt.laan, &felt.avsatt, &felt.skatt, &felt.lev] {
        let o = oppdater_sum.clone();
        r.connect_changed(move |_| o());
    }
    oppdater_sum();

    {
        let (felt, side, o) = (felt.clone(), side.clone(), oppdater_sum.clone());
        ny_post.connect_clicked(move |_| {
            let nr = felt.poster.borrow().len() + 1;
            let gruppe = adw::PreferencesGroup::builder().title(tr!("Aksjer {nr}", nr)).build();
            let selskap = rad(&gruppe, &tr!("Selskapet aksjene er i"));
            let org_nummer = tallrad(&gruppe, &tr!("Organisasjonsnummeret til selskapet"));
            let eierandel = rad(&gruppe, &tr!("Eierandel i prosent"));
            let kostpris = tallrad(&gruppe, &tr!("Kostpris i kroner"));
            let kjopt_aar = tallrad(&gruppe, &tr!("Kjøpsår, hvis kjøpt i et år du fører i Ekorn"));
            for r in [&kostpris, &kjopt_aar] {
                let o = o.clone();
                r.connect_changed(move |_| o());
            }
            // Hver post får sin gruppe, under knappen.
            side.add(&gruppe);
            felt.poster.borrow_mut().push(Postrader { selskap, org_nummer, eierandel, kostpris, kjopt_aar });
            o();
        });
    }

    let lagre = gtk::Button::builder().label(tr!("Lagre")).css_classes(["suggested-action"]).build();
    let avbryt = gtk::Button::builder().label(tr!("Avbryt")).build();
    let bare_malen = gtk::Button::builder().label(tr!("Heller fylle inn fila selv? Lag bare malen")).css_classes(["flat"]).halign(gtk::Align::Center).margin_bottom(12).build();
    let hode = adw::HeaderBar::builder().show_end_title_buttons(false).show_start_title_buttons(false).build();
    hode.pack_start(&avbryt);
    hode.pack_end(&lagre);
    let innhold = gtk::Box::new(gtk::Orientation::Vertical, 6);
    innhold.append(&melding);
    innhold.append(&side);
    innhold.append(&bare_malen);
    let rull = gtk::ScrolledWindow::builder().child(&innhold).hscrollbar_policy(gtk::PolicyType::Never).vexpand(true).build();
    let visning = adw::ToolbarView::new();
    visning.add_top_bar(&hode);
    visning.set_content(Some(&rull));
    let dialog = adw::Dialog::builder().title(tr!("Fyll inn selskapet")).content_width(620).content_height(760).child(&visning).focus_widget(&felt.navn).build();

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
        let (d, ui, felt, melding, rull) = (dialog.clone(), ui.clone(), felt.clone(), melding.clone(), rull.clone());
        lagre.connect_clicked(move |_| {
            let (s, mut feil) = felt.les();
            feil.extend(skjema::feil(&s));
            felt.merk(&feil);
            if !feil.is_empty() {
                let mut sett = Vec::new();
                for (_, m) in &feil {
                    if !sett.contains(m) {
                        sett.push(m.clone());
                    }
                }
                melding.set_text(&format!("{}\n{}", tr!("Ingenting er lagret ennå. Rett feltene som er merket:"), sett.iter().map(|m| format!("•  {m}")).collect::<Vec<_>>().join("\n")));
                melding.set_visible(true);
                rull.vadjustment().set_value(0.0);
                return;
            }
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
