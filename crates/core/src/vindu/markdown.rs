//! Markdown til lesing: gjennomgangen og loggen. Merkene (`##`, `**`) tas bort og blir til
//! stiler, og en tabell vises rad for rad. Vinduet setter stilene: `h1`, `h2`, `h3`,
//! `bold`, `italic`, `code`, `quote`, `list`, `table` og `gap` (en tom linje).

use crate::tr;

/// En bit av en linje, med stilene den har.
#[derive(Debug, Clone, PartialEq)]
pub struct Bit {
    pub tekst: String,
    pub stiler: Vec<&'static str>,
}

/// Deler en linje i biter etter `**fet**`, `` `kode` `` og `*kursiv*`. Et merke uten
/// slutt er vanlig tekst.
fn biter(linje: &str, grunn: &[&'static str]) -> Vec<Bit> {
    let mut ut: Vec<Bit> = Vec::new();
    let mut vanlig = String::new();
    let mut rest = linje;
    let stil = |ekstra: &'static str| grunn.iter().copied().chain([ekstra]).collect::<Vec<_>>();
    while !rest.is_empty() {
        let funnet = [("**", "bold"), ("`", "code"), ("*", "italic")].into_iter().find_map(|(merke, navn)| {
            let inni = rest.strip_prefix(merke)?;
            let slutt = inni.find(merke).filter(|s| *s > 0 && !inni.starts_with(' '))?;
            Some((navn, &inni[..slutt], &inni[slutt + merke.len()..]))
        });
        match funnet {
            Some((navn, inni, etter)) => {
                if !vanlig.is_empty() {
                    ut.push(Bit { tekst: std::mem::take(&mut vanlig), stiler: grunn.to_vec() });
                }
                ut.push(Bit { tekst: inni.to_string(), stiler: stil(navn) });
                rest = etter;
            }
            None => {
                let c = rest.chars().next().expect("ikke tom");
                vanlig.push(c);
                rest = &rest[c.len_utf8()..];
            }
        }
    }
    if !vanlig.is_empty() {
        ut.push(Bit { tekst: vanlig, stiler: grunn.to_vec() });
    }
    ut
}

/// Linjene slik de vises: merkene er borte, og hver linje har stilene sine. Elleve sifre
/// på rad (et mulig fødselsnummer) er alltid skjult.
pub fn linjer(tekst: &str) -> Vec<Vec<Bit>> {
    let tekst = super::tekst::uten_fnr(tekst);
    let mut ut: Vec<Vec<Bit>> = Vec::new();
    let mut i_tabell = false;
    for linje in tekst.lines() {
        let rad = linje.trim().strip_prefix('|').and_then(|l| l.strip_suffix('|'));
        let hode = rad.is_some() && !i_tabell;
        i_tabell = rad.is_some();
        if let Some(rad) = rad {
            let celler: Vec<&str> = rad.split('|').map(str::trim).collect();
            // Streken under tabellhodet er bare et merke.
            if celler.iter().all(|c| !c.is_empty() && c.chars().all(|t| t == '-' || t == ':')) {
                continue;
            }
            let stiler: &[&'static str] = if hode { &["table", "bold"] } else { &["table"] };
            ut.push(biter(&celler.into_iter().filter(|c| !c.is_empty()).collect::<Vec<_>>().join("  ·  "), stiler));
            continue;
        }
        let hasher = linje.bytes().take_while(|c| *c == b'#').count();
        ut.push(if (1..=3).contains(&hasher) && linje[hasher..].starts_with(' ') {
            biter(linje[hasher + 1..].trim(), &[["h1", "h2", "h3"][hasher - 1]])
        } else if let Some(sitat) = linje.strip_prefix("> ") {
            biter(sitat, &["quote"])
        } else if let Some(punkt) = linje.trim_start().strip_prefix("- ").or_else(|| linje.trim_start().strip_prefix("* ")) {
            let mut b = vec![Bit { tekst: "\u{2022}\t".into(), stiler: vec!["list"] }];
            b.extend(biter(punkt, &["list"]));
            b
        } else if linje.trim().is_empty() {
            vec![Bit { tekst: String::new(), stiler: vec!["gap"] }]
        } else {
            biter(linje, &[])
        });
    }
    ut
}

/// Kommandonavnet i loggen, sagt som det som skjedde. Ukjente navn vises som de er.
fn hva_skjedde(kommando: &str) -> String {
    match kommando {
        "start" => tr!("Selskapet satt opp"),
        "foer" => tr!("Regnskapet ført"),
        "sjekk" => tr!("Regnskapet kontrollert"),
        "bilag" => tr!("Bilag"),
        "regnskapsforer" => tr!("Regnskapsfører"),
        "protokoll" => tr!("Protokoll"),
        "config" => tr!("Tallgrunnlag"),
        "innsending" => tr!("Filer til myndighetene"),
        "send" => tr!("Innsending"),
        "laas" => tr!("Året låst"),
        "sikre" | "lager" | "lager-detaljer" | "lager-drift" => tr!("Lagring"),
        "maskinporten" => "Maskinporten".to_string(),
        annet => annet.to_string(),
    }
}

/// Tidspunktet fra loggen (UTC) på maskinens klokke, skrevet som dato og klokkeslett.
fn lokal_tid(tid: &str) -> String {
    chrono::DateTime::parse_from_str(tid, "%Y-%m-%d %H:%M:%S%:z")
        .map(|t| t.with_timezone(&chrono::Local).format("%d.%m.%Y kl. %H.%M").to_string())
        .unwrap_or_else(|_| tid.split('+').next().unwrap_or(tid).to_string())
}

/// Loggen slik `ekorn logg` skriver den, som Markdown: én overskrift per oppføring, med
/// tidspunktet under og linjene som punkter.
pub fn logg_som_markdown(logg: &str) -> String {
    let mut ut = String::new();
    for linje in logg.lines() {
        let er_hode = linje.len() > 10 && linje.as_bytes()[4] == b'-' && linje[..4].bytes().all(|b| b.is_ascii_digit());
        if er_hode {
            let mut deler = linje.split("  ").map(str::trim).filter(|d| !d.is_empty());
            let (tid, hva, utfall) = (deler.next().unwrap_or_default(), deler.next().unwrap_or_default(), deler.next().unwrap_or_default());
            // Kommandoen fra loggen blir til det som skjedde, og utfallet nevnes bare når noe ikke gikk.
            let (kommando, aar) = hva.split_once(' ').unwrap_or((hva, ""));
            let hode = [hva_skjedde(kommando), aar.to_string()].into_iter().filter(|d| !d.is_empty()).collect::<Vec<_>>().join(" ");
            ut += &if utfall == "OK" { format!("### {hode}\n*{}*\n", lokal_tid(tid)) } else { format!("### {hode}: {utfall}\n*{}*\n", lokal_tid(tid)) };
        } else if let Some(inni) = linje.strip_prefix("    ") {
            let inni = inni.trim_start_matches("- ").trim();
            ut += &match inni.strip_prefix("fil: ") {
                Some(fil) => format!("- `{fil}`\n"),
                None => format!("- {inni}\n"),
            };
        } else {
            ut += linje;
            ut.push('\n');
        }
    }
    ut
}

#[cfg(test)]
mod tester {
    use super::*;

    fn vist(tekst: &str) -> Vec<String> {
        linjer(tekst).iter().map(|l| l.iter().map(|b| format!("{}[{}]", b.tekst, b.stiler.join(","))).collect::<String>()).collect()
    }

    #[test]
    fn merkene_tas_bort_og_blir_til_stiler() {
        assert_eq!(vist("# Gjennomgang 2025\n\n## Til deg\n### Under\nVanlig **fet** og `kode` og *kursiv*.\n> Sitat"), [
            "Gjennomgang 2025[h1]",
            "[gap]",
            "Til deg[h2]",
            "Under[h3]",
            "Vanlig []fet[bold] og []kode[code] og []kursiv[italic].[]",
            "Sitat[quote]",
        ]);
    }

    #[test]
    fn punkter_faar_merke_og_hengende_innrykk() {
        assert_eq!(vist("- **Svar: Nei.** Resten\n- Ikke valgt"), ["\u{2022}\t[list]Svar: Nei.[list,bold] Resten[list]", "\u{2022}\t[list]Ikke valgt[list]"]);
    }

    #[test]
    fn en_tabell_vises_rad_for_rad_uten_streken() {
        assert_eq!(vist("| Dato | Beløp |\n|---|---|\n| 2025-01-15 | -50 |\n\nEtter"), ["Dato  ·  Beløp[table,bold]", "2025-01-15  ·  -50[table]", "[gap]", "Etter[]"]);
    }

    #[test]
    fn et_merke_uten_slutt_er_vanlig_tekst() {
        assert_eq!(vist("5 * 3 = 15, og ** er ikke fet, `heller"), ["5 * 3 = 15, og ** er ikke fet, `heller[]"]);
        assert_eq!(vist("-50 kr og #hashtag"), ["-50 kr og #hashtag[]"]);
        assert_eq!(vist("Eier 24847799354"), ["Eier [fødselsnummer skjult][]"]);
    }

    #[test]
    fn loggen_blir_overskrifter_og_punkter() {
        let logg = "Viser de 2 nyeste av 9 oppføringer. Hele loggen ligger i logg/ekorn.jsonl.\n\n2026-12-19 12:03:02+00:00  foer 2025  OK\n    Regnskapet er skrevet til 2025/regnskap.md.\n    fil: 2025/regnskap.md  sha256 08491f874295\n\n2026-12-19 12:02:57+00:00  sjekk 2025  AVVIK\n    - Balansen går ikke opp.\n";
        let md = crate::sprak::med(crate::sprak::Sprak::Nb, || logg_som_markdown(logg));
        // Kommandoen er sagt som det som skjedde, OK nevnes ikke, og tiden er maskinens.
        assert!(md.contains("### Regnskapet ført 2025\n*19.12.2026 kl. ") && md.contains("### Regnskapet kontrollert 2025: AVVIK\n*19.12.2026 kl. "), "{md}");
        assert!(md.contains("- Regnskapet er skrevet til 2025/regnskap.md.\n- `2025/regnskap.md  sha256 08491f874295`\n") && md.ends_with("- Balansen går ikke opp.\n"), "{md}");
        assert!(!md.contains("foer") && !md.contains("+00:00"), "{md}");
        assert_eq!(logg_som_markdown("Loggen er tom.\n"), "Loggen er tom.\n");
    }
}
