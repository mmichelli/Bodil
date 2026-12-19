//! Bankenes egne CSV-eksporter, og SAF-T fra et regnskapssystem, gjort om til Ekorns
//! bankeksport: `dato,beskrivelse,belop`, eldste først.
//!
//! Fila fra banken eller regnskapssystemet står urørt. Det som utelates (reserverte
//! poster, sumlinjer) sies i merknadene, og alt som ikke kan leses sikkert stopper
//! importen med linjenummeret i fila brukeren ga.

use crate::regnskap::{norm, til_ore};
use crate::tr;
use crate::veiviser::csv_felt;

fn kolonnenavn(k: &str) -> String {
    norm(k).replace('ø', "o").replace('å', "a").replace('æ', "ae").trim_end_matches(':').trim().to_string()
}

const DATO: [&str; 12] = ["dato", "bokfort", "bokforingsdato", "bokfort dato", "bokforingsdag", "utfort dato", "utfort", "transaksjonsdato", "date", "booking date", "rentedato", "valuteringsdato"];
const TEKST: [&str; 9] = ["beskrivelse", "forklaring", "tekst", "transaksjonstekst", "tittel", "melding", "description", "text", "detaljer"];
/// Leses bare når hovedkolonnen er tom.
const TEKST_ELLERS: [&str; 3] = ["transaksjonstype", "betalingstype", "type"];
const BELOP: [&str; 5] = ["belop", "belop i nok", "belop nok", "belop (nok)", "amount"];
const INN: [&str; 5] = ["inn", "inn pa konto", "inn pa kontoen", "innskudd", "kredit"];
const UT: [&str; 6] = ["ut", "ut fra konto", "ut av konto", "ut av kontoen", "uttak", "debet"];
const VALUTA: [&str; 3] = ["valuta", "valutakode", "currency"];

fn dato(s: &str) -> Option<String> {
    crate::veiviser::iso_dato(s).or_else(|| {
        let d = ["%Y/%m/%d", "%d-%m-%Y", "%d.%m.%y"].iter().find_map(|f| chrono::NaiveDate::parse_from_str(s.trim(), f).ok())?;
        (chrono::Datelike::year(&d) > 1900).then(|| d.format("%Y-%m-%d").to_string())
    })
}

/// Fila som skrives er Ekorns eget format, og er den samme på alle språk.
fn skriv(rader: &[(String, String, i64)]) -> String {
    let mut ut = String::from("dato,beskrivelse,belop\n");
    for (dato, tekst, ore) in rader {
        let tekst = if tekst.contains([',', '"', ';']) { format!("\"{}\"", tekst.replace('"', "\"\"")) } else { tekst.clone() };
        ut += &format!("{dato},{tekst},{}{}.{:02}\n", if *ore < 0 { "-" } else { "" }, ore.abs() / 100, ore.abs() % 100);
    }
    ut
}

/// Leser en CSV slik banken eksporterer den. `Ok(None)` betyr at ingen overskrift ble
/// kjent igjen, og at fila overlates til den vanlige leseren (som sier hva som mangler).
pub fn csv_fra_bank(tekst: &str, aar: i32) -> Result<Option<(String, Vec<String>)>, String> {
    let tekst = tekst.trim_start_matches('\u{feff}');
    let linjer: Vec<(usize, &str)> = tekst.lines().enumerate().filter(|(_, l)| !l.trim().is_empty()).collect();
    // Overskriften er den første linja (blant de 20 første) som har en kolonne for dato og
    // en for beløp. Banker legger gjerne kontonummer og periode over den.
    let finn = |kol: &[String], navn: &[&str]| navn.iter().find_map(|n| kol.iter().position(|k| k == n));
    let mut hode = None;
    'let_etter: for (plass, (_, linje)) in linjer.iter().enumerate().take(20) {
        for skille in [';', '\t', ','] {
            let Some(felt) = csv_felt(linje, skille) else { continue };
            let kol: Vec<String> = felt.iter().map(|k| kolonnenavn(k)).collect();
            if finn(&kol, &DATO).is_some() && (finn(&kol, &BELOP).is_some() || (finn(&kol, &INN).is_some() && finn(&kol, &UT).is_some())) {
                hode = Some((plass, skille, kol));
                break 'let_etter;
            }
        }
    }
    let Some((plass, skille, kol)) = hode else { return Ok(None) };
    let k_dato = finn(&kol, &DATO).unwrap();
    let k_tekst: Vec<usize> = TEKST.iter().filter_map(|n| kol.iter().position(|k| k == n)).collect();
    let k_navn = kol.iter().position(|k| k == "navn");
    let k_ellers: Vec<usize> = TEKST_ELLERS.iter().filter_map(|n| kol.iter().position(|k| k == n)).collect();
    if k_tekst.is_empty() && k_navn.is_none() && k_ellers.is_empty() {
        return Ok(None);
    }
    let (k_belop, k_inn, k_ut) = (finn(&kol, &BELOP), finn(&kol, &INN), finn(&kol, &UT));
    let k_valuta = finn(&kol, &VALUTA);
    let k_status = kol.iter().position(|k| k == "status");

    let mut rader: Vec<(String, String, i64)> = Vec::new();
    let (mut reservert, mut uten_dato) = (0usize, Vec::<String>::new());
    for (i, linje) in &linjer[plass + 1..] {
        let linje_nr = i + 1;
        let mut felt = csv_felt(linje, skille).ok_or_else(|| tr!("Bankfila, linje {linje_nr}: et anførselstegn avsluttes ikke. Rett linja, eller last ned fila på nytt fra banken.", linje_nr))?;
        // En tom kolonne til slutt (linja ender med skilletegn) er ikke et felt.
        while felt.len() > kol.len() && felt.last().is_some_and(|f| f.is_empty()) {
            felt.pop();
        }
        if felt.len() > kol.len() {
            return Err(tr!("Bankfila, linje {linje_nr}: har {felt} felt, men overskriften har {kolonner}. Står det et skilletegn i beskrivelsen, sett beskrivelsen i anførselstegn.", linje_nr, felt = felt.len(), kolonner = kol.len()));
        }
        felt.resize(kol.len(), String::new());
        if felt.iter().all(|f| f.is_empty()) {
            continue;
        }
        let status = k_status.map(|k| kolonnenavn(&felt[k])).unwrap_or_default();
        if matches!(kolonnenavn(&felt[k_dato]).as_str(), "reservert" | "venter" | "pending") || matches!(status.as_str(), "reservert" | "venter" | "pending" | "ikke bokfort") {
            reservert += 1;
            continue;
        }
        let tekst = {
            let mut deler: Vec<String> = k_tekst.iter().map(|k| felt[*k].clone()).filter(|t| !t.is_empty()).take(1).collect();
            if let Some(navn) = k_navn.map(|k| felt[k].clone()).filter(|n| !n.is_empty()) {
                if !deler.iter().any(|d| d.to_lowercase().contains(&navn.to_lowercase())) {
                    deler.push(navn);
                }
            }
            if deler.is_empty() {
                deler.extend(k_ellers.iter().map(|k| felt[*k].clone()).filter(|t| !t.is_empty()).take(1));
            }
            deler.join(" ").replace('|', "/").split_whitespace().collect::<Vec<_>>().join(" ")
        };
        if felt[k_dato].is_empty() {
            // En sum- eller saldolinje fra banken er ikke en transaksjon.
            let foerste = felt.iter().find(|f| !f.is_empty()).map(|f| f.to_lowercase()).unwrap_or_default();
            if ["sum", "saldo", "inngående", "utgående", "totalt"].iter().any(|o| foerste.starts_with(o)) {
                uten_dato.push(felt.iter().find(|f| !f.is_empty()).cloned().unwrap_or_default());
                continue;
            }
            return Err(tr!("Bankfila, linje {linje_nr}: mangler dato. Fyll inn datoen, eller last ned fila på nytt fra banken.", linje_nr));
        }
        let d = dato(&felt[k_dato]).ok_or_else(|| tr!("Bankfila, linje {linje_nr}: «{verdi}» er ikke en gyldig dato. Datoen skal stå som ÅÅÅÅ-MM-DD eller DD.MM.ÅÅÅÅ.", linje_nr, verdi = felt[k_dato]))?;
        if let Some(v) = k_valuta.map(|k| felt[k].to_uppercase()).filter(|v| !v.is_empty() && v != "NOK") {
            return Err(tr!("Bankfila, linje {linje_nr}: beløpet er i {valuta}. Ekorn fører bare kontoer i norske kroner: en valutakonto er utenfor modellen. Last ned eksporten for selskapets konto i NOK.", linje_nr, valuta = v));
        }
        let les = |k: usize| -> Result<Option<i64>, String> {
            if felt[k].is_empty() {
                return Ok(None);
            }
            til_ore(&felt[k]).map(Some).ok_or_else(|| tr!("Bankfila, linje {linje_nr}: «{verdi}» er ikke et gyldig beløp. Beløpet skal være et tall, for eksempel -1250,00.", linje_nr, verdi = felt[k]))
        };
        let belop = match (k_belop, k_inn, k_ut) {
            (Some(k), _, _) => les(k)?.ok_or_else(|| tr!("Bankfila, linje {linje_nr}: mangler beløp. Fyll inn beløpet, eller last ned fila på nytt fra banken.", linje_nr))?,
            (None, Some(inn), Some(ut)) => match (les(inn)?.filter(|b| *b != 0), les(ut)?.filter(|b| *b != 0)) {
                (Some(_), Some(_)) => return Err(tr!("Bankfila, linje {linje_nr}: har beløp både inn og ut. Del den i to linjer.", linje_nr)),
                (Some(b), None) if b < 0 => return Err(tr!("Bankfila, linje {linje_nr}: negativt beløp i kolonnen for penger inn. Ekorn gjetter ikke på om det er en korreksjon eller en utbetaling. Gikk pengene ut av kontoen, flytt beløpet til kolonnen for penger ut, uten minustegn.", linje_nr)),
                (Some(b), None) => b,
                (None, Some(b)) => -b.abs(),
                (None, None) => 0,
            },
            _ => unreachable!("kontrollert da overskriften ble funnet"),
        };
        if belop == 0 {
            return Err(tr!("Bankfila, linje {linje_nr}: beløpet er 0. Fjern linja hvis den ikke er en transaksjon.", linje_nr));
        }
        if tekst.is_empty() {
            return Err(tr!("Bankfila, linje {linje_nr}: mangler beskrivelse. Skriv hva betalingen gjaldt, eller last ned fila på nytt fra banken.", linje_nr));
        }
        if !d.starts_with(&format!("{aar}-")) {
            return Err(tr!("Bankfila, linje {linje_nr}: datoen {dato} ligger utenfor {aar}. Last ned bare transaksjonene for {aar} fra banken.", linje_nr, dato = d, aar));
        }
        rader.push((d, tekst, belop));
    }
    let mut merknader = Vec::new();
    if plass > 0 {
        merknader.push(tr!("Overskriften står på linje {linje_nr} i fila. Linjene over den er ikke transaksjoner, og er ikke tatt med.", linje_nr = linjer[plass].0 + 1));
    }
    // Banker lister gjerne nyeste først. Regnskapet føres i den rekkefølgen det skjedde.
    let stiger = rader.windows(2).all(|p| p[0].0 <= p[1].0);
    let synker = rader.windows(2).all(|p| p[0].0 >= p[1].0);
    if !stiger && synker {
        rader.reverse();
        merknader.push(tr!("Fila hadde nyeste først. Linjene er snudd, så de står i den rekkefølgen det skjedde."));
    } else if !stiger {
        rader.sort_by(|a, b| a.0.cmp(&b.0));
        merknader.push(tr!("Linjene sto ikke i rekkefølge etter dato, og er sortert."));
    }
    if reservert > 0 {
        merknader.push(if reservert == 1 {
            tr!("1 linje er reservert eller venter, og er ikke bokført av banken ennå. Den er ikke tatt med.")
        } else {
            tr!("{n} linjer er reservert eller venter, og er ikke bokført av banken ennå. De er ikke tatt med.", n = reservert)
        });
    }
    if !uten_dato.is_empty() {
        let liste = uten_dato.join(", ");
        merknader.push(if uten_dato.len() == 1 {
            tr!("1 linje uten dato ({liste}) er en sum eller saldo, ikke en transaksjon. Den er ikke tatt med.", liste)
        } else {
            tr!("{n} linjer uten dato ({liste}) er summer eller saldoer, ikke transaksjoner. De er ikke tatt med.", n = uten_dato.len(), liste)
        });
    }
    Ok(Some((skriv(&rader), merknader)))
}

/// Er XML-fila en SAF-T Financial, slik regnskapssystemene eksporterer den?
pub fn er_saft(xml: &str) -> bool {
    xml.contains("AuditFile") && xml.contains("GeneralLedgerEntries")
}

/// Henter linjene på bankkontoen (19xx i NS 4102) fra en SAF-T Financial, slik Tripletex,
/// Fiken, Visma og PowerOffice eksporterer den. Bare bevegelsene på bankkontoen brukes:
/// hvordan det andre systemet har ført dem, leses ikke. Debet på bankkontoen er penger inn.
pub fn saft_til_csv(xml: &str, aar: i32) -> Result<(String, Vec<String>), String> {
    let dok = roxmltree::Document::parse(xml.trim_start_matches('\u{feff}')).map_err(|e| tr!("Fila kan ikke leses som XML ({feil}). Eksporter SAF-T på nytt fra regnskapssystemet.", feil = e))?;
    fn barn<'a, 'i>(n: roxmltree::Node<'a, 'i>, navn: &str) -> Option<roxmltree::Node<'a, 'i>> {
        n.children().find(|c| c.tag_name().name() == navn)
    }
    fn tekst<'a>(n: roxmltree::Node<'a, '_>, navn: &str) -> &'a str {
        barn(n, navn).and_then(|c| c.text()).map(str::trim).unwrap_or("")
    }
    /// Et beløp i øre. SAF-T skriver punktum som desimaltegn.
    fn ore(s: &str) -> Option<i64> {
        let (negativ, s) = match s.strip_prefix('-') {
            Some(r) => (true, r),
            None => (false, s),
        };
        let (kr, des) = s.split_once('.').unwrap_or((s, ""));
        let des = des.trim_end_matches('0');
        if kr.is_empty() || kr.len() > 13 || des.len() > 2 || !kr.chars().chain(des.chars()).all(|c| c.is_ascii_digit()) {
            return None;
        }
        let v = kr.parse::<i64>().ok()? * 100 + format!("{des:0<2}").parse::<i64>().ok()?;
        Some(if negativ { -v } else { v })
    }
    let kr = |o: i64| crate::regnskap::kr(o);
    if !dok.descendants().any(|n| n.tag_name().name() == "GeneralLedgerEntries") {
        return Err(tr!("Fila er XML, men ikke en SAF-T Financial med hovedboktransaksjoner (GeneralLedgerEntries). Eksporter SAF-T for hele regnskapsåret fra regnskapssystemet, eller last ned transaksjonene fra banken."));
    }
    if let Some(v) = dok.descendants().find(|n| n.tag_name().name() == "DefaultCurrencyCode").and_then(|n| n.text()).map(str::trim).filter(|v| !v.is_empty() && *v != "NOK") {
        return Err(tr!("SAF-T-fila er ført i {valuta}. Ekorn fører bare i norske kroner: et regnskap i annen valuta er utenfor modellen.", valuta = v));
    }
    let er_bank = |konto: &str| konto.len() == 4 && konto.starts_with("19") && konto.bytes().all(|b| b.is_ascii_digit());
    // (konto, dato, tekst, øre med fortegn)
    let mut alle: Vec<(String, String, String, i64)> = Vec::new();
    for tr in dok.descendants().filter(|n| n.tag_name().name() == "Transaction") {
        let tr_dato = tekst(tr, "TransactionDate");
        let tr_tekst = tekst(tr, "Description");
        for linje in tr.children().filter(|c| c.tag_name().name() == "Line") {
            let konto = tekst(linje, "AccountID");
            if !er_bank(konto) {
                continue;
            }
            let bilag = tekst(tr, "TransactionID");
            let belop = |slag: &str| -> Result<Option<i64>, String> {
                let Some(b) = barn(linje, slag) else { return Ok(None) };
                let t = tekst(b, "Amount");
                ore(t).map(Some).ok_or_else(|| tr!("SAF-T-fila, bilag {bilag} ({dato}): beløpet «{belop}» kan ikke leses. Eksporter SAF-T på nytt fra regnskapssystemet.", bilag, dato = tr_dato, belop = t))
            };
            let med_fortegn = match (belop("DebitAmount")?, belop("CreditAmount")?) {
                (Some(d), None) => d,
                (None, Some(k)) => -k,
                (Some(d), Some(k)) => d - k,
                (None, None) => return Err(tr!("SAF-T-fila, bilag {bilag} ({dato}): en linje på konto {konto} mangler beløp. Eksporter SAF-T på nytt fra regnskapssystemet.", bilag, dato = tr_dato, konto)),
            };
            let d = [tekst(linje, "ValueDate"), tr_dato].into_iter().find(|d| !d.is_empty()).and_then(|d| d.get(..10)).unwrap_or("");
            if chrono::NaiveDate::parse_from_str(d, "%Y-%m-%d").is_err() {
                return Err(tr!("SAF-T-fila, bilag {bilag} ({dato}): mangler en gyldig dato. Eksporter SAF-T på nytt fra regnskapssystemet.", bilag, dato = tr_dato));
            }
            // Står i bankeksport.csv, og er derfor alltid bokmål.
            let t = [tekst(linje, "Description"), tr_tekst].into_iter().find(|t| !t.is_empty()).unwrap_or("Uten tekst i regnskapssystemet");
            alle.push((konto.to_string(), d.to_string(), t.replace('|', "/").split_whitespace().collect::<Vec<_>>().join(" "), med_fortegn));
        }
    }
    let mut kontoer: Vec<String> = alle.iter().map(|l| l.0.clone()).collect();
    kontoer.sort();
    kontoer.dedup();
    match kontoer.len() {
        0 => return Err(tr!("SAF-T-fila har ingen bevegelser på en bankkonto (konto 1900 til 1999). Er selskapets bankkonto ført på en annen konto, last ned transaksjonene fra banken i stedet.")),
        1 => {}
        _ => return Err(tr!("SAF-T-fila har bevegelser på flere bankkontoer ({kontoer}). Ekorn fører én bankkonto: flere kontoer er utenfor modellen.", kontoer = kontoer.join(", "))),
    }
    let konto = &kontoer[0];
    let mut merknader = Vec::new();
    // Filas egen kontroll: inngående saldo pluss bevegelsene skal gi utgående saldo.
    let saldo = dok.descendants().filter(|n| n.tag_name().name() == "Account").find(|a| tekst(*a, "AccountID") == konto).and_then(|a| {
        let en = |debet: &str, kredit: &str| match (ore(tekst(a, debet)), ore(tekst(a, kredit))) {
            (None, None) => None,
            (d, k) => Some(d.unwrap_or(0) - k.unwrap_or(0)),
        };
        Some((en("OpeningDebitBalance", "OpeningCreditBalance")?, en("ClosingDebitBalance", "ClosingCreditBalance")?))
    });
    let sum: i64 = alle.iter().map(|l| l.3).sum();
    let mut rader: Vec<(String, String, i64)> = Vec::new();
    let (mut utenfor, mut nuller, mut aapning) = (0usize, 0usize, 0usize);
    for (_, d, t, b) in alle {
        let lav = t.to_lowercase();
        if !d.starts_with(&format!("{aar}-")) {
            utenfor += 1;
        } else if b == 0 {
            nuller += 1;
        } else if ["inngående balanse", "inngående saldo", "åpningsbalanse", "opening balance"].iter().any(|o| lav.contains(o)) {
            // Noen systemer fører inngående balanse som et bilag. Det er ikke penger inn.
            aapning += 1;
        } else {
            rader.push((d, t, b));
        }
    }
    if let Some((inn, ut)) = saldo {
        if inn + sum != ut {
            let (saldo_inn, gir, saldo_ut) = (kr(inn), kr(inn + sum), kr(ut));
            return Err(tr!("SAF-T-fila går ikke opp på konto {konto}: inngående saldo {saldo_inn} pluss bevegelsene gir {gir}, men utgående saldo står som {saldo_ut}. Eksporter fila på nytt for hele regnskapsåret.", konto, saldo_inn, gir, saldo_ut));
        }
        let (saldo_inn, saldo_ut) = (kr(inn), kr(ut));
        merknader.push(tr!("Konto {konto} i SAF-T-fila går opp: inngående saldo {saldo_inn} pluss bevegelsene gir utgående saldo {saldo_ut}.", konto, saldo_inn, saldo_ut));
    }
    merknader.push(tr!("Bare bevegelsene på bankkontoen er hentet. Hvordan det andre systemet har ført dem er ikke lest: Ekorn fører året selv, og spør om det som trengs."));
    if aapning > 0 {
        merknader.push(if aapning == 1 {
            tr!("1 linje er inngående balanse ført som bilag. Den er ikke en transaksjon, og er ikke tatt med.")
        } else {
            tr!("{n} linjer er inngående balanse ført som bilag. De er ikke transaksjoner, og er ikke tatt med.", n = aapning)
        });
    }
    if utenfor > 0 {
        merknader.push(if utenfor == 1 { tr!("1 linje er datert utenfor {aar}, og er ikke tatt med.", aar) } else { tr!("{n} linjer er datert utenfor {aar}, og er ikke tatt med.", n = utenfor, aar) });
    }
    if nuller > 0 {
        merknader.push(if nuller == 1 { tr!("1 linje har beløpet 0, og er ikke tatt med.") } else { tr!("{n} linjer har beløpet 0, og er ikke tatt med.", n = nuller) });
    }
    if rader.is_empty() {
        return Err(tr!("SAF-T-fila har ingen bevegelser på bankkontoen i {aar}. Kontroller at eksporten gjelder hele {aar}, eller last ned transaksjonene fra banken.", aar));
    }
    rader.sort_by(|a, b| a.0.cmp(&b.0));
    Ok((skriv(&rader), merknader))
}
