//! Leser `<år>/config.yaml` (Wenches format) til en modell. Samme regler og samme
//! feilmeldinger som `wenche.konfig`. Fødselsnummer leses bare av
//! `les_aksjonaerregisteroppgave`, og vises aldri i feilsøkingsutskrift.

use chrono::{Datelike, NaiveDate};
use yaml_rust2::{Yaml, YamlLoader};

/// Configen kan ikke leses. `felt` er stien til feltet som må rettes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KonfigFeil {
    pub melding: String,
    pub felt: String,
}

impl std::fmt::Display for KonfigFeil {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.melding)
    }
}

fn feil<T>(melding: String, felt: &str) -> Result<T, KonfigFeil> {
    Err(KonfigFeil { melding, felt: felt.to_string() })
}

#[derive(Debug, Clone, Default)]
pub struct Selskap {
    pub navn: String,
    pub org_nummer: String,
    pub daglig_leder: String,
    pub styreleder: String,
    pub forretningsadresse: String,
    pub stiftelsesaar: i32,
    pub aksjekapital: f64,
    pub kontakt_epost: String,
    pub stiftelsesdato: Option<NaiveDate>,
    pub tinginnskudd_ved_stiftelse: f64,
    pub innbetalt_overkurs: f64,
    pub innbetalt_aksjekapital: Option<f64>,
}

#[derive(Debug, Clone, Default)]
pub struct Resultatregnskap {
    pub salgsinntekter: f64,
    pub andre_driftsinntekter: f64,
    pub loennskostnader: f64,
    pub avskrivninger: f64,
    pub andre_driftskostnader: f64,
    pub utbytte_fra_datterselskap: f64,
    pub utbytte_fra_andre_aksjer: f64,
    pub andre_finansinntekter: f64,
    pub gevinst_ved_realisasjon_av_aksjer: f64,
    pub rentekostnader: f64,
    pub andre_finanskostnader: f64,
    pub tap_ved_realisasjon_av_aksjer: f64,
    pub skattekostnad: f64,
}

impl Resultatregnskap {
    pub fn sum_driftsinntekter(&self) -> f64 {
        self.salgsinntekter + self.andre_driftsinntekter
    }
    pub fn sum_driftskostnader(&self) -> f64 {
        self.loennskostnader + self.avskrivninger + self.andre_driftskostnader
    }
    pub fn driftsresultat(&self) -> f64 {
        self.sum_driftsinntekter() - self.sum_driftskostnader()
    }
    pub fn sum_utbytte(&self) -> f64 {
        self.utbytte_fra_datterselskap + self.utbytte_fra_andre_aksjer
    }
    pub fn sum_finansinntekter(&self) -> f64 {
        self.sum_utbytte() + self.andre_finansinntekter + self.gevinst_ved_realisasjon_av_aksjer
    }
    pub fn sum_finanskostnader(&self) -> f64 {
        self.rentekostnader + self.andre_finanskostnader + self.tap_ved_realisasjon_av_aksjer
    }
    pub fn resultat_foer_skatt(&self) -> f64 {
        self.driftsresultat() + self.sum_finansinntekter() - self.sum_finanskostnader()
    }
    pub fn aarsresultat(&self) -> f64 {
        self.resultat_foer_skatt() - self.skattekostnad
    }
}

#[derive(Debug, Clone, Default)]
pub struct Balanse {
    pub aksjer_i_datterselskap: f64,
    pub andre_aksjer: f64,
    pub langsiktige_fordringer: f64,
    pub kortsiktige_fordringer: f64,
    pub bankinnskudd: f64,
    pub aksjekapital: f64,
    pub overkursfond: f64,
    pub annen_egenkapital: f64,
    pub laan_fra_aksjonaer: f64,
    pub andre_langsiktige_laan: f64,
    pub leverandoergjeld: f64,
    pub betalbar_skatt: f64,
    pub skyldige_offentlige_avgifter: f64,
    pub avsatt_utbytte: f64,
    pub annen_kortsiktig_gjeld: f64,
}

impl Balanse {
    pub fn sum_anleggsmidler(&self) -> f64 {
        self.aksjer_i_datterselskap + self.andre_aksjer + self.langsiktige_fordringer
    }
    pub fn sum_omloepsmidler(&self) -> f64 {
        self.kortsiktige_fordringer + self.bankinnskudd
    }
    pub fn sum_eiendeler(&self) -> f64 {
        self.sum_anleggsmidler() + self.sum_omloepsmidler()
    }
    pub fn sum_egenkapital(&self) -> f64 {
        self.aksjekapital + self.overkursfond + self.annen_egenkapital
    }
    pub fn sum_langsiktig_gjeld(&self) -> f64 {
        self.laan_fra_aksjonaer + self.andre_langsiktige_laan
    }
    pub fn sum_kortsiktig_gjeld(&self) -> f64 {
        self.leverandoergjeld + self.betalbar_skatt + self.skyldige_offentlige_avgifter + self.avsatt_utbytte + self.annen_kortsiktig_gjeld
    }
    pub fn sum_egenkapital_og_gjeld(&self) -> f64 {
        self.sum_egenkapital() + self.sum_langsiktig_gjeld() + self.sum_kortsiktig_gjeld()
    }
    pub fn differanse(&self) -> f64 {
        self.sum_eiendeler() - self.sum_egenkapital_og_gjeld()
    }
    pub fn er_i_balanse(&self) -> bool {
        self.differanse().abs() < 0.01
    }
}

#[derive(Debug, Clone, Default)]
pub struct Aarsregnskap {
    pub selskap: Selskap,
    pub regnskapsaar: i32,
    pub resultat: Resultatregnskap,
    pub balanse: Balanse,
    pub fjor_resultat: Resultatregnskap,
    pub fjor_balanse: Balanse,
    /// Samlet utbytte utbetalt til aksjonærene i året.
    pub utbytte_utbetalt: f64,
    pub regnskapsstart: Option<NaiveDate>,
    pub regnskapsslutt: Option<NaiveDate>,
    /// Går også inn som årsverk i årsregnskapet.
    pub antall_ansatte: i64,
}

impl Aarsregnskap {
    /// Første dag i regnskapsperioden. 1. januar med mindre noe annet er oppgitt.
    pub fn periode_start(&self) -> NaiveDate {
        self.regnskapsstart.or_else(|| NaiveDate::from_ymd_opt(self.regnskapsaar, 1, 1)).unwrap_or_default()
    }
    /// Siste dag i regnskapsperioden. 31. desember med mindre noe annet er oppgitt.
    pub fn periode_slutt(&self) -> NaiveDate {
        self.regnskapsslutt.or_else(|| NaiveDate::from_ymd_opt(self.regnskapsaar, 12, 31)).unwrap_or_default()
    }
    pub fn er_foerste_regnskapsaar(&self) -> bool {
        let i_perioden = self.selskap.stiftelsesdato.is_some_and(|s| self.periode_start() <= s && s <= self.periode_slutt());
        self.selskap.stiftelsesaar >= self.regnskapsaar || i_perioden
    }
}

/// En aksjonær i aksjonærregisteroppgaven. Den eneste modellen som bærer fødselsnummer.
#[derive(Clone, Default)]
pub struct Aksjonaer {
    pub navn: String,
    pub fodselsnummer: String,
    /// Aksjer eid per 31.12.
    pub antall_aksjer: i64,
    pub aksjeklasse: String,
    pub utbytte_utbetalt: f64,
    pub innbetalt_kapital_per_aksje: f64,
}

impl std::fmt::Debug for Aksjonaer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Aksjonaer")
            .field("navn", &self.navn)
            .field("fodselsnummer", &"(skjult)")
            .field("antall_aksjer", &self.antall_aksjer)
            .field("aksjeklasse", &self.aksjeklasse)
            .field("utbytte_utbetalt", &self.utbytte_utbetalt)
            .field("innbetalt_kapital_per_aksje", &self.innbetalt_kapital_per_aksje)
            .finish()
    }
}

/// Aksjonærregisteroppgaven (RF-1086). Tallene i regnskapet leses ikke.
#[derive(Debug, Clone, Default)]
pub struct Aksjonaerregisteroppgave {
    pub selskap: Selskap,
    pub regnskapsaar: i32,
    pub aksjonaerer: Vec<Aksjonaer>,
    /// Generalforsamlingens vedtak om utbytte. Påkrevd bare når det er utbetalt utbytte.
    pub utbytte_vedtaksdato: Option<NaiveDate>,
}

impl Aksjonaerregisteroppgave {
    pub fn totalt_antall_aksjer(&self) -> i64 {
        self.aksjonaerer.iter().map(|a| a.antall_aksjer).sum()
    }
    pub fn totalt_utbytte_utbetalt(&self) -> f64 {
        self.aksjonaerer.iter().fold(0.0, |sum, a| sum + a.utbytte_utbetalt)
    }
}

// --- YAML ----------------------------------------------------------------------

static MANGLER: Yaml = Yaml::BadValue;

fn hent<'a>(seksjon: &'a Yaml, nokkel: &str) -> &'a Yaml {
    seksjon.as_hash().and_then(|h| h.get(&Yaml::String(nokkel.to_string()))).unwrap_or(&MANGLER)
}

fn er_tom(y: &Yaml) -> bool {
    match y {
        Yaml::Null | Yaml::BadValue => true,
        Yaml::String(s) => s.trim().is_empty(),
        _ => false,
    }
}

/// Verdien slik brukeren skrev den, til feilmeldinger.
fn vist(y: &Yaml) -> String {
    match y {
        Yaml::String(s) | Yaml::Real(s) => s.clone(),
        Yaml::Integer(i) => i.to_string(),
        Yaml::Boolean(b) => b.to_string(),
        _ => "noe som ikke er en verdi".into(),
    }
}

fn tekst(y: &Yaml) -> String {
    if matches!(y, Yaml::Null | Yaml::BadValue) { String::new() } else { vist(y) }
}

fn som_tall(y: &Yaml) -> Option<f64> {
    match y {
        Yaml::Integer(i) => Some(*i as f64),
        Yaml::Real(s) | Yaml::String(s) => s.trim().parse::<f64>().ok().filter(|v| v.is_finite()),
        _ => None,
    }
}

/// Valgfritt tallfelt. Tomt er 0.
fn tall(y: &Yaml, felt: &str) -> Result<f64, KonfigFeil> {
    if er_tom(y) {
        return Ok(0.0);
    }
    som_tall(y).ok_or(()).or_else(|()| feil(format!("{felt} må være et tall (fikk «{}»).", vist(y)), felt))
}

fn valgfritt_tall(y: &Yaml, felt: &str) -> Result<Option<f64>, KonfigFeil> {
    if er_tom(y) { Ok(None) } else { tall(y, felt).map(Some) }
}

fn heltall(y: &Yaml, felt: &str) -> Result<i64, KonfigFeil> {
    if er_tom(y) {
        return Ok(0);
    }
    som_tall(y).filter(|v| v.fract() == 0.0).map(|v| v as i64).ok_or(()).or_else(|()| feil(format!("{felt} må være et heltall (fikk «{}»).", vist(y)), felt))
}

fn paakrevd_tall(y: &Yaml, felt: &str, etikett: &str, hvor: &str, hel: bool) -> Result<f64, KonfigFeil> {
    if er_tom(y) {
        return feil(format!("{etikett} mangler {hvor}."), felt);
    }
    som_tall(y).filter(|v| !hel || v.fract() == 0.0).ok_or(()).or_else(|()| feil(format!("{etikett} må være et tall (fikk «{}»).", vist(y)), felt))
}

fn dato(y: &Yaml, felt: &str) -> Result<Option<NaiveDate>, KonfigFeil> {
    if er_tom(y) {
        return Ok(None);
    }
    let t = vist(y);
    let d = t.trim().split('T').next().unwrap_or("");
    let gyldig = d.len() == 10 && d.as_bytes()[4] == b'-' && d.as_bytes()[7] == b'-';
    match NaiveDate::parse_from_str(d, "%Y-%m-%d") {
        Ok(v) if gyldig => Ok(Some(v)),
        _ => feil(format!("«{t}» er ikke en gyldig dato. Bruk formatet ÅÅÅÅ-MM-DD."), felt),
    }
}

/// En påkrevd seksjon med undernøkler.
fn seksjon<'a>(rot: &'a Yaml, navn: &str) -> Result<&'a Yaml, KonfigFeil> {
    let v = hent(rot, navn);
    if matches!(v, Yaml::Null | Yaml::BadValue) {
        let navn_tekst = match navn {
            "selskap" => "Selskapsopplysningene".to_string(),
            "resultatregnskap" => "Resultatregnskapet".to_string(),
            "balanse" => "Balansen".to_string(),
            "regnskapsaar" => "Regnskapsåret".to_string(),
            "aksjonaerer" => "Aksjonærene".to_string(),
            _ => format!("Seksjonen «{navn}»"),
        };
        return feil(format!("{navn_tekst} mangler i configen."), navn);
    }
    if v.as_hash().is_none() {
        return feil(format!("{navn} i configen må være en seksjon med undernøkler."), navn);
    }
    Ok(v)
}

/// Et felt som må finnes i configen (verdien kan være tom).
fn maa_finnes<'a>(s: &'a Yaml, nokkel: &str, felt: &str) -> Result<&'a Yaml, KonfigFeil> {
    match s.as_hash().and_then(|h| h.get(&Yaml::String(nokkel.to_string()))) {
        Some(v) => Ok(v),
        None => feil(format!("Feltet «{felt}» mangler i configen."), felt),
    }
}

pub fn les_raa(yaml: &str) -> Result<Yaml, KonfigFeil> {
    let mut dok = YamlLoader::load_from_str(yaml).map_err(|e| KonfigFeil { melding: format!("config.yaml er ikke gyldig YAML: {e}"), felt: String::new() })?;
    let rot = if dok.is_empty() { Yaml::Hash(Default::default()) } else { dok.remove(0) };
    match rot {
        Yaml::Null => Ok(Yaml::Hash(Default::default())),
        Yaml::Hash(_) => Ok(rot),
        _ => feil("config.yaml inneholder ikke en config (forventet nøkler som selskap og regnskapsaar).".into(), ""),
    }
}

pub fn les_selskap(rot: &Yaml) -> Result<Selskap, KonfigFeil> {
    let s = seksjon(rot, "selskap")?;
    Ok(Selskap {
        navn: tekst(maa_finnes(s, "navn", "selskap.navn")?),
        org_nummer: tekst(maa_finnes(s, "org_nummer", "selskap.org_nummer")?).trim().to_string(),
        daglig_leder: tekst(hent(s, "daglig_leder")),
        styreleder: tekst(hent(s, "styreleder")),
        forretningsadresse: tekst(maa_finnes(s, "forretningsadresse", "selskap.forretningsadresse")?),
        stiftelsesaar: paakrevd_tall(hent(s, "stiftelsesaar"), "selskap.stiftelsesaar", "Stiftelsesår", "i selskapsopplysningene", true)? as i32,
        aksjekapital: paakrevd_tall(hent(s, "aksjekapital"), "selskap.aksjekapital", "Aksjekapital", "i selskapsopplysningene", false)?,
        kontakt_epost: tekst(hent(s, "kontakt_epost")),
        stiftelsesdato: dato(hent(s, "stiftelsesdato"), "selskap.stiftelsesdato")?,
        tinginnskudd_ved_stiftelse: tall(hent(s, "tinginnskudd_ved_stiftelse"), "selskap.tinginnskudd_ved_stiftelse")?,
        innbetalt_overkurs: tall(hent(s, "innbetalt_overkurs"), "selskap.innbetalt_overkurs")?,
        innbetalt_aksjekapital: valgfritt_tall(hent(s, "innbetalt_aksjekapital"), "selskap.innbetalt_aksjekapital")?,
    })
}

fn les_resultat(r: &Yaml, felt: &str) -> Result<Resultatregnskap, KonfigFeil> {
    let t = |sti: &str, nokkel: &str| tall(hent(hent(r, sti), nokkel), &format!("{felt}.{sti}.{nokkel}"));
    Ok(Resultatregnskap {
        salgsinntekter: t("driftsinntekter", "salgsinntekter")?,
        andre_driftsinntekter: t("driftsinntekter", "andre_driftsinntekter")?,
        loennskostnader: t("driftskostnader", "loennskostnader")?,
        avskrivninger: t("driftskostnader", "avskrivninger")?,
        andre_driftskostnader: t("driftskostnader", "andre_driftskostnader")?,
        utbytte_fra_datterselskap: t("finansposter", "utbytte_fra_datterselskap")?,
        utbytte_fra_andre_aksjer: t("finansposter", "utbytte_fra_andre_aksjer")?,
        andre_finansinntekter: t("finansposter", "andre_finansinntekter")?,
        gevinst_ved_realisasjon_av_aksjer: t("finansposter", "gevinst_ved_realisasjon_av_aksjer")?,
        rentekostnader: t("finansposter", "rentekostnader")?,
        andre_finanskostnader: t("finansposter", "andre_finanskostnader")?,
        tap_ved_realisasjon_av_aksjer: t("finansposter", "tap_ved_realisasjon_av_aksjer")?,
        skattekostnad: tall(hent(r, "skattekostnad"), &format!("{felt}.skattekostnad"))?,
    })
}

fn les_balanse(b: &Yaml, felt: &str) -> Result<Balanse, KonfigFeil> {
    let t = |sti: &str, nokkel: &str| {
        let seksjon = sti.split('.').fold(b, hent);
        tall(hent(seksjon, nokkel), &format!("{felt}.{sti}.{nokkel}"))
    };
    let (am, om) = ("eiendeler.anleggsmidler", "eiendeler.omloepmidler");
    let (ek, lg, kg) = ("egenkapital_og_gjeld.egenkapital", "egenkapital_og_gjeld.langsiktig_gjeld", "egenkapital_og_gjeld.kortsiktig_gjeld");
    Ok(Balanse {
        aksjer_i_datterselskap: t(am, "aksjer_i_datterselskap")?,
        andre_aksjer: t(am, "andre_aksjer")?,
        langsiktige_fordringer: t(am, "langsiktige_fordringer")?,
        kortsiktige_fordringer: t(om, "kortsiktige_fordringer")?,
        bankinnskudd: t(om, "bankinnskudd")?,
        aksjekapital: t(ek, "aksjekapital")?,
        overkursfond: t(ek, "overkursfond")?,
        annen_egenkapital: t(ek, "annen_egenkapital")?,
        laan_fra_aksjonaer: t(lg, "laan_fra_aksjonaer")?,
        andre_langsiktige_laan: t(lg, "andre_langsiktige_laan")?,
        leverandoergjeld: t(kg, "leverandoergjeld")?,
        betalbar_skatt: t(kg, "betalbar_skatt")?,
        skyldige_offentlige_avgifter: t(kg, "skyldige_offentlige_avgifter")?,
        avsatt_utbytte: t(kg, "avsatt_utbytte")?,
        annen_kortsiktig_gjeld: t(kg, "annen_kortsiktig_gjeld")?,
    })
}

/// Årsregnskapet (også grunnlaget for skattemeldingen) fra `config.yaml`.
pub fn les_aarsregnskap(yaml: &str) -> Result<Aarsregnskap, KonfigFeil> {
    let rot = les_raa(yaml)?;
    let selskap = les_selskap(&rot)?;
    let resultat = les_resultat(seksjon(&rot, "resultatregnskap")?, "resultatregnskap")?;
    let balanse = les_balanse(seksjon(&rot, "balanse")?, "balanse")?;
    let fa = hent(&rot, "foregaaende_aar");
    // Seksjoner som mangler gir tomme modeller (første regnskapsår).
    let fjor_resultat = les_resultat(hent(fa, "resultatregnskap"), "foregaaende_aar.resultatregnskap")?;
    let fjor_balanse = les_balanse(hent(fa, "balanse"), "foregaaende_aar.balanse")?;
    let regnskapsaar = paakrevd_tall(hent(&rot, "regnskapsaar"), "regnskapsaar", "Regnskapsår", "i configen", true)? as i32;
    let mut utbytte_utbetalt = 0.0;
    for (i, a) in hent(&rot, "aksjonaerer").as_vec().into_iter().flatten().enumerate() {
        if a.as_hash().is_some() {
            utbytte_utbetalt += tall(hent(a, "utbytte_utbetalt"), &format!("aksjonaerer[{}].utbytte_utbetalt", i + 1))?;
        }
    }
    let noter = hent(&rot, "noter");
    if !matches!(noter, Yaml::Null | Yaml::BadValue | Yaml::Hash(_)) {
        return feil("noter i configen må være en seksjon med undernøkler.".into(), "noter");
    }
    let r = Aarsregnskap {
        selskap,
        regnskapsaar,
        resultat,
        balanse,
        fjor_resultat,
        fjor_balanse,
        utbytte_utbetalt,
        regnskapsstart: dato(hent(&rot, "regnskapsstart"), "regnskapsstart")?,
        regnskapsslutt: dato(hent(&rot, "regnskapsslutt"), "regnskapsslutt")?,
        antall_ansatte: heltall(hent(noter, "antall_ansatte"), "noter.antall_ansatte")?,
    };
    if NaiveDate::from_ymd_opt(r.regnskapsaar, 1, 1).is_none() || !(1000..=9999).contains(&r.periode_slutt().year()) {
        return feil(format!("Regnskapsår må være et tall (fikk «{}»).", r.regnskapsaar), "regnskapsaar");
    }
    Ok(r)
}

/// Fødselsnummeret som tekst. YAML leser et tall uten anførselstegn som heltall og mister
/// en ledende null, så et tisifret heltall får nullen tilbake.
fn fodselsnummer(y: &Yaml) -> String {
    match y {
        Yaml::Integer(i) if (1_000_000_000..10_000_000_000).contains(i) => format!("0{i}"),
        _ => tekst(y),
    }
}

fn les_aksjonaerer(rot: &Yaml) -> Result<Vec<Aksjonaer>, KonfigFeil> {
    let liste = match hent(rot, "aksjonaerer") {
        Yaml::Array(l) => l.as_slice(),
        y if er_tom(y) => &[],
        Yaml::Hash(h) if h.is_empty() => &[],
        _ => return feil("aksjonaerer i configen må være en liste.".into(), "aksjonaerer"),
    };
    let mut ut = Vec::new();
    for (i, a) in liste.iter().enumerate() {
        let felt = format!("aksjonaerer[{}]", i + 1);
        if a.as_hash().is_none() {
            return feil(format!("Aksjonær {} i configen må ha undernøkler (navn, fodselsnummer, antall_aksjer).", i + 1), &felt);
        }
        ut.push(Aksjonaer {
            navn: tekst(hent(a, "navn")),
            fodselsnummer: fodselsnummer(hent(a, "fodselsnummer")),
            antall_aksjer: heltall(hent(a, "antall_aksjer"), &format!("{felt}.antall_aksjer"))?,
            aksjeklasse: tekst(maa_finnes(a, "aksjeklasse", &format!("{felt}.aksjeklasse"))?),
            utbytte_utbetalt: tall(hent(a, "utbytte_utbetalt"), &format!("{felt}.utbytte_utbetalt"))?,
            innbetalt_kapital_per_aksje: tall(hent(a, "innbetalt_kapital_per_aksje"), &format!("{felt}.innbetalt_kapital_per_aksje"))?,
        });
    }
    Ok(ut)
}

/// Året configen gjelder.
pub fn les_regnskapsaar(yaml: &str) -> Result<i32, KonfigFeil> {
    Ok(paakrevd_tall(hent(&les_raa(yaml)?, "regnskapsaar"), "regnskapsaar", "Regnskapsår", "i configen", true)? as i32)
}

/// Aksjonærregisteroppgaven fra `config.yaml`.
pub fn les_aksjonaerregisteroppgave(yaml: &str) -> Result<Aksjonaerregisteroppgave, KonfigFeil> {
    let rot = les_raa(yaml)?;
    Ok(Aksjonaerregisteroppgave {
        selskap: les_selskap(&rot)?,
        regnskapsaar: paakrevd_tall(hent(&rot, "regnskapsaar"), "regnskapsaar", "Regnskapsår", "i configen", true)? as i32,
        aksjonaerer: les_aksjonaerer(&rot)?,
        utbytte_vedtaksdato: dato(hent(&rot, "utbytte_vedtaksdato"), "utbytte_vedtaksdato")?,
    })
}
