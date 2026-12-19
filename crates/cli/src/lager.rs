//! `ekorn lager`: lagrene kopiene ligger i, årskontrollen og regnskapsføreren
//! (docs/lagring.md). Logikken bor i `ekorn_core::lager`.
//!
//! Hemmelige nøkler og invitasjonskoder leses fra miljøet eller skjult fra tastaturet, og
//! står aldri i linjene som vises eller føres i loggen.

use std::io::{IsTerminal, Write};
use std::path::{Path, PathBuf};

use ekorn_core::lager::{self, invitasjon, Hemmelig, Oppsett, Plass, Slag};
use ekorn_core::{i_dag, tr};

/// Verdien etter et valg, som `--land NO`.
fn valg(args: &[String], navn: &str) -> Option<String> {
    args.iter().position(|a| a == navn).and_then(|i| args.get(i + 1)).filter(|v| !v.starts_with("--")).cloned()
}

fn har(args: &[String], navn: &str) -> bool {
    args.iter().any(|a| a == navn)
}

/// Argumentene som ikke er valg eller verdien til et valg.
fn frie(args: &[String]) -> Vec<String> {
    let med_verdi = ["--land", "--navn", "--region", "--nokkel-id", "--endpoint", "--bucket", "--kontakt"];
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
        if terminal {
            let _ = std::process::Command::new("stty").arg(arg).stdin(std::process::Stdio::inherit()).status();
        }
    };
    stty("-echo");
    let mut linje = String::new();
    let lest = std::io::stdin().read_line(&mut linje);
    stty("echo");
    eprintln!();
    lest.ok().filter(|n| *n > 0).map(|_| linje.trim().to_string()).filter(|s| !s.is_empty())
}

fn land(args: &[String]) -> Result<String, String> {
    valg(args, "--land").ok_or_else(|| tr!("Oppgi landet lagringsstedet ligger i, for eksempel --land NO. Ekorn spør fordi regnskapet skal oppbevares i Norge. Ingenting er endret."))
}

fn vis(rot: &Path, oppsett: &Oppsett) -> Vec<String> {
    let o = lager::oversikt(rot, oppsett, i_dag());
    let mut ut = vec![lager::sammendrag(rot, oppsett, i_dag()), String::new()];
    let steg = lager::steg(rot, oppsett, i_dag());
    if steg != lager::Steg::Ferdig {
        let (nr, tittel, setning) = lager::stegtekst(&steg);
        ut.push(tr!("Steg {nr} av 3: {tittel}. {setning}", nr, tittel, setning));
        ut.push(match steg {
            lager::Steg::VelgSted { .. } => tr!("  ekorn lager bli-med (en invitasjon), ekorn lager legg-til mappe <sti> --land NO, eller ekorn lager legg-til s3 <adresse> <bøtte> --region <region> --nokkel-id <id> --land NO"),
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
            if let Some(g) = &s.gjor {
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
    let a = a.ok_or_else(|| tr!("Oppgi årstallet, for eksempel 2025."))?;
    a.parse::<i32>().ok().filter(|n| (1900..3000).contains(n)).ok_or_else(|| tr!("«{a}» er ikke et årstall. Skriv året med fire siffer, for eksempel 2025.", a))
}

/// Prøver et lagringssted, og gir linja som skal vises (også når det ikke virker).
fn prov(rot: &Path, oppsett: &Oppsett, navn: &str, dato: &str) -> String {
    lager::proev_navn(rot, oppsett, navn, dato).unwrap_or_else(|e| e)
}

/// Kjører `ekorn lager …`. Gir linjene som er vist (de føres i loggen).
pub fn kjor(rot: &Path, args: &[String], dato: &str) -> Result<Vec<String>, String> {
    let oppsett = Oppsett::fra_miljo();
    let frie = frie(args);
    let linjer = match frie.first().map(String::as_str) {
        None => vis(rot, &oppsett),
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
            ut.push(prov(rot, &oppsett, &navn, dato));
            ut
        }
        Some("bli-med") => {
            // Koden er et passord: den leses helst skjult, så den ikke havner i skallets historikk.
            let kode = match frie.get(1) {
                Some(k) => k.clone(),
                None => les_skjult("EKORN_LAGER_KODE", &tr!("Lim inn invitasjonen (vises ikke): ")).ok_or_else(|| tr!("Fikk ingen invitasjon. Ingenting er endret."))?,
            };
            let mut ut = lager::bli_med(rot, &oppsett, &kode, dato)?;
            if let Some(navn) = lager::Konfig::les(&oppsett)?.plasser.last().map(|p| p.navn.clone()) {
                ut.push(prov(rot, &oppsett, &navn, dato));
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
            let (mappe, filer, fra) = lager::hent_tilbake(rot, &oppsett, aar)?;
            let mut ut = vec![tr!("Hentet {aar} fra {fra}, låst opp og pakket ut i {mappe}. Ingenting i regnskapsmappa er endret.", aar, fra, mappe = mappe.display())];
            ut.push(tr!("{n} filer:", n = filer.len()));
            ut.extend(filer.iter().map(|f| format!("  {f}")));
            ut
        }
        Some("gjenopprettingsark") => {
            let fil = lager::gjenopprettingsark(rot, &oppsett, dato)?;
            vec![
                tr!("Gjenopprettingsarket er skrevet til {fil}. Bare du kan lese fila.", fil = fil.display()),
                tr!("Skriv det ut og legg det et trygt sted. Slett fila etterpå: den inneholder nøkkelen din. Mister du både maskinen og arket, kan ingen lese kopiene."),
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
            println!("{}", tr!("Invitasjonen er et passord: den gir tilgang til lagringsstedet. Gi den til vennen på en trygg måte (en passordbehandler eller ansikt til ansikt), ikke i en vanlig e-post. Ekorn viser den bare nå."));
            println!();
            println!("{kode}");
            println!();
            vec![tr!("Vennen legger den til med ekorn lager bli-med, eller i vinduet under Lagring.")]
        }
        Some("fjern") => lager::fjern(rot, &oppsett, frie.get(1).ok_or_else(|| tr!("Oppgi navnet på lagringsstedet: ekorn lager fjern <navn>"))?, dato)?,
        Some("sikre") => lager::sikre(rot, &oppsett, aarstall(frie.get(1))?, dato)?,
        Some("kontroller") => {
            let r = lager::kontroller(rot, &oppsett, dato)?;
            let mut ut = r.linjer.clone();
            if r.funn.is_empty() {
                ut.insert(0, tr!("Årskontrollen fant ingenting galt."));
            } else {
                ut.push(tr!("Årskontrollen fant dette:"));
                ut.extend(r.funn.iter().map(|f| format!("  - {f}")));
            }
            ut
        }
        Some("regnskapsforer") => {
            let nokkel = frie.get(1).ok_or_else(|| tr!("Oppgi regnskapsførerens offentlige nøkkel: ekorn lager regnskapsforer <nøkkel>. Den begynner med age1."))?;
            let mut ut = lager::regnskapsforer(rot, &oppsett, nokkel, har(args, "--fjern"), dato)?;
            if har(args, "--eldre") {
                ut.extend(lager::krypter_paa_nytt(rot, &oppsett, dato)?);
            }
            ut
        }
        Some("rydd") => lager::rydd(rot, &oppsett, aarstall(frie.get(1))?, dato)?,
        Some(annet) => {
            return Err(tr!("«{annet}» er ikke noe ekorn lager kan. Velg legg-til, bli-med, test, sikre, kontroller, hent-tilbake, gjenopprettingsark, regnskapsforer, inviter, fjern eller rydd. Ingenting er endret.", annet));
        }
    };
    Ok(linjer)
}
