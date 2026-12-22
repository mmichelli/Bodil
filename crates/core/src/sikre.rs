//! Kryptert sikring av et låst år. Formatet er en tar.gz av årets mappe, kryptert med age
//! til mottakerne eieren har godkjent i `mottakere.txt` (se [`crate::mottakere`]).
//!
//! age viser ikke hvem som laget en kopi: hvem som helst med de offentlige nøklene kan lage
//! en. Derfor står sjekksummen til hver kopi i en liste signert med eierens signeringsnøkkel
//! (`sikring/<år>.json` og `.sig` for `ekorn sikre`, også ved siden av kopien, og `lager.json`
//! for lagringsstedene). `ekorn les-kopi` låser opp en kopi som står der. En annen kopi, for
//! eksempel fra før signaturen fantes, åpnes bare når eieren har sett hvorfor den er usikker
//! og vil det likevel: ingen skal stenges ute fra sitt eget regnskap.

use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use ed25519_dalek::{Signer, VerifyingKey};

use crate::lager::{self, Oppsett};
use crate::laas::{er_laast, filer_i_aar, sha256, sti_i_aar, LAASFIL};
use crate::mottakere::{self, Status};
use crate::{privat, signering, tr, trygt};

const KVITTERINGER: &str = "sikring";

/// Eierens age-nøkkel: `EKORN_NOKKEL`, ellers `~/.config/ekorn/nokkel.txt`.
pub fn nokkelsti() -> Result<PathBuf, String> {
    if let Some(s) = std::env::var_os("EKORN_NOKKEL") {
        return Ok(PathBuf::from(s));
    }
    Ok(privat::konfigmappe()?.join("nokkel.txt"))
}

/// Har eieren laget en kopi med `ekorn sikre`? Kvitteringen Ekorn før 1.6.1 skrev for
/// lagringsstedene (med `lagre`), teller ikke: den sa «sikret» også når årskontrollen ikke fant
/// kopiene. Der svarer [`lager::er_sikret`].
pub fn er_sikret(rot: &Path, aar: i32) -> bool {
    trygt::les(rot, rot.join(KVITTERINGER).join(format!("{aar}.json"))).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).is_some_and(|v| v["lagre"].is_null())
}

fn les_json(sti: &Path) -> Option<Value> {
    serde_json::from_slice(&fs::read(sti).ok()?).ok()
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
    // Signeringsnøkkelen lages med en gang, så den er med på det første gjenopprettingsarket.
    // Er noe alt signert med en som er borte, lages ingen ny her: Lagring sier fra om den.
    if !signering::mangler(rot, oppsett) {
        signering::nokkel_eller_ny(rot, oppsett)?;
    }
    let merknad = tr!("eier, {dato}", dato = i_dag);
    if let Status::IkkeGodkjent { .. } = mottakere::status(rot, oppsett) {
        let mut f = fs::OpenOptions::new().append(true).create(true).open(trygt::uten_lenker(rot, Path::new(mottakere::FIL)).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        writeln!(f, "{offentlig}  # {merknad}").map_err(|e| e.to_string())?;
    } else {
        mottakere::legg_til(rot, oppsett, &offentlig, &merknad)?;
    }
    Ok((sti, offentlig))
}

/// `ekorn ny-nokkel`: lager nøkkelen, eller tar i bruk den som finnes når denne regnskapsmappa
/// ikke har noen mottakere: på en ny maskin med nøkkelen fra arket, eller i et selskap til. Gir
/// (nøkkelfila, den offentlige delen, om nøkkelen ble laget nå).
pub fn klargjor_nokkel(rot: &Path, oppsett: &Oppsett, i_dag: &str) -> Result<(PathBuf, String, bool), String> {
    match mottakere::eier(oppsett).filter(|_| mottakere::les(rot).is_empty()) {
        Some(offentlig) => {
            mottakere::legg_til(rot, oppsett, &offentlig, &tr!("eier, {dato}", dato = i_dag))?;
            Ok((oppsett.nokkel.clone(), offentlig, false))
        }
        None => ny_nokkel(rot, oppsett, i_dag).map(|(sti, offentlig)| (sti, offentlig, true)),
    }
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
    navn.extend(filer_i_aar(mappe)?);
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

/// En kvittering fra `ekorn sikre`, når den er signert med `nokkel`.
fn signert_kvittering(sti: &Path, nokkel: &VerifyingKey) -> Option<Value> {
    let (data, sig) = (fs::read(sti).ok()?, fs::read_to_string(sti.with_extension("json.sig")).ok()?);
    signering::stemmer(nokkel, &kvitteringsmelding(&data), &sig).then(|| serde_json::from_slice(&data).ok()).flatten()
}

/// Har kvitteringen kopien med sjekksummen `sha`? Den siste kopien, eller en av dem før.
fn har_kopien(v: &Value, sha: &str) -> bool {
    v["sha256"] == sha || v["kopier"].as_array().is_some_and(|k| k.iter().any(|k| k["sha256"] == sha))
}

/// Det en signert liste sier om en kopi.
#[derive(Default)]
struct Opphav {
    /// Selskapet (`ekorn/<org.nr.>`). Kvitteringene fra 1.6.0 sier det ikke.
    konto: Option<String>,
    aar: Option<i64>,
}

/// Hvor kopien står i en liste signert med `nokkel`: lista over kopiene og kvitteringene fra
/// `ekorn sikre`, i regnskapsmappa og ved siden av kopien.
fn finn_opphav(rot: &Path, nokkel: &VerifyingKey, fil: &Path, sha: &str) -> Option<Opphav> {
    let mapper = [rot.join(KVITTERINGER), mappa_til(fil)];
    let fra_liste = mapper.iter().find_map(|m| {
        let (data, sig) = (fs::read(m.join("lager.json")).ok()?, fs::read_to_string(m.join("lager.json.sig")).ok()?);
        let l = lager::signert_liste(nokkel, &data, &sig)?;
        l.aar.iter().find(|o| o.sha256 == sha).map(|o| Opphav { konto: Some(l.konto.clone()), aar: Some(o.aar.into()) })
    });
    fra_liste.or_else(|| {
        mapper.iter().flat_map(|m| kvitteringer(m)).filter_map(|p| signert_kvittering(&p, nokkel)).find(|v| har_kopien(v, sha)).map(|v| Opphav { konto: v["konto"].as_str().map(str::to_string), aar: v["aar"].as_i64() })
    })
}

fn mappa_til(fil: &Path) -> PathBuf {
    fil.parent().filter(|m| !m.as_os_str().is_empty()).unwrap_or(Path::new(".")).to_path_buf()
}

fn kvitteringer(mappe: &Path) -> impl Iterator<Item = PathBuf> {
    fs::read_dir(mappe).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "json"))
}

/// En kopi lest med `les`.
pub struct Lest {
    pub aar: i64,
    /// Selskapet kopien gjelder, når lista den står i, sier det.
    pub selskap: Option<String>,
    /// Er kopien laget av eieren, så langt Ekorn kan se?
    pub sikkert_opphav: bool,
    pub funn: Vec<String>,
}

/// `ekorn les-kopi`: ser først om kopien står i en liste signert av eieren, låser den opp, og
/// sjekker hver fil mot låsen den inneholder og mot regnskapsmappa.
///
/// `signert_av` er den offentlige signeringsnøkkelen til den som laget kopien, når det er en
/// annen (regnskapsføreren leser eierens kopi). Er opphavet usikkert, får `godta` grunnen: bare
/// når den svarer ja, åpnes kopien. Med `til` pakkes filene ut i den nye mappa.
pub fn les(rot: &Path, oppsett: &Oppsett, fil: &Path, signert_av: Option<&str>, til: Option<&Path>, godta: &dyn Fn(&str) -> bool) -> Result<Lest, String> {
    let vist = fil.display();
    // Lest én gang: det som sjekkes, er det som låses opp.
    let kryptert = fs::read(fil).map_err(|e| tr!("Kunne ikke lese {fil}: {e}", fil = vist, e))?;
    let sha = lager::s3::sha256_hex(&kryptert);
    let egen = signering::nokkel(oppsett)?.map(|n| n.verifying_key());
    let nokkel = match signert_av {
        Some(n) => Some(signering::les_offentlig(n).ok_or_else(|| tr!("«{nokkel}» er ikke en offentlig signeringsnøkkel: den har 64 tegn, 0-9 og a-f. Eieren ser sin med ekorn lager signering. Kopien er ikke låst opp.", nokkel = crate::paa_en_linje(n, 80)))?),
        None => egen,
    };
    let opphav = nokkel.and_then(|n| finn_opphav(rot, &n, fil, &sha));
    let her = lager::konto(rot);
    // En annens kopi gjelder et annet selskap enn mappa du står i.
    let annet_selskap = signert_av.is_none() && opphav.as_ref().and_then(|o| o.konto.as_ref()).is_some_and(|k| *k != her && lager::har_orgnr(rot));
    let tvil = match &opphav {
        Some(o) if annet_selskap => Some(tr!("{fil} er en kopi for {selskap}, ikke for selskapet i denne mappa ({her}).", fil = vist, selskap = lager::selskap_i(o.konto.as_deref().unwrap_or_default()), her = lager::selskap_i(&her))),
        Some(_) => None,
        None => Some(ukjent_opphav(rot, oppsett, fil, &sha, nokkel.is_some(), signert_av.is_some())),
    };
    if let Some(t) = &tvil {
        if !godta(t) {
            return Err(tr!("{grunn} Kopien er ikke låst opp. Vet du hvor den kommer fra, kan du åpne den likevel: kjør ekorn les-kopi i en terminal, og svar ja.", grunn = t));
        }
    }
    let (laas, mut funn, data) = laas_opp(oppsett, fil, &kryptert)?;
    let aar = laas["aar"].as_i64().unwrap_or(0);
    let ventet = opphav.as_ref().and_then(|o| o.aar);
    if ventet.is_some_and(|v| v != aar) {
        funn.push(tr!("Kopien inneholder {aar}, men lista den står i, sier {ventet}.", aar, ventet = ventet.unwrap_or_default()));
    }
    if signert_av.is_none() && !annet_selskap {
        funn.extend(mot_mappa(rot, aar, &laas)?);
    }
    if let Some(til) = til {
        privat::ny_mappe(til)?;
        pakk_ut_data(&data, til)?;
    }
    Ok(Lest { aar, selskap: opphav.as_ref().and_then(|o| o.konto.as_deref()).map(lager::selskap_i), sikkert_opphav: tvil.is_none(), funn })
}

/// Hvorfor Ekorn ikke kan se hvem som laget kopien.
fn ukjent_opphav(rot: &Path, oppsett: &Oppsett, fil: &Path, sha: &str, har_nokkel: bool, en_annens: bool) -> String {
    let vist = fil.display();
    let mut t = if !har_nokkel {
        tr!("Signeringsnøkkelen din finnes ikke på denne maskinen, så Ekorn kan ikke se at kopien er din. Står den på gjenopprettingsarket, legg den i {sti}. Et ark fra Ekorn 1.5.0 kan mangle den.", sti = oppsett.mappe.join(signering::FIL).display())
    } else if en_annens {
        tr!("{fil} står ikke i noen liste signert med nøkkelen du oppga. Be eieren om kvitteringen eller lista som lå ved siden av kopien.", fil = vist)
    } else {
        tr!("{fil} står ikke i noen liste signert med din nøkkel, så Ekorn kan ikke se at du har laget den. Hvem som helst med den offentlige nøkkelen din kan lage en kopi som ser riktig ut.", fil = vist)
    };
    if let Some(k) = [rot.join(KVITTERINGER), mappa_til(fil)].iter().flat_map(|m| kvitteringer(m)).find(|p| les_json(p).is_some_and(|v| har_kopien(&v, sha))) {
        t = format!("{t} {}", tr!("Kopien står i kvitteringen {kvittering}, men den er ikke signert med nøkkelen. Slik var alle kvitteringer fra Ekorn 1.5.0. Den som kan skrive i mappa, kan ha laget den.", kvittering = k.display()));
    }
    t
}

/// Låser opp kopien i en midlertidig mappe: (låsen, funnene, det opplåste arkivet).
fn laas_opp(oppsett: &Oppsett, fil: &Path, kryptert: &[u8]) -> Result<(Value, Vec<String>, Vec<u8>), String> {
    let data = dekrypter_med(&oppsett.nokkel, kryptert)?;
    let tmp = privat::midlertidig()?;
    let mappe = pakk_ut_data(&data, tmp.path()).map_err(|e| if e.is_empty() { tr!("{fil} ser ikke ut som et sikret regnskapsår fra Ekorn.", fil = fil.display()) } else { e })?;
    let (laas, funn) = sjekk_mot_laasen(&mappe)?;
    Ok((laas, funn, data))
}

/// Er låsen i kopien den samme som i regnskapsmappa?
fn mot_mappa(rot: &Path, aar: i64, laas: &Value) -> Result<Option<String>, String> {
    let lokal = rot.join(aar.to_string()).join(LAASFIL);
    Ok((lokal.exists() && les_json(&lokal).as_ref() != Some(laas)).then(|| tr!("Låsen i kopien er ikke den samme som {aar}/{fil}.", aar, fil = LAASFIL)))
}

/// Som `les`, uten å spørre: en kopi med usikkert opphav låses ikke opp. Gir funnene.
pub fn kontroller(rot: &Path, oppsett: &Oppsett, fil: &Path) -> Result<Vec<String>, String> {
    les(rot, oppsett, fil, None, None, &|_| false).map(|l| l.funn)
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
    trygt::lag_mappe(rot, trygt::oppgitt(maal)).map_err(|e| tr!("Kunne ikke lage mappa {fil}: {e}", fil = maal.display(), e))?;
    trygt::skriv(rot, trygt::oppgitt(&ut), kryptert).map_err(|e| tr!("Kunne ikke skrive {fil}: {e}", fil = ut.display(), e))?;

    // En sikkerhetskopi som ikke er prøvd, er ikke en kopi.
    let lest_tilbake = if oppsett.nokkel.exists() {
        let (laas, mut funn, _) = laas_opp(oppsett, &ut, &fs::read(&ut).map_err(|e| e.to_string())?)?;
        funn.extend(mot_mappa(rot, aar.into(), &laas)?);
        if !funn.is_empty() {
            return Err(tr!("Kopien ble skrevet til {fil}, men kan ikke leses tilbake riktig. Ikke stol på den:\n  - {funn}", fil = ut.display(), funn = funn.join("\n  - ")));
        }
        true
    } else {
        false
    };
    let sha = sha256(&ut)?;
    let kvfil = rot.join(KVITTERINGER).join(format!("{aar}.json"));
    let signering = signering::nokkel_eller_ny(rot, oppsett)?;
    // Kopiene som er laget før, står i kvitteringen fortsatt, når den er signert av eieren.
    let mut kopier: Vec<Value> = signert_kvittering(&kvfil, &signering.verifying_key()).and_then(|v| v["kopier"].as_array().cloned()).unwrap_or_default();
    kopier.push(json!({"fil": ut.file_name().unwrap().to_string_lossy(), "sha256": sha, "sikret": i_dag}));
    let kvittering = json!({
        "aar": aar, "konto": lager::konto(rot), "sikret": i_dag, "fil": ut.file_name().unwrap().to_string_lossy(),
        "sha256": sha, "laas_sha256": sha256(&mappe.join(LAASFIL))?,
        "antall_filer": filer.len(), "mottakere": mottakere, "kopier": kopier,
    });
    let data = serde_json::to_string_pretty(&kvittering).unwrap() + "\n";
    let sig = lager::hex(&signering.sign(&kvitteringsmelding(data.as_bytes())).to_bytes()) + "\n";
    trygt::lag_mappe(rot, KVITTERINGER).map_err(|e| e.to_string())?;
    // Kvitteringen ligger også ved siden av kopien: på en ny maskin er den alt som finnes.
    for f in [kvfil, trygt::oppgitt(maal).join(format!("{aar}.tar.gz.age.json"))] {
        trygt::skriv(rot, &f, &data).and_then(|_| trygt::skriv(rot, f.with_extension("json.sig"), &sig)).map_err(|e| tr!("Kopien er laget: {kopi}. Men Ekorn kunne ikke skrive kvitteringen {fil}: {e}", kopi = ut.display(), fil = f.display(), e))?;
    }
    let (fil, antall) = (ut.display(), filer.len());
    let sikret = if mottakere.len() == 1 { tr!("Sikret: {fil} ({antall} filer, kryptert til 1 mottaker).", fil, antall) } else { tr!("Sikret: {fil} ({antall} filer, kryptert til {mottakere} mottakere).", fil, antall, mottakere = mottakere.len()) };
    Ok(if lest_tilbake { tr!("{sikret} Lest tilbake og kontrollert mot låsen.", sikret) } else { tr!("{sikret} Ikke lest tilbake: nøkkelen finnes ikke på denne maskinen.", sikret) })
}
