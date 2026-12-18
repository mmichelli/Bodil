//! Bodil på kommandolinja. Samme kjerne som appen.
//!
//!     bodil status | sjekk <år> | kontroller | laas <år> | ny-nokkel
//!     bodil sikre <år> --til <mappe> | les-kopi <fil>
//!     bodil innsending <år> [--til <mappe>] [--partsnummer <n>]
//!     bodil logg [<år>]
//!     bodil gjennomgang <år> [--til <fil>]
//!     bodil foer <år> [--skriv] [--overskriv] [--angre <id>]
//!
//! Alt som kontrollerer eller skriver noe, føres i loggen (`logg/bodil.jsonl`).

mod foer;

use bodil_core::logg::{self, Utfall};
use bodil_core::{gjennomgang, i_dag, kjerne, laas, sikre};
use std::path::PathBuf;

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let mut rot = std::env::current_dir().expect("fant ikke gjeldende mappe");
    if let Some(i) = args.iter().position(|a| a == "--mappe") {
        if i + 1 >= args.len() {
            avslutt("--mappe trenger en sti.");
        }
        rot = PathBuf::from(args.remove(i + 1));
        args.remove(i);
    }
    let rot = rot.canonicalize().unwrap_or_else(|_| avslutt("Fant ikke mappa."));
    let dato = i_dag().to_string();
    let aar = |i: usize| -> i32 {
        args.get(i).and_then(|a| a.parse().ok()).filter(|a| (1900..3000).contains(a)).unwrap_or_else(|| avslutt("Oppgi et årstall."))
    };
    let kommando = args.first().cloned().unwrap_or_else(|| "status".into());
    let aaret: Option<i32> = args.get(1).and_then(|a| a.parse().ok());
    // Det som skal i loggen: linjene som vises, avvikene og filene som ble skrevet.
    let (mut vist, mut avvik, mut filer): (Vec<String>, Vec<String>, Vec<PathBuf>) = (Vec::new(), Vec::new(), Vec::new());
    let mut si = |linje: String| {
        println!("{linje}");
        vist.push(linje);
    };
    let resultat: Result<i32, String> = match args.first().map(String::as_str).unwrap_or("status") {
        "status" => {
            for a in laas::aarsmapper(&rot) {
                let s = kjerne::status(&rot, a);
                let steg: Vec<String> = s.steg.iter().map(|x| format!("{} {}", if x.ferdig { "✓" } else { "·" }, x.navn)).collect();
                println!("{a}  {}\n      {}\n", steg.join("  "), s.neste.map(|n| format!("Neste: {n}")).unwrap_or_else(|| "Ferdig.".into()));
            }
            println!("Frister:");
            for f in kjerne::frister(i_dag()).iter().take(3) {
                println!("  {}  om {:>3} dager  {} (for {})", f.dato.format("%d.%m.%Y"), f.dager, f.navn, f.for_aar);
            }
            Ok(0)
        }
        "kontroller" => {
            let (funn, merknader) = laas::kontroller(&rot, args.iter().any(|a| a == "--streng"));
            merknader.iter().for_each(|m| si(format!("Merk: {m}")));
            if funn.is_empty() {
                si("OK: låste år er uendret.".into());
                Ok(0)
            } else {
                si(format!("{} endring(er) i låste år:", funn.len()));
                funn.iter().for_each(|f| si(format!("  - {f}")));
                avvik = funn;
                Ok(1)
            }
        }
        "laas" => laas::laas(&rot, aar(1), &dato).map(|m| {
            m.iter().for_each(|m| si(format!("Merk: {m}")));
            si(format!("Låst: {}/{}", aar(1), laas::LAASFIL));
            filer.push(rot.join(aar(1).to_string()).join(laas::LAASFIL));
            0
        }),
        "ny-nokkel" => sikre::ny_nokkel(&rot, &dato).map(|(sti, offentlig)| {
            si(format!("Nøkkel laget: {}", sti.display()));
            si(format!("Offentlig del: {offentlig}"));
            si("Skriv ut nøkkelfila og lagre den i en passordbehandler. Mister du den, kan ingen sikrede år leses.".into());
            0
        }),
        "sikre" => {
            let til = args.iter().position(|a| a == "--til").and_then(|i| args.get(i + 1)).unwrap_or_else(|| avslutt("Oppgi --til <mappe>."));
            sikre::sikre(&rot, aar(1), &PathBuf::from(til), &dato).map(|m| {
                si(m);
                0
            })
        }
        "sjekk" => kjerne::kontroller_aar(&rot, aar(1), &dato).map(|k| {
            k.linjer.into_iter().for_each(&mut si);
            filer = k.filer;
            if k.avvik.is_empty() {
                0
            } else {
                si(format!("{} avvik i {}:", k.avvik.len(), aar(1)));
                k.avvik.iter().for_each(|f| si(format!("  - {f}")));
                avvik = k.avvik;
                1
            }
        }),
        "innsending" => {
            let til = args.iter().position(|a| a == "--til").map(|i| PathBuf::from(args.get(i + 1).unwrap_or_else(|| avslutt("--til trenger en mappe."))));
            let partsnummer = args.iter().position(|a| a == "--partsnummer").map(|i| args.get(i + 1).and_then(|p| p.parse::<u64>().ok()).filter(|p| *p > 0).unwrap_or_else(|| avslutt("--partsnummer trenger et tall.")));
            kjerne::skriv_innsending(&rot, aar(1), til.as_deref(), partsnummer, &dato).map(|k| {
                k.linjer.into_iter().for_each(&mut si);
                filer = k.filer;
                avvik = k.avvik;
                i32::from(!avvik.is_empty())
            })
        }
        "les-kopi" => {
            let fil = args.get(1).unwrap_or_else(|| avslutt("Oppgi fila."));
            sikre::kontroller(&rot, &PathBuf::from(fil)).map(|funn| {
                if funn.is_empty() {
                    si("OK: kopien kan leses, og hver fil stemmer med låsen.".into());
                    0
                } else {
                    funn.iter().for_each(|f| si(format!("  - {f}")));
                    avvik = funn;
                    1
                }
            })
        }
        "foer" => foer::kjor(&rot, aar(1), &args[2..], &dato).map(|u| {
            vist.extend(u.linjer);
            avvik = u.avvik;
            filer = u.filer;
            u.kode
        }),
        "gjennomgang" => gjennomgang::bygg(&rot, aar(1), &dato).and_then(|g| {
            match args.iter().position(|a| a == "--til").map(|i| args.get(i + 1).unwrap_or_else(|| avslutt("--til trenger et filnavn."))) {
                Some(fil) => {
                    std::fs::write(fil, &g.tekst).map_err(|e| format!("{fil}: {e}"))?;
                    println!("Gjennomgangen er skrevet til {fil}.");
                    g.funn.iter().for_each(|f| println!("  - {f}"));
                }
                None => print!("{}", g.tekst),
            }
            Ok(i32::from(!g.funn.is_empty()))
        }),
        "logg" => {
            print!("{}", logg::vis(&rot, aaret, 50));
            Ok(0)
        }
        _ => {
            println!("bodil [--mappe M] status | sjekk <år> | kontroller | laas <år> | ny-nokkel\nbodil sikre <år> --til <mappe> | les-kopi <fil>\nbodil innsending <år> [--til <mappe>] [--partsnummer <n>]\nbodil logg [<år>]\nbodil foer <år>   før året fra bankeksporten, ett spørsmål om gangen\nbodil gjennomgang <år> [--til <fil>]   samlet oversikt for regnskapsfører eller en språkmodell");
            Ok(2)
        }
    };
    // Å se på status, loggen eller hjelpen er ikke en hendelse.
    if ["foer", "sjekk", "innsending", "kontroller", "laas", "sikre", "les-kopi", "ny-nokkel"].contains(&kommando.as_str()) {
        let utfall = match &resultat {
            Err(e) => Utfall::Feil(e),
            Ok(_) if !avvik.is_empty() => Utfall::Avvik(&avvik),
            Ok(_) => Utfall::Ok,
        };
        if let Err(e) = logg::foer(&rot, &kommando, aaret, &utfall, &vist, &filer) {
            eprintln!("Merk: {e}");
        }
    }
    match resultat {
        Ok(kode) => std::process::exit(kode),
        Err(e) => avslutt(&e),
    }
}

fn avslutt(melding: &str) -> ! {
    eprintln!("{melding}");
    std::process::exit(2)
}
