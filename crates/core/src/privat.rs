//! Filer og mapper bare eieren skal kunne lese: nøkler, fødselsnummer og opplåste kopier.
//!
//! På Unix skrives de med rettighetene 0600 (mapper 0700), og en nøkkelfil andre kan lese,
//! brukes ikke. På Windows arver filene rettighetene til mappa de ligger i: brukerens egen
//! profilmappe er bare lesbar for brukeren, og Ekorn setter ingen egne rettigheter der.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use crate::tr;

/// Hjemmemappa: `HOME`, ellers `USERPROFILE`. Uten noen av dem stopper Ekorn i stedet for å
/// legge nøklene i en mappe relativt til der programmet startes.
pub fn hjem() -> Result<PathBuf, String> {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .filter(|h| h.is_absolute())
        .ok_or_else(|| tr!("Fant ikke hjemmemappa di (HOME er ikke satt), så Ekorn vet ikke hvor nøklene ligger. Sett HOME, og prøv igjen. Ingenting er endret."))
}

/// `~/.config/ekorn`, der nøklene og oppsettet ligger.
pub fn konfigmappe() -> Result<PathBuf, String> {
    Ok(hjem()?.join(".config").join("ekorn"))
}

/// Skriver en fil bare eieren kan lese (0600). `ny` betyr at en fil som finnes ikke skrives
/// over. Er `sti` en lenke, skrives ingenting. En fil i regnskapsmappa skrives med `trygt`,
/// som også ser etter lenker i mappene over den.
pub fn skriv(sti: &Path, innhold: &[u8], ny: bool) -> Result<(), String> {
    if let Some(m) = sti.parent() {
        fs::create_dir_all(m).map_err(|e| tr!("Kunne ikke lage mappa {fil}: {e}", fil = m.display(), e))?;
    }
    if ny { skriv_ny(sti, innhold, true) } else { bytt_inn(sti, innhold, true) }.map_err(|e| tr!("Kunne ikke skrive {fil}: {e}", fil = sti.display(), e))
}

/// Skriver en fil som ikke finnes fra før. Finnes den, også som en lenke, skrives ingenting.
pub(crate) fn skriv_ny(sti: &Path, innhold: &[u8], bare_eieren: bool) -> io::Result<()> {
    let mut valg = fs::OpenOptions::new();
    valg.write(true).create_new(true);
    #[cfg(unix)]
    if bare_eieren {
        use std::os::unix::fs::OpenOptionsExt;
        valg.mode(0o600);
    }
    #[cfg(not(unix))]
    let _ = bare_eieren;
    valg.open(sti)?.write_all(innhold)
}

/// Skriver innholdet ferdig i en ny fil ved siden av og bytter den inn, så en avbrutt skriving
/// ikke etterlater en halv fil. Er `sti` en lenke, skrives ingenting. En fil som fantes fra
/// før, beholder rettighetene, unntatt når bare eieren skal kunne lese den (0600).
pub(crate) fn bytt_inn(sti: &Path, innhold: &[u8], bare_eieren: bool) -> io::Result<()> {
    crate::trygt::ikke_lenke(sti)?;
    let mut b = tempfile::Builder::new();
    b.prefix(".ekorn-");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        // Som en vanlig ny fil: umask tar bort resten.
        b.permissions(fs::Permissions::from_mode(if bare_eieren { 0o600 } else { 0o666 }));
    }
    let mut f = b.tempfile_in(sti.parent().filter(|m| !m.as_os_str().is_empty()).unwrap_or(Path::new(".")))?;
    f.write_all(innhold)?;
    if let Some(m) = fs::metadata(sti).ok().filter(|_| !bare_eieren) {
        f.as_file().set_permissions(m.permissions())?;
    }
    f.persist(sti).map(|_| ()).map_err(|e| e.error)
}

/// Lager en ny mappe bare eieren kan lese (0700). Finnes den fra før, stopper Ekorn.
pub fn ny_mappe(sti: &Path) -> Result<(), String> {
    if let Some(m) = sti.parent() {
        fs::create_dir_all(m).map_err(|e| tr!("Kunne ikke lage mappa {fil}: {e}", fil = m.display(), e))?;
    }
    let mut b = fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        b.mode(0o700);
    }
    b.create(sti).map_err(|e| {
        if e.kind() == std::io::ErrorKind::AlreadyExists {
            tr!("{fil} finnes fra før. Ekorn pakker ikke ut over noe: velg en mappe som ikke finnes. Ingenting er endret.", fil = sti.display())
        } else {
            tr!("Kunne ikke lage mappa {fil}: {e}", fil = sti.display(), e)
        }
    })
}

/// En midlertidig mappe bare eieren kan lese, med et navn ingen kan gjette. Den slettes når
/// verdien slippes.
pub fn midlertidig() -> Result<tempfile::TempDir, String> {
    let mut b = tempfile::Builder::new();
    b.prefix("ekorn-");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        b.permissions(fs::Permissions::from_mode(0o700));
    }
    b.tempdir().map_err(|e| tr!("Kunne ikke lage en midlertidig mappe: {e}", e))
}

/// Stopper når andre enn eieren kan lese nøkkelfila (Unix). Rådet sier hvordan det rettes.
pub fn sjekk_bare_eier(sti: &Path) -> Result<(), String> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Ok(m) = fs::metadata(sti) {
            if m.permissions().mode() & 0o077 != 0 {
                return Err(tr!("{fil} kan leses av andre enn deg. Ekorn bruker den ikke før den er rettet: chmod 600 {fil}", fil = sti.display()));
            }
        }
    }
    #[cfg(not(unix))]
    let _ = sti;
    Ok(())
}
