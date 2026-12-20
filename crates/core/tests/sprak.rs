//! Oversettelsene: hver tekst i koden som går gjennom `tr!` har en engelsk utgave med de
//! samme plassholderne, og katalogen har ikke noe som ikke lenger brukes.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use ekorn_core::sprak::{self, les_katalog, plassholdere, Sprak, KATALOG_EN};
use ekorn_core::tr;

fn rot() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn rs_filer(mappe: &Path, ut: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(mappe).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            rs_filer(&p, ut);
        } else if p.extension().is_some_and(|x| x == "rs") {
            ut.push(p);
        }
    }
}

/// Leser en Rust-strengliteral som begynner ved `"`, og gir innholdet og hvor den slutter.
fn literal(s: &str) -> Option<(String, usize)> {
    let mut ut = String::new();
    let mut tegn = s.char_indices().skip(1).peekable();
    while let Some((i, c)) = tegn.next() {
        match c {
            '"' => return Some((ut, i + 1)),
            '\\' => match tegn.next()?.1 {
                'n' => ut.push('\n'),
                't' => ut.push('\t'),
                '"' => ut.push('"'),
                '\\' => ut.push('\\'),
                '\'' => ut.push('\''),
                '\n' => {
                    while tegn.peek().is_some_and(|(_, c)| c.is_whitespace()) {
                        tegn.next();
                    }
                }
                'u' => {
                    let mut hex = String::new();
                    for (_, c) in tegn.by_ref() {
                        if c == '}' {
                            break;
                        }
                        if c != '{' {
                            hex.push(c);
                        }
                    }
                    ut.push(char::from_u32(u32::from_str_radix(&hex, 16).ok()?)?);
                }
                _ => return None,
            },
            c => ut.push(c),
        }
    }
    None
}

/// Alle tekster som oversettes: `tr!("…")` i koden, og vinduets tekster (TEKSTER).
fn brukt() -> BTreeMap<String, String> {
    let mut filer = Vec::new();
    for krate in ["core", "cli", "gtk", "mcp", "tjeneste"] {
        rs_filer(&rot().join("crates").join(krate).join("src"), &mut filer);
    }
    let mut ut = BTreeMap::new();
    for f in filer {
        // Eksempler i dokumentasjonskommentarer er ikke tekst appen viser.
        let kode: String = std::fs::read_to_string(&f).unwrap().lines().filter(|l| !l.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n");
        let navn = f.strip_prefix(rot()).unwrap_or(&f).display().to_string();
        let mut rest = kode.as_str();
        // Bare `tr!(` og `n_!(` som står alene: ikke `include_str!(`.
        let alene = |r: &str, m: &str| r.match_indices(m).map(|(i, _)| i).find(|&i| i == 0 || !r[..i].ends_with(|c: char| c.is_alphanumeric() || c == '_'));
        while let Some(i) = alene(rest, "tr!(").into_iter().chain(alene(rest, "n_!(")).min() {
            rest = &rest[i + 4..];
            let start = rest.trim_start();
            if !start.starts_with('"') {
                continue;
            }
            let (tekst, slutt) = literal(start).unwrap_or_else(|| panic!("{navn}: kan ikke lese teksten i tr!({})", &start[..start.len().min(60)]));
            ut.insert(tekst, navn.clone());
            rest = &start[slutt..];
        }
    }
    for (_, t) in ekorn_core::utseende::TEKSTER {
        ut.insert(t.to_string(), "crates/core/src/utseende.rs (TEKSTER)".into());
    }
    ut
}

fn katalog() -> BTreeMap<String, (String, &'static str)> {
    let mut ut = BTreeMap::new();
    for (fil, tekst) in KATALOG_EN {
        for (nb, en) in les_katalog(tekst).unwrap_or_else(|e| panic!("sprak/en/{fil}.txt: {e}")) {
            assert!(ut.insert(nb.clone(), (en, *fil)).is_none(), "«{nb}» står to ganger i katalogen");
        }
    }
    ut
}

#[test]
fn katalogen_kan_leses() {
    katalog();
}

#[test]
fn hver_tekst_har_engelsk_med_de_samme_plassholderne() {
    let kat = katalog();
    let mut mangler = Vec::new();
    for (nb, fil) in brukt() {
        match kat.get(&nb) {
            None => mangler.push(format!("{fil}: {nb}")),
            Some((en, kfil)) => {
                assert_eq!(plassholdere(&nb), plassholdere(en), "sprak/en/{kfil}.txt: plassholderne i «{en}» er ikke de samme som i «{nb}»");
                assert!(!en.trim().is_empty(), "sprak/en/{kfil}.txt: tom oversettelse av «{nb}»");
            }
        }
    }
    assert!(mangler.is_empty(), "{} tekster mangler engelsk:\n{}", mangler.len(), mangler.join("\n"));
}

#[test]
fn katalogen_har_ikke_tekster_som_ikke_brukes() {
    let brukt = brukt();
    let ubrukt: Vec<String> = katalog().into_iter().filter(|(nb, _)| !brukt.contains_key(nb)).map(|(nb, (_, fil))| format!("sprak/en/{fil}.txt: {nb}")).collect();
    assert!(ubrukt.is_empty(), "{} tekster i katalogen brukes ikke lenger:\n{}", ubrukt.len(), ubrukt.join("\n"));
}

#[test]
fn engelsk_har_ikke_norske_bokstaver_utenom_navn() {
    // Navn på skjemaer, lover og etater står på norsk også i engelsk tekst.
    let tillatt = ["Skatteetaten", "Brønnøysund", "Altinn", "aksjonærregisteroppgave", "Årsregnskap", "årsregnskap", "Regnskapsregisteret", "Lovdata", "bokføringsloven", "regnskapsloven", "aksjeloven", "skatteloven", "fødselsnummer", "Folio", "bokføringsforskriften", "skattekontoret"];
    let mut feil = BTreeSet::new();
    for (nb, (en, fil)) in katalog() {
        let mut rest = en.clone();
        for t in tillatt {
            rest = rest.replace(t, "");
        }
        // Det som står i plassholdere eller anførselstegn kan være norsk med vilje (filnavn, kommandoer).
        let uten_sitat: String = rest.split('`').step_by(2).collect::<Vec<_>>().join(" ");
        let uten_sitat: String = uten_sitat.split(['«', '»', '"', '“', '”']).step_by(2).collect::<Vec<_>>().join(" ");
        if uten_sitat.contains(['æ', 'ø', 'å', 'Æ', 'Ø', 'Å']) {
            feil.insert(format!("sprak/en/{fil}.txt: «{en}» (for «{nb}»)"));
        }
    }
    assert!(feil.is_empty(), "{}", feil.into_iter().collect::<Vec<_>>().join("\n"));
}

#[test]
fn tr_fyller_inn_og_faller_tilbake_paa_bokmaal() {
    let aar = 2025;
    assert_eq!(sprak::med(Sprak::Nb, || tr!("{aar} er låst.", aar)), "2025 er låst.");
    assert_eq!(sprak::med(Sprak::En, || tr!("Dette er ikke oversatt ennå {n}.", n = 3)), "Dette er ikke oversatt ennå 3.");
    assert_eq!(sprak::fyll_inn("{{ikke}} {a} {ukjent}", &[("a", &1)]), "{ikke} 1 {ukjent}");
}

#[test]
fn spraaket_velges_fra_koden() {
    assert_eq!(Sprak::fra_kode("en_GB.UTF-8"), Some(Sprak::En));
    assert_eq!(Sprak::fra_kode("nb_NO.UTF-8"), Some(Sprak::Nb));
    assert_eq!(Sprak::fra_kode("nn_NO"), Some(Sprak::Nb));
    assert_eq!(Sprak::fra_kode("C.UTF-8"), None);
    assert_eq!(Sprak::fra_kode("system"), None);
}

#[test]
fn hver_vindustekst_finnes_paa_engelsk_naar_engelsk_er_valgt() {
    let u = ekorn_core::utseende::Utseende::default();
    for (id, nb) in ekorn_core::utseende::TEKSTER {
        let en = sprak::med(Sprak::En, || u.tekst_paa_spraaket(id));
        assert!(sprak::har_engelsk(nb), "{id}");
        assert_eq!(plassholdere(&en), plassholdere(nb), "{id}");
    }
}

/// Ekorn sender selv. Ingen tekst eieren ser, skal vise til Wenche som en annen vei.
#[test]
fn ingen_tekst_viser_til_wenche() {
    let mut feil = Vec::new();
    for e in std::fs::read_dir(rot().join("crates/core/sprak/en")).unwrap().flatten() {
        let tekst = std::fs::read_to_string(e.path()).unwrap();
        for l in tekst.lines().filter(|l| !l.starts_with('#') && l.to_lowercase().contains("wenche")) {
            feil.push(format!("{}: {l}", e.path().display()));
        }
    }
    for (id, nb) in ekorn_core::utseende::TEKSTER {
        if nb.to_lowercase().contains("wenche") {
            feil.push(format!("{id}: {nb}"));
        }
    }
    assert!(feil.is_empty(), "{}", feil.join("\n"));
}
