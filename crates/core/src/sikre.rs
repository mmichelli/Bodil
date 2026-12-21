//! Kryptert sikring av et låst år. Formatet er en tar.gz av årets mappe, kryptert med age
//! til mottakerne eieren har godkjent i `mottakere.txt` (se [`crate::mottakere`]).
//!
//! age viser ikke hvem som laget en kopi: hvem som helst med de offentlige nøklene kan lage
//! en. Derfor står sjekksummen til hver kopi i en liste signert med eierens signeringsnøkkel
//! (`sikring/<år>.json` og `.sig` for `ekorn sikre`, `lager.json` for lagringsstedene), og
//! `ekorn les-kopi` låser bare opp en kopi som står der.

use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use ed25519_dalek::{Signature, Signer, Verifier};

use crate::lager::{self, Oppsett};
use crate::laas::{er_laast, filer_i_aar, sha256, sti_i_aar, LAASFIL};
use crate::mottakere::{self, Status};
use crate::{privat, tr};

const KVITTERINGER: &str = "sikring";

/// Eierens age-nøkkel: `EKORN_NOKKEL`, ellers `~/.config/ekorn/nokkel.txt`.
pub fn nokkelsti() -> Result<PathBuf, String> {
    if let Some(s) = std::env::var_os("EKORN_NOKKEL") {
        return Ok(PathBuf::from(s));
    }
    Ok(privat::konfigmappe()?.join("nokkel.txt"))
}

pub fn er_sikret(rot: &Path, aar: i32) -> bool {
    rot.join(KVITTERINGER).join(format!("{aar}.json")).exists()
}

/// Lager nøkkelen og legger den offentlige delen i `mottakere.txt`, signert som godkjent av
/// eieren. Er lista som står der ikke godkjent, legges nøkkelen til uten at lista godkjennes.
pub fn ny_nokkel(rot: &Path, oppsett: &Oppsett, i_dag: &str) -> Result<(PathBuf, String), String> {
    use age::secrecy::ExposeSecret;
    let sti = oppsett.nokkel.clone();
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
    let merknad = tr!("eier, {dato}", dato = i_dag);
    if let Status::IkkeGodkjent { .. } = mottakere::status(rot, oppsett) {
        let mut f = fs::OpenOptions::new().append(true).create(true).open(rot.join(mottakere::FIL)).map_err(|e| e.to_string())?;
        writeln!(f, "{offentlig}  # {merknad}").map_err(|e| e.to_string())?;
    } else {
        mottakere::legg_til(rot, oppsett, &offentlig, &merknad)?;
    }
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
    if mappe.join(crate::laas::LAASSIGNATUR).exists() {
        navn.push(crate::laas::LAASSIGNATUR.to_string());
    }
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
        .map(|m| m.parse().map_err(|e| tr!("{fil} har en mottaker som ikke er en gyldig nøkkel: {m} ({e}). Rett eller fjern linja.", fil = mottakere::FIL, m, e)))
        .collect::<Result<_, _>>()?;
    let enc = age::Encryptor::with_recipients(nokler.iter().map(|n| n as &dyn age::Recipient)).map_err(|e| e.to_string())?;
    let mut ut = Vec::new();
    let mut w = enc.wrap_output(&mut ut).map_err(|e| e.to_string())?;
    w.write_all(data).map_err(|e| e.to_string())?;
    w.finish().map_err(|e| e.to_string())?;
    Ok(ut)
}

/// Låser opp en kopi med nøkkelfila `sti`.
pub(crate) fn dekrypter_med(sti: &Path, kryptert: &[u8]) -> Result<Vec<u8>, String> {
    if !sti.exists() {
        return Err(tr!("Fant ikke nøkkelen {fil}. Uten den kan kopien ikke leses.", fil = sti.display()));
    }
    privat::sjekk_bare_eier(sti)?;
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
/// låsen i den. Gir (sha256 av låsen i kopien, funn, det opplåste arkivet). Den opplåste
/// kopien pakkes ut i en midlertidig mappe bare eieren kan lese, og slettes igjen.
pub(crate) fn les_kopi(nokkel: &Path, kryptert: &[u8]) -> Result<(String, Vec<String>, Vec<u8>), String> {
    let data = dekrypter_med(nokkel, kryptert)?;
    let tmp = privat::midlertidig()?;
    let mappe = pakk_ut_data(&data, tmp.path()).map_err(|e| if e.is_empty() { tr!("Kopien ser ikke ut som et sikret regnskapsår fra Ekorn.") } else { e })?;
    let (_, funn) = sjekk_mot_laasen(&mappe)?;
    Ok((sha256(&mappe.join(LAASFIL))?, funn, data))
}

/// Meldingen signaturen på en kvittering fra `ekorn sikre` dekker.
fn kvitteringsmelding(data: &[u8]) -> Vec<u8> {
    let mut m = b"ekorn-kvittering 1\n".to_vec();
    m.extend_from_slice(data);
    m
}

/// En kvittering fra `ekorn sikre`, når den er signert med eierens nøkkel.
fn signert_kvittering(sti: &Path, oppsett: &Oppsett) -> Option<Value> {
    let nokkel = lager::signeringsnokkel(oppsett, false).ok()??;
    let (data, sig) = (fs::read(sti).ok()?, fs::read_to_string(sti.with_extension("json.sig")).ok()?);
    let b = <[u8; 64]>::try_from(lager::fra_hex(&sig)?).ok()?;
    nokkel.verifying_key().verify(&kvitteringsmelding(&data), &Signature::from_bytes(&b)).ok()?;
    serde_json::from_slice(&data).ok()
}

/// Sjekksummene i kvitteringene fra `ekorn sikre` som er signert med eierens nøkkel.
fn signerte_kvitteringer(rot: &Path, oppsett: &Oppsett) -> Vec<String> {
    fs::read_dir(rot.join(KVITTERINGER))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .filter_map(|p| signert_kvittering(&p, oppsett))
        .flat_map(|v| v["kopier"].as_array().cloned().unwrap_or_default())
        .filter_map(|k| k["sha256"].as_str().map(str::to_string))
        .collect()
}

/// Står kopien med sjekksummen `sha` i en liste signert med eierens nøkkel? Lista over
/// kopiene i regnskapsmappa, lista ved siden av kopien (slik den ligger i et lagringssted),
/// og kvitteringene fra `ekorn sikre`.
fn signert_kopi(rot: &Path, oppsett: &Oppsett, fil: &Path, sha: &str) -> Result<(), String> {
    if lager::signering_offentlig(oppsett).is_none() {
        return Err(tr!("Signeringsnøkkelen din finnes ikke på denne maskinen, så Ekorn kan ikke se at kopien er din. Legg den tilbake fra gjenopprettingsarket (lager-signering.txt i konfigurasjonsmappa), og prøv igjen. Kopien er ikke låst opp."));
    }
    let i_lista = |l: &lager::Liste| l.aar.iter().any(|o| o.sha256 == sha);
    if lager::les_liste(rot, oppsett).is_some_and(|(l, egen)| egen && i_lista(&l)) {
        return Ok(());
    }
    let ved_siden = fil.parent().map(|m| (m.join("lager.json"), m.join("lager.json.sig")));
    if let Some((data, sig)) = ved_siden.and_then(|(d, s)| Some((fs::read(d).ok()?, fs::read_to_string(s).ok()?))) {
        if lager::signert_liste(oppsett, &data, &sig).is_some_and(|l| i_lista(&l)) {
            return Ok(());
        }
    }
    if signerte_kvitteringer(rot, oppsett).iter().any(|s| s == sha) {
        return Ok(());
    }
    Err(tr!("{fil} står ikke i noen liste signert med din nøkkel, så Ekorn kan ikke se at du har laget den. Hvem som helst med den offentlige nøkkelen din kan lage en kopi som ser riktig ut. Kopien er ikke låst opp. Bruk en kopi fra et lagringssted, eller legg lager.json og lager.json.sig fra lagringsstedet ved siden av kopien.", fil = fil.display()))
}

/// Låser opp kopien i en midlertidig mappe, og sjekker hver fil mot låsen den inneholder og
/// mot låsen i regnskapsmappa.
fn kontroller_innhold(rot: &Path, oppsett: &Oppsett, fil: &Path) -> Result<Vec<String>, String> {
    let kryptert = fs::read(fil).map_err(|e| tr!("Kunne ikke lese {fil}: {e}", fil = fil.display(), e))?;
    let data = dekrypter_med(&oppsett.nokkel, &kryptert)?;
    let tmp = privat::midlertidig()?;
    let mappe = pakk_ut_data(&data, tmp.path()).map_err(|e| if e.is_empty() { tr!("{fil} ser ikke ut som et sikret regnskapsår fra Ekorn.", fil = fil.display()) } else { e })?;
    let (laas, mut funn) = sjekk_mot_laasen(&mappe)?;
    let aar = laas["aar"].as_i64().unwrap_or(0);
    let lokal = rot.join(aar.to_string()).join(LAASFIL);
    if lokal.exists() && sha256(&lokal)? != sha256(&mappe.join(LAASFIL))? {
        funn.push(tr!("Låsen i kopien er ikke den samme som {aar}/{fil}.", aar, fil = LAASFIL));
    }
    Ok(funn)
}

/// `ekorn les-kopi`: sjekker først at kopien står i en liste signert med eierens nøkkel, og
/// låser den så opp og sjekker hver fil mot låsen den inneholder og mot repoet.
pub fn kontroller(rot: &Path, oppsett: &Oppsett, fil: &Path) -> Result<Vec<String>, String> {
    signert_kopi(rot, oppsett, fil, &sha256(fil)?)?;
    kontroller_innhold(rot, oppsett, fil)
}

/// Krypterer det låste året til `<maal>/<år>.tar.gz.age`, leser kopien tilbake, og skriver en
/// kvittering signert med eierens nøkkel.
pub fn sikre(rot: &Path, oppsett: &Oppsett, aar: i32, maal: &Path, i_dag: &str) -> Result<String, String> {
    if !er_laast(rot, aar) {
        return Err(crate::lager::ikke_laast(aar));
    }
    let mottakere = mottakere::godkjente(rot, oppsett)?;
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
    let lest_tilbake = if oppsett.nokkel.exists() {
        let funn = kontroller_innhold(rot, oppsett, &ut)?;
        if !funn.is_empty() {
            return Err(tr!("Kopien ble skrevet til {fil}, men kan ikke leses tilbake riktig. Ikke stol på den:\n  - {funn}", fil = ut.display(), funn = funn.join("\n  - ")));
        }
        true
    } else {
        false
    };
    let sha = sha256(&ut)?;
    let kvfil = rot.join(KVITTERINGER).join(format!("{aar}.json"));
    // Kopiene som er laget før, står i kvitteringen fortsatt, når den er signert av eieren.
    let mut kopier: Vec<Value> = signert_kvittering(&kvfil, oppsett).and_then(|v| v["kopier"].as_array().cloned()).unwrap_or_default();
    kopier.push(json!({"fil": ut.file_name().unwrap().to_string_lossy(), "sha256": sha, "sikret": i_dag}));
    let kvittering = json!({
        "aar": aar, "sikret": i_dag, "fil": ut.file_name().unwrap().to_string_lossy(),
        "sha256": sha, "laas_sha256": sha256(&mappe.join(LAASFIL))?,
        "antall_filer": filer.len(), "mottakere": mottakere, "kopier": kopier,
    });
    let data = serde_json::to_string_pretty(&kvittering).unwrap() + "\n";
    let signering = lager::signeringsnokkel(oppsett, true)?.expect("lages over");
    fs::create_dir_all(rot.join(KVITTERINGER)).map_err(|e| e.to_string())?;
    fs::write(&kvfil, &data).map_err(|e| e.to_string())?;
    fs::write(kvfil.with_extension("json.sig"), lager::hex(&signering.sign(&kvitteringsmelding(data.as_bytes())).to_bytes()) + "\n").map_err(|e| e.to_string())?;
    let (fil, antall) = (ut.display(), filer.len());
    let sikret = if mottakere.len() == 1 { tr!("Sikret: {fil} ({antall} filer, kryptert til 1 mottaker).", fil, antall) } else { tr!("Sikret: {fil} ({antall} filer, kryptert til {mottakere} mottakere).", fil, antall, mottakere = mottakere.len()) };
    Ok(if lest_tilbake { tr!("{sikret} Lest tilbake og kontrollert mot låsen.", sikret) } else { tr!("{sikret} Ikke lest tilbake: nøkkelen finnes ikke på denne maskinen.", sikret) })
}
