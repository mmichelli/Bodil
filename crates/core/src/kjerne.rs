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
    ("Protokoll", "protokoll.md", "Lag protokollen for generalforsamlingen (bodil protokoll {aar})."),
    ("Klar til innsending", "config.yaml", "Lag tallgrunnlaget for innsendingen (bodil config {aar}), og deretter filene til myndighetene (bodil innsending {aar})."),
];

pub fn status(rot: &Path, aar: i32) -> Aar {
    let mappe = rot.join(aar.to_string());
    let laast = laas::er_laast(rot, aar);
    let sikret = sikre::er_sikret(rot, aar);
    let mut steg: Vec<Steg> = STEG
        .iter()
        .map(|(navn, fil, _)| Steg { navn, ferdig: mappe.join(fil).exists() || (laast && *fil == "bankeksport.csv") })
        .collect();
    // Et regnskap som ikke lenger følger av grunnlaget er verken ført eller kontrollert.
    let ute_av_takt = if laast { None } else { std::fs::read_to_string(mappe.join("regnskap.md")).ok().and_then(|md| veiviser_avvik(rot, aar, &md)) };
    if ute_av_takt.is_some() {
        steg[2].ferdig = false;
    }
    let neste = if laast {
        (!sikret).then(|| "Sikre en kryptert kopi i en mappe utenfor denne maskinen.".to_string())
    } else if let Some(grunn) = ute_av_takt {
        Some(format!("Regnskapet stemmer ikke lenger med grunnlaget. {grunn}"))
    } else {
        Some(match steg.iter().position(|s| !s.ferdig) {
            // Midt i veiviseren: si hvor langt den er kommet, eller at den er stoppet.
            Some(1) => match veiviser_naa(rot, aar) {
                Ok(vv) if vv.utenfor.is_some() => format!("Veiviseren er stoppet: {aar} kan ikke føres i Bodil slik det står. Kjør bodil foer {aar} for å se hvorfor. Må en regnskapsfører føre året, lager bodil gjennomgang {aar} det de trenger."),
                Ok(vv) if vv.ferdige.iter().any(|f| !f.automatisk) => match &vv.neste {
                    Some(s) => format!("Fortsett veiviseren (bodil foer {aar}): {} av {} steg er ferdige, og neste er «{}».", vv.ferdige.len(), vv.steg_i_alt.max(vv.ferdige.len() + 1), s.tittel),
                    None => format!("Alle spørsmål er besvart. Skriv regnskapet: bodil foer {aar} --skriv."),
                },
                _ => STEG[1].2.replace("{aar}", &aar.to_string()),
            },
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
#[derive(Debug)]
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
    if !laas::er_laast(rot, aar) {
        avvik.extend(veiviser_avvik(rot, aar, &regnskap));
        avvik.extend(bilag(rot, aar).unwrap_or_default().into_iter().filter_map(|r| r.feil));
    }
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
    let yaml = std::fs::read_to_string(rot.join(aar.to_string()).join("config.yaml")).map_err(|_| format!("Fant ikke {aar}/config.yaml. Det er tallgrunnlaget for innsendingen, og lages fra det ferdige regnskapet med: bodil config {aar}"))?;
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
    let bank = std::fs::read_to_string(mappe.join("bankeksport.csv")).map_err(|_| {
        // Ligger det en CSV-fil i mappa, er det trolig den brukeren har lastet ned.
        let mut funnet: Vec<String> = [rot.to_path_buf(), mappe.clone()]
            .iter()
            .filter_map(|m| std::fs::read_dir(m).ok())
            .flatten()
            .flatten()
            .filter_map(|f| f.file_name().into_string().ok())
            .filter(|n| n.to_lowercase().ends_with(".csv") && n != "bankeksport.csv" && n != "bankeksport.example.csv")
            .collect();
        funnet.sort();
        let hint = match funnet.first() {
            Some(n) => format!(" Det ligger en fil «{n}» her. Er det årets transaksjoner fra banken, legger denne den på plass:\n  bodil foer {aar} --bank \"{n}\""),
            None => format!(" Har du fila et annet sted: bodil foer {aar} --bank <fila fra banken>"),
        };
        format!("Fant ikke {aar}/bankeksport.csv. Last ned årets transaksjoner fra banken som CSV med kolonnene dato, beskrivelse og belop, og legg fila der.{hint}")
    })?;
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

/// For et regnskap ført med veiviseren: hvorfor `regnskap.md` ikke lenger er det
/// bankeksporten, svarene og fjorårets regnskap gir. `None` når det stemmer, eller når
/// regnskapet er ført for hånd.
pub fn veiviser_avvik(rot: &Path, aar: i32, md: &str) -> Option<String> {
    if !md.contains(VEIVISERMERKE) {
        return None;
    }
    let hva = format!("{aar}/regnskap.md er ikke lenger det veiviseren gir: bankeksporten, svarene eller {}/regnskap.md er endret etter at regnskapet ble skrevet, eller fila er endret for hånd.", aar - 1);
    let gjoer = format!("Kjør bodil foer {aar} for å se hva som er endret, og skriv regnskapet på nytt.");
    match veiviser_les(rot, aar).and_then(|g| crate::veiviser::kjor(&g)) {
        Ok(vv) if vv.regnskap_md.as_deref() == Some(md) => None,
        Ok(vv) => Some(match (&vv.neste, &vv.utenfor) {
            (Some(s), _) => format!("{hva} Veiviseren venter nå på svar på «{}». {gjoer}", s.tittel),
            (None, Some(_)) => format!("{hva} Veiviseren stopper nå fordi året er utenfor det Bodil fører. {gjoer}"),
            _ => format!("{hva} {gjoer}"),
        }),
        Err(e) => Some(format!("{aar}/regnskap.md kan ikke kontrolleres mot grunnlaget: {e}")),
    }
}

/// Advarsel når `selskap.yaml` fortsatt er eksempelet som følger med.
pub fn eksempeldata(selskap: &spor::Selskap) -> Option<String> {
    (selskap.org_nummer == "123456789" || selskap.navn == "Eksempel Holding AS").then(|| "Merk: selskap.yaml har fortsatt eksempeldataene (Eksempel Holding AS, org.nr. 123456789). Fyll inn ditt eget selskap og åpningsbalansen før du fører året på ordentlig.".to_string())
}

/// Legger en fil fra banken på plass som `<år>/bankeksport.csv`. Fila leses først: kan den
/// ikke leses som årets bankeksport, legges ingenting inn. En bankeksport som finnes fra
/// før overskrives aldri. Gir antall linjer.
pub fn veiviser_hent_bank(rot: &Path, aar: i32, fil: &Path) -> Result<usize, String> {
    if laas::er_laast(rot, aar) {
        return Err(format!("{aar} er låst."));
    }
    let maal = rot.join(aar.to_string()).join("bankeksport.csv");
    if maal.exists() {
        return Err(format!("{aar}/bankeksport.csv finnes fra før, og overskrives ikke. Slett eller flytt den først hvis den skal byttes."));
    }
    let fil = if fil.is_absolute() { fil.to_path_buf() } else { rot.join(fil) };
    let raa = std::fs::read(&fil).map_err(|e| format!("{}: {e}", fil.display()))?;
    // Norske banker eksporterer ofte i Windows-1252. Det leses som Latin-1 når det ikke er UTF-8.
    let tekst = String::from_utf8(raa.clone()).unwrap_or_else(|_| raa.iter().map(|b| *b as char).collect());
    let linjer = crate::veiviser::les_bankeksport(&tekst, aar).map_err(|e| format!("{} kan ikke brukes som bankeksport for {aar}. {e}", fil.display()))?;
    std::fs::create_dir_all(rot.join(aar.to_string())).map_err(|e| format!("{aar}/: {e}"))?;
    std::fs::write(&maal, tekst).map_err(|e| format!("{aar}/bankeksport.csv: {e}"))?;
    Ok(linjer.len())
}

/// Fristene for regnskapsåret `aar`: (dato, hva).
pub fn frister_for(aar: i32) -> Vec<(NaiveDate, &'static str)> {
    AARSHJUL.iter().skip(1).map(|(mnd, dag, navn)| (NaiveDate::from_ymd_opt(aar + 1, *mnd, *dag).unwrap(), *navn)).collect()
}

/// Sier fra når alle fristene for et år som ikke er låst har gått ut.
pub fn forfalt(rot: &Path, aar: i32, i_dag: NaiveDate) -> Option<String> {
    let frister = frister_for(aar);
    let siste = frister.last()?;
    (!laas::er_laast(rot, aar) && siste.0 < i_dag).then(|| {
        format!(
            "Fristene for {aar} har gått ut ({}). Er alt sendt inn, lås året. Er det ikke sendt inn, gjør det så snart som mulig: for sent levert årsregnskap gir forsinkelsesgebyr.",
            frister.iter().map(|(d, n)| format!("{} {}", d.format("%d.%m.%Y"), n)).collect::<Vec<_>>().join(", ")
        )
    })
}

/// Det som bør være på plass før et år låses. Vises før brukeren bekrefter.
pub fn foer_laas(rot: &Path, aar: i32, i_dag: &str) -> Result<Vec<String>, String> {
    if laas::er_laast(rot, aar) {
        return Err(format!("{aar} er allerede låst. En lås skrives ikke på nytt: rett feil med et bilag i det åpne året."));
    }
    let k = kontroller_aar(rot, aar, i_dag)?;
    if !k.avvik.is_empty() {
        return Err(format!("{aar} har avvik og kan ikke låses:\n  - {}", k.avvik.join("\n  - ")));
    }
    let mappe = rot.join(aar.to_string());
    let mut ut: Vec<String> = ["protokoll.md", "config.yaml"].iter().filter(|n| !mappe.join(n).exists()).map(|n| format!("{aar}/{n} finnes ikke og blir ikke med i låsen.")).collect();
    let uten: Vec<String> = bilag(rot, aar).unwrap_or_default().into_iter().filter(|r| r.krav.paakrevd && r.filer.is_empty()).map(|r| format!("{} ({})", r.krav.dokument, r.krav.gjelder)).collect();
    if !uten.is_empty() {
        ut.push(format!("{}, og kan ikke legges ved etter at året er låst (bodil bilag {aar}):\n      - {}", bilag_mangler(uten.len()), uten.join("\n      - ")));
    }
    Ok(ut)
}

// --- Bilag ---------------------------------------------------------------------------

pub const BILAGSLISTE: &str = "bilag.yaml";

/// «1 påkrevd bilag mangler» eller «3 påkrevde bilag mangler».
pub fn bilag_mangler(antall: usize) -> String {
    format!("{antall} {} bilag mangler", if antall == 1 { "påkrevd" } else { "påkrevde" })
}

/// Et bilagskrav med filene som er lagt ved.
#[derive(Debug, Clone)]
pub struct Bilagsrad {
    /// Nummeret eieren bruker (`bodil bilag <år> <nr> <fil>`).
    pub nr: usize,
    pub krav: crate::veiviser::Bilagskrav,
    /// Filnavn i `<år>/bilag/`.
    pub filer: Vec<String>,
    /// Satt når en fil i lista er borte eller endret.
    pub feil: Option<String>,
}

fn les_bilagsliste(rot: &Path, aar: i32) -> Result<Vec<(String, String, String, String)>, String> {
    let Ok(tekst) = std::fs::read_to_string(rot.join(aar.to_string()).join(BILAGSLISTE)) else { return Ok(Vec::new()) };
    let dok = yaml_rust2::YamlLoader::load_from_str(&tekst).map_err(|e| format!("{aar}/{BILAGSLISTE} kan ikke leses: {e}"))?;
    let Some(rot_y) = dok.first() else { return Ok(Vec::new()) };
    let t = |y: &yaml_rust2::Yaml| y.as_str().unwrap_or_default().to_string();
    Ok(rot_y["bilag"].as_vec().map(Vec::as_slice).unwrap_or_default().iter().map(|b| (t(&b["id"]), t(&b["gjelder"]), t(&b["fil"]), t(&b["sha256"]))).collect())
}

/// Hva året trenger av bilag, og hva som er lagt ved. Følger veiviseren, så lista er
/// tom for et år som ikke er ført med den.
pub fn bilag(rot: &Path, aar: i32) -> Result<Vec<Bilagsrad>, String> {
    let liste = les_bilagsliste(rot, aar)?;
    let mappe = rot.join(aar.to_string()).join("bilag");
    let krav = match veiviser_naa(rot, aar) {
        Ok(vv) => vv.bilag,
        Err(_) => Vec::new(),
    };
    Ok(krav
        .into_iter()
        .enumerate()
        .map(|(i, krav)| {
            let mine: Vec<_> = liste.iter().filter(|(id, gjelder, _, _)| *id == krav.id && *gjelder == krav.gjelder).collect();
            let feil: Vec<String> = mine
                .iter()
                .filter_map(|(_, _, fil, sum)| match laas::sha256(&mappe.join(fil)) {
                    Err(_) => Some(format!("{aar}/bilag/{fil} finnes ikke lenger")),
                    Ok(naa) if naa != *sum => Some(format!("{aar}/bilag/{fil} er endret etter at det ble lagt ved")),
                    Ok(_) => None,
                })
                .collect();
            Bilagsrad {
                nr: i + 1,
                filer: mine.iter().map(|(_, _, fil, _)| fil.clone()).collect(),
                feil: (!feil.is_empty()).then(|| format!("Et bilag stemmer ikke med lista i {aar}/{BILAGSLISTE}: {}. Dokumentasjonen skal ikke endres (bokføringsloven § 10). Legg tilbake originalen, eller fjern linja fra lista og legg ved bilaget på nytt.", feil.join(", "))),
                krav,
            }
        })
        .collect())
}

/// Kopierer `fil` inn i `<år>/bilag/` og fører den i `<år>/bilag.yaml`. Originalen røres
/// ikke, og et bilag som ligger der fra før overskrives aldri.
pub fn legg_ved_bilag(rot: &Path, aar: i32, nr: &str, fil: &Path) -> Result<Kontroll, String> {
    if laas::er_laast(rot, aar) {
        return Err(format!("{aar} er låst, og får ikke nye bilag."));
    }
    let rader = bilag(rot, aar)?;
    let Some(rad) = rader.iter().find(|r| r.nr.to_string() == nr.trim() || r.krav.id == nr.trim()) else {
        return Err(format!("«{nr}» er ikke et av bilagene for {aar}. Se lista med numrene: bodil bilag {aar}"));
    };
    if fil.is_dir() {
        return Err(format!("{} er en mappe. Oppgi fila som er bilaget.", fil.display()));
    }
    let innhold = std::fs::read(fil).map_err(|_| format!("Fant ikke fila {}.", fil.display()))?;
    if innhold.is_empty() {
        return Err(format!("{} er tom, og kan ikke være et bilag.", fil.display()));
    }
    let sum = laas::sha256(fil)?;
    let mappe = rot.join(aar.to_string()).join("bilag");
    std::fs::create_dir_all(&mappe).map_err(|e| format!("{aar}/bilag: {e}"))?;
    let mut liste = les_bilagsliste(rot, aar)?;
    if let Some((_, _, navn, _)) = liste.iter().find(|(id, gjelder, _, s)| *id == rad.krav.id && *gjelder == rad.krav.gjelder && *s == sum) {
        return Ok(Kontroll { linjer: vec![format!("Dette bilaget ligger der allerede: {aar}/bilag/{navn}.")], avvik: Vec::new(), filer: Vec::new() });
    }
    // Navnet: nummeret først, så originalnavnet uten tegn som ikke hører hjemme i et filnavn.
    let original: String = fil.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "bilag".into()).chars().map(|c| if c.is_control() || "/\\:\"'|<>?*".contains(c) { '_' } else { c }).collect();
    let mut navn = format!("{:02} {original}", rad.nr);
    let mut n = 2;
    while mappe.join(&navn).exists() {
        let (stamme, ende) = original.rsplit_once('.').map(|(a, b)| (a.to_string(), format!(".{b}"))).unwrap_or((original.clone(), String::new()));
        navn = format!("{:02} {stamme} ({n}){ende}", rad.nr);
        n += 1;
    }
    std::fs::write(mappe.join(&navn), &innhold).map_err(|e| format!("{aar}/bilag/{navn}: {e}"))?;
    liste.push((rad.krav.id.clone(), rad.krav.gjelder.clone(), navn.clone(), sum));
    let sitat = |s: &str| serde_json::to_string(s).unwrap_or_default();
    let mut ut = format!("# Bilagene for {aar}. Bodil skriver denne fila. Selve bilagene ligger i {aar}/bilag/, som ikke\n# versjoneres i git. Sjekksummen viser at et bilag ikke er endret etter at det ble lagt ved.\nbilag:\n");
    for (id, gjelder, fil, sha) in &liste {
        ut += &format!("  - id: {}\n    gjelder: {}\n    fil: {}\n    sha256: {}\n", sitat(id), sitat(gjelder), sitat(fil), sitat(sha));
    }
    let listesti = rot.join(aar.to_string()).join(BILAGSLISTE);
    std::fs::write(&listesti, ut).map_err(|e| format!("{aar}/{BILAGSLISTE}: {e}"))?;
    Ok(Kontroll { linjer: vec![format!("Lagt ved: {} → {aar}/bilag/{navn} ({}). Originalen ligger der den lå.", fil.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), rad.krav.dokument)], avvik: Vec::new(), filer: vec![mappe.join(&navn), listesti] })
}

/// Datoene eieren har oppgitt for utbytte vedtatt i løpet av året, fra svarene i veiviseren.
fn vedtaksdatoer(rot: &Path, aar: i32) -> Vec<String> {
    let Ok(tekst) = std::fs::read_to_string(rot.join(aar.to_string()).join(SVARFIL)) else { return Vec::new() };
    let mut datoer: Vec<String> = crate::veiviser::Svarliste::fra_yaml(&tekst)
        .map(|s| s.0.iter().filter(|s| s.valg == "vedtatt").filter_map(|s| s.felt.get("vedtaksdato")).filter_map(|d| chrono::NaiveDate::parse_from_str(d.trim(), "%Y-%m-%d").or_else(|_| chrono::NaiveDate::parse_from_str(d.trim(), "%d.%m.%Y")).ok()).map(|d| d.format("%Y-%m-%d").to_string()).collect())
        .unwrap_or_default();
    datoer.sort();
    datoer.dedup();
    datoer
}

fn les_ferdig_aar(rot: &Path, aar: i32) -> Result<(String, String), String> {
    if laas::er_laast(rot, aar) {
        return Err(format!("{aar} er låst, og får ikke nye filer."));
    }
    let md = std::fs::read_to_string(rot.join(aar.to_string()).join("regnskap.md")).map_err(|_| format!("Fant ikke {aar}/regnskap.md. Før året først (bodil foer {aar})."))?;
    if let Some(grunn) = veiviser_avvik(rot, aar, &md) {
        return Err(grunn);
    }
    let selskap = std::fs::read_to_string(rot.join("selskap.yaml")).map_err(|_| "Fant ikke selskap.yaml i denne mappa.".to_string())?;
    Ok((md, selskap))
}

/// Skriver `<år>/protokoll.md` fra det kontrollerte regnskapet. `moetedato` er datoen
/// generalforsamlingen faktisk ble holdt. En protokoll som ikke er laget av Bodil
/// overskrives aldri.
pub fn skriv_protokoll(rot: &Path, aar: i32, moetedato: &str) -> Result<Kontroll, String> {
    let (md, selskap) = les_ferdig_aar(rot, aar)?;
    let sti = rot.join(aar.to_string()).join("protokoll.md");
    if std::fs::read_to_string(&sti).is_ok_and(|gammel| !gammel.contains(crate::dokumenter::PROTOKOLLMERKE)) {
        return Err(format!("{aar}/protokoll.md finnes fra før og er ikke laget av Bodil. Den overskrives ikke: flytt eller slett den hvis Bodil skal lage en ny."));
    }
    let vedtak = vedtaksdatoer(rot, aar);
    let tekst = crate::dokumenter::protokoll(&md, &selskap, moetedato, (!vedtak.is_empty()).then(|| vedtak.join(" og ")).as_deref())?;
    std::fs::write(&sti, tekst).map_err(|e| format!("{aar}/protokoll.md: {e}"))?;
    Ok(Kontroll { linjer: vec![format!("Protokollen er skrevet til {aar}/protokoll.md, med møtedato {moetedato}."), "Les gjennom, rett det som ikke stemmer med møtet, og signer den.".into()], avvik: Vec::new(), filer: vec![sti] })
}

/// Skriver `<år>/config.yaml`, tallgrunnlaget for innsendingen. Formuesverdien av aksjene
/// (i øre) må oppgis. Datoen for vedtaket om utbytte som ble utbetalt i året hentes fra
/// svaret i veiviseren eller fra fjorårets protokoll, og må ellers oppgis.
pub fn skriv_config(rot: &Path, aar: i32, formuesverdi: Option<i64>, vedtaksdato: Option<&str>) -> Result<Kontroll, String> {
    use crate::innsending::config;
    let (md, selskap) = les_ferdig_aar(rot, aar)?;
    let r = spor::les_regnskap(&md)?;
    let u = |post: &str| crate::regnskap::tall(&r.utbytte, 1, post).unwrap_or(0);
    let (mot_avsetning, vedtatt) = (u("utbetalt i året mot den avsetningen"), u("utbytte vedtatt og utbetalt i året"));
    let mut kilde = String::new();
    let dato = match vedtaksdato.map(str::to_string) {
        Some(d) => Some(d),
        None if mot_avsetning + vedtatt == 0 => None,
        None => {
            let i_aaret = vedtaksdatoer(rot, aar);
            let fjor = std::fs::read_to_string(rot.join((aar - 1).to_string()).join("protokoll.md")).ok().and_then(|p| crate::dokumenter::moetedato_i(&p));
            let mut kandidater: Vec<String> = Vec::new();
            if vedtatt > 0 {
                if i_aaret.len() != 1 {
                    return Err(format!("Det er utbetalt utbytte vedtatt i løpet av {aar}, og Bodil finner ikke én dato for vedtaket i svarene. Oppgi den: bodil config {aar} --vedtaksdato <DD.MM.ÅÅÅÅ>"));
                }
                kilde = "svaret i veiviseren".into();
                kandidater.push(i_aaret[0].clone());
            }
            if mot_avsetning > 0 {
                let d = fjor.ok_or_else(|| format!("Utbyttet som ble utbetalt i {aar} ble vedtatt på generalforsamlingen som godkjente {}-regnskapet, men {}/protokoll.md finnes ikke eller mangler møtedato. Oppgi datoen: bodil config {aar} --vedtaksdato <DD.MM.ÅÅÅÅ>", aar - 1, aar - 1))?;
                kilde = format!("{}/protokoll.md", aar - 1);
                kandidater.push(d);
            }
            kandidater.dedup();
            if kandidater.len() > 1 {
                return Err(format!("I {aar} er det utbetalt utbytte etter to vedtak med ulik dato ({} og {}). Aksjonærregisteroppgaven har ett datofelt. Avklar med regnskapsfører hvilken dato som skal brukes, og oppgi den med --vedtaksdato.", kandidater[0], kandidater[1]));
            }
            kandidater.pop()
        }
    };
    let tekst = crate::dokumenter::config(&md, &selskap, &crate::dokumenter::ConfigInn { formuesverdi_aksjer: formuesverdi, utbytte_vedtaksdato: dato.clone() })?;
    // Fila skal kunne leses av innsendingen før den skrives.
    config::les_raa(&tekst).and_then(|rot| config::les_skattemelding(&rot)).map_err(|e| format!("Intern feil: config.yaml kan ikke leses tilbake ({e}). Ingenting er skrevet."))?;
    config::les_aksjonaerregisteroppgave(&tekst).map_err(|e| format!("Aksjonærene i selskap.yaml kan ikke brukes i aksjonærregisteroppgaven: {e}"))?;
    let sti = rot.join(aar.to_string()).join("config.yaml");
    std::fs::write(&sti, tekst).map_err(|e| format!("{aar}/config.yaml: {e}"))?;
    let mut linjer = vec![format!("Tallgrunnlaget er skrevet til {aar}/config.yaml. Fila inneholder fødselsnummer og skal ikke i git.")];
    if let Some(d) = dato {
        linjer.push(format!("Vedtaksdato for utbyttet som ble utbetalt i {aar}: {d}{}.", if kilde.is_empty() { String::new() } else { format!(" (fra {kilde})") }));
    }
    linjer.push(format!("Neste: bodil innsending {aar} lager filene til myndighetene."));
    Ok(Kontroll { linjer, avvik: Vec::new(), filer: vec![sti] })
}

/// Utfallet av et svar i veiviseren.
#[derive(Debug)]
// Brukes én gang per svar, så størrelsen betyr ingenting.
#[allow(clippy::large_enum_variant)]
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
