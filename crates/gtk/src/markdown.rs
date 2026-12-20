//! Markdown vist formatert, til lesing: gjennomgangen og loggen. Stilene er de samme som
//! i notatene i Elg (crates/gtk/src/markdown.rs): tre overskrifter på utseendets skala,
//! fet, kursiv, kode, sitat og punktlister med hengende innrykk. Her skrives det ikke, så
//! merkene (`##`, `**`) tas bort i stedet for å skjules, og en tabell vises rad for rad.

use gtk::prelude::*;

use ekorn_core::tr;

use crate::deler::uten_fnr;
use crate::utseende::uts;

/// Plassen et punktmerke tar, og dermed hvor langt inn linjene under det starter.
const PUNKT: i32 = 18;

/// En bit av en linje, med stilene den har.
#[derive(Debug, PartialEq)]
struct Bit {
    tekst: String,
    stiler: Vec<&'static str>,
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

/// Linjene slik de vises: merkene er borte, og hver linje har stilene sine.
fn linjer(tekst: &str) -> Vec<Vec<Bit>> {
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

/// En tekstvisning med Markdown-teksten formatert. Den kan merkes og kopieres, men ikke
/// endres. Elleve sifre på rad vises aldri.
pub fn vis(tekst: &str) -> gtk::TextView {
    let view = gtk::TextView::builder().editable(false).cursor_visible(false).wrap_mode(gtk::WrapMode::WordChar).top_margin(8).bottom_margin(8).css_classes(["notepad"]).build();
    let b = view.buffer();
    let graa = gtk::gdk::RGBA::new(0.5, 0.5, 0.5, 1.0);
    // Skalaen fra utseendet: hver overskrift så mye større enn den under, satt tettere
    // enn teksten, med luft over.
    let [h3, h2, h1] = uts(|u| u.overskrifter());
    b.create_tag(Some("h1"), &[("weight", &800), ("scale", &h1), ("line-height", &1.15f32), ("pixels-below-lines", &4)]);
    b.create_tag(Some("h2"), &[("weight", &700), ("scale", &h2), ("line-height", &1.2f32), ("pixels-above-lines", &6), ("pixels-below-lines", &2)]);
    b.create_tag(Some("h3"), &[("weight", &700), ("scale", &h3), ("line-height", &1.25f32), ("pixels-above-lines", &2)]);
    b.create_tag(Some("bold"), &[("weight", &650)]);
    b.create_tag(Some("gap"), &[("scale", &0.5)]);
    b.create_tag(Some("italic"), &[("style", &gtk::pango::Style::Italic)]);
    b.create_tag(Some("code"), &[("family", &"monospace"), ("scale", &0.92)]);
    b.create_tag(Some("quote"), &[("style", &gtk::pango::Style::Italic), ("foreground-rgba", &graa), ("left-margin", &14)]);
    b.create_tag(Some("list"), &[("left-margin", &PUNKT), ("indent", &-PUNKT)]);
    b.create_tag(Some("table"), &[("scale", &0.92), ("left-margin", &PUNKT), ("indent", &-PUNKT), ("pixels-above-lines", &3), ("pixels-below-lines", &3)]);
    let mut tabs = gtk::pango::TabArray::new(1, true);
    tabs.set_tab(0, gtk::pango::TabAlign::Left, PUNKT);
    view.set_tabs(&tabs);
    let mut slutt = b.end_iter();
    for (n, linje) in linjer(&uten_fnr(tekst)).iter().enumerate() {
        if n > 0 {
            b.insert(&mut slutt, "\n");
        }
        for bit in linje {
            b.insert_with_tags_by_name(&mut slutt, &bit.tekst, &bit.stiler);
        }
    }
    view
}

/// Loggen slik `ekorn logg` skriver den, som Markdown: én overskrift per oppføring, med
/// tidspunktet under og linjene som punkter.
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
    let iso = tid.replacen(' ', "T", 1);
    gtk::glib::DateTime::from_iso8601(&iso, None).and_then(|t| t.to_local()).and_then(|t| t.format("%d.%m.%Y kl. %H.%M")).map(|t| t.to_string()).unwrap_or_else(|_| tid.split('+').next().unwrap_or(tid).to_string())
}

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
    }

    #[test]
    fn loggen_blir_overskrifter_og_punkter() {
        let logg = "Viser de 2 nyeste av 9 oppføringer. Hele loggen ligger i logg/ekorn.jsonl.\n\n2026-12-19 12:03:02+00:00  foer 2025  OK\n    Regnskapet er skrevet til 2025/regnskap.md.\n    fil: 2025/regnskap.md  sha256 08491f874295\n\n2026-12-19 12:02:57+00:00  sjekk 2025  AVVIK\n    - Balansen går ikke opp.\n";
        let md = logg_som_markdown(logg);
        // Kommandoen er sagt som det som skjedde, OK nevnes ikke, og tiden er maskinens.
        assert!(md.contains("### Regnskapet ført 2025\n*19.12.2026 kl. ") && md.contains("### Regnskapet kontrollert 2025: AVVIK\n*19.12.2026 kl. "), "{md}");
        assert!(md.contains("- Regnskapet er skrevet til 2025/regnskap.md.\n- `2025/regnskap.md  sha256 08491f874295`\n") && md.ends_with("- Balansen går ikke opp.\n"), "{md}");
        assert!(!md.contains("foer") && !md.contains("+00:00"), "{md}");
        assert_eq!(logg_som_markdown("Loggen er tom.\n"), "Loggen er tom.\n");
    }
}
