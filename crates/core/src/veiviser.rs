//! Veiviseren: fra bankeksport til `regnskap.md`, uten språkmodell.
//!
//! Den låste modellen (`modell.rs`) avgjør det den kan etter regel. Der CLAUDE.md sier
//! «flagg og spør», stiller veiviseren ett spørsmål om gangen, med valg i klartekst. Et valg
//! modellen ikke tillater i den tilstanden regnskapet er i, er sperret med begrunnelse. Et
//! valg utenfor modellen stopper året med beskjed om å avklare med regnskapsfører.
//!
//! [`kjor`] er en ren funksjon: samme grunnlag og samme svar gir alltid samme resultat.
//! Skallene (kommandolinja og appen) viser `neste` spørsmål, legger svaret i svarlista og
//! kjører på nytt. Når alt er besvart, er `regnskap_md` ferdig, og er allerede kjørt gjennom
//! samme kontroll som `ekorn sjekk`.

use std::collections::BTreeMap;

use yaml_rust2::{Yaml, YamlLoader};

use crate::modell::{Hendelse, Tilstand};
use crate::regnskap::{kr, norm, til_ore};
use crate::spor::{self, Selskap};

/// Utbetalinger over dette føres ikke som kostnad uten at brukeren har sett på dem.
const STOR_POST: i64 = 25_000 * 100;

// --- Bankeksporten -------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Banklinje {
    /// Radnummer i eksporten, fra 1 (overskriften teller ikke).
    pub nr: usize,
    /// ISO-dato.
    pub dato: String,
    pub beskrivelse: String,
    /// Øre, positivt inn og negativt ut.
    pub belop: i64,
}

pub(crate) fn csv_felt(linje: &str, skille: char) -> Option<Vec<String>> {
    let (mut felt, mut naa, mut i_sitat) = (Vec::new(), String::new(), false);
    let mut tegn = linje.chars().peekable();
    while let Some(c) = tegn.next() {
        match c {
            '"' if i_sitat && tegn.peek() == Some(&'"') => {
                naa.push('"');
                tegn.next();
            }
            '"' => i_sitat = !i_sitat,
            c if c == skille && !i_sitat => felt.push(std::mem::take(&mut naa)),
            c => naa.push(c),
        }
    }
    if i_sitat {
        return None;
    }
    felt.push(naa);
    Some(felt.into_iter().map(|f| f.trim().to_string()).collect())
}

pub fn iso_dato(s: &str) -> Option<String> {
    let s = s.trim();
    // «15. juni 2026» skrives om til 15.6.2026 før den leses.
    const MAANEDER: [&str; 12] = ["januar", "februar", "mars", "april", "mai", "juni", "juli", "august", "september", "oktober", "november", "desember"];
    let med_navn = {
        let deler: Vec<&str> = s.split_whitespace().collect();
        match deler.as_slice() {
            [dag, maaned, aar] => MAANEDER.iter().position(|m| *m == maaned.to_lowercase()).map(|i| format!("{}.{}.{aar}", dag.trim_end_matches('.'), i + 1)),
            _ => None,
        }
    };
    let s = med_navn.as_deref().unwrap_or(s);
    let dato = ["%Y-%m-%d", "%d.%m.%Y", "%d/%m/%Y"].iter().find_map(|f| chrono::NaiveDate::parse_from_str(s, f).ok()).filter(|d| chrono::Datelike::year(d) > 1900)?;
    Some(dato.format("%Y-%m-%d").to_string())
}

/// Er teksten en XML-fil, slik bankene leverer kontoutskrifter til regnskapssystemer?
pub fn er_xml(tekst: &str) -> bool {
    tekst.trim_start_matches('\u{feff}').trim_start().starts_with('<')
}

/// Gjør en kontoutskrift i ISO 20022 (camt.053) om til Ekorns egen bankeksport:
/// `dato,beskrivelse,belop`, med årets bokførte poster. Det som utelates (ikke bokført,
/// utenfor året) sies i merknadene. Alt som ikke kan leses sikkert (annen valuta, ukjent
/// retning, ugyldig beløp, to kontoer, en utskrift som ikke går opp) stopper importen.
pub fn camt053_til_csv(xml: &str, aar: i32) -> Result<(String, Vec<String>), String> {
    let dok = roxmltree::Document::parse(xml.trim_start_matches('\u{feff}')).map_err(|e| format!("Fila kan ikke leses som XML ({e})."))?;
    fn barn<'a, 'i>(n: roxmltree::Node<'a, 'i>, navn: &str) -> Option<roxmltree::Node<'a, 'i>> {
        n.children().find(|c| c.tag_name().name() == navn)
    }
    fn foerste_tekst<'a>(n: roxmltree::Node<'a, '_>) -> &'a str {
        n.descendants().filter_map(|c| c.text()).map(str::trim).find(|t| !t.is_empty()).unwrap_or("")
    }
    /// Et beløp uten fortegn, i øre.
    fn ore(belop: &str) -> Option<i64> {
        let (kr, des) = belop.split_once('.').unwrap_or((belop, ""));
        if kr.is_empty() || kr.len() > 13 || des.len() > 2 || belop.ends_with('.') || !kr.chars().chain(des.chars()).all(|c| c.is_ascii_digit()) {
            return None;
        }
        Some(kr.parse::<i64>().ok()? * 100 + format!("{des:0<2}").parse::<i64>().ok()?)
    }
    let under = |n: roxmltree::Node, navn: &str| n.descendants().filter(|c| c.tag_name().name() == navn).filter_map(|c| c.text()).map(|t| t.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|t| !t.is_empty()).collect::<Vec<String>>();
    if !dok.descendants().any(|n| n.tag_name().name() == "BkToCstmrStmt") {
        return Err("Fila er XML, men ikke en kontoutskrift i formatet camt.053 (BkToCstmrStmt). Be banken om kontoutskrift i camt.053, eller last ned transaksjonene som CSV.".into());
    }
    // Én konto per regnskap: to kontoer i samme fil skal ikke flyte sammen.
    let utskrifter: Vec<roxmltree::Node> = dok.descendants().filter(|n| n.tag_name().name() == "Stmt").collect();
    let mut kontoer: Vec<String> = utskrifter.iter().filter_map(|s| barn(*s, "Acct")).filter_map(|a| barn(a, "Id")).map(|i| foerste_tekst(i).to_string()).filter(|k| !k.is_empty()).collect();
    kontoer.sort();
    kontoer.dedup();
    if kontoer.len() > 1 {
        return Err(format!("Fila har utskrifter for {} kontoer. Ekorn fører én bankkonto: hent en utskrift for bare den kontoen. Har selskapet flere kontoer, er det utenfor det Ekorn kan føre i dag.", if kontoer.len() == 2 { "to".to_string() } else { kontoer.len().to_string() }));
    }
    let mut rader: Vec<(String, String, i64)> = Vec::new();
    let (mut ikke_bokfoert, mut utenfor, mut sum_alle) = (0, 0, 0i64);
    for (n, post) in dok.descendants().filter(|n| n.tag_name().name() == "Ntry").enumerate() {
        let tekst = |navn: &str| barn(post, navn).and_then(|c| c.text()).map(str::trim).unwrap_or("");
        // Status står som <Sts>BOOK</Sts> i eldre versjoner og <Sts><Cd>BOOK</Cd></Sts> i nyere.
        if barn(post, "Sts").map(foerste_tekst).unwrap_or("") != "BOOK" {
            ikke_bokfoert += 1;
            continue;
        }
        let dato = barn(post, "BookgDt").or_else(|| barn(post, "ValDt")).map(foerste_tekst).and_then(|d| d.get(..10)).unwrap_or("");
        let hvor = format!("Post {} ({dato})", n + 1);
        if chrono::NaiveDate::parse_from_str(dato, "%Y-%m-%d").is_err() {
            return Err(format!("Post {} mangler en gyldig bokføringsdato (BookgDt).", n + 1));
        }
        let belop_node = barn(post, "Amt").ok_or_else(|| format!("{hvor} mangler beløp (Amt)."))?;
        let valuta = belop_node.attribute("Ccy").unwrap_or("");
        if valuta != "NOK" {
            return Err(format!("{hvor} er i {}. Ekorn fører bare kontoer i norske kroner: en valutakonto er utenfor modellen.", if valuta.is_empty() { "ukjent valuta" } else { valuta }));
        }
        let belop = belop_node.text().map(str::trim).unwrap_or("");
        let Some(oere) = ore(belop) else { return Err(format!("{hvor} har et beløp Ekorn ikke kan lese: «{belop}».")) };
        // CdtDbtInd er retningen pengene faktisk gikk, også for en tilbakeføring (RvslInd).
        let inn = match tekst("CdtDbtInd") {
            "CRDT" => true,
            "DBIT" => false,
            annet => return Err(format!("{hvor} sier ikke om pengene gikk inn eller ut (CdtDbtInd er «{annet}»).")),
        };
        let med_fortegn = if inn { oere } else { -oere };
        sum_alle += med_fortegn;
        if oere == 0 {
            return Err(format!("{hvor} har beløpet 0. Det er ikke en transaksjon: be banken om en utskrift uten slike poster, eller last ned transaksjonene som CSV."));
        }
        if !dato.starts_with(&format!("{aar}-")) {
            utenfor += 1;
            continue;
        }
        // Teksten eieren kjenner igjen: bankens egen tekst, meldingen, og motparten.
        let mut deler = under(post, "AddtlNtryInf");
        deler.extend(under(post, "Ustrd"));
        let motpart = if inn { "Dbtr" } else { "Cdtr" };
        deler.extend(post.descendants().filter(|c| c.tag_name().name() == motpart).flat_map(|c| c.children().filter(|x| x.tag_name().name() == "Nm").filter_map(|x| x.text()).map(|t| t.trim().to_string()).collect::<Vec<_>>()).filter(|t| !t.is_empty()));
        deler.dedup();
        let mut beskrivelse = deler.join(" ");
        if beskrivelse.is_empty() {
            beskrivelse = "Uten tekst fra banken".into();
        }
        rader.push((dato.to_string(), beskrivelse, med_fortegn));
    }
    let poster = |n: usize| if n == 1 { "1 post".to_string() } else { format!("{n} poster") };
    let mut merknader = Vec::new();
    // Utskriftens egen kontroll: inngående saldo pluss alle bokførte poster skal gi utgående.
    if utskrifter.len() == 1 {
        let saldo = |slag: &str| -> Option<i64> {
            let b = barn(utskrifter[0], "Bal").into_iter().chain(utskrifter[0].children().filter(|c| c.tag_name().name() == "Bal")).find(|b| under(*b, "Cd").first().is_some_and(|c| c == slag))?;
            let belop = ore(barn(b, "Amt")?.text()?.trim())?;
            Some(if barn(b, "CdtDbtInd").and_then(|c| c.text()).map(str::trim) == Some("DBIT") { -belop } else { belop })
        };
        if let (Some(inn), Some(ut)) = (saldo("OPBD"), saldo("CLBD")) {
            if inn + sum_alle != ut {
                return Err("Utskriften henger ikke sammen: inngående saldo pluss de bokførte postene gir ikke utgående saldo. Det mangler poster i fila. Hent utskriften på nytt fra banken.".into());
            }
            merknader.push("Utskriften henger sammen: inngående saldo pluss postene gir utgående saldo.".into());
        }
    }
    if ikke_bokfoert > 0 {
        merknader.push(format!("{} i utskriften er ikke bokført av banken ennå (reservert eller til orientering), og er ikke tatt med.", poster(ikke_bokfoert)));
    }
    if utenfor > 0 {
        merknader.push(format!("{} er datert utenfor {aar}, og er ikke tatt med.", poster(utenfor)));
    }
    if rader.is_empty() {
        return Err(if utenfor > 0 { format!("Kontoutskriften har ingen bokførte poster i {aar}.") } else { "Kontoutskriften har ingen bokførte poster.".into() });
    }
    let mut ut = String::from("dato,beskrivelse,belop\n");
    for (dato, tekst, oere) in rader {
        let tekst = if tekst.contains([',', '"', ';']) { format!("\"{}\"", tekst.replace('"', "\"\"")) } else { tekst };
        ut += &format!("{dato},{tekst},{}{}.{:02}\n", if oere < 0 { "-" } else { "" }, oere.abs() / 100, oere.abs() % 100);
    }
    Ok((ut, merknader))
}

/// Leser `<år>/bankeksport.csv`: kolonnene `dato`, `beskrivelse` og `belop` (eller `beløp`),
/// skilt med komma eller semikolon. Andre kolonner, som `folio_id`, ignoreres. Alt som ikke
/// kan leses entydig er en feil med linjenummer: en linje hoppes aldri over i stillhet.
pub fn les_bankeksport(csv: &str, aar: i32) -> Result<Vec<Banklinje>, String> {
    let csv = csv.trim_start_matches('\u{feff}');
    let mut linjer = csv.lines().enumerate().filter(|(_, l)| !l.trim().is_empty());
    let Some((_, hode)) = linjer.next() else { return Err("Bankeksporten er tom.".into()) };
    let skille = if hode.contains(';') { ';' } else { ',' };
    let kolonner: Vec<String> = csv_felt(hode, skille).unwrap_or_default().iter().map(|k| norm(k).replace('ø', "o")).collect();
    // Bankene kaller kolonnene forskjellig. Første treff i hver liste brukes.
    let finn = |navn: &[&str]| navn.iter().find_map(|n| kolonner.iter().position(|k| k == n));
    let mangler = |hva: &str| format!("Bankeksporten mangler en kolonne for {hva}. Første linje er «{}». Ekorn leser «dato», «beskrivelse» (eller tekst, forklaring) og «belop» (eller én kolonne for inn og én for ut).", kolonner.join(&skille.to_string()));
    let k_dato = finn(&["dato", "bokfort", "bokforingsdato", "bokfort dato", "utfort dato", "rentedato"]).ok_or_else(|| mangler("dato"))?;
    let k_tekst = finn(&["beskrivelse", "tekst", "forklaring", "melding", "transaksjonstekst", "transaksjonstype"]).ok_or_else(|| mangler("beskrivelse"))?;
    let k_belop = finn(&["belop", "belop i nok", "belop nok"]);
    let k_inn = finn(&["inn", "inn pa konto", "inn på konto", "innskudd", "kredit"]);
    let k_ut = finn(&["ut", "ut av konto", "ut fra konto", "uttak", "debet"]);
    if k_belop.is_none() && (k_inn.is_none() || k_ut.is_none()) {
        return Err(mangler("beløp"));
    }
    let mut ut = Vec::new();
    for (i, linje) in linjer {
        let hvor = format!("Bankeksporten, linje {}", i + 1);
        let felt = csv_felt(linje, skille).ok_or_else(|| format!("{hvor}: anførselstegn som ikke avsluttes."))?;
        if felt.len() != kolonner.len() {
            return Err(format!("{hvor}: har {} felt, men overskriften har {}. Står det et skilletegn i beskrivelsen, sett den i anførselstegn.", felt.len(), kolonner.len()));
        }
        let dato = iso_dato(&felt[k_dato]).ok_or_else(|| format!("{hvor}: «{}» er ikke en gyldig dato (ÅÅÅÅ-MM-DD eller DD.MM.ÅÅÅÅ).", felt[k_dato]))?;
        if !dato.starts_with(&format!("{aar}-")) {
            return Err(format!("{hvor}: datoen {dato} ligger utenfor {aar}."));
        }
        let les = |k: usize| -> Result<Option<i64>, String> {
            if felt[k].is_empty() {
                return Ok(None);
            }
            til_ore(&felt[k]).map(Some).ok_or_else(|| format!("{hvor}: «{}» er ikke et gyldig beløp.", felt[k]))
        };
        let belop = match (k_belop, k_inn, k_ut) {
            (Some(k), _, _) => les(k)?.ok_or_else(|| format!("{hvor}: mangler beløp."))?,
            (None, Some(inn), Some(ut)) => match (les(inn)?.filter(|b| *b != 0), les(ut)?.filter(|b| *b != 0)) {
                (Some(_), Some(_)) => return Err(format!("{hvor}: har beløp både inn og ut. Del den i to linjer.")),
                (Some(b), None) if b < 0 => return Err(format!("{hvor}: negativt beløp i kolonnen for penger inn. Ekorn gjetter ikke på om det er en korreksjon eller en utbetaling. Rett linja i fila: flytt beløpet til kolonnen for penger ut, uten minustegn, hvis pengene gikk ut av kontoen.")),
                (Some(b), None) => b,
                (None, Some(b)) => -b.abs(),
                (None, None) => 0,
            },
            _ => unreachable!("kontrollert over"),
        };
        if belop == 0 {
            return Err(format!("{hvor}: beløpet er 0. Fjern linja hvis den ikke er en transaksjon."));
        }
        // Loddrett strek er kolonneskille i regnskap.md.
        let beskrivelse = felt[k_tekst].replace('|', "/").split_whitespace().collect::<Vec<_>>().join(" ");
        if beskrivelse.is_empty() {
            return Err(format!("{hvor}: mangler beskrivelse."));
        }
        ut.push(Banklinje { nr: ut.len() + 1, dato, beskrivelse, belop });
    }
    Ok(ut)
}

// --- Spørsmål og svar ----------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Feltslag {
    Belop,
    Tekst,
    Dato,
    /// Ett av (id, tekst).
    Valg(Vec<(String, String)>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Felt {
    pub id: String,
    pub ledetekst: String,
    pub slag: Feltslag,
    /// Kan stå tomt (tomt beløp er 0).
    pub valgfritt: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Valg {
    pub id: String,
    pub tekst: String,
    /// Hva valget betyr i regnskapet.
    pub forklaring: String,
    pub felt: Vec<Felt>,
    /// Hvorfor valget ikke kan brukes nå.
    pub sperret: Option<String>,
    /// Valget er utenfor den låste modellen, og stopper året.
    pub utenfor: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spoersmaal {
    pub id: String,
    /// Det spørsmålet gjelder, slik at et svar ikke brukes på noe annet enn det ble gitt for.
    pub gjelder: String,
    pub tittel: String,
    pub tekst: String,
    pub hjelp: Vec<String>,
    /// Paragrafer som kan slås opp med `ekorn lov`, f.eks. «asl 8-1».
    pub lov: Vec<String>,
    pub valg: Vec<Valg>,
    /// Hvorfor forrige svar ikke kunne brukes.
    pub feil: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Svar {
    pub id: String,
    pub gjelder: String,
    pub valg: String,
    pub felt: BTreeMap<String, String>,
}

impl Svar {
    pub fn ny(s: &Spoersmaal, valg: &str, felt: &[(&str, &str)]) -> Self {
        Svar { id: s.id.clone(), gjelder: s.gjelder.clone(), valg: valg.to_string(), felt: felt.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect() }
    }

    fn belop(&self, felt: &str) -> Option<i64> {
        til_ore(self.felt.get(felt)?)
    }
}

/// Svarene i den rekkefølgen de ble gitt. Lagres som `<år>/svar.yaml`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Svarliste(pub Vec<Svar>);

fn sitat(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

impl Svarliste {
    /// Legger til et svar. Et nytt svar erstatter det gamle på samme spørsmål, unntatt for
    /// ubetalte regninger, der hver regning er et eget svar.
    pub fn legg_til(&mut self, svar: Svar) {
        if !(svar.id == "ubetalte" && svar.valg != "ingen") {
            self.angre(&svar.id);
        }
        self.0.push(svar);
    }

    pub fn angre(&mut self, id: &str) {
        self.0.retain(|s| s.id != id);
    }

    fn for_id(&self, id: &str) -> Vec<&Svar> {
        self.0.iter().filter(|s| s.id == id).collect()
    }

    pub fn til_yaml(&self, aar: i32) -> String {
        let mut ut = format!("# Svarene dine i veiviseren for {aar}. Ekorn skriver denne fila.\n# Den inneholder ikke fødselsnummer, og kan ligge i git sammen med regnskapet.\nsvar:\n");
        for s in &self.0 {
            ut += &format!("  - id: {}\n    gjelder: {}\n    valg: {}\n", sitat(&s.id), sitat(&s.gjelder), sitat(&s.valg));
            if !s.felt.is_empty() {
                ut += "    felt:\n";
                for (k, v) in &s.felt {
                    ut += &format!("      {k}: {}\n", sitat(v));
                }
            }
        }
        if self.0.is_empty() {
            ut = ut.replace("svar:\n", "svar: []\n");
        }
        ut
    }

    pub fn fra_yaml(yaml: &str) -> Result<Self, String> {
        let dok = YamlLoader::load_from_str(yaml).map_err(|e| format!("svar.yaml kan ikke leses: {e}"))?;
        let Some(rot) = dok.first() else { return Ok(Self::default()) };
        let tekst = |y: &Yaml| match y {
            Yaml::String(s) | Yaml::Real(s) => s.clone(),
            Yaml::Integer(i) => i.to_string(),
            _ => String::new(),
        };
        let mut ut = Vec::new();
        for s in rot["svar"].as_vec().map(Vec::as_slice).unwrap_or_default() {
            let (id, valg) = (tekst(&s["id"]), tekst(&s["valg"]));
            if id.is_empty() || valg.is_empty() {
                return Err("svar.yaml: et svar mangler id eller valg.".into());
            }
            let felt = s["felt"].as_hash().map(|h| h.iter().map(|(k, v)| (tekst(k), tekst(v))).collect()).unwrap_or_default();
            ut.push(Svar { id, gjelder: tekst(&s["gjelder"]), valg, felt });
        }
        Ok(Svarliste(ut))
    }
}

// --- Resultatet ----------------------------------------------------------------------

/// Et steg som er ferdig: en banklinje som er ført, eller et spørsmål som er besvart.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ferdig {
    pub id: String,
    pub tittel: String,
    /// Betegnelsen i transaksjonsloggen, eller svaret i klartekst.
    pub utfall: String,
    /// Regelen som avgjorde det, eller at det er brukerens svar.
    pub grunn: String,
    pub automatisk: bool,
    /// Banklinja steget gjelder, for steg som er en transaksjon.
    pub linje: Option<Banklinje>,
    /// Spørsmålet som ble stilt, med alle valgene, når steget bygger på et svar.
    pub spoersmaal: Option<Spoersmaal>,
    /// Valget som ble tatt.
    pub valgt: Option<String>,
    /// Noe en som ser over bør merke seg: svaret strider mot teksten i banken eller mot
    /// det regelen ville gjort.
    pub flagg: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct Veiviser {
    pub aar: i32,
    pub ferdige: Vec<Ferdig>,
    pub neste: Option<Spoersmaal>,
    /// Satt når et svar er utenfor den låste modellen. Da føres ikke året.
    pub utenfor: Option<String>,
    /// Svaret som stoppet året, når stoppet skyldes et svar som kan tas tilbake.
    pub utenfor_svar: Option<String>,
    /// Antall steg i alt (banklinjer og spørsmål ved årsslutt).
    pub steg_i_alt: usize,
    pub regnskap_md: Option<String>,
    pub noekkeltall: Vec<(String, i64)>,
    pub merknader: Vec<String>,
    /// Det som må eller bør dokumenteres med et bilag, utledet av det som er ført.
    pub bilag: Vec<Bilagskrav>,
}

/// Et bilag året trenger. Bankgebyrer og renter er dokumentert av bankens egne
/// utskrifter, og står ikke her.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bilagskrav {
    /// Steget kravet følger av: `linje-N`, `ubetalt-N` eller `saldo`.
    pub id: String,
    /// Det som er ført, slik eieren kjenner det igjen.
    pub gjelder: String,
    /// Dokumentet som trengs.
    pub dokument: String,
    pub hvorfor: String,
    /// Påkrevd etter loven. Ellers anbefalt.
    pub paakrevd: bool,
}

const B10: &str = "Bokførte opplysninger skal være dokumentert (bokføringsloven § 10).";

fn bilagskrav(id: &str, l: &Banklinje, h: &Hendelse, automatisk: bool, vedtak: Option<&str>) -> Option<Bilagskrav> {
    use Hendelse::*;
    let (dokument, hvorfor, paakrevd): (String, String, bool) = match h {
        // Banken er selv motparten, og kontoutskriften er dokumentasjonen.
        Renteinntekt { .. } | Debetrente { .. } => return None,
        Driftskostnad { .. } if automatisk => return None,
        Driftskostnad { .. } => ("Faktura eller kvittering".into(), B10.into(), true),
        LeverandorBetalt { .. } => ("Fakturaen som ble betalt".into(), B10.into(), true),
        UtbytteVedtatt { .. } => (
            format!("Protokoll fra generalforsamlingen som vedtok utbyttet{}", vedtak.map(|d| format!(" ({})", dato_no(d))).unwrap_or_default()),
            "Utbytte vedtas av generalforsamlingen, og vedtaket skal stå i en signert protokoll (aksjeloven § 5-16 og § 8-2). Den er bilaget for utbetalingen.".into(),
            true,
        ),
        Kjop { .. } => ("Kjøpsavtale eller sluttseddel for aksjene".into(), format!("{B10} Kostprisen er også inngangsverdien den dagen aksjene selges."), true),
        Salg { .. } => ("Salgsavtale eller sluttseddel for aksjene".into(), B10.into(), true),
        SkattBetalt { .. } => ("Skatteoppgjøret eller kravet fra Skatteetaten".into(), B10.into(), true),
        InnskuddEier { .. } => ("Låneavtale mellom deg og selskapet".into(), "Anbefalt: en skriftlig avtale viser at pengene er et lån og ikke et innskudd av kapital, og hvilke vilkår som gjelder.".into(), false),
        UtbytteMottatt { .. } => ("Utbyttemelding eller protokoll fra selskapet som delte ut".into(), "Anbefalt: viser at innbetalingen er utbytte, og hvilket år det gjelder.".into(), false),
        // Avsetningen ble vedtatt i fjorårets protokoll, og lånet står i balansen fra før.
        UtbetalingAvsetning { .. } | NedbetalingLaan { .. } | Aarsslutt { .. } => return None,
    };
    Some(Bilagskrav { id: id.into(), gjelder: format!("{} {} ({})", dato_no(&l.dato), l.beskrivelse, kr(l.belop)), dokument, hvorfor, paakrevd })
}

#[derive(Debug, Clone)]
pub struct Grunnlag {
    pub aar: i32,
    pub selskap: Selskap,
    pub bank: Vec<Banklinje>,
    /// Fjorårets `regnskap.md`, når det finnes.
    pub fjor_md: Option<String>,
    pub svar: Svarliste,
}

// --- Reglene -------------------------------------------------------------------------

fn dato_no(iso: &str) -> String {
    match iso.split('-').collect::<Vec<_>>().as_slice() {
        [aa, mm, dd] => format!("{dd}.{mm}.{aa}"),
        _ => iso.to_string(),
    }
}

/// Et beløp i en tabell i regnskap.md: «12 500», eller «38,47» når det er øre.
fn t(ore: i64) -> String {
    kr(ore).trim_end_matches(" kr").to_string()
}

fn har(tekst: &str, ord: &[&str]) -> bool {
    ord.iter().any(|o| tekst.contains(o))
}

const ORD_GEBYR: [&str; 9] = ["gebyr", "kontohold", "årsavgift", "aarsavgift", "årspris", "månedspris", "kortavgift", "omkostning", "nettbank"];
const ORD_KAPITAL: [&str; 7] = ["kapitalforhøyelse", "kapitalforhoyelse", "aksjeinnskudd", "emisjon", "tilskudd", "kapitalinnskudd", "innbetalt kapital"];
const ORD_EIER: [&str; 5] = ["eier", "aksjonær", "aksjonaer", "aksjeeier", "privat"];
const ORD_SKATT: [&str; 4] = ["skatteetaten", "skatt", "skatteoppgjør", "skatteoppgjor"];
/// Betalinger til det offentlige som ikke uten videre gir fradrag.
const ORD_OFFENTLIG: [&str; 9] = ["skatteetaten", "skatt", "tvangsmulkt", "forsinkelsesgebyr", "forsinkelsesavgift", "brønnøysund", "bronnoysund", "regnskapsregisteret", "innkrevingssentral"];
const OFFENTLIG_FLAGG: &str = "Betalingen ser ut til å gå til det offentlige, og er ført som en vanlig kostnad med fradrag. Skatt, tilleggsskatt, renter på skatt, forsinkelsesgebyr og tvangsmulkt gir ikke alltid fradrag, og Ekorn trekker fra alle driftskostnader. Avklar med regnskapsfører hva betalingen var, og om skattemeldingen må rettes.";
const ORD_SALG: [&str; 3] = ["salg", "solgt", "realisasjon"];
const ORD_KJOP: [&str; 4] = ["kjøp", "kjop", "tegning", "aksjekjøp"];

fn valg(id: &str, tekst: &str, forklaring: &str) -> Valg {
    Valg { id: id.into(), tekst: tekst.into(), forklaring: forklaring.into(), felt: Vec::new(), sperret: None, utenfor: false }
}

fn utenfor(id: &str, tekst: &str, forklaring: &str) -> Valg {
    Valg { utenfor: true, ..valg(id, tekst, forklaring) }
}

fn belopsfelt(id: &str, ledetekst: &str) -> Felt {
    Felt { id: id.into(), ledetekst: ledetekst.into(), slag: Feltslag::Belop, valgfritt: false }
}

fn aksjeslag() -> Felt {
    Felt {
        id: "slag".into(),
        ledetekst: "Hvilken linje i balansen står aksjene på?".into(),
        slag: Feltslag::Valg(vec![("datter".into(), "Aksjer i datterselskap (selskapet har kontroll, over 50 % av stemmene)".into()), ("andre".into(), "Andre aksjer".into())]),
        valgfritt: false,
    }
}

/// Betegnelsen i transaksjonsloggen, slik `spor::klassifiser` leser den.
fn betegnelse(h: &Hendelse) -> String {
    use Hendelse::*;
    let prosent = |andel: i64| {
        let tekst = format!("{}.{:02}", andel / 100, andel % 100);
        tekst.trim_end_matches('0').trim_end_matches('.').replace('.', ",")
    };
    let slag = |datter: bool| if datter { "datterselskap" } else { "andre aksjer" };
    match *h {
        InnskuddEier { .. } => "Lån fra aksjonær (innskudd)".into(),
        NedbetalingLaan { .. } => "Lån fra aksjonær (nedbetaling)".into(),
        UtbetalingAvsetning { .. } => "Avsatt utbytte (utbetaling)".into(),
        UtbytteVedtatt { .. } => "Utbytte vedtatt i året".into(),
        UtbytteMottatt { andel, .. } => format!("Utbytte fra {} ({} %)", if andel >= 2000 { "datterselskap" } else { "andre aksjer" }, prosent(andel)),
        Renteinntekt { .. } => "Andre finansinntekter".into(),
        Debetrente { .. } => "Rentekostnader".into(),
        Driftskostnad { .. } => "Andre driftskostnader".into(),
        Kjop { datter, .. } => format!("Kjøp av eierpost ({})", slag(datter)),
        Salg { kost, datter, .. } => format!("Salg av eierpost ({}, kostpris {})", slag(datter), t(kost).replace(' ', "")),
        SkattBetalt { .. } => "Betalbar skatt".into(),
        LeverandorBetalt { .. } => "Leverandørgjeld".into(),
        Aarsslutt { .. } => "Årsavslutning".into(),
    }
}

struct Regler<'a> {
    selskap: &'a Selskap,
}

/// Hva reglene sier om en banklinje i en gitt tilstand.
struct Vurdering {
    /// Valget regelen tar selv, med regelen i klartekst.
    auto: Option<(String, String)>,
    /// Det teksten i banken tyder på når det ikke er noe Ekorn fører: (valg, hva teksten tyder på).
    tyder: Option<(String, String)>,
    spoersmaal: Spoersmaal,
}

impl Regler<'_> {
    fn eierposter_i(&self, tekst: &str) -> Vec<usize> {
        self.selskap.eierposter.iter().enumerate().filter(|(_, p)| !p.selskap.is_empty() && tekst.contains(&norm(&p.selskap))).map(|(i, _)| i).collect()
    }

    fn gjelder_eier(&self, tekst: &str) -> bool {
        har(tekst, &ORD_EIER) || self.selskap.eiere.iter().any(|(navn, _)| !navn.trim().is_empty() && tekst.contains(&norm(navn)))
    }

    /// Hendelsene et svar gir. `Err` er en melding til brukeren.
    fn hendelser(&self, l: &Banklinje, valgt: &str, svar: Option<&Svar>) -> Result<Vec<Hendelse>, String> {
        use Hendelse::*;
        let belop = l.belop.abs();
        let datter = || match svar.and_then(|s| s.felt.get("slag")).map(String::as_str) {
            Some("datter") => Ok(true),
            Some("andre") => Ok(false),
            _ => Err("Velg om aksjene står som aksjer i datterselskap eller andre aksjer.".to_string()),
        };
        if let Some(i) = valgt.strip_prefix("utbytte:").and_then(|i| i.parse::<usize>().ok()) {
            let post = self.selskap.eierposter.get(i).ok_or("Eierposten finnes ikke lenger i selskap.yaml.")?;
            let andel = post.eierandel.ok_or_else(|| format!("Eierposten «{}» mangler eierandel_prosent i selskap.yaml.", post.selskap))?;
            return Ok(vec![UtbytteMottatt { belop, andel }]);
        }
        Ok(match valgt {
            "laan_inn" => vec![InnskuddEier { belop }],
            "rente_inn" => vec![Renteinntekt { belop }],
            "salg" => {
                let kost = svar.and_then(|s| s.belop("kostpris")).filter(|k| *k > 0).ok_or("Oppgi kostprisen for aksjene som ble solgt.")?;
                vec![Salg { belop, kost, datter: datter()? }]
            }
            "kostnad" => vec![Driftskostnad { belop }],
            "debetrente" => vec![Debetrente { belop }],
            "skatt" => vec![SkattBetalt { belop }],
            "leverandor" => vec![LeverandorBetalt { belop }],
            "kjop" => vec![Kjop { belop, datter: datter()? }],
            "avsetning" => vec![UtbetalingAvsetning { belop }],
            "nedbetaling" => vec![NedbetalingLaan { belop }],
            "vedtatt" => {
                let dato = svar.and_then(|s| s.felt.get("vedtaksdato")).and_then(|d| iso_dato(d)).ok_or("Oppgi datoen generalforsamlingen vedtok utbyttet (DD.MM.ÅÅÅÅ). Den står i protokollen.")?;
                if !dato.starts_with(&format!("{}-", &l.dato[..4])) {
                    return Err(format!("Vedtaket er datert {}, som ikke er i {}. «Utbytte vedtatt i år» gjelder et vedtak gjort i samme år som utbetalingen. Ble utbyttet vedtatt da fjorårets regnskap ble godkjent, er det utbetaling av avsatt utbytte.", dato_no(&dato), &l.dato[..4]));
                }
                if dato > l.dato {
                    return Err(format!("Vedtaket er datert {}, etter utbetalingen {}. Et utbytte må være vedtatt før det betales ut (aksjeloven § 8-2). Var det ikke vedtatt da, er utbetalingen noe annet: avklar med regnskapsfører.", dato_no(&dato), dato_no(&l.dato)));
                }
                vec![UtbytteVedtatt { belop }]
            }
            "delt" => {
                let utbytte = svar.and_then(|s| s.belop("belop")).filter(|u| *u > 0 && *u < belop).ok_or_else(|| format!("Oppgi hvor mye av {} som er utbytte: mer enn 0 og mindre enn hele beløpet.", kr(belop)))?;
                vec![UtbetalingAvsetning { belop: utbytte }, NedbetalingLaan { belop: belop - utbytte }]
            }
            annet => return Err(format!("Ukjent valg «{annet}».")),
        })
    }

    /// Hvorfor modellen ikke tillater valget nå, med tallene.
    fn sperre(&self, l: &Banklinje, valgt: &str, tilstand: &Tilstand) -> Option<String> {
        let (belop, b) = (l.belop.abs(), &tilstand.bal);
        if let Some(i) = valgt.strip_prefix("utbytte:").and_then(|i| i.parse::<usize>().ok()) {
            let post = &self.selskap.eierposter[i];
            if post.eierandel.is_none() {
                return Some(format!("Eierposten «{}» mangler eierandel_prosent i selskap.yaml.", post.selskap));
            }
        }
        match valgt {
            "salg" if b.datter + b.andre == 0 => return Some("Selskapet har ingen aksjer i balansen å selge.".into()),
            "salg" | "kjop" | "delt" => return None, // avhenger av feltene, kontrolleres når svaret kommer
            _ => {}
        }
        let hendelser = if valgt == "vedtatt" { vec![Hendelse::UtbytteVedtatt { belop }] } else { self.hendelser(l, valgt, None).ok()? };
        if tilstand.utfoer(&hendelser[0]).is_some() {
            return None;
        }
        Some(match valgt {
            "nedbetaling" => format!("Utestående lån fra aksjonær er {}, og beløpet er {}. En nedbetaling kan ikke være større enn lånet.", kr(b.laan), kr(belop)),
            "avsetning" => format!("Utestående avsatt utbytte er {}, og beløpet er {}.", kr(b.avsatt), kr(belop)),
            "vedtatt" => format!(
                "Fri egenkapital i sist godkjente balanse er {}{}, og beløpet er {}. Et utbytte vedtatt i året må ha dekning der, ikke i årets resultat (aksjeloven § 8-1).",
                kr(tilstand.fri_ek_sist),
                if tilstand.res.vedtatt > 0 { format!(", hvorav {} allerede er delt ut i år", kr(tilstand.res.vedtatt)) } else { String::new() },
                kr(belop)
            ),
            "skatt" => format!("Betalbar skatt i balansen er {}, og beløpet er {}. Forskuddsskatt og skatt utover det som er avsatt er utenfor modellen.", kr(b.skatt), kr(belop)),
            "leverandor" => format!("Leverandørgjeld fra i fjor er {}, og beløpet er {}.", kr(b.lev), kr(belop)),
            v if v.starts_with("utbytte:") => "Selskapet har i år både utbytte som er helt fritatt (eierandel over 90 %) og utbytte med 3 %-sjablon fra en eierpost på 20 % eller mer. Den kombinasjonen avgjør ikke Ekorn: avklar med regnskapsfører.".into(),
            _ => "Modellen tillater ikke dette nå.".into(),
        })
    }

    fn vurder(&self, l: &Banklinje, tilstand: &Tilstand) -> Vurdering {
        let tekst = norm(&l.beskrivelse);
        let (belop, b) = (l.belop.abs(), &tilstand.bal);
        let poster = self.eierposter_i(&tekst);
        let mut hjelp: Vec<String> = Vec::new();
        let mut lov: Vec<String> = Vec::new();
        let mut alle: Vec<Valg> = Vec::new();
        let mut auto: Option<(&str, String)> = None;
        let mut auto_utbytte: Option<(String, String)> = None;
        let mut tyder: Option<(String, String)> = None;
        let til_eier = |alle: &mut Vec<Valg>, lov: &mut Vec<String>| {
            if b.avsatt > 0 {
                alle.push(valg("avsetning", "Utbetaling av utbyttet som ble avsatt i fjor", "Gjør opp gjelden «avsatt utbytte». Egenkapitalen ble redusert i fjor og røres ikke nå. Går i aksjonærregisteroppgaven."));
            }
            alle.push(valg("nedbetaling", "Nedbetaling av lånet selskapet har fra deg", "Reduserer «lån fra aksjonær». Verken resultat eller egenkapital påvirkes, og det er ikke utbytte."));
            if b.avsatt > 0 {
                let mut delt = valg("delt", "Delt: noe er utbytte, resten er nedbetaling av lån", "Føres som to linjer: utbyttet mot avsetningen, resten mot lånet.");
                delt.felt.push(belopsfelt("belop", "Hvor mye av beløpet er utbytte?"));
                alle.push(delt);
            }
            let mut vedtatt = valg(
                "vedtatt",
                &format!("Utbytte vedtatt i år, med vedtak datert senest {}", dato_no(&l.dato)),
                "Reduserer egenkapitalen i år og går i aksjonærregisteroppgaven. Generalforsamlingen må ha vedtatt utbyttet før det ble betalt ut, og protokollen fra det møtet er bilaget.",
            );
            vedtatt.felt.push(Felt { id: "vedtaksdato".into(), ledetekst: "Datoen generalforsamlingen vedtok utbyttet".into(), slag: Feltslag::Dato, valgfritt: false });
            alle.push(vedtatt);
            alle.push(utenfor("laan_til_eier", "Lån fra selskapet til deg", "En fordring på aksjonær er utenfor det Ekorn fører, og har egne skatteregler."));
            alle.push(utenfor("kapital_tilbake", "Tilbakebetaling av innbetalt kapital", "Krever egne vedtak og er utenfor det Ekorn fører."));
            lov.extend(["asl 8-1".to_string(), "asl 8-2".to_string(), "asl 3-7".to_string()]);
        };

        let (tittel, spm);
        if l.belop > 0 {
            tittel = format!("Inn {} {}", kr(belop), dato_no(&l.dato));
            spm = format!("{} kom det inn {} med teksten «{}». Hva er dette?", dato_no(&l.dato), kr(belop), l.beskrivelse);
            alle.push(valg("laan_inn", "Penger fra eier til selskapet (lån)", "Føres som «lån fra aksjonær». Selskapet skylder deg pengene, og kan betale dem tilbake uten skatt."));
            for (i, p) in self.selskap.eierposter.iter().enumerate() {
                alle.push(valg(&format!("utbytte:{i}"), &format!("Utbytte fra {}", p.selskap), "Finansinntekt. Fritaksmetoden gjør det meste skattefritt for selskapet."));
            }
            alle.push(valg("rente_inn", "Renter fra banken", "Føres som «andre finansinntekter», og er skattepliktig fullt ut."));
            let mut salg = valg("salg", "Oppgjør for aksjer selskapet har solgt", "Kostprisen går ut av balansen. Forskjellen mellom salgssum og kostpris er gevinst eller tap.");
            salg.felt = vec![aksjeslag(), belopsfelt("kostpris", "Kostprisen for aksjene som ble solgt (hele posten, eller den solgte delen)")];
            alle.push(salg);
            if har(&tekst, &ORD_KAPITAL) {
                hjelp.push("Teksten tyder på en kapitalforhøyelse eller tilleggsinnbetaling. Det krever vedtak i generalforsamlingen og registrering i Foretaksregisteret, og endrer aksjekapitalen, ikke gjelden.".into());
                lov.push("asl 10-1".into());
                alle.push(utenfor("kapitalforhoyelse", "Kapitalforhøyelse eller annet innskudd av egenkapital", "Endrer aksjekapitalen og aksjonærregisteret, og er utenfor det Ekorn fører."));
                tyder = Some(("kapitalforhoyelse".into(), "en kapitalforhøyelse eller tilleggsinnbetaling".into()));
            } else if har(&tekst, &ORD_SKATT) {
                hjelp.push("Penger tilbake fra Skatteetaten er utenfor det Ekorn fører. Velg «noe annet».".into());
            } else if har(&tekst, &ORD_SALG) {
                hjelp.push("Teksten tyder på salg av aksjer. Kostpris, salgssum og dato skal fremgå av avtalen eller sluttseddelen.".into());
            } else if tekst.contains("utbytte") && poster.len() == 1 && self.selskap.eierposter[poster[0]].eierandel.is_some() {
                let p = &self.selskap.eierposter[poster[0]];
                auto_utbytte = Some((format!("utbytte:{}", poster[0]), format!(
                    "Teksten sier utbytte og navngir eierposten {}. Utbytte fra en eierpost er finansinntekt.{}",
                    p.selskap,
                    if p.eierandel.is_some_and(|a| a >= 2000) && !p.er_datter().unwrap_or(false) { " Eierandelen er 20 % eller mer, så utbyttet står på linjen «Utbytte fra datterselskap» i resultatet (linjen dekker også tilknyttet selskap), selv om aksjene står under «Andre aksjer» i balansen." } else { "" }
                )));
            } else if tekst.contains("utbytte") || !poster.is_empty() {
                hjelp.push("Teksten tyder på utbytte eller oppgjør fra en eierpost, men kan ikke knyttes entydig til én.".into());
            } else if tekst.contains("rente") {
                auto = Some(("rente_inn", "Renter inn på kontoen er renteinntekt fra banken.".into()));
            } else if self.gjelder_eier(&tekst) || har(&tekst, &["innskudd", "lån"]) {
                auto = Some(("laan_inn", "Penger inn fra eier føres som lån fra aksjonær.".into()));
            } else {
                hjelp.push("Teksten sier ikke hvem pengene kom fra.".into());
            }
            alle.push(utenfor("annet_inn", "Noe annet", "Andre inntekter enn utbytte, renter og salg av aksjer er utenfor et passivt holdingselskap."));
        } else {
            tittel = format!("Ut {} {}", kr(belop), dato_no(&l.dato));
            spm = format!("{} gikk det ut {} med teksten «{}». Hva er dette?", dato_no(&l.dato), kr(belop), l.beskrivelse);
            let kostnad = valg("kostnad", "En kostnad for selskapet (gebyr, regning)", "Føres som «andre driftskostnader».");
            let stor = belop > STOR_POST;
            if har(&tekst, &ORD_OFFENTLIG) {
                hjelp.push("Teksten tyder på en betaling til det offentlige. Er det selskapets skatt, velg det. Er det et gebyr eller en mulkt, er det en kostnad i regnskapet, men ikke alltid med fradrag i skattemeldingen: Ekorn merker den, så regnskapsføreren ser den.".into());
            }
            if stor {
                hjelp.push(format!("{} er en uvanlig stor post for et passivt holdingselskap. Se over at den hører hjemme i selskapet.", kr(belop)));
            }
            if (tekst.contains("utbytte") || self.gjelder_eier(&tekst)) && !har(&tekst, &ORD_SKATT) {
                til_eier(&mut alle, &mut lov);
                alle.push(kostnad);
                if b.avsatt > 0 && b.laan > 0 {
                    hjelp.push("Selskapet har både avsatt utbytte og lån fra deg, så utbetalingen kan være begge deler. Utbytte er skattepliktig for deg og går i aksjonærregisteroppgaven. En nedbetaling av lån gjør ikke det.".into());
                } else if b.avsatt > 0 && belop <= b.avsatt {
                    auto = Some(("avsetning", "Penger ut til eier, opp til utestående avsatt utbytte, gjør opp avsetningen. Selskapet har ikke lån fra aksjonær.".into()));
                } else {
                    hjelp.push("Det går penger til eier uten at det står et avsatt utbytte fra i fjor som dekker dem. Bare du vet hva utbetalingen er.".into());
                }
            } else {
                alle.push(kostnad);
                alle.push(valg("debetrente", "Renter banken har belastet kontoen (overtrekk)", "Føres som «rentekostnader»."));
                alle.push(valg("skatt", "Betaling av selskapets skatt til Skatteetaten", "Gjør opp «betalbar skatt» i balansen. Det er ikke en ny kostnad."));
                alle.push(valg("leverandor", "Betaling av en regning som sto ubetalt 31.12 i fjor", "Gjør opp «leverandørgjeld». Kostnaden ble ført i fjor."));
                let mut kjop = valg("kjop", "Kjøp av aksjer i et annet selskap", "Føres i balansen til kostpris.");
                kjop.felt = vec![aksjeslag()];
                alle.push(kjop);
                til_eier(&mut alle, &mut lov);
                alle.push(utenfor("annet_ut", "Noe annet (renter på lån, renter til Skatteetaten, utlån, forskuddsbetaling)", "Utenfor det Ekorn fører."));
                let gebyr = har(&tekst, &ORD_GEBYR);
                if tekst.contains("rente") {
                    if har(&tekst, &["debetrente", "overtrekk"]) {
                        auto = Some(("debetrente", "Renter banken belaster kontoen er rentekostnad.".into()));
                    } else {
                        hjelp.push("Renter ut kan være renter banken belaster kontoen, eller renter på et lån, til eier eller til Skatteetaten. De tre siste er utenfor det Ekorn fører.".into());
                    }
                } else if har(&tekst, &ORD_SKATT) {
                    if tilstand.utfoer(&Hendelse::SkattBetalt { belop }).is_some() && !tekst.contains("forsink") {
                        auto = Some(("skatt", "Betaling til Skatteetaten, innenfor betalbar skatt i balansen, gjør opp skattegjelden.".into()));
                    } else {
                        hjelp.push("Betalingen til Skatteetaten kan ikke knyttes til betalbar skatt i balansen.".into());
                    }
                } else if har(&tekst, &ORD_KJOP) || !poster.is_empty() {
                    hjelp.push("Teksten tyder på kjøp av aksjer. Husk å legge eierposten inn i selskap.yaml.".into());
                } else if gebyr && !stor && !har(&tekst, &ORD_OFFENTLIG) && !(b.lev > 0 && belop == b.lev) {
                    auto = Some(("kostnad", "Gebyr fra banken er en driftskostnad.".into()));
                } else if b.lev > 0 && belop <= b.lev {
                    hjelp.push(format!("Selskapet hadde {} i ubetalte regninger 31.12 i fjor. Er dette betalingen av en av dem, er den ikke en ny kostnad.", kr(b.lev)));
                }
            }
        }
        for v in alle.iter_mut().filter(|v| !v.utenfor) {
            v.sperret = self.sperre(l, &v.id, tilstand);
        }
        let mut auto = auto.map(|(id, grunn)| (id.to_string(), grunn)).or(auto_utbytte);
        // En regel som modellen ikke tillater i denne tilstanden, blir et spørsmål.
        if auto.as_ref().is_some_and(|(id, _)| alle.iter().any(|v| v.id == *id && v.sperret.is_some())) {
            auto = None;
        }
        Vurdering { auto, tyder, spoersmaal: Spoersmaal { id: format!("linje-{}", l.nr), gjelder: format!("{} {} {}", l.dato, l.belop, l.beskrivelse), tittel, tekst: spm, hjelp, lov, valg: alle, feil: None } }
    }
}

// --- Fjoråret ------------------------------------------------------------------------

const FJORLINJER: [(&str, &str); 8] = [
    ("andre_driftskostnader", "Andre driftskostnader"),
    ("utbytte_fra_datterselskap", "Utbytte fra datterselskap"),
    ("utbytte_fra_andre_aksjer", "Utbytte fra andre aksjer"),
    ("gevinst_ved_realisasjon_av_aksjer", "Gevinst ved realisasjon av aksjer"),
    ("andre_finansinntekter", "Andre finansinntekter (renteinntekter)"),
    ("rentekostnader", "Rentekostnader"),
    ("tap_ved_realisasjon_av_aksjer", "Tap ved realisasjon av aksjer"),
    ("skattekostnad", "Skattekostnad"),
];

fn enkelt(id: &str, tittel: &str, tekst: &str, hjelp: &[&str], valg: Vec<Valg>) -> Spoersmaal {
    Spoersmaal { id: id.into(), gjelder: String::new(), tittel: tittel.into(), tekst: tekst.into(), hjelp: hjelp.iter().map(|h| h.to_string()).collect(), lov: Vec::new(), valg, feil: None }
}

// --- Kjøringen -----------------------------------------------------------------------

struct Ubetalt {
    leverandoer: String,
    fakturadato: String,
    belop: i64,
}

/// Kjører veiviseren så langt svarene rekker.
pub fn kjor(g: &Grunnlag) -> Result<Veiviser, String> {
    let aar = g.aar;
    let mut vv = Veiviser { aar, steg_i_alt: g.bank.len() + 3, ..Veiviser::default() };
    let fjor = g.fjor_md.as_deref().map(spor::les_regnskap).transpose().map_err(|e| format!("{}/regnskap.md: {e}", aar - 1))?;
    if let Some(f) = fjor.as_ref().filter(|f| f.aar != aar - 1) {
        return Err(format!("{}/regnskap.md gjelder {}, ikke {}.", aar - 1, f.aar, aar - 1));
    }
    let fjortall: BTreeMap<&str, i64> = fjor.as_ref().map(|f| spor::rapportert(f).into_iter().collect()).unwrap_or_default();

    // Åpningsbalansen: fjorårets utgående balanse, ellers selskap.yaml.
    let mut aapning = match &fjor {
        Some(_) => {
            let f = |k: &str| fjortall.get(k).copied().unwrap_or(0);
            crate::modell::Aapning { bank: f("bankinnskudd"), datter: f("aksjer_i_datterselskap"), andre: f("andre_aksjer"), aksjekapital: f("aksjekapital"), overkurs: f("overkursfond"), annen_ek: f("annen_egenkapital"), laan: f("laan_fra_aksjonaer"), lev: f("leverandoergjeld"), skatt: f("betalbar_skatt"), avsatt: f("avsatt_utbytte"), fremfoert: f("underskudd_til_fremfoering_neste_aar") }
        }
        None => {
            for p in &g.selskap.eierposter {
                p.er_datter()?;
            }
            g.selskap.aapning_for(aar)
        }
    };
    let (eiendeler, ek_gjeld) = (aapning.bank + aapning.datter + aapning.andre, aapning.aksjekapital + aapning.overkurs + aapning.annen_ek + aapning.laan + aapning.lev + aapning.skatt + aapning.avsatt);
    if eiendeler != ek_gjeld {
        return Err(format!(
            "Åpningsbalansen går ikke opp: eiendeler er {}, egenkapital og gjeld er {}. Rett {} før året føres. Er fjoråret låst, er fila endret etter låsingen: ekorn kontroller viser hva, og fila skal da legges tilbake slik den var.",
            kr(eiendeler),
            kr(ek_gjeld),
            if fjor.is_some() { format!("{}/regnskap.md", aar - 1) } else { "aapningsbalanse og eierposter i selskap.yaml".to_string() }
        ));
    }

    // Et svar brukes bare når det er gitt på nøyaktig dette spørsmålet og valget fortsatt finnes.
    let mut merknader: Vec<String> = Vec::new();
    let gyldig = |s: &Spoersmaal, merknader: &mut Vec<String>| -> Option<Svar> {
        let svar = *g.svar.for_id(&s.id).last()?;
        if svar.gjelder != s.gjelder {
            merknader.push(format!("Svaret på {} gjelder ikke lenger: bankeksporten er endret på den linja. Spørsmålet stilles på nytt.", s.id));
            return None;
        }
        match s.valg.iter().find(|v| v.id == svar.valg) {
            Some(v) if v.sperret.is_none() => Some(svar.clone()),
            _ => {
                merknader.push(format!("Svaret «{}» på {} passer ikke lenger med regnskapet slik det står nå. Spørsmålet stilles på nytt.", svar.valg, s.id));
                None
            }
        }
    };
    macro_rules! spoer {
        ($s:expr) => {{
            vv.neste = Some($s);
            vv.merknader = merknader;
            return Ok(vv);
        }};
    }
    let svartekst = |s: &Spoersmaal, svar: &Svar| s.valg.iter().find(|v| v.id == svar.valg).map(|v| v.tekst.clone()).unwrap_or_default();

    // Uten fjorårets regnskap må to ting oppgis: fremførbart underskudd og fjorårets tall.
    let mut fjor_resultat: BTreeMap<&str, i64> = BTreeMap::new();
    let eldre_selskap = g.selskap.stiftelsesaar.is_none_or(|s| s < aar);
    if fjor.is_none() && eldre_selskap {
        vv.steg_i_alt += 2;
        let mut oppgi = valg("oppgi", "Ja, selskapet har underskudd til fremføring", "Trekkes fra når selskapet får skattepliktig inntekt.");
        oppgi.felt.push(belopsfelt("belop", "Fremførbart underskudd 01.01, fra fjorårets skattemelding"));
        let s = enkelt(
            "fremfoert",
            "Underskudd fra tidligere år",
            &format!("Hadde selskapet underskudd til fremføring ved inngangen til {aar}?"),
            &["Tallet står i fjorårets skattemelding. Ekorn finner det selv fra og med neste år."],
            vec![valg("ingen", "Nei, ikke noe underskudd til fremføring", "Fremførbart underskudd 01.01 settes til 0."), oppgi],
        );
        let Some(svar) = gyldig(&s, &mut merknader) else { spoer!(s) };
        aapning.fremfoert = if svar.valg == "oppgi" {
            match svar.belop("belop").filter(|b| *b >= 0) {
                Some(b) => b,
                None => spoer!(Spoersmaal { feil: Some("Underskuddet må oppgis som et beløp i kroner, 0 eller mer, for eksempel 12500.".into()), ..s }),
            }
        } else {
            0
        };
        vv.ferdige.push(Ferdig { flagg: None, id: s.id.clone(), tittel: s.tittel.clone(), utfall: format!("Fremførbart underskudd 01.01: {}", kr(aapning.fremfoert)), grunn: "Ditt svar.".into(), automatisk: false, linje: None, valgt: Some(svar.valg.clone()), spoersmaal: Some(s.clone()) });

        let mut tall = valg("tall", "Selskapet hadde inntekter eller kostnader i fjor", "Tallene står i fjorårets innsendte årsregnskap, som også finnes i Regnskapsregisteret.");
        tall.felt = FJORLINJER.iter().map(|(id, navn)| Felt { id: id.to_string(), ledetekst: navn.to_string(), slag: Feltslag::Belop, valgfritt: true }).collect();
        let s = enkelt(
            "fjor",
            "Fjorårets resultat",
            &format!("Årsregnskapet skal vise tallene for {} ved siden av årets. Hva var resultatregnskapet for {}?", aar - 1, aar - 1),
            &["Balansen per 31.12 i fjor er hentet fra selskap.yaml. Resultatregnskapet finnes ikke i noen fil, så det må oppgis her."],
            vec![valg("ingen", &format!("Selskapet hadde verken inntekter eller kostnader i {}", aar - 1), "Alle linjene settes til 0."), tall],
        );
        let Some(svar) = gyldig(&s, &mut merknader) else { spoer!(s) };
        if svar.valg == "tall" {
            for (id, navn) in FJORLINJER {
                let celle = svar.felt.get(id).map(|c| c.trim()).unwrap_or("");
                match if celle.is_empty() { Some(0) } else { til_ore(celle).filter(|b| *b >= 0) } {
                    Some(b) => fjor_resultat.insert(id, b),
                    None => spoer!(Spoersmaal { feil: Some(format!("«{navn}»: «{celle}» er ikke et gyldig beløp.")), ..s }),
                };
            }
        }
        vv.ferdige.push(Ferdig { flagg: None, id: s.id.clone(), tittel: s.tittel.clone(), utfall: if svar.valg == "tall" { FJORLINJER.iter().filter(|(id, _)| fjor_resultat.get(id).copied().unwrap_or(0) != 0).map(|(id, navn)| format!("{navn} {}", kr(fjor_resultat[id]))).collect::<Vec<_>>().join(", ") } else { svartekst(&s, &svar) }, grunn: "Ditt svar.".into(), automatisk: false, linje: None, valgt: Some(svar.valg.clone()), spoersmaal: Some(s.clone()) });
    }

    // Banklinjene, i datorekkefølge.
    let regler = Regler { selskap: &g.selskap };
    let mut tilstand = Tilstand::ny(&aapning);
    let mut bank: Vec<&Banklinje> = g.bank.iter().collect();
    bank.sort_by(|a, b| a.dato.cmp(&b.dato));
    let mut logg: Vec<(String, String, i64, String)> = Vec::new();
    for l in bank {
        let Vurdering { auto, tyder, spoersmaal: s } = regler.vurder(l, &tilstand);
        let svar = gyldig(&s, &mut merknader);
        let flagg = svar.as_ref().and_then(|svar| match (&tyder, &auto) {
            (Some((id, hva)), _) if *id != svar.valg => Some(format!("Teksten i banken tyder på {hva}, men eieren svarte «{}».", svartekst(&s, svar))),
            (_, Some((id, _))) if *id != svar.valg => Some(format!("Ekorns regel ville ført linja som «{}», men eieren svarte «{}».", s.valg.iter().find(|v| v.id == *id).map(|v| v.tekst.as_str()).unwrap_or(id), svartekst(&s, svar))),
            _ => None,
        });
        let flagg = flagg.or_else(|| (svar.as_ref().is_some_and(|s| s.valg == "nedbetaling") && l.beskrivelse.to_lowercase().contains("utbytte")).then(|| "Teksten i banken sier utbytte, men eieren svarte nedbetaling av lån. Det er eierens svar som er ført. Var det utbytte, skal det ha et vedtak i generalforsamlingen, og svaret rettes med angre.".to_string()));
        let flagg = flagg.or_else(|| (svar.as_ref().is_some_and(|s| s.valg == "kostnad") && har(&l.beskrivelse.to_lowercase(), &ORD_OFFENTLIG)).then(|| OFFENTLIG_FLAGG.to_string()));
        let (valgt, grunn, automatisk) = match (&svar, auto) {
            (Some(svar), _) => (svar.valg.clone(), "Ditt svar.".to_string(), false),
            (None, Some((id, grunn))) => (id, grunn, true),
            (None, None) => spoer!(s),
        };
        if let Some(v) = s.valg.iter().find(|v| v.id == valgt && v.utenfor) {
            vv.utenfor = Some(format!(
                "{} «{}» ({}) er besvart med «{}». {} Ekorn kan derfor ikke føre {aar} for deg.\n\nDette skjer nå:\n- Svarene dine er lagret, og ingenting er gått tapt.\n- Er svaret riktig, må en regnskapsfører føre {aar}. Gi dem det Ekorn har kommet fram til så langt: ekorn gjennomgang {aar}.\n- Var svaret feil, ta det tilbake og svar på nytt.",
                dato_no(&l.dato),
                l.beskrivelse,
                kr(l.belop),
                v.tekst,
                v.forklaring
            ));
            vv.utenfor_svar = Some(s.id.clone());
            vv.merknader = merknader;
            return Ok(vv);
        }
        let hendelser = match regler.hendelser(l, &valgt, svar.as_ref()) {
            Ok(h) => h,
            Err(feil) => spoer!(Spoersmaal { feil: Some(feil), ..s }),
        };
        let mut ny = tilstand.clone();
        for h in &hendelser {
            match ny.utfoer(h) {
                Some((neste, _)) => ny = neste,
                None => {
                    let feil = match h {
                        Hendelse::Salg { kost, datter, .. } => format!("Kostprisen {} er større enn det som står på linjen ({}).", kr(*kost), kr(if *datter { tilstand.bal.datter } else { tilstand.bal.andre })),
                        Hendelse::UtbetalingAvsetning { belop } => format!("Utbyttedelen {} er større enn utestående avsatt utbytte ({}).", kr(*belop), kr(tilstand.bal.avsatt)),
                        Hendelse::NedbetalingLaan { belop } => format!("Nedbetalingsdelen {} er større enn utestående lån fra aksjonær ({}).", kr(*belop), kr(tilstand.bal.laan)),
                        _ => "Modellen tillater ikke dette nå.".to_string(),
                    };
                    spoer!(Spoersmaal { feil: Some(feil), ..s })
                }
            }
        }
        tilstand = ny;
        let fortegn = l.belop.signum();
        for h in &hendelser {
            logg.push((l.dato.clone(), l.beskrivelse.clone(), fortegn * h.belop().unwrap_or(0), betegnelse(h)));
            match h {
                Hendelse::Kjop { belop, .. } if !g.selskap.eierposter.iter().any(|p| p.kjopt_aar == Some(aar) && p.kostpris == *belop) => merknader.push(format!(
                    "Aksjene kjøpt {} ({}) må inn i selskap.yaml under eierposter, med kjøpsåret så de ikke regnes med i åpningsbalansen:\n  - selskap: \"<navnet på selskapet>\"\n    org_nummer: \"<9 siffer>\"\n    eierandel_prosent: <andel>\n    kostpris: {}\n    kjopt_aar: {aar}",
                    dato_no(&l.dato),
                    kr(*belop),
                    t(*belop).replace(' ', "")
                )),
                Hendelse::Salg { .. } => merknader.push(format!("Aksjer er solgt {}. Fjern eierposten fra selskap.yaml, eller sett ned kostprisen hvis bare en del er solgt.", dato_no(&l.dato))),
                _ => {}
            }
        }
        let vedtaksdato = svar.as_ref().filter(|s| s.valg == "vedtatt").and_then(|s| s.felt.get("vedtaksdato")).and_then(|d| iso_dato(d));
        if let Some(k) = hendelser.iter().find_map(|h| bilagskrav(&s.id, l, h, automatisk, vedtaksdato.as_deref())) {
            vv.bilag.push(k);
        }
        let vedtak = vedtaksdato.as_ref().map(|d| format!(" (vedtak datert {})", dato_no(d))).unwrap_or_default();
        vv.ferdige.push(Ferdig { flagg, id: s.id.clone(), tittel: format!("{} {} {}", l.dato, l.beskrivelse, t(l.belop)), utfall: hendelser.iter().map(betegnelse).collect::<Vec<_>>().join(" + ") + &vedtak, grunn, automatisk, linje: Some(l.clone()), valgt: Some(valgt.clone()), spoersmaal: (!automatisk).then(|| s.clone()) });
    }

    // En konto i minus 31.12 er gjeld til banken, og et lån i banken er utenfor modellen.
    if tilstand.bal.bank < 0 {
        vv.utenfor = Some(format!(
            "Åpningssaldoen ({}) og linjene i bankeksporten gir {} på kontoen 31.12.{aar}. En konto i minus ved årets slutt er gjeld til banken (kassekreditt eller overtrekk), og det er utenfor det Ekorn fører.\n\nDette skjer nå:\n- Svarene dine er lagret, og ingenting er gått tapt.\n- Var kontoen ikke i minus, mangler det en innbetaling i bankeksporten, eller åpningssaldoen i selskap.yaml er feil. Rett det og kjør veiviseren igjen.\n- Var den i minus, må en regnskapsfører føre {aar}: ekorn gjennomgang {aar} viser det Ekorn har kommet fram til så langt.",
            kr(aapning.bank),
            kr(tilstand.bal.bank)
        ));
        vv.merknader = merknader;
        return Ok(vv);
    }

    // Årsslutt: saldoen mot banken, ubetalte regninger og utbytte for året.
    let mut oppgi = valg("oppgi", "Oppgi saldoen", "Ekorn sammenligner med det bankeksporten gir.");
    oppgi.felt.push(belopsfelt("belop", &format!("Saldo på kontoen 31.12.{aar} ifølge banken")));
    let s = enkelt(
        "saldo",
        "Stemmer banken?",
        &format!("Hva sto på selskapets bankkonto 31.12.{aar}, ifølge årsoppgaven eller kontoutskriften fra banken?"),
        &[&format!("Åpningssaldoen 01.01.{aar} er {}, hentet fra {}.", kr(aapning.bank), if fjor.is_some() { format!("{}/regnskap.md", aar - 1) } else { "åpningsbalansen i selskap.yaml".to_string() }), "Ekorn regner saldoen fra åpningssaldoen og linjene i bankeksporten. Stemmer den ikke med banken, mangler det en transaksjon, eller åpningssaldoen er feil. Da skal ikke året føres før det er funnet."],
        vec![oppgi],
    );
    let Some(svar) = gyldig(&s, &mut merknader) else { spoer!(s) };
    match svar.belop("belop") {
        Some(b) if b == tilstand.bal.bank => {}
        Some(b) => spoer!(Spoersmaal {
            // Tallet som ville gått gjennom oppgis ikke: da kontrollerte svaret ingenting.
            feil: Some(format!("{} stemmer ikke med åpningssaldoen ({}) pluss linjene i bankeksporten. Les tallet en gang til på årsoppgaven fra banken. Er det riktig, mangler en linje i bankeksporten eller står dobbelt, eller åpningssaldoen er feil: da skal ikke året føres før det er funnet.", kr(b), kr(aapning.bank))),
            ..s
        }),
        None => spoer!(Spoersmaal { feil: Some("Oppgi saldoen som et beløp.".into()), ..s }),
    }
    vv.bilag.push(Bilagskrav {
        id: "saldo".into(),
        gjelder: format!("Bankinnskudd 31.12.{aar} ({})", kr(tilstand.bal.bank)),
        dokument: "Årsoppgave fra banken, eller kontoutskrift som viser saldoen 31.12".into(),
        hvorfor: "Alle balanseposter skal være dokumentert når årsregnskapet lages (bokføringsloven § 11).".into(),
        paakrevd: true,
    });
    vv.ferdige.push(Ferdig { flagg: None, id: s.id.clone(), tittel: s.tittel.clone(), utfall: format!("Saldoen 31.12 er {}, og stemmer med banken.", kr(tilstand.bal.bank)), grunn: "Ditt svar, kontrollert mot bankeksporten.".into(), automatisk: false, linje: None, valgt: None, spoersmaal: None });

    let mut ubetalte: Vec<Ubetalt> = Vec::new();
    let mut ferdig = false;
    let regning = || {
        let mut v = valg("legg_til", "Legg til en ubetalt regning", "Føres som kostnad i år, med leverandørgjeld som motpost. Betalingen neste år er da ikke en ny kostnad.");
        v.felt = vec![
            Felt { id: "leverandoer".into(), ledetekst: "Leverandør".into(), slag: Feltslag::Tekst, valgfritt: false },
            Felt { id: "fakturadato".into(), ledetekst: "Fakturadato".into(), slag: Feltslag::Dato, valgfritt: false },
            belopsfelt("belop", "Beløp"),
        ];
        v
    };
    let ubetalt_spm = |har_noen: bool| {
        enkelt(
            "ubetalte",
            "Ubetalte regninger",
            &if har_noen { "Har selskapet flere ubetalte regninger?".to_string() } else { format!("Har selskapet regninger som gjelder {aar}, men som ikke var betalt 31.12.{aar}?") },
            &["Bankeksporten viser bare det som er betalt. En regning fra regnskapsfører eller et gebyr fakturert i desember skal likevel med i årets regnskap. Fakturaen er bilaget."],
            if har_noen { vec![valg("ferdig", "Nei, det var alle", "Går videre."), regning()] } else { vec![valg("ingen", "Nei, ingen ubetalte regninger", "Leverandørgjelden fra i år blir 0."), regning()] },
        )
    };
    for svar in g.svar.for_id("ubetalte") {
        let s = ubetalt_spm(!ubetalte.is_empty());
        match svar.valg.as_str() {
            "legg_til" => {
                let leverandoer = svar.felt.get("leverandoer").map(|l| l.replace('|', "/").trim().to_string()).unwrap_or_default();
                let raa_dato = svar.felt.get("fakturadato").map(|d| d.trim()).unwrap_or("");
                let raatt_belop = svar.felt.get("belop").map(|d| d.trim()).unwrap_or("");
                let feil = if leverandoer.is_empty() {
                    Some("Leverandør mangler: skriv hvem regningen er fra.".to_string())
                } else if iso_dato(raa_dato).is_none() {
                    Some(format!("Fakturadato: «{raa_dato}» er ikke en dato. Skriv den som DD.MM.ÅÅÅÅ, for eksempel 15.12.{aar}."))
                } else if iso_dato(raa_dato).is_some_and(|d| d[..4].parse::<i32>().is_ok_and(|a| a != aar && a != aar + 1)) {
                    Some(format!("Fakturadato: {} er verken i {aar} eller tidlig i {}. En ubetalt regning her er en kostnad for {aar} som sto ubetalt 31.12.{aar}. En eldre regning hører til et tidligere år: avklar med regnskapsfører.", dato_no(&iso_dato(raa_dato).unwrap_or_default()), aar + 1))
                } else if svar.belop("belop").filter(|b| *b > 0).is_none() {
                    Some(format!("Beløp: «{raatt_belop}» er ikke et beløp over 0. Skriv det i kroner, for eksempel 6250 eller 6 250,50."))
                } else {
                    None
                };
                match (feil, iso_dato(raa_dato), svar.belop("belop")) {
                    (None, Some(fakturadato), Some(belop)) => ubetalte.push(Ubetalt { leverandoer, fakturadato, belop }),
                    (feil, _, _) => spoer!(Spoersmaal { feil: Some(feil.unwrap_or_else(|| "Regningen kunne ikke leses. Regningen er ikke lagt til.".to_string())), ..s }),
                }
            }
            "ingen" if ubetalte.is_empty() => ferdig = true,
            "ferdig" if !ubetalte.is_empty() => ferdig = true,
            _ => {}
        }
        if ferdig {
            break;
        }
    }
    let s = ubetalt_spm(!ubetalte.is_empty());
    if !ferdig {
        spoer!(s);
    }
    let sum_ubetalt: i64 = ubetalte.iter().map(|u| u.belop).sum();
    for (i, u) in ubetalte.iter().enumerate() {
        vv.bilag.push(Bilagskrav {
            id: format!("ubetalt-{}", i + 1),
            gjelder: format!("Ubetalt regning fra {}, datert {} ({})", u.leverandoer, dato_no(&u.fakturadato), kr(u.belop)),
            dokument: "Fakturaen".into(),
            hvorfor: format!("{B10} Fakturaen viser også at kostnaden hører til {aar}."),
            paakrevd: true,
        });
    }
    vv.ferdige.push(Ferdig { flagg: None, id: "ubetalte".into(), tittel: s.tittel.clone(), utfall: if ubetalte.is_empty() { "Ingen ubetalte regninger.".into() } else { format!("{} regning(er), i alt {}.", ubetalte.len(), kr(sum_ubetalt)) }, grunn: "Ditt svar.".into(), automatisk: false, linje: None, valgt: None, spoersmaal: None });

    let fri_ek = tilstand.bal.overkurs + tilstand.bal.annen_ek + tilstand.aarsresultat(sum_ubetalt) - tilstand.res.vedtatt;
    let mut belop = valg("belop", "Ja, styret foreslår utbytte", "Avsettes som gjeld per 31.12 og reduserer egenkapitalen i år. Generalforsamlingen vedtar det når den godkjenner årsregnskapet.");
    belop.felt.push(belopsfelt("belop", "Utbytte for året"));
    if fri_ek <= 0 {
        belop.sperret = Some(format!("Fri egenkapital etter årets resultat er {}. Det er ikke noe å dele ut (aksjeloven § 8-1).", kr(fri_ek)));
    }
    let s = Spoersmaal {
        lov: vec!["asl 8-1".into(), "asl 8-2".into()],
        ..enkelt(
            "utbytte",
            "Utbytte for året",
            &format!("Foreslår styret utbytte for {aar}?"),
            &[&format!("Årsresultatet er {}. Fri egenkapital etter årets resultat er {}: mer enn det kan ikke deles ut (aksjeloven § 8-1).", kr(tilstand.aarsresultat(sum_ubetalt)), kr(fri_ek))],
            vec![valg("ingen", "Nei, ikke noe utbytte for året", "Hele resultatet blir stående i selskapet."), belop],
        )
    };
    let Some(svar) = gyldig(&s, &mut merknader) else { spoer!(s) };
    let avsetning = if svar.valg == "belop" {
        match svar.belop("belop").filter(|b| *b > 0) {
            Some(b) if b <= fri_ek => b,
            Some(b) => spoer!(Spoersmaal { feil: Some(format!("{} har ikke dekning: fri egenkapital etter årets resultat er {} (aksjeloven § 8-1).", kr(b), kr(fri_ek))), ..s }),
            None => spoer!(Spoersmaal { feil: Some("Oppgi et beløp over 0, eller svar nei.".into()), ..s }),
        }
    } else {
        0
    };
    vv.ferdige.push(Ferdig { flagg: None, id: s.id.clone(), tittel: s.tittel.clone(), utfall: if avsetning > 0 { format!("Avsatt utbytte for året: {}.", kr(avsetning)) } else { "Ikke noe utbytte for året.".into() }, grunn: "Ditt svar, kontrollert mot fri egenkapital.".into(), automatisk: false, linje: None, valgt: Some(svar.valg.clone()), spoersmaal: Some(s.clone()) });

    let foer = tilstand.clone();
    let Some((slutt, _)) = tilstand.utfoer(&Hendelse::Aarsslutt { ubetalt: sum_ubetalt, avsetning }) else {
        vv.utenfor = Some(format!(
            "Året kan ikke avsluttes: utbyttet som er vedtatt og utbetalt i året ({}) gir negativ fri egenkapital per 31.12 ({}). Utdelingen kan være ulovlig (aksjeloven §§ 8-1 og 3-7). Avklar med regnskapsfører.",
            kr(foer.res.vedtatt),
            kr(fri_ek)
        ));
        vv.merknader = merknader;
        return Ok(vv);
    };

    let md = skriv_md(g, &aapning, &foer, &slutt, &fjortall, &fjor_resultat, &logg, &ubetalte, &merknader, &vv.ferdige);
    // Det ferdige regnskapet må gå gjennom samme kontroll som `ekorn sjekk`.
    let sjekk = spor::sjekk(&md, Some(&g.selskap)).map_err(|e| format!("Intern feil: regnskapet veiviseren skrev kan ikke leses ({e})."))?;
    if !sjekk.avvik.is_empty() {
        return Err(format!("Intern feil: regnskapet veiviseren skrev går ikke gjennom kontrollen. Ingenting er skrevet. {}", sjekk.avvik.join(" ")));
    }
    let f = &slutt.fjor;
    vv.noekkeltall = vec![
        ("Årsresultat".into(), f.aarsresultat),
        ("Skattekostnad".into(), f.skattekostnad),
        ("Bankinnskudd 31.12".into(), slutt.bal.bank),
        ("Sum eiendeler".into(), slutt.eiendeler()),
        ("Egenkapital 31.12".into(), slutt.egenkapital()),
        ("Avsatt utbytte for året".into(), f.avsetning),
        ("Underskudd til fremføring neste år".into(), slutt.fremfoert),
    ];
    vv.regnskap_md = Some(md);
    vv.merknader = merknader;
    Ok(vv)
}

#[allow(clippy::too_many_arguments)]
fn skriv_md(g: &Grunnlag, aap: &crate::modell::Aapning, foer: &Tilstand, slutt: &Tilstand, fjortall: &BTreeMap<&str, i64>, fjor_resultat: &BTreeMap<&str, i64>, logg: &[(String, String, i64, String)], ubetalte: &[Ubetalt], merknader: &[String], ferdige: &[Ferdig]) -> String {
    let (aar, f, b) = (g.aar, &slutt.fjor, &slutt.bal);
    // Fjorårskolonnen: fjorårets regnskap når det finnes, ellers åpningsbalansen og svaret om fjoråret.
    let fjor = |k: &str| -> i64 {
        if let Some(v) = fjortall.get(k) {
            return *v;
        }
        if !fjortall.is_empty() {
            return 0;
        }
        let r = |k: &str| fjor_resultat.get(k).copied().unwrap_or(0);
        match k {
            "bankinnskudd" => aap.bank,
            "aksjer_i_datterselskap" => aap.datter,
            "andre_aksjer" => aap.andre,
            "sum_eiendeler" => aap.bank + aap.datter + aap.andre,
            "aksjekapital" => aap.aksjekapital,
            "overkursfond" => aap.overkurs,
            "annen_egenkapital" => aap.annen_ek,
            "laan_fra_aksjonaer" => aap.laan,
            "leverandoergjeld" => aap.lev,
            "betalbar_skatt" => aap.skatt,
            "avsatt_utbytte" => aap.avsatt,
            "sum_egenkapital_og_gjeld" => aap.aksjekapital + aap.overkurs + aap.annen_ek + aap.laan + aap.lev + aap.skatt + aap.avsatt,
            "aarsresultat" => r("utbytte_fra_datterselskap") + r("utbytte_fra_andre_aksjer") + r("gevinst_ved_realisasjon_av_aksjer") + r("andre_finansinntekter") - r("andre_driftskostnader") - r("rentekostnader") - r("tap_ved_realisasjon_av_aksjer") - r("skattekostnad"),
            annet => r(annet),
        }
    };
    let naa: BTreeMap<&str, i64> = slutt.beregnet().into_iter().collect();
    let mut ut = format!("# Regnskap {aar}, {}\n\nFørt med Ekorns veiviser fra `{aar}/bankeksport.csv`. Svarene står i `{aar}/svar.yaml`.\n\n", g.selskap.navn);
    let rad = |navn: &str, k: Option<&str>| match k {
        Some(k) => format!("| {navn} | {} | {} |\n", t(naa.get(k).copied().unwrap_or(0)), t(fjor(k))),
        None => format!("| {navn} | 0 | 0 |\n"),
    };
    let hode = format!("| Post | {aar} | {} |\n|---|--:|--:|\n", aar - 1);
    ut += &format!("## Resultatregnskap\n{hode}");
    for (navn, k) in [
        ("Salgsinntekter", None),
        ("Andre driftsinntekter", None),
        ("Lønnskostnader", None),
        ("Avskrivninger", None),
        ("Andre driftskostnader", Some("andre_driftskostnader")),
        ("Utbytte fra datterselskap", Some("utbytte_fra_datterselskap")),
        ("Utbytte fra andre aksjer", Some("utbytte_fra_andre_aksjer")),
        ("Gevinst ved realisasjon av aksjer", Some("gevinst_ved_realisasjon_av_aksjer")),
        ("Andre finansinntekter (renteinntekter)", Some("andre_finansinntekter")),
        ("Rentekostnader", Some("rentekostnader")),
        ("Tap ved realisasjon av aksjer", Some("tap_ved_realisasjon_av_aksjer")),
        ("Andre finanskostnader", None),
        ("Skattekostnad", Some("skattekostnad")),
        ("**Årsresultat**", Some("aarsresultat")),
    ] {
        ut += &rad(navn, k);
    }
    ut += &format!("\n## Balanse per 31.12\n### Eiendeler\n{hode}");
    for (navn, k) in [("Aksjer i datterselskap", Some("aksjer_i_datterselskap")), ("Andre aksjer", Some("andre_aksjer")), ("Langsiktige fordringer", None), ("Kortsiktige fordringer", None), ("Bankinnskudd", Some("bankinnskudd")), ("**Sum eiendeler**", Some("sum_eiendeler"))] {
        ut += &rad(navn, k);
    }
    ut += &format!("\n### Egenkapital og gjeld\n{hode}");
    for (navn, k) in [
        ("Aksjekapital", Some("aksjekapital")),
        ("Overkursfond", Some("overkursfond")),
        ("Annen egenkapital", Some("annen_egenkapital")),
        ("Lån fra aksjonær", Some("laan_fra_aksjonaer")),
        ("Andre langsiktige lån", None),
        ("Leverandørgjeld", Some("leverandoergjeld")),
        ("Betalbar skatt", Some("betalbar_skatt")),
        ("Skyldige offentlige avgifter", None),
        ("Avsatt utbytte", Some("avsatt_utbytte")),
        ("Annen kortsiktig gjeld", None),
        ("**Sum egenkapital og gjeld**", Some("sum_egenkapital_og_gjeld")),
    ] {
        ut += &rad(navn, k);
    }
    let en = |navn: &str, v: i64| format!("| {navn} | {} |\n", t(v));
    let hode1 = format!("| Post | {aar} |\n|---|--:|\n");
    ut += &format!("\n## Skattemessig\n{hode1}");
    for (navn, v) in [
        ("Fremførbart underskudd 01.01 (fjorårets «Underskudd til fremføring neste år», eller fjorårets skattemelding)", aap.fremfoert),
        ("Mottatt utbytte (datterselskap og andre aksjer)", f.utb_datter + f.utb_andre),
        ("Skattepliktig del av utbyttet (3 %-sjablon, 0 ved eierandel over 90 %)", f.skl_utbytte),
        ("Renteinntekter (fullt skattepliktig)", f.fin),
        ("Driftskostnader og rentekostnader (fradrag)", f.drift + f.rente),
        ("Gevinst (+) / tap (−) ved realisasjon av aksjer, holdt utenfor (fritaksmetoden)", f.gevinst - f.tap),
        ("Skattepliktig inntekt før fradrag", f.skl_inntekt),
        ("Anvendt fremført underskudd", f.anvendt),
        ("Skattepliktig inntekt", f.skl_inntekt - f.anvendt),
        ("Beregnet skatt (22 %)", f.skattekostnad),
        ("**Underskudd til fremføring neste år**", slutt.fremfoert),
    ] {
        ut += &en(navn, v);
    }
    ut += &format!("\n## Utbytte\n{hode1}");
    for (navn, v) in [
        ("Utestående avsatt utbytte 01.01", aap.avsatt),
        ("Utbetalt i året mot den avsetningen", f.utbetalt - f.vedtatt),
        ("Utbytte vedtatt og utbetalt i året (uten forutgående avsetning)", f.vedtatt),
        ("Avsatt for året (styrets forslag, vedtas i protokollen)", f.avsetning),
        ("**Utestående avsatt utbytte 31.12**", b.avsatt),
    ] {
        ut += &en(navn, v);
    }
    ut += "\n## Ubetalte regninger per 31.12\n| Leverandør | Fakturadato | Beløp |\n|---|---|--:|\n";
    if ubetalte.is_empty() {
        ut += "| Ingen | | |\n";
    }
    for u in ubetalte {
        ut += &format!("| {} | {} | {} |\n", u.leverandoer, u.fakturadato, t(u.belop));
    }
    let sum_ubetalt: i64 = ubetalte.iter().map(|u| u.belop).sum();
    ut += &format!("\n{hode1}");
    for (navn, v) in [("Leverandørgjeld 01.01", aap.lev), ("Betalt i året", aap.lev - foer.bal.lev), ("Ubetalte regninger per 31.12", sum_ubetalt), ("**Leverandørgjeld 31.12**", b.lev)] {
        ut += &en(navn, v);
    }
    ut += "\n## Transaksjonslogg\n| Dato | Beskrivelse | Beløp | Klassifisert som |\n|---|---|--:|---|\n";
    for (dato, beskrivelse, belop, klass) in logg {
        ut += &format!("| {dato} | {beskrivelse} | {} | {klass} |\n", t(*belop));
    }
    ut += "\n## Merknader\n- Balansekontroll: sum eiendeler = sum EK og gjeld (✓)\n- Saldoen 31.12 er kontrollert mot banken.\n";
    for f in ferdige.iter().filter(|f| !f.automatisk && f.id.starts_with("linje-")) {
        ut += &format!("- {}: ført som «{}» etter svar i veiviseren.\n", f.tittel, f.utfall);
    }
    for m in merknader {
        ut += &format!("- {m}\n");
    }
    ut
}

/// Veiviseren som data, for en språkmodell eller et skript som leder brukeren gjennom
/// uten tastaturdialogen. `avvist` er grunnen når det siste svaret ikke kunne brukes.
pub fn til_json(vv: &Veiviser, avvist: Option<&str>) -> serde_json::Value {
    use serde_json::json;
    let aar = vv.aar;
    let felt = |f: &Felt| {
        let (slag, alternativer) = match &f.slag {
            Feltslag::Belop => ("belop_i_kroner", None),
            Feltslag::Tekst => ("tekst", None),
            Feltslag::Dato => ("dato_aaaa-mm-dd", None),
            Feltslag::Valg(a) => ("ett_av", Some(a.iter().map(|(id, tekst)| json!({"id": id, "tekst": tekst})).collect::<Vec<_>>())),
        };
        json!({"id": f.id, "ledetekst": f.ledetekst, "slag": slag, "valgfritt": f.valgfritt, "alternativer": alternativer})
    };
    let neste = vv.neste.as_ref().map(|s| {
        json!({
            "id": s.id, "tittel": s.tittel, "tekst": s.tekst, "hjelp": s.hjelp, "lov": s.lov,
            "valg": s.valg.iter().map(|v| json!({
                "id": v.id, "tekst": v.tekst, "forklaring": v.forklaring, "sperret": v.sperret,
                "utenfor_modellen": v.utenfor, "felt": v.felt.iter().map(felt).collect::<Vec<_>>(),
            })).collect::<Vec<_>>(),
        })
    });
    let (tilstand, slik) = if vv.utenfor.is_some() {
        let angre = vv.utenfor_svar.as_ref().map(|id| format!(" Var svaret feil, ta det tilbake med: ekorn foer {aar} --angre {id}.")).unwrap_or_default();
        ("utenfor_modellen", format!("Året kan ikke føres med Ekorn slik det står. Forklar eieren hvorfor, med teksten i «utenfor».{angre} Ellers må regnskapsfører føre året: ekorn gjennomgang {aar} lager det de trenger."))
    } else if let Some(s) = &vv.neste {
        ("venter_paa_svar", format!("ekorn foer {aar} --svar {} <valg-id> [felt=verdi ...]. Still spørsmålet til eieren, og svar aldri på eierens vegne.", s.id))
    } else {
        ("klar_til_aa_skrives", format!("Vis nøkkeltallene til eieren. Når eieren sier ja: ekorn foer {aar} --skriv. Angre et svar med: ekorn foer {aar} --angre <id>."))
    };
    let kroner = |oere: i64| if oere % 100 == 0 { json!(oere / 100) } else { json!(oere as f64 / 100.0) };
    json!({
        "aar": aar,
        "tilstand": tilstand,
        "avvist": avvist,
        "steg": vv.ferdige.len() + usize::from(vv.neste.is_some()),
        "steg_i_alt": vv.steg_i_alt.max(vv.ferdige.len() + usize::from(vv.neste.is_some())),
        "neste": neste,
        "utenfor": vv.utenfor,
        "ferdige": vv.ferdige.iter().map(|f| json!({"id": f.id, "tittel": f.tittel, "utfall": f.utfall, "grunn": f.grunn, "automatisk": f.automatisk, "flagg": f.flagg})).collect::<Vec<_>>(),
        "noekkeltall": if vv.neste.is_none() && vv.utenfor.is_none() { vv.noekkeltall.iter().map(|(n, v)| json!({"navn": n, "kroner": kroner(*v)})).collect::<Vec<_>>() } else { Vec::new() },
        "merknader": vv.merknader,
        "bilag": vv.bilag.iter().enumerate().map(|(i, b)| json!({"nr": i + 1, "gjelder": b.gjelder, "dokument": b.dokument, "hvorfor": b.hvorfor, "paakrevd": b.paakrevd})).collect::<Vec<_>>(),
        "slik_svarer_du": slik,
    })
}


/// Kontrollerer ett felt med en gang det er skrevet, så en skrivefeil ikke oppdages først
/// når hele svaret er gitt. `Err` er en melding til brukeren med et eksempel.
pub fn kontroller_felt(f: &Felt, verdi: &str) -> Result<(), String> {
    let verdi = verdi.trim();
    if verdi.is_empty() {
        return if f.valgfritt { Ok(()) } else { Err(format!("{} mangler.", f.ledetekst)) };
    }
    match &f.slag {
        Feltslag::Belop if til_ore(verdi).is_none() => Err(format!("«{verdi}» er ikke et beløp. Skriv det i kroner, for eksempel 1250 eller 1 250,50.")),
        Feltslag::Belop if til_ore(verdi).is_some_and(|v| v < 0) => Err(format!("«{verdi}» er negativt. Skriv beløpet uten minus.")),
        Feltslag::Dato if iso_dato(verdi).is_none() => Err(format!("«{verdi}» er ikke en dato. Skriv den som DD.MM.ÅÅÅÅ, for eksempel 15.12.2025.")),
        Feltslag::Valg(a) if !a.iter().any(|(id, _)| id == verdi) => Err(format!("«{verdi}» er ikke et av alternativene.")),
        _ => Ok(()),
    }
}
