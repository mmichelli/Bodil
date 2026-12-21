//! Låsing av innsendte regnskapsår.

use std::collections::BTreeSet;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};

use crate::regnskap::{self, kr, BALANSELINJER};
use crate::tr;

pub const LAASFIL: &str = "laast.json";
const UTELATT: [&str; 3] = [LAASFIL, ".gitkeep", ".DS_Store"];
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

/// Alle filer i årets mappe, som stier relativt til mappa med `/` som skille.
pub fn filer_i_aar(mappe: &Path) -> Vec<String> {
    fn gaa(m: &Path, rot: &Path, ut: &mut Vec<String>) {
        let Ok(les) = fs::read_dir(m) else { return };
        for e in les.flatten() {
            let sti = e.path();
            let navn = e.file_name().to_string_lossy().into_owned();
            if sti.is_dir() {
                if navn != "__pycache__" {
                    gaa(&sti, rot, ut);
                }
            } else if !UTELATT.contains(&navn.as_str()) {
                let rel: Vec<String> = sti.strip_prefix(rot).unwrap().components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
                ut.push(rel.join("/"));
            }
        }
    }
    let mut ut = Vec::new();
    gaa(mappe, mappe, &mut ut);
    ut.sort();
    ut
}

/// Kjører git i mappa. `None` når git ikke finnes eller svarer med en feil.
pub(crate) fn git(rot: &Path, arg: &[&str]) -> Option<String> {
    let ut = Command::new("git").arg("-C").arg(rot).args(arg).output().ok()?;
    ut.status.success().then(|| String::from_utf8_lossy(&ut.stdout).into_owned())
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
        return Err(tr!("{aar} er allerede låst. En lås skrives ikke på nytt: rett feil med et bilag i det åpne året.", aar));
    }
    if !mappe.join("regnskap.md").exists() {
        return Err(tr!("Fant ikke {aar}/regnskap.md. Året er ikke ført ferdig, og er ikke låst.", aar));
    }
    if let Some(grunn) = crate::kjerne::ubekreftet_feil(rot, aar) {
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
    let mut merknader: Vec<String> = ANBEFALT
        .iter()
        .filter(|n| !mappe.join(n).exists())
        .map(|n| tr!("{aar}/{n} finnes ikke og blir ikke med i låsen.", aar, n))
        .collect();
    let mut filer = Map::new();
    let mut utenfor = Vec::new();
    for navn in filer_i_aar(&mappe) {
        let i_git = git(rot, &["ls-files", "--error-unmatch", &format!("{aar}/{navn}")]).is_some();
        if !i_git {
            utenfor.push(navn.clone());
        }
        filer.insert(navn.clone(), json!({"sha256": sha256(&mappe.join(&navn))?, "i_git": i_git}));
    }
    if !utenfor.is_empty() {
        merknader.push(tr!("Ligger ikke i git og må sikres et annet sted, fordi regnskapet skal oppbevares i fem år (ekorn sikre {aar} --til <mappe>): {filer}", aar, filer = utenfor.join(", ")));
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
    fs::write(&laasfil, tekst).map_err(|e| tr!("Kunne ikke skrive {fil}: {e}. {aar} er ikke låst.", fil = format!("{aar}/{LAASFIL}"), e, aar))?;
    Ok(merknader)
}

/// Regner ut alle låser på nytt. Returnerer (funn, merknader).
pub fn kontroller(rot: &Path, streng: bool) -> (Vec<String>, Vec<String>) {
    let (mut funn, mut merknader) = (Vec::new(), Vec::new());
    for aar in aarsmapper(rot).into_iter().filter(|a| er_laast(rot, *a)) {
        let mappe = rot.join(aar.to_string());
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
        let naa: BTreeSet<String> = filer_i_aar(&mappe).into_iter().collect();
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
        match git(rot, &["show", &format!("{tagg}:{aar}/{LAASFIL}")]) {
            // Bare for den som har mappa i git. Uten git er den sikrede kopien vernet mot endringer.
            None if git(rot, &["rev-parse", "--git-dir"]).is_some() => merknader.push(tr!("{aar} er låst, men git-taggen {tagg} finnes ikke. Lag den med: git tag {tagg} && git push --tags. Uten en pushet tagg er låsen bare lokal.", aar, tagg)),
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
