//! `bodil foer <år>`: veiviseren i terminalen. All logikk ligger i kjernen
//! (`bodil_core::veiviser`). Her vises ett spørsmål om gangen, og svaret leses.

use std::io::{BufRead, Write};
use std::path::Path;

use bodil_core::kjerne::{self, Kontroll};
use bodil_core::regnskap::kr;
use bodil_core::veiviser::{self, Feltslag, Spoersmaal, Svar, Veiviser};

/// Det som skal vises og føres i loggen når kommandoen er ferdig.
pub struct Utfall {
    pub kode: i32,
    pub linjer: Vec<String>,
    pub avvik: Vec<String>,
    pub filer: Vec<std::path::PathBuf>,
}

fn brekk(tekst: &str, innrykk: &str) -> String {
    let mut ut = String::new();
    let mut lengde = 0;
    for ord in tekst.split_whitespace() {
        if lengde > 0 && lengde + ord.chars().count() + 1 > 78 {
            ut.push('\n');
            lengde = 0;
        }
        ut += if lengde == 0 { innrykk } else { " " };
        ut += ord;
        lengde += ord.chars().count() + 1;
    }
    ut
}

fn vis_spoersmaal(s: &Spoersmaal, nr: usize, i_alt: usize) {
    println!("\nSteg {nr} av {i_alt}: {}", s.tittel);
    println!("{}", brekk(&s.tekst, ""));
    for h in &s.hjelp {
        println!("\n{}", brekk(h, "  "));
    }
    println!();
    for (i, v) in s.valg.iter().enumerate() {
        if s.valg.len() == 1 && !v.felt.is_empty() && v.sperret.is_none() {
            continue;
        }
        println!("  {}) {}", i + 1, v.tekst);
        println!("{}", brekk(&v.forklaring, "       "));
        if let Some(grunn) = &v.sperret {
            println!("{}", brekk(&format!("Kan ikke velges: {grunn}"), "       "));
        }
    }
    if !s.lov.is_empty() {
        println!("\n  Loven: {}. Slå opp med f.eks. python3 scripts/lov.py {}", s.lov.join(", "), s.lov[0]);
    }
    if let Some(feil) = &s.feil {
        println!("\n{}", brekk(&format!("Svaret kunne ikke brukes: {feil}"), "  "));
    }
}

fn vis_nye_ferdige(vv: &Veiviser, vist: &mut usize) {
    for f in &vv.ferdige[(*vist).min(vv.ferdige.len())..] {
        println!("  ✓ {} → {}", f.tittel, f.utfall);
        if f.automatisk {
            println!("{}", brekk(&f.grunn, "      "));
        }
    }
    *vist = vv.ferdige.len();
}

fn skriv(rot: &Path, aar: i32, overskriv: bool, dato: &str) -> Result<Utfall, String> {
    let Kontroll { linjer, avvik, filer } = kjerne::veiviser_skriv(rot, aar, overskriv, dato)?;
    linjer.iter().for_each(|l| println!("{l}"));
    if avvik.is_empty() {
        println!("\nNeste steg: protokollen for generalforsamlingen, og deretter filene til myndighetene (bodil innsending {aar}).\nBe gjerne regnskapsføreren se over: bodil gjennomgang {aar} lager en samlet oversikt.");
    } else {
        avvik.iter().for_each(|a| println!("  - {a}"));
    }
    Ok(Utfall { kode: i32::from(!avvik.is_empty()), linjer, avvik, filer })
}

fn angre_siste(rot: &Path, aar: i32, g: &mut veiviser::Grunnlag, vist: &mut usize) -> Result<(), String> {
    match g.svar.0.last().map(|s| s.id.clone()) {
        Some(id) => {
            g.svar.angre(&id);
            kjerne::veiviser_lagre(rot, aar, &g.svar)?;
            println!("Svaret på {id} er tatt tilbake.\n");
            *vist = 0;
        }
        None => println!("Det er ingen svar å angre."),
    }
    Ok(())
}

pub fn kjor(rot: &Path, aar: i32, args: &[String], dato: &str) -> Result<Utfall, String> {
    let har = |flagg: &str| args.iter().any(|a| a == flagg);
    let mut g = kjerne::veiviser_grunnlag(rot, aar)?;
    if let Some(i) = args.iter().position(|a| a == "--angre") {
        let id = args.get(i + 1).ok_or("--angre trenger id-en til svaret, f.eks. linje-4.")?;
        g.svar.angre(id);
        kjerne::veiviser_lagre(rot, aar, &g.svar)?;
        println!("Svaret på {id} er tatt tilbake. Kjør bodil foer {aar} for å svare på nytt.");
        return Ok(Utfall { kode: 0, linjer: vec![format!("Svaret på {id} er tatt tilbake.")], avvik: Vec::new(), filer: Vec::new() });
    }
    if har("--neste") {
        let vv = veiviser::kjor(&g)?;
        println!("{:#}", veiviser::til_json(&vv, None));
        return Ok(Utfall { kode: 0, linjer: Vec::new(), avvik: Vec::new(), filer: Vec::new() });
    }
    if let Some(i) = args.iter().position(|a| a == "--svar") {
        let vv = veiviser::kjor(&g)?;
        let avvis = |vv: &Veiviser, grunn: String| {
            println!("{:#}", veiviser::til_json(vv, Some(&grunn)));
            Ok(Utfall { kode: 1, linjer: vec![format!("Svaret ble avvist: {grunn}")], avvik: vec![grunn], filer: Vec::new() })
        };
        let (Some(id), Some(valg)) = (args.get(i + 1), args.get(i + 2)) else {
            return avvis(&vv, format!("--svar trenger spørsmålets id og valgets id: bodil foer {aar} --svar <id> <valg-id> [felt=verdi ...]"));
        };
        let Some(s) = vv.neste.as_ref().filter(|s| &s.id == id) else {
            let venter = vv.neste.as_ref().map(|s| format!("Spørsmålet som venter er «{}».", s.id)).unwrap_or_else(|| "Ingen spørsmål venter.".into());
            return avvis(&vv, format!("Svaret gjelder «{id}». {venter}"));
        };
        let mut felt: Vec<(&str, &str)> = Vec::new();
        for a in args[i + 3..].iter().take_while(|a| !a.starts_with("--")) {
            match a.split_once('=') {
                Some((k, v)) => felt.push((k, v)),
                None => return avvis(&vv, format!("«{a}» er ikke på formen felt=verdi.")),
            }
        }
        return match kjerne::veiviser_svar(rot, aar, s, valg, &felt)? {
            kjerne::Svarutfall::Avvist(grunn) => avvis(&vv, grunn),
            kjerne::Svarutfall::Lagret(etter) => {
                println!("{:#}", veiviser::til_json(&etter, None));
                let felt = felt.iter().map(|(k, v)| format!(" {k}={v}")).collect::<String>();
                Ok(Utfall { kode: 0, linjer: vec![format!("Svar på {id}: {valg}{felt}")], avvik: Vec::new(), filer: Vec::new() })
            }
        };
    }
    if har("--skriv") {
        return skriv(rot, aar, har("--overskriv"), dato);
    }
    println!("Regnskap {aar} for {}\n{} linjer i bankeksporten. Bodil fører det reglene avgjør, og spør om resten.\n", g.selskap.navn, g.bank.len());
    let inn = std::io::stdin();
    let mut inn = inn.lock();
    let mut les = |ledetekst: &str| -> Option<String> {
        print!("{ledetekst}");
        std::io::stdout().flush().ok();
        let mut linje = String::new();
        match inn.read_line(&mut linje) {
            Ok(n) if n > 0 => Some(linje.trim().to_string()),
            _ => None,
        }
    };
    let mut vist = 0;
    let lagret = || format!("Svarene er lagret i {aar}/{}. Kjør bodil foer {aar} for å fortsette.", kjerne::SVARFIL);
    loop {
        let vv = veiviser::kjor(&g)?;
        vis_nye_ferdige(&vv, &mut vist);
        vv.merknader.iter().for_each(|m| println!("{}", brekk(&format!("Merk: {m}"), "  ")));
        if let Some(grunn) = &vv.utenfor {
            println!("\n{}", brekk(grunn, ""));
            let siste = g.svar.0.last().map(|s| s.id.clone()).unwrap_or_default();
            println!("\nTa tilbake svaret med: bodil foer {aar} --angre {siste}");
            return Ok(Utfall { kode: 1, linjer: vec![grunn.clone()], avvik: vec![grunn.clone()], filer: Vec::new() });
        }
        let Some(s) = &vv.neste else {
            println!("\nAlt er besvart. Slik blir {aar}:");
            for (navn, verdi) in &vv.noekkeltall {
                println!("  {navn:<38}{:>16}", kr(*verdi));
            }
            return match les(&format!("\nSkrive {aar}/regnskap.md og kontrollere det? (j/n) ")).as_deref() {
                Some("j" | "J" | "ja" | "Ja") => skriv(rot, aar, har("--overskriv"), dato),
                _ => {
                    println!("Ingenting er skrevet. Svarene står i {aar}/{}. Skriv regnskapet senere med: bodil foer {aar} --skriv", kjerne::SVARFIL);
                    Ok(Utfall { kode: 0, linjer: vec!["Alt er besvart, regnskapet er ikke skrevet.".into()], avvik: Vec::new(), filer: Vec::new() })
                }
            };
        };
        vis_spoersmaal(s, vv.ferdige.len() + 1, vv.steg_i_alt.max(vv.ferdige.len() + 1));
        // Les et valg, og så feltene valget trenger. Er det bare ett valg, spørres det rett
        // om feltet: tom linje gir da menyen for å angre eller avslutte.
        let bare_ett = s.valg.len() == 1 && s.valg[0].sperret.is_none() && !s.valg[0].felt.is_empty();
        let valgt = loop {
            if bare_ett {
                break Some(&s.valg[0]);
            }
            let Some(svar) = les(&format!("\nSvar med et tall fra 1 til {} (a = angre forrige svar, q = avslutt): ", s.valg.len())) else {
                println!("\n{}", lagret());
                return Ok(Utfall { kode: 0, linjer: vec![format!("{} av {} steg er ferdige.", vv.ferdige.len(), vv.steg_i_alt)], avvik: Vec::new(), filer: Vec::new() });
            };
            match svar.as_str() {
                "q" | "Q" => {
                    println!("{}", lagret());
                    return Ok(Utfall { kode: 0, linjer: vec![format!("{} av {} steg er ferdige.", vv.ferdige.len(), vv.steg_i_alt)], avvik: Vec::new(), filer: Vec::new() });
                }
                "a" | "A" => break None,
                tall => match tall.parse::<usize>().ok().and_then(|n| n.checked_sub(1)).and_then(|n| s.valg.get(n).map(|v| (n, v))) {
                    Some((n, v)) if v.sperret.is_some() => println!("{}", brekk(&format!("Valg {} kan ikke brukes: {}", n + 1, v.sperret.as_deref().unwrap_or_default()), "  ")),
                    Some((_, v)) => break Some(v),
                    None => println!("  «{tall}» er ikke et av valgene."),
                },
            }
        };
        let Some(valgt) = valgt else {
            angre_siste(rot, aar, &mut g, &mut vist)?;
            continue;
        };
        let mut felt: Vec<(String, String)> = Vec::new();
        let mut angre = false;
        for f in &valgt.felt {
            let verdi = match &f.slag {
                Feltslag::Valg(alternativer) => {
                    println!("  {}", f.ledetekst);
                    alternativer.iter().enumerate().for_each(|(i, (_, tekst))| println!("    {}) {tekst}", i + 1));
                    loop {
                        let Some(svar) = les(&format!("  Svar med et tall fra 1 til {}: ", alternativer.len())) else { return Ok(Utfall { kode: 0, linjer: Vec::new(), avvik: Vec::new(), filer: Vec::new() }) };
                        if let Some((id, _)) = svar.parse::<usize>().ok().and_then(|n| n.checked_sub(1)).and_then(|n| alternativer.get(n)) {
                            break id.clone();
                        }
                    }
                }
                slag => {
                    let hint = match slag {
                        Feltslag::Belop => " (kroner)",
                        Feltslag::Dato => " (ÅÅÅÅ-MM-DD)",
                        _ => "",
                    };
                    let Some(svar) = les(&format!("  {}{hint}{}{}: ", f.ledetekst, if f.valgfritt { ", tomt = 0" } else { "" }, if bare_ett { " (a = angre forrige svar, q = avslutt)" } else { "" })) else {
                        println!("\n{}", lagret());
                        return Ok(Utfall { kode: 0, linjer: Vec::new(), avvik: Vec::new(), filer: Vec::new() });
                    };
                    if bare_ett && matches!(svar.as_str(), "q" | "Q") {
                        println!("{}", lagret());
                        return Ok(Utfall { kode: 0, linjer: Vec::new(), avvik: Vec::new(), filer: Vec::new() });
                    }
                    if bare_ett && matches!(svar.as_str(), "a" | "A") {
                        angre = true;
                        break;
                    }
                    svar
                }
            };
            felt.push((f.id.clone(), verdi));
        }
        if angre {
            angre_siste(rot, aar, &mut g, &mut vist)?;
            continue;
        }
        let felt_ref: Vec<(&str, &str)> = felt.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
        g.svar.legg_til(Svar::ny(s, &valgt.id, &felt_ref));
        // Et svar som ikke kan brukes (feil beløp, feil saldo) lagres ikke.
        let etter = veiviser::kjor(&g)?;
        if let Some(feil) = etter.neste.as_ref().filter(|n| n.id == s.id).and_then(|n| n.feil.clone()) {
            println!("\n{}", brekk(&format!("Svaret kunne ikke brukes: {feil}"), "  "));
            g.svar.0.pop();
            if s.id == "ubetalte" {
                continue;
            }
            g.svar.angre(&s.id);
            if let Some(gammelt) = kjerne::veiviser_grunnlag(rot, aar)?.svar.0.into_iter().find(|x| x.id == s.id) {
                g.svar.legg_til(gammelt);
            }
            continue;
        }
        kjerne::veiviser_lagre(rot, aar, &g.svar)?;
    }
}
