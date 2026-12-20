//! Siden «Send inn»: oppsettet for Maskinporten, og én rad per ting som sendes, med
//! status, filene, miljøet og en knapp. Sendingen går i en egen tråd, så vinduet aldri
//! fryser, og hvert kall vises mens det skjer.
//!
//! Alt som rører kjernens innsending går gjennom adapteren nederst ([`klar`], [`send`],
//! [`kvittering`]), så den kan byttes til kjernens nye API på ett sted.

use std::path::Path;
use std::rc::Rc;
use std::sync::mpsc;

use adw::prelude::*;
use ekorn_core::kjerne::{self, Sendes};
use ekorn_core::sending::maskinporten::Klientdata;
use ekorn_core::sending::{oppsett, Foresporsel, Miljo, Svar, Transport};
use ekorn_core::{laas, logg, tr};
use gtk::{gio, glib};

use crate::deler::{alle_aar, etikett, framhev, luft, melding, overskrift, tilbud, tittel, uten_fnr};
use crate::{kort_sti, t, tf, Ui};

/// Det som kan sendes fra siden.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hva {
    Aksjonaerregister,
    Aarsregnskap,
    Skattemelding,
}

pub const ALLE: [Hva; 3] = [Hva::Aksjonaerregister, Hva::Aarsregnskap, Hva::Skattemelding];

impl Hva {
    /// Navnet i filnavnene og kvitteringen: det samme på alle språk.
    pub fn navn(self) -> &'static str {
        match self {
            Hva::Aksjonaerregister => "aksjonaerregister",
            Hva::Aarsregnskap => "aarsregnskap",
            Hva::Skattemelding => "skattemelding",
        }
    }

    /// Det kjernen kan sende i dag. `None`: kommer.
    fn i_kjernen(self) -> Option<Sendes> {
        match self {
            Hva::Aksjonaerregister => Some(Sendes::Aksjonaerregister),
            Hva::Aarsregnskap => Some(Sendes::Aarsregnskap),
            Hva::Skattemelding => Some(Sendes::Skattemelding),
        }
    }

    fn tittel(self) -> String {
        match self {
            Hva::Aksjonaerregister => t("send.aksjonaerregister"),
            Hva::Aarsregnskap => t("send.aarsregnskap"),
            Hva::Skattemelding => t("send.skattemelding"),
        }
    }

    /// Hvem det går til, og hva som skjer etterpå.
    fn til(self) -> String {
        match self {
            Hva::Aksjonaerregister => t("send.aksjonaerregister.til"),
            Hva::Aarsregnskap => t("send.aarsregnskap.til"),
            Hva::Skattemelding => t("send.skattemelding.til"),
        }
    }

    fn mottaker(self) -> String {
        if self == Hva::Aarsregnskap { tr!("Regnskapsregisteret") } else { tr!("Skatteetaten") }
    }
}

// --- adapteren mot kjernen ---------------------------------------------------------

/// Om en ting kan sendes nå.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Klar {
    /// Organisasjonsnummeret og filene som sendes, hovedskjemaet først.
    Ja { org: String, filer: Vec<String> },
    /// Grunnen, med kjernens ord. Ingenting er sendt.
    Sperret(String),
    /// Kjernen kan ikke sende dette ennå.
    Kommer,
}

/// Kontrollen før sending: `kjerne::kan_sendes`, med porten for produksjon.
pub fn klar(rot: &Path, aar: i32, hva: Hva, miljo: Miljo) -> Klar {
    let Some(sendes) = hva.i_kjernen() else { return Klar::Kommer };
    if laas::er_laast(rot, aar) {
        return Klar::Sperret(tr!("{aar} er låst: året er allerede sendt inn og bekreftet. Ingenting er sendt.", aar));
    }
    if sendes_annet_sted(rot, aar) {
        return Klar::Sperret(t("send.annet_sted"));
    }
    match kjerne::kan_sendes(rot, aar, sendes, miljo) {
        Ok(f) => Klar::Ja { org: f.org_nummer, filer: filer(rot, aar, hva) },
        Err(grunn) => Klar::Sperret(grunn),
    }
}

/// Hvordan en sending gikk, når den først kom i gang.
#[derive(Debug, Clone, Default)]
pub struct Utfall {
    /// Journalen og utfallet, slik kjernen sier det.
    pub linjer: Vec<String>,
    /// Det som gikk galt (`Feil::melding`). Tom når alt gikk.
    pub avvik: Vec<String>,
    /// Adressen der eieren signerer, etter årsregnskapet.
    pub innboks: Option<String>,
    /// Et kall med innholdet fikk ikke svar: det kan ha kommet fram likevel.
    pub usikker: bool,
}

/// Sender én ting. `si` får en linje for hvert kall så snart svaret er kommet.
/// `bekreftelse` er det eieren skrev, og kjernen avgjør om det holder.
/// `Err`: ingenting er sendt.
pub fn send(rot: &Path, aar: i32, hva: Hva, bekreftelse: &str, klient: &Klientdata, miljo: Miljo, transport: &mut dyn Transport, si: &dyn Fn(String)) -> Result<Utfall, String> {
    let Some(sendes) = hva.i_kjernen() else { return Err(tr!("Skattemeldingen kan ikke sendes fra Ekorn ennå. Ingenting er sendt.")) };
    if sendes_annet_sted(rot, aar) {
        return Err(t("send.annet_sted"));
    }
    let mut meldende = Meldende { indre: transport, si, usikker: false };
    let k = kjerne::send(rot, aar, sendes, bekreftelse, klient, miljo, &mut meldende)?;
    let innboks = (hva == Hva::Aarsregnskap && k.avvik.is_empty()).then(|| miljo.altinn_innboks().to_string());
    let usikker = kjerne::sendestatus(rot, aar, sendes) == kjerne::Sendestatus::Usikker;
    Ok(Utfall { linjer: k.linjer, avvik: k.avvik, innboks, usikker })
}

/// Om året sendes fra et annet vindu eller terminalen nå: kjernens lås for sending.
pub fn sendes_annet_sted(rot: &Path, aar: i32) -> bool {
    ekorn_core::sending::tilstand::pagaar(&rot.join(aar.to_string()).join("innsending")).is_some_and(|p| !p.foreldet())
}

/// Det dette vinduet vet som ikke står på disk: hva det selv sender nå. Resten
/// (usikker, sendt) fører kjernen.
#[derive(Debug, Default, Clone)]
pub struct Lokalt {
    pub sender: Option<(i32, Hva)>,
}

/// Statusen til én ting, de fem tilstandene i tla/Innsending.tla.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    Sender,
    /// Svaret kom ikke fram: eieren ser etter i Altinn-innboksen.
    Usikker,
    IkkeSendt,
    SendtMenEndret(Kvittering),
    Sendt(Kvittering),
}

/// Kjernens status (`kjerne::sendestatus`), med detaljene fra kvitteringen.
pub fn status(rot: &Path, aar: i32, hva: Hva, lokalt: &Lokalt) -> Status {
    use kjerne::Sendestatus as S;
    if lokalt.sender == Some((aar, hva)) {
        return Status::Sender;
    }
    let Some(sendes) = hva.i_kjernen() else { return Status::IkkeSendt };
    let kv = || kvittering(rot, aar, hva).unwrap_or(Kvittering { miljo: Miljo::Test, tid: String::new(), referanse: None, endret: false });
    match kjerne::sendestatus(rot, aar, sendes) {
        S::Sender => Status::Sender,
        S::Usikker => Status::Usikker,
        S::IkkeSendt => Status::IkkeSendt,
        S::SendtMenEndret => Status::SendtMenEndret(Kvittering { endret: true, ..kv() }),
        S::Sendt => Status::Sendt(kv()),
    }
}

/// Eieren har sett etter i Altinn: `ligger_der` er om innsendingen kom fram. Kjernen
/// skriver svaret, så det huskes også når vinduet lukkes.
pub fn avklar_usikker(rot: &Path, aar: i32, hva: Hva, ligger_der: bool) -> Result<Vec<String>, String> {
    let Some(sendes) = hva.i_kjernen() else { return Ok(Vec::new()) };
    kjerne::avklar_usikker(rot, aar, sendes, ligger_der).map(|k| k.linjer.into_iter().chain(k.avvik).collect())
}

/// Om knappen «Send» skal stå. Årsregnskapet sendes aldri på nytt: etter en kvittering
/// rettes det i Altinn.
pub fn kan_sendes_igjen(hva: Hva, status: &Status) -> bool {
    match status {
        Status::IkkeSendt => true,
        Status::Sender | Status::Usikker => false,
        Status::Sendt(_) | Status::SendtMenEndret(_) => hva != Hva::Aarsregnskap,
    }
}

/// Statusen i én kort linje, til årskortet: sendt, lastet opp til signering og levert er
/// tre forskjellige ting, og en prøve mot testmiljøet er ingen av dem.
pub fn kort_status(hva: Hva, status: &Status) -> String {
    let dok = match hva {
        Hva::Aksjonaerregister => tr!("Aksjonærregisteroppgaven"),
        Hva::Aarsregnskap => tr!("Årsregnskapet"),
        Hva::Skattemelding => tr!("Skattemeldingen"),
    };
    let dag = |k: &Kvittering| k.tid.split_whitespace().next().unwrap_or_default().to_string();
    match status {
        Status::Sender => tr!("{dok}: sendes nå.", dok),
        Status::Usikker => tr!("{dok}: usikkert om den kom fram. Se i Altinn-innboksen.", dok),
        Status::IkkeSendt => tr!("{dok}: ikke sendt.", dok),
        Status::Sendt(k) | Status::SendtMenEndret(k) if k.miljo == Miljo::Test => tr!("{dok}: prøvd mot testmiljøet, ikke levert.", dok),
        Status::SendtMenEndret(k) => tr!("{dok}: sendt {dag}, men filene er endret etterpå.", dok, dag = dag(k)),
        Status::Sendt(k) if hva == Hva::Aarsregnskap => tr!("{dok}: lastet opp {dag}. Levert først når du har signert i Altinn.", dok, dag = dag(k)),
        Status::Sendt(k) => tr!("{dok}: sendt {dag}.", dok, dag = dag(k)),
    }
}

/// Det som står i `kvittering_<hva>.json`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kvittering {
    pub miljo: Miljo,
    /// Tiden slik den vises: 19.12.2026 kl. 11.12, i maskinens tidssone.
    pub tid: String,
    pub referanse: Option<String>,
    /// Filene i innsending/ er endret etter at kvitteringen ble skrevet.
    pub endret: bool,
}

/// Kvitteringen for forrige sending, hvis det finnes en. ADAPTER: leser fila kjernen skriver.
pub fn kvittering(rot: &Path, aar: i32, hva: Hva) -> Option<Kvittering> {
    let mappe = rot.join(aar.to_string()).join("innsending");
    let j: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(mappe.join(format!("kvittering_{}.json", hva.navn()))).ok()?).ok()?;
    let miljo = if j["miljo"] == "produksjon" { Miljo::Prod } else { Miljo::Test };
    let tid = j["tid"].as_str().map(vis_tid).unwrap_or_default();
    // Et eget felt hvis kjernen skriver det, ellers id-en i svaret.
    let referanse = j["referanse"].as_str().map(str::to_string).or_else(|| j["svar"].as_array().into_iter().flatten().filter_map(|s| s.as_str()).find_map(referanse_i));
    let endret = j["filer"].as_object().is_some_and(|filer| filer.iter().any(|(navn, sum)| laas::sha256(&mappe.join(navn)).ok().as_deref() != sum.as_str()));
    Some(Kvittering { miljo, tid, referanse, endret })
}

/// Forsendelses-id-en i Skatteetatens svar, slik kjernen skriver det på bokmål.
fn referanse_i(linje: &str) -> Option<String> {
    let (_, rest) = linje.split_once("forsendelses-id ")?;
    let id: String = rest.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '-').collect();
    (!id.is_empty()).then_some(id)
}

/// `20261219T101200Z` som 19.12.2026 kl. 11.12 i maskinens tidssone.
fn vis_tid(utc: &str) -> String {
    let b = utc.as_bytes();
    if b.len() != 16 || b[8] != b'T' || b[15] != b'Z' {
        return utc.to_string();
    }
    let iso = format!("{}-{}-{}T{}:{}:{}Z", &utc[0..4], &utc[4..6], &utc[6..8], &utc[9..11], &utc[11..13], &utc[13..15]);
    glib::DateTime::from_iso8601(&iso, None).ok().and_then(|d| d.to_local().ok()).and_then(|d| d.format("%d.%m.%Y %H.%M").ok()).map(|s| {
        let (dato, klokka) = s.split_once(' ').unwrap_or((&s, ""));
        tr!("{dato} kl. {klokka}", dato, klokka)
    }).unwrap_or_else(|| utc.to_string())
}

/// Filene i innsending/ som hører til en ting, hovedskjemaet først.
pub fn filer(rot: &Path, aar: i32, hva: Hva) -> Vec<String> {
    let start = format!("{}_{aar}_", hva.navn());
    let mut ut: Vec<String> = std::fs::read_dir(rot.join(aar.to_string()).join("innsending")).into_iter().flatten().flatten().filter_map(|e| e.file_name().into_string().ok()).filter(|n| n.starts_with(&start) && n.ends_with(".xml")).collect();
    ut.sort_by_key(|n| (!n.contains("hovedskjema") && !n.ends_with("_skattemelding.xml"), n.len(), n.clone()));
    ut
}

/// Om året har filer å sende: da står knappen «Send inn» på årskortet.
pub fn har_filer(rot: &Path, aar: i32) -> bool {
    ALLE.iter().any(|h| !filer(rot, aar, *h).is_empty())
}

/// Om det eieren skrev i bekreftelsen er det som kreves: `send` i testmiljøet, og
/// organisasjonsnummeret i produksjon.
pub fn bekreftet(miljo: Miljo, org: &str, skrevet: &str) -> bool {
    match miljo {
        Miljo::Test => skrevet.trim().eq_ignore_ascii_case("send"),
        Miljo::Prod => {
            let sifre: String = skrevet.chars().filter(|c| !c.is_whitespace()).collect();
            !org.is_empty() && sifre == org
        }
    }
}

/// Hvor langt oppsettet for Maskinporten er kommet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Oppsett {
    IngenNoekkel,
    /// Nøkkelen finnes, men klient-ID-en eller kid mangler, eller fila er gal.
    Ufullstendig(String),
    Klar { klient_id: String, miljo: Miljo },
}

pub fn oppsett(mappe: &Path) -> Oppsett {
    if !mappe.join(oppsett::NOEKKELFIL).exists() {
        return Oppsett::IngenNoekkel;
    }
    match oppsett::les(mappe) {
        // Nøkkelen selv blir ikke med videre.
        Ok((k, miljo)) => Oppsett::Klar { klient_id: k.klient_id, miljo },
        Err(e) => Oppsett::Ufullstendig(e),
    }
}

/// En transport som sier fra om hvert kall når svaret er kommet, uten innhold, token
/// eller spørrestreng.
struct Meldende<'a> {
    indre: &'a mut dyn Transport,
    si: &'a dyn Fn(String),
    /// Et kall med innholdet fikk ikke svar.
    usikker: bool,
}

fn tjeneste(url: &str) -> &'static str {
    let vert = url.split("://").nth(1).unwrap_or("").split('/').next().unwrap_or("");
    if vert.contains("maskinporten") {
        "Maskinporten"
    } else if vert.contains("altinn") {
        "Altinn"
    } else {
        "Skatteetaten"
    }
}

impl Transport for Meldende<'_> {
    fn send(&mut self, f: &Foresporsel) -> Result<Svar, String> {
        let svar = self.indre.send(f);
        // Innloggingen og vekslingen av token sender ikke noe av innholdet.
        if svar.is_err() && tjeneste(&f.url) != "Maskinporten" && !f.url.contains("/exchange/") {
            self.usikker = true;
        }
        let (tjeneste, metode, url) = (tjeneste(&f.url), f.metode.as_str(), f.url.split('?').next().unwrap_or(""));
        (self.si)(match &svar {
            Ok(s) => tr!("{tjeneste}: {metode} {url}: HTTP {status}", tjeneste, metode, url, status = s.status),
            Err(_) => tr!("{tjeneste}: {metode} {url}: ikke noe svar", tjeneste, metode, url),
        });
        svar
    }
}

/// Transporten som går ut på nettet. Bygget med `falsk-transport` svarer en falsk
/// transport i stedet, så siden kan prøves og avbildes uten at noe sendes.
fn transport() -> Box<dyn Transport + Send> {
    #[cfg(feature = "falsk-transport")]
    return Box::new(Falsk { uten_svar: PROEVE_USIKKER.load(std::sync::atomic::Ordering::Relaxed).then_some("/bekreft"), ..Falsk::default() });
    #[cfg(not(feature = "falsk-transport"))]
    Box::new(ekorn_core::sending::nett::Nett::default())
}

/// For skjermbilder: bekreftelsen får ikke svar, så siden viser «Usikker».
#[cfg(feature = "falsk-transport")]
static PROEVE_USIKKER: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Svar som ligner myndighetenes, på hvert kall. Rører aldri nettet.
#[cfg(any(test, feature = "falsk-transport"))]
#[derive(Default)]
pub struct Falsk {
    pub kall: Vec<(String, String)>,
    /// Et kall til en adresse som slutter slik, får ikke svar (for prøving).
    pub uten_svar: Option<&'static str>,
}

#[cfg(any(test, feature = "falsk-transport"))]
impl Transport for Falsk {
    fn send(&mut self, f: &Foresporsel) -> Result<Svar, String> {
        self.kall.push((f.metode.clone(), f.url.clone()));
        if cfg!(feature = "falsk-transport") {
            std::thread::sleep(std::time::Duration::from_millis(350));
        }
        let url = f.url.as_str();
        if self.uten_svar.is_some_and(|slutt| url.split('?').next().unwrap_or("").ends_with(slutt)) {
            return Err("tidsavbrudd".into());
        }
        let kropp = if url.ends_with("/token") {
            r#"{"access_token":"falskt-token"}"#
        } else if url.contains("/exchange/") {
            "\"falskt-altinn-token\""
        } else if url.ends_with("/1086H") {
            r#"{"hovedskjemaid":"h-1"}"#
        } else if url.contains("/bekreft") {
            r#"{"forsendelseId":"f-2025-1","dialogId":"d-1"}"#
        } else if f.metode == "POST" && url.ends_with("/instances") {
            r#"{"id":"50001/abc-1","data":[{"dataType":"Hovedskjema","id":"e-1"},{"dataType":"Underskjema","id":"e-2"}]}"#
        } else {
            ""
        };
        Ok(Svar { status: 200, kropp: kropp.as_bytes().to_vec() })
    }
}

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

fn start_sending(ui: &Rc<Ui>, aar: i32, hva: Hva, bekreftelse: String) {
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
        s.logg = vec![(tr!("Sender til {mottaker} ({miljo}) …", mottaker = hva.mottaker(), miljo = miljo.vist()), false)];
    }
    ui.oppdater();
    let rot = ui.rot.clone();
    i_bakgrunnen(
        ui,
        move |si| {
            let mut indre = transport();
            send(&rot, aar, hva, &bekreftelse, &klient, miljo, indre.as_mut(), si)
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
                    let mut alt = u.linjer.clone();
                    alt.extend(u.avvik.iter().map(|a| format!("- {a}")));
                    if u.avvik.is_empty() { Ok(alt.join("\n")) } else { Err(alt.join("\n")) }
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
        s.oppsett_svar = Some((tr!("Prøver innloggingen i Maskinporten ({miljo}) …", miljo = miljo.vist()), false));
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
        linje.append(&etikett(&tr!("Til {mottaker}", mottaker = hva.mottaker()), &["caption", "dim-label"]));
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
        let r = oppsett::lagre_klient(&m, &k, &kid).map(|fil| tr!("Lagret i {fil}. Prøv innloggingen.", fil = kort_sti(&fil)));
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
    rad.append(&etikett(&tr!("Sender til:"), &["dim-label"]));
    let valg = gtk::DropDown::from_strings(&[tr!("Testmiljøet").as_str(), tr!("Produksjon").as_str()]);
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
                let r = oppsett::sett_miljo(&m, ny).map(|_| tr!("Fra nå sender Ekorn til {miljo}. Ingenting er sendt. Prøv innloggingen.", miljo = ny.vist()));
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
        let d = adw::AlertDialog::new(
            Some(&tr!("Bytte til produksjon?")),
            Some(&tr!("Da går innsendingene til myndighetene på ordentlig. Produksjon trenger en egen klient fra Digdirs vanlige selvbetjening (ikke testmiljøets), med samme offentlige nøkkel. Lagre klient-ID-en og nøkkel-ID-en derfra etterpå hvis de er andre. Før hver sending skriver du fortsatt organisasjonsnummeret.")),
        );
        d.add_response("nei", &tr!("Avbryt"));
        d.add_response("ja", &tr!("Bytt til produksjon"));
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
            let endre = gtk::Expander::builder().label(tr!("Endre klient-ID og nøkkel-ID")).build();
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
                    let r = oppsett::ny_noekkel(&m).map(|fil| tr!("Nøkkelen er laget. Last opp den offentlige delen i Digdirs selvbetjening: {fil}. Den private delen blir liggende i {mappe}, og skal aldri deles eller legges i regnskapsmappa.", fil = kort_sti(&fil), mappe = kort_sti(&m)));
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
    let navn = etikett(&format!("{}  {}", if paa_ordentlig { "✓" } else { "○" }, hva.tittel()), &["navn"]);
    navn.set_hexpand(true);
    hode.append(&navn);
    let (merke, klasse) = match (&klar, &status) {
        (Klar::Kommer, _) => (t("send.kommer"), "dim-label"),
        (_, Status::Sender) => (t("send.sendes_naa"), "accent"),
        (_, Status::Usikker) => (t("send.usikker"), "warning"),
        (_, Status::SendtMenEndret(_)) => (t("send.endret"), "warning"),
        (_, Status::Sendt(k)) if k.miljo == Miljo::Test => (t("send.proevd"), "dim-label"),
        (_, Status::Sendt(_)) => (t("send.sendt"), "success"),
        (Klar::Sperret(_), Status::IkkeSendt) => (t("send.ikke_klar"), "warning"),
        (Klar::Ja { .. }, Status::IkkeSendt) => (t("send.ikke_sendt"), "dim-label"),
    };
    hode.append(&gtk::Label::builder().label(merke).valign(gtk::Align::Start).css_classes(["caption", klasse]).build());
    kort.append(&hode);
    kort.append(&etikett(&hva.til(), &["caption", "dim-label"]));

    if let Some(k) = &kv {
        let mut linje = if k.tid.is_empty() {
            t("send.sett_i_altinn")
        } else if hva == Hva::Aarsregnskap {
            tf("send.lastet_opp", &[("tid", &k.tid), ("miljo", &k.miljo.vist())])
        } else {
            tf("send.sendt_da", &[("tid", &k.tid), ("miljo", &k.miljo.vist())])
        };
        if let Some(r) = &k.referanse {
            linje = format!("{linje} {}", tf("send.referanse", &[("referanse", r)]));
        }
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
    if klar != Klar::Kommer {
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
            if let Klar::Ja { org, filer } = klar {
                let u = ui.clone();
                knapp.connect_clicked(move |_| spoer_og_send(&u, aar, hva, miljo, &org, &filer));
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
fn spoer_og_send(ui: &Rc<Ui>, aar: i32, hva: Hva, miljo: Miljo, org: &str, filer: &[String]) {
    let navn = hva.tittel();
    let mut tekst = if miljo == Miljo::Prod {
        // Advarselen er Ekorns egen, og kan ikke byttes ut i look.json.
        tr!("Dette er den ekte innsendingen til {mottaker}. Den kan ikke angres. Skriv organisasjonsnummeret {org} for å sende.", mottaker = hva.mottaker(), org)
    } else {
        tf("send.bekreft.test", &[("mottaker", &hva.mottaker())])
    };
    tekst += &format!("\n\n{}\n{}", tf("send.filer", &[("aar", &aar.to_string())]), filer.iter().map(|f| format!("•  {f}")).collect::<Vec<_>>().join("\n"));
    if hva == Hva::Aksjonaerregister && miljo == Miljo::Test {
        tekst += &format!("\n\n{}", tr!("Merk: filene inneholder fødselsnumrene fra selskap.yaml. Testmiljøet skal bare ha syntetiske personer og selskaper (fra Tenor). Avbryt hvis dette er selskapets ekte opplysninger."));
    }
    let felt = gtk::Entry::builder().placeholder_text(if miljo == Miljo::Prod { t("send.bekreft.felt.prod") } else { t("send.bekreft.felt") }).activates_default(true).build();
    let dialog = adw::AlertDialog::new(Some(&tf("send.bekreft.tittel", &[("hva", &navn)])), Some(&uten_fnr(&tekst)));
    dialog.set_extra_child(Some(&felt));
    dialog.add_responses(&[("avbryt", &t("felles.avbryt")), ("send", &t("send.knapp"))]);
    dialog.set_response_appearance("send", if miljo == Miljo::Prod { adw::ResponseAppearance::Destructive } else { adw::ResponseAppearance::Suggested });
    dialog.set_response_enabled("send", false);
    dialog.set_default_response(Some("send"));
    dialog.set_close_response("avbryt");
    let (d, org) = (dialog.clone(), org.to_string());
    let org2 = org.clone();
    felt.connect_changed(move |e| d.set_response_enabled("send", bekreftet(miljo, &org2, &e.text())));
    let u = ui.clone();
    dialog.connect_response(None, move |_, svar| {
        if svar == "send" && bekreftet(miljo, &org, &felt.text()) {
            start_sending(&u, aar, hva, felt.text().to_string());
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
        start_sending(ui, aar, Hva::Aksjonaerregister, "send".into());
    }
    let _ = (ui, aar, usikker);
}

#[cfg(test)]
mod tester {
    use super::*;
    use std::cell::RefCell;
    use std::fs;

    /// Årskortet: sendt, lastet opp til signering og en prøve er tre forskjellige ting.
    #[test]
    fn kortstatusen_skiller_proeve_opplasting_og_sendt() {
        let k = |miljo| Kvittering { miljo, tid: "19.01.2027 kl. 11.12".into(), referanse: None, endret: false };
        let s = |h, st: Status| kort_status(h, &st);
        assert!(s(Hva::Aksjonaerregister, Status::Sendt(k(Miljo::Prod))).ends_with("sendt 19.01.2027."));
        assert!(s(Hva::Aksjonaerregister, Status::Sendt(k(Miljo::Test))).contains("ikke levert"));
        assert!(s(Hva::Aksjonaerregister, Status::SendtMenEndret(k(Miljo::Test))).contains("ikke levert"));
        let aars = s(Hva::Aarsregnskap, Status::Sendt(k(Miljo::Prod)));
        assert!(aars.contains("lastet opp 19.01.2027") && aars.contains("signert"), "{aars}");
        assert!(s(Hva::Skattemelding, Status::SendtMenEndret(k(Miljo::Prod))).contains("endret etterpå"));
        assert!(s(Hva::Skattemelding, Status::IkkeSendt).contains("ikke sendt"));
        assert!(s(Hva::Aarsregnskap, Status::Usikker).contains("Altinn-innboksen"));
    }

    const SELSKAP: &str = include_str!("../../../selskap.example.yaml");
    const BANK: &str = include_str!("../../../bankeksport.example.csv");

    fn svar(rot: &Path, valg: &str, felt: &[(&str, &str)]) {
        let s = kjerne::veiviser_naa(rot, 2025).unwrap().neste.expect("et spørsmål venter");
        if let kjerne::Svarutfall::Avvist(f) = kjerne::veiviser_svar(rot, 2025, &s, valg, felt).unwrap() {
            panic!("avvist: {f}");
        }
    }

    /// Et år med filene til myndighetene, som i kjernens egne tester.
    fn klart_aar() -> tempfile::TempDir {
        let t = tempfile::tempdir().unwrap();
        let rot = t.path();
        fs::create_dir(rot.join("2025")).unwrap();
        fs::write(rot.join("selskap.yaml"), SELSKAP).unwrap();
        fs::write(rot.join("2025/bankeksport.csv"), BANK).unwrap();
        svar(rot, "ingen", &[]);
        svar(rot, "tall", &[("andre_driftskostnader", "100")]);
        svar(rot, "stemmer", &[]);
        svar(rot, "laan_inn", &[]);
        svar(rot, "vedtatt", &[("vedtaksdato", "2025-06-01"), ("slag", "ordinaert"), ("fjor_godkjent", "2025-06-01")]);
        svar(rot, "nei", &[]);
        svar(rot, "langsiktig", &[]);
        svar(rot, "oppgi", &[("belop", "67413")]);
        svar(rot, "ingen", &[]);
        svar(rot, "ingen", &[]);
        assert!(kjerne::veiviser_skriv(rot, 2025, false, "2026-02-01").unwrap().avvik.is_empty());
        kjerne::skriv_protokoll(rot, 2025, "20.05.2026").unwrap();
        kjerne::skriv_config(rot, 2025, Some(5_000_000), None).unwrap();
        kjerne::skriv_innsending(rot, 2025, None, None, "2026-12-18").unwrap();
        t
    }

    fn klient() -> Klientdata {
        Klientdata { klient_id: "k".into(), kid: "kid".into(), privat_pem: ekorn_core::sending::maskinporten::ny_noekkel(2048).unwrap().privat_pem }
    }

    #[test]
    fn bekreftelsen_krever_send_i_test_og_org_nummeret_i_produksjon() {
        assert!(bekreftet(Miljo::Test, "123456789", "send"));
        assert!(bekreftet(Miljo::Test, "123456789", " Send "));
        for galt in ["", "sen", "send inn", "ja", "123456789"] {
            assert!(!bekreftet(Miljo::Test, "123456789", galt), "{galt}");
        }
        assert!(bekreftet(Miljo::Prod, "123456789", "123456789"));
        assert!(bekreftet(Miljo::Prod, "123456789", "123 456 789"));
        for galt in ["send", "", "12345678", "1234567890", "987654321"] {
            assert!(!bekreftet(Miljo::Prod, "123456789", galt), "{galt}");
        }
        assert!(!bekreftet(Miljo::Prod, "", ""), "uten org.nr. sendes ingenting til produksjon");
    }

    #[test]
    fn status_leses_fra_kvitteringen_og_merker_endrede_filer() {
        let t = klart_aar();
        let rot = t.path();
        assert_eq!(kvittering(rot, 2025, Hva::Aksjonaerregister), None);
        assert!(har_filer(rot, 2025));
        assert_eq!(filer(rot, 2025, Hva::Aksjonaerregister), ["aksjonaerregister_2025_123456789_hovedskjema.xml", "aksjonaerregister_2025_123456789_underskjema_1.xml"]);
        let Klar::Ja { org, filer: sendes } = klar(rot, 2025, Hva::Aksjonaerregister, Miljo::Test) else { panic!("skal være klar") };
        assert_eq!((org.as_str(), sendes.len()), ("123456789", 2));
        // Med den falske transporten: hvert kall meldes mens det skjer, og kvitteringen skrives.
        let mut falsk = Falsk::default();
        let underveis = RefCell::new(Vec::new());
        let si = |l: String| underveis.borrow_mut().push(l);
        let u = send(rot, 2025, Hva::Aksjonaerregister, "send", &klient(), Miljo::Test, &mut falsk, &si).unwrap();
        assert!(u.avvik.is_empty() && u.innboks.is_none(), "{:?}", u.avvik);
        assert_eq!(underveis.borrow().len(), falsk.kall.len());
        assert_eq!(underveis.borrow()[0], "Maskinporten: POST https://test.maskinporten.no/token: HTTP 200");
        assert!(falsk.kall.iter().all(|(_, url)| url.contains("test.maskinporten.no") || url.contains("api-test.sits.no")), "bare testmiljøet: {:?}", falsk.kall);
        assert!(u.linjer.iter().any(|l| l.contains("Maskinporten: innlogging")), "journalen fra kjernen: {:?}", u.linjer);
        let k = kvittering(rot, 2025, Hva::Aksjonaerregister).expect("kvittering");
        assert_eq!((k.miljo, k.referanse.as_deref(), k.endret), (Miljo::Test, Some("f-2025-1"), false));
        assert!(k.tid.contains(" kl. ") && k.tid.len() >= 16, "{}", k.tid);
        // En fil som endres etterpå, gjør kvitteringen gammel.
        fs::write(rot.join("2025/innsending/aksjonaerregister_2025_123456789_underskjema_1.xml"), "<endret/>").unwrap();
        assert!(kvittering(rot, 2025, Hva::Aksjonaerregister).unwrap().endret);
        // Produksjon er sperret av kjernen, og skattemeldingen kommer.
        assert!(matches!(klar(rot, 2025, Hva::Aksjonaerregister, Miljo::Prod), Klar::Sperret(g) if g.contains("produksjon")));
        assert_ne!(klar(rot, 2025, Hva::Skattemelding, Miljo::Test), Klar::Kommer, "skattemeldingen sendes fra kjernen");
    }

    #[test]
    fn de_fem_tilstandene_og_hva_som_kan_sendes_paa_nytt() {
        let t = klart_aar();
        let rot = t.path();
        let mut lokalt = Lokalt::default();
        assert_eq!(status(rot, 2025, Hva::Aksjonaerregister, &lokalt), Status::IkkeSendt);
        lokalt.sender = Some((2025, Hva::Aksjonaerregister));
        assert_eq!(status(rot, 2025, Hva::Aksjonaerregister, &lokalt), Status::Sender);
        assert_eq!(status(rot, 2025, Hva::Aarsregnskap, &lokalt), Status::IkkeSendt, "bare det som sendes");
        lokalt.sender = None;

        // Bekreftelsen fikk ikke svar: det kan ha kommet fram, og eieren ser etter i Altinn.
        let mut falsk = Falsk { uten_svar: Some("/bekreft"), ..Falsk::default() };
        let u = send(rot, 2025, Hva::Aksjonaerregister, "send", &klient(), Miljo::Test, &mut falsk, &|_| {}).unwrap();
        assert!(u.usikker && !u.avvik.is_empty(), "{u:?}");
        let s = status(rot, 2025, Hva::Aksjonaerregister, &lokalt);
        assert_eq!(s, Status::Usikker);
        assert!(!kan_sendes_igjen(Hva::Aksjonaerregister, &s), "ikke send på nytt før eieren har sett etter");
        avklar_usikker(rot, 2025, Hva::Aksjonaerregister, false).unwrap();
        assert_eq!(status(rot, 2025, Hva::Aksjonaerregister, &lokalt), Status::IkkeSendt, "svaret huskes av kjernen");
        let mut falsk = Falsk { uten_svar: Some("/bekreft"), ..Falsk::default() };
        send(rot, 2025, Hva::Aksjonaerregister, "send", &klient(), Miljo::Test, &mut falsk, &|_| {}).unwrap();
        avklar_usikker(rot, 2025, Hva::Aksjonaerregister, true).unwrap();
        assert!(matches!(status(rot, 2025, Hva::Aksjonaerregister, &lokalt), Status::Sendt(_)));

        // Innloggingen uten svar er ikke usikker: ingenting av innholdet er sendt.
        let mut falsk = Falsk { uten_svar: Some("/token"), ..Falsk::default() };
        assert!(!send(rot, 2025, Hva::Aksjonaerregister, "send", &klient(), Miljo::Test, &mut falsk, &|_| {}).unwrap().usikker);

        // Sendt, og så endret.
        send(rot, 2025, Hva::Aksjonaerregister, "send", &klient(), Miljo::Test, &mut Falsk::default(), &|_| {}).unwrap();
        let s = status(rot, 2025, Hva::Aksjonaerregister, &lokalt);
        assert!(matches!(&s, Status::Sendt(k) if k.miljo == Miljo::Test));
        assert!(kan_sendes_igjen(Hva::Aksjonaerregister, &s));
        fs::write(rot.join("2025/innsending/aksjonaerregister_2025_123456789_hovedskjema.xml"), "<endret/>").unwrap();
        let s = status(rot, 2025, Hva::Aksjonaerregister, &lokalt);
        assert!(matches!(s, Status::SendtMenEndret(_)));
        assert!(kan_sendes_igjen(Hva::Aksjonaerregister, &s));
        // Årsregnskapet sendes aldri på nytt etter en kvittering.
        let k = Kvittering { miljo: Miljo::Test, tid: String::new(), referanse: None, endret: false };
        assert!(kan_sendes_igjen(Hva::Aarsregnskap, &Status::IkkeSendt));
        for s in [Status::Sendt(k.clone()), Status::SendtMenEndret(k), Status::Usikker, Status::Sender] {
            assert!(!kan_sendes_igjen(Hva::Aarsregnskap, &s), "{s:?}");
        }
    }

    #[test]
    fn et_laast_aar_sendes_ikke() {
        let t = klart_aar();
        let rot = t.path();
        fs::write(rot.join("2025").join(laas::LAASFIL), "{}").unwrap();
        assert!(matches!(klar(rot, 2025, Hva::Aksjonaerregister, Miljo::Test), Klar::Sperret(g) if g.contains("låst")));
        let mut falsk = Falsk::default();
        assert!(send(rot, 2025, Hva::Aksjonaerregister, "send", &klient(), Miljo::Test, &mut falsk, &|_| {}).is_err());
        assert!(falsk.kall.is_empty());
    }

    #[test]
    fn en_sperret_sending_sier_hvorfor_og_sender_ingenting() {
        let t = klart_aar();
        let rot = t.path();
        // Eksempelselskapet eier andre aksjer: uten aksjenoten sendes ikke årsregnskapet.
        fs::remove_file(rot.join("2025/innsending/aarsregnskap_2025_123456789_aksjenote.pdf")).unwrap();
        let Klar::Sperret(grunn) = klar(rot, 2025, Hva::Aarsregnskap, Miljo::Test) else { panic!("skal være sperret") };
        assert!(grunn.contains("Ingenting er sendt"), "{grunn}");
        let mut falsk = Falsk::default();
        assert!(send(rot, 2025, Hva::Aarsregnskap, "send", &klient(), Miljo::Test, &mut falsk, &|_| {}).is_err());
        assert!(falsk.kall.is_empty());
        assert_eq!(kvittering(rot, 2025, Hva::Aarsregnskap), None);
    }

    #[test]
    fn referansen_og_tiden_leses_ut_av_kvitteringen() {
        assert_eq!(referanse_i("Skatteetaten kvitterte med forsendelses-id f-1."), Some("f-1".into()));
        assert_eq!(referanse_i("Dialog-id i Altinn: d-1."), None);
        assert_eq!(vis_tid("ikke en tid"), "ikke en tid");
    }

    #[test]
    fn oppsettet_sier_hva_som_mangler_uten_aa_ta_med_noekkelen() {
        let t = tempfile::tempdir().unwrap();
        let m = t.path();
        assert_eq!(oppsett(m), Oppsett::IngenNoekkel);
        oppsett::ny_noekkel(m).unwrap();
        assert!(matches!(oppsett(m), Oppsett::Ufullstendig(g) if g.contains("klient_id")));
        oppsett::lagre_klient(m, "klient-1", "kid-1").unwrap();
        assert_eq!(oppsett(m), Oppsett::Klar { klient_id: "klient-1".into(), miljo: Miljo::Test });
        assert!(!format!("{:?}", oppsett(m)).contains("PRIVATE"));
    }

    #[test]
    fn hvert_kall_navngis_etter_mottakeren() {
        assert_eq!(tjeneste("https://test.maskinporten.no/token"), "Maskinporten");
        assert_eq!(tjeneste("https://platform.tt02.altinn.no/authentication/x"), "Altinn");
        assert_eq!(tjeneste("https://brg.apps.tt02.altinn.no/brg/x/instances"), "Altinn");
        assert_eq!(tjeneste("https://api-test.sits.no/api/aksjonaerregister/v1/2025/1086H"), "Skatteetaten");
    }
}
