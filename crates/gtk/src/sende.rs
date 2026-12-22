//! Siden «Send inn»: oppsettet for Maskinporten, og én rad per ting som sendes, med
//! status, filene, miljøet og en knapp. Sendingen går i en egen tråd, så vinduet aldri
//! fryser, og hvert kall vises mens det skjer.
//!
//! Hva som kan sendes, statusene og kvitteringene avgjøres i kjernen
//! (`ekorn_core::vindu::innsending`), så appene for Mac og Windows viser det samme.

use std::path::Path;
use std::rc::Rc;
use std::sync::mpsc;

use adw::prelude::*;
use ekorn_core::sending::{oppsett, Miljo, Transport};
use ekorn_core::vindu::innsending as kjernen;
use ekorn_core::{kjerne, logg};
use gtk::{gio, glib};

pub use ekorn_core::vindu::innsending::{avklar_usikker, bekreftet, filer, kan_sendes_igjen, kort_status, oppsett, sendes_annet_sted, status, Hva, Klar, Lokalt, Oppsett, Status, Utfall, ALLE};

use crate::deler::{alle_aar, etikett, framhev, luft, melding, overskrift, tilbud, tittel, uten_fnr};
use crate::utseende::uts;
use crate::{kort_sti, t, tf, Ui};

fn klar(rot: &Path, aar: i32, hva: Hva, miljo: Miljo) -> Klar {
    uts(|u| kjernen::klar(rot, aar, hva, miljo, u))
}

/// Transporten som går ut på nettet. Bygget med `falsk-transport` svarer en falsk
/// transport i stedet, så siden kan prøves og avbildes uten at noe sendes.
fn transport() -> Box<dyn Transport + Send> {
    #[cfg(feature = "falsk-transport")]
    return Box::new(ekorn_core::sending::falsk::Falsk { uten_svar: PROEVE_USIKKER.load(std::sync::atomic::Ordering::Relaxed).then_some("/bekreft"), pause_ms: 350, ..Default::default() });
    #[cfg(not(feature = "falsk-transport"))]
    Box::new(ekorn_core::sending::nett::Nett::default())
}

/// For skjermbilder: bekreftelsen får ikke svar, så siden viser «Usikker».
#[cfg(feature = "falsk-transport")]
static PROEVE_USIKKER: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

// --- tilstanden og tråden ----------------------------------------------------------

/// Det siden husker mellom hver gang den tegnes.
#[derive(Default)]
pub struct Tilstand {
    /// Det som sendes nå, eller innloggingen som prøves. Knappene er av så lenge.
    pub opptatt: Option<Option<Hva>>,
    pub lokalt: Lokalt,
    /// Det som skjer, linje for linje: (tekst, er det en feil).
    pub logg: Vec<(String, bool)>,
    /// Hva loggen gjelder.
    pub gjelder: Option<Hva>,
    pub innboks: Option<String>,
    /// Svaret på det som ble gjort med oppsettet.
    pub oppsett_svar: Option<(String, bool)>,
    pub klient_id: String,
    pub kid: String,
}

enum Beskjed {
    Linje(String),
    Ferdig(Result<Utfall, String>),
}

/// Kjører `jobb` i en egen tråd. Linjene den sier vises med en gang, og `ferdig` får
/// utfallet i vinduets tråd.
fn i_bakgrunnen(ui: &Rc<Ui>, jobb: impl FnOnce(&dyn Fn(String)) -> Result<Utfall, String> + Send + 'static, ferdig: impl Fn(&Rc<Ui>, Result<Utfall, String>) + 'static) {
    let (tx, rx) = mpsc::channel::<Beskjed>();
    std::thread::spawn(move || {
        let si_tx = tx.clone();
        let si = move |linje: String| {
            let _ = si_tx.send(Beskjed::Linje(linje));
        };
        let utfall = jobb(&si);
        let _ = tx.send(Beskjed::Ferdig(utfall));
    });
    let ui = ui.clone();
    glib::timeout_add_local(std::time::Duration::from_millis(80), move || loop {
        match rx.try_recv() {
            Ok(Beskjed::Linje(l)) => {
                ui.sendes.borrow_mut().logg.push((l, false));
                ui.oppdater();
            }
            Ok(Beskjed::Ferdig(utfall)) => {
                ui.sendes.borrow_mut().opptatt = None;
                ferdig(&ui, utfall);
                ui.oppdater();
                return glib::ControlFlow::Break;
            }
            Err(mpsc::TryRecvError::Empty) => return glib::ControlFlow::Continue,
            Err(mpsc::TryRecvError::Disconnected) => {
                let mut s = ui.sendes.borrow_mut();
                s.opptatt = None;
                s.lokalt.sender = None;
                drop(s);
                ui.oppdater();
                return glib::ControlFlow::Break;
            }
        }
    });
}

fn start_sending(ui: &Rc<Ui>, aar: i32, hva: Hva, bekreftelse: String, sett: String) {
    let mappe = oppsett::mappe();
    let (klient, miljo) = match oppsett::les(&mappe) {
        Ok(k) => k,
        Err(e) => {
            ui.sendes.borrow_mut().logg = vec![(e, true)];
            return ui.oppdater();
        }
    };
    {
        let mut s = ui.sendes.borrow_mut();
        s.opptatt = Some(Some(hva));
        s.lokalt.sender = Some((aar, hva));
        s.gjelder = Some(hva);
        s.innboks = None;
        s.logg = vec![(kjernen::sender_til(hva, miljo), false)];
    }
    ui.oppdater();
    let rot = ui.rot.clone();
    // Utseendet bor i vinduets tråd: sendingen får sin egen kopi.
    let utseende = uts(|u| u.clone());
    i_bakgrunnen(
        ui,
        move |si| {
            let mut indre = transport();
            kjernen::send(&rot, aar, hva, &bekreftelse, &sett, &klient, miljo, indre.as_mut(), si, &utseende)
        },
        move |ui, utfall| {
            let mut s = ui.sendes.borrow_mut();
            s.lokalt.sender = None;
            // Journalen fra kjernen erstatter linjene som kom underveis: den har stegene med navn.
            s.logg.clear();
            let r = match utfall {
                Err(e) => {
                    s.logg.push((e.clone(), true));
                    Err(e)
                }
                Ok(u) => {
                    s.logg.extend(u.linjer.iter().map(|l| (l.clone(), false)));
                    s.logg.extend(u.avvik.iter().map(|a| (a.clone(), true)));
                    s.innboks = u.innboks.clone();
                    if u.usikker {
                        s.logg.push((t("send.usikker.tekst"), true));
                    }
                    kjernen::som_svar(&u)
                }
            };
            drop(s);
            // Svaret står også på årskortet, og føres i loggen.
            ui.meld("send", aar, r);
        },
    );
}

fn proev_innlogging(ui: &Rc<Ui>) {
    let (klient, miljo) = match oppsett::les(&oppsett::mappe()) {
        Ok(k) => k,
        Err(e) => {
            ui.sendes.borrow_mut().oppsett_svar = Some((e, true));
            return ui.oppdater();
        }
    };
    {
        let mut s = ui.sendes.borrow_mut();
        s.opptatt = Some(None);
        s.oppsett_svar = Some((kjernen::proever_innlogging(miljo), false));
    }
    ui.oppdater();
    let rot = ui.rot.clone();
    i_bakgrunnen(
        ui,
        move |_| {
            let k = kjerne::maskinporten_test(&klient, miljo, transport().as_mut());
            Ok(Utfall { linjer: k.linjer, avvik: k.avvik, innboks: None, usikker: false })
        },
        move |ui, utfall| {
            let u = utfall.unwrap_or_default();
            let mut linjer = u.linjer.clone();
            linjer.extend(u.avvik.iter().cloned());
            let r = if u.avvik.is_empty() { Ok(linjer.join("\n")) } else { Err(linjer.join("\n")) };
            let _ = logg::foer_svar(&rot, "maskinporten", None, &r);
            ui.sendes.borrow_mut().oppsett_svar = Some(match r {
                Ok(t) => (t, false),
                Err(t) => (t, true),
            });
        },
    );
}

// --- siden ---------------------------------------------------------------------------

pub fn tegn(ui: &Rc<Ui>) {
    let (aar, side) = (ui.aar.get(), &ui.send);
    let aar_tekst = aar.to_string();
    side.toem();
    side.legg(&tittel(&tf("send.tittel", &[("aar", &aar_tekst)])));
    side.legg(&etikett(&tf("send.undertittel", &[("aar", &aar_tekst)]), &["dim-label"]));

    // Først hele bildet på ett sted: hva som går hvor, og hvor hvert dokument står.
    let lokalt = Lokalt { sender: ui.sendes.borrow().opptatt.flatten().map(|h| (aar, h)) };
    let oversikt = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(6).css_classes(["card", "kort"]).build();
    for hva in ALLE {
        let linje = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        let status = etikett(&kort_status(hva, &status(&ui.rot, aar, hva, &lokalt)), &[]);
        status.set_hexpand(true);
        linje.append(&status);
        linje.append(&etikett(&kjernen::til_mottaker(hva), &["caption", "dim-label"]));
        oversikt.append(&linje);
    }
    let mappe = oppsett::mappe();
    let oppsatt = oppsett(&mappe);
    let opptatt = ui.sendes.borrow().opptatt.is_some();
    let miljo = match &oppsatt {
        Oppsett::Klar { miljo, .. } => *miljo,
        _ => Miljo::Test,
    };
    let klar = matches!(oppsatt, Oppsett::Klar { .. });
    // Hvor det som sendes nå, havner: sagt én gang, øverst, så ingen sender på ordentlig ved et uhell.
    if klar {
        oversikt.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
        oversikt.append(&etikett(&if miljo == Miljo::Prod { t("send.miljo.prod") } else { t("send.miljo.test") }, if miljo == Miljo::Prod { &["warning"] } else { &["dim-label"] }));
    }
    side.legg(&oversikt);
    // Uten Maskinporten kan ingenting sendes: da kommer oppsettet først. Ellers står det sist.
    if !klar {
        side.legg(&oppsett_kort(ui, &mappe, &oppsatt, opptatt));
    }
    if sendes_annet_sted(&ui.rot, aar) {
        side.legg(&melding(&t("send.annet_sted"), true));
    }
    // Det som skjer står øverst, så det ses mens det skjer.
    let s = ui.sendes.borrow();
    if !s.logg.is_empty() {
        let hode = overskrift(&t("send.logg"));
        hode.set_margin_top(luft(12));
        side.legg(&hode);
        let boks = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(4).css_classes(["card", "kort"]).build();
        if opptatt {
            let rad = gtk::Box::new(gtk::Orientation::Horizontal, 8);
            rad.append(&gtk::Spinner::builder().spinning(true).build());
            rad.append(&etikett(&t("send.sender"), &["dim-label"]));
            boks.append(&rad);
        }
        for (linje, feil) in &s.logg {
            // Ikke merkbar: da ville den første linja få fokus og stå merket. «Kopier» tar alt.
            boks.append(&etikett(&uten_fnr(linje), if *feil { &["caption", "error"] } else { &["caption", "dim-label"] }));
        }
        side.legg(&boks);
        let tekst = s.logg.iter().map(|(l, _)| l.as_str()).collect::<Vec<_>>().join("\n");
        drop(s);
        side.knapper(&[alle_aar(), ui.kopier_knapp(&tekst, &t("send.kopier.hjelp"))]);
    } else {
        drop(s);
        side.knapper(&[alle_aar()]);
    }
    let innboks = ui.sendes.borrow().innboks.clone();
    if let Some(url) = innboks {
        side.legg(&signer(ui, &url));
    }
    let hode = overskrift(&t("send.hva"));
    hode.set_margin_top(luft(12));
    side.legg(&hode);
    for hva in ALLE {
        side.legg(&rad(ui, aar, hva, miljo, klar, opptatt));
    }
    if klar {
        side.legg(&oppsett_kort(ui, &mappe, &oppsatt, opptatt));
    }
}

/// Åpner Altinn i nettleseren.
fn aapne(ui: &Rc<Ui>, url: &str) {
    let u = ui.clone();
    gtk::UriLauncher::new(url).launch(Some(&ui.win), gio::Cancellable::NONE, move |r| {
        if r.is_err() {
            u.toast(&t("send.signer.aapnet_ikke"));
        }
    });
}

/// Neste steg etter årsregnskapet: signeringen, som bare eieren kan gjøre.
fn signer(ui: &Rc<Ui>, url: &str) -> gtk::Box {
    let tekst = gtk::Box::new(gtk::Orientation::Vertical, 2);
    tekst.append(&overskrift(&t("oversikt.neste_steg")));
    tekst.append(&etikett(&t("send.signer.tekst"), &[]));
    let rad = tilbud(&tekst);
    let knapp = framhev(gtk::Button::builder().label(t("send.signer")).tooltip_text(url).css_classes(["pill"]).valign(gtk::Align::Center).build());
    let (u, url) = (ui.clone(), url.to_string());
    knapp.connect_clicked(move |_| aapne(&u, &url));
    rad.append(&knapp);
    rad
}

/// Feltene for klient-ID og kid, og knappen som lagrer dem.
fn klientfelt(ui: &Rc<Ui>, mappe: &Path, opptatt: bool, har_noekkel: bool, kort: &gtk::Box) {
    let s = ui.sendes.borrow();
    let klient = gtk::Entry::builder().placeholder_text(t("send.klient_id")).text(s.klient_id.as_str()).build();
    let kid = gtk::Entry::builder().placeholder_text(t("send.kid")).text(s.kid.as_str()).build();
    drop(s);
    for (felt, er_klient) in [(&klient, true), (&kid, false)] {
        let u = ui.clone();
        felt.connect_changed(move |e| {
            let mut s = u.sendes.borrow_mut();
            *if er_klient { &mut s.klient_id } else { &mut s.kid } = e.text().to_string();
        });
        kort.append(felt);
    }
    let lagre = gtk::Button::builder().label(t("send.lagre")).halign(gtk::Align::Start).css_classes(["pill"]).sensitive(!opptatt).build();
    if har_noekkel {
        lagre.add_css_class("suggested-action");
    }
    let (u, m) = (ui.clone(), mappe.to_path_buf());
    lagre.connect_clicked(move |_| {
        let (k, kid) = {
            let s = u.sendes.borrow();
            (s.klient_id.clone(), s.kid.clone())
        };
        let r = kjernen::lagre_klient(&m, &k, &kid);
        u.sendes.borrow_mut().oppsett_svar = Some(match r {
            Ok(t) => (t, false),
            Err(t) => (t, true),
        });
        u.oppdater();
    });
    kort.append(&lagre);
}

/// Test eller produksjon. Til produksjon spør Ekorn først: det krever en egen klient, og
/// porten med organisasjonsnummeret gjelder fortsatt for hver sending.
fn miljovalg(ui: &Rc<Ui>, mappe: &Path, miljo: Miljo, opptatt: bool) -> gtk::Box {
    let rad = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let (ledetekst, test, prod) = kjernen::miljovalg();
    rad.append(&etikett(&ledetekst, &["dim-label"]));
    let valg = gtk::DropDown::from_strings(&[test.as_str(), prod.as_str()]);
    valg.set_selected(if miljo == Miljo::Prod { 1 } else { 0 });
    valg.set_sensitive(!opptatt);
    let (u, m) = (ui.clone(), mappe.to_path_buf());
    valg.connect_selected_notify(move |v| {
        let ny = if v.selected() == 1 { Miljo::Prod } else { Miljo::Test };
        if ny == miljo {
            return;
        }
        let bytt = {
            let (u, m) = (u.clone(), m.clone());
            move || {
                let r = kjernen::bytt_miljo(&m, ny);
                let _ = logg::foer_svar(&u.rot, "maskinporten", None, &r);
                u.sendes.borrow_mut().oppsett_svar = Some(match r {
                    Ok(t) => (t, false),
                    Err(t) => (t, true),
                });
                u.oppdater();
            }
        };
        if ny == Miljo::Test {
            bytt();
            return;
        }
        let (tittel, tekst, knapp) = kjernen::til_produksjon_spoersmaal();
        let d = adw::AlertDialog::new(Some(&tittel), Some(&tekst));
        d.add_response("nei", &t("felles.avbryt"));
        d.add_response("ja", &knapp);
        d.set_response_appearance("ja", adw::ResponseAppearance::Destructive);
        d.set_default_response(Some("nei"));
        let (v, u2) = (v.clone(), u.clone());
        d.connect_response(None, move |_, svar| {
            if svar == "ja" {
                bytt();
            } else {
                v.set_selected(0);
                u2.oppdater();
            }
        });
        d.present(Some(&u.win));
    });
    rad.append(&valg);
    rad
}

fn oppsett_kort(ui: &Rc<Ui>, mappe: &Path, oppsatt: &Oppsett, opptatt: bool) -> gtk::Box {
    let kort = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(luft(8)).css_classes(["card", "kort"]).build();
    let hode = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let navn = etikett(&t("send.maskinporten"), &["section"]);
    navn.set_hexpand(true);
    hode.append(&navn);
    let (status, klasse) = match oppsatt {
        Oppsett::Klar { .. } => (t("send.maskinporten.klar"), "success"),
        _ => (t("send.maskinporten.mangler"), "warning"),
    };
    hode.append(&gtk::Label::builder().label(status).valign(gtk::Align::Start).css_classes(["caption", klasse]).build());
    kort.append(&hode);

    let offentlig = kort_sti(&mappe.join(oppsett::OFFENTLIGFIL));
    match oppsatt {
        Oppsett::Klar { klient_id, miljo } => {
            kort.append(&etikett(&tf("send.maskinporten.oppsatt", &[("klient", klient_id), ("miljo", &miljo.vist())]), &[]));
            kort.append(&miljovalg(ui, mappe, *miljo, opptatt));
            let endre = gtk::Expander::builder().label(kjernen::endre_klient()).build();
            let indre = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(luft(8)).margin_top(8).build();
            klientfelt(ui, mappe, opptatt, true, &indre);
            endre.set_child(Some(&indre));
            kort.append(&endre);
            kort.append(&etikett(&tf("send.maskinporten.filer", &[("mappe", &kort_sti(mappe))]), &["caption", "dim-label"]));
        }
        _ => {
            kort.append(&etikett(&t("send.maskinporten.hva"), &[]));
            let har_noekkel = *oppsatt != Oppsett::IngenNoekkel;
            // Steg 1: nøkkelen.
            kort.append(&etikett(&tf("send.steg.noekkel", &[("mappe", &kort_sti(mappe))]), &[]));
            if har_noekkel {
                kort.append(&etikett(&format!("✓ {}", tf("send.maskinporten.noekkel_finnes", &[("fil", &offentlig)])), &["caption", "ferdig"]));
            } else {
                let lag = framhev(gtk::Button::builder().label(t("send.lag_noekkel")).halign(gtk::Align::Start).css_classes(["pill"]).sensitive(!opptatt).build());
                let (u, m) = (ui.clone(), mappe.to_path_buf());
                lag.connect_clicked(move |_| {
                    let r = kjernen::lag_noekkel(&m);
                    let _ = logg::foer_svar(&u.rot, "maskinporten", None, &r);
                    u.sendes.borrow_mut().oppsett_svar = Some(match r {
                        Ok(t) => (t, false),
                        Err(t) => (t, true),
                    });
                    u.oppdater();
                });
                kort.append(&lag);
            }
            // Steg 2: klienten hos Digdir.
            kort.append(&etikett(&t("send.steg.klient"), &[]));
            kort.append(&etikett(&tf("send.maskinporten.last_opp", &[("fil", &offentlig)]), &["caption", "dim-label"]));
            // Steg 3: klient-ID og kid.
            kort.append(&etikett(&t("send.steg.id"), &[]));
            klientfelt(ui, mappe, opptatt, har_noekkel, &kort);
            if let Oppsett::Ufullstendig(grunn) = oppsatt {
                if har_noekkel && mappe.join(oppsett::OPPSETTFIL).exists() {
                    kort.append(&etikett(grunn, &["caption", "dim-label"]));
                }
            }
            kort.append(&etikett(&t("send.steg.proev"), &[]));
            kort.append(&etikett(&t("send.maskinporten.les_mer"), &["caption", "dim-label"]));
        }
    }
    let proev = gtk::Button::builder().label(t("send.proev")).tooltip_text(t("send.proev.hjelp")).halign(gtk::Align::Start).css_classes(["pill"]).sensitive(!opptatt && matches!(oppsatt, Oppsett::Klar { .. })).build();
    let u = ui.clone();
    proev.connect_clicked(move |_| proev_innlogging(&u));
    kort.append(&proev);
    if let Some((tekst, feil)) = &ui.sendes.borrow().oppsett_svar {
        kort.append(&melding(tekst, *feil));
    }
    kort
}

fn rad(ui: &Rc<Ui>, aar: i32, hva: Hva, miljo: Miljo, oppsatt: bool, opptatt: bool) -> gtk::Box {
    let kort = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(4).css_classes(["card", "valg"]).build();
    let klar = klar(&ui.rot, aar, hva, miljo);
    let status = status(&ui.rot, aar, hva, &ui.sendes.borrow().lokalt);
    let kv = match &status {
        Status::Sendt(k) | Status::SendtMenEndret(k) => Some(k.clone()),
        _ => None,
    };

    let hode = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let paa_ordentlig = matches!(&status, Status::Sendt(k) if k.miljo == Miljo::Prod);
    let navn = etikett(&format!("{}  {}", if paa_ordentlig { "✓" } else { "○" }, uts(|u| hva.tittel(u))), &["navn"]);
    navn.set_hexpand(true);
    hode.append(&navn);
    let (merke, klasse) = uts(|u| kjernen::merke(&klar, &status, u));
    let klasse = if klasse == "dim" { "dim-label" } else { klasse };
    hode.append(&gtk::Label::builder().label(merke).valign(gtk::Align::Start).css_classes(["caption", klasse]).build());
    kort.append(&hode);
    kort.append(&etikett(&uts(|u| hva.til(u)), &["caption", "dim-label"]));

    if let Some(k) = &kv {
        let linje = uts(|u| kjernen::kvitteringslinje(hva, k, u));
        kort.append(&etikett(&linje, &["caption", if paa_ordentlig { "ferdig" } else { "dim-label" }]));
    }

    let filene = match &klar {
        Klar::Ja { filer, .. } => filer.clone(),
        _ => filer(&ui.rot, aar, hva),
    };
    if !filene.is_empty() {
        kort.append(&etikett(&tf("send.filer", &[("aar", &aar.to_string())]), &["caption"]));
        for f in &filene {
            kort.append(&etikett(&format!("    {f}"), &["caption", "dim-label", "monospace"]));
        }
    }
    match &klar {
        Klar::Sperret(grunn) => kort.append(&etikett(&crate::uten_kommandoer(&uten_fnr(grunn)), &["caption", "warning"])),
        Klar::Kommer => kort.append(&etikett(&t("send.kommer.tekst"), &["caption", "dim-label"])),
        Klar::Ja { .. } if !oppsatt => kort.append(&etikett(&t("send.sett_opp_foerst"), &["caption", "dim-label"])),
        Klar::Ja { .. } => {}
    }

    match &status {
        // Eieren ser etter i Altinn og sier hva som står der. Ingenting sendes på nytt før det.
        Status::Usikker => {
            kort.append(&etikett(&t("send.usikker.tekst"), &["caption", "warning"]));
            let knapper = crate::flyt::Flyt::ny("knapper", 8);
            let innboks = gtk::Button::builder().label(t("send.aapne_innboks")).css_classes(["pill"]).build();
            let (u, url) = (ui.clone(), miljo.altinn_innboks());
            innboks.connect_clicked(move |_| aapne(&u, url));
            knapper.legg(&innboks);
            for (navn, ligger_der) in [(t("send.ligger_der"), true), (t("send.ligger_ikke_der"), false)] {
                let k = gtk::Button::builder().label(navn).css_classes(["pill"]).sensitive(!opptatt).build();
                let u = ui.clone();
                k.connect_clicked(move |_| {
                    let linjer = match avklar_usikker(&u.rot, aar, hva, ligger_der) {
                        Ok(l) => l.into_iter().map(|l| (l, false)).collect(),
                        Err(e) => vec![(e, true)],
                    };
                    u.sendes.borrow_mut().logg = linjer;
                    u.oppdater();
                });
                knapper.legg(&k);
            }
            kort.append(&knapper);
        }
        Status::Sender => {}
        _ if klar == Klar::Kommer => {}
        _ if !kan_sendes_igjen(hva, &status) => kort.append(&etikett(&t("send.rettes_i_altinn"), &["caption", "dim-label"])),
        _ => {
            let knapp = gtk::Button::builder().label(if kv.is_some() { t("send.knapp.igjen") } else { t("send.knapp") }).halign(gtk::Align::Start).margin_top(6).css_classes(["pill"]).build();
            let kan = matches!(klar, Klar::Ja { .. }) && oppsatt && !opptatt;
            knapp.set_sensitive(kan);
            if kan && kv.is_none() {
                knapp.add_css_class("suggested-action");
            }
            if let Klar::Ja { org, filer, avtrykk } = klar {
                let u = ui.clone();
                knapp.connect_clicked(move |_| spoer_og_send(&u, aar, hva, miljo, &org, &filer, &avtrykk));
            }
            kort.append(&knapp);
        }
    }
    if hva == Hva::Aarsregnskap && matches!(status, Status::Sendt(_)) && ui.sendes.borrow().innboks.is_none() {
        kort.append(&signer(ui, kv.as_ref().map_or(miljo, |k| k.miljo).altinn_innboks()));
    }
    kort
}

/// Bekreftelsen: i testmiljøet skrives `send`, i produksjon organisasjonsnummeret.
fn spoer_og_send(ui: &Rc<Ui>, aar: i32, hva: Hva, miljo: Miljo, org: &str, filer: &[String], sett: &str) {
    let b = uts(|u| kjernen::bekreftelse(aar, hva, miljo, org, filer, u));
    let felt = gtk::Entry::builder().placeholder_text(b.felt.as_str()).activates_default(true).build();
    let dialog = adw::AlertDialog::new(Some(&b.tittel), Some(&b.tekst));
    dialog.set_extra_child(Some(&felt));
    dialog.add_responses(&[("avbryt", &t("felles.avbryt")), ("send", &b.knapp)]);
    dialog.set_response_appearance("send", if b.ekte { adw::ResponseAppearance::Destructive } else { adw::ResponseAppearance::Suggested });
    dialog.set_response_enabled("send", false);
    dialog.set_default_response(Some("send"));
    dialog.set_close_response("avbryt");
    let (d, org, sett) = (dialog.clone(), org.to_string(), sett.to_string());
    let org2 = org.clone();
    felt.connect_changed(move |e| d.set_response_enabled("send", bekreftet(miljo, &org2, &e.text())));
    let u = ui.clone();
    dialog.connect_response(None, move |_, svar| {
        if svar == "send" && bekreftet(miljo, &org, &felt.text()) {
            start_sending(&u, aar, hva, felt.text().to_string(), sett.clone());
        }
    });
    dialog.present(Some(&ui.win));
}

/// For skjermbilder, bare med den falske transporten: siden åpnet midt i en sending
/// (`EKORN_SKJERM=send-prove:<år>`), eller med et svar som ikke kom fram (`send-usikker:<år>`).
pub fn proevesend(ui: &Rc<Ui>, aar: i32, usikker: bool) {
    #[cfg(feature = "falsk-transport")]
    {
        PROEVE_USIKKER.store(usikker, std::sync::atomic::Ordering::Relaxed);
        let sett = match oppsett::les(&oppsett::mappe()).map(|(_, miljo)| uts(|u| kjernen::klar(&ui.rot, aar, Hva::Aksjonaerregister, miljo, u))) {
            Ok(Klar::Ja { avtrykk, .. }) => avtrykk,
            _ => String::new(),
        };
        start_sending(ui, aar, Hva::Aksjonaerregister, "send".into(), sett);
    }
    let _ = (ui, aar, usikker);
}
