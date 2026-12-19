//! Ekorn på kommandolinja. Samme kjerne som appen.
//!
//!     ekorn status | sjekk <år> | kontroller | laas <år> | ny-nokkel
//!     ekorn sikre <år> --til <mappe> | les-kopi <fil>
//!     ekorn innsending <år> [--til <mappe>] [--partsnummer <n>]
//!     ekorn logg [<år>]
//!     ekorn gjennomgang <år> [--til <fil>]
//!     ekorn foer <år> [--skriv] [--overskriv] [--angre <id>]
//!
//! Alt som kontrollerer eller skriver noe, føres i loggen (`logg/ekorn.jsonl`).

mod foer;

use ekorn_core::logg::{self, Utfall};
use ekorn_core::{gjennomgang, i_dag, kjerne, laas, sikre};
use std::path::{Path, PathBuf};

const HJELP: &str = "Ekorn: regnskap for et passivt holdingselskap. Alt ligger i mappa du står i, og ingenting sendes ut.

Slik går et år, i denne rekkefølgen:

  ekorn                         Vis hvor hvert år står, neste steg og fristene.
  ekorn start                   Lag selskap.yaml (malen) i en ny mappe.
  ekorn foer <år>               Før året fra bankens transaksjoner, ett spørsmål om gangen.
                                Svarene lagres underveis, så du kan avslutte og fortsette.
      --bank <fil>              Hent inn fila fra banken (legges i <år>/bankeksport.csv).
      --angre <id>              Ta tilbake et svar (id-ene står i <år>/svar.yaml).
      --skriv                   Skriv regnskapet når alt er besvart.
      --overskriv               Erstatt et regnskap som ikke er ført med veiviseren.
      --neste, --svar <id> <valg> [felt=verdi ...]
                                Samme veiviser uten tastaturdialog, for en språkmodell eller et skript.
  ekorn sjekk <år>              Kontroller regnskapet på nytt, og skriv spesifikasjoner og SAF-T.
  ekorn gjennomgang <år>        Samlet oversikt til regnskapsfører (eller en språkmodell).
      --til <fil>               Skriv den til en fil i stedet for skjermen.
  ekorn bilag <år>              Vis hvilke bilag året trenger, og hva som er lagt ved.
  ekorn bilag <år> <nr> <fil>   Legg ved et bilag. Fila kopieres til <år>/bilag/.
  ekorn bilag <år> --finn <sti> Les PDF-er (en fil eller en mappe) og foreslå hvilket bilag hver hører til. Legger ikke ved noe.
  ekorn bilag <år> --fjern <navn>  Ta ut et bilag som ble lagt ved ved en feil (før året er låst).
  ekorn protokoll <år>          Lag protokollen for generalforsamlingen. Spør om møtedatoen.
      --dato <dato>             Møtedatoen, i stedet for å bli spurt.
  ekorn config <år>             Lag tallgrunnlaget for innsendingen (<år>/config.yaml).
      --formuesverdi <kr>       Formuesverdien av aksjene selskapet eier, i stedet for å bli spurt.
      --vedtaksdato <dato>      Datoen for vedtaket om utbytte utbetalt i året, når Ekorn ikke finner den.
  ekorn innsending <år>         Lag filene til myndighetene i <år>/innsending/. Sender ingenting.
      --partsnummer <n>         Skatteetatens nummer for selskapet, fra den forhåndsutfylte skattemeldingen.
  ekorn folio <år>              Hent årets transaksjoner fra banken Folio (bare lesing). Se docs/folio.md.
      --vis                     Vis hva som ville blitt hentet, uten å skrive noe.
      --konto <nr eller navn>   Når selskapet har flere kontoer i Folio.
  ekorn send <år> <dokument>    Send aksjonaerregister eller aarsregnskap fra <år>/innsending/. Bare mot
                                myndighetenes testmiljø i denne versjonen. Viser hva som sendes og spør først.
  ekorn maskinporten nokkel     Lag nøkkelen for innlogging hos myndighetene (én gang). Se docs/maskinporten.md.
  ekorn maskinporten test       Prøv innloggingen. Sender ingenting til myndighetene.
  ekorn laas <år>               Lås året når alt er sendt inn. Spør først: en lås kan ikke angres.
  ekorn sikre <år> --til <mappe>   Kryptert kopi av det låste året. Krever en nøkkel:
  ekorn ny-nokkel               Lag nøkkelen (én gang). Mister du den, kan ingen kopier leses.
  ekorn les-kopi <fil>          Kontroller at en kryptert kopi kan leses.
  ekorn kontroller              Kontroller at ingen låste år er endret.
  ekorn logg [<år>]             Vis hva som er gjort, kontrollert og skrevet.
  ekorn frister [--ics <fil>]   Vis fristene. --ics lager en kalenderfil med varsler.
  ekorn lov <lov> <paragraf>    Slå opp gjeldende lovtekst, f.eks. ekorn lov asl 8-1. Henter lovene
                                fra Lovdata første gang (--oppdater henter på nytt, --sok <ord>
                                søker, --liste viser lovene).

  --mappe <mappe>               Bruk en annen mappe enn den du står i.

Ekorn er et hjelpeverktøy, ikke en regnskapsfører.";

const KOMMANDOER: [&str; 21] = ["folio", "send", "maskinporten", "frister", "lov", "start", "bilag", "protokoll", "config", "status", "foer", "sjekk", "gjennomgang", "innsending", "laas", "sikre", "ny-nokkel", "les-kopi", "kontroller", "logg", "hjelp"];

/// Antall endringer mellom to ord, for å foreslå kommandoen brukeren mente.
fn avstand(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut rad: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut forrige = rad[0];
        rad[0] = i;
        for j in 1..=b.len() {
            let naa = rad[j];
            rad[j] = (rad[j] + 1).min(rad[j - 1] + 1).min(forrige + usize::from(a[i - 1] != b[j - 1]));
            forrige = naa;
        }
    }
    rad[b.len()]
}

fn main() {
    // `ekorn ... | head` skal ikke ende i en feilmelding når mottakeren lukker røret.
    std::panic::set_hook(Box::new(|info| {
        if info.to_string().contains("failed printing to stdout") {
            std::process::exit(0);
        }
        eprintln!("{info}");
    }));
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
            let aarene = laas::aarsmapper(&rot);
            if !rot.join("selskap.yaml").exists() {
                println!("Start her:\n  1. Kjør: ekorn start\n     Den lager selskap.yaml, en mal med forklaring til hvert felt. Fyll inn selskapet ditt og åpningsbalansen.\n  2. Last ned fjorårets transaksjoner fra nettbanken som CSV.\n  3. Kjør: ekorn foer <år> --bank <fila fra banken>\n     Ekorn fører det reglene avgjør og spør deg om resten, ett spørsmål om gangen.\n\nekorn hjelp viser alle kommandoene.\n");
            } else if aarene.is_empty() {
                println!("Selskapet er på plass. Neste steg: last ned årets transaksjoner fra nettbanken som CSV, og kjør\n  ekorn foer <år> --bank <fila fra banken>\n");
            }
            // Et låst år som er endret skal ikke kunne overses.
            let (funn, _) = laas::kontroller(&rot, false);
            if !funn.is_empty() {
                println!("ET LÅST ÅR ER ENDRET:");
                funn.iter().for_each(|f| println!("  - {f}"));
                println!("Legg filene tilbake slik de var (fra den sikrede kopien eller git). ekorn kontroller viser detaljene.\n");
            }
            let siste = aarene.last().copied();
            for a in aarene {
                let s = kjerne::status(&rot, a);
                let steg: Vec<String> = s.steg.iter().map(|x| format!("{} {}", if x.ferdig { "✓" } else { "·" }, x.navn)).collect();
                println!("{a}  {}\n      {}", steg.join("  "), s.neste.map(|n| format!("Neste: {n}")).unwrap_or_else(|| "Ferdig.".into()));
                if let Some(f) = kjerne::forfalt(&rot, a, i_dag()) {
                    println!("      {f}");
                }
                if s.foert && !s.laast {
                    let mangler = kjerne::bilag(&rot, a).unwrap_or_default().iter().filter(|r| r.krav.paakrevd && r.filer.is_empty()).count();
                    if mangler > 0 {
                        println!("      {} (ekorn bilag {a}).", kjerne::bilag_mangler(mangler));
                    }
                }
                println!();
            }
            // Siste år er låst, og et nytt år er over: da er det neste som skal føres.
            if let Some(siste) = siste.filter(|a| laas::er_laast(&rot, *a) && i_dag().format("%Y").to_string().parse::<i32>().is_ok_and(|naa| naa > a + 1)) {
                println!("{} er over og kan føres: last ned transaksjonene fra nettbanken som CSV, og kjør\n  ekorn foer {} --bank <fila fra banken>\n", siste + 1, siste + 1);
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
        "laas" => kjerne::foer_laas(&rot, aar(1), &dato).and_then(|mangler| {
            let a = aar(1);
            mangler.iter().for_each(|m| println!("Merk: {m}"));
            if !args.iter().any(|x| x == "--ja") {
                println!("Å låse {a} kan ikke angres. Gjør det først når året er sendt inn og bekreftet:\netterpå kan ingen filer i {a}/ endres, og feil rettes med bilag i det åpne året.");
                print!("Skriv {a} for å låse, eller noe annet for å la være: ");
                std::io::Write::flush(&mut std::io::stdout()).ok();
                let mut svar = String::new();
                std::io::stdin().read_line(&mut svar).ok();
                if svar.trim() != a.to_string() {
                    return Err(format!("\n{a} er ikke låst."));
                }
            }
            laas::laas(&rot, a, &dato)
        })
        .map(|m| {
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
        "maskinporten" => {
            use ekorn_core::sending::{nett::Nett, oppsett};
            let mappe = oppsett::mappe();
            match args.get(1).map(String::as_str) {
                Some("nokkel") => oppsett::ny_noekkel(&mappe).map(|offentlig| {
                    si(format!("Nøkkelen er laget i {}. Den private delen (maskinporten_privat.pem) skal aldri deles, kopieres til regnskapsmappa eller legges i git.", mappe.display()));
                    si(format!("1. Last opp den offentlige delen i Digdirs selvbetjening: {}", offentlig.display()));
                    si(format!("2. Skriv klient-ID-en og nøkkel-ID-en (kid) inn i {}", mappe.join(oppsett::OPPSETTFIL).display()));
                    si("3. Prøv innloggingen: ekorn maskinporten test".into());
                    si("Veiledningen står i docs/maskinporten.md.".into());
                    0
                }),
                Some("test") => oppsett::les(&mappe).map(|(klient, miljo)| {
                    let k = kjerne::maskinporten_test(&klient, miljo, &mut Nett::default());
                    k.linjer.into_iter().for_each(&mut si);
                    k.avvik.iter().for_each(|a| si(format!("  - {a}")));
                    avvik = k.avvik;
                    i32::from(!avvik.is_empty())
                }),
                _ => avslutt("Skriv: ekorn maskinporten nokkel, eller: ekorn maskinporten test"),
            }
        }
        "folio" => {
            use ekorn_core::{folio, sending::nett::Nett};
            let a = aar(1);
            let konto = args.iter().position(|x| x == "--konto").map(|i| args.get(i + 1).cloned().unwrap_or_else(|| avslutt("--konto trenger kontonummeret eller navnet.")));
            folio::les_noekkel(&rot, std::env::var(folio::NOEKKELNAVN).ok()).and_then(|noekkel| kjerne::folio_hent(&rot, a, konto.as_deref(), args.iter().any(|x| x == "--vis"), &noekkel, &mut Nett::default())).map(|k| {
                k.linjer.into_iter().for_each(&mut si);
                filer = k.filer;
                avvik = k.avvik;
                i32::from(!avvik.is_empty())
            })
        }
        "send" => {
            use ekorn_core::sending::{nett::Nett, oppsett};
            let aaret_ = aar(1);
            let hva = match args.get(2).map(String::as_str) {
                Some("aksjonaerregister") => kjerne::Sendes::Aksjonaerregister,
                Some("aarsregnskap") => kjerne::Sendes::Aarsregnskap,
                _ => avslutt(&format!("Oppgi hva som skal sendes: ekorn send {aaret_} aksjonaerregister, eller: ekorn send {aaret_} aarsregnskap. Skattemeldingen sendes ikke herfra ennå.")),
            };
            oppsett::les(&oppsett::mappe()).and_then(|(klient, miljo)| {
                let (_, sendes) = kjerne::send_klar(&rot, aaret_, hva, miljo)?;
                si(format!("Dette sendes til {} sitt testmiljø (ikke på ordentlig), fra {aaret_}/innsending/:", if hva == kjerne::Sendes::Aksjonaerregister { "Skatteetaten" } else { "Regnskapsregisteret (Altinn)" }));
                sendes.iter().for_each(|f| si(format!("  {f}")));
                if hva == kjerne::Sendes::Aksjonaerregister {
                    si("Merk: filene inneholder fødselsnumrene fra selskap.yaml. Testmiljøet skal bare ha syntetiske personer og selskaper (fra Tenor). Avbryt hvis dette er selskapets ekte opplysninger.".into());
                }
                if spoer("Skriv send for å sende, eller noe annet for å avbryte: ").as_deref() != Some("send") {
                    si("Avbrutt. Ingenting er sendt.".into());
                    return Ok(0);
                }
                let k = kjerne::send(&rot, aaret_, hva, &klient, miljo, &mut Nett::default())?;
                k.linjer.into_iter().for_each(&mut si);
                k.avvik.iter().for_each(|a| si(format!("  - {a}")));
                filer = k.filer;
                avvik = k.avvik;
                Ok(i32::from(!avvik.is_empty()))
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
        "start" => kjerne::start(&rot).map(|k| {
            k.linjer.into_iter().for_each(&mut si);
            filer = k.filer;
            0
        }),
        "bilag" => {
            let a = aar(1);
            match (args.get(2), args.get(3)) {
                (Some(f), Some(sti)) if f == "--finn" => {
                    let sti = PathBuf::from(sti);
                    let sti = if sti.is_absolute() || sti.exists() { sti } else { rot.join(sti) };
                    kjerne::foreslaa_bilag(&rot, a, &sti).map(|funn| {
                        println!("Ekorn har lest {} og sammenlignet beløp og dato med linjene som mangler bilag.\nIngenting er lagt ved: se over forslagene, og legg ved selv.\n", if funn.len() == 1 { "1 PDF".to_string() } else { format!("{} PDF-er", funn.len()) });
                        for f in &funn {
                            println!("{}", f.fil.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default());
                            for x in &f.forslag {
                                println!("  {} bilag {}: {}", match x.styrke { ekorn_core::bilagsforslag::Styrke::Sikkert => "Passer til", ekorn_core::bilagsforslag::Styrke::Mulig => "Kan passe til", ekorn_core::bilagsforslag::Styrke::DatoPasserIkke => "Samme beløp som" }, x.nr, x.gjelder);
                                println!("      ekorn bilag {a} {} \"{}\"", x.nr, f.fil.display());
                            }
                            if let Some(m) = &f.merknad {
                                println!("  {m}");
                            }
                        }
                        0
                    })
                }
                (Some(f), Some(navn)) if f == "--fjern" => kjerne::fjern_bilag(&rot, a, navn).map(|k| {
                    k.linjer.into_iter().for_each(&mut si);
                    filer = k.filer;
                    0
                }),
                (Some(nr), Some(fil)) => {
                    let sti = PathBuf::from(fil);
                    let sti = if sti.is_absolute() || sti.exists() { sti } else { rot.join(sti) };
                    kjerne::legg_ved_bilag(&rot, a, nr, &sti).map(|k| {
                        k.linjer.into_iter().for_each(&mut si);
                        filer = k.filer;
                        0
                    })
                }
                (Some(_), None) => Err(format!("Oppgi både nummeret og fila: ekorn bilag {a} <nr> <fil>")),
                _ => kjerne::bilag(&rot, a).map(|rader| {
                    if rader.is_empty() {
                        println!("Ingen bilag å vise for {a}: året er ikke ført med veiviseren ennå (ekorn foer {a}).");
                        return 0;
                    }
                    println!("Bilag for {a}\n\nDet som er bokført skal kunne dokumenteres (bokføringsloven § 10), og bilagene skal\noppbevares i 5 år etter regnskapsårets slutt (§ 13). Bankgebyrer og bankrenter er\ndokumentert av bankens utskrifter og trenger ikke eget bilag.\n");
                    for r in &rader {
                        let merke = if !r.filer.is_empty() { "✓" } else if r.krav.paakrevd { "✗" } else { "·" };
                        println!("{merke} {:>2}. {}", r.nr, r.krav.gjelder);
                        println!("       {} ({})", r.krav.dokument, if r.krav.paakrevd { "påkrevd" } else { "anbefalt" });
                        match r.filer.as_slice() {
                            [] => println!("       {} {}", if r.krav.paakrevd { "mangler." } else { "ikke lagt ved." }, r.krav.hvorfor.trim_start_matches("Anbefalt: ")),
                            filer => println!("       lagt ved: {}", filer.join(", ")),
                        }
                        if let Some(f) = &r.feil {
                            println!("       ! {f}");
                        }
                    }
                    let mangler = rader.iter().filter(|r| r.krav.paakrevd && r.filer.is_empty()).count();
                    println!("\n{}\nLegg ved et bilag: ekorn bilag {a} <nr> <fil>\nLa Ekorn foreslå hvor PDF-ene dine hører hjemme: ekorn bilag {a} --finn <fil eller mappe>\nLa du ved feil fil: ekorn bilag {a} --fjern <navnet i lista>\nFila kopieres til {a}/bilag/. Den mappa ligger ikke i git, men blir med i låsen og i den sikrede kopien.", if mangler == 0 { "Alle påkrevde bilag er lagt ved.".to_string() } else { format!("{}.", kjerne::bilag_mangler(mangler)) });
                    0
                }),
            }
        }
        "protokoll" => {
            let a = aar(1);
            if let Err(e) = kjerne::kan_lage_dokumenter(&rot, a) {
                avslutt(&e);
            }
            let flagg = args.iter().position(|x| x == "--dato").map(|i| args.get(i + 1).cloned().unwrap_or_else(|| avslutt("--dato trenger en dato.")));
            let mut forsoek = flagg.clone();
            loop {
                let dato_gf = match forsoek.take() {
                    Some(d) => d,
                    None => {
                        println!("Protokollen godkjenner årsregnskapet for {a} og vedtar hva som skjer med resultatet.\nDen bygger på det kontrollerte regnskapet. Det eneste Ekorn ikke vet, er når møtet ble holdt.");
                        match spoer(&format!("Hvilken dato ble generalforsamlingen holdt (DD.MM.ÅÅÅÅ)? Frist: 30.06.{}. ", a + 1)) {
                            Some(d) => d,
                            None => break Err("Ingen dato oppgitt. Protokollen er ikke skrevet.".to_string()),
                        }
                    }
                };
                match kjerne::skriv_protokoll(&rot, a, &dato_gf) {
                    // En dato som ikke kan brukes spørres om igjen, men bare i dialogen.
                    Err(e) if flagg.is_none() && (e.contains("er ikke en dato") || e.contains("etter at året er slutt")) => println!("{e}\n"),
                    annet => {
                        break annet.map(|k| {
                            k.linjer.into_iter().for_each(&mut si);
                            filer = k.filer;
                            0
                        })
                    }
                }
            }
        }
        "config" => {
            let a = aar(1);
            if let Err(e) = kjerne::kan_lage_dokumenter(&rot, a) {
                avslutt(&e);
            }
            let vedtak = args.iter().position(|x| x == "--vedtaksdato").map(|i| args.get(i + 1).cloned().unwrap_or_else(|| avslutt("--vedtaksdato trenger en dato.")));
            let formue = match args.iter().position(|x| x == "--formuesverdi") {
                Some(i) => Some(args.get(i + 1).and_then(|v| ekorn_core::regnskap::til_ore(v)).filter(|v| *v >= 0).unwrap_or_else(|| avslutt("--formuesverdi trenger et beløp i kroner, 0 eller mer."))),
                None => {
                    println!("Tallgrunnlaget for innsendingen lages fra det kontrollerte regnskapet. Ett tall står ikke der:\n\nFormuesverdien av aksjene selskapet eier per 31.12.{a}. Den skal i skattemeldingen, og står i\naksjeoppgaven (RF-1088) fra hvert selskap det eier aksjer i. Eier selskapet ingen aksjer, er den 0.\nEr du usikker, spør regnskapsfører: ikke gjett.\n");
                    loop {
                        match spoer("Formuesverdien av aksjene (kroner): ") {
                            None => break None,
                            Some(v) => match ekorn_core::regnskap::til_ore(&v).filter(|v| *v >= 0) {
                                Some(ore) => break Some(ore),
                                None => println!("  «{v}» er ikke et beløp. Skriv det i kroner, for eksempel 50000. Vet du det ikke ennå, avbryt med Ctrl+C: bilag, gjennomgang og protokoll kan gjøres i mellomtiden."),
                            },
                        }
                    }
                }
            };
            match formue {
                None => Err("Ingen formuesverdi oppgitt. config.yaml er ikke skrevet.".to_string()),
                Some(f) => kjerne::skriv_config(&rot, a, Some(f), vedtak.as_deref()).map(|k| {
                    k.linjer.into_iter().for_each(&mut si);
                    filer = k.filer;
                    0
                }),
            }
        }
        "foer" => foer::kjor(&rot, aar(1), &args[2..], &dato).map(|u| {
            vist.extend(u.linjer);
            avvik = u.avvik;
            filer = u.filer;
            u.kode
        }),
        "gjennomgang" => match args.iter().position(|a| a == "--til").map(|i| args.get(i + 1).unwrap_or_else(|| avslutt("--til trenger et filnavn."))) {
            Some(fil) => kjerne::skriv_gjennomgang(&rot, aar(1), Path::new(fil), &dato).map(|g| {
                println!("Gjennomgangen er skrevet til {fil}.");
                g.funn.iter().for_each(|f| println!("  - {f}"));
                i32::from(!g.funn.is_empty())
            }),
            None => gjennomgang::bygg(&rot, aar(1), &dato).map(|g| {
                print!("{}", g.tekst);
                i32::from(!g.funn.is_empty())
            }),
        },
        "frister" => {
            let d = i_dag();
            println!("Frister fra {}:\n", d.format("%d.%m.%Y"));
            for (n, f) in kjerne::frister(d).iter().enumerate() {
                let naar = if f.dager == 0 { "i dag".to_string() } else { format!("om {} dager", f.dager) };
                println!("  {}  {} for {} ({naar}){}", f.dato.format("%d.%m.%Y"), f.navn, f.for_aar, if n == 0 { "  <- neste" } else { "" });
            }
            println!("\nFaller en frist på en lørdag, søndag eller helligdag, eller er det gitt utsettelse, gjelder myndighetenes egne regler.");
            match args.iter().position(|a| a == "--ics") {
                None => {
                    println!("ekorn frister --ics lager en kalenderfil med varsler.");
                    Ok(0)
                }
                Some(i) => {
                    let fil = args.get(i + 1).map(String::as_str).unwrap_or("frister.ics");
                    let navn = std::fs::read_to_string(rot.join("selskap.yaml")).ok().and_then(|t| ekorn_core::spor::Selskap::les(&t).ok()).map(|s| s.navn).unwrap_or_default();
                    if Path::new(fil).exists() && !std::fs::read_to_string(fil).is_ok_and(|t| t.starts_with("BEGIN:VCALENDAR")) {
                        Err(format!("{fil} finnes fra før og er ikke en kalenderfil. Velg et annet filnavn."))
                    } else {
                        let aar: i32 = d.format("%Y").to_string().parse().unwrap_or(2026);
                        std::fs::write(fil, kjerne::frister_ics(aar, &navn, &kjerne::tidsstempel_utc())).map_err(|e| format!("{fil}: {e}")).map(|()| {
                            println!("\nSkrev {fil}. Importer den i kalenderen din én gang: hver frist gjentas årlig, med varsel 21, 7 og 1 dag før.");
                            0
                        })
                    }
                }
            }
        }
        "lov" => {
            use ekorn_core::lov;
            let rest: Vec<&String> = args.iter().skip(1).collect();
            let flagg = |f: &str| rest.iter().any(|a| *a == f);
            let ord: Vec<&str> = rest.iter().map(|a| a.as_str()).filter(|a| !a.starts_with("--")).collect();
            if flagg("--liste") {
                print!("{}", lov::liste());
                Ok(0)
            } else if !flagg("--oppdater") && !flagg("--sok") && ord.len() < 2 {
                avslutt("Bruk: ekorn lov <lov> <paragraf>, for eksempel ekorn lov asl 8-1. ekorn lov --liste viser lovene, ekorn lov --sok <ord> søker.")
            } else {
                lov::hent(&rot, flagg("--oppdater"), &dato, |m| eprintln!("{m}")).and_then(|()| {
                    if flagg("--sok") {
                        let ordet = ord.first().copied().unwrap_or_else(|| avslutt("--sok trenger et ord."));
                        lov::sok(&rot, ordet, ord.get(1).copied())
                    } else if ord.len() >= 2 {
                        lov::vis(&rot, ord[0], ord[1])
                    } else {
                        Ok(format!("Lovteksten er hentet {dato}.\n"))
                    }
                }).map(|ut| {
                    print!("{ut}");
                    println!("\nDette er lov og forskrift, ikke en tolkning. Er du i tvil, spør regnskapsfører.");
                    0
                })
            }
        }
        "logg" => {
            print!("{}", logg::vis(&rot, aaret, 50));
            Ok(0)
        }
        "hjelp" | "help" | "--help" | "-h" | "--hjelp" => {
            println!("{HJELP}");
            Ok(0)
        }
        ukjent => {
            let naermest = KOMMANDOER.iter().min_by_key(|k| avstand(k, ukjent)).filter(|k| avstand(k, ukjent) <= 2);
            eprintln!("Ukjent kommando «{ukjent}».{} ekorn hjelp viser alle kommandoene.", naermest.map(|k| format!(" Mente du: ekorn {k}?")).unwrap_or_default());
            Ok(2)
        }
    };
    // Å se på status, loggen eller hjelpen er ikke en hendelse.
    if ["foer", "start", "bilag", "protokoll", "config", "sjekk", "innsending", "kontroller", "laas", "sikre", "les-kopi", "ny-nokkel", "send", "folio"].contains(&kommando.as_str()) {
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

/// Stiller et spørsmål i terminalen. `None` når det ikke kommer noe svar.
fn spoer(ledetekst: &str) -> Option<String> {
    use std::io::Write;
    // En tom linje er ikke et svar: spørsmålet stilles igjen. Slutt på inndata avbryter.
    loop {
        print!("{ledetekst}");
        std::io::stdout().flush().ok();
        let mut linje = String::new();
        match std::io::stdin().read_line(&mut linje) {
            Ok(n) if n > 0 && !linje.trim().is_empty() => return Some(linje.trim().to_string()),
            Ok(n) if n > 0 => println!("  Skriv svaret og trykk Enter. Ctrl+C avbryter uten at noe skrives."),
            _ => return None,
        }
    }
}

fn avslutt(melding: &str) -> ! {
    eprintln!("{melding}");
    std::process::exit(2)
}
