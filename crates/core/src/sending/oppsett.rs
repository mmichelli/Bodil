//! Oppsettet for innsending: nøkkelen og klientopplysningene til Maskinporten. De ligger
//! i brukerens egen konfigurasjonsmappe, aldri i regnskapsmappa og aldri i git.

use std::io::Write;
use std::path::{Path, PathBuf};

use super::maskinporten::{self, Klientdata};
use super::Miljo;
use crate::tr;

pub const NOEKKELFIL: &str = "maskinporten_privat.pem";
pub const OFFENTLIGFIL: &str = "maskinporten_offentlig.pem";
pub const OPPSETTFIL: &str = "maskinporten.yaml";

/// Mappa oppsettet ligger i: `EKORN_OPPSETT`, ellers `~/.config/ekorn`.
pub fn mappe() -> PathBuf {
    if let Some(s) = std::env::var_os("EKORN_OPPSETT") {
        return PathBuf::from(s);
    }
    let hjem = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from).unwrap_or_default();
    hjem.join(".config").join("ekorn")
}

/// Lager nøkkelparet og en mal for klientopplysningene. En nøkkel overskrives aldri.
/// Returnerer stien til den offentlige nøkkelen, som er den som lastes opp.
pub fn ny_noekkel(mappe: &Path) -> Result<PathBuf, String> {
    let privat = mappe.join(NOEKKELFIL);
    if privat.exists() {
        return Err(tr!("{fil} finnes allerede, og ingenting er endret. En nøkkel overskrives aldri: den som er lastet opp hos Digdir ville sluttet å virke.", fil = privat.display()));
    }
    let par = maskinporten::ny_noekkel(2048)?;
    std::fs::create_dir_all(mappe).map_err(|e| format!("{}: {e}", mappe.display()))?;
    // Mappa er eierens alene. Malen under er en fil eieren fyller ut, og står på bokmål.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(mappe, std::fs::Permissions::from_mode(0o700));
    }
    let mut valg = std::fs::OpenOptions::new();
    valg.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        valg.mode(0o600);
    }
    valg.open(&privat).and_then(|mut f| f.write_all(par.privat_pem.as_bytes())).map_err(|e| format!("{}: {e}", privat.display()))?;
    let offentlig = mappe.join(OFFENTLIGFIL);
    std::fs::write(&offentlig, &par.offentlig_pem).map_err(|e| format!("{}: {e}", offentlig.display()))?;
    let oppsett = mappe.join(OPPSETTFIL);
    if !oppsett.exists() {
        std::fs::write(&oppsett, "# Klienten du har laget i Digdirs selvbetjening for Maskinporten.\n# Ingen av verdiene er hemmelige, men nøkkelfila ved siden av er det.\nklient_id: \"\"   # Klient-ID (integrasjonens id)\nkid: \"\"         # ID-en nøkkelen fikk da du lastet opp den offentlige nøkkelen\nmiljo: test     # test eller produksjon\n").map_err(|e| format!("{}: {e}", oppsett.display()))?;
    }
    Ok(offentlig)
}

/// Leser klientopplysningene og nøkkelen. Meldingene sier hva som mangler, uten innhold fra nøkkelfila.
pub fn les(mappe: &Path) -> Result<(Klientdata, Miljo), String> {
    let oppsett = mappe.join(OPPSETTFIL);
    let tekst = std::fs::read_to_string(&oppsett).map_err(|_| tr!("Fant ikke {fil}. Lag nøkkel og oppsett først (ekorn maskinporten nokkel)", fil = oppsett.display()))?;
    let y = yaml_rust2::YamlLoader::load_from_str(&tekst).ok().and_then(|d| d.into_iter().next()).ok_or_else(|| tr!("{fil} kan ikke leses som YAML. Rett fila, eller slett den og lag oppsettet på nytt (ekorn maskinporten nokkel)", fil = oppsett.display()))?;
    let felt = |navn: &str| y[navn].as_str().map(str::trim).filter(|v| !v.is_empty()).map(str::to_string).ok_or_else(|| tr!("{fil} mangler {felt}. Verdien står i Digdirs selvbetjening, på klienten du har laget.", fil = oppsett.display(), felt = navn));
    let (klient_id, kid) = (felt("klient_id")?, felt("kid")?);
    let miljo = match y["miljo"].as_str().unwrap_or("test").trim() {
        "test" => Miljo::Test,
        "produksjon" | "prod" => Miljo::Prod,
        annet => return Err(tr!("{fil}: miljo er «{verdi}». Skriv test eller produksjon.", fil = oppsett.display(), verdi = annet)),
    };
    let privat = mappe.join(NOEKKELFIL);
    let privat_pem = std::fs::read_to_string(&privat).map_err(|_| tr!("Fant ikke nøkkelen {fil}. Lag den først (ekorn maskinporten nokkel)", fil = privat.display()))?;
    Ok((Klientdata { klient_id, kid, privat_pem }, miljo))
}
