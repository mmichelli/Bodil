//! Skattemeldingen for AS, med næringsspesifikasjonen, til Skatteetaten. Portet fra Wenche
//! (`wenche.skd_skattemelding_client`, `wenche.altinn_client`, `wenche.innsending`, MIT):
//!
//! 1. Hent den forhåndsutfylte skattemeldingen, for partsnummeret og dokument-id-en.
//! 2. Bygg konvolutten fra `config.yaml` (`innsending::skattemelding::bygg`).
//! 3. Valider den hos Skatteetaten. Validering er ikke en innsending, og lagrer ingenting.
//! 4. Opprett en instans i Altinn-appen `skd/formueinntekt-skattemelding-v2`, sett
//!    inntektsåret, last opp konvolutten og før instansen ett steg fram.
//!
//! Det siste steget, «Send inn», gjør eieren selv i Altinn med BankID: Skatteetaten krever
//! personlig innlogging for å bekrefte (SSV-5129). Før det er skattemeldingen ikke levert.

use base64::Engine;

use super::maskinporten::{self, Klientdata};
use super::{bearer, vanlig_forklaring, Feil, Foresporsel, Klient, Svar};
use crate::tr;

/// Altinn-appen skattemeldingen lastes opp i, som (org, app). Lik i begge miljøer.
pub const APP_SKATTEMELDING: (&str, &str) = ("skd", "formueinntekt-skattemelding-v2");
/// Dataelementet Altinn lager med instansen, der inntektsåret settes.
const DATAELEMENT_APP: &str = "Skattemeldingsapp_v2";
/// Datatypen konvolutten lastes opp som.
const DATATYPE_KONVOLUTT: &str = "skattemeldingOgNaeringsspesifikasjon";

/// Det Ekorn trenger fra den forhåndsutfylte skattemeldingen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Forhaandsutfylt {
    /// Skatteetatens nummer for selskapet.
    pub partsnummer: u64,
    /// Id-en til gjeldende skattemelding. Konvolutten viser til den.
    pub dokument_id: Option<String>,
    /// Gjeldende skattemelding er skjønnsfastsatt: en ny innsending blir en klage.
    pub skjoennsfastsatt: bool,
}

/// Ett avvik fra valideringen.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Avvik {
    pub avvikstype: String,
    pub sti: Option<String>,
    pub oevrig_informasjon: Option<String>,
    pub mottatt_verdi: Option<String>,
    pub beregnet_verdi: Option<String>,
}

/// En veiledning eller merknad fra valideringen. Stopper ikke innsendingen.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Veiledning {
    pub veiledningstype: String,
    pub hjelpetekst: Option<String>,
}

/// Svaret fra Skatteetatens valideringstjeneste, slik Wenche leser det.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Validering {
    /// `validertOK`, `validertMedFeil` eller en annen kode fra Skatteetaten.
    pub resultat: String,
    pub aarsak: Vec<String>,
    /// Blokkerende avvik.
    pub avvik_ved_validering: Vec<Avvik>,
    /// Avvik etter beregning. Stopper ikke innsendingen.
    pub avvik_etter_beregning: Vec<Avvik>,
    pub veiledning: Vec<Veiledning>,
}

/// Tekst fra Skatteetaten vises bare kort, og aldri med noe som ligner et fødselsnummer.
fn trygg_tekst(s: &str) -> String {
    let s: String = s.split_whitespace().collect::<Vec<_>>().join(" ");
    let tegn: Vec<char> = s.chars().collect();
    let mut ut = String::new();
    let mut i = 0;
    while i < tegn.len() {
        if tegn[i].is_ascii_digit() {
            let mut j = i;
            while j < tegn.len() && tegn[j].is_ascii_digit() {
                j += 1;
            }
            if j - i == 11 {
                ut.push_str("***********");
            } else {
                ut.extend(&tegn[i..j]);
            }
            i = j;
        } else {
            ut.push(tegn[i]);
            i += 1;
        }
    }
    if ut.chars().count() > 300 {
        ut = ut.chars().take(300).collect::<String>() + "…";
    }
    ut
}

/// Kjente koder forklart, portet fra Wenches `_KODE_FORKLARINGER`.
fn forklaring(kode: &str, aar: i32) -> Option<String> {
    Some(match kode {
        "UP_HAR_NÆRINGSSPESIFIKASJON_MANGLER_SKATTEMELDING" => tr!("Skattemeldingen har ingen skattepliktige poster, mens næringsspesifikasjonen har innhold. For et passivt holdingselskap mangler som regel formuesverdien av aksjene selskapet eier: lag tallgrunnlaget på nytt med den (ekorn config {aar} --formuesverdi <kr>).", aar),
        "UgyldigKodelisteverdi" | "verdiAvvikerFraKodeliste" => tr!("En av kodene i næringsspesifikasjonen finnes ikke i Skatteetatens kodeliste. Kommer koden fra naeringsspesifikasjon.poster i selskap.yaml, rett eller fjern den posten. Ellers er det en feil i Ekorn."),
        "innkommendeForespoerselManglerReferanseTilGjeldendeSkattemelding" => tr!("Innsendingen mangler referansen til den forhåndsutfylte skattemeldingen. Prøv igjen. Skjer det igjen, er det en feil i Ekorn."),
        "innkommendeForespoerselManglerSporTilUtfoerende" => tr!("Innsendingen ble forsøkt bekreftet av et program. Det siste steget gjør du selv: logg inn i Altinn med BankID og trykk «Send inn»."),
        _ => return None,
    })
}

impl Validering {
    pub fn godkjent(&self) -> bool {
        self.resultat == "validertOK"
    }

    /// Resultatet med ord: avvikene med kode, og forklaringen på kodene Ekorn kjenner.
    /// Aldri svarkroppen.
    pub fn linjer(&self, aar: i32) -> Vec<String> {
        let mut ut = vec![if self.godkjent() { tr!("Skatteetaten validerte skattemeldingen uten feil (validertOK).") } else { tr!("Skatteetaten avviste skattemeldingen ved validering ({resultat}).", resultat = trygg_tekst(&self.resultat)) }];
        for a in &self.aarsak {
            ut.push(tr!("Årsak: {kode}", kode = trygg_tekst(a)));
        }
        let detalj = |a: &Avvik| {
            let mut d = a.oevrig_informasjon.as_deref().or(a.sti.as_deref()).map(trygg_tekst).unwrap_or_default();
            if let (Some(m), Some(b)) = (&a.mottatt_verdi, &a.beregnet_verdi) {
                d = format!("{d} ({})", tr!("sendt {mottatt}, beregnet {beregnet}", mottatt = trygg_tekst(m), beregnet = trygg_tekst(b))).trim().to_string();
            }
            if d.is_empty() { format!("  - {}", trygg_tekst(&a.avvikstype)) } else { format!("  - {}: {d}", trygg_tekst(&a.avvikstype)) }
        };
        if !self.avvik_ved_validering.is_empty() {
            ut.push(tr!("Avvik som stopper innsendingen ({n}):", n = self.avvik_ved_validering.len()));
            ut.extend(self.avvik_ved_validering.iter().map(detalj));
        }
        if !self.avvik_etter_beregning.is_empty() {
            ut.push(tr!("Avvik etter Skatteetatens beregning ({n}). De stopper ikke innsendingen, men se over dem:", n = self.avvik_etter_beregning.len()));
            ut.extend(self.avvik_etter_beregning.iter().map(detalj));
        }
        if !self.veiledning.is_empty() {
            ut.push(tr!("Merknader fra Skatteetaten ({n}):", n = self.veiledning.len()));
            ut.extend(self.veiledning.iter().map(|v| match &v.hjelpetekst {
                Some(h) => format!("  - {}: {}", trygg_tekst(&v.veiledningstype), trygg_tekst(h)),
                None => format!("  - {}", trygg_tekst(&v.veiledningstype)),
            }));
        }
        let mut sett: Vec<String> = Vec::new();
        let koder = self.aarsak.iter().cloned().chain(self.avvik_ved_validering.iter().chain(&self.avvik_etter_beregning).map(|a| a.avvikstype.clone())).chain(self.veiledning.iter().map(|v| v.veiledningstype.clone()));
        for kode in koder {
            if let Some(f) = forklaring(&kode, aar).filter(|f| !sett.contains(f)) {
                ut.push(format!("  {}", tr!("Hva {kode} betyr: {forklaring}", kode, forklaring = f)));
                sett.push(f);
            }
        }
        ut
    }
}

fn les_xml(kropp: &[u8]) -> Option<roxmltree::Document<'_>> {
    let tekst = std::str::from_utf8(kropp).ok()?;
    roxmltree::Document::parse(tekst.trim_start_matches('\u{feff}')).ok()
}

fn barn<'a, 'i>(n: roxmltree::Node<'a, 'i>, navn: &str) -> Option<roxmltree::Node<'a, 'i>> {
    n.children().find(|c| c.is_element() && c.tag_name().name() == navn)
}

fn tekst_i(n: roxmltree::Node, navn: &str) -> Option<String> {
    barn(n, navn).and_then(|c| c.text()).map(str::trim).filter(|t| !t.is_empty()).map(str::to_string)
}

/// Leser valideringssvaret (XML). `None` når svaret ikke er et valideringssvar.
pub fn les_validering(kropp: &[u8]) -> Option<Validering> {
    let dok = les_xml(kropp)?;
    let rot = dok.root_element();
    let resultat = tekst_i(rot, "resultatAvValidering")?;
    let avvik = |beholder: &str| -> Vec<Avvik> {
        barn(rot, beholder)
            .map(|b| {
                b.children()
                    .filter(|c| c.is_element() && c.tag_name().name() == "avvik")
                    .map(|a| Avvik { avvikstype: tekst_i(a, "avvikstype").unwrap_or_default(), sti: tekst_i(a, "sti"), oevrig_informasjon: tekst_i(a, "oevrigInformasjon"), mottatt_verdi: tekst_i(a, "mottattVerdi"), beregnet_verdi: tekst_i(a, "beregnetVerdi") })
                    .collect()
            })
            .unwrap_or_default()
    };
    let veiledning = barn(rot, "veiledningEtterKontroll")
        .map(|b| b.children().filter(|c| c.is_element() && c.tag_name().name() == "veiledning").map(|v| Veiledning { veiledningstype: tekst_i(v, "veiledningstype").unwrap_or_default(), hjelpetekst: tekst_i(v, "hjelpetekst") }).collect())
        .unwrap_or_default();
    let aarsak = rot.children().filter(|c| c.is_element() && c.tag_name().name() == "aarsakTilValidertMedFeil").filter_map(|c| c.text()).map(|t| t.trim().to_string()).filter(|t| !t.is_empty()).collect();
    Some(Validering { resultat, aarsak, avvik_ved_validering: avvik("avvikVedValidering"), avvik_etter_beregning: avvik("avvikEtterBeregning"), veiledning })
}

/// Leser svaret fra «hent forhåndsutfylt». Svaret er en innpakning med skattemeldingen
/// base64-kodet i `<content>` og id-en i `<id>`. Kjenner Ekorn ikke igjen innpakningen,
/// leses svaret som selve skattemeldingen, uten dokument-id, slik Wenche gjør.
pub fn les_forhaandsutfylt(kropp: &[u8]) -> Option<Forhaandsutfylt> {
    let mut dokument_id = None;
    let mut innhold: Option<Vec<u8>> = None;
    if let Some(dok) = les_xml(kropp) {
        if let Some(sm) = dok.descendants().find(|n| n.is_element() && n.tag_name().name() == "skattemeldingdokument") {
            if let Some(c) = tekst_i(sm, "content") {
                let ren: String = c.chars().filter(|t| !t.is_whitespace()).collect();
                if let Ok(b) = base64::engine::general_purpose::STANDARD.decode(ren) {
                    dokument_id = tekst_i(sm, "id").filter(|i| i.len() <= 200 && i.chars().all(|c| c.is_ascii_alphanumeric() || "-_.:".contains(c)));
                    innhold = Some(b);
                }
            }
        }
    }
    let innhold = innhold.unwrap_or_else(|| kropp.to_vec());
    let dok = les_xml(&innhold)?;
    let finn = |navn: &str| dok.descendants().find(|n| n.is_element() && n.tag_name().name() == navn).and_then(|n| n.text()).map(|t| t.trim().to_string());
    let partsnummer = finn("partsnummer")?.parse::<u64>().ok().filter(|p| *p > 0)?;
    let skjoennsfastsatt = finn("gjelderSkjoennsfastsetting").as_deref() == Some("true");
    Some(Forhaandsutfylt { partsnummer, dokument_id, skjoennsfastsatt })
}

fn skd_kall(klient: &mut Klient, token: &str, steg: &str, metode: &str, url: String, kropp: &[u8], ellers: &str) -> Result<Svar, Feil> {
    // Valideringstjenesten svarer bare med XML: Accept: application/json gir HTTP 406.
    let mut hoder = vec![bearer(token), ("Accept".into(), "application/xml".into())];
    if !kropp.is_empty() {
        hoder.push(("Content-Type".into(), "application/xml".into()));
    }
    let f = Foresporsel { metode: metode.into(), url, hoder, kropp: kropp.to_vec() };
    klient.kall("Skatteetaten", steg, f, &|status, _| vanlig_forklaring(status, ellers))
}

fn ugyldig(klient: &Klient, tjeneste: &'static str, steg: &str, status: u16, kode: &str, forklaring: String) -> Feil {
    Feil { tjeneste, miljo: klient.miljo, steg: steg.to_string(), status: Some(status), kode: Some(kode.into()), korrelasjon: None, forklaring }
}

/// `GET /api/skattemelding/v2/{år}/{orgnr}`. Leser bare: ingenting sendes inn.
pub fn hent_forhaandsutfylt(klient: &mut Klient, token: &str, aar: i32, org_nummer: &str) -> Result<Forhaandsutfylt, Feil> {
    let steg = tr!("henting av den forhåndsutfylte skattemeldingen");
    let url = format!("{}/api/skattemelding/v2/{aar}/{org_nummer}", klient.miljo.skd_api());
    let svar = skd_kall(klient, token, &steg, "GET", url, b"", &tr!("Ingenting er sendt inn."))?;
    les_forhaandsutfylt(&svar.kropp).ok_or_else(|| ugyldig(klient, "Skatteetaten", &steg, svar.status, "mangler-partsnummer", tr!("Skatteetaten ga ingen forhåndsutfylt skattemelding med partsnummer for {org} (inntektsår {aar}). Ingenting er sendt inn. Skattemeldingen for året er kanskje ikke klargjort hos Skatteetaten ennå. Prøv igjen senere.", org = org_nummer, aar)))
}

/// `POST /api/skattemelding/v2/valider/{år}/{orgnr}`. Validering lagrer ingenting hos
/// Skatteetaten, og er ikke en innsending.
pub fn valider(klient: &mut Klient, token: &str, aar: i32, org_nummer: &str, konvolutt: &str) -> Result<Validering, Feil> {
    let steg = tr!("validering av skattemeldingen");
    let url = format!("{}/api/skattemelding/v2/valider/{aar}/{org_nummer}", klient.miljo.skd_api());
    let svar = skd_kall(klient, token, &steg, "POST", url, konvolutt.as_bytes(), &tr!("Valideringen lagrer ingenting, og ingenting er sendt inn."))?;
    les_validering(&svar.kropp).ok_or_else(|| ugyldig(klient, "Skatteetaten", &steg, svar.status, "ukjent-svar", tr!("Svaret fra valideringen kunne ikke leses. Ingenting er sendt inn.")))
}

#[allow(clippy::too_many_arguments)]
fn altinn_kall(klient: &mut Klient, token: &str, steg: &str, metode: &str, url: String, hoder: &[(&str, &str)], kropp: &[u8], ellers: &str) -> Result<Svar, Feil> {
    let mut alle = vec![bearer(token), ("Accept".into(), "application/json".into())];
    alle.extend(hoder.iter().map(|(n, v)| (n.to_string(), v.to_string())));
    let f = Foresporsel { metode: metode.into(), url, hoder: alle, kropp: kropp.to_vec() };
    klient.kall("Altinn", steg, f, &|status, _| vanlig_forklaring(status, ellers))
}

/// Oppretter instansen i Altinn, setter inntektsåret, laster opp konvolutten og fører
/// instansen fram til bekreftelsen. Returnerer adressen til Altinn-innboksen, der eieren
/// trykker «Send inn».
pub fn last_opp(klient: &mut Klient, altinn_token: &str, aar: i32, org_nummer: &str, konvolutt: &str) -> Result<String, Feil> {
    let base = format!("{}/instances", klient.miljo.altinn_app(APP_SKATTEMELDING.0, APP_SKATTEMELDING.1));
    let opprett = tr!("oppretting av innsendingen");
    let eier = serde_json::json!({ "instanceOwner": { "organisationNumber": org_nummer } }).to_string();
    let svar = altinn_kall(klient, altinn_token, &opprett, "POST", base.clone(), &[("Content-Type", "application/json")], eier.as_bytes(), &tr!("Ingenting er lastet opp, og skattemeldingen er ikke levert."))?;
    let instans = svar.json();
    let trygg = |s: &str| !s.is_empty() && s.len() <= 200 && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '/');
    let id = instans["id"].as_str().filter(|i| trygg(i)).map(str::to_string).ok_or_else(|| ugyldig(klient, "Altinn", &opprett, svar.status, "mangler-id", tr!("Svaret manglet id-en til innsendingen. Ingenting er lastet opp, og skattemeldingen er ikke levert.")))?;
    let uferdig = tr!("Det ligger en uferdig innsending uten skattemeldingen i Altinn. Skattemeldingen er ikke levert. Send på nytt, eller slett den uferdige i Altinn.");
    let element = instans["data"].as_array().and_then(|d| d.iter().find(|e| e["dataType"] == DATAELEMENT_APP)).and_then(|e| e["id"].as_str()).filter(|i| trygg(i)).map(str::to_string);
    let element = element.ok_or_else(|| ugyldig(klient, "Altinn", &opprett, svar.status, "mangler-dataelement", tr!("Innsendingen i Altinn mangler dataelementet «{slag}». {uferdig}", slag = DATAELEMENT_APP, uferdig)))?;
    let inntektsaar = serde_json::json!({ "inntektsaar": aar }).to_string();
    altinn_kall(klient, altinn_token, &tr!("innstilling av inntektsåret"), "PUT", format!("{base}/{id}/data/{element}"), &[("Content-Type", "application/json")], inntektsaar.as_bytes(), &uferdig)?;
    // Skatteetatens app vil ha POST med text/xml, og filnavnet uten anførselstegn.
    altinn_kall(klient, altinn_token, &tr!("opplasting av skattemeldingen"), "POST", format!("{base}/{id}/data?dataType={DATATYPE_KONVOLUTT}"), &[("Content-Type", "text/xml"), ("Content-Disposition", "attachment; filename=skattemelding.xml")], konvolutt.as_bytes(), &uferdig)?;
    altinn_kall(klient, altinn_token, &tr!("klargjøring for bekreftelse"), "PUT", format!("{base}/{id}/process/next"), &[], b"", &tr!("Skattemeldingen er lastet opp i Altinn, men ikke klargjort for bekreftelse, og er ikke levert. Send på nytt, eller fullfør i Altinn."))?;
    Ok(klient.miljo.altinn_innboks().to_string())
}

/// Hvorfor skattemeldingen ikke ble lastet opp.
#[derive(Debug, Clone)]
pub enum Stopp {
    /// Et kall feilet. Meldingen sier hva som er og ikke er sendt.
    Kall(Feil),
    /// Skatteetaten avviste skattemeldingen ved validering. Ingenting er sendt inn.
    Avvist(Validering),
    /// Konvolutten kunne ikke bygges fra `config.yaml`. Ingenting er sendt inn.
    Bygg(Vec<String>),
    /// Gjeldende skattemelding er skjønnsfastsatt. Ingenting er sendt inn.
    Skjoennsfastsatt,
}

impl From<Feil> for Stopp {
    fn from(f: Feil) -> Self {
        Stopp::Kall(f)
    }
}

impl Stopp {
    /// Det eieren ser: hva som skjedde, og at ingenting (eller hva) er levert.
    pub fn meldinger(&self, aar: i32) -> Vec<String> {
        match self {
            Stopp::Kall(f) => vec![f.melding()],
            Stopp::Avvist(v) => {
                let mut l = v.linjer(aar);
                l.push(tr!("Ingenting er sendt inn. Rett avvikene, lag tallgrunnlaget på nytt (ekorn config {aar}) og send igjen.", aar));
                vec![l.join("\n")]
            }
            Stopp::Bygg(feil) => vec![tr!("Skattemeldingen kunne ikke bygges, så ingenting er sendt inn:\n  - {feil}", feil = feil.join("\n  - "))],
            Stopp::Skjoennsfastsatt => vec![tr!("Skatteetaten har skjønnsfastsatt skattemeldingen for {aar}, som regel fordi den ikke ble levert innen fristen. En innsending nå blir en klage på skjønnsfastsettingen, og den sender ikke Ekorn. Ingenting er sendt inn. Lever klagen med Wenche eller i Altinn.", aar)],
        }
    }
}

/// Det som ble lastet opp.
#[derive(Debug, Clone)]
pub struct Opplastet {
    /// Altinn-innboksen, der eieren trykker «Send inn».
    pub innboks: String,
    pub validering: Validering,
    pub dokument_id: Option<String>,
    /// Konvolutten slik den ble sendt.
    pub konvolutt: String,
}

/// Hele flyten, fra innlogging til opplastet. `yaml` er årets `config.yaml`.
pub fn send_skattemelding(klient: &mut Klient, klientdata: &Klientdata, aar: i32, org_nummer: &str, yaml: &str) -> Result<Opplastet, Stopp> {
    // Ett token med begge tilgangene: direkte mot Skatteetaten, og vekslet mot Altinn.
    // Wenche ber om et systembruker-token for selskapet.
    let token = maskinporten::hent_token(klient, klientdata, maskinporten::SCOPE_SKATTEMELDING, Some(org_nummer))?;
    let f = hent_forhaandsutfylt(klient, &token, aar, org_nummer)?;
    if f.skjoennsfastsatt {
        return Err(Stopp::Skjoennsfastsatt);
    }
    let bygg = crate::innsending::skattemelding::bygg(yaml, f.partsnummer, f.dokument_id.as_deref(), false).map_err(Stopp::Bygg)?;
    let validering = valider(klient, &token, aar, org_nummer, &bygg.konvolutt)?;
    if !validering.godkjent() {
        return Err(Stopp::Avvist(validering));
    }
    let altinn_token = maskinporten::veksle_til_altinn(klient, &token)?;
    let innboks = last_opp(klient, &altinn_token, aar, org_nummer, &bygg.konvolutt)?;
    Ok(Opplastet { innboks, validering, dokument_id: f.dokument_id, konvolutt: bygg.konvolutt })
}
