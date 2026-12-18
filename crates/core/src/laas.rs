//! Låsing av innsendte regnskapsår. Samme filformat som `scripts/laas.py`, slik
//! at en lås skrevet her kontrolleres av skriptet (og CI), og omvendt.

use std::collections::BTreeSet;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};

use crate::regnskap::{self, kr, BALANSELINJER};

pub const LAASFIL: &str = "laast.json";
const UTELATT: [&str; 3] = [LAASFIL, ".gitkeep", ".DS_Store"];
const ANBEFALT: [&str; 4] = ["protokoll.md", "spesifikasjoner.md", "saf-t.xml", "bankeksport.csv"];

pub fn sha256(sti: &Path) -> Result<String, String> {
    let mut f = fs::File::open(sti).map_err(|e| format!("{}: {e}", sti.display()))?;
    let mut h = Sha256::new();
    let mut buf = [0u8; 1 << 16];
    loop {
        let n = f.read(&mut buf).map_err(|e| format!("{}: {e}", sti.display()))?;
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

fn git(rot: &Path, arg: &[&str]) -> Option<String> {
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
        return Err(format!("{aar} er allerede låst. En lås skrives ikke på nytt: rett feil med et bilag i det åpne året."));
    }
    if !mappe.join("regnskap.md").exists() {
        return Err(format!("Fant ikke {aar}/regnskap.md. Året er ikke ført ferdig."));
    }
    let forrige_mappe = rot.join((aar - 1).to_string());
    let mut forrige = Value::Null;
    if forrige_mappe.join("regnskap.md").exists() {
        if !forrige_mappe.join(LAASFIL).exists() {
            return Err(format!("{} er ikke låst. År låses i rekkefølge.", aar - 1));
        }
        forrige = json!({"aar": aar - 1, "sha256": sha256(&forrige_mappe.join(LAASFIL))?});
    }
    let (funn, _) = kontroller(rot, false);
    if !funn.is_empty() {
        return Err(format!("Et tidligere låst år er endret. Rydd opp i det først:\n  - {}", funn.join("\n  - ")));
    }
    let mut merknader: Vec<String> = ANBEFALT
        .iter()
        .filter(|n| !mappe.join(n).exists())
        .map(|n| format!("{aar}/{n} finnes ikke og blir ikke med i låsen."))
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
        merknader.push(format!(
            "Ligger ikke i git og må sikres et annet sted (oppbevaringsplikt i fem år): {}",
            utenfor.join(", ")
        ));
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
    fs::write(&laasfil, tekst).map_err(|e| e.to_string())?;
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
                funn.push(format!("{aar}: låsen kan ikke leses ({e})."));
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
                    funn.push(format!("{aar}/{n} er slettet etter låsing."));
                } else {
                    merknader.push(format!("{aar}/{n} ligger ikke i git og finnes ikke her. Den kan ikke kontrolleres på denne maskinen."));
                }
            } else if sha256(&mappe.join(n)).ok().as_deref() != d["sha256"].as_str() {
                funn.push(format!("{aar}/{n} er endret etter låsing {laast}."));
            }
        }
        for n in naa.iter().filter(|n| !filer.contains_key(*n)) {
            funn.push(format!("{aar}/{n} er lagt til etter låsing."));
        }

        // Kjeden: forrige års lås skal være den dette året ble låst oppå.
        if let Some(f) = data["forrige"].as_object() {
            let fa = f["aar"].as_i64().unwrap_or(0);
            let sti = rot.join(fa.to_string()).join(LAASFIL);
            if !sti.exists() {
                funn.push(format!("{aar}: låsen for {fa} mangler."));
            } else if sha256(&sti).ok().as_deref() != f["sha256"].as_str() {
                funn.push(format!("{fa}/{LAASFIL} er endret etter at {aar} ble låst."));
            }
        }

        // Taggen: låsen skal være den som ble tagget ved innsending.
        let tagg = format!("innsendt/{aar}");
        match git(rot, &["show", &format!("{tagg}:{aar}/{LAASFIL}")]) {
            // Bare for den som har mappa i git. Uten git er den sikrede kopien vernet mot endringer.
            None if git(rot, &["rev-parse", "--git-dir"]).is_some() => merknader.push(format!("{aar} er låst, men git-taggen {tagg} finnes ikke. Lag den med: git tag {tagg} && git push --tags. Uten en pushet tagg er låsen bare lokal.")),
            None => {}
            Some(t) if Some(t.as_str()) != fs::read_to_string(mappe.join(LAASFIL)).ok().as_deref() => {
                funn.push(format!("{aar}/{LAASFIL} er ikke lik den som ble tagget {tagg}."));
            }
            _ => {}
        }

        // Overgangen: neste års inngående balanse skal være dette årets utgående.
        let neste = rot.join((aar + 1).to_string()).join("regnskap.md");
        if neste.exists() {
            match regnskap::inngaaende_balanse(&neste) {
                Err(e) => funn.push(format!("{}/regnskap.md kan ikke leses: {e}", aar + 1)),
                Ok(None) => merknader.push(format!("{}/regnskap.md har ingen fjorårstall å sammenligne med utgående balanse {aar}.", aar + 1)),
                Ok(Some(inn)) => {
                    for (post, etikett) in BALANSELINJER {
                        let Some(ut) = data["utgaaende_balanse"][post].as_i64() else { continue };
                        let i = inn.iter().find(|(k, _)| *k == post).map(|(_, v)| *v).unwrap_or(0);
                        if i != ut {
                            funn.push(format!("{}: inngående «{etikett}» er {}, men {aar} ble låst med {}.", aar + 1, kr(i), kr(ut)));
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
