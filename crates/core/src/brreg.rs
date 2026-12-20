//! Oppslag i Enhetsregisteret, Brønnøysundregistrenes åpne API (data.brreg.no): søk på navn
//! eller organisasjonsnummer, og fyll selskapsskjemaet med det registeret vet. Og det siste
//! årsregnskapet selskapet har sendt inn, fra Regnskapsregisteret, til åpningsbalansen.
//!
//! Dette er det eneste i selskapsskjemaet som går ut av maskinen, og bare når eieren ber om
//! det. Det som sendes er det eieren skrev i søkefeltet, eller organisasjonsnummeret når
//! årsregnskapet hentes. Elleve siffer sendes aldri: det kan være et fødselsnummer.
//! Fødselsdatoene i rollene leses ikke og lagres ikke.

use serde_json::Value;

use crate::kjerne::orgnr_ok;
use crate::skjema::Skjema;
use crate::tr;

const API: &str = "https://data.brreg.no/enhetsregisteret/api/enheter";
const REGNSKAP_API: &str = "https://data.brreg.no/regnskapsregisteret/regnskap";
/// Så mange treff hentes og vises: mer enn det er et tegn på at søket bør være smalere.
pub const ANTALL: usize = 10;

/// Det eieren skrev, tolket: et navn å søke på, eller et organisasjonsnummer å slå opp.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Sok {
    Navn(String),
    OrgNummer(String),
}

/// Ett treff i søket.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Treff {
    pub org_nummer: String,
    pub navn: String,
    /// Organisasjonsformen, som «AS».
    pub form: String,
    /// Poststedet, fra forretningsadressen eller postadressen.
    pub sted: String,
    /// Det eieren bør vite før selskapet velges: konkurs, avvikling.
    pub merknad: Option<String>,
}

/// Det registeret vet om selskapet, og som skjemaet har felt for.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Enhet {
    pub org_nummer: String,
    pub navn: String,
    pub form: String,
    /// Forretningsadressen på én linje.
    pub adresse: String,
    /// ISO-dato.
    pub stiftelsesdato: Option<String>,
    /// Hele kroner. Bare når kapitalen er aksjekapital i kroner.
    pub aksjekapital: Option<i64>,
    pub antall_aksjer: Option<i64>,
    /// Styrets leder, ellers daglig leder.
    pub leder: Option<String>,
    pub merknad: Option<String>,
}

pub fn tolk_sporsmaal(tekst: &str) -> Result<Sok, String> {
    let t = tekst.trim();
    let sifre: String = t.chars().filter(|c| !c.is_whitespace()).collect();
    if !sifre.is_empty() && sifre.chars().all(|c| c.is_ascii_digit()) {
        return match sifre.len() {
            9 if orgnr_ok(&sifre) => Ok(Sok::OrgNummer(sifre)),
            9 => Err(tr!("Det er ni siffer, men kontrollsifferet stemmer ikke. Se etter en skrivefeil, eller søk på navnet.")),
            11 => Err(tr!("Elleve siffer ser ut som et fødselsnummer. Det sendes ikke. Søk på selskapets navn eller organisasjonsnummer (9 siffer).")),
            _ => Err(tr!("Et organisasjonsnummer har 9 siffer. Du kan også søke på navnet.")),
        };
    }
    if t.chars().count() < 2 {
        return Err(tr!("Skriv minst to tegn av navnet, eller organisasjonsnummeret (9 siffer)."));
    }
    Ok(Sok::Navn(t.to_string()))
}

/// Prosentkoder alt utenom bokstaver, tall og `-._~` (RFC 3986).
fn kodet(tekst: &str) -> String {
    tekst.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-._~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// Søket slik navnet er skrevet: ordene etter hverandre.
pub fn sok_url(navn: &str) -> String {
    format!("{API}?navn={}&navnMetodeForSoek=FORTLOEPENDE&size={ANTALL}", kodet(navn))
}

/// Det løsere søket, der hvert ord teller for seg: brukes bare når det strenge ikke gir treff.
pub fn loest_sok_url(navn: &str) -> String {
    format!("{API}?navn={}&size={ANTALL}", kodet(navn))
}

pub fn enhet_url(org_nummer: &str) -> String {
    format!("{API}/{org_nummer}")
}

pub fn roller_url(org_nummer: &str) -> String {
    format!("{API}/{org_nummer}/roller")
}

fn tekst(v: &Value) -> String {
    v.as_str().unwrap_or_default().trim().to_string()
}

fn merknad(v: &Value) -> Option<String> {
    let mut ut = Vec::new();
    if v["konkurs"].as_bool() == Some(true) {
        ut.push(tr!("Registeret sier at selskapet er konkurs."));
    }
    if v["underAvvikling"].as_bool() == Some(true) || v["underTvangsavviklingEllerTvangsopplosning"].as_bool() == Some(true) {
        ut.push(tr!("Registeret sier at selskapet er under avvikling."));
    }
    if !v["slettedato"].is_null() {
        ut.push(tr!("Registeret sier at selskapet er slettet."));
    }
    (!ut.is_empty()).then(|| ut.join(" "))
}

fn treff(v: &Value) -> Option<Treff> {
    let org_nummer = tekst(&v["organisasjonsnummer"]);
    let navn = tekst(&v["navn"]);
    if org_nummer.is_empty() || navn.is_empty() {
        return None;
    }
    let sted = [&v["forretningsadresse"], &v["postadresse"]].into_iter().map(|a| tekst(&a["poststed"])).find(|s| !s.is_empty()).unwrap_or_default();
    Some(Treff { org_nummer, navn, form: tekst(&v["organisasjonsform"]["kode"]), sted, merknad: merknad(v) })
}

fn json(svar: &str) -> Result<Value, String> {
    serde_json::from_str::<Value>(svar).ok().filter(Value::is_object).ok_or_else(|| tr!("Svaret fra Brønnøysundregistrene kunne ikke leses. Prøv igjen, eller fyll inn selv."))
}

/// Treffene, og hvor mange registeret har i alt.
pub fn tolk_sok(svar: &str) -> Result<(Vec<Treff>, u64), String> {
    let v = json(svar)?;
    let treff: Vec<Treff> = v["_embedded"]["enheter"].as_array().map(|a| a.iter().filter_map(treff).collect()).unwrap_or_default();
    let i_alt = v["page"]["totalElements"].as_u64().unwrap_or(treff.len() as u64);
    Ok((treff, i_alt))
}

pub fn tolk_enhet(svar: &str) -> Result<Enhet, String> {
    let v = json(svar)?;
    let t = treff(&v).ok_or_else(|| tr!("Svaret fra Brønnøysundregistrene kunne ikke leses. Prøv igjen, eller fyll inn selv."))?;
    let a = &v["forretningsadresse"];
    let mut deler: Vec<String> = a["adresse"].as_array().map(|l| l.iter().map(tekst).filter(|s| !s.is_empty()).collect()).unwrap_or_default();
    let post = [tekst(&a["postnummer"]), tekst(&a["poststed"])].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ");
    if !post.is_empty() {
        deler.push(post);
    }
    let k = &v["kapital"];
    let kroner = tekst(&k["valuta"]) == "NOK" && tekst(&k["type"]) == "Aksjekapital";
    Ok(Enhet {
        org_nummer: t.org_nummer,
        navn: t.navn,
        form: t.form,
        adresse: deler.join(", "),
        stiftelsesdato: Some(tekst(&v["stiftelsesdato"])).filter(|d| chrono::NaiveDate::parse_from_str(d, "%Y-%m-%d").is_ok()),
        // Aksjekapitalen står i kroner med desimaler. Skjemaet har hele kroner: øre settes ikke inn.
        aksjekapital: k["belop"].as_f64().filter(|b| kroner && *b > 0.0 && b.fract() == 0.0).map(|b| b as i64),
        antall_aksjer: k["antallAksjer"].as_i64().filter(|n| kroner && *n > 0),
        leder: None,
        merknad: t.merknad,
    })
}

/// Styrets leder, ellers daglig leder: navnet, og ikke noe annet om personen.
pub fn tolk_leder(svar: &str) -> Option<String> {
    let v: Value = serde_json::from_str(svar).ok()?;
    let roller: Vec<&Value> = v["rollegrupper"].as_array()?.iter().filter_map(|g| g["roller"].as_array()).flatten().collect();
    ["LEDE", "DAGL"].into_iter().find_map(|kode| {
        roller.iter().find(|r| tekst(&r["type"]["kode"]) == kode && r["fratraadt"].as_bool() != Some(true) && r["avregistrert"].as_bool() != Some(true)).and_then(|r| {
            let n = &r["person"]["navn"];
            let navn = [tekst(&n["fornavn"]), tekst(&n["mellomnavn"]), tekst(&n["etternavn"])].into_iter().filter(|d| !d.is_empty()).collect::<Vec<_>>().join(" ");
            (!navn.is_empty()).then_some(navn)
        })
    })
}

/// Organisasjonsnummeret slik det leses: tre og tre siffer.
fn gruppert(org_nummer: &str) -> String {
    org_nummer.as_bytes().chunks(3).map(|c| String::from_utf8_lossy(c).into_owned()).collect::<Vec<_>>().join(" ")
}

/// Linja under navnet i treffet: nummer, form og sted.
pub fn linje(t: &Treff) -> String {
    [gruppert(&t.org_nummer), t.form.clone(), t.sted.clone()].into_iter().filter(|d| !d.is_empty()).collect::<Vec<_>>().join(" · ")
}

/// Setter det registeret vet inn i skjemaet. Det registeret ikke vet (eieren, e-posten,
/// åpningsbalansen), står som det sto. Svaret er det eieren bør se over.
pub fn fyll(s: &mut Skjema, e: &Enhet) -> Vec<String> {
    s.navn = e.navn.clone();
    s.org_nummer = e.org_nummer.clone();
    if !e.adresse.is_empty() {
        s.adresse = e.adresse.clone();
    }
    if let Some(d) = e.stiftelsesdato.as_deref().and_then(|d| chrono::NaiveDate::parse_from_str(d, "%Y-%m-%d").ok()) {
        s.stiftelsesdato = d.format("%d.%m.%Y").to_string();
    }
    if let Some(k) = e.aksjekapital {
        s.aksjekapital = k;
    }
    if let Some(n) = e.antall_aksjer {
        s.antall_aksjer = n;
    }
    if let Some(l) = &e.leder {
        s.leder = l.clone();
    }
    let mut merknader = Vec::new();
    if e.form != "AS" {
        merknader.push(tr!("{navn} er ikke et aksjeselskap ({form}). Ekorn fører bare passive holdingselskaper som er AS.", navn = e.navn, form = e.form));
    }
    merknader.extend(e.merknad.clone());
    merknader
}

/// Balansen i det siste årsregnskapet selskapet har sendt inn, slik Regnskapsregisteret har
/// den. Hele kroner. Det registeret ikke har, er `None`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Aarsregnskap {
    /// Regnskapsåret (året i `til_dato`).
    pub aar: i32,
    /// Siste dag i regnskapsåret, ISO-dato: balansen gjelder denne dagen.
    pub til_dato: String,
    pub bank: Option<i64>,
    pub anleggsmidler: Option<i64>,
    /// Investeringer under omløpsmidlene: aksjer eller fond som ikke er anleggsmidler.
    pub investeringer: Option<i64>,
    pub sum_eiendeler: Option<i64>,
    pub innskutt_ek: Option<i64>,
    pub opptjent_ek: Option<i64>,
    pub sum_ek: Option<i64>,
    pub kortsiktig_gjeld: Option<i64>,
    pub langsiktig_gjeld: Option<i64>,
    pub sum_gjeld: Option<i64>,
}

pub fn regnskap_url(org_nummer: &str) -> String {
    format!("{REGNSKAP_API}/{org_nummer}")
}

fn ingen_regnskap() -> String {
    tr!("Regnskapsregisteret har ikke noe årsregnskap for selskapet. Er selskapet nytt, er åpningsbalansen bare aksjekapitalen som bankinnskudd. Ellers står tallene i det siste årsregnskapet, eller hos regnskapsføreren som sendte det inn.")
}

/// Det siste årsregnskapet i svaret: selskapets eget (ikke konsernets), i kroner.
pub fn tolk_regnskap(svar: &str) -> Result<Aarsregnskap, String> {
    let v: Value = serde_json::from_str(svar).map_err(|_| tr!("Svaret fra Brønnøysundregistrene kunne ikke leses. Prøv igjen, eller fyll inn selv."))?;
    let alle = v.as_array().ok_or_else(|| tr!("Svaret fra Brønnøysundregistrene kunne ikke leses. Prøv igjen, eller fyll inn selv."))?;
    if alle.is_empty() {
        return Err(ingen_regnskap());
    }
    let til = |r: &Value| tekst(&r["regnskapsperiode"]["tilDato"]);
    let i_kroner: Vec<&Value> = alle.iter().filter(|r| matches!(tekst(&r["valuta"]).as_str(), "" | "NOK")).filter(|r| chrono::NaiveDate::parse_from_str(&til(r), "%Y-%m-%d").is_ok()).collect();
    if i_kroner.is_empty() {
        return Err(tr!("Årsregnskapet i Regnskapsregisteret er ikke ført i kroner, og fylles ikke inn. Avklar åpningsbalansen med regnskapsføreren."));
    }
    let selskapets: Vec<&Value> = i_kroner.iter().copied().filter(|r| tekst(&r["regnskapstype"]) == "SELSKAP").collect();
    let kandidater = if selskapets.is_empty() { i_kroner } else { selskapets };
    let r = kandidater.into_iter().max_by_key(|r| til(r)).expect("minst ett regnskap");
    let belop = |v: &Value| v.as_f64().map(|b| b.round() as i64);
    let (e, ek, g) = (&r["eiendeler"], &r["egenkapitalGjeld"]["egenkapital"], &r["egenkapitalGjeld"]["gjeldOversikt"]);
    let til_dato = til(r);
    Ok(Aarsregnskap {
        aar: til_dato[..4].parse().unwrap_or_default(),
        til_dato,
        bank: belop(&e["sumBankinnskuddOgKontanter"]),
        anleggsmidler: belop(&e["anleggsmidler"]["sumAnleggsmidler"]),
        investeringer: belop(&e["sumInvesteringer"]),
        sum_eiendeler: belop(&e["sumEiendeler"]),
        // Feltnavnet er stavet slik i registeret.
        innskutt_ek: belop(&ek["innskuttEgenkapital"]["sumInnskuttEgenkaptial"]).or_else(|| belop(&ek["innskuttEgenkapital"]["sumInnskuttEgenkapital"])),
        opptjent_ek: belop(&ek["opptjentEgenkapital"]["sumOpptjentEgenkapital"]),
        sum_ek: belop(&ek["sumEgenkapital"]),
        kortsiktig_gjeld: belop(&g["kortsiktigGjeld"]["sumKortsiktigGjeld"]),
        langsiktig_gjeld: belop(&g["langsiktigGjeld"]["sumLangsiktigGjeld"]),
        sum_gjeld: belop(&g["sumGjeld"]),
    })
}

/// Henter det siste årsregnskapet, med hentingen som et argument (for testene). Bare
/// organisasjonsnummeret sendes.
pub fn hent_regnskap_med(org_nummer: &str, hent: impl Fn(&str) -> Result<(u16, String), String>) -> Result<Aarsregnskap, String> {
    if !orgnr_ok(org_nummer) {
        return Err(tr!("Skriv organisasjonsnummeret først, eller søk opp selskapet over: årsregnskapet hentes med det."));
    }
    match hent(&regnskap_url(org_nummer)).map_err(|_| nede())? {
        (200, svar) => tolk_regnskap(&svar),
        (404 | 410 | 204, _) => Err(ingen_regnskap()),
        _ => Err(nede()),
    }
}

pub fn hent_regnskap(org_nummer: &str) -> Result<Aarsregnskap, String> {
    hent_regnskap_med(org_nummer, nett)
}

fn nede() -> String {
    tr!("Fikk ikke svar fra Brønnøysundregistrene. Se at maskinen er på nett og prøv igjen. Fyll inn selv hvis det ikke går: opplysningene står på brreg.no.")
}

/// Søker, med hentingen som et argument (for testene): `(statuskode, innhold)`.
pub fn sok_med(tekst: &str, hent: impl Fn(&str) -> Result<(u16, String), String>) -> Result<(Vec<Treff>, u64), String> {
    match tolk_sporsmaal(tekst)? {
        Sok::Navn(navn) => {
            let sok = |url: String| match hent(&url).map_err(|_| nede())? {
                (200, svar) => tolk_sok(&svar),
                _ => Err(nede()),
            };
            match sok(sok_url(&navn))? {
                (treff, _) if treff.is_empty() => sok(loest_sok_url(&navn)),
                funnet => Ok(funnet),
            }
        }
        Sok::OrgNummer(nr) => match hent(&enhet_url(&nr)).map_err(|_| nede())? {
            (200, svar) => {
                let v = json(&svar)?;
                Ok((treff(&v).into_iter().collect(), 1))
            }
            (404 | 410, _) => Err(tr!("Fant ikke {nr} i Enhetsregisteret. Se etter en skrivefeil, eller søk på navnet.", nr = gruppert(&nr))),
            _ => Err(nede()),
        },
    }
}

/// Henter selskapet og lederen. Feiler rollene, kommer selskapet uten leder.
pub fn hent_med(org_nummer: &str, hent: impl Fn(&str) -> Result<(u16, String), String>) -> Result<Enhet, String> {
    let mut e = match hent(&enhet_url(org_nummer)).map_err(|_| nede())? {
        (200, svar) => tolk_enhet(&svar)?,
        (404 | 410, _) => return Err(tr!("Fant ikke {nr} i Enhetsregisteret. Se etter en skrivefeil, eller søk på navnet.", nr = gruppert(org_nummer))),
        _ => return Err(nede()),
    };
    e.leder = match hent(&roller_url(org_nummer)) {
        Ok((200, svar)) => tolk_leder(&svar),
        _ => None,
    };
    Ok(e)
}

/// Hentingen appen bruker: bare lesing, med tidsavbrudd, og ikke noe om selskapet utover adressen.
fn nett(url: &str) -> Result<(u16, String), String> {
    let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(std::time::Duration::from_secs(15))).http_status_as_error(false).build().into();
    let mut svar = agent.get(url).header("Accept", "application/json").call().map_err(|e| e.to_string())?;
    let status = svar.status().as_u16();
    let innhold = svar.body_mut().with_config().limit(4 << 20).read_to_string().map_err(|e| e.to_string())?;
    Ok((status, innhold))
}

pub fn sok(tekst: &str) -> Result<(Vec<Treff>, u64), String> {
    sok_med(tekst, nett)
}

pub fn hent(org_nummer: &str) -> Result<Enhet, String> {
    hent_med(org_nummer, nett)
}
