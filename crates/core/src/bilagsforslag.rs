//! Leser teksten i en PDF og foreslår hvilken banklinje dokumentet hører til: samme beløp,
//! og en dato i dokumentet som ligger før betalingen. Ekorn foreslår bare. Eieren legger ved.

use chrono::NaiveDate;

use crate::tr;

/// En banklinje som mangler bilag.
#[derive(Debug, Clone)]
pub struct Kandidat {
    /// Nummeret i bilagslista.
    pub nr: usize,
    /// Beløpet uten fortegn, i øre.
    pub ore: i64,
    pub dato: NaiveDate,
    /// Bankens tekst på linja: der står som regel hvem som fikk pengene.
    pub tekst: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Styrke {
    /// Beløpet er dokumentets største, det finnes på bare én linje, datoen passer, og
    /// navnet i bankens tekst står i dokumentet.
    Sikkert,
    /// Beløpet står i dokumentet, men noe av det over mangler.
    Mulig,
    /// Beløpet står i dokumentet, men ingen dato i dokumentet ligger før betalingen.
    DatoPasserIkke,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Forslag {
    pub nr: usize,
    pub styrke: Styrke,
}

/// Så lenge før betalingen kan dokumentet være datert.
const DAGER_FOER: i64 = 90;

/// Teksten i en PDF. En skannet side uten tekstlag gir en forklaring, ikke tom tekst.
pub fn tekst_fra_pdf(bytes: &[u8]) -> Result<String, String> {
    if !bytes.starts_with(b"%PDF") {
        return Err(tr!("Fila er ikke en PDF, så Ekorn kan ikke foreslå en linje. Legg den ved selv, eller lagre bilaget som PDF."));
    }
    // Biblioteket kan få panikk på uvanlige filer. Det skal ikke velte appen.
    let tekst = std::panic::catch_unwind(|| pdf_extract::extract_text_from_mem(bytes)).map_err(|_| tr!("PDF-en kunne ikke leses, så Ekorn kan ikke foreslå en linje. Se selv hvilken linje den hører til."))?.map_err(|_| tr!("PDF-en kunne ikke leses, så Ekorn kan ikke foreslå en linje. Se selv hvilken linje den hører til."))?;
    if tekst.split_whitespace().next().is_none() {
        return Err(tr!("PDF-en har ingen tekst Ekorn kan lese. Den er trolig skannet som bilde: se selv hvilken linje den hører til."));
    }
    Ok(tekst)
}

/// Beløp med to desimaler (eller «,-»), slik norske fakturaer skriver dem, i øre og i rekkefølge.
/// Kontonummer, telefonnummer, datoer og tall uten desimaler er ikke beløp.
pub fn belop_i(tekst: &str) -> Vec<i64> {
    belop_med_alternativ(tekst).into_iter().map(|(b, _)| b).collect()
}

/// Som `belop_i`, med lesemåten uten sifrene foran et mellomrom når den finnes:
/// «1 625,00» kan være 1 625,00, eller 625,00 med et antall foran.
fn belop_med_alternativ(tekst: &str) -> Vec<(i64, Option<i64>)> {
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
        let mut uten_mellomrom: Option<String> = None;
        while gruppe == 3 && start >= 2 && matches!(t[start - 1], ' ' | '\u{a0}' | '.') && t[start - 1] != t[i] && siffer(start - 2) {
            let slutt = start - 1;
            let mut s = slutt;
            while s > 0 && siffer(s - 1) {
                s -= 1;
            }
            if slutt - s > 3 {
                break;
            }
            if t[slutt] != '.' && uten_mellomrom.is_none() {
                uten_mellomrom = Some(sifre.clone());
            }
            sifre = t[s..slutt].iter().collect::<String>() + &sifre;
            gruppe = slutt - s;
            start = s;
        }
        // Tallet skal stå for seg selv: ikke midt i et kontonummer eller en dato. Tekst rett
        // foran er greit: slik kommer en tabell ut av en PDF.
        if start > 0 && (matches!(t[start - 1], '.' | ',') || t[start - 1].is_ascii_digit()) {
            continue;
        }
        if sifre.len() > 11 {
            continue;
        }
        if let Ok(kr) = sifre.parse::<i64>() {
            let alternativ = uten_mellomrom.and_then(|s| s.parse::<i64>().ok()).map(|kr| kr * 100 + ore).filter(|b| *b > 0);
            ut.push((kr * 100 + ore, alternativ));
        }
    }
    ut
}

/// Datoer skrevet dd.mm.åååå, dd.mm.åå, dd/mm/åååå, åååå-mm-dd eller «3. oktober 2025»,
/// i rekkefølge. Ugyldige datoer hoppes over.
pub fn datoer_i(tekst: &str) -> Vec<NaiveDate> {
    const MAANEDER: [&str; 12] = ["januar", "februar", "mars", "april", "mai", "juni", "juli", "august", "september", "oktober", "november", "desember"];
    let t: Vec<char> = tekst.chars().collect();
    let siffer = |i: usize| t.get(i).is_some_and(char::is_ascii_digit);
    // Et tall på 1 til `maks` sifre fra `i`: (verdien, antall sifre).
    let tall = |i: usize, maks: usize| -> Option<(u32, usize)> {
        let n = (0..maks).take_while(|k| siffer(i + k)).count();
        (n > 0 && !siffer(i + n)).then(|| (t[i..i + n].iter().collect::<String>().parse().unwrap(), n))
    };
    let mut ut = Vec::new();
    let mut i = 0;
    while i < t.len() {
        if !siffer(i) || (i > 0 && (siffer(i - 1) || matches!(t[i - 1], '.' | '/' | '-'))) {
            i += 1;
            continue;
        }
        let mut funnet: Option<(NaiveDate, usize)> = None;
        // åååå-mm-dd
        if let (Some((a, 4)), Some('-'), Some((m, 2)), Some('-'), Some((d, 2))) = (tall(i, 4), t.get(i + 4), tall(i + 5, 2), t.get(i + 7), tall(i + 8, 2)) {
            funnet = NaiveDate::from_ymd_opt(a as i32, m, d).map(|x| (x, 10));
        }
        if funnet.is_none() {
            if let Some((d, nd)) = tall(i, 2) {
                let etter = i + nd;
                // dd.mm.åååå, dd.mm.åå og dd/mm/åååå
                if let (Some(skille @ ('.' | '/')), Some((m, nm))) = (t.get(etter).copied(), tall(etter + 1, 2)) {
                    if t.get(etter + 1 + nm) == Some(&skille) {
                        if let Some((a, na)) = tall(etter + 2 + nm, 4).filter(|(_, n)| *n == 4 || (*n == 2 && skille == '.')) {
                            let aar = if na == 2 { 2000 + a as i32 } else { a as i32 };
                            funnet = NaiveDate::from_ymd_opt(aar, m, d).map(|x| (x, etter + 2 + nm + na - i));
                        }
                    }
                }
                // «3. oktober 2025»
                if funnet.is_none() && t.get(etter) == Some(&'.') && t.get(etter + 1) == Some(&' ') {
                    let ord: String = t[etter + 2..].iter().take_while(|c| c.is_alphabetic()).collect();
                    if let Some(m) = MAANEDER.iter().position(|x| *x == ord.to_lowercase()) {
                        let aar_fra = etter + 2 + ord.chars().count() + 1;
                        if t.get(aar_fra - 1) == Some(&' ') {
                            if let Some((a, 4)) = tall(aar_fra, 4) {
                                funnet = NaiveDate::from_ymd_opt(a as i32, m as u32 + 1, d).map(|x| (x, aar_fra + 4 - i));
                            }
                        }
                    }
                }
            }
        }
        match funnet {
            Some((dato, lengde)) => {
                ut.push(dato);
                i += lengde;
            }
            None => i += 1,
        }
    }
    ut
}

/// Ord som står på mange fakturaer og i mange firmanavn, og derfor ikke sier hvem noen er.
const VANLIGE: [&str; 50] = [
    "faktura", "fakturagebyr", "efaktura", "kreditnota", "betaling", "betalt", "betale", "nettbank", "overføring", "overforing", "giro", "nettgiro", "avtalegiro", "regning", "visa", "varekjøp", "varekjop", "gebyr", "gebyrer",
    "renter", "konto", "kontohold", "kontor", "beløp", "belop", "dato", "kunde", "melding", "norge", "norway", "norsk", "norske", "regnskap", "regnskapsbyrå", "revisjon", "revisor", "advokat", "advokatfirma",
    "advokatfirmaet", "holding", "invest", "service", "konsult", "consulting", "gruppen", "group", "eiendom", "firma", "selskap", "selskapet",
];

/// Minste lengde for at et ord banken har kuttet, kan kjennes igjen på begynnelsen.
const KUTTET_ORD: usize = 7;

/// Ordene i en tekst som kan være et navn: minst fire bokstaver, ikke et vanlig ord, og ikke
/// poststedet etter et postnummer.
fn navneord(tekst: &str) -> Vec<String> {
    let t: Vec<char> = tekst.chars().collect();
    let mut ut = Vec::new();
    let mut i = 0;
    while i < t.len() {
        if !t[i].is_alphabetic() {
            i += 1;
            continue;
        }
        let start = i;
        while i < t.len() && t[i].is_alphabetic() {
            i += 1;
        }
        let ord = t[start..i].iter().collect::<String>().to_lowercase();
        if i - start >= 4 && !VANLIGE.contains(&ord.as_str()) && !etter_postnummer(&t[..start]) {
            ut.push(ord);
        }
    }
    ut
}

/// Slutter teksten på et postnummer («3916 », «N-3916 »)? Et årstall i en dato er ikke det.
fn etter_postnummer(foran: &[char]) -> bool {
    let uten_rom = foran.iter().rposition(|c| !c.is_whitespace()).map_or(0, |n| n + 1);
    let sifre = foran[..uten_rom].iter().rev().take_while(|c| c.is_ascii_digit()).count();
    let start = uten_rom - sifre;
    let i_dato = start >= 2 && matches!(foran[start - 1], '.' | '/' | '-') && foran[start - 2].is_ascii_digit();
    sifre == 4 && uten_rom < foran.len() && !i_dato
}

/// Står navnet fra bankens tekst i dokumentet? Hele ord sammenlignes: «hand» er ikke navnet i
/// «Bokhandelen». Et langt ord kan være kuttet av banken.
pub(crate) fn navnet_staar(bank: &str, dokument: &str) -> bool {
    let i_dokumentet = navneord(dokument);
    navneord(bank).iter().any(|b| i_dokumentet.iter().any(|d| d == b || (b.chars().count() >= KUTTET_ORD && d.starts_with(b.as_str()))))
}

/// Linjene dokumentet kan høre til. Beløpet må stå i dokumentet: nærmeste beløp gjettes
/// aldri. Et treff er bare sikkert når alt peker samme vei (se `Styrke`).
pub fn foreslaa(tekst: &str, kandidater: &[Kandidat]) -> Vec<Forslag> {
    let (belop, datoer) = (belop_med_alternativ(tekst), datoer_i(tekst));
    let liten = tekst.to_lowercase();
    let stoerst = belop.iter().map(|(b, _)| *b).max().unwrap_or(0);
    let kreditnota = liten.contains("kreditnota") || liten.contains("kredittnota") || liten.contains("credit note");
    let har_navn = |k: &Kandidat| navnet_staar(&k.tekst, tekst);
    let dato_ok = |k: &Kandidat| datoer.iter().any(|d| *d <= k.dato && (k.dato - *d).num_days() <= DAGER_FOER);
    let med_belop: Vec<&Kandidat> = kandidater.iter().filter(|k| belop.iter().any(|(b, alt)| *b == k.ore || *alt == Some(k.ore))).collect();
    // Har dokumentet datoer, vises linjene der datoen passer. Passer ingen, sies det.
    let passer: Vec<&Kandidat> = if datoer.is_empty() { med_belop.clone() } else { med_belop.iter().copied().filter(|k| dato_ok(k)).collect() };
    if passer.is_empty() {
        return med_belop.iter().map(|k| Forslag { nr: k.nr, styrke: Styrke::DatoPasserIkke }).collect();
    }
    // Står navnet fra én av linjene i dokumentet, er det den dokumentet gjelder.
    let med_navn: Vec<&Kandidat> = passer.iter().copied().filter(|k| har_navn(k)).collect();
    let navnet_peker_et_annet_sted = med_navn.is_empty() && kandidater.iter().any(har_navn);
    let utvalg = if med_navn.is_empty() { passer } else { med_navn.clone() };
    let sikkert = utvalg.len() == 1 && !med_navn.is_empty() && !datoer.is_empty() && !kreditnota && !navnet_peker_et_annet_sted && utvalg[0].ore == stoerst && belop.iter().any(|(b, _)| *b == utvalg[0].ore);
    utvalg.into_iter().map(|k| Forslag { nr: k.nr, styrke: if sikkert { Styrke::Sikkert } else { Styrke::Mulig } }).collect()
}
