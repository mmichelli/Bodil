//! `ekorn doktor`: går gjennom oppsettet og sier hva som må rettes. Leser bare: endrer
//! ingenting, går ikke på nettet, og viser aldri fødselsnummer, nøkler eller passord, bare
//! om de finnes. Kontrollene er de samme som resten av Ekorn bruker: låsene, bilagslista,
//! veiviseren, oppsettet for innsending og lagringsstedene.

use std::path::{Path, PathBuf};
use std::process::Command;

use chrono::NaiveDate;

use crate::lager::{self, Konfig, Oppsett, Tilstand};
use crate::sending::oppsett;
use crate::{kjerne, laas, tr};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Merke {
    Ok,
    Advarsel,
    Problem,
}

impl Merke {
    pub fn tegn(self) -> &'static str {
        match self {
            Merke::Ok => "✓",
            Merke::Advarsel => "!",
            Merke::Problem => "✗",
        }
    }
}

/// Én linje: hva Ekorn fant, og hva som retter det når noe er galt.
#[derive(Debug, Clone)]
pub struct Linje {
    pub merke: Merke,
    pub tekst: String,
    pub rett: Option<String>,
}

impl Linje {
    pub fn ok(tekst: String) -> Linje {
        Linje { merke: Merke::Ok, tekst, rett: None }
    }
    pub fn advarsel(tekst: String, rett: Option<String>) -> Linje {
        Linje { merke: Merke::Advarsel, tekst, rett }
    }
    pub fn problem(tekst: String, rett: Option<String>) -> Linje {
        Linje { merke: Merke::Problem, tekst, rett }
    }
}

/// En del av gjennomgangen, med overskrift.
pub struct Del {
    pub tittel: String,
    pub linjer: Vec<Linje>,
}

/// Programmet `navn` i en av mappene i `PATH`.
pub fn paa_path(navn: &str) -> Option<PathBuf> {
    let fil = format!("{navn}{}", std::env::consts::EXE_SUFFIX);
    std::env::split_paths(&std::env::var_os("PATH")?).map(|m| m.join(&fil)).find(|p| p.is_file())
}

/// Delene som handler om regnskapsmappa og oppsettet. `kilde` sier hvorfor det er denne mappa.
pub fn sjekk(rot: &Path, kilde: &str, i_dag: NaiveDate) -> Vec<Del> {
    vec![
        Del { tittel: tr!("Mappa"), linjer: mappa(rot, kilde) },
        Del { tittel: tr!("Private filer og git"), linjer: git(rot) },
        Del { tittel: tr!("Årene"), linjer: aarene(rot) },
        Del { tittel: tr!("Innsending"), linjer: innsending() },
        Del { tittel: tr!("Lagring og kopier"), linjer: lagring(rot, &Oppsett::fra_miljo(), i_dag) },
    ]
}

/// (problemer, advarsler) og linja som oppsummerer dem.
pub fn oppsummering(deler: &[Del]) -> (usize, usize, String) {
    let tell = |m: Merke| deler.iter().flat_map(|d| &d.linjer).filter(|l| l.merke == m).count();
    let (p, a) = (tell(Merke::Problem), tell(Merke::Advarsel));
    let problemer = match p {
        0 => tr!("ingen problemer"),
        1 => tr!("1 problem"),
        n => tr!("{n} problemer", n),
    };
    let advarsler = match a {
        0 => tr!("ingen advarsler"),
        1 => tr!("1 advarsel"),
        n => tr!("{n} advarsler", n),
    };
    let linje = if p == 0 && a == 0 { tr!("Alt ser bra ut: ingen problemer, ingen advarsler.") } else { tr!("{problemer}, {advarsler}.", problemer, advarsler) };
    // Linja begynner med stor bokstav.
    let mut t = linje.chars();
    let linje = t.next().map(|c| c.to_uppercase().chain(t).collect()).unwrap_or_default();
    (p, a, linje)
}

fn mappa(rot: &Path, kilde: &str) -> Vec<Linje> {
    let mut ut = vec![Linje::ok(tr!("Ekorn leser {mappe} ({kilde}).", mappe = rot.display(), kilde))];
    match kjerne::selskap_klart(rot) {
        Ok(s) => {
            ut.push(Linje::ok(tr!("selskap.yaml kan leses: {navn}, org.nr. {orgnr}.", navn = s.navn, orgnr = s.org_nummer)));
            if let Some(m) = kjerne::eksempeldata(&s) {
                ut.push(Linje::advarsel(m, None));
            }
        }
        Err(e) => ut.push(Linje::problem(e, None)),
    }
    let aarene = laas::aarsmapper(rot);
    if aarene.is_empty() {
        ut.push(Linje::ok(tr!("Ingen regnskapsår ennå.")));
    } else {
        let liste: Vec<String> = aarene.iter().map(|a| if laas::er_laast(rot, *a) { tr!("{aar} (låst)", aar = a) } else { a.to_string() }).collect();
        ut.push(Linje::ok(tr!("Regnskapsår: {aarene}.", aarene = liste.join(", "))));
    }
    ut
}

/// De private filene: (slik den vises, stien git spør om, mønsteret i .gitignore, har den fødselsnummer).
fn private_filer(rot: &Path) -> Vec<(String, String, &'static str, bool)> {
    let mut ut = vec![("selskap.yaml".to_string(), "selskap.yaml".to_string(), "selskap.yaml", true)];
    for a in laas::aarsmapper(rot) {
        ut.push((format!("{a}/config.yaml"), format!("{a}/config.yaml"), "*/config.yaml", true));
        // En fil i mappa: .gitignore unntar filene, så en fil der viser om de holdes utenfor.
        ut.push((format!("{a}/bilag/"), format!("{a}/bilag/bilag.pdf"), "*/bilag/*", false));
    }
    ut
}

fn git(rot: &Path) -> Vec<Linje> {
    if Command::new("git").arg("--version").output().is_err() {
        return vec![Linje::ok(tr!("git er ikke installert, så det er ingen git å holde de private filene utenfor."))];
    }
    if laas::git(rot, &["rev-parse", "--is-inside-work-tree"]).is_none() {
        return vec![Linje::ok(tr!("Mappa ligger ikke i git, så de private filene kan ikke havne der."))];
    }
    let mut ut = Vec::new();
    for (fil, sjekk, monster, fnr) in private_filer(rot) {
        let spor = fil.trim_end_matches('/');
        let sporet = laas::git(rot, &["ls-files", "--", spor]).unwrap_or_default().lines().any(|l| !l.ends_with(".gitkeep"));
        if sporet {
            let tekst = if fnr { tr!("{fil} ligger i git, og den har fødselsnummer.", fil) } else { tr!("{fil} ligger i git. Bilagene skal oppbevares utenfor git.", fil) };
            let r = if fil.ends_with('/') { "-r " } else { "" };
            ut.push(Linje::problem(tekst, Some(tr!("Ta den ut av git uten å slette den: git rm {r}--cached {spor}, legg {monster} i .gitignore og commit. Er den pushet, ligger den fortsatt i historikken der.", r, spor, monster))));
        } else if laas::git(rot, &["check-ignore", "-q", &sjekk]).is_none() {
            ut.push(Linje::advarsel(tr!("{fil} er ikke unntatt i .gitignore, så den kan havne i git ved et uhell.", fil), Some(tr!("Legg {monster} i .gitignore.", monster))));
        }
    }
    if ut.is_empty() {
        ut.push(Linje::ok(tr!("Mappa ligger i git, og selskap.yaml, config.yaml og bilagene er holdt utenfor.")));
    }
    ut
}

fn aarene(rot: &Path) -> Vec<Linje> {
    let mut ut = Vec::new();
    let aarene = laas::aarsmapper(rot);
    let laaste: Vec<String> = aarene.iter().filter(|a| laas::er_laast(rot, **a)).map(i32::to_string).collect();
    let legg_tilbake = tr!("Legg filene tilbake slik de var, fra den sikrede kopien eller git. ekorn kontroller viser detaljene.");
    if !laaste.is_empty() {
        let (funn, merknader) = laas::kontroller(rot, false);
        if funn.is_empty() {
            ut.push(Linje::ok(tr!("De låste årene er uendret siden de ble låst: {aarene}.", aarene = laaste.join(", "))));
        } else {
            let hva = if funn.len() == 1 { tr!("1 endring i et låst år:") } else { tr!("{n} endringer i låste år:", n = funn.len()) };
            ut.push(Linje::problem(format!("{hva}\n- {}", funn.join("\n- ")), Some(legg_tilbake.clone())));
        }
        ut.extend(merknader.into_iter().map(|m| Linje::advarsel(m, None)));
    }
    for a in aarene {
        let laast = laas::er_laast(rot, a);
        match kjerne::bilag_avvik(rot, a) {
            Err(e) => ut.push(Linje::problem(e, None)),
            Ok((_, feil)) if !feil.is_empty() => {
                let rett = if laast { legg_tilbake.clone() } else { tr!("Legg tilbake originalen, eller ta bilaget ut av lista og legg det ved på nytt (ekorn bilag {aar} --fjern <navnet i lista>).", aar = a) };
                ut.push(Linje::problem(format!("{}\n- {}", tr!("{aar}: bilag som ikke stemmer med sjekksummen i {aar}/bilag.yaml:", aar = a), feil.join("\n- ")), Some(rett)));
            }
            Ok((0, _)) => {}
            Ok((1, _)) => ut.push(Linje::ok(tr!("{aar}: bilaget stemmer med sjekksummen.", aar = a))),
            Ok((n, _)) => ut.push(Linje::ok(tr!("{aar}: alle {n} bilag stemmer med sjekksummene.", aar = a, n))),
        }
        if laast {
            continue;
        }
        let Ok(md) = std::fs::read_to_string(rot.join(a.to_string()).join("regnskap.md")) else {
            ut.push(Linje::ok(tr!("{aar}: åpent, ikke ført ennå.", aar = a)));
            continue;
        };
        if !md.contains(kjerne::VEIVISERMERKE) {
            ut.push(Linje::ok(tr!("{aar}: åpent, ført uten veiviseren. ekorn sjekk {aar} kontrollerer tallene.", aar = a)));
        } else if let Some(grunn) = kjerne::veiviser_avvik(rot, a, &md) {
            ut.push(Linje::advarsel(tr!("{aar}: regnskapet stemmer ikke lenger med grunnlaget.", aar = a), Some(grunn)));
        } else {
            ut.push(Linje::ok(tr!("{aar}: åpent, og regnskapet følger av bankfila, svarene og fjoråret.", aar = a)));
        }
    }
    if ut.is_empty() {
        ut.push(Linje::ok(tr!("Ingen år å kontrollere ennå.")));
    }
    ut
}

fn innsending() -> Vec<Linje> {
    vec![match oppsett::les(&oppsett::mappe()) {
        Ok((_, miljo)) => Linje::ok(tr!("Maskinporten er satt opp: nøkkelen og klienten finnes, og innsendingen går til {miljo}.", miljo = miljo.vist())),
        Err(e) => Linje::advarsel(tr!("Maskinporten er ikke satt opp, så Ekorn kan ikke sende inn selv. Skattemeldingen og årsregnskapet kan leveres i Altinn i stedet."), Some(tr!("{e}. Se docs/maskinporten.md.", e))),
    }]
}

fn lagring(rot: &Path, oppsett: &Oppsett, i_dag: NaiveDate) -> Vec<Linje> {
    let mut ut = Vec::new();
    if let Err(e) = oppsett.sjekk(rot) {
        ut.push(Linje::problem(e, None));
    }
    let noe_laast = laas::aarsmapper(rot).iter().any(|a| laas::er_laast(rot, *a));
    match Konfig::les(oppsett) {
        Err(e) => ut.push(Linje::problem(e, None)),
        Ok(k) => {
            let navn: Vec<&str> = k.plasser.iter().map(|p| p.navn.as_str()).collect();
            // Med et låst år og ingen lagringssteder sier advarselen under det samme.
            match navn.len() {
                0 if noe_laast => {}
                0 => ut.push(Linje::ok(tr!("Ingen lagringssteder er satt opp ennå. De trengs når et år er låst (ekorn lager)."))),
                1 => ut.push(Linje::ok(tr!("1 lagringssted er satt opp: {navn}.", navn = navn[0]))),
                n => ut.push(Linje::ok(tr!("{n} lagringssteder er satt opp: {navn}.", n, navn = navn.join(", ")))),
            }
            let o = lager::oversikt(rot, oppsett, i_dag);
            ut.extend(o.advarsler.into_iter().map(|a| Linje::advarsel(a, None)));
            for (a, t) in &o.aar {
                let tekst = lager::tilstandstekst(*a, t);
                match t {
                    Tilstand::Sikret(_) | Tilstand::Utloept => ut.push(Linje::ok(tekst)),
                    Tilstand::ForFaaKopier(_) => ut.push(Linje::advarsel(tekst, None)),
                    Tilstand::Tapt => ut.push(Linje::problem(tekst, None)),
                    // Sagt i advarslene over.
                    Tilstand::IkkeSikret => {}
                }
            }
        }
    }
    let fil = oppsett.nokkel.display();
    if oppsett.nokkel.exists() {
        ut.push(Linje::ok(tr!("Nøkkelen til de krypterte kopiene finnes ({fil}).", fil)));
    } else if noe_laast {
        ut.push(Linje::advarsel(tr!("Nøkkelen til de krypterte kopiene finnes ikke ({fil}).", fil), Some(tr!("Lag den med ekorn ny-nokkel. Har du en fra før, legg den tilbake fra gjenopprettingsarket eller passordbehandleren."))));
    } else {
        ut.push(Linje::ok(tr!("Nøkkelen til de krypterte kopiene er ikke laget ennå. Den trengs når et år er låst (ekorn ny-nokkel).")));
    }
    ut
}
