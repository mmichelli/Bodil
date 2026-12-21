//! Oppslag i gjeldende lov og forskrift fra Lovdatas åpne data (NLOD). Filene ligger i
//! `.lovdata/` i mappa, og hentes med `hent`. Teksten er lov og forskrift, ikke en tolkning.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::{tr, trygt};

pub const API: &str = "https://api.lovdata.no/v1/publicData/get/";
pub const DATASETT: [&str; 2] = ["gjeldende-lover", "gjeldende-sentrale-forskrifter"];

/// Regelverket den låste modellen bygger på: (navn, kortnavn, datasett, fil).
pub const LOVER: [(&str, &str, &str, &str); 6] = [
    ("bokføringsloven", "bokfl", "gjeldende-lover", "nl/nl-20041119-073.xml"),
    ("bokføringsforskriften", "bokff", "gjeldende-sentrale-forskrifter", "sf/sf-20041201-1558.xml"),
    ("regnskapsloven", "rskl", "gjeldende-lover", "nl/nl-19980717-056.xml"),
    ("aksjeloven", "asl", "gjeldende-lover", "nl/nl-19970613-044.xml"),
    ("skatteloven", "sktl", "gjeldende-lover", "nl/nl-19990326-014.xml"),
    ("skatteforvaltningsloven", "sktfvl", "gjeldende-lover", "nl/nl-20160527-014.xml"),
];

pub fn lager(rot: &Path) -> PathBuf {
    rot.join(".lovdata")
}

/// (navn, fila i lageret) for et navn, et kortnavn eller starten av et navn.
pub fn finn_lov(rot: &Path, navn: &str) -> Result<(&'static str, PathBuf), String> {
    // Uten æ, ø og å på tastaturet skrives «bokforingsloven» eller «bokfoeringsloven».
    let ascii = |s: &str| s.replace("æ", "ae").replace("ø", "o").replace("å", "a");
    let lik = |a: &str, b: &str| a == b || ascii(a) == ascii(b) || ascii(a) == ascii(&b.replace("oe", "ø").replace("aa", "å").replace("ae", "æ"));
    let n = navn.trim().to_lowercase();
    let n = LOVER.iter().find(|l| l.1 == n).map(|l| l.0.to_string()).unwrap_or(n);
    let n = LOVER.iter().find(|l| lik(l.0, &n)).map(|l| l.0.to_string()).unwrap_or(n);
    let mut treff: Vec<_> = LOVER.iter().filter(|l| l.0 == n).collect();
    if treff.is_empty() {
        treff = LOVER.iter().filter(|l| l.0.starts_with(&n)).collect();
    }
    match treff.as_slice() {
        [l] => Ok((l.0, lager(rot).join(l.2).join(l.3))),
        _ => Err(tr!("Kjenner ikke loven «{navn}». Velg blant: {lover} (eller kortnavnene {kort}).", navn, lover = LOVER.map(|l| l.0).join(", "), kort = LOVER.map(|l| l.1).join(", "))),
    }
}

/// En lov lest fra fila: tittel, paragrafene i rekkefølge («§8-1» -> tekst) og nøkkelopplysninger.
pub struct Lov {
    pub tittel: String,
    pub paragrafer: Vec<(String, String)>,
    pub meta: BTreeMap<String, String>,
}

fn uten_entiteter(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut ut = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        ut.push_str(&rest[..i]);
        rest = &rest[i..];
        let slutt = rest[..rest.len().min(12)].find(';');
        let tegn = slutt.and_then(|j| match &rest[1..j] {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            "nbsp" => Some('\u{a0}'),
            e if e.starts_with("#x") || e.starts_with("#X") => u32::from_str_radix(&e[2..], 16).ok().and_then(char::from_u32),
            e if e.starts_with('#') => e[1..].parse().ok().and_then(char::from_u32),
            _ => None,
        });
        match (tegn, slutt) {
            (Some(c), Some(j)) => {
                ut.push(c);
                rest = &rest[j + 1..];
            }
            _ => {
                ut.push('&');
                rest = &rest[1..];
            }
        }
    }
    ut.push_str(rest);
    ut
}

fn attributt(tagg: &str, navn: &str) -> Option<String> {
    let nokkel = format!("{navn}=\"");
    let mut fra = 0;
    while let Some(i) = tagg[fra..].find(&nokkel) {
        let start = fra + i;
        // «data-name» skal ikke treffe inne i «x-data-name».
        if start == 0 || tagg.as_bytes()[start - 1].is_ascii_whitespace() {
            let verdi = &tagg[start + nokkel.len()..];
            return verdi.find('"').map(|j| uten_entiteter(&verdi[..j]));
        }
        fra = start + nokkel.len();
    }
    None
}

/// Slår sammen blanke tegn slik at teksten kan leses i en terminal.
fn rydd(biter: &str) -> String {
    let mut flat = String::with_capacity(biter.len());
    let mut forrige_blank = false;
    for c in biter.chars() {
        if c == ' ' || c == '\t' || c == '\u{a0}' {
            if !forrige_blank {
                flat.push(' ');
            }
            forrige_blank = true;
        } else {
            flat.push(c);
            forrige_blank = false;
        }
    }
    // Linjeskift, blanke, linjeskift (og mer) blir ett blankt avsnittsskille.
    let mut ut = String::with_capacity(flat.len());
    let tegn: Vec<char> = flat.chars().collect();
    let mut i = 0;
    while i < tegn.len() {
        if tegn[i] == '\n' {
            let mut j = i + 1;
            let mut flere = false;
            let mut siste_linjeskift = i;
            while j < tegn.len() && tegn[j].is_whitespace() {
                if tegn[j] == '\n' {
                    flere = true;
                    siste_linjeskift = j;
                }
                j += 1;
            }
            if flere {
                ut.push_str("\n\n");
                // Blanke etter det siste linjeskiftet hører til teksten som følger (innrykk).
                i = if j == tegn.len() { j } else { siste_linjeskift + 1 };
                // Python-uttrykket `\n\s*\n\s*` spiser også innrykket.
                i = j.max(i);
                continue;
            }
        }
        ut.push(tegn[i]);
        i += 1;
    }
    ut.trim().to_string()
}

/// Plukker ut teksten i hver `<article class="legalArticle" data-name="§...">`.
pub fn les(raa: &str) -> Lov {
    let mut paragrafer: Vec<(String, String)> = Vec::new();
    let mut naa: Option<usize> = None;
    let mut dybde = 0;
    let mut tittel = String::new();
    let mut i_tittel = false;
    let mut rest = raa;
    while !rest.is_empty() {
        let Some(start) = rest.find('<') else {
            if let Some(n) = naa {
                paragrafer[n].1.push_str(&uten_entiteter(rest));
            }
            break;
        };
        let tekst = &rest[..start];
        if !tekst.is_empty() {
            if i_tittel {
                tittel.push_str(&uten_entiteter(tekst));
            }
            if let Some(n) = naa {
                paragrafer[n].1.push_str(&uten_entiteter(tekst));
            }
        }
        let Some(slutt) = rest[start..].find('>') else { break };
        let tagg = &rest[start + 1..start + slutt];
        rest = &rest[start + slutt + 1..];
        let lukker = tagg.starts_with('/');
        let navn: String = tagg.trim_start_matches('/').chars().take_while(|c| c.is_ascii_alphanumeric()).collect::<String>().to_lowercase();
        if lukker {
            match navn.as_str() {
                "title" => i_tittel = false,
                "article" if naa.is_some() => {
                    if dybde == 0 {
                        naa = None;
                    } else {
                        dybde -= 1;
                    }
                }
                "h2" | "h3" => {
                    if let Some(n) = naa {
                        paragrafer[n].1.push('\n');
                    }
                }
                _ => {}
            }
            continue;
        }
        match (navn.as_str(), naa) {
            ("title", _) => i_tittel = true,
            ("article", None) => {
                if attributt(tagg, "class").is_some_and(|c| c.contains("legalArticle")) {
                    let nokkel = attributt(tagg, "data-name").unwrap_or_default().replace(' ', "");
                    // Samme nøkkel to ganger: den siste gjelder, som i en ordbok.
                    paragrafer.retain(|(k, _)| *k != nokkel);
                    paragrafer.push((nokkel, String::new()));
                    naa = Some(paragrafer.len() - 1);
                    dybde = 0;
                }
            }
            ("article", Some(n)) => {
                dybde += 1;
                let b = &mut paragrafer[n].1;
                // Ikke rett etter et listepunkt.
                let etter_punkt = b.rfind("\n  ").is_some_and(|p| !b[p + 3..].contains('\n') && b[p + 3..].trim_end().chars().all(|c| !c.is_whitespace()) && b.ends_with(' '));
                if !etter_punkt {
                    b.push_str("\n\n");
                }
            }
            ("li", Some(n)) => {
                let merke = attributt(tagg, "data-name").filter(|m| !m.is_empty()).unwrap_or_else(|| "-".into());
                paragrafer[n].1.push_str(&format!("\n  {merke} "));
            }
            ("h2" | "h3" | "br" | "tr", Some(n)) => paragrafer[n].1.push('\n'),
            _ => {}
        }
    }
    let mut meta = BTreeMap::new();
    for nokkel in ["legacyID", "lastChangeInForce", "refid"] {
        let merke = format!("<dd class=\"{nokkel}\"");
        if let Some(verdi) = raa.find(&format!("<dt class=\"{nokkel}\">")).and_then(|i| raa[i..].find(&merke).map(|j| &raa[i + j..])).and_then(|r| r.find('>').map(|k| &r[k + 1..])).and_then(|r| r.find("</dd>").map(|k| &r[..k])) {
            let mut ren = String::new();
            let mut inne = false;
            for c in verdi.chars() {
                match c {
                    '<' => inne = true,
                    '>' => inne = false,
                    c if !inne => ren.push(c),
                    _ => {}
                }
            }
            meta.insert(nokkel.to_string(), uten_entiteter(&ren).trim().to_string());
        }
    }
    Lov { tittel: tittel.trim().to_string(), paragrafer: paragrafer.into_iter().map(|(k, v)| (k, rydd(&v))).collect(), meta }
}

fn les_fil(rot: &Path, sti: &Path) -> Result<Lov, String> {
    let raa = trygt::les(rot, sti).map_err(|_| tr!("Fant ikke {fil}. Hent lovteksten med: ekorn lov --oppdater", fil = sti.strip_prefix(rot).unwrap_or(sti).display()))?;
    Ok(les(&raa))
}

fn hentet_dato(rot: &Path, sti: &Path) -> String {
    sti.parent().and_then(Path::parent).map(|m| m.join("HENTET")).and_then(|m| trygt::les(rot, m).ok()).map(|t| t.trim().to_string()).unwrap_or_else(|| tr!("ukjent dato"))
}

/// Teksten til én paragraf, med hvor den er hentet fra og når.
pub fn vis(rot: &Path, lov: &str, paragraf: &str) -> Result<String, String> {
    let (navn, sti) = finn_lov(rot, lov)?;
    let l = les_fil(rot, &sti)?;
    let nokkel = format!("§{}", paragraf.replace(['§', ' '], ""));
    let Some((_, tekst)) = l.paragrafer.iter().find(|(k, _)| *k == nokkel) else {
        let like: Vec<&str> = l.paragrafer.iter().map(|(k, _)| k.as_str()).filter(|k| k.starts_with(&nokkel)).take(8).collect();
        return Err(if like.is_empty() { tr!("Fant ikke {paragraf} i {lov}.", paragraf = nokkel, lov = navn) } else { tr!("Fant ikke {paragraf} i {lov}. Mente du {forslag}?", paragraf = nokkel, lov = navn, forslag = like.join(", ")) });
    };
    let m = |k: &str| l.meta.get(k).cloned();
    // Lovteksten selv er alltid bokmål fra Lovdata. Bare linja om hvor den er hentet fra oversettes.
    let kilde = tr!("{id}, siste endring i kraft {endret}. Hentet fra Lovdata {hentet}.", id = m("legacyID").unwrap_or_default(), endret = m("lastChangeInForce").unwrap_or_else(|| tr!("ukjent")), hentet = hentet_dato(rot, &sti));
    Ok(format!("{}\n{kilde}\nhttps://lovdata.no/{}/{nokkel}\n\n{tekst}\n", l.tittel, m("refid").unwrap_or_default()))
}

/// Paragrafene som nevner et ord, med et utdrag rundt første treff.
pub fn sok(rot: &Path, ord: &str, lov: Option<&str>) -> Result<String, String> {
    let lover: Vec<&str> = match lov {
        Some(l) => vec![finn_lov(rot, l)?.0],
        None => LOVER.map(|l| l.0).to_vec(),
    };
    let nal = ord.to_lowercase();
    let (mut ut, mut antall) = (String::new(), 0);
    for navn in lover {
        let l = les_fil(rot, &finn_lov(rot, navn)?.1)?;
        for (_, t) in &l.paragrafer {
            let tegn: Vec<char> = t.chars().collect();
            let smaa: Vec<char> = t.to_lowercase().chars().collect();
            let let_etter: Vec<char> = nal.chars().collect();
            // Små bokstaver kan endre lengden for enkelte tegn: da søkes det i originalen.
            let hoy = if smaa.len() == tegn.len() { &smaa } else { &tegn };
            let Some(pos) = hoy.windows(let_etter.len().max(1)).position(|v| v == let_etter.as_slice()) else { continue };
            antall += 1;
            let start = pos.saturating_sub(70);
            let slutt = (pos + let_etter.len() + 110).min(tegn.len());
            let utdrag: String = tegn[start..slutt].iter().collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ");
            let overskrift: String = t.lines().next().unwrap_or("").chars().take(70).collect();
            ut += &format!("{navn} {overskrift}\n    ...{utdrag}...\n\n");
        }
    }
    let antall = if antall == 1 { tr!("1 paragraf nevner «{ord}».", ord) } else { tr!("{antall} paragrafer nevner «{ord}».", antall, ord) };
    Ok(format!("{ut}{antall}\n"))
}

pub fn liste() -> String {
    LOVER.iter().map(|(navn, kort, _, fil)| format!("  {navn:26} {kort:8} {fil}\n")).collect()
}

/// Pakker ut de lovene Ekorn bruker fra et nedlastet arkiv (`.tar.bz2`) til lageret.
/// Bare filene i `LOVER` skrives, så et arkiv kan ikke legge filer andre steder.
pub fn pakk_ut(rot: &Path, datasett: &str, arkiv: &[u8], i_dag: &str) -> Result<usize, String> {
    pakk_ut_med_grense(rot, datasett, arkiv, i_dag, MAKS_LOV)
}

/// Største lov Ekorn pakker ut. Den største (skatteloven) er noen få megabyte.
const MAKS_LOV: u64 = 64 << 20;
/// Største arkiv Ekorn laster ned. Alle datasettene til sammen er ca. 100 MB.
const MAKS_ARKIV: u64 = 256 << 20;

fn pakk_ut_med_grense(rot: &Path, datasett: &str, arkiv: &[u8], i_dag: &str, grense: u64) -> Result<usize, String> {
    let mappe = lager(rot).join(datasett);
    let mut tar = tar::Archive::new(bzip2::read::BzDecoder::new(arkiv));
    let mut antall = 0;
    for post in tar.entries().map_err(|e| tr!("{datasett}: arkivet kan ikke leses ({e}).", datasett, e))? {
        let mut post = post.map_err(|e| tr!("{datasett}: arkivet kan ikke leses ({e}).", datasett, e))?;
        let sti = post.path().map_err(|e| e.to_string())?.to_string_lossy().trim_start_matches("./").to_string();
        if let Some(l) = LOVER.iter().find(|l| l.2 == datasett && l.3 == sti) {
            let mut innhold = Vec::new();
            std::io::Read::read_to_end(&mut std::io::Read::take(&mut post, grense + 1), &mut innhold).map_err(|e| format!("{sti}: {e}"))?;
            if innhold.len() as u64 > grense {
                return Err(tr!("{datasett}: {sti} i arkivet er større enn {mb} MB, og pakkes ikke ut. Ingenting er oppdatert.", datasett, sti, mb = grense >> 20));
            }
            let ut = mappe.join(l.3);
            trygt::lag_mappe(rot, ut.parent().unwrap_or(&mappe)).map_err(|e| e.to_string())?;
            trygt::skriv(rot, &ut, innhold).map_err(|e| format!("{}: {e}", ut.display()))?;
            antall += 1;
        }
    }
    if antall == 0 {
        return Err(tr!("{datasett}: fant ingen av lovene i arkivet. Ingenting er oppdatert.", datasett));
    }
    trygt::skriv(rot, mappe.join("HENTET"), i_dag).map_err(|e| e.to_string())?;
    Ok(antall)
}

/// Datasettene som mangler i lageret (alle når `tving`).
pub fn mangler(rot: &Path, tving: bool) -> Vec<&'static str> {
    DATASETT.into_iter().filter(|d| tving || LOVER.iter().filter(|l| l.2 == *d).any(|l| !lager(rot).join(l.2).join(l.3).exists())).collect()
}

/// Henter datasettene som mangler (alle når `tving`) fra Lovdatas åpne API. Det eneste som
/// sendes er forespørselen om de offentlige arkivene: ingenting om selskapet.
pub fn hent(rot: &Path, tving: bool, i_dag: &str, si_fra: impl FnMut(&str)) -> Result<(), String> {
    hent_med(rot, tving, i_dag, si_fra, |url| {
        use std::time::Duration;
        let agent: ureq::Agent = ureq::Agent::config_builder().timeout_connect(Some(Duration::from_secs(30))).timeout_recv_response(Some(Duration::from_secs(60))).timeout_recv_body(Some(Duration::from_secs(15 * 60))).build().into();
        let mut svar = agent.get(url).call().map_err(|e| e.to_string())?;
        svar.body_mut().with_config().limit(MAKS_ARKIV).read_to_vec().map_err(|e| e.to_string())
    })
}

/// Som [`hent`], med nedlastingen som et argument (for testene).
pub fn hent_med(rot: &Path, tving: bool, i_dag: &str, mut si_fra: impl FnMut(&str), mut last_ned: impl FnMut(&str) -> Result<Vec<u8>, String>) -> Result<(), String> {
    let mangler = mangler(rot, tving);
    if mangler.is_empty() {
        return Ok(());
    }
    // Størrelsen sies én gang, før noe lastes ned.
    si_fra(&tr!("Lovteksten hentes fra Lovdata (åpne data). Det er ca. 100 MB i alt, og kan ta litt tid."));
    for datasett in mangler {
        let url = format!("{API}{datasett}.tar.bz2");
        si_fra(&tr!("Henter {datasett} ...", datasett));
        let arkiv = last_ned(&url).map_err(|e| tr!("Fikk ikke hentet {datasett} fra api.lovdata.no: {e}. Lovteksten kan også leses på lovdata.no.", datasett, e))?;
        pakk_ut(rot, datasett, &arkiv, i_dag)?;
    }
    Ok(())
}

#[cfg(test)]
mod tester {
    #[test]
    fn en_for_stor_fil_i_arkivet_pakkes_ikke_ut() {
        let t = tempfile::tempdir().unwrap();
        let mut tarfil = tar::Builder::new(Vec::new());
        let innhold = vec![b'x'; 100];
        let mut h = tar::Header::new_gnu();
        h.set_size(innhold.len() as u64);
        h.set_mode(0o644);
        h.set_path("nl/nl-19970613-044.xml").unwrap();
        h.set_cksum();
        tarfil.append(&h, innhold.as_slice()).unwrap();
        let mut bz = bzip2::write::BzEncoder::new(Vec::new(), bzip2::Compression::fast());
        std::io::Write::write_all(&mut bz, &tarfil.into_inner().unwrap()).unwrap();
        let arkiv = bz.finish().unwrap();
        let e = super::pakk_ut_med_grense(t.path(), "gjeldende-lover", &arkiv, "2026-12-18", 99).unwrap_err();
        assert!(e.contains("større enn"), "{e}");
        assert!(!super::lager(t.path()).join("gjeldende-lover/nl/nl-19970613-044.xml").exists());
        assert_eq!(super::pakk_ut_med_grense(t.path(), "gjeldende-lover", &arkiv, "2026-12-18", 100).unwrap(), 1);
    }
}
