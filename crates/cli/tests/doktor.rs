//! `ekorn doktor`: går gjennom oppsettet, sier hva som må rettes, og endrer ingenting.
//! Hjemmemappa, PATH og oppsettet er egne for hver test, og ingenting går på nettet.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const SELSKAP: &str = include_str!("../../../selskap.example.yaml");
const BANK: &str = include_str!("../../../bankeksport.example.csv");
const REGNSKAP: &str = include_str!("../../../tests/fixtures/regnskap/regnskap.2025.md");
/// Fødselsnummeret i eksempelfila. Det skal aldri vises.
const FNR: &str = "01010112345";

struct Mappe {
    _t: tempfile::TempDir,
    rot: PathBuf,
    hjem: PathBuf,
    bin: PathBuf,
}

/// Et selskap med ett år, i en mappe med sin egen hjemmemappe og en PATH med bare git.
fn mappe() -> Mappe {
    let t = tempfile::tempdir().unwrap();
    let base = t.path().canonicalize().unwrap();
    let (rot, hjem, bin) = (base.join("selskap"), base.join("hjem"), base.join("bin"));
    for m in [&rot.join("2025"), &hjem, &bin] {
        fs::create_dir_all(m).unwrap();
    }
    fs::write(rot.join("selskap.yaml"), SELSKAP).unwrap();
    fs::write(rot.join("2025/bankeksport.csv"), BANK).unwrap();
    #[cfg(unix)]
    if let Some(git) = std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).map(|m| m.join("git")).find(|p| p.is_file()) {
        std::os::unix::fs::symlink(git, bin.join("git")).unwrap();
    }
    Mappe { _t: t, rot, hjem, bin }
}

/// Linja om git når mappa ikke er et git-repo. PATH i testene har git bare på Unix,
/// der den lenkes inn; på Windows finner doktoren ingen git.
#[cfg(unix)]
const INGEN_GIT: &str = "✓ Mappa ligger ikke i git";
#[cfg(not(unix))]
const INGEN_GIT: &str = "✓ git er ikke installert";

fn ekorn(m: &Mappe, args: &[&str], miljo: &[(&str, &str)]) -> (i32, String) {
    let mut k = Command::new(env!("CARGO_BIN_EXE_ekorn"));
    k.env("EKORN_PROEVE_TASTATUR", "1");
    k.arg("--mappe").arg(&m.rot).args(args).env("HOME", &m.hjem).env("PATH", &m.bin).env("LANG", "nb_NO.UTF-8");
    for n in ["EKORN_MAPPE", "EKORN_OPPSETT", "EKORN_LAGER", "EKORN_NOKKEL", "EKORN_UTSEENDE", "EKORN_SPRAK", "XDG_DATA_HOME", "LC_ALL", "LC_MESSAGES", "USERPROFILE"] {
        k.env_remove(n);
    }
    for (n, v) in miljo {
        k.env(n, v);
    }
    let ut = k.stdin(std::process::Stdio::null()).output().unwrap();
    (ut.status.code().unwrap(), String::from_utf8_lossy(&ut.stdout).into_owned() + &String::from_utf8_lossy(&ut.stderr))
}

fn doktor(m: &Mappe) -> (i32, String) {
    ekorn(m, &["doktor"], &[])
}

fn git(rot: &Path, args: &[&str]) {
    let ut = Command::new("git").arg("-C").arg(rot).args(args).env("HOME", rot).output().unwrap();
    assert!(ut.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&ut.stderr));
}

/// Alle filene i mappa med innholdet, for å se at doktoren ikke endrer noe.
fn alt_i(rot: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    fn gaa(m: &Path, ut: &mut Vec<(PathBuf, Vec<u8>)>) {
        for e in fs::read_dir(m).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                gaa(&p, ut);
            } else {
                ut.push((p.clone(), fs::read(&p).unwrap()));
            }
        }
    }
    let mut ut = Vec::new();
    gaa(rot, &mut ut);
    ut.sort();
    ut
}

/// Et bilag i lista for 2025, med sjekksummen av `innhold`.
fn legg_ved(rot: &Path, innhold: &str) {
    fs::create_dir_all(rot.join("2025/bilag")).unwrap();
    fs::write(rot.join("2025/bilag/1 laaneavtale.pdf"), innhold).unwrap();
    let sum = ekorn_core::laas::sha256(&rot.join("2025/bilag/1 laaneavtale.pdf")).unwrap();
    fs::write(rot.join("2025/bilag.yaml"), format!("bilag:\n  - id: \"linje-3\"\n    gjelder: \"Lån fra aksjonær\"\n    fil: \"1 laaneavtale.pdf\"\n    sha256: \"{sum}\"\n")).unwrap();
}

#[test]
fn alt_i_orden_gir_kode_0_og_endrer_ingenting() {
    let m = mappe();
    fs::write(m.rot.join("2025/regnskap.md"), REGNSKAP).unwrap();
    legg_ved(&m.rot, "avtalen");
    let (kode, ut) = ekorn(&m, &["laas", "2025", "--ja"], &[]);
    assert_eq!(kode, 0, "{ut}");
    let foer = alt_i(&m.hjem).into_iter().chain(alt_i(&m.rot)).collect::<Vec<_>>();
    let (kode, ut) = doktor(&m);
    assert_eq!(kode, 0, "{ut}");
    for del in ["Programmene", &format!("Ekorn {}", env!("CARGO_PKG_VERSION")), "Mappa", "valgt med --mappe", "✓ selskap.yaml kan leses: Eksempel Holding AS", "Regnskapsår: 2025 (låst).", INGEN_GIT, "✓ De låste årene er uendret siden de ble låst: 2025.", "✓ 2025: bilaget stemmer med sjekksummen.", "Maskinporten er ikke satt opp", "! Ingen lagringssteder er satt opp. Legg til minst tre", "Nøkkelen til de krypterte kopiene finnes ikke", "Ekorn snakker bokmål: følger maskinens språk.", "Ingen problemer,"] {
        assert!(ut.contains(del), "mangler «{del}»:\n{ut}");
    }
    assert!(!ut.contains('✗'), "{ut}");
    assert!(!ut.contains("Wenche"), "{ut}");
    assert!(!ut.contains(FNR), "{ut}");
    // Ingenting er skrevet: ikke i regnskapsmappa, og ikke hjemme (heller ikke lista over mapper).
    assert_eq!(foer, alt_i(&m.hjem).into_iter().chain(alt_i(&m.rot)).collect::<Vec<_>>());
}

#[test]
fn uten_selskap_yaml_sier_den_hva_du_gjoer() {
    let m = mappe();
    fs::rename(m.rot.join("selskap.yaml"), m.rot.join("selskap.example.yaml")).unwrap();
    let (kode, ut) = doktor(&m);
    assert_eq!(kode, 1, "{ut}");
    assert!(ut.contains("✗ Fant ikke selskap.yaml. Kopier selskap.example.yaml til selskap.yaml"), "{ut}");
    assert!(ut.contains("1 problem,"), "{ut}");
    fs::remove_file(m.rot.join("selskap.example.yaml")).unwrap();
    let (kode, ut) = doktor(&m);
    assert_eq!(kode, 1, "{ut}");
    assert!(ut.contains("✗ Fant ikke selskap.yaml i denne mappa. Lag den med ekorn start."), "{ut}");
}

#[test]
fn en_config_yaml_i_git_er_et_problem_og_den_sier_hvordan_den_tas_ut() {
    let m = mappe();
    if !m.bin.join("git").exists() {
        return;
    }
    git(&m.rot, &["init", "-q"]);
    fs::write(m.rot.join(".gitignore"), "selskap.yaml\n*/bilag/*\n").unwrap();
    fs::write(m.rot.join("2025/config.yaml"), format!("aksjonaerer:\n  - fodselsnummer: \"{FNR}\"\n")).unwrap();
    git(&m.rot, &["add", ".gitignore", "2025/config.yaml"]);
    let (kode, ut) = doktor(&m);
    assert_eq!(kode, 1, "{ut}");
    assert!(ut.contains("✗ 2025/config.yaml ligger i git, og den har fødselsnummer."), "{ut}");
    assert!(ut.contains("git rm --cached 2025/config.yaml, legg */config.yaml i .gitignore og commit"), "{ut}");
    assert!(!ut.contains(FNR), "{ut}");
    // Ut av git (men ikke slettet), og fortsatt ikke unntatt: da er det en advarsel.
    git(&m.rot, &["rm", "-q", "--cached", "2025/config.yaml"]);
    let (kode, ut) = doktor(&m);
    assert_eq!(kode, 0, "{ut}");
    assert!(ut.contains("! 2025/config.yaml er ikke unntatt i .gitignore") && ut.contains("Legg */config.yaml i .gitignore."), "{ut}");
    fs::write(m.rot.join(".gitignore"), "selskap.yaml\n*/config.yaml\n*/bilag/*\n").unwrap();
    let (_, ut) = doktor(&m);
    // Malen Ekorn lager nå, har flere linjer: de som mangler, sies.
    assert!(ut.contains("! Mappas .gitignore mangler linjer fra den Ekorn lager nå:") && ut.contains("regnskapsforer-*/") && ut.contains("*.pem"), "{ut}");
    assert!(ut.contains("! aksjonaerregister_*.xml er ikke unntatt i .gitignore"), "{ut}");
    fs::write(m.rot.join(".gitignore"), ekorn_core::kjerne::MAL_GITIGNORE[0].1).unwrap();
    let (_, ut) = doktor(&m);
    assert!(ut.contains("✓ Mappa ligger i git, og selskap.yaml, config.yaml og bilagene er holdt utenfor."), "{ut}");
    assert!(m.rot.join("2025/config.yaml").exists());
}

#[test]
fn en_pakke_til_regnskapsfoereren_eller_en_noekkel_i_git_er_et_problem() {
    let m = mappe();
    if !m.bin.join("git").exists() {
        return;
    }
    git(&m.rot, &["init", "-q"]);
    fs::write(m.rot.join(".gitignore"), "selskap.yaml\n").unwrap();
    fs::create_dir_all(m.rot.join("regnskapsforer-2025")).unwrap();
    fs::write(m.rot.join("regnskapsforer-2025/regnskap.md"), REGNSKAP).unwrap();
    fs::create_dir_all(m.rot.join("2025/innsending")).unwrap();
    fs::write(m.rot.join("2025/innsending/aksjonaerregister_2025_123456789_hovedskjema.xml"), format!("<fnr>{FNR}</fnr>")).unwrap();
    fs::write(m.rot.join("maskinporten_privat.pem"), "nøkkel").unwrap();
    git(&m.rot, &["add", "regnskapsforer-2025", "2025/innsending", "maskinporten_privat.pem"]);
    let (kode, ut) = doktor(&m);
    assert_eq!(kode, 1, "{ut}");
    assert!(ut.contains("✗ regnskapsforer-*/ ligger i git. Pakken til regnskapsføreren"), "{ut}");
    assert!(ut.contains("git rm -r --cached regnskapsforer-2025/regnskap.md"), "{ut}");
    assert!(ut.contains("✗ aksjonaerregister_*.xml ligger i git, og den har fødselsnummer."), "{ut}");
    assert!(ut.contains("✗ *.pem ligger i git, og det er en nøkkel eller en hemmelighet."), "{ut}");
    assert!(!ut.contains(FNR), "{ut}");
}

#[test]
fn en_endret_fil_i_et_laast_aar_er_et_problem() {
    let m = mappe();
    fs::write(m.rot.join("2025/regnskap.md"), REGNSKAP).unwrap();
    let (kode, ut) = ekorn(&m, &["laas", "2025", "--ja"], &[]);
    assert_eq!(kode, 0, "{ut}");
    fs::write(m.rot.join("2025/regnskap.md"), REGNSKAP.replace("67 413", "67 400")).unwrap();
    let (kode, ut) = doktor(&m);
    assert_eq!(kode, 1, "{ut}");
    assert!(ut.contains("✗ 1 endring i et låst år:") && ut.contains("2025/regnskap.md er endret etter låsing"), "{ut}");
    assert!(ut.contains("Rett: Legg filene tilbake slik de var"), "{ut}");
}

#[test]
fn et_bilag_som_ikke_stemmer_med_sjekksummen_er_et_problem() {
    let m = mappe();
    legg_ved(&m.rot, "avtalen");
    fs::write(m.rot.join("2025/bilag/1 laaneavtale.pdf"), "en annen avtale").unwrap();
    let (kode, ut) = doktor(&m);
    assert_eq!(kode, 1, "{ut}");
    assert!(ut.contains("✗ 2025: bilag som ikke stemmer med sjekksummen i 2025/bilag.yaml:"), "{ut}");
    assert!(ut.contains("2025/bilag/1 laaneavtale.pdf er endret etter at det ble lagt ved"), "{ut}");
    assert!(ut.contains("ekorn bilag 2025 --fjern"), "{ut}");
}

#[test]
fn doctor_paa_engelsk() {
    let m = mappe();
    let (kode, ut) = ekorn(&m, &["doctor"], &[("EKORN_SPRAK", "en")]);
    assert_eq!(kode, 0, "{ut}");
    assert!(ut.contains("Ekorn doctor: going through your set-up.") && ut.contains("Ekorn speaks English: chosen with EKORN_SPRAK=en."), "{ut}");
    let (_, ut) = ekorn(&m, &["help"], &[("EKORN_SPRAK", "en")]);
    assert!(ut.contains("Run ekorn doctor") && ut.contains("ekorn doctor "), "{ut}");
}
