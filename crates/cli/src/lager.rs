//! `ekorn lager`: lagrene kopiene ligger i, årskontrollen og regnskapsføreren
//! (docs/lagring.md). Logikken bor i `ekorn_core::lager`.
//!
//! Hemmelige nøkler og invitasjonskoder leses fra miljøet eller skjult fra tastaturet, og
//! står aldri i linjene som vises eller føres i loggen.

use std::io::{IsTerminal, Write};
use std::path::{Path, PathBuf};

use ekorn_core::lager::{self, invitasjon, Hemmelig, Oppsett, Plass, Slag};
use ekorn_core::mottakere::{self, Status};
use ekorn_core::{i_dag, laas, signering, tr};

use crate::ved_tastaturet;

/// Verdien etter et valg, som `--land NO`.
fn valg(args: &[String], navn: &str) -> Option<String> {
    args.iter().position(|a| a == navn).and_then(|i| args.get(i + 1)).filter(|v| !v.starts_with("--")).cloned()
}

fn har(args: &[String], navn: &str) -> bool {
    args.iter().any(|a| a == navn)
}

/// Argumentene som ikke er valg eller verdien til et valg.
fn frie(args: &[String]) -> Vec<String> {
    let med_verdi = ["--land", "--navn", "--region", "--nokkel-id", "--endpoint", "--bucket", "--kontakt", "--til", "--lytt", "--adresse", "--per-adresse", "--per-dogn", "--i-alt"];
    let mut ut = Vec::new();
    let mut i = 0;
    while i < args.len() {
        if med_verdi.contains(&args[i].as_str()) {
            i += 2;
            continue;
        }
        if !args[i].starts_with("--") {
            ut.push(args[i].clone());
        }
        i += 1;
    }
    ut
}

/// Leser en hemmelighet uten å vise den: fra miljøvariabelen, ellers fra tastaturet uten ekko.
fn les_skjult(miljo: &str, ledetekst: &str) -> Option<String> {
    if let Ok(v) = std::env::var(miljo) {
        if !v.trim().is_empty() {
            return Some(v.trim().to_string());
        }
    }
    let terminal = std::io::stdin().is_terminal();
    eprint!("{ledetekst}");
    std::io::stderr().flush().ok();
    let stty = |arg: &str| {
        if let Some(stty) = ekorn_core::trygt::program("stty").filter(|_| terminal) {
            let _ = std::process::Command::new(stty).arg(arg).stdin(std::process::Stdio::inherit()).status();
        }
    };
    stty("-echo");
    let mut linje = String::new();
    let lest = std::io::stdin().read_line(&mut linje);
    stty("echo");
    eprintln!();
    lest.ok().filter(|n| *n > 0).map(|_| linje.trim().to_string()).filter(|s| !s.is_empty())
}

/// Stiller et spørsmål, og ser om svaret er «ja».
pub fn svarer_ja(ledetekst: &str) -> bool {
    eprint!("{ledetekst} ");
    std::io::stderr().flush().ok();
    let mut svar = String::new();
    std::io::stdin().read_line(&mut svar).ok();
    svar.trim() == tr!("ja")
}

/// Spør eieren om lista over hvem som kan lese kopiene, med hver nøkkel vist. Godkjent bare
/// når svaret er «ja», ved tastaturet.
fn spoer_om_godkjenning(rot: &Path, oppsett: &Oppsett, grunn: &str) -> Result<Vec<String>, String> {
    ved_tastaturet(&tr!("Lista avgjør hvem som kan lese regnskapet"))?;
    eprintln!("{grunn}");
    eprintln!("{}", tr!("Disse nøklene kan lese kopiene. Sjekk hver av dem: en nøkkel du ikke kjenner, kan noen ha lagt til."));
    let sett = mottakere::avtrykk(rot);
    mottakere::beskriv(rot, oppsett).iter().for_each(|l| eprintln!("  {l}"));
    if !svarer_ja(&tr!("Skriv ja for å godkjenne lista, eller noe annet for å la være:")) {
        return Err(tr!("Lista er ikke godkjent, og ingen kopier er laget. Er det en nøkkel du ikke kjenner, fjern linja fra {fil} og godkjenn lista etterpå (ekorn lager mottakere godkjenn).", fil = mottakere::FIL));
    }
    let mut ut = vec![tr!("Lista er godkjent og signert med din nøkkel. Disse kan lese nye kopier:")];
    ut.extend(mottakere::godkjenn(rot, oppsett, &sett)?.into_iter().map(|l| format!("  {l}")));
    Ok(ut)
}

/// Før en kopi lages: er lista over mottakere ikke godkjent, og eieren sitter ved tastaturet,
/// spør Ekorn om den. Uten tastatur sier kopieringen selv hva som mangler.
pub fn godkjenn_om_noedvendig(rot: &Path, oppsett: &Oppsett) -> Result<(), String> {
    if let Status::IkkeGodkjent { grunn, .. } = mottakere::status(rot, oppsett) {
        if std::io::stdin().is_terminal() {
            spoer_om_godkjenning(rot, oppsett, &grunn)?.iter().for_each(|l| eprintln!("{l}"));
        }
    }
    Ok(())
}

/// På en ny maskin, eller når lista i regnskapsmappa ikke er til å stole på: vis lista Ekorn
/// fant i lagringsstedene, og ta den i bruk når eieren svarer ja. Uten tastatur sier
/// kommandoen selv hva som mangler.
fn godta_liste_om_noedvendig(rot: &Path, oppsett: &Oppsett) -> Result<(), String> {
    if ved_tastaturet("").is_err() {
        return Ok(());
    }
    let lagre = lager::aapne(oppsett, &lager::Konfig::les(oppsett)?);
    if let lager::Listevalg::MaaGodtas(f) = lager::finn_liste(rot, oppsett, &lagre).valg {
        eprintln!("{}", f.tekst());
        if !svarer_ja(&tr!("Skriv ja for å bruke den, eller noe annet for å la være:")) {
            return Err(tr!("Lista er ikke tatt i bruk. Ingenting er endret."));
        }
        lager::godta_liste(rot, oppsett, &f)?;
    }
    Ok(())
}

/// `ekorn lager signering`: den offentlige nøkkelen, en ny når den gamle er borte, og låsene
/// eieren godtar slik de står.
fn signeringen(rot: &Path, oppsett: &Oppsett, hva: Option<&str>) -> Result<Vec<String>, String> {
    let vis = |offentlig: String| tr!("Den offentlige signeringsnøkkelen din (ikke hemmelig): {offentlig}", offentlig);
    match hva {
        None => {
            let offentlig = lager::signering_offentlig(oppsett).ok_or_else(|| tr!("Signeringsnøkkelen ({fil}) finnes ikke på denne maskinen. Legg den tilbake fra gjenopprettingsarket. Har du den ikke lenger, eller har du aldri hatt en: ekorn lager signering ny.", fil = oppsett.mappe.join(signering::FIL).display()))?;
            Ok(vec![vis(offentlig), tr!("Den viser at en kopi er din. Gi den til regnskapsføreren, som sjekker kopien med ekorn les-kopi <fil> --signert-av <nøkkel>.")])
        }
        Some("ny") => {
            ved_tastaturet(&tr!("En ny signeringsnøkkel gjelder alt Ekorn signerer fra nå av"))?;
            eprintln!("{}", tr!("Lag en ny signeringsnøkkel bare hvis den forrige er borte, også fra gjenopprettingsarket. Låsene og lista over kopiene er signert med den forrige: Ekorn kan ikke lenger se at de er dine, og spør deg om lista i neste årskontroll."));
            if !svarer_ja(&tr!("Skriv ja for å lage en ny, eller noe annet for å la være:")) {
                return Err(tr!("Ingen nøkkel er laget. Ingenting er endret."));
            }
            let offentlig = signering::ny(oppsett)?;
            Ok(vec![
                tr!("Signeringsnøkkelen er laget: {fil}", fil = oppsett.mappe.join(signering::FIL).display()),
                vis(offentlig),
                tr!("Nå: 1. Se over hvem som kan lese kopiene, og godkjenn på nytt (ekorn lager mottakere godkjenn). 2. Kjør årskontrollen (ekorn lager kontroller). 3. Skriv ut et nytt gjenopprettingsark (ekorn lager gjenopprettingsark)."),
            ])
        }
        Some("godkjenn") => {
            let usikre = laas::usikre_laaser(rot, oppsett);
            if usikre.is_empty() {
                return Ok(vec![tr!("Ingen låser trenger godkjenning. Ingenting er endret.")]);
            }
            ved_tastaturet(&tr!("Å godta en lås Ekorn ikke kan se at du har skrevet, er ditt valg"))?;
            usikre.iter().for_each(|(_, f)| eprintln!("  - {f}"));
            eprintln!("{}", tr!("Sammenlign først regnskapet med det du sendte inn. Godtar du låsen, endres den ikke: Ekorn husker på denne maskinen at du har sett den."));
            if !svarer_ja(&tr!("Skriv ja for å godta låsene slik de står, eller noe annet for å la være:")) {
                return Err(tr!("Låsene er ikke godtatt. Ingenting er endret."));
            }
            laas::godta_laaser(rot, oppsett)?;
            Ok(vec![tr!("Låsene er godtatt slik de står: {aarene}.", aarene = usikre.iter().map(|(a, _)| a.to_string()).collect::<Vec<_>>().join(", "))])
        }
        Some(annet) => Err(tr!("«{annet}» er ikke noe ekorn lager signering kan. Skriv ekorn lager signering, ekorn lager signering ny eller ekorn lager signering godkjenn. Ingenting er endret.", annet)),
    }
}

fn land(args: &[String]) -> Result<String, String> {
    valg(args, "--land").ok_or_else(|| tr!("Oppgi landet lagringsstedet ligger i, for eksempel --land NO. Ekorn spør fordi regnskapet skal oppbevares i Norge. Ingenting er endret."))
}

/// `ekorn lager`: det Ekorn sist så, fra filene. Ingen lagringssteder kontaktes her: det gjør
/// `ekorn lager test`, `sikre` og `kontroller`.
fn vis(rot: &Path, oppsett: &Oppsett) -> Vec<String> {
    let o = lager::oversikt(rot, oppsett, i_dag());
    let mut ut = vec![lager::sammendrag(rot, oppsett, i_dag())];
    ut.extend(lager::arbeidskopi::linje(rot, oppsett));
    ut.extend(lager::minst_tekst(oppsett));
    ut.push(String::new());
    let steg = lager::steg(rot, oppsett, i_dag());
    if steg != lager::Steg::Ferdig {
        let (nr, tittel, setning) = lager::stegtekst(&steg);
        ut.push(tr!("Steg {nr} av 3: {tittel}. {setning}", nr, tittel, setning));
        ut.push(match steg {
            lager::Steg::VelgUavhengig => tr!("  ekorn lager legg-til mappe <sti> --land NO, eller ekorn lager bli-med (en invitasjon)"),
            lager::Steg::VelgSted { .. } => tr!("  ekorn lager bli-med --standard (Forrådet, Ekorns eget lagringssted), ekorn lager bli-med (en invitasjon), ekorn lager legg-til mappe <sti> --land NO, eller ekorn lager legg-til s3 <adresse> <bøtte> --region <region> --nokkel-id <id> --land NO"),
            lager::Steg::Proev { navn } => tr!("  ekorn lager test {navn}", navn),
            lager::Steg::ForsteKopi { aar } => tr!("  ekorn lager sikre {aar}", aar),
            lager::Steg::Ferdig => String::new(),
        });
        ut.push(String::new());
    }
    if !o.konfig.plasser.is_empty() {
        ut.push(tr!("Lagringssteder ({fil}):", fil = oppsett.konfigfil().display()));
        let status = lager::plasstatus(rot, oppsett, i_dag());
        for (p, s) in o.konfig.plasser.iter().zip(&status) {
            let merke = match s.farge {
                lager::Farge::Gronn => "●",
                lager::Farge::Gul => "◐",
                lager::Farge::Rod => "✗",
            };
            let (navn, hvor, land, tekst) = (&p.navn, p.hvor(), lager::landnavn(&p.land), &s.tekst);
            ut.push(format!("  {merke} {}", tr!("{navn}  {hvor}  {land}  {tekst}", navn, hvor, land, tekst)));
            if let Some(g) = s.hva_terminal() {
                ut.push(format!("      {g}"));
            }
        }
        ut.push(String::new());
    }
    ut.push(match &o.sist_kontroll {
        Some(d) => tr!("Siste årskontroll: {dato}.", dato = lager::norsk_dato(d)),
        None => tr!("Ingen årskontroll er gjort ennå."),
    });
    if let Some(n) = o.neste_kontroll {
        ut.push(tr!("Neste årskontroll innen {dato} (ekorn lager kontroller).", dato = n.format("%d.%m.%Y")));
    }
    if !o.aar.is_empty() {
        ut.push(String::new());
        for (a, t) in &o.aar {
            ut.push(format!("  {}", lager::tilstandstekst(*a, t)));
        }
    }
    if !o.advarsler.is_empty() {
        ut.push(String::new());
        ut.push(tr!("Merk:"));
        for a in &o.advarsler {
            ut.push(format!("  - {a}"));
        }
    }
    ut
}

fn aarstall(a: Option<&String>) -> Result<i32, String> {
    let a = a.ok_or_else(|| tr!("Oppgi årstallet, for eksempel 2025. Det skal stå rett etter kommandoen. Ingenting er endret."))?;
    a.parse::<i32>().ok().filter(|n| (1900..3000).contains(n)).ok_or_else(|| tr!("«{a}» er ikke et årstall. Skriv året med fire siffer, for eksempel 2025. Ingenting er endret.", a))
}

/// Prøver et lagringssted, og gir linja som skal vises (også når det ikke virker).
fn prov(rot: &Path, oppsett: &Oppsett, navn: &str, dato: &str) -> String {
    lager::proev_navn(rot, oppsett, navn, dato).unwrap_or_else(|e| e)
}

/// Kjører `ekorn lager …`. Gir linjene som er vist (de føres i loggen). Feilene fra
/// forbindelsen ordrett, som ikke vises, føres i loggen for seg.
/// Påmeldingen til et lagringssted alle kan bruke (docs/lager-drift.md): står og svarer til
/// den stoppes. Den skriver én linje per plass den gir, uten adressen den kom fra.
fn paamelding(oppsett: &Oppsett, args: &[String]) -> Result<Vec<String>, String> {
    use lager::paamelding::{betjen, Regler, Teller};
    let d = lager::drift::les(oppsett)?.ok_or_else(|| tr!("Du driver ikke et lagringssted ennå. Koble til tjeneren først."))?;
    let tall = |navn: &str, ellers: usize| match valg(args, navn) {
        Some(v) => v.parse::<usize>().ok().filter(|n| *n > 0).ok_or_else(|| tr!("{navn} skal være et helt tall over 0.", navn)),
        None => Ok(ellers),
    };
    let std = Regler::default();
    let regler = Regler { per_adresse: tall("--per-adresse", std.per_adresse)?, per_dogn: tall("--per-dogn", std.per_dogn)?, i_alt: tall("--i-alt", std.i_alt)? };
    let lytt = valg(args, "--lytt").unwrap_or_else(|| "127.0.0.1:8377".into());
    let lytter = std::net::TcpListener::bind(&lytt).map_err(|e| tr!("Kunne ikke lytte på {lytt}: {e}", lytt, e))?;
    println!("{}", tr!("Påmeldingen for {navn} lytter på {lytt}. Plass per selskap: {kvote} MB. Grenser: {a} per adresse per døgn, {d} per døgn, {i} i alt.", navn = d.navn, lytt, kvote = d.kvote_mb, a = regler.per_adresse, d = regler.per_dogn, i = regler.i_alt));
    println!("{}", tr!("Den skal stå bak en proxy med https. Stopp med Ctrl+C."));
    let (nett, mut teller) = (lager::s3::Nett::default(), Teller::default());
    for strom in lytter.incoming().flatten() {
        let naa = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        match betjen(strom, oppsett, &regler, &mut teller, naa, &nett) {
            201 => println!("{}", tr!("{tid}: ga en ny plass.", tid = i_dag())),
            502 => println!("{}", tr!("{tid}: Lagringstjeneren svarte ikke, så ingen plass ble gitt.", tid = i_dag())),
            _ => {}
        }
    }
    Ok(Vec::new())
}

pub fn kjor(rot: &Path, args: &[String], dato: &str) -> Result<Vec<String>, String> {
    let r = kjor_uten_detaljer(rot, args, dato);
    let detaljer = lager::ta_detaljer();
    if !detaljer.is_empty() {
        let _ = ekorn_core::logg::foer(rot, "lager-detaljer", None, &ekorn_core::logg::Utfall::Ok, &detaljer, &[]);
    }
    r
}

fn kjor_uten_detaljer(rot: &Path, args: &[String], dato: &str) -> Result<Vec<String>, String> {
    let oppsett = Oppsett::fra_miljo()?;
    let frie = frie(args);
    if matches!(frie.first().map(String::as_str), Some("sikre" | "kontroller")) || (frie.first().map(String::as_str) == Some("regnskapsforer") && har(args, "--eldre")) {
        godkjenn_om_noedvendig(rot, &oppsett)?;
    }
    if matches!(frie.first().map(String::as_str), Some("sikre" | "kontroller" | "hent-tilbake")) {
        godta_liste_om_noedvendig(rot, &oppsett)?;
    }
    let linjer = match frie.first().map(String::as_str) {
        None | Some("vis") => vis(rot, &oppsett),
        Some("legg-til") => {
            let (plass, hemmelig) = match frie.get(1).map(String::as_str) {
                Some("mappe") => {
                    let sti = PathBuf::from(frie.get(2).ok_or_else(|| tr!("Oppgi mappa: ekorn lager legg-til mappe <sti> --land NO"))?);
                    let navn = valg(args, "--navn").unwrap_or_else(|| lager::foreslaa_navn(&sti.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()));
                    (Plass { navn, slag: Slag::Mappe { sti }, land: land(args)?, drift: String::new() }, None)
                }
                Some("s3") => {
                    let (Some(endpoint), Some(bucket)) = (frie.get(2), frie.get(3)) else {
                        return Err(tr!("Oppgi adressen og bøtta: ekorn lager legg-til s3 <adresse> <bøtte> --region <region> --nokkel-id <id> --land NO"));
                    };
                    let region = valg(args, "--region").ok_or_else(|| tr!("Oppgi regionen med --region. Leverandøren oppgir den. Ingenting er endret."))?;
                    let nokkel_id = valg(args, "--nokkel-id").ok_or_else(|| tr!("Oppgi nøkkel-id-en med --nokkel-id. Ingenting er endret."))?;
                    let navn = valg(args, "--navn").unwrap_or_else(|| lager::foreslaa_navn(bucket));
                    let land = land(args)?;
                    let hemmelig = les_skjult("EKORN_S3_HEMMELIG", &tr!("Den hemmelige nøkkelen (vises ikke): ")).ok_or_else(|| tr!("Fikk ingen hemmelig nøkkel. Ingenting er endret."))?;
                    (Plass { navn, slag: Slag::S3 { endpoint: endpoint.clone(), bucket: bucket.clone(), region, nokkel_id }, land, drift: String::new() }, Some(Hemmelig::ny(hemmelig)))
                }
                _ => return Err(tr!("Skriv ekorn lager legg-til mappe <sti> --land NO, eller ekorn lager legg-til s3 <adresse> <bøtte> --region <region> --nokkel-id <id> --land NO.")),
            };
            let navn = plass.navn.clone();
            let mut ut = lager::legg_til(rot, &oppsett, plass, hemmelig, dato)?;
            ut.push(lager::etter_legg_til(rot, &oppsett, &navn, dato));
            ut
        }
        Some("bli-med") if args.iter().any(|a| a == "--standard") || valg(args, "--adresse").is_some() => {
            // Standardstedet: ingen kode å lime inn. Ekorn ber om en plass og blir med.
            let adresse = valg(args, "--adresse").or_else(lager::paamelding::adresse).ok_or_else(|| tr!("Denne utgaven av Ekorn har ikke et standard lagringssted. Oppgi adressen: ekorn lager bli-med --adresse https://…  Ingenting er endret."))?;
            let mut ut = lager::paamelding::bli_med(rot, &oppsett, &adresse, &lager::s3::Nett::default(), dato)?;
            if let Some(navn) = lager::Konfig::les(&oppsett)?.plasser.last().map(|p| p.navn.clone()) {
                ut.push(lager::etter_legg_til(rot, &oppsett, &navn, dato));
            }
            ut
        }
        Some("paamelding") => paamelding(&oppsett, args)?,
        Some("bli-med") => {
            // Koden er et passord: den leses helst skjult, så den ikke havner i skallets historikk.
            let kode = match frie.get(1) {
                Some(k) => k.clone(),
                None => les_skjult("EKORN_LAGER_KODE", &tr!("Lim inn invitasjonen (vises ikke): ")).ok_or_else(|| tr!("Fikk ingen invitasjon. Ingenting er endret."))?,
            };
            let mut ut = lager::bli_med(rot, &oppsett, &kode, dato)?;
            if let Some(navn) = lager::Konfig::les(&oppsett)?.plasser.last().map(|p| p.navn.clone()) {
                ut.push(lager::etter_legg_til(rot, &oppsett, &navn, dato));
            }
            ut
        }
        Some("test") => {
            let konfig = lager::Konfig::les(&oppsett)?;
            let navn: Vec<String> = match frie.get(1) {
                Some(n) => vec![n.clone()],
                None => konfig.plasser.iter().map(|p| p.navn.clone()).collect(),
            };
            if navn.is_empty() {
                return Err(tr!("Ingen lagringssteder er satt opp ennå. Ingenting er prøvd."));
            }
            navn.iter().map(|n| prov(rot, &oppsett, n, dato)).collect()
        }
        Some("hent-tilbake") => {
            let aar = aarstall(frie.get(1))?;
            let til = valg(args, "--til").map(PathBuf::from);
            let (mappe, filer, fra) = lager::hent_tilbake(rot, &oppsett, aar, til.as_deref()).map_err(|s| s.terminal())?;
            let mut ut = vec![match mappe {
                Some(m) => tr!("Hentet {aar} fra {fra}, låst opp og pakket ut i {mappe}, som bare du kan lese. Ingenting i regnskapsmappa er endret.", aar, fra, mappe = m.display()),
                None => tr!("Hentet {aar} fra {fra}, låst opp og pakket ut for å prøve. Den opplåste kopien er slettet igjen, og ingenting i regnskapsmappa er endret. Vil du ha filene, bruk --til <mappe>.", aar, fra),
            }];
            ut.push(tr!("{n} filer:", n = filer.len()));
            ut.extend(filer.iter().map(|f| format!("  {f}")));
            ut
        }
        Some("gjenopprettingsark") => {
            // Uten --til: hjemmemappa, der eieren finner arket igjen.
            let til = valg(args, "--til").map(PathBuf::from).or_else(lager::standardmappe_for_ark);
            let fil = lager::gjenopprettingsark(rot, &oppsett, dato, til.as_deref())?;
            vec![
                tr!("Gjenopprettingsarket er skrevet. Det har den hemmelige nøkkelen din, og bare du kan lese fila:"),
                String::new(),
                format!("    {}", fil.display()),
                String::new(),
                tr!("Skriv det ut, legg arket et trygt sted, og slett fila etterpå (rm {fil}). Mister du både maskinen og arket, kan ingen lese kopiene.", fil = fil.display()),
            ]
        }
        Some("inviter") => {
            let mangler = |n: &str| tr!("Oppgi {valg}. Ingenting er laget.", valg = n);
            let navn = valg(args, "--navn").ok_or_else(|| mangler("--navn"))?;
            let endpoint = valg(args, "--endpoint").ok_or_else(|| mangler("--endpoint"))?;
            let bucket = valg(args, "--bucket").ok_or_else(|| mangler("--bucket"))?;
            let region = valg(args, "--region").ok_or_else(|| mangler("--region"))?;
            let nokkel_id = valg(args, "--nokkel-id").ok_or_else(|| mangler("--nokkel-id"))?;
            let land = land(args)?;
            lager::land_tillatt(&land)?;
            let drift = valg(args, "--kontakt").unwrap_or_default();
            let hemmelig = les_skjult("EKORN_S3_HEMMELIG", &tr!("Den hemmelige nøkkelen til vennens lagringssted (vises ikke): ")).ok_or_else(|| tr!("Fikk ingen hemmelig nøkkel. Ingenting er laget."))?;
            let kode = invitasjon::lag(&invitasjon::Invitasjon { navn, endpoint, bucket, region, nokkel_id, hemmelig: Hemmelig::ny(hemmelig), land: land.to_uppercase(), drift });
            // Koden skrives bare hit, én gang. Den føres ikke i loggen.
            println!("{}", tr!("Invitasjonen er laget. Ekorn viser den bare nå:"));
            println!();
            println!("{kode}");
            println!();
            vec![
                tr!("Koden er et passord. Den er omkodet, ikke kryptert: den som har den, kan legge filer i lagringsstedet, hente dem og slette dem. Send den som et passord: i en passordbehandler, i en melding som slettes etterpå, eller ansikt til ansikt. Ikke i en vanlig e-post eller en gruppechat."),
                tr!("Kommer koden på avveie: lag en ny nøkkel hos leverandøren eller i S3-tjeneren, slett den gamle, og lag en ny invitasjon."),
                tr!("Send med dette til vennen: legg koden til med ekorn lager bli-med, eller under Lagring i vinduet. Dette blir ett av minst tre lagringssteder vennen trenger. Vennen lager sin egen krypteringsnøkkel (ekorn ny-nokkel), så du kan ikke lese kopiene."),
            ]
        }
        Some("fjern") => lager::fjern(rot, &oppsett, frie.get(1).ok_or_else(|| tr!("Oppgi navnet på lagringsstedet: ekorn lager fjern <navn>"))?, dato)?,
        Some("sikre") => lager::sikre(rot, &oppsett, aarstall(frie.get(1))?, dato)?,
        Some("arbeidskopi") => match valg(args, "--hent").map(PathBuf::from) {
            None if har(args, "--av") => lager::arbeidskopi::slaa_av(rot, &oppsett)?,
            None => lager::arbeidskopi::slaa_paa(rot, &oppsett, lager::arbeidskopi::naa())?,
            Some(til) => {
                let h = lager::arbeidskopi::hent(rot, &oppsett, &til)?;
                let mut ut = vec![tr!("Hentet arbeidskopien fra {tid}, som lå i {sted}. Den er pakket ut i {mappe}, som bare du kan lese. Ingenting annet er endret. Låste år har sine egne kopier (ekorn lager hent-tilbake <år>).", tid = h.tid.format("%d.%m.%Y %H:%M"), sted = h.sted, mappe = til.display())];
                ut.push(tr!("{n} filer:", n = h.filer.len()));
                ut.extend(h.filer.iter().map(|f| format!("  {f}")));
                if !h.mangler.is_empty() {
                    ut.push(tr!("Disse bilagene hørte til kopien, men ligger ikke i noen av lagringsstedene slik de var:"));
                    ut.extend(h.mangler.iter().map(|f| format!("  {f}")));
                }
                ut
            }
        },
        Some("kontroller") => {
            let r = lager::kontroller(rot, &oppsett, dato)?;
            let mut ut = r.linjer.clone();
            if r.kontrollert == 0 && r.funn.is_empty() {
                // Ingen år er kopiert ennå: linjene sier det, og ingenting er «i orden».
            } else if r.funn.is_empty() {
                ut.insert(0, tr!("Årskontrollen fant ingenting galt."));
            } else {
                ut.push(tr!("Årskontrollen fant dette:"));
                ut.extend(r.funn.iter().map(|f| format!("  - {f}")));
            }
            ut
        }
        Some("regnskapsforer") => {
            let nokkel = frie.get(1).ok_or_else(|| tr!("Oppgi regnskapsførerens offentlige nøkkel: ekorn lager regnskapsforer <nøkkel>. Den begynner med age1."))?;
            if !har(args, "--fjern") {
                ved_tastaturet(&tr!("Den som har nøkkelen, kan lese nye kopier av regnskapet"))?;
            }
            let mut ut = lager::regnskapsforer(rot, &oppsett, nokkel, har(args, "--fjern"), dato)?;
            if har(args, "--eldre") {
                ut.extend(lager::krypter_paa_nytt(rot, &oppsett, dato)?);
            }
            ut
        }
        Some("rydd") => lager::rydd(rot, &oppsett, aarstall(frie.get(1))?, dato)?,
        Some("signering") => signeringen(rot, &oppsett, frie.get(1).map(String::as_str))?,
        Some("mottakere") => match (frie.get(1).map(String::as_str), mottakere::status(rot, &oppsett)) {
            (Some("godkjenn"), Status::Ingen) => return Err(tr!("{fil} har ingen mottakere å godkjenne. Lag en nøkkel først (ekorn ny-nokkel).", fil = mottakere::FIL)),
            (Some("godkjenn"), Status::IkkeGodkjent { grunn, .. }) => spoer_om_godkjenning(rot, &oppsett, &grunn)?,
            (Some("godkjenn"), Status::Godkjent(_)) => vec![tr!("Lista er allerede godkjent. Ingenting er endret.")],
            (Some(annet), _) => return Err(tr!("«{annet}» er ikke noe ekorn lager mottakere kan. Skriv ekorn lager mottakere, eller ekorn lager mottakere godkjenn. Ingenting er endret.", annet)),
            (None, status) => {
                let mut ut = vec![match &status {
                    Status::Ingen => tr!("Ingen mottakere ennå. Lag nøkkelen din først (ekorn ny-nokkel)."),
                    Status::Godkjent(_) => tr!("Du har godkjent lista. Disse kan lese nye kopier:"),
                    Status::IkkeGodkjent { grunn, .. } => tr!("{grunn} Ingen kopier lages før du har godkjent den (ekorn lager mottakere godkjenn). Disse står i lista:", grunn),
                }];
                ut.extend(mottakere::beskriv(rot, &oppsett).into_iter().map(|l| format!("  {l}")));
                ut
            }
        },
        Some(annet) => {
            return Err(tr!("«{annet}» er ikke noe ekorn lager kan. Velg legg-til, bli-med, test, sikre, arbeidskopi, kontroller, hent-tilbake, gjenopprettingsark, regnskapsforer, mottakere, signering, inviter, fjern eller rydd. Ingenting er endret.", annet));
        }
    };
    Ok(linjer)
}
