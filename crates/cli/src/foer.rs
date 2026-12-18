//! `bodil foer <år>`: veiviseren i terminalen. All logikk ligger i kjernen
//! (`bodil_core::veiviser`). Her vises ett spørsmål om gangen, og svaret leses.

use std::io::{BufRead, Write};
use std::path::Path;

use bodil_core::kjerne::{self, Kontroll};
use bodil_core::regnskap::kr;
use bodil_core::veiviser::{self, Feltslag, Spoersmaal, Veiviser};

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

const LOVER: [(&str, &str); 6] = [("asl", "aksjeloven"), ("rskl", "regnskapsloven"), ("sktl", "skatteloven"), ("bokfl", "bokføringsloven"), ("bokff", "bokføringsforskriften"), ("sktfvl", "skatteforvaltningsloven")];

/// «asl 8-1» som «aksjeloven § 8-1».
fn lovnavn(henvisning: &str) -> String {
    match henvisning.split_once(' ') {
        Some((lov, paragraf)) => format!("{} § {paragraf}", LOVER.iter().find(|(k, _)| *k == lov).map(|(_, n)| *n).unwrap_or(lov)),
        None => henvisning.to_string(),
    }
}

/// Ja og nei som svar, når spørsmålet har nettopp de to valgene.
fn ja_nei(s: &Spoersmaal) -> Option<(usize, usize)> {
    if s.valg.len() != 2 {
        return None;
    }
    let ja = s.valg.iter().position(|v| v.tekst.starts_with("Ja"))?;
    let nei = s.valg.iter().position(|v| v.tekst.starts_with("Nei"))?;
    Some((ja, nei))
}

fn vis_spoersmaal(rot: &Path, s: &Spoersmaal, nr: usize, i_alt: usize) {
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
        let navn: Vec<String> = s.lov.iter().map(|l| lovnavn(l)).collect();
        if rot.join("scripts/lov.py").exists() {
            println!("\n  Loven: {}. Slå opp med f.eks. python3 scripts/lov.py {}", navn.join(", "), s.lov[0]);
        } else {
            println!("\n  Loven: {}. Teksten står på lovdata.no.", navn.join(", "));
        }
    }
}

fn vis_nye_ferdige(vv: &Veiviser, vist: &mut usize) {
    for f in &vv.ferdige[(*vist).min(vv.ferdige.len())..] {
        println!("  ✓ {} → {}", f.tittel, f.utfall);
        if f.automatisk {
            println!("{}", brekk(&format!("Ført etter regel: {}", f.grunn), "      "));
        }
        if let Some(flagg) = &f.flagg {
            println!("{}", brekk(&format!("Merk: {flagg}"), "      "));
        }
    }
    *vist = vv.ferdige.len();
}

/// Det som gjenstår etter at regnskapet er skrevet, med fristene.
fn gjenstaar(rot: &Path, aar: i32, vv: &Veiviser) -> String {
    let frist = |navn: &str| kjerne::frister_for(aar).into_iter().find(|(_, n)| n.contains(navn)).map(|(d, _)| d.format("%d.%m.%Y").to_string()).unwrap_or_default();
    let mut ut = format!("\nDette gjenstår for {aar}:\n");
    let paakrevd = vv.bilag.iter().filter(|b| b.paakrevd).count();
    // Kjøres --skriv på nytt, kan bilagene allerede være lagt ved.
    let mangler = kjerne::bilag(rot, aar).map(|r| r.iter().filter(|r| r.krav.paakrevd && r.filer.is_empty()).count()).unwrap_or(paakrevd);
    if vv.bilag.is_empty() {
        ut += "  1. Bilag: året trenger ingen utover bankens egne utskrifter.\n";
    } else if mangler == 0 {
        ut += &format!("  1. Bilagene: alle påkrevde er lagt ved (bodil bilag {aar} viser lista).\n");
    } else {
        ut += &format!("  1. Legg ved bilagene ({mangler} påkrevde mangler, {} anbefalte): bodil bilag {aar}\n", vv.bilag.len() - paakrevd);
    }
    let flagg: Vec<&str> = vv.ferdige.iter().filter_map(|f| f.flagg.as_deref()).collect();
    if !flagg.is_empty() {
        ut = format!("\nMerk, og ta det med regnskapsføreren:\n{}\n{ut}", flagg.iter().map(|f| brekk(&format!("- {f}"), "  ")).collect::<Vec<_>>().join("\n"));
    }
    ut += &format!("  2. La gjerne regnskapsføreren se over: bodil gjennomgang {aar} --til gjennomgang-{aar}.md\n");
    ut += &format!("  3. Protokoll for generalforsamlingen (frist {}): bodil protokoll {aar}\n", frist("generalforsamling"));
    ut += &format!("  4. Tallgrunnlag og filer til myndighetene: bodil config {aar}, så bodil innsending {aar}\n");
    ut += &format!("       Aksjonærregisteroppgaven: frist {}\n       Skattemeldingen: frist {}\n       Årsregnskapet til Regnskapsregisteret: frist {}\n", frist("Aksjonærregister"), frist("Skattemeldingen"), frist("Årsregnskapet"));
    ut += &format!("  5. Lås året når alt er sendt inn og bekreftet: bodil laas {aar}\n");
    if let Some((_, skatt)) = vv.noekkeltall.iter().find(|(n, v)| n == "Skattekostnad" && *v > 0) {
        ut += &format!("\nBetalbar skatt for {aar} er {}. Den står som gjeld i balansen til den er betalt til Skatteetaten.\n", kr(*skatt));
    }
    ut += "\nbodil (uten noe mer) viser når som helst hvor du står.";
    ut
}

fn skriv(rot: &Path, aar: i32, overskriv: bool, dato: &str) -> Result<Utfall, String> {
    let vv = kjerne::veiviser_naa(rot, aar)?;
    let Kontroll { linjer, avvik, filer } = kjerne::veiviser_skriv(rot, aar, overskriv, dato)?;
    linjer.iter().for_each(|l| println!("{l}"));
    if avvik.is_empty() {
        println!("{}", gjenstaar(rot, aar, &vv));
    } else {
        avvik.iter().for_each(|a| println!("  - {a}"));
    }
    Ok(Utfall { kode: i32::from(!avvik.is_empty()), linjer, avvik, filer })
}

pub fn kjor(rot: &Path, aar: i32, args: &[String], dato: &str) -> Result<Utfall, String> {
    let har = |flagg: &str| args.iter().any(|a| a == flagg);
    if dato.get(..4).and_then(|a| a.parse::<i32>().ok()).is_some_and(|i_aar| aar >= i_aar) {
        return Err(format!("{aar} er ikke over. Et regnskapsår føres når det er slutt, etter 31.12.{aar}."));
    }
    if let Some(i) = args.iter().position(|a| a == "--bank") {
        let fil = args.get(i + 1).ok_or("--bank trenger fila fra banken.")?;
        let antall = kjerne::veiviser_hent_bank(rot, aar, Path::new(fil))?;
        // Med --neste og --svar er standard ut bare JSON.
        let melding = format!("{antall} linjer er lagt i {aar}/bankeksport.csv. Fila fra banken står urørt.\n");
        if args.iter().any(|a| a == "--neste" || a == "--svar") {
            eprintln!("{melding}");
        } else {
            println!("{melding}");
        }
    }
    let g = kjerne::veiviser_grunnlag(rot, aar)?;
    if let Some(i) = args.iter().position(|a| a == "--angre") {
        let id = args.get(i + 1).ok_or("--angre trenger id-en til svaret, f.eks. linje-4.")?;
        return match kjerne::veiviser_angre(rot, aar, Some(id))? {
            Some(_) => {
                println!("Svaret på {id} er tatt tilbake. Kjør bodil foer {aar} for å svare på nytt.");
                Ok(Utfall { kode: 0, linjer: vec![format!("Svaret på {id} er tatt tilbake.")], avvik: Vec::new(), filer: Vec::new() })
            }
            None => Err(format!("Det finnes ikke noe svar med id «{id}». Id-ene står i {aar}/{}.", kjerne::SVARFIL)),
        };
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
    println!("Regnskap {aar} for {}\n{} linjer i bankeksporten. Bodil fører det reglene avgjør (merket ✓), og spør deg om resten. Alle linjene teller som steg.", g.selskap.navn, g.bank.len());
    if let Some(merk) = kjerne::eksempeldata(&g.selskap) {
        println!("\n{}", brekk(&merk, ""));
    }
    println!();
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
    // Det som ble svart i denne økta, til loggen.
    let mut svart: Vec<String> = Vec::new();
    let pause = |svart: Vec<String>, vv: &Veiviser| {
        if vv.ferdige.iter().any(|f| !f.automatisk) {
            println!("\nSvarene er lagret i {aar}/{}. Kjør bodil foer {aar} for å fortsette.", kjerne::SVARFIL);
        } else {
            println!("\nIngen svar er gitt ennå. Kjør bodil foer {aar} når du vil begynne.");
        }
        let mut linjer = svart;
        linjer.push(format!("{} av {} steg er ferdige.", vv.ferdige.len(), vv.steg_i_alt.max(vv.ferdige.len())));
        Ok(Utfall { kode: 0, linjer, avvik: Vec::new(), filer: Vec::new() })
    };
    // Tar tilbake det siste svaret, og viser lista på nytt bare fra det steget.
    let angre = |vv: &Veiviser, vist: &mut usize, svart: &mut Vec<String>| -> Result<(), String> {
        match kjerne::veiviser_angre(rot, aar, None)? {
            Some(id) => {
                let tittel = vv.ferdige.iter().find(|f| f.id == id).map(|f| f.tittel.clone()).or_else(|| vv.neste.as_ref().filter(|s| s.id == id).map(|s| s.tittel.clone())).unwrap_or(id.clone());
                println!("Svaret på «{tittel}» er tatt tilbake.");
                svart.push(format!("Angret svaret på «{tittel}»."));
                *vist = vv.ferdige.iter().position(|f| f.id == id).unwrap_or(vv.ferdige.len()).min(*vist);
            }
            None => println!("Det er ingen svar å angre."),
        }
        Ok(())
    };
    loop {
        let vv = kjerne::veiviser_naa(rot, aar)?;
        vis_nye_ferdige(&vv, &mut vist);
        vv.merknader.iter().for_each(|m| println!("{}", brekk(&format!("Merk: {m}"), "  ")));
        if let Some(grunn) = &vv.utenfor {
            println!();
            grunn.lines().for_each(|l| println!("{}", brekk(l, "")));
            if let Some(id) = &vv.utenfor_svar {
                println!("\nTa tilbake svaret med: bodil foer {aar} --angre {id}");
            }
            svart.push(grunn.lines().next().unwrap_or_default().to_string());
            return Ok(Utfall { kode: 1, linjer: svart, avvik: vec![grunn.lines().next().unwrap_or_default().to_string()], filer: Vec::new() });
        }
        let Some(s) = &vv.neste else {
            println!("\nAlt er besvart. Slik blir {aar}:");
            for (navn, verdi) in &vv.noekkeltall {
                println!("  {navn:<38}{:>16}", kr(*verdi));
            }
            if std::fs::read_to_string(rot.join(aar.to_string()).join("regnskap.md")).ok() == vv.regnskap_md {
                println!("\n{aar}/regnskap.md er allerede skrevet fra disse svarene, og er uendret.\nVil du endre et svar: bodil foer {aar} --angre <id> (id-ene står i {aar}/{}).", kjerne::SVARFIL);
                println!("{}", gjenstaar(rot, aar, &vv));
                svart.push(format!("{aar}/regnskap.md er allerede skrevet fra disse svarene."));
                return Ok(Utfall { kode: 0, linjer: svart, avvik: Vec::new(), filer: Vec::new() });
            }
            loop {
                match les(&format!("\nSkrive {aar}/regnskap.md og kontrollere det? (j = ja, n = ikke nå, a = angre forrige svar) ")).as_deref() {
                    Some("j" | "J" | "ja" | "Ja") => {
                        let mut u = skriv(rot, aar, har("--overskriv"), dato)?;
                        svart.append(&mut u.linjer);
                        u.linjer = svart;
                        return Ok(u);
                    }
                    Some("a" | "A") => {
                        angre(&vv, &mut vist, &mut svart)?;
                        break;
                    }
                    Some("n" | "N" | "nei" | "Nei" | "q" | "Q") | None => {
                        println!("Ingenting er skrevet. Svarene står i {aar}/{}. Skriv regnskapet senere med: bodil foer {aar} --skriv", kjerne::SVARFIL);
                        svart.push("Alt er besvart, regnskapet er ikke skrevet.".into());
                        return Ok(Utfall { kode: 0, linjer: svart, avvik: Vec::new(), filer: Vec::new() });
                    }
                    Some(_) => println!("  Svar j, n eller a."),
                }
            }
            continue;
        };
        vis_spoersmaal(rot, s, vv.ferdige.len() + 1, vv.steg_i_alt.max(vv.ferdige.len() + 1));
        // Er det bare ett valg, spørres det rett om feltet.
        let bare_ett = s.valg.len() == 1 && s.valg[0].sperret.is_none() && !s.valg[0].felt.is_empty();
        let ja_nei = ja_nei(s);
        let valgt = loop {
            if bare_ett {
                break Some(&s.valg[0]);
            }
            let Some(svar) = les(&format!("\nSvar med et tall fra 1 til {}{} (a = angre forrige svar, q = avslutt): ", s.valg.len(), if ja_nei.is_some() { " (eller ja/nei)" } else { "" })) else {
                return pause(svart, &vv);
            };
            let nr = match (svar.to_lowercase().as_str(), ja_nei) {
                ("q", _) => return pause(svart, &vv),
                ("a", _) => break None,
                ("ja" | "j", Some((ja, _))) => Some(ja),
                ("nei" | "n", Some((_, nei))) => Some(nei),
                (tall, _) => tall.parse::<usize>().ok().and_then(|n| n.checked_sub(1)),
            };
            match nr.and_then(|n| s.valg.get(n).map(|v| (n, v))) {
                Some((n, v)) if v.sperret.is_some() => println!("{}", brekk(&format!("Valg {} kan ikke brukes: {}", n + 1, v.sperret.as_deref().unwrap_or_default()), "  ")),
                Some((_, v)) => break Some(v),
                None => println!("  «{svar}» er ikke et av valgene."),
            }
        };
        let Some(valgt) = valgt else {
            angre(&vv, &mut vist, &mut svart)?;
            continue;
        };
        // Feltene, ett om gangen. En skrivefeil spørres om igjen med en gang.
        let mut felt: Vec<(String, String)> = Vec::new();
        let mut avbrutt = false;
        'felt: for f in &valgt.felt {
            let hint = match &f.slag {
                Feltslag::Belop => " (kroner)",
                Feltslag::Dato => " (DD.MM.ÅÅÅÅ)",
                _ => "",
            };
            if let Feltslag::Valg(alternativer) = &f.slag {
                println!("  {}", f.ledetekst);
                alternativer.iter().enumerate().for_each(|(i, (_, tekst))| println!("    {}) {tekst}", i + 1));
            }
            let verdi = loop {
                let ledetekst = match &f.slag {
                    Feltslag::Valg(a) => format!("  Svar med et tall fra 1 til {} (a = tilbake): ", a.len()),
                    _ => format!("  {}{hint}{} (a = tilbake{}): ", f.ledetekst, if f.valgfritt { ", tomt = 0" } else { "" }, if bare_ett { ", q = avslutt" } else { "" }),
                };
                let Some(svar) = les(&ledetekst) else { return pause(svart, &vv) };
                match svar.to_lowercase().as_str() {
                    "a" => {
                        avbrutt = true;
                        break 'felt;
                    }
                    "q" if bare_ett => return pause(svart, &vv),
                    _ => {}
                }
                let svar = match &f.slag {
                    Feltslag::Valg(a) => match svar.parse::<usize>().ok().and_then(|n| n.checked_sub(1)).and_then(|n| a.get(n)) {
                        Some((id, _)) => id.clone(),
                        None => {
                            println!("    «{svar}» er ikke et av alternativene.");
                            continue;
                        }
                    },
                    _ => svar,
                };
                match veiviser::kontroller_felt(f, &svar) {
                    Ok(()) => break svar,
                    Err(feil) => println!("{}", brekk(&feil, "    ")),
                }
            };
            felt.push((f.id.clone(), verdi));
        }
        if avbrutt {
            // Med bare ett valg er «tilbake» det samme som å angre forrige svar.
            if bare_ett {
                angre(&vv, &mut vist, &mut svart)?;
            }
            continue;
        }
        let felt_ref: Vec<(&str, &str)> = felt.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
        match kjerne::veiviser_svar(rot, aar, s, &valgt.id, &felt_ref)? {
            kjerne::Svarutfall::Avvist(grunn) => println!("\n{}", brekk(&format!("Svaret kunne ikke brukes: {grunn}"), "  ")),
            kjerne::Svarutfall::Lagret(_) => {
                let verdier = felt.iter().filter(|(_, v)| !v.is_empty()).map(|(k, v)| format!(" {k}={v}")).collect::<String>();
                svart.push(format!("Svar på «{}»: {}{verdier}", s.tittel, valgt.tekst));
                if s.id == "ubetalte" && valgt.id == "legg_til" {
                    println!("  ✓ Lagt til: {}", felt.iter().map(|(_, v)| v.as_str()).collect::<Vec<_>>().join(", "));
                }
            }
        }
    }
}
