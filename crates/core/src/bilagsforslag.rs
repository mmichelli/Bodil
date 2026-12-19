//! Leser teksten i en PDF og foreslår hvilken banklinje dokumentet hører til: samme beløp,
//! og en dato i dokumentet som ligger før betalingen. Bodil foreslår bare. Eieren legger ved.

use chrono::NaiveDate;

/// En banklinje som mangler bilag.
#[derive(Debug, Clone, Copy)]
pub struct Kandidat {
    /// Nummeret i bilagslista.
    pub nr: usize,
    /// Beløpet uten fortegn, i øre.
    pub ore: i64,
    pub dato: NaiveDate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Forslag {
    pub nr: usize,
    /// Beløpet finnes på bare én linje, og dokumentet har en dato som passer.
    pub sikkert: bool,
}

/// Så lenge før betalingen kan dokumentet være datert.
const DAGER_FOER: i64 = 90;

/// Teksten i en PDF. En skannet side uten tekstlag gir en forklaring, ikke tom tekst.
pub fn tekst_fra_pdf(bytes: &[u8]) -> Result<String, String> {
    if !bytes.starts_with(b"%PDF") {
        return Err("Fila er ikke en PDF.".into());
    }
    // Biblioteket kan få panikk på uvanlige filer. Det skal ikke velte appen.
    let tekst = std::panic::catch_unwind(|| pdf_extract::extract_text_from_mem(bytes)).map_err(|_| "PDF-en kunne ikke leses.".to_string())?.map_err(|_| "PDF-en kunne ikke leses.".to_string())?;
    if tekst.split_whitespace().next().is_none() {
        return Err("PDF-en har ingen tekst Bodil kan lese. Den er trolig skannet som bilde: da må du selv se hvilken linje den hører til.".into());
    }
    Ok(tekst)
}

/// Beløp med to desimaler (eller «,-»), slik norske fakturaer skriver dem, i øre og i rekkefølge.
/// Kontonummer, telefonnummer, datoer og tall uten desimaler er ikke beløp.
pub fn belop_i(tekst: &str) -> Vec<i64> {
    let t: Vec<char> = tekst.chars().collect();
    let siffer = |i: usize| t.get(i).is_some_and(char::is_ascii_digit);
    let mut ut = Vec::new();
    for i in 1..t.len() {
        if !(t[i] == ',' || t[i] == '.') || !siffer(i - 1) {
            continue;
        }
        // Desimalene: to sifre, eller «,-».
        let ore = if siffer(i + 1) && siffer(i + 2) && !siffer(i + 3) && !(matches!(t.get(i + 3), Some('.') | Some(',')) && siffer(i + 4)) {
            (t[i + 1].to_digit(10).unwrap() * 10 + t[i + 2].to_digit(10).unwrap()) as i64
        } else if t[i] == ',' && t.get(i + 1) == Some(&'-') && !siffer(i + 2) {
            0
        } else {
            continue;
        };
        // Heltallsdelen, bakover: sifre, og grupper på tre skilt med ett mellomrom eller punktum.
        let mut start = i;
        while start > 0 && siffer(start - 1) {
            start -= 1;
        }
        let mut sifre: String = t[start..i].iter().collect();
        let mut gruppe = i - start;
        while gruppe == 3 && start >= 2 && matches!(t[start - 1], ' ' | '\u{a0}' | '.') && t[start - 1] != t[i] && siffer(start - 2) {
            let slutt = start - 1;
            let mut s = slutt;
            while s > 0 && siffer(s - 1) {
                s -= 1;
            }
            if slutt - s > 3 {
                break;
            }
            sifre = t[s..slutt].iter().collect::<String>() + &sifre;
            gruppe = slutt - s;
            start = s;
        }
        // Tallet skal stå for seg selv: ikke midt i et kontonummer eller en dato.
        if start > 0 && (matches!(t[start - 1], '.' | ',') || t[start - 1].is_alphanumeric()) {
            continue;
        }
        if sifre.len() > 11 {
            continue;
        }
        if let Ok(kr) = sifre.parse::<i64>() {
            ut.push(kr * 100 + ore);
        }
    }
    ut
}

/// Datoer skrevet dd.mm.åååå eller åååå-mm-dd, i rekkefølge. Ugyldige datoer hoppes over.
pub fn datoer_i(tekst: &str) -> Vec<NaiveDate> {
    let t: Vec<char> = tekst.chars().collect();
    let tall = |fra: usize, n: usize| -> Option<u32> { (fra + n <= t.len() && t[fra..fra + n].iter().all(char::is_ascii_digit)).then(|| t[fra..fra + n].iter().collect::<String>().parse().unwrap()) };
    let fri = |i: Option<usize>| i.and_then(|i| t.get(i)).is_none_or(|c| !c.is_ascii_digit());
    let mut ut = Vec::new();
    for i in 0..t.len() {
        if !fri(i.checked_sub(1)) {
            continue;
        }
        let funnet = match (tall(i, 2), t.get(i + 2), tall(i + 3, 2), t.get(i + 5), tall(i + 6, 4)) {
            (Some(d), Some('.'), Some(m), Some('.'), Some(a)) if fri(Some(i + 10)) => NaiveDate::from_ymd_opt(a as i32, m, d),
            _ => match (tall(i, 4), t.get(i + 4), tall(i + 5, 2), t.get(i + 7), tall(i + 8, 2)) {
                (Some(a), Some('-'), Some(m), Some('-'), Some(d)) if fri(Some(i + 10)) => NaiveDate::from_ymd_opt(a as i32, m, d),
                _ => None,
            },
        };
        ut.extend(funnet);
    }
    ut
}

/// Linjene dokumentet kan høre til: beløpet må stå i dokumentet, og har dokumentet datoer,
/// må en av dem ligge inntil 90 dager før betalingen. Nærmeste beløp gjettes aldri.
pub fn foreslaa(tekst: &str, kandidater: &[Kandidat]) -> Vec<Forslag> {
    let (belop, datoer) = (belop_i(tekst), datoer_i(tekst));
    let treff: Vec<usize> = kandidater
        .iter()
        .filter(|k| belop.contains(&k.ore))
        .filter(|k| datoer.is_empty() || datoer.iter().any(|d| *d <= k.dato && (k.dato - *d).num_days() <= DAGER_FOER))
        .map(|k| k.nr)
        .collect();
    let sikkert = treff.len() == 1 && !datoer.is_empty();
    treff.into_iter().map(|nr| Forslag { nr, sikkert }).collect()
}
