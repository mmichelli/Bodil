//! Filer og mapper bare eieren skal kunne lese: nøkler, fødselsnummer og opplåste kopier.
//!
//! På Unix skrives de med rettighetene 0600 (mapper 0700), og en nøkkelfil andre kan lese,
//! brukes ikke. På Windows arver filene rettighetene til mappa de ligger i: brukerens egen
//! profilmappe er bare lesbar for brukeren, og Ekorn setter ingen egne rettigheter der.

use std::fs;
use std::io::Write;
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

/// Skriver en fil bare eieren kan lese (0600). `ny` betyr at en fil som finnes ikke skrives over.
pub fn skriv(sti: &Path, innhold: &[u8], ny: bool) -> Result<(), String> {
    if let Some(m) = sti.parent() {
        fs::create_dir_all(m).map_err(|e| tr!("Kunne ikke lage mappa {fil}: {e}", fil = m.display(), e))?;
    }
    let mut valg = fs::OpenOptions::new();
    valg.write(true);
    if ny {
        valg.create_new(true);
    } else {
        valg.create(true).truncate(true);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        valg.mode(0o600);
    }
    let feil = |e: std::io::Error| tr!("Kunne ikke skrive {fil}: {e}", fil = sti.display(), e);
    let mut f = valg.open(sti).map_err(feil)?;
    // En fil som fantes fra før, kan ha hatt videre rettigheter.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(sti, fs::Permissions::from_mode(0o600)).map_err(feil)?;
    }
    f.write_all(innhold).map_err(feil)
}

/// Skriver fila ferdig ved siden av og bytter den inn, så en avbrutt skriving ikke etterlater
/// en halv fil. Bare eieren kan lese den.
pub fn skriv_helt(sti: &Path, innhold: &[u8]) -> Result<(), String> {
    let navn = sti.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let midl = sti.with_file_name(format!(".{navn}.ny"));
    skriv(&midl, innhold, false)?;
    fs::rename(&midl, sti).map_err(|e| tr!("Kunne ikke skrive {fil}: {e}", fil = sti.display(), e))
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
