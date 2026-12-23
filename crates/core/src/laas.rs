//! Låsing av innsendte regnskapsår.
//!
//! Låsen (`<år>/laast.json`) har sjekksummen til hver fil i året. Den oppdager en endring,
//! men den som kan skrive i mappa, kan også skrive en ny lås. Det som viser at låsen er den
//! eieren skrev, er en pushet git-tagg `innsendt/<år>`, og signaturen i `<år>/laast.json.sig`,
//! laget med eierens signeringsnøkkel når året låses. Den offentlige delen av nøkkelen står ved
//! siden av signaturen, så en lås signert med en nøkkel eieren har byttet ut, kan kjennes igjen.
//! Låser fra før signaturen fantes, godtas uten den, med en merknad.

use std::collections::BTreeSet;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;

use chrono::NaiveDate;
use ed25519_dalek::VerifyingKey;
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};

use crate::lager::{hex, Oppsett};
use crate::regnskap::{self, kr, BALANSELINJER};
use crate::signering::{self, HusketLaas};
use crate::{tr, trygt};

pub const LAASFIL: &str = "laast.json";
pub const LAASSIGNATUR: &str = "laast.json.sig";
/// Foran den offentlige signeringsnøkkelen, på linja etter signaturen.
const OFFENTLIG: &str = "offentlig: ";
const UTELATT: [&str; 4] = [LAASFIL, LAASSIGNATUR, ".gitkeep", ".DS_Store"];
/// Mapper Ekorn ikke tar med i låsen. Finnes en i et år, stopper låsingen, og kontrollen sier
/// fra: der kunne noe ligge uten å bli sjekket eller kopiert.
const UTELATTE_MAPPER: [&str; 1] = ["__pycache__"];
const ANBEFALT: [&str; 4] = ["protokoll.md", "spesifikasjoner.md", "saf-t.xml", "bankeksport.csv"];

pub fn sha256(sti: &Path) -> Result<String, String> {
    let mut f = fs::File::open(sti).map_err(|e| tr!("Kunne ikke lese {fil}: {e}", fil = sti.display(), e))?;
    let mut h = Sha256::new();
    let mut buf = [0u8; 1 << 16];
    loop {
        let n = f.read(&mut buf).map_err(|e| tr!("Kunne ikke lese {fil}: {e}", fil = sti.display(), e))?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// Alle filer i årets mappe, som stier relativt til mappa med `/` som skille. En lenke er
/// ikke en fil i året, og verken låses eller kopieres: finnes det en, er svaret en feil.
pub fn filer_i_aar(mappe: &Path) -> Result<Vec<String>, String> {
    fn gaa(m: &Path, over: &str, ut: &mut Vec<String>) -> Result<(), String> {
        let uleselig = |e: std::io::Error| tr!("Kunne ikke lese {fil}: {e}", fil = m.display(), e);
        for e in fs::read_dir(m).map_err(uleselig)? {
            let e = e.map_err(uleselig)?;
            let navn = e.file_name().to_string_lossy().into_owned();
            let (slag, rel) = (e.file_type().map_err(uleselig)?, format!("{over}{navn}"));
            if slag.is_symlink() {
                return Err(trygt::melding(&e.path().display().to_string()));
            } else if slag.is_dir() {
                if !UTELATTE_MAPPER.contains(&navn.as_str()) {
                    gaa(&e.path(), &format!("{rel}/"), ut)?;
                }
            } else if !UTELATT.contains(&navn.as_str()) {
                ut.push(rel);
            }
        }
        Ok(())
    }
    let mut ut = Vec::new();
    gaa(mappe, "", &mut ut)?;
    ut.sort();
    Ok(ut)
}

/// Kjører git i mappa. `None` når git ikke finnes eller svarer med en feil.
///
/// `.git/config` følger med en mappe man får fra andre, og kan be git starte programmer. Alt
/// Ekorn kjører er oppslag i det som ligger der, så det som kunne startet noe er slått av:
/// overvåkeren av filene (`core.fsmonitor`), krokene, sideviseren, git i undermoduler, og
/// henting av objekter som mangler (`uploadpack`, `ssh` og andre hjelpere). Bruk bare
/// kommandoer som ikke kjører filtre, `textconv` eller `gpg` (`cat-file`, ikke `show`).
pub(crate) fn git(rot: &Path, arg: &[&str]) -> Option<String> {
    let ut = Command::new(trygt::program("git")?)
        .args(["--no-pager", "-c", "core.fsmonitor=false", "-c", "core.hooksPath=/dev/null", "-c", "submodule.recurse=false"])
        .env("GIT_NO_LAZY_FETCH", "1")
        // Eldre git kjenner ikke variabelen over. Uten en tillatt protokoll hentes heller ingenting.
        .env("GIT_ALLOW_PROTOCOL", "")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .arg("-C")
        .arg(rot)
        .args(arg)
        .output()
        .ok()?;
    ut.status.success().then(|| String::from_utf8_lossy(&ut.stdout).into_owned())
}

/// Mappene i året Ekorn ikke tar med i låsen, som stier relativt til årets mappe.
fn utelatte_mapper(mappe: &Path) -> Vec<String> {
    fn gaa(m: &Path, rot: &Path, ut: &mut Vec<String>) {
        for e in fs::read_dir(m).into_iter().flatten().flatten() {
            let sti = e.path();
            if sti.is_dir() {
                if UTELATTE_MAPPER.contains(&e.file_name().to_string_lossy().as_ref()) {
                    ut.push(sti.strip_prefix(rot).unwrap().to_string_lossy().replace('\\', "/"));
                } else {
                    gaa(&sti, rot, ut);
                }
            }
        }
    }
    let mut ut = Vec::new();
    gaa(mappe, mappe, &mut ut);
    ut.sort();
    ut
}

fn laasmelding(data: &[u8]) -> Vec<u8> {
    let mut m = b"ekorn-laas 1\n".to_vec();
    m.extend_from_slice(data);
    m
}

/// Signerer låsen med eierens signeringsnøkkel (`<år>/laast.json.sig`). Kalles rett etter at
/// året er låst. En signatur skrives aldri på nytt, og en eldre lås får ingen.
pub fn signer(rot: &Path, aar: i32, oppsett: &Oppsett) -> Result<(), String> {
    use ed25519_dalek::Signer;
    let mappe = rot.join(aar.to_string());
    let data = fs::read(mappe.join(LAASFIL)).map_err(|e| tr!("Kunne ikke lese {fil}: {e}", fil = format!("{aar}/{LAASFIL}"), e))?;
    let nokkel = signering::nokkel_eller_ny(rot, oppsett)?;
    let sig = format!("{}\n{OFFENTLIG}{}\n", hex(&nokkel.sign(&laasmelding(&data)).to_bytes()), hex(nokkel.verifying_key().as_bytes()));
    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(mappe.join(LAASSIGNATUR))
        .and_then(|mut f| std::io::Write::write_all(&mut f, sig.as_bytes()))
        .map_err(|e| tr!("Kunne ikke skrive {fil}: {e}", fil = format!("{aar}/{LAASSIGNATUR}"), e))?;
    husk_signerte(rot, oppsett);
    Ok(())
}

/// Signaturen i `<år>/laast.json.sig`, og den offentlige nøkkelen ved siden av den (fra 1.6.1).
fn les_signatur(mappe: &Path) -> Option<(String, Option<VerifyingKey>)> {
    let t = fs::read_to_string(mappe.join(LAASSIGNATUR)).ok()?;
    let offentlig = t.lines().find_map(|l| l.strip_prefix(OFFENTLIG)).and_then(signering::les_offentlig);
    Some((t.lines().next().unwrap_or_default().to_string(), offentlig))
}

/// Er låsen signert med eierens nøkkel? `None`: den er ikke signert. `Some(None)`: den er
/// signert, men signeringsnøkkelen finnes ikke her, så det kan ikke sjekkes.
pub fn signert(rot: &Path, aar: i32, oppsett: &Oppsett) -> Option<Option<bool>> {
    let mappe = rot.join(aar.to_string());
    let (sig, _) = les_signatur(&mappe)?;
    let Ok(Some(nokkel)) = signering::nokkel(oppsett) else { return Some(None) };
    let data = fs::read(mappe.join(LAASFIL)).unwrap_or_default();
    Some(Some(signering::stemmer(&nokkel.verifying_key(), &laasmelding(&data), &sig)))
}

/// Husker på denne maskinen hvilke låser som er signert med eierens nøkkel, så en signatur som
/// blir borte senere, oppdages. Kan det ikke skrives, står kontrollen som før.
pub fn husk_signerte(rot: &Path, oppsett: &Oppsett) {
    for aar in laaste(rot) {
        if signert(rot, aar, oppsett) == Some(Some(true)) {
            if let Ok(sha256) = sha256(&rot.join(aar.to_string()).join(LAASFIL)) {
                let _ = signering::husk_laas(rot, oppsett, aar, &HusketLaas { sha256, signert: true });
            }
        }
    }
}

/// Hva signaturen på låsen sier: `Err` er et funn, `Ok(Some(…))` en merknad.
fn sjekk_signatur(rot: &Path, aar: i32, oppsett: &Oppsett) -> Result<Option<String>, String> {
    let mappe = rot.join(aar.to_string());
    let fil = format!("{aar}/{LAASFIL}");
    let kontroll = signert(rot, aar, oppsett);
    if kontroll == Some(Some(true)) {
        return Ok(None);
    }
    let annen_noekkel = || Ok(Some(tr!("{fil} er signert med en annen nøkkel enn signeringsnøkkelen din på denne maskinen. Det er riktig hvis du har byttet nøkkel, eller hvis en annen låste året. Ellers kan låsen være skrevet av noen andre.", fil)));
    let endret = || Err(tr!("{fil} er ikke signert med din nøkkel: låsen er endret eller skrevet av noen andre. Legg låsen og signaturen tilbake fra en kopi. Vet du at låsen er riktig, kan du godta den slik den står, i en terminal: ekorn lager signering godkjenn.", fil));
    // Det denne maskinen har sett før, går foran det som står i mappa nå.
    if let Some(h) = signering::laas(rot, oppsett, aar) {
        return match kontroll {
            _ if sha256(&mappe.join(LAASFIL)).ok().as_ref() != Some(&h.sha256) => endret(),
            Some(_) => annen_noekkel(),
            None if h.signert => Err(tr!("{fil} var signert, men signaturen {aar}/{sig} er borte. Legg den tilbake fra en kopi. Vet du at låsen er riktig, kan du godta den slik den står, i en terminal: ekorn lager signering godkjenn.", fil, aar, sig = LAASSIGNATUR)),
            None => Ok(Some(tr!("{fil} er ikke signert. Du har godtatt låsen slik den står.", fil))),
        };
    }
    let Some((sig, offentlig)) = les_signatur(&mappe) else {
        return Ok(Some(tr!("{fil} er ikke signert. Det er vanlig for et år låst før Ekorn 1.6.0. Er året låst senere, er signaturen slettet.", fil)));
    };
    if let Some(o) = offentlig {
        return if signering::stemmer(&o, &laasmelding(&fs::read(mappe.join(LAASFIL)).unwrap_or_default()), &sig) { annen_noekkel() } else { endret() };
    }
    match kontroll {
        // Signaturene fra 1.6.0 sier ikke hvilken nøkkel de er laget med. En nøkkel laget etter
        // at året ble låst, kan det ikke være.
        Some(Some(_)) if laast_dato(rot, aar).zip(signering::laget(oppsett)).is_some_and(|(laast, laget)| laget > laast) => annen_noekkel(),
        Some(Some(_)) => endret(),
        _ => Ok(None),
    }
}

fn laast_dato(rot: &Path, aar: i32) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(les_laas(rot, aar).ok()?["laast"].as_str()?, "%Y-%m-%d").ok()
}

/// Årene der signaturen på låsen er et funn, med grunnen.
pub fn usikre_laaser(rot: &Path, oppsett: &Oppsett) -> Vec<(i32, String)> {
    laaste(rot).into_iter().filter_map(|a| sjekk_signatur(rot, a, oppsett).err().map(|f| (a, f))).collect()
}

/// Eieren godtar låsene i `usikre_laaser` slik de står, etter å ha sett dem. Låsen og
/// signaturen endres ikke: det er bare denne maskinen som husker det.
pub fn godta_laaser(rot: &Path, oppsett: &Oppsett) -> Result<(), String> {
    for (aar, _) in usikre_laaser(rot, oppsett) {
        signering::husk_laas(rot, oppsett, aar, &HusketLaas { sha256: sha256(&rot.join(aar.to_string()).join(LAASFIL))?, signert: false })?;
    }
    Ok(())
}

fn laaste(rot: &Path) -> Vec<i32> {
    aarsmapper(rot).into_iter().filter(|a| er_laast(rot, *a)).collect()
}

pub fn er_laast(rot: &Path, aar: i32) -> bool {
    rot.join(aar.to_string()).join(LAASFIL).exists()
}

pub fn aarsmapper(rot: &Path) -> Vec<i32> {
    let mut ut: Vec<i32> = fs::read_dir(rot)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().is_dir())
        .filter_map(|e| e.file_name().to_str().filter(|n| n.len() == 4).and_then(|n| n.parse().ok()))
        .filter(|a| (1900..3000).contains(a))
        .collect();
    ut.sort();
    ut
}

fn les_laas(rot: &Path, aar: i32) -> Result<Value, String> {
    let sti = rot.join(aar.to_string()).join(LAASFIL);
    let tekst = fs::read_to_string(&sti).map_err(|e| e.to_string())?;
    serde_json::from_str(&tekst).map_err(|e| e.to_string())
}

/// Skriver `<år>/laast.json`. Returnerer merknader til brukeren.
pub fn laas(rot: &Path, aar: i32, i_dag: &str) -> Result<Vec<String>, String> {
    let mappe = rot.join(aar.to_string());
    let laasfil = mappe.join(LAASFIL);
    if laasfil.exists() {
        return Err(tr!("{aar} er allerede låst. En lås skrives ikke på nytt. Er noe feil: det som er levert, rettes hos dem som fikk det, og regnskapet i det åpne året. Ekorn kan ikke føre en slik rettelse ennå: spør en regnskapsfører.", aar));
    }
    if !mappe.join("regnskap.md").exists() {
        return Err(tr!("Fant ikke {aar}/regnskap.md. Året er ikke ført ferdig, og er ikke låst.", aar));
    }
    if let Some(grunn) = trygt::lenkefeil(rot, aar).or_else(|| crate::kjerne::ubekreftet_feil(rot, aar)) {
        return Err(grunn);
    }
    if mappe.join("innsending").join(crate::sending::tilstand::SENDELAAS).exists() {
        return Err(tr!("En innsending for {aar} pågår, så året er ikke låst. Vent til den er ferdig, og lås så.", aar));
    }
    let forrige_mappe = rot.join((aar - 1).to_string());
    let mut forrige = Value::Null;
    if forrige_mappe.join("regnskap.md").exists() {
        if !forrige_mappe.join(LAASFIL).exists() {
            return Err(tr!("{fjor} er ikke låst. År låses i rekkefølge: lås {fjor} først. {aar} er ikke låst.", fjor = aar - 1, aar));
        }
        forrige = json!({"aar": aar - 1, "sha256": sha256(&forrige_mappe.join(LAASFIL))?});
    }
    let (funn, _) = kontroller(rot, false);
    if !funn.is_empty() {
        return Err(tr!("Et tidligere låst år er endret, så {aar} er ikke låst. Rydd opp i dette først:\n  - {funn}", aar, funn = funn.join("\n  - ")));
    }
    let utelatt = utelatte_mapper(&mappe);
    if !utelatt.is_empty() {
        return Err(tr!("{aar} har mapper Ekorn ikke tar med i låsen: {mapper}. Slett dem eller flytt dem ut av {aar}, og lås så. {aar} er ikke låst.", aar, mapper = utelatt.join(", ")));
    }
    let mut merknader: Vec<String> = ANBEFALT
        .iter()
        .filter(|n| !mappe.join(n).exists())
        .map(|n| tr!("{aar}/{n} finnes ikke og blir ikke med i låsen.", aar, n))
        .collect();
    let mut filer = Map::new();
    let mut utenfor = Vec::new();
    for navn in filer_i_aar(&mappe)? {
        let i_git = git(rot, &["ls-files", "--error-unmatch", &format!("{aar}/{navn}")]).is_some();
        if !i_git {
            utenfor.push(navn.clone());
        }
        filer.insert(navn.clone(), json!({"sha256": sha256(&mappe.join(&navn))?, "i_git": i_git}));
    }
    if !utenfor.is_empty() {
        // Navnene står i låsen («i_git»). Her er det nok å vite at noe bare finnes ett sted.
        let filer = if utenfor.len() == 1 { tr!("1 fil") } else { tr!("{n} filer", n = utenfor.len()) };
        merknader.push(tr!("Regnskapet skal oppbevares i fem år, og {filer} ligger ikke i git. Ta en kopi et annet sted enn på denne maskinen (ekorn sikre {aar} --til <mappe>).", filer, aar));
    }
    let mut balanse = Map::new();
    for (k, v) in regnskap::utgaaende_balanse(&mappe.join("regnskap.md"))? {
        balanse.insert(k.to_string(), json!(v));
    }
    let mut data = Map::new();
    data.insert("aar".into(), json!(aar));
    data.insert("laast".into(), json!(i_dag));
    data.insert("forrige".into(), forrige);
    data.insert("utgaaende_balanse".into(), Value::Object(balanse));
    data.insert("filer".into(), Value::Object(filer));
    let tekst = serde_json::to_string_pretty(&Value::Object(data)).map_err(|e| e.to_string())? + "\n";
    crate::privat::skriv_ny(&laasfil, tekst.as_bytes(), false).map_err(|e| tr!("Kunne ikke skrive {fil}: {e}. {aar} er ikke låst.", fil = format!("{aar}/{LAASFIL}"), e, aar))?;
    Ok(merknader)
}

/// Avtrykket av filene i året slik de er nå. Vises et spørsmål om å låse, følger avtrykket
/// med bekreftelsen, så det som låses er det eieren ble spurt om.
pub fn avtrykk(rot: &Path, aar: i32) -> Result<String, String> {
    let mappe = rot.join(aar.to_string());
    let mut liste = String::new();
    for navn in filer_i_aar(&mappe)? {
        liste += &format!("{}  {navn}\n", sha256(&mappe.join(&navn))?);
    }
    Ok(crate::sending::tilstand::sha256_av(liste.as_bytes()))
}

/// Som [`laas`], når eieren har svart ja på et spørsmål med dette avtrykket. Er noe i året
/// endret siden da, låses ingenting.
pub fn laas_bekreftet(rot: &Path, aar: i32, i_dag: &str, sett: &str) -> Result<Vec<String>, String> {
    if avtrykk(rot, aar)? != sett {
        return Err(tr!("Filene for {aar} er endret etter at du ble spurt om å låse. {aar} er ikke låst. Se over året, og prøv på nytt.", aar));
    }
    laas(rot, aar, i_dag)
}

/// Regner ut alle låser på nytt. Returnerer (funn, merknader). Endrer ingenting.
pub fn kontroller(rot: &Path, streng: bool) -> (Vec<String>, Vec<String>) {
    kontroller_med(rot, streng, Oppsett::fra_miljo().ok().as_ref())
}

/// Som `kontroller`, med oppsettet signaturene sjekkes mot.
pub fn kontroller_med(rot: &Path, streng: bool, oppsett: Option<&Oppsett>) -> (Vec<String>, Vec<String>) {
    let (mut funn, mut merknader) = (Vec::new(), Vec::new());
    let i_git = git(rot, &["rev-parse", "--git-dir"]).is_some();
    // Et år som er sendt inn, men ikke har lås: låsen er slettet.
    for aar in aarsmapper(rot).into_iter().filter(|a| !er_laast(rot, *a)) {
        // Et repo kan ha flere selskaper: taggen gjelder denne mappa bare når den har låsen herfra.
        let tagg = format!("innsendt/{aar}");
        if i_git && git(rot, &["cat-file", "-e", &format!("refs/tags/{tagg}:./{aar}/{LAASFIL}")]).is_some() {
            funn.push(tr!("{aar} har git-taggen {tagg}, men låsen {aar}/{fil} mangler. Den er slettet etter innsending.", aar, tagg, fil = LAASFIL));
        }
    }
    for aar in laaste(rot) {
        let mappe = rot.join(aar.to_string());
        // Bak en lenke ligger ikke fila som ble låst, uansett hva den inneholder.
        let lenker = trygt::lenker_i_aar(rot, aar);
        if !lenker.is_empty() {
            funn.extend(lenker.iter().map(|l| trygt::melding(l)));
            continue;
        }
        let data = match les_laas(rot, aar) {
            Ok(d) => d,
            Err(e) => {
                funn.push(tr!("{aar}: låsen kan ikke leses ({e}).", aar, e));
                continue;
            }
        };
        let laast = data["laast"].as_str().unwrap_or("?");
        let tom = Map::new();
        let filer = data["filer"].as_object().unwrap_or(&tom);
        // Utenfor git er mappa den eneste kopien: da er en fil som mangler slettet, ikke
        // «ikke med i denne klonen».
        let streng = streng || git(rot, &["rev-parse", "--is-inside-work-tree"]).is_none();
        let naa: BTreeSet<String> = match filer_i_aar(&mappe) {
            Ok(f) => f.into_iter().collect(),
            Err(e) => {
                funn.push(e);
                continue;
            }
        };
        let mut navn: Vec<&String> = filer.keys().collect();
        navn.sort();
        for n in navn {
            let d = &filer[n];
            if !naa.contains(n) {
                if d["i_git"].as_bool().unwrap_or(false) || streng {
                    funn.push(tr!("{aar}/{n} er slettet etter låsing.", aar, n));
                } else {
                    merknader.push(tr!("{aar}/{n} ligger ikke i git og finnes ikke her. Den kan ikke kontrolleres på denne maskinen.", aar, n));
                }
            } else if sha256(&mappe.join(n)).ok().as_deref() != d["sha256"].as_str() {
                funn.push(tr!("{aar}/{n} er endret etter låsing {laast}.", aar, n, laast));
            }
        }
        for n in naa.iter().filter(|n| !filer.contains_key(*n)) {
            funn.push(tr!("{aar}/{n} er lagt til etter låsing.", aar, n));
        }
        for m in utelatte_mapper(&mappe) {
            funn.push(tr!("{aar}/{m} er en mappe låsen ikke dekker. Filene der er ikke sjekket: slett mappa, eller flytt den ut av {aar}.", aar, m));
        }
        match oppsett.map_or(Ok(None), |o| sjekk_signatur(rot, aar, o)) {
            Err(f) => funn.push(f),
            Ok(m) => merknader.extend(m),
        }

        // Kjeden: forrige års lås skal være den dette året ble låst oppå.
        if let Some(f) = data["forrige"].as_object() {
            let fa = f["aar"].as_i64().unwrap_or(0);
            let sti = rot.join(fa.to_string()).join(LAASFIL);
            if !sti.exists() {
                funn.push(tr!("{aar}: låsen for {fa} mangler.", aar, fa));
            } else if sha256(&sti).ok().as_deref() != f["sha256"].as_str() {
                funn.push(tr!("{fa}/{fil} er endret etter at {aar} ble låst.", fa, fil = LAASFIL, aar));
            }
        }

        // Taggen: låsen skal være den som ble tagget ved innsending.
        let tagg = format!("innsendt/{aar}");
        match git(rot, &["cat-file", "blob", &format!("refs/tags/{tagg}:./{aar}/{LAASFIL}")]) {
            // Bare for den som har mappa i git. Uten git er den sikrede kopien vernet mot endringer.
            None if i_git && git(rot, &["rev-parse", "-q", "--verify", &format!("refs/tags/{tagg}")]).is_some() => merknader.push(tr!("{aar} er låst, men git-taggen {tagg} har ikke låsen fra denne mappa: den gjelder noe annet i det samme repoet, eller ble laget før året var låst. Låsen er bare lokal.", aar, tagg)),
            None if i_git => merknader.push(tr!("{aar} er låst, men git-taggen {tagg} finnes ikke. Lag den med: git tag {tagg} && git push --tags. Uten en pushet tagg er låsen bare lokal.", aar, tagg)),
            None => {}
            Some(t) if Some(t.as_str()) != fs::read_to_string(mappe.join(LAASFIL)).ok().as_deref() => {
                funn.push(tr!("{aar}/{fil} er ikke lik den som ble tagget {tagg}.", aar, fil = LAASFIL, tagg));
            }
            _ => {}
        }

        // Overgangen: neste års inngående balanse skal være dette årets utgående.
        let neste = rot.join((aar + 1).to_string()).join("regnskap.md");
        if neste.exists() {
            match regnskap::inngaaende_balanse(&neste) {
                Err(e) => funn.push(tr!("{neste}/regnskap.md kan ikke leses: {e}", neste = aar + 1, e)),
                Ok(None) => merknader.push(tr!("{neste}/regnskap.md har ingen fjorårstall å sammenligne med utgående balanse {aar}.", neste = aar + 1, aar)),
                Ok(Some(inn)) => {
                    let inngaaende = |post: &str| inn.iter().find(|(k, _)| *k == post).map(|(_, v)| *v).unwrap_or(0);
                    // En lås fra før linjen for tilknyttet selskap fantes, har slike eierposter
                    // under andre aksjer. Året etter kan ha flyttet dem (rskl. § 6-6 første ledd).
                    let gammel_laas = data["utgaaende_balanse"]["investeringer_i_tilknyttet_selskap"].is_null();
                    for (post, etikett) in BALANSELINJER {
                        let Some(ut) = data["utgaaende_balanse"][post].as_i64() else { continue };
                        let i = if gammel_laas && post == "andre_aksjer" { inngaaende(post) + inngaaende("investeringer_i_tilknyttet_selskap") } else { inngaaende(post) };
                        if i != ut {
                            funn.push(tr!("{neste}: inngående «{etikett}» er {inn}, men {aar} ble låst med {ut}.", neste = aar + 1, etikett, inn = kr(i), aar, ut = kr(ut)));
                        }
                    }
                }
            }
        }
    }
    (funn, merknader)
}

/// Stien til en fil i årets mappe, fra navnet slik det står i låsen.
pub fn sti_i_aar(mappe: &Path, navn: &str) -> PathBuf {
    navn.split('/').fold(mappe.to_path_buf(), |p, d| p.join(d))
}
