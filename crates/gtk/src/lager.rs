//! «Lagring»: hvor kopiene av regnskapet ligger, om de er i orden, og hva eieren gjør nå.
//! Første gang i høyst tre steg (velg hvor, prøv det, lag den første kopien). Alt som tar tid
//! (prøve, kopiere, kontrollere, hente tilbake) kjører i en egen tråd, så vinduet svarer.
//! All logikk bor i `ekorn_core::lager`.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use adw::prelude::*;
use ekorn_core::lager::{self, Farge, Hemmelig, Oppsett, Plass, Slag, Steg};
use ekorn_core::{i_dag, sikre, tr};
use gtk::{gio, glib};

use crate::deler::{etikett, melding, overskrift};
use crate::Ui;

/// Landene i lista, Norge først. Ekorn foreslår bare Norge.
const LAND: [&str; 6] = ["NO", "SE", "DK", "FI", "IS", "DE"];

struct Lagring {
    ui: Rc<Ui>,
    rot: PathBuf,
    oppsett: Oppsett,
    dialog: adw::Dialog,
    innhold: gtk::Box,
    spinner: gtk::Spinner,
    melding: RefCell<Option<(String, bool)>>,
    /// Hvilken måte å legge til på som er åpen: "kode", "s3" eller ingen.
    skjema: RefCell<Option<&'static str>>,
    /// Det standardstedet sa om seg selv, når eieren har spurt: adressen og svaret.
    standard: RefCell<Option<(String, lager::paamelding::Om)>>,
}

/// Åpner «Lagring».
pub fn aapne(ui: &Rc<Ui>) {
    let innhold = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(14).margin_top(18).margin_bottom(24).margin_start(24).margin_end(24).build();
    let rull = gtk::ScrolledWindow::builder().child(&innhold).hscrollbar_policy(gtk::PolicyType::Never).vexpand(true).build();
    let hode = adw::HeaderBar::new();
    let spinner = gtk::Spinner::new();
    hode.pack_end(&spinner);
    let visning = adw::ToolbarView::new();
    visning.add_top_bar(&hode);
    visning.set_content(Some(&rull));
    let dialog = adw::Dialog::builder().title(tr!("Lagring")).content_width(620).content_height(720).child(&visning).build();
    let side = Rc::new(Lagring { ui: ui.clone(), rot: ui.rot.clone(), oppsett: Oppsett::fra_miljo(), dialog, innhold, spinner, melding: RefCell::default(), skjema: RefCell::default(), standard: RefCell::default() });
    side.tegn();
    side.dialog.present(Some(&ui.win));
    // Skjermbildekroken: EKORN_SKJERM=lagring-standard spør standardstedet med en gang.
    if std::env::var("EKORN_SKJERM").is_ok_and(|s| s == "lagring-standard") {
        if let Some(adresse) = lager::paamelding::adresse() {
            side.spor_standard(adresse);
        }
    }
}

fn knapp(tekst: &str, framhevet: bool) -> gtk::Button {
    let b = gtk::Button::builder().label(tekst).css_classes(["pill"]).halign(gtk::Align::Start).build();
    if framhevet {
        b.add_css_class("suggested-action");
    }
    b
}

fn rad() -> gtk::Box {
    gtk::Box::builder().spacing(8).build()
}

fn landvalg() -> gtk::DropDown {
    let navn: Vec<String> = LAND.iter().map(|k| lager::landnavn(k)).collect();
    let navn: Vec<&str> = navn.iter().map(String::as_str).collect();
    gtk::DropDown::from_strings(&navn)
}

impl Lagring {
    /// Viser en melding. Kommandoene fra terminalen står ikke i vinduet: her er det knapper.
    fn meld(self: &Rc<Self>, tekst: String, feil: bool) {
        let tekst = tekst.lines().map(crate::uten_kommandoer).collect::<Vec<_>>().join("\n");
        *self.melding.borrow_mut() = Some((tekst, feil));
        self.tegn();
    }

    fn meld_resultat(self: &Rc<Self>, r: Result<Vec<String>, String>) {
        let _ = ekorn_core::logg::foer_svar(&self.rot, "lager", None, &r.clone().map(|l| l.join("\n")));
        self.foer_detaljer();
        match r {
            Ok(l) => self.meld(l.join("\n"), false),
            Err(e) => self.meld(e, true),
        }
    }

    /// Feilene fra forbindelsen ordrett, som ikke vises, føres i loggen for seg.
    fn foer_detaljer(&self) {
        let d = lager::ta_detaljer();
        if !d.is_empty() {
            let _ = ekorn_core::logg::foer(&self.rot, "lager-detaljer", None, &ekorn_core::logg::Utfall::Ok, &d, &[]);
        }
    }

    /// Kjører arbeid i en egen tråd, og `ferdig` i vinduet etterpå.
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
                Err(_) => s.meld(tr!("Arbeidet stoppet uventet. Ingenting er tapt: originalen ligger på maskinen din. Prøv igjen."), true),
            }
        });
    }

    fn proev(self: &Rc<Self>, navn: String) {
        let (rot, oppsett) = (self.rot.clone(), self.oppsett.clone());
        self.bak(
            move || {
                // Uten nøkkel kan ingenting prøves: den lages først, én gang.
                if !oppsett.nokkel.exists() {
                    sikre::ny_nokkel(&rot, &i_dag().to_string())?;
                }
                lager::proev_navn(&rot, &oppsett, &navn, &i_dag().to_string()).map(|l| vec![l])
            },
            |s, r| s.meld_resultat(r),
        );
    }

    fn sikre(self: &Rc<Self>, aar: i32) {
        let (rot, oppsett) = (self.rot.clone(), self.oppsett.clone());
        self.bak(move || lager::sikre(&rot, &oppsett, aar, &i_dag().to_string()), |s, r| {
            s.meld_resultat(r);
            s.ui.oppdater();
        });
    }

    fn kontroller(self: &Rc<Self>) {
        let (rot, oppsett) = (self.rot.clone(), self.oppsett.clone());
        self.bak(
            move || {
                lager::kontroller(&rot, &oppsett, &i_dag().to_string()).map(|r| {
                    let mut l = Vec::new();
                    if r.kontrollert == 0 && r.funn.is_empty() {
                        // Ingen år er kopiert ennå: linjene sier det.
                    } else if r.funn.is_empty() {
                        l.push(tr!("Årskontrollen fant ingenting galt."));
                    } else {
                        l.extend(r.funn.iter().map(|f| format!("• {f}")));
                    }
                    l.extend(r.linjer);
                    l
                })
            },
            |s, r| s.meld_resultat(r),
        );
    }

    fn hent_tilbake(self: &Rc<Self>, aar: i32) {
        let (rot, oppsett) = (self.rot.clone(), self.oppsett.clone());
        self.bak(move || lager::hent_tilbake(&rot, &oppsett, aar), move |s, r| match r {
            Ok((mappe, filer, fra)) => {
                let tittel = tr!("{aar} kan hentes tilbake", aar);
                let tekst = format!(
                    "{}\n\n{}",
                    tr!("Ekorn hentet kopien fra {fra}, låste den opp og la filene i {mappe}. Ingenting i regnskapsmappa er endret.", fra, mappe = crate::kort_sti(&mappe)),
                    filer.join("\n")
                );
                let d = adw::AlertDialog::new(Some(&tittel), Some(&tekst));
                d.add_response("ok", &tr!("Lukk"));
                d.present(Some(&s.dialog));
            }
            Err(e) => {
                s.foer_detaljer();
                s.meld(e.vindu(), true)
            }
        });
    }

    fn legg_til(self: &Rc<Self>, plass: Plass, hemmelig: Option<Hemmelig>) {
        let (rot, oppsett, navn) = (self.rot.clone(), self.oppsett.clone(), plass.navn.clone());
        let r = lager::legg_til(&rot, &oppsett, plass, hemmelig, &i_dag().to_string());
        *self.skjema.borrow_mut() = None;
        match r {
            Ok(l) => {
                self.meld(l.join("\n"), false);
                // Prøv det med en gang.
                self.proev(navn);
            }
            Err(e) => self.meld(e, true),
        }
    }

    /// Spør et åpent lagringssted hvem det er. Ingenting om selskapet sendes, og ingenting
    /// legges til før eieren har sett svaret og valgt det.
    fn spor_standard(self: &Rc<Self>, adresse: String) {
        let a = adresse.clone();
        self.bak(
            move || lager::paamelding::om(&a, &lager::s3::Nett::default()),
            move |s, r| match r {
                Ok(om) => {
                    *s.standard.borrow_mut() = Some((adresse, om));
                    *s.skjema.borrow_mut() = Some("standard");
                    *s.melding.borrow_mut() = None;
                    s.tegn();
                }
                Err(e) => s.meld(e, true),
            },
        );
    }

    /// Ber om plassen og blir med, og prøver stedet med en gang.
    fn ta_plass(self: &Rc<Self>, adresse: String) {
        let (rot, oppsett) = (self.rot.clone(), self.oppsett.clone());
        *self.skjema.borrow_mut() = None;
        *self.standard.borrow_mut() = None;
        self.bak(
            move || {
                // Uten nøkkel kan ingenting prøves: den lages først, én gang.
                if !oppsett.nokkel.exists() {
                    sikre::ny_nokkel(&rot, &i_dag().to_string())?;
                }
                let linjer = lager::paamelding::bli_med(&rot, &oppsett, &adresse, &lager::s3::Nett::default(), &i_dag().to_string())?;
                let navn = lager::Konfig::les(&oppsett).ok().and_then(|k| k.plasser.last().map(|p| p.navn.clone()));
                Ok((linjer, navn))
            },
            |s, r: Result<(Vec<String>, Option<String>), String>| match r {
                Ok((linjer, navn)) => {
                    s.meld_resultat(Ok(linjer));
                    if let Some(navn) = navn {
                        s.proev(navn);
                    }
                }
                Err(e) => s.meld_resultat(Err(e)),
            },
        );
    }

    fn velg_mappe(self: &Rc<Self>, land: &'static str) {
        let dialog = gtk::FileDialog::builder().title(tr!("Velg mappa kopiene skal ligge i")).modal(true).build();
        let s = self.clone();
        dialog.select_folder(Some(&self.ui.win), gio::Cancellable::NONE, move |valgt| {
            if let Some(sti) = valgt.ok().and_then(|f| f.path()) {
                let navn = lager::foreslaa_navn(&sti.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default());
                s.legg_til(Plass { navn, slag: Slag::Mappe { sti }, land: land.into(), drift: String::new() }, None);
            }
        });
    }

    /// De tre måtene å legge til et lagringssted på.
    fn valg_for_sted(self: &Rc<Self>) -> gtk::Box {
        let boks = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(10).build();
        let aapent = *self.skjema.borrow();
        // Én ting om gangen: enten lista over måtene, eller den ene som er valgt.
        if aapent.is_none() {
            let liste = adw::PreferencesGroup::new();
            let valg = |tittel: String, under: String, gjor: Box<dyn Fn(&Rc<Self>)>| {
                let r = adw::ActionRow::builder().title(tittel).subtitle(under).activatable(true).build();
                r.add_suffix(&gtk::Image::from_icon_name("go-next-symbolic"));
                let s = self.clone();
                r.connect_activated(move |_| gjor(&s));
                liste.add(&r);
            };
            let aapne = |hva: &'static str| -> Box<dyn Fn(&Rc<Self>)> {
                Box::new(move |s| {
                    *s.skjema.borrow_mut() = Some(hva);
                    *s.melding.borrow_mut() = None;
                    s.tegn();
                })
            };
            // Standardstedet først, når denne utgaven av Ekorn har ett: da trengs ingen kode.
            // Har eieren det allerede, tilbys det ikke en gang til.
            let har_standard = lager::Konfig::les(&self.oppsett).map(|k| k.standard.is_some()).unwrap_or(false);
            if let Some(adresse) = lager::paamelding::adresse().filter(|_| !har_standard) {
                valg(tr!("Forrådet"), tr!("Ekorns eget lagringssted. Gratis og uten konto. Du ser hvem som driver det, før du velger."), Box::new(move |s| s.spor_standard(adresse.clone())));
            }
            valg(tr!("En invitasjon"), tr!("En kode eller en adresse fra noen som driver et lagringssted."), aapne("kode"));
            valg(tr!("En mappe"), tr!("En USB-disk, en NAS, eller en mappe Jottacloud eller Syncthing speiler."), aapne("mappe"));
            valg(tr!("S3-lagring"), tr!("Lagring du leier hos en leverandør i Norge. For deg som kjenner S3."), aapne("s3"));
            boks.append(&liste);
            // Hva de tre kan være, sagt med ting folk har.
            let hjelp = if har_standard {
                tr!("Forrådet tar sin egen sikkerhetskopi, så du har det du trenger. Flere steder er valgfritt.")
            } else {
                tr!("Tre steder kan for eksempel være ett på nett, en USB-disk hjemme og en mappe en skytjeneste speiler.")
            };
            boks.append(&etikett(&hjelp, &["caption", "dim-label"]));
            return boks;
        }
        let tilbake = gtk::Button::builder().label(tr!("‹ Velg en annen måte")).css_classes(["flat", "lenke"]).halign(gtk::Align::Start).build();
        let s = self.clone();
        tilbake.connect_clicked(move |_| {
            *s.skjema.borrow_mut() = None;
            *s.standard.borrow_mut() = None;
            s.tegn();
        });
        boks.append(&tilbake);

        match *self.skjema.borrow() {
            Some("kode") => {
                let felt = gtk::PasswordEntry::builder().placeholder_text("ekorn-lager:…").show_peek_icon(false).hexpand(true).build();
                let legg = knapp(&tr!("Legg til"), true);
                let (s, f) = (self.clone(), felt.clone());
                legg.connect_clicked(move |_| {
                    let kode = f.text().to_string();
                    f.set_text("");
                    // En adresse er et åpent lagringssted: spør hvem det er, før noe legges til.
                    if kode.trim().starts_with("https://") || kode.trim().starts_with("http://") {
                        return s.spor_standard(kode.trim().trim_end_matches('/').to_string());
                    }
                    let r = lager::bli_med(&s.rot, &s.oppsett, &kode, &i_dag().to_string());
                    *s.skjema.borrow_mut() = None;
                    match r {
                        Ok(l) => {
                            s.meld(l.join("\n"), false);
                            if let Some(navn) = lager::Konfig::les(&s.oppsett).ok().and_then(|k| k.plasser.last().map(|p| p.navn.clone())) {
                                s.proev(navn);
                            }
                        }
                        Err(e) => s.meld(e, true),
                    }
                });
                boks.append(&etikett(&tr!("Lim inn koden du har fått fra den som driver lagringsstedet. Koden er et passord, og vises ikke. Har du fått adressen til et åpent lagringssted (https://…), lim inn den."), &["dim-label"]));
                let r = rad();
                r.append(&felt);
                r.append(&legg);
                boks.append(&r);
            }
            Some("mappe") => {
                boks.append(&etikett(&tr!("Velg mappa kopiene skal ligge i. Ekorn spør hvilket land den ligger i, fordi regnskapet skal oppbevares i Norge."), &["dim-label"]));
                let land = landvalg();
                let velg = knapp(&tr!("Velg en mappe"), true);
                let (s, l) = (self.clone(), land.clone());
                velg.connect_clicked(move |_| s.velg_mappe(LAND[l.selected() as usize % LAND.len()]));
                let r = rad();
                r.append(&etikett(&tr!("Landet mappa ligger i:"), &["dim-label"]));
                r.append(&land);
                r.append(&velg);
                boks.append(&r);
            }
            Some("standard") => {
                if let Some((adresse, om)) = self.standard.borrow().clone() {
                    let kort = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(8).css_classes(["card", "kort"]).build();
                    kort.append(&etikett(&lager::paamelding::omlinje(&om), &[]));
                    kort.append(&etikett(&tr!("Ekorn ber stedet om en plass, og får en nøkkel som bare gjelder den. Ingenting om selskapet sendes, og du trenger ingen konto. Det blir ett av de tre lagringsstedene du trenger."), &["caption", "dim-label"]));
                    kort.append(&etikett(&tr!("Når du legger det til, prøver Ekorn stedet med en liten prøvefil. Selve kopien lages når et år er sendt inn og låst, og du kan hente den tilbake når som helst."), &["caption", "dim-label"]));
                    kort.append(&etikett(&tr!("Adresse: {adresse}", adresse = om.s3), &["caption", "dim-label"]));
                    let r = rad();
                    if om.aapent {
                        let ta = knapp(&tr!("Legg til og prøv"), true);
                        let s = self.clone();
                        ta.connect_clicked(move |_| s.ta_plass(adresse.clone()));
                        r.append(&ta);
                    } else {
                        kort.append(&etikett(&tr!("Stedet er fullt og tar ikke imot flere akkurat nå. Velg et annet lagringssted."), &["error"]));
                    }
                    kort.append(&r);
                    boks.append(&kort);
                }
            }
            Some("s3") => {
                let gruppe = adw::PreferencesGroup::builder().title(tr!("S3-lagring")).description(tr!("Feltene står hos leverandøren. Den hemmelige nøkkelen lagres bare på denne maskinen, og vises ikke igjen.")).build();
                let felt = |navn: String| {
                    let r = adw::EntryRow::builder().title(navn).build();
                    gruppe.add(&r);
                    r
                };
                let navn = felt(tr!("Navn i Ekorn"));
                let adresse = felt(tr!("Adresse (https://…)"));
                let omraade = felt(tr!("Lagringsområde"));
                let region = felt(tr!("Region"));
                let id = felt(tr!("Nøkkel-id"));
                let hemmelig = adw::PasswordEntryRow::builder().title(tr!("Hemmelig nøkkel")).build();
                gruppe.add(&hemmelig);
                let landrad = adw::ComboRow::builder().title(tr!("Land")).model(&gtk::StringList::new(&LAND.iter().map(|k| lager::landnavn(k)).collect::<Vec<_>>().iter().map(String::as_str).collect::<Vec<_>>())).build();
                gruppe.add(&landrad);
                boks.append(&gruppe);
                let legg = knapp(&tr!("Legg til og prøv"), true);
                let s = self.clone();
                legg.connect_clicked(move |_| {
                    let bucket = omraade.text().trim().to_string();
                    let n = navn.text().trim().to_string();
                    let plass = Plass {
                        navn: if n.is_empty() { lager::foreslaa_navn(&bucket) } else { n },
                        slag: Slag::S3 { endpoint: adresse.text().trim().into(), bucket, region: region.text().trim().into(), nokkel_id: id.text().trim().into() },
                        land: LAND[landrad.selected() as usize % LAND.len()].into(),
                        drift: String::new(),
                    };
                    let h = hemmelig.text().trim().to_string();
                    hemmelig.set_text("");
                    s.legg_til(plass, (!h.is_empty()).then(|| Hemmelig::ny(h)));
                });
                boks.append(&legg);
            }
            _ => {}
        }
        boks
    }

    fn tegn(self: &Rc<Self>) {
        let b = &self.innhold;
        while let Some(c) = b.first_child() {
            b.remove(&c);
        }
        let idag = i_dag();
        // Det viktigste først, alltid: hvor trygt det er.
        b.append(&etikett(&crate::uten_kommandoer(&lager::sammendrag(&self.rot, &self.oppsett, idag)), &["title-3"]));
        if let Some(t) = lager::minst_tekst(&self.oppsett) {
            b.append(&etikett(&t, &[]));
        }
        if let Some((tekst, feil)) = &*self.melding.borrow() {
            b.append(&melding(tekst, *feil));
        }

        let steg = lager::steg(&self.rot, &self.oppsett, idag);
        if steg != Steg::Ferdig {
            let (nr, tittel, setning) = lager::stegtekst(&steg);
            b.append(&overskrift(&tr!("Steg {nr} av 3", nr)));
            // I første steg sier overskriften øverst og lista det samme.
            if !matches!(steg, Steg::VelgSted { .. }) {
                b.append(&etikett(&tittel, &["heading"]));
                b.append(&etikett(&setning, &[]));
            }
            match &steg {
                Steg::VelgSted { .. } => b.append(&self.valg_for_sted()),
                Steg::Proev { navn } => {
                    let k = knapp(&tr!("Prøv {navn}", navn), true);
                    let (s, n) = (self.clone(), navn.clone());
                    k.connect_clicked(move |_| s.proev(n.clone()));
                    b.append(&k);
                }
                Steg::ForsteKopi { aar } => {
                    let k = knapp(&tr!("Lag kopien"), true);
                    let (s, a) = (self.clone(), *aar);
                    k.connect_clicked(move |_| s.sikre(a));
                    b.append(&k);
                }
                Steg::Ferdig => {}
            }
            // Det eieren må ta vare på, sagt én gang mens lagringen settes opp: når nøkkelen finnes.
            if self.oppsett.nokkel.exists() {
                b.append(&overskrift(&tr!("Ta vare på nøkkelen")));
                b.append(&etikett(&tr!("Kopiene kan bare låses opp med nøkkelen din. Mister du både maskinen og nøkkelen, kan ingen lese dem: heller ikke Ekorn. Skriv ut gjenopprettingsarket og legg det et trygt sted."), &[]));
                b.append(&self.ark_knapp());
            }
        }

        let konfig = lager::Konfig::les(&self.oppsett).unwrap_or_default();
        if !konfig.plasser.is_empty() {
            let gruppe = adw::PreferencesGroup::builder().title(tr!("Lagringssteder")).build();
            for (p, st) in konfig.plasser.iter().zip(lager::plasstatus(&self.rot, &self.oppsett, idag)) {
                let undertekst = match &st.hva_vindu() {
                    Some(g) => format!("{}, {}\n{} {g}", p.hvor(), lager::landnavn(&p.land), st.tekst),
                    None => format!("{}, {}\n{}", p.hvor(), lager::landnavn(&p.land), st.tekst),
                };
                let rad = adw::ActionRow::builder().title(&p.navn).subtitle(glib::markup_escape_text(&undertekst).as_str()).build();
                let (merke, klasse, hjelp) = match st.farge {
                    Farge::Gronn => ("●", "success", tr!("I orden")),
                    Farge::Gul => ("●", "warning", tr!("Trenger en kontroll")),
                    Farge::Rod => ("●", "error", tr!("Virker ikke")),
                };
                let prikk = gtk::Label::builder().label(merke).css_classes([klasse]).tooltip_text(hjelp).build();
                rad.add_prefix(&prikk);
                let proev = gtk::Button::builder().label(tr!("Prøv")).valign(gtk::Align::Center).css_classes(["flat"]).build();
                let (s, n) = (self.clone(), p.navn.clone());
                proev.connect_clicked(move |_| s.proev(n.clone()));
                rad.add_suffix(&proev);
                let fjern = gtk::Button::builder().icon_name("user-trash-symbolic").tooltip_text(tr!("Fjern fra lista. Kopiene der slettes ikke.")).valign(gtk::Align::Center).css_classes(["flat"]).build();
                let (s, n) = (self.clone(), p.navn.clone());
                fjern.connect_clicked(move |_| {
                    let r = lager::fjern(&s.rot, &s.oppsett, &n, &i_dag().to_string());
                    s.meld_resultat(r);
                });
                rad.add_suffix(&fjern);
                gruppe.add(&rad);
            }
            b.append(&gruppe);
            let knapper = rad();
            let k = knapp(&tr!("Kontroller nå"), steg == Steg::Ferdig);
            let s = self.clone();
            k.connect_clicked(move |_| s.kontroller());
            knapper.append(&k);
            if steg == Steg::Ferdig {
                knapper.append(&self.ark_knapp());
            }
            b.append(&knapper);
        }

        let o = lager::oversikt(&self.rot, &self.oppsett, idag);
        if o.aar.iter().any(|(_, t)| *t != lager::Tilstand::IkkeSikret) {
            let gruppe = adw::PreferencesGroup::builder().title(tr!("År")).build();
            for (a, t) in &o.aar {
                let rad = adw::ActionRow::builder().title(a.to_string()).subtitle(glib::markup_escape_text(&lager::tilstandstekst(*a, t)).as_str()).build();
                if *t != lager::Tilstand::IkkeSikret {
                    let k = gtk::Button::builder().label(tr!("Prøv å hente tilbake")).valign(gtk::Align::Center).css_classes(["flat"]).build();
                    let (s, a) = (self.clone(), *a);
                    k.connect_clicked(move |_| s.hent_tilbake(a));
                    rad.add_suffix(&k);
                }
                gruppe.add(&rad);
            }
            b.append(&gruppe);
        }
        if !o.advarsler.is_empty() {
            b.append(&overskrift(&tr!("Merk")));
            for a in &o.advarsler {
                b.append(&etikett(&crate::uten_kommandoer(a), &["warning"]));
            }
        }
        if steg == Steg::Ferdig {
            b.append(&overskrift(&tr!("Legg til et lagringssted")));
            b.append(&self.valg_for_sted());
        }
        // For den som har en maskin i Norge og vil gi venner et sted å legge kopiene.
        let k = gtk::Button::builder().label(tr!("Driv et lagringssted for venner …")).css_classes(["flat", "lenke"]).halign(gtk::Align::Start).build();
        let s = self.clone();
        k.connect_clicked(move |_| crate::drift::aapne(&s.ui, &s.dialog));
        b.append(&k);
    }

    fn ark_knapp(self: &Rc<Self>) -> gtk::Button {
        let k = knapp(&tr!("Skriv ut gjenopprettingsark"), false);
        let s = self.clone();
        k.connect_clicked(move |_| match lager::gjenopprettingsark(&s.rot, &s.oppsett, &i_dag().to_string(), lager::standardmappe_for_ark().as_deref()) {
            Ok(fil) => {
                s.meld(tr!("Gjenopprettingsarket er åpnet fra {fil}. Skriv det ut, legg det et trygt sted, og slett fila: den inneholder nøkkelen din.", fil = crate::kort_sti(&fil)), false);
                gtk::FileLauncher::new(Some(&gio::File::for_path(&fil))).launch(Some(&s.ui.win), gio::Cancellable::NONE, |_| {});
            }
            Err(e) => s.meld(e, true),
        });
        k
    }
}
