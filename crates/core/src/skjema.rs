//! Selskapsskjemaet: opplysningene i `selskap.yaml`, fylt inn i vinduet i stedet for i et
//! tekstprogram. Skjemaet fyller malen fra `ekorn start`, så forklaringene står igjen i fila,
//! og sjekker org.nr., fødselsnummer, dato og åpningsbalanse før noe skrives.
//!
//! Skjemaet brukes bare når `selskap.yaml` ikke finnes, eller fortsatt har eksempeldataene.
//! En fil med selskapets egne opplysninger skrives aldri over herfra: den rettes i fila.

use std::path::Path;

use chrono::NaiveDate;

use crate::kjerne::{self, Kontroll, EKSEMPEL_ORGNR};
use crate::regnskap::kr;
use crate::sprak::{self, Sprak};
use crate::tr;

/// Det eieren fyller inn. Beløp i hele kroner.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Skjema {
    pub navn: String,
    pub org_nummer: String,
    /// Daglig leder og styreleder: i et holdingselskap med én eier er det samme person.
    pub leder: String,
    pub adresse: String,
    pub epost: String,
    /// DD.MM.ÅÅÅÅ eller ÅÅÅÅ-MM-DD.
    pub stiftelsesdato: String,
    pub aksjekapital: i64,
    /// Aksjonæren. Har selskapet flere, legges de til i fila etterpå.
    pub eier: String,
    pub fodselsnummer: String,
    pub antall_aksjer: i64,
    pub bankinnskudd: i64,
    pub annen_egenkapital: i64,
    pub laan_fra_aksjonaer: i64,
    pub avsatt_utbytte: i64,
    pub betalbar_skatt: i64,
    pub leverandoergjeld: i64,
    pub eierposter: Vec<Eierpost>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Eierpost {
    pub selskap: String,
    pub org_nummer: String,
    /// Som skrevet, for eksempel «25» eller «33,3».
    pub eierandel_prosent: String,
    pub kostpris: i64,
    /// Kjøpt i et år Ekorn fører: da er posten ikke med i åpningsbalansen.
    pub kjopt_aar: Option<i32>,
}

/// Om skjemaet kan skrive `selskap.yaml`: fila finnes ikke, eller har fortsatt eksempelets
/// navn eller org.nr.
pub fn kan_fylles(rot: &Path) -> bool {
    let sti = rot.join("selskap.yaml");
    if !sti.exists() {
        return true;
    }
    std::fs::read_to_string(&sti).ok().and_then(|t| crate::spor::Selskap::les(&t).ok()).is_some_and(|s| s.navn == "Eksempel Holding AS" || s.org_nummer == EKSEMPEL_ORGNR)
}

fn dato(tekst: &str) -> Option<NaiveDate> {
    let t = tekst.trim();
    NaiveDate::parse_from_str(t, "%d.%m.%Y").or_else(|_| NaiveDate::parse_from_str(t, "%Y-%m-%d")).ok()
}

/// Eierandelen i prosent, med komma eller punktum.
fn prosent(tekst: &str) -> Option<f64> {
    tekst.trim().trim_end_matches('%').trim().replace(',', ".").parse::<f64>().ok().filter(|p| *p > 0.0 && *p <= 100.0)
}

/// Nummeret uten mellomrom: «915 429 882» er det samme som «915429882».
fn uten_mellomrom(t: &str) -> String {
    t.chars().filter(|c| !c.is_whitespace()).collect()
}

/// Hva som er galt med et nummer på `lengde` siffer før kontrollsifferet sjekkes: tomt, andre
/// tegn enn siffer, eller feil antall. Nummeret selv står aldri i meldingen.
enum Lengde {
    Tomt,
    IkkeSiffer,
    Feil(usize),
}

fn lengde(nummer: &str, lengde: usize) -> Option<Lengde> {
    if nummer.is_empty() {
        return Some(Lengde::Tomt);
    }
    if nummer.chars().any(|c| !c.is_ascii_digit()) {
        return Some(Lengde::IkkeSiffer);
    }
    let n = nummer.chars().count();
    (n != lengde).then_some(Lengde::Feil(n))
}

/// Feltene som må rettes, med det som er feil. Tom når skjemaet kan skrives.
/// Fødselsnummeret står aldri i en melding.
pub fn feil(s: &Skjema) -> Vec<(&'static str, String)> {
    let mut ut = Vec::new();
    if s.navn.trim().is_empty() {
        ut.push(("navn", tr!("Skriv selskapets navn, slik det står i Brønnøysundregistrene.")));
    }
    let org = uten_mellomrom(&s.org_nummer);
    if let Some(l) = lengde(&org, 9) {
        ut.push(("org_nummer", match l {
            Lengde::Tomt => tr!("Skriv organisasjonsnummeret, 9 siffer. Det står i Enhetsregisteret, på brreg.no."),
            Lengde::IkkeSiffer => tr!("Organisasjonsnummeret har bare siffer, 9 i alt."),
            Lengde::Feil(n) => tr!("Organisasjonsnummeret har 9 siffer, men du har skrevet {n} siffer.", n),
        }));
    } else if !kjerne::orgnr_ok(&org) {
        ut.push(("org_nummer", tr!("Organisasjonsnummeret har 9 siffer, men kontrollsifferet stemmer ikke. Se etter en skrivefeil, eller slå opp selskapet på brreg.no.")));
    }
    if s.leder.trim().is_empty() {
        ut.push(("leder", tr!("Skriv navnet på daglig leder og styreleder.")));
    }
    if s.adresse.trim().is_empty() {
        ut.push(("adresse", tr!("Skriv forretningsadressen, slik den står i Enhetsregisteret.")));
    }
    if !s.epost.contains('@') {
        ut.push(("epost", tr!("Skriv en e-postadresse. Skatteetaten sender tilbakemelding på aksjonærregisteroppgaven dit.")));
    }
    if dato(&s.stiftelsesdato).is_none() {
        ut.push(("stiftelsesdato", tr!("Skriv stiftelsesdatoen som DD.MM.ÅÅÅÅ, for eksempel 14.03.2025. Den står i Enhetsregisteret.")));
    }
    if s.aksjekapital < 30_000 {
        ut.push(("aksjekapital", tr!("Aksjekapitalen i et aksjeselskap er minst 30 000 kr (aksjeloven § 3-1). Tallet står i stiftelsesdokumentene.")));
    }
    if s.eier.trim().is_empty() {
        ut.push(("eier", tr!("Skriv navnet på den som eier aksjene.")));
    }
    let fnr = uten_mellomrom(&s.fodselsnummer);
    if let Some(l) = lengde(&fnr, 11) {
        ut.push(("fodselsnummer", match l {
            Lengde::Tomt => tr!("Skriv eierens fødselsnummer, 11 siffer."),
            Lengde::IkkeSiffer => tr!("Fødselsnummeret har bare siffer, 11 i alt."),
            Lengde::Feil(n) => tr!("Fødselsnummeret har 11 siffer, men du har skrevet {n} siffer.", n),
        }));
    } else if !crate::innsending::aksjonaerregister::fnr_modulus11_ok(&fnr) {
        ut.push(("fodselsnummer", tr!("Fødselsnummeret har 11 siffer, men kontrollsifrene stemmer ikke. Se etter en skrivefeil.")));
    }
    if s.antall_aksjer <= 0 {
        ut.push(("antall_aksjer", tr!("Skriv hvor mange aksjer eieren har, for eksempel 300.")));
    }
    for p in &s.eierposter {
        if p.selskap.trim().is_empty() {
            ut.push(("eierpost.selskap", tr!("Skriv navnet på selskapet aksjene er i.")));
        }
        if !kjerne::orgnr_ok(&uten_mellomrom(&p.org_nummer)) {
            ut.push(("eierpost.org_nummer", tr!("Organisasjonsnummeret til {selskap} stemmer ikke: 9 siffer med riktig kontrollsiffer.", selskap = p.selskap.trim())));
        }
        if prosent(&p.eierandel_prosent).is_none() {
            ut.push(("eierpost.eierandel_prosent", tr!("Skriv eierandelen i {selskap} i prosent, et tall over 0 og høyst 100.", selskap = p.selskap.trim())));
        }
        if p.kostpris <= 0 {
            ut.push(("eierpost.kostpris", tr!("Skriv hva aksjene i {selskap} kostet.", selskap = p.selskap.trim())));
        }
    }
    let eiendeler = s.bankinnskudd + s.eierposter.iter().filter(|p| p.kjopt_aar.is_none()).map(|p| p.kostpris).sum::<i64>();
    let ek_gjeld = s.aksjekapital + s.annen_egenkapital + s.laan_fra_aksjonaer + s.avsatt_utbytte + s.betalbar_skatt + s.leverandoergjeld;
    if eiendeler != ek_gjeld {
        let (e, g, f) = (kr(eiendeler * 100), kr(ek_gjeld * 100), kr((ek_gjeld - eiendeler).abs() * 100));
        let mut m = tr!("Åpningsbalansen går ikke opp: eiendeler er {e}, egenkapital og gjeld er {g}. Forskjellen er {f}. Eiendelene er bankinnskuddet og eierpostene som ikke er kjøpt i et år du fører i Ekorn. Er det gjeld fra i fjor, er annen egenkapital lavere med like mye.", e, g, f);
        if !s.eierposter.is_empty() {
            m.push(' ');
            m.push_str(&tr!("Se også kjøpsåret under «Aksjer selskapet eier» lenger ned: aksjer kjøpt før det første året i Ekorn hører med i åpningsbalansen, og da står kjøpsåret tomt."));
        }
        ut.push(("aapningsbalanse", m));
    }
    ut
}

/// Setter verdien til `nokkel` i seksjonen, og beholder kommentaren bak den. `kommentar`
/// erstatter kommentaren når den er gitt.
fn sett(linjer: &mut [String], seksjon: &str, nokkel: &str, verdi: &str, kommentar: Option<&str>) {
    let Some(start) = linjer.iter().position(|l| l == &format!("{seksjon}:")) else { return };
    let slutt = linjer.iter().enumerate().skip(start + 1).find(|(_, l)| !l.is_empty() && !l.starts_with(' ') && !l.starts_with('#')).map_or(linjer.len(), |(i, _)| i);
    for l in &mut linjer[start + 1..slutt] {
        let rest = l.trim_start();
        let rest = rest.strip_prefix("- ").unwrap_or(rest);
        if let Some(etter) = rest.strip_prefix(&format!("{nokkel}:")) {
            let foer = l[..l.len() - etter.len()].to_string();
            // `etter` er « verdi      # kommentar»: verdien, fyll, så to mellomrom og kommentaren.
            let (gammel, kom) = match etter.find("  #") {
                Some(i) => (&etter[..i], etter[i..].to_string()),
                None => (etter, String::new()),
            };
            let kom = kommentar.map_or(kom, |k| format!("  # {k}"));
            let ny = format!(" {verdi}");
            *l = if kom.is_empty() { format!("{foer}{ny}") } else { format!("{foer}{ny:<w$}{kom}", w = gammel.len()) };
            return;
        }
    }
}

fn sitat(t: &str) -> String {
    format!("\"{}\"", t.trim().replace('\\', "\\\\").replace('"', "\\\""))
}

/// Malen fylt med skjemaet.
pub fn yaml(mal: &str, s: &Skjema) -> String {
    let mut linjer: Vec<String> = mal.lines().map(str::to_string).collect();
    let stiftet = dato(&s.stiftelsesdato);
    let sel = [
        ("navn", sitat(&s.navn)),
        ("org_nummer", sitat(&uten_mellomrom(&s.org_nummer))),
        ("daglig_leder", sitat(&s.leder)),
        ("styreleder", sitat(&s.leder)),
        ("forretningsadresse", sitat(&s.adresse)),
        ("kontakt_epost", sitat(&s.epost)),
        ("stiftelsesaar", stiftet.map(|d| chrono::Datelike::year(&d).to_string()).unwrap_or_default()),
        ("stiftelsesdato", sitat(&stiftet.map(|d| d.format("%Y-%m-%d").to_string()).unwrap_or_default())),
        ("aksjekapital", s.aksjekapital.to_string()),
    ];
    for (k, v) in &sel {
        sett(&mut linjer, "selskap", k, v, None);
    }
    // Innbetalt per aksje: med øre når aksjekapitalen ikke deles likt.
    let per_aksje = if s.antall_aksjer > 0 && s.aksjekapital % s.antall_aksjer == 0 { (s.aksjekapital / s.antall_aksjer).to_string() } else if s.antall_aksjer > 0 { format!("{:.2}", s.aksjekapital as f64 / s.antall_aksjer as f64) } else { "0".into() };
    sett(&mut linjer, "aksjonaerer", "navn", &sitat(&s.eier), None);
    sett(&mut linjer, "aksjonaerer", "fodselsnummer", &sitat(&uten_mellomrom(&s.fodselsnummer)), Some(if sprak::naa() == Sprak::En { "11 digits" } else { "11 siffer" }));
    sett(&mut linjer, "aksjonaerer", "antall_aksjer", &s.antall_aksjer.to_string(), None);
    sett(&mut linjer, "aksjonaerer", "innbetalt_kapital_per_aksje", &per_aksje, Some(&format!("{} / {} = {per_aksje}", s.aksjekapital, s.antall_aksjer)));
    for (k, v) in [("bankinnskudd", s.bankinnskudd), ("annen_egenkapital", s.annen_egenkapital), ("laan_fra_aksjonaer", s.laan_fra_aksjonaer), ("avsatt_utbytte", s.avsatt_utbytte), ("betalbar_skatt", s.betalbar_skatt), ("leverandoergjeld", s.leverandoergjeld)] {
        sett(&mut linjer, "aapningsbalanse", k, &v.to_string(), None);
    }
    // Eierpostene: eksempelets post ut, forklaringene (kommentarene) beholdes.
    if let Some(start) = linjer.iter().position(|l| l == "eierposter:") {
        let slutt = linjer.iter().enumerate().skip(start + 1).find(|(_, l)| l.is_empty() || (!l.starts_with(' ') && !l.starts_with('#'))).map_or(linjer.len(), |(i, _)| i);
        let kommentarer: Vec<String> = linjer[start + 1..slutt].iter().filter(|l| l.trim_start().starts_with('#')).cloned().collect();
        let mut nye = Vec::new();
        for p in &s.eierposter {
            nye.push(format!("  - selskap: {}", sitat(&p.selskap)));
            nye.push(format!("    org_nummer: {}", sitat(&uten_mellomrom(&p.org_nummer))));
            nye.push(format!("    eierandel_prosent: {}", prosent(&p.eierandel_prosent).map_or_else(String::new, |x| if x.fract() == 0.0 { format!("{x:.0}") } else { format!("{x}") })));
            nye.push(format!("    kostpris: {}", p.kostpris));
            if let Some(a) = p.kjopt_aar {
                nye.push(format!("    kjopt_aar: {a}"));
            }
        }
        let hode = if s.eierposter.is_empty() { "eierposter: []".to_string() } else { "eierposter:".to_string() };
        let ny: Vec<String> = std::iter::once(hode).chain(nye).chain(kommentarer).collect();
        linjer.splice(start..slutt, ny);
    }
    // Det som bare gjaldt eksempelet: hodet om å bytte ut eksempeldataene, og forklaringer
    // som viser til eksempelets tall.
    if linjer.first().is_some_and(|l| l.starts_with("# Stamdata for selskapet") || l.starts_with("# The company's master data")) {
        let slutt = linjer.iter().position(|l| l.starts_with("# selskap.yaml")).unwrap_or(0);
        let hode = if sprak::naa() == Sprak::En { "# The company's master data (selskap.yaml), filled in from the form in Ekorn." } else { "# Stamdata for selskapet (selskap.yaml), fylt inn fra skjemaet i Ekorn." };
        linjer.splice(0..slutt, [hode.to_string()]);
    }
    for l in &mut linjer {
        for rest in [" (her: brukt til å finansiere eierposten under).", " (here: used to pay for the shareholding below)."] {
            if l.ends_with(rest) {
                l.truncate(l.len() - rest.len());
                l.push('.');
            }
        }
    }
    // En kommentarlinje som var bare eksempelets forklaring, er nå tom: den går ut.
    linjer.retain(|l| !(l.starts_with(' ') && l.trim() == "#."));
    linjer.retain(|l| !l.trim().starts_with("# synthetic test number"));
    let mut ut = linjer.join("\n");
    ut.push('\n');
    ut
}

/// Skriver `selskap.yaml` fra skjemaet, og `.gitignore` hvis den mangler.
pub fn skriv(rot: &Path, s: &Skjema) -> Result<Kontroll, String> {
    if !kan_fylles(rot) {
        return Err(tr!("selskap.yaml har allerede selskapets egne opplysninger, og skjemaet skriver ikke over dem. Rett dem i fila. Ingenting er endret."));
    }
    let feil = feil(s);
    if !feil.is_empty() {
        return Err(format!("{}\n{}", tr!("selskap.yaml er ikke skrevet. Rett dette først:"), feil.iter().map(|(_, m)| format!("  - {m}")).collect::<Vec<_>>().join("\n")));
    }
    let mal = kjerne::MAL_SELSKAP.iter().find(|(sp, _)| *sp == sprak::naa()).map_or(kjerne::MAL_SELSKAP[0].1, |(_, m)| *m);
    let tekst = yaml(mal, s);
    // Det som skrives, skal leses likt tilbake.
    let lest = crate::spor::Selskap::les(&tekst).map_err(|e| tr!("selskap.yaml ble ikke riktig ({e}). Ingenting er endret.", e))?;
    if lest.navn != s.navn.trim() || lest.org_nummer != uten_mellomrom(&s.org_nummer) {
        return Err(tr!("selskap.yaml ble ikke riktig. Ingenting er endret."));
    }
    std::fs::create_dir_all(rot).map_err(|e| tr!("Kunne ikke lage mappa {mappe}: {e}", mappe = rot.display(), e))?;
    let sti = rot.join("selskap.yaml");
    let midl = rot.join(".selskap.yaml.ny");
    std::fs::write(&midl, &tekst).and_then(|()| std::fs::rename(&midl, &sti)).map_err(|e| tr!("Kunne ikke skrive {fil}: {e}", fil = "selskap.yaml", e))?;
    let mut linjer = vec![tr!("{navn} er lagret i selskap.yaml. Fila forklarer hvert felt. Har selskapet flere aksjonærer, legger du dem til der.", navn = s.navn.trim())];
    let mut filer = vec![sti];
    if !rot.join(".gitignore").exists() {
        let k = kjerne::start(rot)?;
        linjer.extend(k.linjer.into_iter().filter(|l| l.contains(".gitignore")));
        filer.extend(k.filer);
    }
    Ok(Kontroll { linjer, avvik: Vec::new(), filer })
}
