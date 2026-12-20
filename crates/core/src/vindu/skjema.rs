//! Selskapet i et skjema: feltene, hvordan de leses, summen av åpningsbalansen, søket i
//! Brønnøysundregistrene og lagringen. Kjernen (`crate::skjema`) sjekker feltene og skriver
//! `selskap.yaml` fra malen.

use std::path::Path;

use crate::brreg;
use crate::regnskap::kr;
use crate::skjema::{self, Eierpost, Skjema};
use crate::{mapper, tr};

/// Et felt i skjemaet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Felt {
    /// Navnet i `Skjema`, og i feilene fra [`les`].
    pub id: &'static str,
    pub ledetekst: String,
    /// `tekst`, `tall`, `epost` eller `hemmelig` (fødselsnummeret: vises ikke mens det skrives).
    pub slag: &'static str,
}

/// En gruppe felt med overskrift og forklaring.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gruppe {
    pub id: &'static str,
    pub tittel: String,
    pub beskrivelse: String,
    pub felt: Vec<Felt>,
}

fn felt(id: &'static str, ledetekst: String, slag: &'static str) -> Felt {
    Felt { id, ledetekst, slag }
}

/// Gruppene i skjemaet, i rekkefølge: selskapet, eieren og åpningsbalansen.
pub fn grupper() -> Vec<Gruppe> {
    vec![
        Gruppe {
            id: "selskap",
            tittel: tr!("Selskapet"),
            beskrivelse: tr!("Slik det står i Brønnøysundregistrene (brreg.no)."),
            felt: vec![
                felt("navn", tr!("Navn, for eksempel Fjellbekk Invest AS"), "tekst"),
                felt("org_nummer", tr!("Organisasjonsnummer (9 siffer)"), "tall"),
                felt("stiftelsesdato", tr!("Stiftelsesdato (DD.MM.ÅÅÅÅ)"), "tekst"),
                felt("aksjekapital", tr!("Aksjekapital i kroner"), "tall"),
                felt("adresse", tr!("Forretningsadresse"), "tekst"),
                felt("leder", tr!("Daglig leder og styreleder"), "tekst"),
                felt("epost", tr!("E-post"), "epost"),
            ],
        },
        Gruppe {
            id: "eier",
            tittel: tr!("Eieren"),
            beskrivelse: tr!("Den som eier aksjene i selskapet. Fødselsnummeret lagres bare på denne maskinen, og brukes i aksjonærregisteroppgaven. Aksjene føres som ordinære aksjer."),
            felt: vec![felt("eier", tr!("Navn"), "tekst"), felt("fodselsnummer", tr!("Fødselsnummer (11 siffer)"), "hemmelig"), felt("antall_aksjer", tr!("Antall aksjer"), "tall")],
        },
        Gruppe {
            id: "balanse",
            tittel: tr!("Åpningsbalansen"),
            beskrivelse: tr!("Tallene fra balansen i siste innsendte årsregnskap, altså per 31.12 året før det første året du fører i Ekorn. Ble selskapet stiftet i det første året, står bare aksjekapitalen her, som bankinnskudd. Tomt er 0."),
            felt: vec![
                felt("bankinnskudd", tr!("Bankinnskudd"), "tall"),
                felt("annen_egenkapital", tr!("Annen egenkapital (minus ved underskudd)"), "tall"),
                felt("laan_fra_aksjonaer", tr!("Lån fra deg til selskapet"), "tall"),
                felt("avsatt_utbytte", tr!("Avsatt utbytte, ikke utbetalt"), "tall"),
                felt("betalbar_skatt", tr!("Betalbar skatt for året før"), "tall"),
                felt("leverandoergjeld", tr!("Ubetalte regninger fra året før"), "tall"),
            ],
        },
    ]
}

/// Feltene for én eierpost. Feilene har id-ene med `eierpost.` foran.
pub fn postfelt() -> Vec<Felt> {
    vec![
        felt("selskap", tr!("Selskapet aksjene er i"), "tekst"),
        felt("org_nummer", tr!("Organisasjonsnummeret til selskapet"), "tall"),
        felt("eierandel_prosent", tr!("Eierandel i prosent"), "tekst"),
        felt("kostpris", tr!("Kostpris i kroner"), "tall"),
        felt("kjopt_aar", tr!("Kjøpsår (tomt hvis kjøpt før det første året i Ekorn)"), "tall"),
    ]
}

/// Resten av teksten i skjemaet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tekster {
    pub tittel: String,
    pub finn_tittel: String,
    pub finn_beskrivelse: String,
    pub sokefelt: String,
    pub sok: String,
    pub velg: String,
    pub poster_tittel: String,
    pub poster_beskrivelse: String,
    pub ny_post: String,
    pub lagre: String,
    pub avbryt: String,
    pub bare_malen: String,
}

pub fn tekster() -> Tekster {
    Tekster {
        tittel: tr!("Fyll inn selskapet"),
        finn_tittel: tr!("Finn selskapet"),
        finn_beskrivelse: tr!("Søk i Brønnøysundregistrene, så fylles navn, nummer, adresse, stiftelsesdato, aksjekapital og leder inn for deg. Søket sender bare det du skriver i søkefeltet. Ingenting annet forlater maskinen."),
        sokefelt: tr!("Navn eller organisasjonsnummer"),
        sok: tr!("Søk"),
        velg: tr!("Velg"),
        poster_tittel: tr!("Aksjer selskapet eier"),
        poster_beskrivelse: tr!("Aksjer i andre selskaper, til det de kostet. Kjøpt før det første året du fører i Ekorn? La kjøpsåret stå tomt: da hører aksjene med i åpningsbalansen over. Kjøpt senere? Skriv kjøpsåret, så kommer kjøpet fra fila fra banken."),
        ny_post: tr!("Legg til aksjer …"),
        lagre: tr!("Lagre selskapet"),
        avbryt: tr!("Avbryt"),
        bare_malen: tr!("Heller fylle inn fila selv? Lag bare malen"),
    }
}

/// Overskriften over eierpost nummer `nr` (fra 1).
pub fn post_tittel(nr: usize) -> String {
    tr!("Aksjer {nr}", nr)
}

/// Når selskap.yaml allerede har selskapets egne opplysninger: da åpnes ikke skjemaet.
pub fn allerede_fylt() -> String {
    tr!("selskap.yaml har allerede selskapets egne opplysninger. Rett dem i fila.")
}

/// Et tall i kroner, med mellomrom og «kr» tillatt. Tomt er 0.
pub fn kroner(tekst: &str) -> Option<i64> {
    let t: String = tekst.chars().filter(|c| !c.is_whitespace() && *c != '\u{a0}').collect();
    let t = t.trim_end_matches("kr").trim_end_matches(",-");
    if t.is_empty() {
        return Some(0);
    }
    t.replace('−', "-").parse().ok()
}

/// Skjemaet slik feltene står (id → tekst; det som mangler er tomt), og feltene der teksten
/// ikke er et tall. Kjernens egne krav sjekkes av [`feil`].
pub fn les(verdi: &dyn Fn(&str) -> String, poster: &[&dyn Fn(&str) -> String]) -> (Skjema, Vec<(&'static str, String)>) {
    let mut feil = Vec::new();
    let mut tall = |tekst: String, id: &'static str| {
        kroner(&tekst).unwrap_or_else(|| {
            feil.push((id, tr!("«{tekst}» er ikke et tall. Skriv beløpet i hele kroner, for eksempel 30 000.", tekst)));
            0
        })
    };
    let mut s = Skjema {
        navn: verdi("navn"),
        org_nummer: verdi("org_nummer").replace(' ', ""),
        leder: verdi("leder"),
        adresse: verdi("adresse"),
        epost: verdi("epost").trim().into(),
        stiftelsesdato: verdi("stiftelsesdato"),
        aksjekapital: tall(verdi("aksjekapital"), "aksjekapital"),
        eier: verdi("eier"),
        fodselsnummer: verdi("fodselsnummer").replace(' ', ""),
        antall_aksjer: tall(verdi("antall_aksjer"), "antall_aksjer"),
        bankinnskudd: tall(verdi("bankinnskudd"), "bankinnskudd"),
        annen_egenkapital: tall(verdi("annen_egenkapital"), "annen_egenkapital"),
        laan_fra_aksjonaer: tall(verdi("laan_fra_aksjonaer"), "laan_fra_aksjonaer"),
        avsatt_utbytte: tall(verdi("avsatt_utbytte"), "avsatt_utbytte"),
        betalbar_skatt: tall(verdi("betalbar_skatt"), "betalbar_skatt"),
        leverandoergjeld: tall(verdi("leverandoergjeld"), "leverandoergjeld"),
        eierposter: Vec::new(),
    };
    let mut postfeil = Vec::new();
    for p in poster {
        let aar = p("kjopt_aar").trim().to_string();
        let kjopt_aar = if aar.is_empty() { None } else { aar.parse().ok() };
        if !aar.is_empty() && kjopt_aar.is_none() {
            postfeil.push(("eierpost.kjopt_aar", tr!("Kjøpsåret skal være et årstall, for eksempel 2025, eller tomt.")));
        }
        let kostpris = tall(p("kostpris"), "eierpost.kostpris");
        s.eierposter.push(Eierpost { selskap: p("selskap"), org_nummer: p("org_nummer").replace(' ', ""), eierandel_prosent: p("eierandel_prosent"), kostpris, kjopt_aar });
    }
    feil.extend(postfeil);
    (s, feil)
}

/// Alle feilene: tallene som ikke er tall, og kjernens krav. Tom når skjemaet kan lagres.
pub fn feil(verdi: &dyn Fn(&str) -> String, poster: &[&dyn Fn(&str) -> String]) -> (Skjema, Vec<(&'static str, String)>) {
    let (s, mut feil) = les(verdi, poster);
    feil.extend(skjema::feil(&s));
    (s, feil)
}

/// Feltene som skal merkes for en feil med denne id-en. `aapningsbalanse` gjelder
/// bankinnskuddet.
pub fn merkes(id: &str) -> &str {
    if id == "aapningsbalanse" { "bankinnskudd" } else { id }
}

/// Meldingen over skjemaet når noe er feil: hver feil én gang.
pub fn feilmelding(feil: &[(&'static str, String)]) -> Option<String> {
    let mut sett: Vec<&String> = Vec::new();
    for (_, m) in feil {
        if !sett.contains(&m) {
            sett.push(m);
        }
    }
    (!sett.is_empty()).then(|| format!("{}\n{}", tr!("Ingenting er lagret ennå. Rett feltene som er merket:"), sett.iter().map(|m| format!("•  {m}")).collect::<Vec<_>>().join("\n")))
}

/// Summen av åpningsbalansen, mens det skrives: (teksten, om den går opp).
pub fn balanse(s: &Skjema) -> (String, bool) {
    let eiendeler = s.bankinnskudd + s.eierposter.iter().filter(|p| p.kjopt_aar.is_none()).map(|p| p.kostpris).sum::<i64>();
    let ek_gjeld = s.aksjekapital + s.annen_egenkapital + s.laan_fra_aksjonaer + s.avsatt_utbytte + s.betalbar_skatt + s.leverandoergjeld;
    let (e, g) = (kr(eiendeler * 100), kr(ek_gjeld * 100));
    if eiendeler == ek_gjeld {
        (tr!("Eiendeler {e} = egenkapital og gjeld {g}. Balansen går opp.", e, g), true)
    } else {
        (tr!("Eiendeler {e}, egenkapital og gjeld {g}. Balansen går ikke opp ennå.", e, g), false)
    }
}

/// Lagrer selskapet: skriver selskap.yaml fra malen og husker mappa.
pub fn lagre(rot: &Path, s: &Skjema) -> Result<String, String> {
    let r = skjema::skriv(rot, s).map(|k| k.linjer.join("\n"));
    if r.is_ok() {
        mapper::husk(rot);
    }
    r
}

/// Et treff i søket, slik det vises.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Treff {
    pub org_nummer: String,
    pub navn: String,
    pub under: String,
}

/// Linja mens det søkes.
pub fn soeker() -> String {
    tr!("Søker i Brønnøysundregistrene …")
}

/// Linja mens ett selskap hentes.
pub fn henter(navn: &str) -> String {
    tr!("Henter {navn} …", navn)
}

/// Når søket stoppet uten svar.
pub fn stoppet() -> String {
    tr!("Søket stoppet uventet. Prøv igjen.")
}

/// Søker i Enhetsregisteret. Sjekkes før noe sendes: et fødselsnummer går aldri ut.
/// Dette går ut av maskinen, men bare teksten i søkefeltet.
pub fn sok(tekst: &str) -> Result<(String, Vec<Treff>), String> {
    brreg::tolk_sporsmaal(tekst)?;
    let (treff, i_alt) = brreg::sok(tekst)?;
    Ok(treffstatus(treff, i_alt))
}

/// Sjekker søket uten å sende noe: `Err` når teksten ikke kan søkes på (som et fødselsnummer).
pub fn kan_soekes(tekst: &str) -> Result<(), String> {
    brreg::tolk_sporsmaal(tekst).map(|_| ())
}

/// Linja over treffene, og treffene.
pub fn treffstatus(treff: Vec<brreg::Treff>, i_alt: u64) -> (String, Vec<Treff>) {
    // Tusener med mellomrom: 51 246.
    let tall = |n: u64| kr(n as i64 * 100).trim_end_matches(" kr").trim_end_matches(",00").to_string();
    let status = match (treff.len() as u64, i_alt) {
        (0, _) => tr!("Ingen treff. Prøv færre ord, eller organisasjonsnummeret."),
        (1, 1) => tr!("Ett treff. Velg det, så fylles feltene under inn."),
        (n, alle) if n == alle => tr!("{n} treff. Velg selskapet ditt, så fylles feltene under inn.", n),
        (n, alle) => tr!("Viser {n} av {alle} treff. Finner du ikke selskapet, skriv mer av navnet eller organisasjonsnummeret.", n, alle = tall(alle)),
    };
    let treff = treff
        .into_iter()
        .map(|t| Treff {
            under: match &t.merknad {
                Some(m) => format!("{} · {m}", brreg::linje(&t)),
                None => brreg::linje(&t),
            },
            org_nummer: t.org_nummer,
            navn: t.navn,
        })
        .collect();
    (status, treff)
}

/// Fyller skjemaet med det Enhetsregisteret vet: feltene som endres (id, ny verdi), og
/// linja under søket med om noe må ses over.
pub fn fyll(s: &mut Skjema, e: &brreg::Enhet) -> (Vec<(&'static str, String)>, String, bool) {
    let merknader = brreg::fyll(s, e);
    let mut endret = vec![("navn", s.navn.clone()), ("org_nummer", s.org_nummer.clone())];
    if !e.adresse.is_empty() {
        endret.push(("adresse", s.adresse.clone()));
    }
    if e.stiftelsesdato.is_some() {
        endret.push(("stiftelsesdato", s.stiftelsesdato.clone()));
    }
    if e.aksjekapital.is_some() {
        endret.push(("aksjekapital", s.aksjekapital.to_string()));
    }
    if e.antall_aksjer.is_some() {
        endret.push(("antall_aksjer", s.antall_aksjer.to_string()));
    }
    if e.leder.is_some() {
        endret.push(("leder", s.leder.clone()));
    }
    let fylt = tr!("Fylt inn fra Brønnøysundregistrene. Se over feltene, og fyll inn resten selv: e-post, eieren og åpningsbalansen.");
    if merknader.is_empty() {
        (endret, fylt, false)
    } else {
        (endret, format!("{}\n{fylt}", merknader.join(" ")), true)
    }
}

#[cfg(test)]
mod tester {
    use super::*;

    #[test]
    fn kroner_tar_mellomrom_og_kr() {
        assert_eq!(kroner("30 000"), Some(30_000));
        assert_eq!(kroner("30\u{a0}000 kr"), Some(30_000));
        assert_eq!(kroner("−500"), Some(-500));
        assert_eq!(kroner(""), Some(0));
        assert_eq!(kroner("tretti"), None);
    }

    #[test]
    fn et_felt_som_ikke_er_et_tall_sies_ved_feltet() {
        let verdi = |id: &str| if id == "aksjekapital" { "tretti".into() } else { String::new() };
        let post = |id: &str| if id == "kjopt_aar" { "i fjor".into() } else { String::new() };
        let (_, feil) = les(&verdi, &[&post]);
        let ider: Vec<&str> = feil.iter().map(|(id, _)| *id).collect();
        assert_eq!(ider, ["aksjekapital", "eierpost.kjopt_aar"]);
        assert!(feilmelding(&feil).unwrap().starts_with("Ingenting er lagret ennå") || crate::sprak::naa() == crate::sprak::Sprak::En);
    }

    #[test]
    fn balansen_gaar_opp_naar_sidene_er_like() {
        let verdi = |id: &str| match id {
            "aksjekapital" | "bankinnskudd" => "30 000".into(),
            _ => String::new(),
        };
        let (s, _) = les(&verdi, &[]);
        assert!(balanse(&s).1);
    }
}
