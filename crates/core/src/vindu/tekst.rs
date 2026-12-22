//! Tekst slik et vindu viser den: uten fødselsnummer, uten kommandoene fra terminalen, og
//! med stier slik folk kjenner dem igjen.

use std::path::Path;

/// Elleve sifre på rad kan være et fødselsnummer, og vises aldri på skjermen.
pub fn uten_fnr(tekst: &str) -> String {
    let tegn: Vec<char> = tekst.chars().collect();
    let mut ut = String::with_capacity(tekst.len());
    let mut i = 0;
    while i < tegn.len() {
        let lengde = tegn[i..].iter().take_while(|c| c.is_ascii_digit()).count();
        if lengde == 11 {
            ut.push_str("[fødselsnummer skjult]");
        } else {
            ut.extend(&tegn[i..i + lengde.max(1)]);
        }
        i += lengde.max(1);
    }
    ut
}

/// Teksten for neste steg uten kommandoene fra terminalen: i et vindu er det knapper.
pub fn uten_kommandoer(tekst: &str) -> String {
    let mut ut = tekst.replace(", eller knappen i appen", "");
    while let Some(start) = ut.find(" (ekorn ") {
        match ut[start..].find(')') {
            Some(slutt) => ut.replace_range(start..start + slutt + 1, ""),
            None => break,
        }
    }
    ut
}

/// Som [`uten_kommandoer`], linje for linje.
pub fn uten_kommandoer_linjer(tekst: &str) -> String {
    tekst.lines().map(uten_kommandoer).collect::<Vec<_>>().join("\n")
}

/// En merknad som punkt i en liste med overskriften «Merk:»: uten kommandoene fra terminalen,
/// uten et «Merk:» til, og med stor forbokstav. Et filnavn (`selskap.yaml`) står som det er.
pub fn punkt(merknad: &str) -> String {
    let ren = uten_kommandoer_linjer(merknad);
    let merk = crate::tr!("Merk:");
    let ren = ren.strip_prefix(merk.as_str()).map_or(ren.as_str(), str::trim_start);
    if ren.split(' ').next().is_some_and(|ord| ord.trim_end_matches('.').contains('.')) {
        return ren.to_string();
    }
    let mut tegn = ren.chars();
    tegn.next().map(|f| f.to_uppercase().chain(tegn).collect()).unwrap_or_default()
}

/// En sti slik folk kjenner den igjen: hjemmemappa som `~`.
pub fn kort_sti(sti: &Path) -> String {
    let hjem = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(std::path::PathBuf::from).filter(|h| h.as_os_str().len() > 1);
    match hjem.as_ref().and_then(|h| sti.strip_prefix(h).ok()) {
        Some(rest) if rest.as_os_str().is_empty() => "~".into(),
        Some(rest) => format!("~/{}", rest.to_string_lossy().replace('\\', "/")),
        None => sti.display().to_string(),
    }
}

/// Et svar fra kjernen, med avvikene til slutt: `Err` når det er avvik.
pub fn svar_av(k: crate::kjerne::Kontroll) -> Result<String, String> {
    let mut linjer = k.linjer;
    if k.avvik.is_empty() {
        return Ok(linjer.join("\n"));
    }
    linjer.push(crate::tr!("{n} avvik:", n = k.avvik.len()));
    linjer.extend(k.avvik.iter().map(|a| format!("- {a}")));
    Err(linjer.join("\n"))
}

#[cfg(test)]
mod tester {
    use super::*;

    #[test]
    fn et_foedselsnummer_vises_aldri() {
        assert_eq!(uten_fnr("Kari, 24847799354, 1000 aksjer"), "Kari, [fødselsnummer skjult], 1000 aksjer");
        assert_eq!(uten_fnr("24847799354"), "[fødselsnummer skjult]");
        // Org.nr., beløp, datoer og sjekksummer er ikke fødselsnummer.
        for t in ["Org.nr. 123456789", "67 413 kr", "2025-06-15", "sha256 08491f874295", "123456789012", "øre 1234567890"] {
            assert_eq!(uten_fnr(t), t);
        }
    }

    #[test]
    fn neste_steg_vises_uten_kommandoene_fra_terminalen() {
        assert_eq!(uten_kommandoer("Lag protokollen for generalforsamlingen (ekorn protokoll 2025)."), "Lag protokollen for generalforsamlingen.");
        assert_eq!(uten_kommandoer("Før året (ekorn foer 2025 --bank <fil>), eller knappen i appen."), "Før året.");
    }

    #[test]
    fn en_merknad_blir_et_punkt_uten_kommandoer_og_uten_merk() {
        assert_eq!(super::punkt("Merk: selskap.yaml har fortsatt eksempeldata"), "selskap.yaml har fortsatt eksempeldata");
        assert_eq!(super::punkt("4 bilag mangler (ekorn bilag 2025):\n    - Låneavtale"), "4 bilag mangler:\n    - Låneavtale");
        assert_eq!(super::punkt("årets fil (ekorn innsending 2025 --partsnummer <nummer>). Er den levert, er det i orden."), "Årets fil. Er den levert, er det i orden.");
        assert_eq!(super::punkt(""), "");
    }
}
