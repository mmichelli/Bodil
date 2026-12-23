//! Teksten i et bilag, for å se om det står et fødselsnummer der.
//!
//! En PDF og et Office-dokument er komprimert: et søk i selve bytene finner ingenting.

use std::io::Read;

/// Mer enn dette pakkes ikke ut av ett dokument.
const MAKS_UTPAKKET: u64 = 50 * 1024 * 1024;

/// Teksten i fila. `None` når Ekorn ikke kan lese den: et bilde, en skannet PDF, en kryptert
/// fil eller et format Ekorn ikke kjenner.
pub fn les(innhold: &[u8]) -> Option<String> {
    if innhold.starts_with(b"%PDF") {
        return crate::bilagsforslag::tekst_fra_pdf(innhold).ok();
    }
    if innhold.starts_with(b"PK\x03\x04") {
        return fra_zip(innhold);
    }
    if innhold.contains(&0) {
        return None;
    }
    // En tekstfil i et eldre tegnsett har fortsatt sifrene der de skal være.
    let tekst = String::from_utf8_lossy(innhold);
    let ukjente = tekst.chars().filter(|c| *c == char::REPLACEMENT_CHARACTER).count();
    (ukjente * 10 <= tekst.chars().count()).then(|| tekst.into_owned())
}

/// Teksten i et Office- eller OpenDocument-dokument: en zip med XML-filer.
fn fra_zip(b: &[u8]) -> Option<String> {
    let u16_i = |i: usize| b.get(i..i + 2).map(|x| usize::from(u16::from_le_bytes([x[0], x[1]])));
    let u32_i = |i: usize| b.get(i..i + 4).and_then(|x| usize::try_from(u32::from_le_bytes([x[0], x[1], x[2], x[3]])).ok());
    let slutt = (0..=b.len().checked_sub(22)?).rev().find(|i| b[*i..].starts_with(b"PK\x05\x06"))?;
    let (antall, mut her) = (u16_i(slutt + 10)?, u32_i(slutt + 16)?);
    let (mut ut, mut igjen, mut fant) = (String::new(), MAKS_UTPAKKET, false);
    for _ in 0..antall {
        if !b.get(her..)?.starts_with(b"PK\x01\x02") {
            return None;
        }
        let (metode, pakket) = (u16_i(her + 10)?, u32_i(her + 20)?);
        let (navn, ekstra, merknad, lokal) = (u16_i(her + 28)?, u16_i(her + 30)?, u16_i(her + 32)?, u32_i(her + 42)?);
        let filnavn = String::from_utf8_lossy(b.get(her + 46..her + 46 + navn)?).to_lowercase();
        her += 46 + navn + ekstra + merknad;
        if !filnavn.ends_with(".xml") {
            continue;
        }
        let start = lokal + 30 + u16_i(lokal + 26)? + u16_i(lokal + 28)?;
        let data = b.get(start..start + pakket)?;
        let mut xml = Vec::new();
        match metode {
            0 => xml.extend_from_slice(data),
            8 => {
                flate2::read::DeflateDecoder::new(data).take(igjen + 1).read_to_end(&mut xml).ok()?;
            }
            _ => return None,
        }
        igjen = igjen.checked_sub(xml.len() as u64)?;
        fant = true;
        // Ett ord kan være delt i flere elementer, og to celler kan stå rett etter hverandre:
        // teksten tas med både uten og med mellomrom der merkene sto.
        let xml = String::from_utf8_lossy(&xml);
        for skille in ["", " "] {
            ut += &uten_merker(&xml, skille);
            ut.push('\n');
        }
    }
    fant.then_some(ut)
}

fn uten_merker(xml: &str, skille: &str) -> String {
    let mut ut = String::with_capacity(xml.len() / 2);
    for del in xml.split('<') {
        ut += del.split_once('>').map_or(del, |(_, tekst)| tekst);
        ut += skille;
    }
    ut
}

/// Står et av numrene i `kjente`, eller et annet gyldig fødselsnummer, i teksten? Nummeret
/// kan være skrevet med mellomrom, punktum eller bindestrek.
pub fn har_foedselsnummer(tekst: &str, kjente: &[String]) -> bool {
    let skille = |c: char| c.is_whitespace() || matches!(c, '.' | '-' | '\u{ad}' | '\u{2010}'..='\u{2013}');
    let tett: String = tekst.chars().filter(|c| !skille(*c)).collect();
    if kjente.iter().any(|f| tett.contains(f.as_str())) {
        return true;
    }
    let t: Vec<char> = tekst.chars().collect();
    let siffer = |i: usize| t.get(i).is_some_and(char::is_ascii_digit);
    (0..t.len()).filter(|i| siffer(*i) && (*i == 0 || !siffer(*i - 1))).any(|i| {
        let foerste = (i..).take_while(|j| siffer(*j)).count();
        let nummer: String = match foerste {
            11 => t[i..i + 11].iter().collect(),
            6 => {
                let fra = (i + 6..t.len()).find(|j| !skille(t[*j])).unwrap_or(t.len());
                if fra - (i + 6) > 2 || (fra..).take_while(|j| siffer(*j)).count() != 5 {
                    return false;
                }
                t[i..i + 6].iter().chain(&t[fra..fra + 5]).collect()
            }
            _ => return false,
        };
        er_foedselsnummer(&nummer)
    })
}

/// Gyldige kontrollsifre og en dato i de seks første sifrene. Et kontonummer har elleve
/// siffer det også, men sjelden begge deler. D-nummer har 40 lagt til dagen.
fn er_foedselsnummer(n: &str) -> bool {
    let tall = |r: std::ops::Range<usize>| n[r].parse::<u32>().unwrap_or(0);
    let (dag, maaned) = (tall(0..2), tall(2..4));
    (1..=31).contains(&(if dag > 40 { dag - 40 } else { dag })) && (1..=12).contains(&maaned) && crate::innsending::aksjonaerregister::fnr_modulus11_ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn et_kontonummer_et_beloep_og_en_oedelagt_zip_er_ikke_foedselsnumre() {
        for t in ["1234.56.78903", "Sum 150180 kr, 12345 stk.", "99999999999", ""] {
            assert!(!har_foedselsnummer(t, &[]), "{t}");
        }
        assert!(les(b"PK\x03\x04 ikke en zip").is_none());
        assert!(les(b"PK\x03\x04").is_none());
        assert!(les(b"\x89PNG\r\n\x1a\n\0\0").is_none());
    }
}
