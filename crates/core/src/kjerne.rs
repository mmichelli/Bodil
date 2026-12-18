//! Hvor står hvert regnskapsår, og hva er neste steg og neste frist?

use std::path::Path;

use chrono::{Datelike, NaiveDate};

use crate::{laas, saft, sikre, spes, spor};

pub struct Steg {
    pub navn: &'static str,
    pub ferdig: bool,
}

pub struct Aar {
    pub aar: i32,
    pub steg: Vec<Steg>,
    pub neste: Option<String>,
    pub foert: bool,
    pub laast: bool,
    pub sikret: bool,
}

/// (navn, fila som viser at steget er gjort, hva du gjør for å komme dit)
const STEG: [(&str, &str, &str); 5] = [
    ("Bankeksport", "bankeksport.csv", "Last ned årets transaksjoner fra banken til {aar}/bankeksport.csv."),
    ("Ført", "regnskap.md", "Før regnskapet for {aar} (bodil foer {aar}, eller knappen i appen)."),
    ("Kontrollert", "spesifikasjoner.md", "Kontroller regnskapet mot bokføringsmodellen (bodil sjekk {aar}, eller knappen i appen)."),
    ("Protokoll", "protokoll.md", "Lag protokoll for generalforsamlingen."),
    ("Klar for Wenche", "config.yaml", "Lag config.yaml for Wenche, og send inn."),
];

pub fn status(rot: &Path, aar: i32) -> Aar {
    let mappe = rot.join(aar.to_string());
    let laast = laas::er_laast(rot, aar);
    let sikret = sikre::er_sikret(rot, aar);
    let mut steg: Vec<Steg> = STEG
        .iter()
        .map(|(navn, fil, _)| Steg { navn, ferdig: mappe.join(fil).exists() || (laast && *fil == "bankeksport.csv") })
        .collect();
    let neste = if laast {
        (!sikret).then(|| "Sikre en kryptert kopi i en mappe utenfor denne maskinen.".to_string())
    } else {
        Some(match steg.iter().position(|s| !s.ferdig) {
            Some(i) => STEG[i].2.replace("{aar}", &aar.to_string()),
            None => "Lås året når innsendingen er bekreftet.".to_string(),
        })
    };
    steg.push(Steg { navn: "Låst", ferdig: laast });
    steg.push(Steg { navn: "Sikret", ferdig: sikret });
    Aar { aar, steg, neste, foert: mappe.join("regnskap.md").exists(), laast, sikret }
}

pub struct Frist {
    pub dato: NaiveDate,
    pub dager: i64,
    pub navn: &'static str,
    pub for_aar: i32,
}

/// Årshjulet for et passivt holdingselskap med kalenderår som regnskapsår.
const AARSHJUL: [(u32, u32, &str); 5] = [
    (1, 2, "Start årsoppgjøret"),
    (1, 31, "Aksjonærregisteroppgaven (RF-1086)"),
    (5, 31, "Skattemeldingen for AS"),
    (6, 30, "Ordinær generalforsamling"),
    (7, 31, "Årsregnskapet til Regnskapsregisteret"),
];

pub fn frister(i_dag: NaiveDate) -> Vec<Frist> {
    let mut ut: Vec<Frist> = AARSHJUL
        .iter()
        .map(|(mnd, dag, navn)| {
            let mut dato = NaiveDate::from_ymd_opt(i_dag.year(), *mnd, *dag).unwrap();
            if dato < i_dag {
                dato = NaiveDate::from_ymd_opt(i_dag.year() + 1, *mnd, *dag).unwrap();
            }
            Frist { dato, dager: (dato - i_dag).num_days(), navn, for_aar: dato.year() - 1 }
        })
        .collect();
    ut.sort_by_key(|f| f.dato);
    ut
}

/// Selskapsnavnet fra `selskap.yaml`, uten å lese resten (fila har fødselsnummer).
pub fn selskapsnavn(rot: &Path) -> Option<String> {
    let tekst = std::fs::read_to_string(rot.join("selskap.yaml")).ok()?;
    tekst.lines().find_map(|l| {
        let l = l.trim();
        let v = l.strip_prefix("navn:")?.split('#').next()?.trim().trim_matches(['"', '\'']).to_string();
        (!v.is_empty()).then_some(v)
    })
}

/// Resultatet av å kontrollere et regnskapsår.
pub struct Kontroll {
    /// Det som ble gjort, og merknader.
    pub linjer: Vec<String>,
    /// Tomt hvis året stemmer.
    pub avvik: Vec<String>,
    /// Filene som ble skrevet.
    pub filer: Vec<std::path::PathBuf>,
}

/// Kjører `<år>/regnskap.md` gjennom bokføringsmodellen. Stemmer alt, skrives
/// `<år>/spesifikasjoner.md` og `<år>/saf-t.xml`. Et låst år får aldri nye filer.
/// `Err` betyr at kontrollen ikke kunne kjøres.
pub fn kontroller_aar(rot: &Path, aar: i32, i_dag: &str) -> Result<Kontroll, String> {
    let mappe = rot.join(aar.to_string());
    let regnskap = std::fs::read_to_string(mappe.join("regnskap.md")).map_err(|_| format!("Fant ikke {aar}/regnskap.md. Før regnskapet først."))?;
    let selskap = match std::fs::read_to_string(rot.join("selskap.yaml")) {
        Ok(t) => Some(spor::Selskap::les(&t)?),
        Err(_) => None,
    };
    let s = spor::sjekk(&regnskap, selskap.as_ref())?;
    if s.aar != aar {
        return Err(format!("{aar}/regnskap.md gjelder {}, ikke {aar}.", s.aar));
    }
    let mut linjer: Vec<String> = s.merknader.iter().map(|m| format!("Merk: {m}")).collect();
    let mut avvik = s.avvik.clone();
    let mut filer = Vec::new();
    avvik.extend(laas::kontroller(rot, false).0.into_iter().map(|f| format!("Låst år er endret: {f}")));
    if laas::er_laast(rot, aar) {
        linjer.push(format!("{aar} er låst: spesifikasjoner og SAF-T skrives ikke på nytt."));
    } else if avvik.is_empty() {
        let mut skriv = |navn: &str, innhold: String| {
            filer.push(mappe.join(navn));
            std::fs::write(mappe.join(navn), innhold).map_err(|e| format!("{aar}/{navn}: {e}"))
        };
        skriv("spesifikasjoner.md", spes::bygg(&s)?)?;
        linjer.push(format!("Spesifikasjoner: skrevet til {aar}/spesifikasjoner.md."));
        match &selskap {
            None => linjer.push("SAF-T: ikke skrevet, fant ikke selskap.yaml.".into()),
            Some(sel) => {
                let versjon = saft::versjon_for(aar);
                skriv("saf-t.xml", saft::bygg(&s, sel, versjon, i_dag)?)?;
                linjer.push(format!("SAF-T {versjon}: skrevet til {aar}/saf-t.xml."));
            }
        }
    }
    if avvik.is_empty() {
        linjer.push(format!("OK: {} hendelser i {aar} er ført etter modellen, og tallene i regnskap.md stemmer.", s.spor.len()));
    }
    Ok(Kontroll { linjer, avvik, filer })
}

/// Skriver filene til myndighetene fra `<år>/config.yaml` til `<år>/innsending/` (eller
/// `til`). Ingenting sendes. Hvert dokument kontrolleres for seg: feil i ett stopper bare
/// det, og gamle filer for et dokument fjernes alltid, så en utdatert fil ikke blir liggende.
/// Aksjonærregisterfilene inneholder fødselsnummer og er unntatt fra git i `.gitignore`.
///
/// Skattemeldingen kontrolleres alltid, men filene skrives bare når `partsnummer` er
/// oppgitt: det er Skatteetatens nummer for selskapet, og står i den forhåndsutfylte
/// skattemeldingen.
pub fn skriv_innsending(rot: &Path, aar: i32, til: Option<&Path>, partsnummer: Option<u64>, i_dag: &str) -> Result<Kontroll, String> {
    use crate::innsending::{aarsregnskap, aksjonaerregister, config, skattemelding};
    let yaml = std::fs::read_to_string(rot.join(aar.to_string()).join("config.yaml")).map_err(|_| format!("Fant ikke {aar}/config.yaml."))?;
    let i_config = config::les_regnskapsaar(&yaml).map_err(|e| format!("{aar}/config.yaml kan ikke leses: {e}"))?;
    if i_config != aar {
        return Err(format!("{aar}/config.yaml gjelder {i_config}, ikke {aar}."));
    }
    if til.is_none() && laas::er_laast(rot, aar) {
        return Err(format!("{aar} er låst, så det skrives ikke nye filer i årsmappa. Oppgi --til <mappe> for å skrive dem et annet sted."));
    }
    let (mappe, vist) = match til {
        Some(m) => (m.to_path_buf(), m.display().to_string()),
        None => (rot.join(aar.to_string()).join("innsending"), format!("{aar}/innsending")),
    };
    std::fs::create_dir_all(&mappe).map_err(|e| format!("{vist}: {e}"))?;
    let (mut linjer, mut avvik, mut skrevet) = (Vec::new(), Vec::new(), Vec::new());

    let mut merknader = Vec::new();
    let skatt = skattemelding::bygg(&yaml, partsnummer.unwrap_or(0), None, false).map(|b| {
        let kr = |v: f64| crate::regnskap::kr((v.round_ties_even() as i64) * 100);
        let (foert, beregnet) = (config::les_aarsregnskap(&yaml).map(|r| r.resultat.skattekostnad).unwrap_or(0.0), b.beregning.beregnet_skatt);
        merknader.push(format!("Skattemelding: kontrollert. Beregnet skatt {}, ført skattekostnad {}.", kr(beregnet), kr(foert)));
        if foert.round_ties_even() != beregnet.round_ties_even() {
            merknader.push(format!("Merk: ført skattekostnad er {}, mens beregningen gir {}. Kontroller tallet med regnskapsfører. Beregningen dekker ikke utsatt skatt.", kr(foert), kr(beregnet)));
        }
        let base = format!("skattemelding_{aar}_{}", config::les_aarsregnskap(&yaml).map(|r| r.selskap.org_nummer).unwrap_or_default());
        vec![(format!("{base}_skattemelding.xml"), b.skattemelding), (format!("{base}_naeringsspesifikasjon.xml"), b.naeringsspesifikasjon), (format!("{base}_konvolutt.xml"), b.konvolutt)]
    });

    let mut dokument = |navn: &str, prefiks: &str, resultat: Result<Vec<(String, String)>, Vec<String>>| -> Result<(), String> {
        for fil in std::fs::read_dir(&mappe).map_err(|e| format!("{vist}: {e}"))?.flatten() {
            let n = fil.file_name().to_string_lossy().into_owned();
            if n.starts_with(prefiks) && n.ends_with(".xml") {
                std::fs::remove_file(fil.path()).map_err(|e| format!("{vist}/{n}: {e}"))?;
            }
        }
        match resultat {
            Ok(filer) if filer.is_empty() => {}
            Ok(filer) => {
                for (filnavn, innhold) in &filer {
                    std::fs::write(mappe.join(filnavn), innhold).map_err(|e| format!("{vist}/{filnavn}: {e}"))?;
                    skrevet.push(mappe.join(filnavn));
                }
                linjer.push(format!("{navn}: {} filer skrevet til {vist}.", filer.len()));
            }
            Err(feil) => {
                linjer.push(format!("{navn}: {} feil, ingen filer skrevet:", feil.len()));
                linjer.extend(feil.iter().map(|f| format!("  - {f}")));
                avvik.extend(feil);
            }
        }
        Ok(())
    };

    let uleselig = |e: config::KonfigFeil| vec![format!("config.yaml kan ikke leses: {e}")];
    dokument(
        "Årsregnskap",
        "aarsregnskap_",
        config::les_aarsregnskap(&yaml).map_err(uleselig).and_then(|r| {
            let feil = aarsregnskap::valider(&r);
            if feil.is_empty() { Ok(aarsregnskap::bygg_filer(&r, i_dag, &mut aarsregnskap::ny_rad_id)) } else { Err(feil) }
        }),
    )?;
    dokument("Aksjonærregisteroppgave", "aksjonaerregister_", config::les_aksjonaerregisteroppgave(&yaml).map_err(uleselig).and_then(|o| aksjonaerregister::bygg_filer(&o)))?;
    dokument("Skattemelding", "skattemelding_", skatt.map(|filer| if partsnummer.is_some() { filer } else { Vec::new() }))?;
    linjer.extend(merknader);
    if partsnummer.is_none() && avvik.is_empty() {
        linjer.push("Skattemeldingens filer skrives når partsnummeret fra Skatteetaten er oppgitt (--partsnummer).".into());
    }
    linjer.push("Ingenting er sendt.".into());
    Ok(Kontroll { linjer, avvik, filer: skrevet })
}

/// Fila med svarene i veiviseren.
pub const SVARFIL: &str = "svar.yaml";
const VEIVISERMERKE: &str = "Ført med Bodils veiviser";

/// Leser det veiviseren trenger for året: `selskap.yaml`, `<år>/bankeksport.csv`,
/// fjorårets `regnskap.md` når det finnes, og svarene som er gitt så langt.
pub fn veiviser_grunnlag(rot: &Path, aar: i32) -> Result<crate::veiviser::Grunnlag, String> {
    if laas::er_laast(rot, aar) {
        return Err(format!("{aar} er låst og kan ikke føres på nytt. En feil i et låst år rettes med et bilag i det åpne året."));
    }
    veiviser_les(rot, aar)
}

/// Som [`veiviser_grunnlag`], men også for et låst år: bare lesing.
pub fn veiviser_les(rot: &Path, aar: i32) -> Result<crate::veiviser::Grunnlag, String> {
    use crate::veiviser::{les_bankeksport, Grunnlag, Svarliste};
    let selskap = std::fs::read_to_string(rot.join("selskap.yaml")).map_err(|_| {
        if rot.join("selskap.example.yaml").exists() {
            "Fant ikke selskap.yaml. Kopier selskap.example.yaml til selskap.yaml og fyll inn selskapets opplysninger først.".to_string()
        } else {
            "Fant ikke selskap.yaml i denne mappa.".to_string()
        }
    })?;
    let selskap = spor::Selskap::les(&selskap)?;
    let mappe = rot.join(aar.to_string());
    let bank = std::fs::read_to_string(mappe.join("bankeksport.csv")).map_err(|_| format!("Fant ikke {aar}/bankeksport.csv. Last ned årets transaksjoner fra banken som CSV med kolonnene dato, beskrivelse og belop, og legg fila der."))?;
    let bank = les_bankeksport(&bank, aar)?;
    let fjor_md = std::fs::read_to_string(rot.join((aar - 1).to_string()).join("regnskap.md")).ok();
    let svar = match std::fs::read_to_string(mappe.join(SVARFIL)) {
        Ok(t) => Svarliste::fra_yaml(&t).map_err(|e| format!("{aar}/{SVARFIL}: {e}"))?,
        Err(_) => Svarliste::default(),
    };
    Ok(Grunnlag { aar, selskap, bank, fjor_md, svar })
}

/// Lagrer svarene i `<år>/svar.yaml`.
pub fn veiviser_lagre(rot: &Path, aar: i32, svar: &crate::veiviser::Svarliste) -> Result<(), String> {
    if laas::er_laast(rot, aar) {
        return Err(format!("{aar} er låst."));
    }
    std::fs::write(rot.join(aar.to_string()).join(SVARFIL), svar.til_yaml(aar)).map_err(|e| format!("{aar}/{SVARFIL}: {e}"))
}

/// Utfallet av et svar i veiviseren.
#[derive(Debug)]
pub enum Svarutfall {
    /// Svaret er lagret. Veiviseren slik den står etterpå.
    Lagret(crate::veiviser::Veiviser),
    /// Svaret kunne ikke brukes, og ingenting er lagret. Grunnen, til brukeren.
    Avvist(String),
}

/// Veiviseren slik den står nå, lest fra disk.
pub fn veiviser_naa(rot: &Path, aar: i32) -> Result<crate::veiviser::Veiviser, String> {
    crate::veiviser::kjor(&veiviser_grunnlag(rot, aar)?)
}

/// Svarer på spørsmålet `s`. Svaret lagres bare når veiviseren kan bruke det: et beløp
/// som ikke er et tall, en saldo som ikke stemmer eller et sperret valg avvises, og
/// `svar.yaml` står da urørt.
pub fn veiviser_svar(rot: &Path, aar: i32, s: &crate::veiviser::Spoersmaal, valg: &str, felt: &[(&str, &str)]) -> Result<Svarutfall, String> {
    let mut g = veiviser_grunnlag(rot, aar)?;
    match s.valg.iter().find(|v| v.id == valg) {
        None => return Ok(Svarutfall::Avvist("Det er ikke et av valgene.".into())),
        Some(v) => {
            if let Some(grunn) = &v.sperret {
                return Ok(Svarutfall::Avvist(grunn.clone()));
            }
        }
    }
    g.svar.legg_til(crate::veiviser::Svar::ny(s, valg, felt));
    let etter = crate::veiviser::kjor(&g)?;
    if let Some(feil) = etter.neste.as_ref().filter(|n| n.id == s.id).and_then(|n| n.feil.clone()) {
        return Ok(Svarutfall::Avvist(feil));
    }
    veiviser_lagre(rot, aar, &g.svar)?;
    Ok(Svarutfall::Lagret(etter))
}

/// Tar tilbake et svar: med `id` alle svar på det spørsmålet, uten `id` bare det siste
/// svaret som ble gitt. Gir id-en som ble angret, eller `None` når det ikke var noe å angre.
pub fn veiviser_angre(rot: &Path, aar: i32, id: Option<&str>) -> Result<Option<String>, String> {
    let mut g = veiviser_grunnlag(rot, aar)?;
    let angret = match id {
        Some(id) if g.svar.0.iter().any(|s| s.id == id) => {
            g.svar.angre(id);
            Some(id.to_string())
        }
        Some(_) => None,
        None => g.svar.0.pop().map(|s| s.id),
    };
    if angret.is_some() {
        veiviser_lagre(rot, aar, &g.svar)?;
    }
    Ok(angret)
}

/// Skriver `<år>/regnskap.md` når veiviseren er ferdig, og kjører deretter kontrollen som
/// skriver spesifikasjoner og SAF-T. Et regnskap som ikke er ført med veiviseren
/// overskrives bare når `overskriv` er satt.
pub fn veiviser_skriv(rot: &Path, aar: i32, overskriv: bool, i_dag: &str) -> Result<Kontroll, String> {
    let g = veiviser_grunnlag(rot, aar)?;
    let vv = crate::veiviser::kjor(&g)?;
    if let Some(grunn) = vv.utenfor {
        return Err(grunn);
    }
    let Some(md) = vv.regnskap_md else {
        return Err(format!("Veiviseren for {aar} er ikke ferdig: {} venter på svar.", vv.neste.map(|s| format!("«{}»", s.tittel)).unwrap_or_default()));
    };
    let sti = rot.join(aar.to_string()).join("regnskap.md");
    if let Ok(gammel) = std::fs::read_to_string(&sti) {
        if !gammel.contains(VEIVISERMERKE) && !overskriv {
            return Err(format!("{aar}/regnskap.md finnes fra før og er ikke ført med veiviseren. Bruk --overskriv for å erstatte den."));
        }
    }
    std::fs::write(&sti, md).map_err(|e| format!("{aar}/regnskap.md: {e}"))?;
    let mut k = kontroller_aar(rot, aar, i_dag)?;
    k.linjer.insert(0, format!("Regnskapet er skrevet til {aar}/regnskap.md."));
    k.linjer.extend(vv.merknader.iter().map(|m| format!("Merk: {m}")));
    k.filer.insert(0, sti);
    Ok(k)
}

#[cfg(test)]
mod tester {
    use super::*;

    #[test]
    fn frister_ruller_til_neste_aar() {
        let f = frister(NaiveDate::from_ymd_opt(2026, 12, 18).unwrap());
        assert_eq!(f[0].navn, "Start årsoppgjøret");
        assert_eq!((f[0].dager, f[0].for_aar), (15, 2026));
        let f = frister(NaiveDate::from_ymd_opt(2027, 2, 1).unwrap());
        assert_eq!(f[0].navn, "Skattemeldingen for AS");
        assert_eq!(f.last().unwrap().dato, NaiveDate::from_ymd_opt(2028, 1, 31).unwrap());
    }
}
