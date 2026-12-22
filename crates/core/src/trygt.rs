//! Filene i regnskapsmappa, lest, skrevet og slettet uten å følge lenker.
//!
//! Mappa kan komme fra noen andre (git, en delt mappe, en zip). En symbolsk lenke der,
//! `2025/svar.yaml -> ~/.bash_profile`, ville fått Ekorn til å skrive utenfor mappa, eller til
//! å vise og sende videre en fil eieren aldri la der. Derfor nekter Ekorn lenker i fila selv og
//! i hver mappe mellom regnskapsmappa og fila. Regnskapsmappa kan selv være en lenke, eller
//! ligge under en: den har eieren valgt.

use std::io;
use std::path::{Path, PathBuf};

use crate::{privat, tr};

/// Feilen når noe på veien til en fil er en lenke.
#[derive(Debug)]
struct Lenke(String);

impl std::fmt::Display for Lenke {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Lenke {}

/// Meldingen til eieren om en lenke. `vist` er stien slik eieren kjenner den.
pub(crate) fn melding(vist: &str) -> String {
    tr!("{fil} er en lenke, og Ekorn følger ikke lenker i regnskapsmappa. Bytt den ut med en vanlig fil eller mappe.", fil = vist)
}

fn er_lenke(sti: &Path) -> bool {
    std::fs::symlink_metadata(sti).is_ok_and(|m| m.is_symlink())
}

fn vis(sti: &Path) -> String {
    sti.to_string_lossy().replace('\\', "/")
}

/// Feiler når fila `sti` selv er en lenke.
pub(crate) fn ikke_lenke(sti: &Path) -> io::Result<()> {
    if er_lenke(sti) { Err(io::Error::other(Lenke(melding(&vis(sti))))) } else { Ok(()) }
}

/// En sti eieren har oppgitt gjelder fra mappa programmet står i, ikke fra regnskapsmappa.
pub(crate) fn oppgitt(sti: &Path) -> PathBuf {
    std::path::absolute(sti).unwrap_or_else(|_| sti.to_path_buf())
}

/// Hele stien til `sti` (fra `rot` når den er relativ). Feiler når den, eller en mappe mellom
/// `rot` og den, er en lenke. Et sted eieren har valgt utenfor `rot`, er eierens eget.
pub(crate) fn uten_lenker(rot: &Path, sti: &Path) -> io::Result<PathBuf> {
    let sti = std::path::absolute(rot.join(sti))?;
    let roetter = [std::path::absolute(rot).ok(), rot.canonicalize().ok()];
    let Some((rot, rest)) = roetter.iter().flatten().find_map(|r| Some((r, sti.strip_prefix(r).ok()?))) else {
        return Ok(sti);
    };
    let mut naa = rot.clone();
    for del in rest.components() {
        naa.push(del);
        if er_lenke(&naa) {
            return Err(io::Error::other(Lenke(melding(&vis(naa.strip_prefix(rot).unwrap_or(&naa))))));
        }
    }
    Ok(sti)
}

/// Meldingen når en fil ikke kunne leses: om lenka når den er en, ellers `ellers`.
pub(crate) fn lesefeil(e: &io::Error, ellers: impl FnOnce() -> String) -> String {
    match e.get_ref() {
        Some(l) if l.is::<Lenke>() => l.to_string(),
        _ => ellers(),
    }
}

pub(crate) fn les_byte(rot: &Path, sti: impl AsRef<Path>) -> io::Result<Vec<u8>> {
    std::fs::read(uten_lenker(rot, sti.as_ref())?)
}

pub(crate) fn les(rot: &Path, sti: impl AsRef<Path>) -> io::Result<String> {
    std::fs::read_to_string(uten_lenker(rot, sti.as_ref())?)
}

/// Som [`les`], for en fil som ikke må finnes. En fil som finnes, men ikke kan leses, er en feil.
pub(crate) fn les_om_finnes(rot: &Path, sti: impl AsRef<Path>) -> Result<Option<String>, String> {
    match les(rot, &sti) {
        Ok(t) => Ok(Some(t)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(lesefeil(&e, || tr!("Kunne ikke lese {fil}: {e}", fil = vis(sti.as_ref()), e))),
    }
}

/// Skriver fila ferdig ved siden av og bytter den inn. Mappa må finnes.
pub(crate) fn skriv(rot: &Path, sti: impl AsRef<Path>, innhold: impl AsRef<[u8]>) -> io::Result<()> {
    privat::bytt_inn(&uten_lenker(rot, sti.as_ref())?, innhold.as_ref(), false)
}

/// Som [`skriv`], for en fil bare eieren kan lese (0600).
pub(crate) fn skriv_privat(rot: &Path, sti: impl AsRef<Path>, innhold: &[u8]) -> io::Result<()> {
    privat::bytt_inn(&uten_lenker(rot, sti.as_ref())?, innhold, true)
}

/// Lager mappa, og mappene over den, når de ikke finnes.
pub(crate) fn lag_mappe(rot: &Path, sti: impl AsRef<Path>) -> io::Result<()> {
    std::fs::create_dir_all(uten_lenker(rot, sti.as_ref())?)
}

/// Lenkene i året: `<år>` selv, og alt under den, med stien fra regnskapsmappa.
pub(crate) fn lenker_i_aar(rot: &Path, aar: i32) -> Vec<String> {
    fn gaa(sti: &Path, vist: &str, ut: &mut Vec<String>) {
        let Ok(m) = std::fs::symlink_metadata(sti) else { return };
        if m.is_symlink() {
            ut.push(vist.to_string());
        } else if m.is_dir() {
            for e in std::fs::read_dir(sti).into_iter().flatten().flatten() {
                gaa(&e.path(), &format!("{vist}/{}", e.file_name().to_string_lossy()), ut);
            }
        }
    }
    let mut ut = Vec::new();
    gaa(&rot.join(aar.to_string()), &aar.to_string(), &mut ut);
    ut.sort();
    ut
}

/// Hvorfor året ikke kan brukes når det er lenker i det, eller `selskap.yaml` er en.
pub(crate) fn lenkefeil(rot: &Path, aar: i32) -> Option<String> {
    let selskap = er_lenke(&rot.join("selskap.yaml")).then(|| "selskap.yaml".to_string());
    selskap.or_else(|| lenker_i_aar(rot, aar).into_iter().next()).map(|l| melding(&l))
}

/// Programmet `navn` i en av mappene i `PATH`. Mapper som ikke er hele stier («.» eller tom)
/// regnes ikke med: de ville funnet et program i mappa Ekorn står i.
pub fn program(navn: &str) -> Option<PathBuf> {
    let fil = format!("{navn}{}", std::env::consts::EXE_SUFFIX);
    std::env::split_paths(&std::env::var_os("PATH")?).filter(|m| m.is_absolute()).map(|m| m.join(&fil)).find(|p| kan_kjoeres(p))
}

fn kan_kjoeres(sti: &Path) -> bool {
    let Ok(m) = std::fs::metadata(sti) else { return false };
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        m.is_file() && m.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    m.is_file()
}
