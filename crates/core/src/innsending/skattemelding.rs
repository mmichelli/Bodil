//! Skattemeldingen for AS (RF-1028, v5) og konvolutten den sendes i sammen med
//! næringsspesifikasjonen. Portet fra `wenche.skattemelding_xml`,
//! `wenche.skattemelding_konvolutt` og `wenche.skattemelding` (MIT). Skjemaene ligger i
//! `skjema/skattemelding/`.
//!
//! Dokumentene trenger partsnummeret fra den forhåndsutfylte skattemeldingen, som
//! Skatteetaten utleverer. Modulen bygger bare dokumentene. Ingenting sendes herfra.

use base64::Engine;

use super::aarsregnskap::{heltall, valider_periode};
use super::config::{self, Aarsregnskap, SkattemeldingKonfig};
use super::naering;
use super::skatt::{beregn_skatt, Skatteberegning};
use super::xml::El;

const NS: &str = "urn:no:skatteetaten:fastsetting:formueinntekt:skattemelding:upersonlig:ekstern:v5";
const NS_KONVOLUTT: &str = "no:skatteetaten:fastsetting:formueinntekt:skattemeldingognaeringsspesifikasjon:request:v2";

/// Navnet systemet oppgir til Skatteetaten.
const SYSTEMNAVN: &str = "Bodil";

/// Alt som hører til én skattemelding.
#[derive(Debug, Clone)]
pub struct Bygg {
    pub naeringsspesifikasjon: String,
    pub skattemelding: String,
    /// De to dokumentene pakket for innsending.
    pub konvolutt: String,
    pub beregning: Skatteberegning,
    /// (Samlet verdi før verdsettingsrabatt, samlet gjeld), når formuesverdien er oppgitt.
    pub formue: Option<(i64, i64)>,
    /// Netto verdi bak aksjene: verdi før rabatt minus gjeld, aldri under 0.
    pub verdi_bak_aksjene: Option<i64>,
}

/// Grunnlaget for formuen bak aksjene. Formuesverdien av aksjene selskapet eier (RF-1088S)
/// erstatter bokført verdi, og bank og fordringer regnes til pålydende. `None` når verken
/// formuesverdien eller en overstyring er oppgitt.
pub fn formue_inputs(r: &Aarsregnskap, konfig: &SkattemeldingKonfig) -> Option<(i64, i64)> {
    let b = &r.balanse;
    let gjeld = heltall(b.sum_langsiktig_gjeld() + b.sum_kortsiktig_gjeld());
    if let Some(overstyrt) = konfig.samlet_verdi_bak_aksjene {
        return Some((heltall(overstyrt).max(0) + gjeld, gjeld));
    }
    if konfig.formuesverdi_aksjer == 0.0 {
        return None;
    }
    Some((heltall(konfig.formuesverdi_aksjer + b.bankinnskudd + b.kortsiktige_fordringer + b.langsiktige_fordringer), gjeld))
}

/// `<tag><beloep><beloepSomHeltall>1</beloepSomHeltall></beloep></tag>`, uten erOverstyrt.
/// For avledede felt der Skatteetaten skjuler verdien når overstyring er satt.
fn heltall_med_beloep(parent: &mut El, tag: &str, verdi: i64) {
    parent.barn(tag).barn("beloep").tekst("beloepSomHeltall", verdi.to_string());
}

fn overstyrt_heltall(parent: &mut El, tag: &str, verdi: i64) {
    let el = parent.barn(tag);
    el.barn("beloep").tekst("beloepSomHeltall", verdi.to_string());
    el.barn("erOverstyrt").tekst("boolsk", "true");
}

fn skattemelding_xml(r: &Aarsregnskap, konfig: &SkattemeldingKonfig, beregning: &Skatteberegning, formue: Option<(i64, i64)>, partsnummer: u64, skjoenn: bool) -> String {
    // Årets underskudd er skattemessig, ikke regnskapsmessig: et holdingselskap med fritatt
    // utbytte kan ha regnskapsmessig overskudd og skattemessig underskudd samtidig.
    let aarets_underskudd = heltall(-beregning.skattepliktig_inntekt_brutto).max(0);
    let fremfoert = konfig.underskudd_til_fremfoering.trunc() as i64;

    let mut rot = El::rot("skattemelding", NS);
    rot.tekst("partsnummer", partsnummer.to_string());
    rot.tekst("inntektsaar", r.regnskapsaar.to_string());

    if fremfoert > 0 || aarets_underskudd > 0 {
        let iou = rot.barn("inntektOgUnderskudd");
        let utf = iou.barn("underskuddTilFremfoering");
        if fremfoert > 0 {
            utf.barn("fremfoertUnderskuddFraTidligereAar").tekst("beloepSomHeltall", fremfoert.to_string());
        }
        if aarets_underskudd > 0 {
            heltall_med_beloep(utf, "fremfoerbartUnderskuddIInntekt", aarets_underskudd + fremfoert);
            iou.barn("inntektsfradrag").barn("underskudd").tekst("beloepSomHeltall", aarets_underskudd.to_string());
            iou.barn("inntektFoerFradragForEventueltAvgittKonsernbidrag").tekst("beloepSomHeltall", (-aarets_underskudd).to_string());
            heltall_med_beloep(iou, "samletUnderskudd", aarets_underskudd);
        }
    }

    // Formuesgrunnlaget bak aksjene. Feltene er avledet hos Skatteetaten, og settes
    // overstyrt så seksjonen vises og verdien utledes riktig.
    if let Some((foer_rabatt, gjeld)) = formue {
        let fog = rot.barn("formueOgGjeld");
        overstyrt_heltall(fog, "samletVerdiFoerEventuellVerdsettingsrabatt", foer_rabatt);
        overstyrt_heltall(fog, "samletGjeld", gjeld);
    }

    let opl = rot.barn("opplysningOmSkattesubjekt");
    opl.tekst("erBoersnotert", if konfig.boersnotert { "true" } else { "false" });
    // Lån fra aksjonær er en ytelse mellom aksjonær og selskap.
    opl.tekst("harYtelseMellomAksjonaerEllerNaerstaaendeOgSelskapEllerSelskapetsDatterselskap", if r.balanse.laan_fra_aksjonaer > 0.0 { "true" } else { "false" });

    // En innsending mot en skjønnsfastsatt skattemelding er en klage, og må ha flagget.
    if skjoenn {
        rot.tekst("gjelderSkjoennsfastsetting", "true");
    }

    if let Some((foer_rabatt, gjeld)) = formue {
        heltall_med_beloep(rot.barn("verdsettingAvAksje"), "samletVerdiBakAksjeneISelskapet", (foer_rabatt - gjeld).max(0));
    }
    rot.skriv()
}

/// Pakker skattemeldingen og næringsspesifikasjonen i konvolutten Skatteetaten krever.
/// `dokument_id` er id-en til den forhåndsutfylte skattemeldingen innsendingen bygger på.
fn konvolutt(skattemelding: &str, naeringsspesifikasjon: &str, inntektsaar: i32, org_nummer: &str, dokument_id: Option<&str>, klage: bool) -> String {
    let b64 = |xml: &str| base64::engine::general_purpose::STANDARD.encode(xml.as_bytes());
    let mut rot = El::rot("skattemeldingOgNaeringsspesifikasjonRequest", NS_KONVOLUTT);
    let dokumenter = rot.barn("dokumenter");
    for (slag, xml) in [("skattemeldingUpersonlig", skattemelding), ("naeringsspesifikasjon", naeringsspesifikasjon)] {
        let d = dokumenter.barn("dokument");
        d.tekst("type", slag);
        d.tekst("encoding", "utf-8");
        d.tekst("content", b64(xml));
    }
    if let Some(id) = dokument_id.filter(|id| !id.is_empty()) {
        let referanse = rot.barn("dokumentreferanseTilGjeldendeDokument");
        referanse.tekst("dokumenttype", "skattemeldingUpersonlig");
        referanse.tekst("dokumentidentifikator", id);
    }
    rot.tekst("inntektsaar", inntektsaar.to_string());
    let info = rot.barn("innsendingsinformasjon");
    info.tekst("innsendingstype", "komplett");
    info.tekst("opprettetAv", SYSTEMNAVN);
    if !org_nummer.is_empty() {
        info.tekst("tin", org_nummer);
    }
    info.tekst("innsendingsformaal", if klage { "klage" } else { "egenfastsetting" });
    rot.skriv()
}

/// Bygger skattemeldingen, næringsspesifikasjonen og konvolutten fra `config.yaml`.
/// `skjoenn` settes når gjeldende skattemelding hos Skatteetaten er skjønnsfastsatt:
/// innsendingen blir da en klage. Feil returneres som lesbare meldinger, og da bygges
/// ingenting.
pub fn bygg(yaml: &str, partsnummer: u64, dokument_id: Option<&str>, skjoenn: bool) -> Result<Bygg, Vec<String>> {
    let rot = config::les_raa(yaml).map_err(|e| vec![e.melding])?;
    let feil = config::valider_selskap_for_skattemelding(&rot);
    if !feil.is_empty() {
        return Err(feil);
    }
    let (r, konfig) = config::les_skattemelding(&rot).map_err(|e| vec![e.melding])?;
    // Skattemeldingen leveres per kalenderår, fra samme periode som årsregnskapet.
    let feil = valider_periode(&r);
    if !feil.is_empty() {
        return Err(feil);
    }
    let beregning = beregn_skatt(&r.resultat, &konfig);
    let formue = formue_inputs(&r, &konfig);
    let naeringsspesifikasjon = naering::generer(&r, partsnummer, &konfig).map_err(|e| vec![e])?;
    let skattemelding = skattemelding_xml(&r, &konfig, &beregning, formue, partsnummer, skjoenn);
    let konvolutt = konvolutt(&skattemelding, &naeringsspesifikasjon, r.regnskapsaar, &r.selskap.org_nummer, dokument_id, skjoenn);
    Ok(Bygg { naeringsspesifikasjon, skattemelding, konvolutt, beregning, formue, verdi_bak_aksjene: formue.map(|(foer, gjeld)| (foer - gjeld).max(0)) })
}
