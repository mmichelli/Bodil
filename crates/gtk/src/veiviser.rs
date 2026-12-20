//! Veiviseren som skjerm: de samme spørsmålene som `ekorn foer`, ett om gangen. Skjermen
//! tegner bare det kjernen gir, og lagrer ingenting selv.

use std::rc::Rc;

use adw::prelude::*;
use ekorn_core::kjerne::{self, Svarutfall};
use ekorn_core::regnskap::kr;
use ekorn_core::veiviser::{Felt, Feltslag, Spoersmaal, Veiviser};
use ekorn_core::{i_dag, laas, logg, tr};
use gtk::gio;

use crate::deler::{alle_aar, etikett, framhev, luft, med_tast, melding, overskrift, pille, tittel};
use crate::utseende::uts;
use crate::{t, tf, Skjerm, Ui};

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

/// Fører det som skjedde i loggen og viser det øverst.
fn kvitter(ui: &Rc<Ui>, resultat: Result<String, String>) {
    let _ = logg::foer_svar(&ui.rot, "foer", Some(ui.aar.get()), &resultat);
    *ui.kvittering.borrow_mut() = Some(match resultat {
        Ok(t) => (t, false),
        Err(t) => (t, true),
    });
    ui.veiviser.til_toppen();
    ui.oppdater();
}

fn angreknapp(ui: &Rc<Ui>, id: Option<String>, tekst: &str) -> gtk::Button {
    let k = pille(tekst, &t("veiviser.angre.hjelp"));
    let u = ui.clone();
    k.connect_clicked(move |_| {
        // Spørsmålets tittel, ikke id-en, i beskjeden: id-en sier ingenting til eieren.
        let titler: Vec<(String, String)> = kjerne::veiviser_naa(&u.rot, u.aar.get()).map(|vv| vv.ferdige.into_iter().map(|f| (f.id, f.tittel)).collect()).unwrap_or_default();
        let r = kjerne::veiviser_angre(&u.rot, u.aar.get(), id.as_deref()).map(|angret| match angret {
            Some(id) => {
                let hva = titler.iter().find(|(i, _)| *i == id).map_or(id, |(_, t)| t.clone());
                tr!("Angret: svaret på «{hva}» er tatt tilbake. Spørsmålet stilles på nytt.", hva)
            }
            None => tr!("Det er ingen svar å angre. Ingenting er endret."),
        });
        kvitter(&u, r);
    });
    k
}

/// «Angre forrige svar», med tasten sin. Tasten trykker på denne knappen.
fn angre_forrige(ui: &Rc<Ui>) -> gtk::Button {
    let k = med_tast(angreknapp(ui, None, &t("veiviser.angre")), "angre");
    *ui.angreknapp.borrow_mut() = Some(k.clone());
    k
}

/// Knappen til en annen skjerm for det samme året.
fn til(ui: &Rc<Ui>, skjerm: Skjerm, navn: &str, hjelp: &str) -> gtk::Button {
    let k = pille(navn, hjelp);
    let u = ui.clone();
    k.connect_clicked(move |_| u.vis(skjerm, u.aar.get()));
    k
}

pub fn tegn(ui: &Rc<Ui>) {
    let (rot, aar, side) = (&ui.rot, ui.aar.get(), &ui.veiviser);
    let aar_tekst = aar.to_string();
    side.toem();
    side.legg(&tittel(&tf("veiviser.tittel", &[("aar", &aar_tekst)])));
    let framdrift = gtk::ProgressBar::builder().hexpand(true).valign(gtk::Align::Center).build();
    let framtekst = etikett(&t("veiviser.undertittel"), &["dim-label"]);
    let topp = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    topp.append(&framtekst);
    topp.append(&framdrift);
    side.legg(&topp);
    if let Some((tekst, feil)) = &*ui.kvittering.borrow() {
        side.legg(&melding(tekst, *feil));
    }
    framdrift.set_visible(false);
    if laas::er_laast(rot, aar) {
        side.legg(&etikett(&tf("veiviser.laast.tittel", &[("aar", &aar_tekst)]), &["section"]));
        side.legg(&etikett(&t("veiviser.laast.tekst"), &[]));
        side.knapper(&[alle_aar()]);
        return;
    }
    if !rot.join(aar.to_string()).join("bankeksport.csv").exists() {
        tegn_bank(ui);
        return;
    }
    match kjerne::veiviser_naa(rot, aar) {
        Err(e) => {
            side.legg(&etikett(&t("veiviser.kan_ikke_starte"), &["section"]));
            side.legg(&melding(&e, true));
            side.knapper(&[alle_aar()]);
        }
        Ok(vv) => {
            let gjort = vv.ferdige.len();
            let alt = vv.steg_i_alt.max(gjort + usize::from(vv.neste.is_some()));
            framdrift.set_visible(true);
            framdrift.set_fraction(if alt == 0 { 0.0 } else { gjort as f64 / alt as f64 });
            framtekst.set_label(&format!("{} · {}", t("veiviser.undertittel"), tf("veiviser.framdrift", &[("gjort", &gjort.to_string()), ("alt", &alt.to_string())])));
            if let Some(grunn) = &vv.utenfor {
                tegn_utenfor(ui, &vv, grunn);
            } else if let Some(s) = &vv.neste {
                tegn_spoersmaal(ui, &vv, s);
            } else {
                tegn_ferdig(ui, &vv);
            }
            tegn_ferdige_steg(ui, &vv);
        }
    }
}

fn tegn_bank(ui: &Rc<Ui>) {
    let (aar, side) = (ui.aar.get().to_string(), &ui.veiviser);
    side.legg(&etikett(&t("veiviser.bank.tittel"), &["section"]));
    side.legg(&etikett(&tf("veiviser.bank.tekst", &[("aar", &aar)]), &[]));
    side.legg(&etikett(&t("veiviser.bank.lokalt"), &["dim-label"]));
    let velg = med_tast(framhev(pille(&t("veiviser.bank.velg"), "")), "svar");
    let u = ui.clone();
    velg.connect_clicked(move |_| {
        let filter = gtk::FileFilter::new();
        filter.set_name(Some(&t("veiviser.bank.filter")));
        filter.add_suffix("csv");
        filter.add_suffix("txt");
        let filtre = gio::ListStore::new::<gtk::FileFilter>();
        filtre.append(&filter);
        let dialog = gtk::FileDialog::builder().title(t("veiviser.bank.dialog")).modal(true).filters(&filtre).build();
        let u2 = u.clone();
        dialog.open(Some(&u.win), gio::Cancellable::NONE, move |valgt| {
            if let Some(sti) = valgt.ok().and_then(|f| f.path()) {
                let aar = u2.aar.get();
                let fil = sti.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                let r = kjerne::veiviser_hent_bank(&u2.rot, aar, &sti).map(|n| if n == 1 { tr!("1 linje er hentet fra {fil}.", fil, aar) } else { tr!("{n} linjer er hentet fra {fil}.", n, fil, aar) });
                kvitter(&u2, r);
            }
        });
    });
    *ui.svarknapp.borrow_mut() = Some(velg.clone());
    side.knapper(&[alle_aar(), velg]);
}

fn tegn_utenfor(ui: &Rc<Ui>, vv: &Veiviser, grunn: &str) {
    let side = &ui.veiviser;
    side.legg(&etikett(&tr!("{aar} kan ikke føres med Ekorn slik det står", aar = ui.aar.get()), &["section", "warning"]));
    side.legg(&etikett(grunn, &[]));
    let mut knapper = vec![alle_aar()];
    if let Some(id) = &vv.utenfor_svar {
        knapper.push(framhev(angreknapp(ui, Some(id.clone()), &t("veiviser.ta_tilbake"))));
    }
    side.knapper(&knapper);
}

fn tegn_spoersmaal(ui: &Rc<Ui>, vv: &Veiviser, s: &Spoersmaal) {
    let side = &ui.veiviser;
    let hode = overskrift(&s.tittel);
    hode.set_margin_top(luft(8));
    side.legg(&hode);
    side.legg(&etikett(&s.tekst, &["section"]));
    for h in &s.hjelp {
        side.legg(&etikett(h, &["dim-label"]));
    }
    if !s.lov.is_empty() {
        side.legg(&etikett(&tf("veiviser.lov", &[("lov", &s.lov.join(", "))]), &["caption", "dim-label"]));
    }

    let feil = melding("", true);
    feil.set_visible(false);
    if let Some(f) = &s.feil {
        feil.set_label(f);
        feil.set_visible(true);
    }

    let svarknapp = med_tast(framhev(pille(&t("veiviser.svar"), &t("veiviser.svar.hjelp"))), "svar");
    svarknapp.set_sensitive(false);
    let liste = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(luft(8)).build();
    let mut rader: Vec<Valgrad> = Vec::new();
    let mut gruppe: Option<gtk::CheckButton> = None;
    for valg in &s.valg {
        let kort = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(4).css_classes(["card", "valg"]).build();
        let knapp = gtk::CheckButton::new();
        // Teksten brytes over flere linjer i den smale kolonnen.
        let navn = etikett(&valg.tekst, &["navn"]);
        knapp.set_child(Some(&navn));
        if let Some(g) = &gruppe {
            knapp.set_group(Some(g));
        } else {
            gruppe = Some(knapp.clone());
        }
        kort.append(&knapp);
        let forklaring = etikett(&valg.forklaring, &["dim-label"]);
        forklaring.set_margin_start(28);
        kort.append(&forklaring);
        // Advarslene på et valg er Ekorns egne, og står alltid.
        if valg.utenfor {
            let l = etikett(&tr!("Velger du dette, stopper veiviseren: det er utenfor det Ekorn kan føre, og en regnskapsfører må føre året."), &["caption", "warning"]);
            l.set_margin_start(28);
            kort.append(&l);
        }
        if let Some(grunn) = &valg.sperret {
            knapp.set_sensitive(false);
            let l = etikett(&tr!("Kan ikke velges: {grunn}", grunn), &["caption", "warning"]);
            l.set_margin_start(28);
            kort.append(&l);
        }
        let feltboks = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(6).margin_start(28).margin_top(6).visible(false).build();
        let mut felt = Vec::new();
        for f in &valg.felt {
            let ledetekst = match (&f.slag, f.valgfritt) {
                (Feltslag::Belop, true) => tf("veiviser.felt.belop_valgfritt", &[("ledetekst", &f.ledetekst)]),
                (Feltslag::Belop, false) => tf("veiviser.felt.belop", &[("ledetekst", &f.ledetekst)]),
                (Feltslag::Dato, _) => tf("veiviser.felt.dato", &[("ledetekst", &f.ledetekst)]),
                (_, true) => tf("veiviser.felt.valgfritt", &[("ledetekst", &f.ledetekst)]),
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
    side.legg(&liste);
    side.legg(&feil);

    let (u, s2) = (ui.clone(), s.clone());
    svarknapp.connect_clicked(move |_| {
        let Some(rad) = rader.iter().find(|r| r.knapp.is_active()) else { return };
        // Hvert felt kontrolleres før noe sendes, så en skrivefeil vises ved feltet.
        let verdier: Vec<(String, String)> = rad.felt.iter().map(|(f, w)| (f.id.clone(), w.verdi())).collect();
        for ((f, _), (_, verdi)) in rad.felt.iter().zip(&verdier) {
            if let Err(e) = ekorn_core::veiviser::kontroller_felt(f, verdi) {
                feil.set_label(&format!("{}: {e}", f.ledetekst));
                feil.set_visible(true);
                return;
            }
        }
        let felt: Vec<(&str, &str)> = verdier.iter().filter(|(_, v)| !v.is_empty()).map(|(k, v)| (k.as_str(), v.as_str())).collect();
        match kjerne::veiviser_svar(&u.rot, u.aar.get(), &s2, &rad.id, &felt) {
            Ok(Svarutfall::Lagret(_)) => {
                let valgt = s2.valg.iter().find(|x| x.id == rad.id).map(|x| x.tekst.clone()).unwrap_or_default();
                let med = if verdier.iter().any(|(_, v)| !v.is_empty()) { format!(" ({})", verdier.iter().filter(|(_, v)| !v.is_empty()).map(|(k, v)| format!("{k}: {v}")).collect::<Vec<_>>().join(", ")) } else { String::new() };
                kvitter(&u, Ok(tr!("Lagret: «{sporsmal}» er besvart med «{valgt}»{med}.", sporsmal = s2.tittel, valgt, med)));
            }
            // Et svar som ikke kan brukes lagres ikke, og skjemaet står som det var.
            Ok(Svarutfall::Avvist(grunn)) => {
                feil.set_label(&tr!("Svaret er ikke lagret. {grunn}", grunn));
                feil.set_visible(true);
            }
            Err(e) => kvitter(&u, Err(e)),
        }
    });
    side.legg(&etikett(&t("veiviser.lagres"), &["caption", "dim-label"]));
    let mut knapper = vec![alle_aar()];
    // «Angre forrige svar» tar tilbake svaret rett før spørsmålet som vises, så det er det
    // spørsmålet som kommer igjen. Svar lenger ute i fila (etter et svar som er tatt
    // tilbake) blir stående. Knappen står under skjemaet, ikke ved siden av «Svar».
    if let Some(forrige) = vv.ferdige.iter().rev().find(|f| !f.automatisk) {
        let k = med_tast(angreknapp(ui, Some(forrige.id.clone()), &t("veiviser.angre")), "angre");
        k.add_css_class("flat");
        k.set_halign(gtk::Align::Start);
        k.set_tooltip_text(Some(&tr!("Tar tilbake svaret på «{tittel}», så det spørsmålet stilles på nytt.", tittel = forrige.tittel)));
        *ui.angreknapp.borrow_mut() = Some(k.clone());
        side.legg(&k);
    }
    *ui.svarknapp.borrow_mut() = Some(svarknapp.clone());
    knapper.push(svarknapp);
    side.knapper(&knapper);
}

fn tegn_ferdig(ui: &Rc<Ui>, vv: &Veiviser) {
    let (rot, aar, side) = (&ui.rot, ui.aar.get(), &ui.veiviser);
    let aar_tekst = aar.to_string();
    let sti = rot.join(aar.to_string()).join("regnskap.md");
    let skrevet = std::fs::read_to_string(&sti).ok();
    let i_takt = skrevet.as_deref().is_some_and(|md| kjerne::veiviser_avvik(rot, aar, md).is_none());

    let hode = etikett(&if i_takt { t("veiviser.skrevet.tittel") } else { t("veiviser.besvart.tittel") }, &["section"]);
    hode.set_margin_top(luft(8));
    side.legg(&hode);
    side.legg(&etikett(&if i_takt { tf("veiviser.skrevet.tekst", &[("aar", &aar_tekst)]) } else { tf("veiviser.besvart.tekst", &[("aar", &aar_tekst)]) }, &[]));

    let tall = gtk::Grid::builder().column_spacing(24).row_spacing(4).css_classes(["card", "valg"]).build();
    for (i, (navn, verdi)) in vv.noekkeltall.iter().enumerate() {
        tall.attach(&etikett(navn, &[]), 0, i as i32, 1, 1);
        tall.attach(&gtk::Label::builder().label(kr(*verdi)).xalign(1.0).hexpand(true).css_classes(["numeric"]).build(), 1, i as i32, 1, 1);
    }
    side.legg(&tall);

    // Flagg og merknader er Ekorns egne, og står alltid.
    let flagg: Vec<&String> = vv.ferdige.iter().filter_map(|f| f.flagg.as_ref()).collect();
    if !flagg.is_empty() {
        side.legg(&overskrift(&tr!("Merk særlig")));
        for f in flagg {
            // Bare merket har varselfargen: en hel avsnitt i farge er tungt å lese.
            let rad = gtk::Box::new(gtk::Orientation::Horizontal, 8);
            rad.append(&gtk::Label::builder().label("●").valign(gtk::Align::Start).css_classes(["warning", "caption"]).margin_top(5).build());
            let tekst = etikett(&crate::uten_kommandoer(f), &[]);
            tekst.set_hexpand(true);
            rad.append(&tekst);
            side.legg(&rad);
        }
    }
    if !vv.merknader.is_empty() {
        side.legg(&overskrift(&t("veiviser.merknader")));
        for m in &vv.merknader {
            side.legg(&etikett(&format!("•  {m}"), &[]));
        }
    }

    let mut knapper = vec![alle_aar(), angre_forrige(ui)];
    if !i_takt {
        let fremmed = skrevet.as_deref().is_some_and(|md| !md.contains("Ført med Ekorns veiviser"));
        let skriv = if fremmed {
            let k = pille(&tr!("Erstatt regnskapet som ligger der"), "");
            k.remove_css_class("flat");
            k.add_css_class("destructive-action");
            k
        } else {
            med_tast(framhev(pille(&t("veiviser.skriv"), &t("veiviser.skriv.hjelp"))), "svar")
        };
        let u = ui.clone();
        skriv.connect_clicked(move |_| {
            let aar = u.aar.get();
            let r = kjerne::veiviser_skriv(&u.rot, aar, fremmed, &i_dag().to_string()).and_then(|k| {
                let mut linjer = k.linjer;
                if k.avvik.is_empty() {
                    Ok(linjer.join("\n"))
                } else {
                    linjer.push(tr!("{n} avvik:", n = k.avvik.len()));
                    linjer.extend(k.avvik.iter().map(|a| format!("- {a}")));
                    Err(linjer.join("\n"))
                }
            });
            let gikk = r.is_ok();
            kvitter(&u, r);
            if gikk {
                tips_skrevet(&u, aar);
            }
        });
        if fremmed {
            side.legg(&etikett(&tr!("Det ligger allerede et regnskap for {aar} som ikke er ført med veiviseren. Det erstattes hvis du skriver regnskapet nå.", aar), &["warning"]));
        } else {
            *ui.svarknapp.borrow_mut() = Some(skriv.clone());
        }
        knapper.push(skriv);
    } else {
        tegn_gjenstaar(ui, vv);
        knapper.push(framhev(til(ui, Skjerm::Bilag, &t("kort.bilag"), &t("kort.bilag.hjelp"))));
    }
    side.knapper(&knapper);
}

/// Tipset etter at regnskapet er skrevet: bilagene er neste.
pub fn tips_skrevet(ui: &Rc<Ui>, aar: i32) {
    let u = ui.clone();
    ui.gi_tips(&t("tips.skrevet"), Some((&t("tips.skrevet.knapp"), Box::new(move || u.vis(Skjerm::Bilag, aar)))));
}

fn tegn_gjenstaar(ui: &Rc<Ui>, vv: &Veiviser) {
    let aar = ui.aar.get().to_string();
    let paakrevd = vv.bilag.iter().filter(|b| b.paakrevd).count();
    ui.veiviser.legg(&overskrift(&t("veiviser.gjenstaar")));
    for (i, linje) in [
        tf("veiviser.gjenstaar.bilag", &[("paakrevd", &paakrevd.to_string()), ("anbefalt", &(vv.bilag.len() - paakrevd).to_string())]),
        t("veiviser.gjenstaar.gjennomgang"),
        t("veiviser.gjenstaar.protokoll"),
        t("veiviser.gjenstaar.filer"),
        tf("veiviser.gjenstaar.laas", &[("aar", &aar)]),
    ]
    .iter()
    .enumerate()
    {
        ui.veiviser.legg(&etikett(&format!("{}.  {linje}", i + 1), &[]));
    }
}

/// Det som er gjort så langt, og hvorfor: det reglene avgjorde og det eieren svarte.
fn tegn_ferdige_steg(ui: &Rc<Ui>, vv: &Veiviser) {
    if vv.ferdige.is_empty() {
        return;
    }
    let boks = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(luft(10)).margin_top(8).build();
    for f in &vv.ferdige {
        let rad = gtk::Box::new(gtk::Orientation::Vertical, 1);
        rad.append(&etikett(&f.tittel, &["who"]));
        rad.append(&etikett(&f.utfall, &[]));
        rad.append(&etikett(&if f.automatisk { tf("veiviser.regel", &[("grunn", &f.grunn)]) } else { f.grunn.clone() }, &["caption", "dim-label"]));
        if let Some(fl) = &f.flagg {
            rad.append(&etikett(&crate::uten_kommandoer(fl), &["caption", "warning"]));
            // Et svar med et flagg kan tas tilbake herfra, ikke bare det siste.
            if !f.automatisk {
                let k = angreknapp(ui, Some(f.id.clone()), &t("veiviser.ta_tilbake"));
                k.set_halign(gtk::Align::Start);
                rad.append(&k);
            }
        }
        boks.append(&rad);
    }
    let aapen = uts(|u| u.done_open) || vv.neste.is_none() && vv.utenfor.is_none();
    let ekspander = gtk::Expander::builder().label(tf("veiviser.ferdige", &[("n", &vv.ferdige.len().to_string())])).child(&boks).margin_top(12).expanded(aapen).build();
    ui.veiviser.legg(&gtk::Separator::new(gtk::Orientation::Horizontal));
    ui.veiviser.legg(&ekspander);
}
