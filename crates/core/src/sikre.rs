//! Kryptert sikring av et låst år. Formatet er en
//! tar.gz av årets mappe, kryptert med age til mottakerne i `mottakere.txt`.

use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use crate::laas::{er_laast, filer_i_aar, sha256, sti_i_aar, LAASFIL};
use crate::tr;

const MOTTAKERE: &str = "mottakere.txt";
const KVITTERINGER: &str = "sikring";

pub fn nokkelsti() -> PathBuf {
    if let Some(s) = std::env::var_os("EKORN_NOKKEL") {
        return PathBuf::from(s);
    }
    let hjem = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from).unwrap_or_default();
    hjem.join(".config").join("ekorn").join("nokkel.txt")
}

pub fn er_sikret(rot: &Path, aar: i32) -> bool {
    rot.join(KVITTERINGER).join(format!("{aar}.json")).exists()
}

pub(crate) fn les_mottakere(rot: &Path) -> Vec<String> {
    fs::read_to_string(rot.join(MOTTAKERE))
        .unwrap_or_default()
        .lines()
        .map(|l| l.split('#').next().unwrap_or("").trim().to_string())
        .filter(|l| !l.is_empty())
        .collect()
}

/// Lager nøkkelen og legger den offentlige delen i `mottakere.txt`.
pub fn ny_nokkel(rot: &Path, i_dag: &str) -> Result<(PathBuf, String), String> {
    use age::secrecy::ExposeSecret;
    let sti = nokkelsti();
    if sti.exists() {
        return Err(tr!("{fil} finnes allerede. Ekorn skriver aldri over en nøkkel, så ingenting er endret.", fil = sti.display()));
    }
    let id = age::x25519::Identity::generate();
    let offentlig = id.to_public().to_string();
    if let Some(m) = sti.parent() {
        fs::create_dir_all(m).map_err(|e| e.to_string())?;
    }
    let innhold = format!("# created: {i_dag}\n# public key: {offentlig}\n{}\n", id.to_string().expose_secret());
    let mut valg = fs::OpenOptions::new();
    valg.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        valg.mode(0o600);
    }
    valg.open(&sti).and_then(|mut f| f.write_all(innhold.as_bytes())).map_err(|e| e.to_string())?;
    let mut f = fs::OpenOptions::new().append(true).create(true).open(rot.join(MOTTAKERE)).map_err(|e| e.to_string())?;
    writeln!(f, "{offentlig}  # eier, {i_dag}").map_err(|e| e.to_string())?;
    Ok((sti, offentlig))
}

fn pakk(mappe: &Path) -> Result<Vec<u8>, String> {
    pakk_med(mappe, &[])
}

/// Som `pakk`, med filer lagt ved øverst i arkivet, ved siden av årets mappe (fortegnelsen).
pub(crate) fn pakk_med(mappe: &Path, ved_siden: &[(&str, &[u8])]) -> Result<Vec<u8>, String> {
    let gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    let mut tar = tar::Builder::new(gz);
    let aar = mappe.file_name().unwrap().to_string_lossy().into_owned();
    let mut navn = vec![LAASFIL.to_string()];
    navn.extend(filer_i_aar(mappe));
    for n in navn {
        tar.append_path_with_name(sti_i_aar(mappe, &n), format!("{aar}/{n}")).map_err(|e| format!("{n}: {e}"))?;
    }
    for (navn, data) in ved_siden {
        let mut hode = tar::Header::new_gnu();
        hode.set_size(data.len() as u64);
        hode.set_mode(0o644);
        hode.set_mtime(chrono::Utc::now().timestamp().max(0) as u64);
        hode.set_cksum();
        tar.append_data(&mut hode, navn, *data).map_err(|e| format!("{navn}: {e}"))?;
    }
    tar.into_inner().and_then(|gz| gz.finish()).map_err(|e| e.to_string())
}

pub(crate) fn krypter(data: &[u8], mottakere: &[String]) -> Result<Vec<u8>, String> {
    let nokler: Vec<age::x25519::Recipient> = mottakere
        .iter()
        .map(|m| m.parse().map_err(|e| tr!("{fil} har en mottaker som ikke er en gyldig nøkkel: {m} ({e}). Rett eller fjern linja.", fil = MOTTAKERE, m, e)))
        .collect::<Result<_, _>>()?;
    let enc = age::Encryptor::with_recipients(nokler.iter().map(|n| n as &dyn age::Recipient)).map_err(|e| e.to_string())?;
    let mut ut = Vec::new();
    let mut w = enc.wrap_output(&mut ut).map_err(|e| e.to_string())?;
    w.write_all(data).map_err(|e| e.to_string())?;
    w.finish().map_err(|e| e.to_string())?;
    Ok(ut)
}

fn dekrypter(fil: &Path) -> Result<Vec<u8>, String> {
    let kryptert = fs::read(fil).map_err(|e| tr!("Kunne ikke lese {fil}: {e}", fil = fil.display(), e))?;
    dekrypter_med(&nokkelsti(), &kryptert)
}

/// Låser opp en kopi med nøkkelfila `sti`.
pub(crate) fn dekrypter_med(sti: &Path, kryptert: &[u8]) -> Result<Vec<u8>, String> {
    if !sti.exists() {
        return Err(tr!("Fant ikke nøkkelen {fil}. Uten den kan kopien ikke leses.", fil = sti.display()));
    }
    let identiteter = age::IdentityFile::from_file(sti.to_string_lossy().into_owned())
        .map_err(|e| e.to_string())?
        .into_identities()
        .map_err(|e| e.to_string())?;
    let dec = age::Decryptor::new(kryptert).map_err(|e| tr!("Kopien kan ikke leses: {e}", e))?;
    let mut leser = dec.decrypt(identiteter.iter().map(|i| i.as_ref() as &dyn age::Identity)).map_err(|e| tr!("Kopien kan ikke leses: {e}", e))?;
    let mut ut = Vec::new();
    leser.read_to_end(&mut ut).map_err(|e| tr!("Kopien kan ikke leses: {e}", e))?;
    Ok(ut)
}

/// Pakker ut til `til` og returnerer årets mappe. Stier som peker ut av mappa avvises av `tar`.
fn pakk_ut(fil: &Path, til: &Path) -> Result<PathBuf, String> {
    pakk_ut_data(&dekrypter(fil)?, til).map_err(|e| if e.is_empty() { tr!("{fil} ser ikke ut som et sikret regnskapsår fra Ekorn.", fil = fil.display()) } else { e })
}

/// Pakker ut en opplåst kopi. En tom feil betyr at arkivet ikke er et år fra Ekorn.
pub(crate) fn pakk_ut_data(data: &[u8], til: &Path) -> Result<PathBuf, String> {
    let mut arkiv = tar::Archive::new(flate2::read::GzDecoder::new(data));
    arkiv.unpack(til).map_err(|e| tr!("Kopien kan ikke pakkes ut: {e}", e))?;
    let mapper: Vec<PathBuf> = fs::read_dir(til).map_err(|e| e.to_string())?.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    match mapper.as_slice() {
        [m] if m.join(LAASFIL).exists() => Ok(m.clone()),
        _ => Err(String::new()),
    }
}

/// Filene i en utpakket kopi sjekket mot låsen i den: (låsen, funn).
fn sjekk_mot_laasen(mappe: &Path) -> Result<(Value, Vec<String>), String> {
    let laas: Value = serde_json::from_str(&fs::read_to_string(mappe.join(LAASFIL)).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    let mut funn = Vec::new();
    if let Some(filer) = laas["filer"].as_object() {
        for (navn, d) in filer {
            let f = sti_i_aar(mappe, navn);
            if !f.exists() {
                funn.push(tr!("{navn} mangler i kopien.", navn));
            } else if sha256(&f).ok().as_deref() != d["sha256"].as_str() {
                funn.push(tr!("{navn} i kopien stemmer ikke med låsen.", navn));
            }
        }
    }
    Ok((laas, funn))
}

/// En kopi slik lageret finner den: opplåst med nøkkelfila `nokkel`, og filene sjekket mot
/// låsen i den. Gir (sha256 av låsen i kopien, funn, det opplåste arkivet).
pub(crate) fn les_kopi(nokkel: &Path, kryptert: &[u8]) -> Result<(String, Vec<String>, Vec<u8>), String> {
    let data = dekrypter_med(nokkel, kryptert)?;
    let tmp = midlertidig_mappe()?;
    let resultat = (|| {
        let mappe = pakk_ut_data(&data, &tmp).map_err(|e| if e.is_empty() { tr!("Kopien ser ikke ut som et sikret regnskapsår fra Ekorn.") } else { e })?;
        let (_, funn) = sjekk_mot_laasen(&mappe)?;
        Ok((sha256(&mappe.join(LAASFIL))?, funn))
    })();
    let _ = fs::remove_dir_all(&tmp);
    resultat.map(|(laas, funn)| (laas, funn, data))
}

pub(crate) fn midlertidig_mappe() -> Result<PathBuf, String> {
    let m = std::env::temp_dir().join(format!("ekorn-sikre-{}-{}", std::process::id(), chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)));
    fs::create_dir_all(&m).map_err(|e| e.to_string())?;
    Ok(m)
}

/// Dekrypterer kopien og sjekker hver fil mot låsen den inneholder og mot repoet.
pub fn kontroller(rot: &Path, fil: &Path) -> Result<Vec<String>, String> {
    let tmp = midlertidig_mappe()?;
    let resultat = (|| {
        let mappe = pakk_ut(fil, &tmp)?;
        let (laas, mut funn) = sjekk_mot_laasen(&mappe)?;
        let aar = laas["aar"].as_i64().unwrap_or(0);
        let lokal = rot.join(aar.to_string()).join(LAASFIL);
        if lokal.exists() && sha256(&lokal)? != sha256(&mappe.join(LAASFIL))? {
            funn.push(tr!("Låsen i kopien er ikke den samme som {aar}/{fil}.", aar, fil = LAASFIL));
        }
        Ok(funn)
    })();
    let _ = fs::remove_dir_all(&tmp);
    resultat
}

/// Krypterer det låste året til `<maal>/<år>.tar.gz.age`, leser kopien tilbake, og skriver kvittering.
pub fn sikre(rot: &Path, aar: i32, maal: &Path, i_dag: &str) -> Result<String, String> {
    if !er_laast(rot, aar) {
        return Err(tr!("{aar} er ikke låst, og sikres ikke. Lås året først (ekorn laas {aar}).", aar));
    }
    let mottakere = les_mottakere(rot);
    if mottakere.is_empty() {
        return Err(tr!("{fil} har ingen mottakere, så kopien kan ikke krypteres. Lag en nøkkel først (ekorn ny-nokkel).", fil = MOTTAKERE));
    }
    let mappe = rot.join(aar.to_string());
    let laas: Value = serde_json::from_str(&fs::read_to_string(mappe.join(LAASFIL)).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    let tom = serde_json::Map::new();
    let filer = laas["filer"].as_object().unwrap_or(&tom);
    let mangler: Vec<&String> = filer.keys().filter(|n| !sti_i_aar(&mappe, n).exists()).collect();
    if !mangler.is_empty() {
        return Err(tr!("Disse filene står i låsen, men finnes ikke her: {filer}. Ingenting er sikret. Sikre året fra maskinen som har alle filene.", filer = mangler.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", ")));
    }
    let ut = maal.join(format!("{aar}.tar.gz.age"));
    if ut.exists() {
        return Err(tr!("{fil} finnes allerede. Ekorn skriver ikke over en sikret kopi: velg en annen mappe, eller flytt den gamle kopien.", fil = ut.display()));
    }
    let kryptert = krypter(&pakk(&mappe)?, &mottakere)?;
    fs::create_dir_all(maal).map_err(|e| tr!("Kunne ikke lage mappa {fil}: {e}", fil = maal.display(), e))?;
    fs::write(&ut, kryptert).map_err(|e| tr!("Kunne ikke skrive {fil}: {e}", fil = ut.display(), e))?;

    // En sikkerhetskopi som ikke er prøvd, er ikke en kopi.
    let lest_tilbake = if nokkelsti().exists() {
        let funn = kontroller(rot, &ut)?;
        if !funn.is_empty() {
            return Err(tr!("Kopien ble skrevet til {fil}, men kan ikke leses tilbake riktig. Ikke stol på den:\n  - {funn}", fil = ut.display(), funn = funn.join("\n  - ")));
        }
        true
    } else {
        false
    };
    let kvittering = json!({
        "aar": aar, "sikret": i_dag, "fil": ut.file_name().unwrap().to_string_lossy(),
        "sha256": sha256(&ut)?, "laas_sha256": sha256(&mappe.join(LAASFIL))?,
        "antall_filer": filer.len(), "mottakere": mottakere,
    });
    fs::create_dir_all(rot.join(KVITTERINGER)).map_err(|e| e.to_string())?;
    fs::write(rot.join(KVITTERINGER).join(format!("{aar}.json")), serde_json::to_string_pretty(&kvittering).unwrap() + "\n").map_err(|e| e.to_string())?;
    let (fil, antall) = (ut.display(), filer.len());
    let sikret = if mottakere.len() == 1 { tr!("Sikret: {fil} ({antall} filer, kryptert til 1 mottaker).", fil, antall) } else { tr!("Sikret: {fil} ({antall} filer, kryptert til {mottakere} mottakere).", fil, antall, mottakere = mottakere.len()) };
    Ok(if lest_tilbake { tr!("{sikret} Lest tilbake og kontrollert mot låsen.", sikret) } else { tr!("{sikret} Ikke lest tilbake: nøkkelen finnes ikke på denne maskinen.", sikret) })
}
