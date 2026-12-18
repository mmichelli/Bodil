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
    ("Ført", "regnskap.md", "Før regnskapet for {aar}."),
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
    avvik.extend(laas::kontroller(rot, false).0.into_iter().map(|f| format!("Låst år er endret: {f}")));
    if laas::er_laast(rot, aar) {
        linjer.push(format!("{aar} er låst: spesifikasjoner og SAF-T skrives ikke på nytt."));
    } else if avvik.is_empty() {
        let skriv = |navn: &str, innhold: String| std::fs::write(mappe.join(navn), innhold).map_err(|e| format!("{aar}/{navn}: {e}"));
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
    Ok(Kontroll { linjer, avvik })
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
