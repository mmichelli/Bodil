//! Hvor står hvert regnskapsår, og hva er neste steg og neste frist?

use std::path::Path;

use chrono::{Datelike, NaiveDate};

use crate::{laas, sikre};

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
    ("Kontrollert", "spesifikasjoner.md", "Kontroller regnskapet mot modellen: python3 scripts/tla_sjekk.py {aar}"),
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
