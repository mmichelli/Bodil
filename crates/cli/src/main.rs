//! Bodil på kommandolinja. Samme kjerne som appen.
//!
//!     bodil status | sjekk <år> | kontroller | laas <år> | ny-nokkel
//!     bodil sikre <år> --til <mappe> | les-kopi <fil>
//!     bodil innsending <år> [--til <mappe>] [--partsnummer <n>]

use bodil_core::{i_dag, kjerne, laas, sikre};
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
            merknader.iter().for_each(|m| println!("Merk: {m}"));
            if funn.is_empty() {
                println!("OK: låste år er uendret.");
                Ok(0)
            } else {
                println!("{} endring(er) i låste år:", funn.len());
                funn.iter().for_each(|f| println!("  - {f}"));
                Ok(1)
            }
        }
        "laas" => laas::laas(&rot, aar(1), &dato).map(|m| {
            m.iter().for_each(|m| println!("Merk: {m}"));
            println!("Låst: {}/{}", aar(1), laas::LAASFIL);
            0
        }),
        "ny-nokkel" => sikre::ny_nokkel(&rot, &dato).map(|(sti, offentlig)| {
            println!("Nøkkel laget: {}\nOffentlig del: {offentlig}\nSkriv ut nøkkelfila og lagre den i en passordbehandler. Mister du den, kan ingen sikrede år leses.", sti.display());
            0
        }),
        "sikre" => {
            let til = args.iter().position(|a| a == "--til").and_then(|i| args.get(i + 1)).unwrap_or_else(|| avslutt("Oppgi --til <mappe>."));
            sikre::sikre(&rot, aar(1), &PathBuf::from(til), &dato).map(|m| {
                println!("{m}");
                0
            })
        }
        "sjekk" => kjerne::kontroller_aar(&rot, aar(1), &dato).map(|k| {
            k.linjer.iter().for_each(|l| println!("{l}"));
            if k.avvik.is_empty() {
                0
            } else {
                println!("{} avvik i {}:", k.avvik.len(), aar(1));
                k.avvik.iter().for_each(|f| println!("  - {f}"));
                1
            }
        }),
        "innsending" => {
            let til = args.iter().position(|a| a == "--til").map(|i| PathBuf::from(args.get(i + 1).unwrap_or_else(|| avslutt("--til trenger en mappe."))));
            let partsnummer = args.iter().position(|a| a == "--partsnummer").map(|i| args.get(i + 1).and_then(|p| p.parse::<u64>().ok()).filter(|p| *p > 0).unwrap_or_else(|| avslutt("--partsnummer trenger et tall.")));
            kjerne::skriv_innsending(&rot, aar(1), til.as_deref(), partsnummer, &dato).map(|k| {
                k.linjer.iter().for_each(|l| println!("{l}"));
                i32::from(!k.avvik.is_empty())
            })
        }
        "les-kopi" => {
            let fil = args.get(1).unwrap_or_else(|| avslutt("Oppgi fila."));
            sikre::kontroller(&rot, &PathBuf::from(fil)).map(|funn| {
                if funn.is_empty() {
                    println!("OK: kopien kan leses, og hver fil stemmer med låsen.");
                    0
                } else {
                    funn.iter().for_each(|f| println!("  - {f}"));
                    1
                }
            })
        }
        _ => {
            println!("bodil [--mappe M] status | sjekk <år> | kontroller | laas <år> | ny-nokkel\nbodil sikre <år> --til <mappe> | les-kopi <fil>\nbodil innsending <år> [--til <mappe>] [--partsnummer <n>]");
            Ok(2)
        }
    };
    match resultat {
        Ok(kode) => std::process::exit(kode),
        Err(e) => avslutt(&e),
    }
}

fn avslutt(melding: &str) -> ! {
    eprintln!("{melding}");
    std::process::exit(2)
}
