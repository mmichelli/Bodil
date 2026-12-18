//! Én samlet oversikt over et regnskapsår, for den som skal se over: regnskapsfører eller
//! en språkmodell. Den skiller det som er maskinelt kontrollert fra det som bygger på
//! eierens svar, og sier hva Bodil ikke kan kontrollere. Bare lesing: ingenting skrives.

use std::path::Path;

use crate::regnskap::kr;
use crate::{kjerne, laas, logg, spor, veiviser};

pub struct Gjennomgang {
    pub tekst: String,
    /// Funn som den som ser over må ta stilling til (avvik i kontrollen, endret fil).
    pub funn: Vec<String>,
}

fn tabell(hode: &str, rader: impl IntoIterator<Item = String>) -> String {
    let kolonner = hode.matches('|').count() - 1;
    format!("{hode}\n|{}\n{}\n", "---|".repeat(kolonner), rader.into_iter().collect::<Vec<_>>().join("\n"))
}

/// Bygger oversikten for året. `Err` når det ikke finnes noe regnskap å se over.
pub fn bygg(rot: &Path, aar: i32, i_dag: &str) -> Result<Gjennomgang, String> {
    let mappe = rot.join(aar.to_string());
    let md = std::fs::read_to_string(mappe.join("regnskap.md")).map_err(|_| format!("Fant ikke {aar}/regnskap.md. Før året først (bodil foer {aar})."))?;
    let selskap = std::fs::read_to_string(rot.join("selskap.yaml")).ok().map(|t| spor::Selskap::les(&t)).transpose()?;
    let sjekk = spor::sjekk(&md, selskap.as_ref())?;
    let mut funn: Vec<String> = sjekk.avvik.clone();
    let laast = laas::er_laast(rot, aar);
    let mut ut = format!("# Gjennomgang {aar}, {}\n\nLaget {i_dag} av Bodil {}. Org.nr. {}.{}\n\n", sjekk.navn, env!("CARGO_PKG_VERSION"), selskap.as_ref().map(|s| s.org_nummer.as_str()).unwrap_or("ukjent"), if laast { format!(" {aar} er låst: året er sendt inn, og filene kan ikke endres.") } else { String::new() });

    ut += "## Til deg som ser over\n\n\
Dette er regnskapet for et passivt holdingselskap, ført etter en låst modell: selskapet eier aksjer, og har ellers bare bankgebyrer, bankrenter, mottatt utbytte og transaksjoner med eieren. Alt annet stopper Bodil på.\n\n\
- **Maskinelt kontrollert:** at hver transaksjon er ført etter modellen, at tallene i regnskapet er de modellen gir, at balansen går opp, og at utbytte har dekning i fri egenkapital (aksjeloven § 8-1). Se «Kontroller Bodil har kjørt».\n\
- **Bygger på eierens svar:** alt under «Det som bygger på eierens svar». Det er her feil kan ligge: Bodil vet ikke om en utbetaling til eier var utbytte eller nedbetaling av lån, bare hva eieren svarte.\n\
- **Ikke kontrollert:** se «Det Bodil ikke kan kontrollere».\n\n\
Se særlig etter: klassifiseringen av penger til og fra eier, at det finnes vedtak for utbytte, skatteberegningen, og at åpningsbalansen er lik fjorårets godkjente årsregnskap. Lovtekst slås opp med `python3 scripts/lov.py <lov> <paragraf>`. Endre ingenting i et låst år.\n\n";

    // Veiviserens spor, når året er ført med den.
    let vv = kjerne::veiviser_les(rot, aar).and_then(|g| veiviser::kjor(&g));
    match &vv {
        Ok(vv) => {
            ut += "## Det som bygger på eierens svar\n\n";
            let svar: Vec<&veiviser::Ferdig> = vv.ferdige.iter().filter(|f| !f.automatisk).collect();
            if svar.is_empty() {
                ut += "Ingen. Alt er ført etter regel.\n\n";
            }
            for f in svar {
                ut += &format!("### {}\n\n", f.tittel);
                match &f.spoersmaal {
                    Some(s) => {
                        ut += &format!("Spørsmål: {}\n\n", s.tekst);
                        for h in &s.hjelp {
                            ut += &format!("> {h}\n\n");
                        }
                        let valgt = f.valgt.as_deref().unwrap_or("");
                        for v in &s.valg {
                            if v.id == valgt {
                                ut += &format!("- **Svar: {}.** {}\n", v.tekst, v.forklaring);
                            } else if let Some(grunn) = &v.sperret {
                                ut += &format!("- Ikke mulig: {}. {grunn}\n", v.tekst);
                            } else {
                                ut += &format!("- Ikke valgt: {}{}\n", v.tekst, if v.utenfor { " (utenfor modellen)" } else { "" });
                            }
                        }
                        ut += &format!("\nFørt som: {}.{}\n\n", f.utfall.trim_end_matches('.'), if s.lov.is_empty() { String::new() } else { format!(" Lov: {}.", s.lov.join(", ")) });
                    }
                    None => ut += &format!("{} ({})\n\n", f.utfall, f.grunn),
                }
            }
            ut += "## Det reglene avgjorde\n\n";
            let auto: Vec<String> = vv.ferdige.iter().filter(|f| f.automatisk).filter_map(|f| f.linje.as_ref().map(|l| format!("| {} | {} | {} | {} | {} |", l.dato, l.beskrivelse, kr(l.belop).trim_end_matches(" kr"), f.utfall, f.grunn))).collect();
            ut += &if auto.is_empty() { "Ingen transaksjoner er ført uten spørsmål.\n\n".to_string() } else { tabell("| Dato | Tekst i banken | Beløp | Ført som | Regel |", auto) + "\n" };
            match (&vv.regnskap_md, &vv.neste, &vv.utenfor) {
                (Some(ny), _, _) if *ny == md => ut += "regnskap.md er identisk med det bankeksporten og svarene gir.\n\n",
                (Some(_), _, _) => {
                    ut += "**regnskap.md er endret etter at veiviseren skrev den**, eller bankeksporten eller svarene er endret etterpå. Tallene under er fra fila slik den står.\n\n";
                    funn.push("regnskap.md er endret etter at veiviseren skrev den.".into());
                }
                (None, Some(s), _) => ut += &format!("Veiviseren er ikke ferdig: «{}» venter på svar. regnskap.md er altså ikke skrevet fra disse svarene.\n\n", s.tittel),
                (None, None, Some(grunn)) => ut += &format!("Veiviseren er stoppet: {grunn}\n\n"),
                _ => {}
            }
        }
        Err(grunn) => {
            ut += &format!("## Det som bygger på eierens svar\n\nSvarene fra veiviseren finnes ikke for dette året ({grunn}) Året er ikke ført med veiviseren, eller grunnlaget er flyttet. Klassifiseringen under er da den som står i regnskap.md, og hver linje bør ses over.\n\n");
        }
    }

    ut += "## Transaksjonene\n\n";
    ut += &tabell("| Dato | Tekst | Beløp | Hendelse i modellen | Bilag |", sjekk.spor.iter().filter(|p| p.hendelse.belop().is_some()).map(|p| format!("| {} | {} | {} | {} | {} |", p.dato, p.beskrivelse, kr(p.hendelse.belop().unwrap_or(0)), p.hendelse.navn(), p.bilag)));

    let a = &sjekk.aapning;
    ut += &format!(
        "\n## Åpningsbalansen\n\nHentet fra {}. Den skal være lik utgående balanse i fjorårets godkjente årsregnskap.\n\n",
        if sjekk.merknader.iter().any(|m| m.contains("selskap.yaml")) { "selskap.yaml (første år i Bodil)" } else { "fjorårskolonnen i regnskap.md" }
    );
    ut += &tabell(
        "| Post | 01.01 |",
        [("Bankinnskudd", a.bank), ("Aksjer i datterselskap", a.datter), ("Andre aksjer", a.andre), ("Aksjekapital", a.aksjekapital), ("Overkursfond", a.overkurs), ("Annen egenkapital", a.annen_ek), ("Lån fra aksjonær", a.laan), ("Leverandørgjeld", a.lev), ("Betalbar skatt", a.skatt), ("Avsatt utbytte", a.avsatt), ("Fremførbart underskudd", a.fremfoert)].into_iter().map(|(n, v)| format!("| {n} | {} |", kr(v))),
    );

    let tall = |k: &str| sjekk.beregnet.iter().find(|(n, _)| *n == k).map(|(_, v)| *v).unwrap_or(0);
    ut += "\n## Årets tall\n\n";
    if sjekk.beregnet.is_empty() {
        ut += "Modellen kom ikke gjennom året, se avvikene under. Tallene i regnskap.md er derfor ikke bekreftet.\n";
    } else {
        ut += &tabell(
            "| Post | 31.12 |",
            [
                ("Andre driftskostnader", "andre_driftskostnader"),
                ("Utbytte fra datterselskap", "utbytte_fra_datterselskap"),
                ("Utbytte fra andre aksjer", "utbytte_fra_andre_aksjer"),
                ("Gevinst ved realisasjon av aksjer", "gevinst_ved_realisasjon_av_aksjer"),
                ("Andre finansinntekter", "andre_finansinntekter"),
                ("Rentekostnader", "rentekostnader"),
                ("Tap ved realisasjon av aksjer", "tap_ved_realisasjon_av_aksjer"),
                ("Skattekostnad", "skattekostnad"),
                ("Årsresultat", "aarsresultat"),
                ("Bankinnskudd", "bankinnskudd"),
                ("Aksjer i datterselskap", "aksjer_i_datterselskap"),
                ("Andre aksjer", "andre_aksjer"),
                ("Sum eiendeler", "sum_eiendeler"),
                ("Aksjekapital", "aksjekapital"),
                ("Overkursfond", "overkursfond"),
                ("Annen egenkapital", "annen_egenkapital"),
                ("Lån fra aksjonær", "laan_fra_aksjonaer"),
                ("Leverandørgjeld", "leverandoergjeld"),
                ("Betalbar skatt", "betalbar_skatt"),
                ("Avsatt utbytte", "avsatt_utbytte"),
                ("Sum egenkapital og gjeld", "sum_egenkapital_og_gjeld"),
            ]
            .into_iter()
            .map(|(n, k)| format!("| {n} | {} |", kr(tall(k)))),
        );
        ut += "\n## Skatteberegningen\n\n";
        ut += &tabell(
            "| Steg | Beløp |",
            [
                ("Fremførbart underskudd 01.01", a.fremfoert),
                ("Mottatt utbytte", tall("utbytte_fra_datterselskap") + tall("utbytte_fra_andre_aksjer")),
                ("Skattepliktig del av utbyttet (3 %, 0 ved eierandel over 90 %)", tall("skattepliktig_utbytte")),
                ("Renteinntekter (fullt skattepliktige)", tall("andre_finansinntekter")),
                ("Fradrag: driftskostnader og rentekostnader", tall("andre_driftskostnader") + tall("rentekostnader")),
                ("Skattepliktig inntekt før fradrag", tall("skattepliktig_inntekt_foer_fradrag")),
                ("Anvendt fremført underskudd", tall("anvendt_fremfoert_underskudd")),
                ("Skattekostnad (22 %, rundet opp)", tall("skattekostnad")),
                ("Underskudd til fremføring neste år", tall("underskudd_til_fremfoering_neste_aar")),
                ("Utbytte utbetalt til eier i året (til aksjonærregisteroppgaven)", tall("utbytte_utbetalt")),
            ]
            .into_iter()
            .map(|(n, v)| format!("| {n} | {} |", kr(v))),
        );
        ut += "\nGevinst og tap på aksjer er holdt utenfor (fritaksmetoden, skatteloven § 2-38). Beregningen dekker ikke utsatt skatt, utenlandske aksjer eller aksjer utenfor fritaksmetoden.\n";
    }

    ut += "\n## Kontroller Bodil har kjørt\n\n";
    ut += &format!("- {} hendelser er kjørt gjennom bokføringsmodellen, den samme som er modellsjekket i `tla/Bodil.tla`.\n", sjekk.spor.len());
    ut += "- Etter hver hendelse: balansen går opp, hovedboken stemmer med balansen, ingen gjeldspost er negativ, utbytte har dekning.\n";
    ut += "- Hvert tall i regnskap.md er sammenlignet med det modellen gir.\n";
    for m in &sjekk.merknader {
        ut += &format!("- Merk: {m}\n");
    }
    let (laasfunn, _) = laas::kontroller(rot, false);
    funn.extend(laasfunn.iter().map(|f| format!("Låst år er endret: {f}")));
    if funn.is_empty() {
        ut += "\n**Ingen avvik.**\n";
    } else {
        ut += &format!("\n**{} funn som må avklares:**\n\n", funn.len());
        for f in &funn {
            ut += &format!("- {f}\n");
        }
    }

    ut += "\n## Det Bodil ikke kan kontrollere\n\n\
- At bankeksporten er fullstendig. Saldoen 31.12 er oppgitt av eieren og sammenlignet med bankeksporten, men selve kontoutskriften er ikke lest.\n\
- At åpningsbalansen er lik fjorårets godkjente årsregnskap, når den kommer fra selskap.yaml.\n\
- At det finnes bilag: vedtak for utbytte datert før utbetalingen, låneavtale for lån fra aksjonær, fakturaer for ubetalte regninger, avtale for kjøp og salg av aksjer.\n\
- At eierandelene og kostprisene i selskap.yaml er riktige. De styrer balanselinjen og skatten på utbytte.\n\
- Formuesverdien av aksjene i skattemeldingen, som eieren oppgir selv.\n\
- Om noe selskapet har gjort i året aldri gikk over bankkontoen.\n";

    ut += "\n## Logg\n\n```\n";
    ut += &logg::vis(rot, Some(aar), 30);
    ut += "```\n";
    Ok(Gjennomgang { tekst: ut, funn })
}
