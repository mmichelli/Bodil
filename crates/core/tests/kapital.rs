//! Kapitalforhøyelse med nye aksjer, betalt i penger av aksjonærene (aksjeloven kapittel 10).
//! Forhøyelsen står i selskap.yaml med datoen den ble registrert i Foretaksregisteret, og
//! innbetalingene i banken føres som aksjekapital og overkurs. Tallene er syntetiske.

use ekorn_core::spor::{sjekk, Selskap};
use ekorn_core::veiviser::{self as v, Grunnlag, Svar, Svarliste};

/// To aksjonærer med 60 og 40 aksjer à 300 kr. I 2026 tegner de 60 og 40 nye aksjer for
/// 1 000 kr per aksje: 30 000 kr i aksjekapital og 70 000 kr i overkurs.
const SELSKAP: &str = r#"
selskap:
  navn: "Test Holding AS"
  org_nummer: "999999999"
  daglig_leder: "Kari Eier"
  styreleder: "Kari Eier"
  forretningsadresse: "Testgata 1, 0001 Oslo"
  kontakt_epost: "kari@example.no"
  stiftelsesaar: 2020
  stiftelsesdato: "2020-03-14"
  aksjekapital: 30000
aksjonaerer:
  - navn: "Kari Eier"
    fodselsnummer: "24847799354"
    antall_aksjer: 60
    aksjeklasse: "ordinære"
    innbetalt_kapital_per_aksje: 300
  - navn: "Ola Eier"
    fodselsnummer: "24847799354"
    antall_aksjer: 40
    aksjeklasse: "ordinære"
    innbetalt_kapital_per_aksje: 300
aapningsbalanse:
  bankinnskudd: 30000
"#;

const FORHOYELSE: &str = r#"kapitalendringer:
  - type: nye_aksjer
    vedtatt: 2026-04-02
    registrert: 2026-05-12
    aksjekapital: 30000
    overkurs: 70000
    nye_aksjer:
      - aksjonaer: "Kari Eier"
        antall: 60
      - aksjonaer: "Ola Eier"
        antall: 40
"#;

fn med_forhoyelse() -> String {
    format!("{SELSKAP}{FORHOYELSE}")
}

const BANK_2026: &str = "dato,beskrivelse,belop\n2026-03-31,Gebyr nettbank,-900\n2026-04-20,Aksjeinnskudd Kari Eier,60000\n2026-04-21,Aksjeinnskudd Ola Eier,40000\n";
const BANK_2027: &str = "dato,beskrivelse,belop\n2027-03-31,Gebyr nettbank,-900\n";

type Svarene<'a> = &'a [(&'a str, &'a str, &'a [(&'a str, &'a str)])];

const SVAR_2026: Svarene = &[("fremfoert", "ingen", &[]), ("fjor", "ingen", &[]), ("kontoer", "nei", &[]), ("utenfor_ekorn", "nei", &[]), ("saldo", "oppgi", &[("belop", "129100")]), ("ubetalte", "ingen", &[]), ("utbytte", "ingen", &[])];
const SVAR_2027: Svarene = &[("kontoer", "nei", &[]), ("utenfor_ekorn", "nei", &[]), ("saldo", "oppgi", &[("belop", "128200")]), ("ubetalte", "ingen", &[]), ("utbytte", "ingen", &[])];
/// Begge innbetalingene er aksjeinnskudd.
const INNSKUDD: Svarene = &[("Aksjeinnskudd Kari", "aksjeinnskudd", &[]), ("Aksjeinnskudd Ola", "aksjeinnskudd", &[])];

fn grunnlag(aar: i32, selskap: &str, bank: &str, fjor: Option<&str>) -> Grunnlag {
    Grunnlag { aar, selskap: Selskap::les(selskap).unwrap(), bank: v::les_bankeksport(bank, aar).unwrap(), fjor_md: fjor.map(str::to_string), svar: Svarliste::default(), megler: None }
}

/// Svarer på hvert spørsmål til veiviseren er ferdig, mangler et svar eller avviser et. Et
/// spørsmål om en banklinje kjennes igjen på en bit av teksten i banken.
fn kjor(g: &mut Grunnlag, svar: Svarene, linjer: Svarene) -> v::Veiviser {
    let mut forrige = String::new();
    loop {
        let vv = v::kjor(g).unwrap();
        let Some(s) = vv.neste.as_ref().filter(|s| s.feil.is_none()) else { return vv };
        let funnet = if s.id.starts_with("linje-") { linjer.iter().find(|(bit, _, _)| s.tekst.contains(bit)) } else { svar.iter().find(|(id, _, _)| s.id == *id) };
        let Some((_, valg, felt)) = funnet else { return vv };
        if forrige == s.id {
            return vv;
        }
        forrige.clone_from(&s.id);
        g.svar.legg_til(Svar::ny(s, valg, felt));
    }
}

fn ferdig(vv: &v::Veiviser) -> &str {
    assert!(vv.utenfor.is_none(), "{:?}", vv.utenfor);
    assert!(vv.neste.is_none(), "venter på {:?}", vv.neste.as_ref().map(|s| (&s.id, &s.tekst, &s.feil)));
    vv.regnskap_md.as_deref().expect("regnskapet er skrevet")
}

/// Regnskapet er også fixturet Python-utgaven av kontrollen kjører gjennom TLC.
fn fixtur(navn: &str, md: &str) {
    let fil = format!("{}/../../tests/fixtures/regnskap/{navn}", env!("CARGO_MANIFEST_DIR"));
    if std::env::var("EKORN_SKRIV_FIXTUR").is_ok() {
        std::fs::write(&fil, md).unwrap();
    }
    assert!(std::fs::read_to_string(&fil).is_ok_and(|f| f == md), "tests/fixtures/regnskap/{navn} er ikke lenger det veiviseren skriver. Skriv det på nytt med EKORN_SKRIV_FIXTUR=1.");
}

/// Regnskapet uten fjorårstallene i balansen, slik et år ført for hånd kan se ut det første året.
fn uten_fjortall(md: &str) -> String {
    let mut i_balansen = false;
    md.lines()
        .map(|l| {
            if l.starts_with("## ") {
                i_balansen = l.starts_with("## Balanse");
            }
            let celler: Vec<&str> = l.split('|').collect();
            if i_balansen && celler.len() == 5 { format!("{}|\n", celler[..3].join("|")) } else { format!("{l}\n") }
        })
        .collect()
}

fn rad(md: &str, start: &str) -> String {
    md.lines().find(|l| l.starts_with(&format!("| {start}"))).unwrap_or_else(|| panic!("mangler raden {start}:\n{md}")).to_string()
}

fn aaret_2026() -> String {
    let mut g = grunnlag(2026, &med_forhoyelse(), BANK_2026, None);
    ferdig(&kjor(&mut g, SVAR_2026, INNSKUDD)).to_string()
}

#[test]
fn aksjeinnskudd_foeres_som_aksjekapital_og_overkurs() {
    let mut g = grunnlag(2026, &med_forhoyelse(), BANK_2026, None);
    let vv = kjor(&mut g, SVAR_2026, INNSKUDD);
    let md = ferdig(&vv);
    assert_eq!(sjekk(md, Some(&g.selskap)).unwrap().avvik, Vec::<String>::new(), "{md}");
    fixtur("regnskap.kapital.2026.md", md);
    assert_eq!(rad(md, "Aksjekapital"), "| Aksjekapital | 60 000 | 30 000 |");
    assert_eq!(rad(md, "Overkursfond"), "| Overkursfond | 70 000 | 0 |");
    assert_eq!(rad(md, "Annen egenkapital"), "| Annen egenkapital | -900 | 0 |");
    assert_eq!(rad(md, "Bankinnskudd"), "| Bankinnskudd | 129 100 | 30 000 |");
    assert!(rad(md, "**Årsresultat**").contains("-900"), "{md}");
    // Hver innbetaling er delt likt mellom aksjekapital og overkurs som forhøyelsen i alt.
    assert!(md.contains("| 2026-04-20 | Aksjeinnskudd Kari Eier | 60 000 | Kapitalforhøyelse (aksjekapital 18000, overkurs 42000) |"), "{md}");
    assert!(md.contains("| 2026-04-21 | Aksjeinnskudd Ola Eier | 40 000 | Kapitalforhøyelse (aksjekapital 12000, overkurs 28000) |"), "{md}");
    // Notene sier hva som har skjedd med egenkapitalen.
    assert!(md.contains("Egenkapitalen var 30 000 kr ved inngangen til året"), "{md}");
    assert!(md.contains("kapitalforhøyelsen som ble registrert i Foretaksregisteret 12.05.2026") && md.contains("30 000 kr") && md.contains("70 000 kr"), "{md}");
    // Vedtaket og registreringen er påkrevde bilag.
    let krav: Vec<_> = vv.bilag.iter().filter(|b| b.dokument.contains("kapitalforhøyelsen")).collect();
    assert!(!krav.is_empty() && krav.iter().all(|b| b.paakrevd && b.hvorfor.contains("§ 10-10")), "{:?}", vv.bilag);
    // Året etter står kapitalen som den ble.
    let mut g = grunnlag(2027, &med_forhoyelse(), BANK_2027, Some(md));
    let neste = kjor(&mut g, SVAR_2027, &[]);
    let md27 = ferdig(&neste);
    assert_eq!(sjekk(md27, Some(&g.selskap)).unwrap().avvik, Vec::<String>::new(), "{md27}");
    assert_eq!(rad(md27, "Aksjekapital"), "| Aksjekapital | 60 000 | 60 000 |");
    assert_eq!(rad(md27, "Overkursfond"), "| Overkursfond | 70 000 | 70 000 |");
}

/// Uten forhøyelsen i selskap.yaml vet ikke Ekorn hvor mye som er aksjekapital og overkurs, og
/// svaret kan ikke velges. Det som fortsatt er utenfor Ekorn, stopper året som før.
#[test]
fn aksjeinnskudd_krever_kapitalforhoyelsen_i_selskap_yaml() {
    let mut g = grunnlag(2026, SELSKAP, BANK_2026, None);
    let vv = kjor(&mut g, SVAR_2026, &[]);
    let s = vv.neste.as_ref().expect("spørsmålet om innbetalingen");
    assert!(s.tekst.contains("Aksjeinnskudd Kari Eier"), "{}", s.tekst);
    let valg = s.valg.iter().find(|v| v.id == "aksjeinnskudd").expect("valget finnes");
    let sperret = valg.sperret.as_deref().expect("valget er sperret");
    assert!(sperret.contains("selskap.yaml") && sperret.contains("kapitalendringer") && sperret.contains("2026"), "{sperret}");
    let annet = s.valg.iter().find(|v| v.id == "kapitalforhoyelse").expect("det som er utenfor Ekorn");
    assert!(annet.utenfor && annet.sperret.is_none());
    // En forhøyelse som er registrert et annet år, gjelder ikke innbetalingen i år.
    let senere = med_forhoyelse().replace("registrert: 2026-05-12", "registrert: 2027-01-08");
    let mut g = grunnlag(2026, &senere, BANK_2026, None);
    let vv = kjor(&mut g, SVAR_2026, &[]);
    let sperret = vv.neste.as_ref().unwrap().valg.iter().find(|v| v.id == "aksjeinnskudd").unwrap().sperret.clone().expect("sperret");
    assert!(sperret.contains("2026"), "{sperret}");
}

/// Det som er ført som aksjeinnskudd, skal være hele forhøyelsen og ikke mer.
#[test]
fn innbetalingene_skal_gaa_opp_med_kapitalforhoyelsen() {
    // Bare den ene innbetalingen er ført som aksjeinnskudd: året blir ikke ferdig.
    let mut g = grunnlag(2026, &med_forhoyelse(), BANK_2026, None);
    let delvis: Svarene = &[("Aksjeinnskudd Kari", "aksjeinnskudd", &[]), ("Aksjeinnskudd Ola", "laan_inn", &[])];
    let vv = kjor(&mut g, SVAR_2026, delvis);
    assert!(vv.regnskap_md.is_none());
    let stopp = vv.utenfor.clone().or_else(|| vv.neste.as_ref().and_then(|s| s.feil.clone())).expect("året stopper eller spør igjen");
    assert!(stopp.contains("100 000 kr") && stopp.contains("60 000 kr"), "{stopp}");
    // Mer enn forhøyelsen: den siste innbetalingen tas ikke imot som aksjeinnskudd.
    let for_mye = format!("{BANK_2026}2026-04-22,Aksjeinnskudd ekstra,5000\n");
    let mut g = grunnlag(2026, &med_forhoyelse(), &for_mye, None);
    let alle: Svarene = &[("Aksjeinnskudd Kari", "aksjeinnskudd", &[]), ("Aksjeinnskudd Ola", "aksjeinnskudd", &[]), ("Aksjeinnskudd ekstra", "aksjeinnskudd", &[])];
    let vv = kjor(&mut g, SVAR_2026, alle);
    let s = vv.neste.as_ref().expect("spørsmålet kommer igjen");
    assert!(s.tekst.contains("Aksjeinnskudd ekstra"), "{}", s.tekst);
    let hvorfor = s.feil.clone().or_else(|| s.valg.iter().find(|v| v.id == "aksjeinnskudd").and_then(|v| v.sperret.clone())).expect("en grunn");
    assert!(hvorfor.contains("100 000 kr"), "{hvorfor}");
    // Aksjeinnskuddet skal være betalt før forhøyelsen meldes til Foretaksregisteret.
    let sent = BANK_2026.replace("2026-04-21,Aksjeinnskudd Ola", "2026-06-01,Aksjeinnskudd Ola");
    let mut g = grunnlag(2026, &med_forhoyelse(), &sent, None);
    let vv = kjor(&mut g, SVAR_2026, INNSKUDD);
    let s = vv.neste.as_ref().expect("spørsmålet om innbetalingen etter registreringen");
    let valg = s.valg.iter().find(|v| v.id == "aksjeinnskudd").unwrap();
    assert!(s.tekst.contains("Aksjeinnskudd Ola") && valg.sperret.as_deref().is_some_and(|g| g.contains("§ 10-9") && g.contains("12.05.2026")), "{:?}", valg.sperret);
}

#[test]
fn kapitalendringer_i_selskap_yaml_maa_kunne_stemme() {
    let feil = |gammel: &str, ny: &str| {
        let tekst = med_forhoyelse();
        assert!(tekst.contains(gammel), "{gammel}");
        Selskap::les(&tekst.replace(gammel, ny)).err().unwrap_or_else(|| panic!("«{ny}» ble godtatt"))
    };
    assert!(feil("type: nye_aksjer", "type: oekt_paalydende").contains("nye_aksjer"));
    assert!(feil("aksjonaer: \"Ola Eier\"", "aksjonaer: \"Per Ukjent\"").contains("Per Ukjent"));
    // Aksjene skal ha samme pålydende som de gamle: 30 000 kr på 100 aksjer er 300 kr.
    assert!(feil("    aksjekapital: 30000", "    aksjekapital: 20000").contains("pålydende"));
    assert!(feil("registrert: 2026-05-12", "registrert: 2026-03-01").contains("vedtatt"));
    assert!(feil("registrert: 2026-05-12", "registrert: i mai").contains("registrert"));
    assert!(feil("overkurs: 70000", "overkurs: -1").contains("overkurs"));
    assert!(feil("        antall: 40", "        antall: 0").contains("antall"));
    // Uten overkurs er feltet valgfritt.
    assert!(Selskap::les(&med_forhoyelse().replace("    overkurs: 70000\n", "")).is_ok());
    // To forhøyelser i samme år fører ikke Ekorn.
    let to = format!("{}{}", med_forhoyelse(), FORHOYELSE.replace("kapitalendringer:\n", "").replace("2026-05-12", "2026-09-01").replace("2026-04-02", "2026-08-01"));
    let mut g = grunnlag(2026, &to, BANK_2026, None);
    let feil = v::kjor(&mut g).err().expect("året føres ikke");
    assert!(feil.contains("2026") && feil.contains("regnskapsfører"), "{feil}");
}

/// Aksjekapitalen og aksjene til hver aksjonær følger datoen forhøyelsen ble registrert
/// (aksjeloven § 10-10). En forhøyelse fra før det første året i Ekorn hører ikke hjemme i lista:
/// åpningsbalansen har den alt med.
#[test]
fn aksjekapital_og_aksjer_foelger_registreringen() {
    let s = Selskap::les(&med_forhoyelse()).unwrap();
    assert_eq!((s.aksjekapital_ved("2026-05-11"), s.aksjer_ved("2026-05-11")), (3_000_000, vec![60, 40]));
    assert_eq!((s.aksjekapital_ved("2026-05-12"), s.aksjer_ved("2026-05-12")), (6_000_000, vec![120, 80]));
    assert_eq!((s.aapning_for(2026).aksjekapital, s.aapning_for(2026).overkurs), (3_000_000, 0));
    let mut g = grunnlag(2027, &med_forhoyelse(), BANK_2027, None);
    let feil = v::kjor(&mut g).err().expect("2027 kan ikke være det første året");
    assert!(feil.contains("12.05.2026") && feil.contains("første året") && feil.contains("kapitalendringer"), "{feil}");
    // Kontrollen sier det samme om et regnskap uten fjorårstall.
    let md27 = aaret_2026().replace("# Regnskap 2026", "# Regnskap 2027").replace("2026-0", "2027-0");
    let feil = sjekk(&uten_fjortall(&md27), Some(&s)).err().expect("kontrollen stopper");
    assert!(feil.contains("første året"), "{feil}");
}

/// Kontrollen holder det som er ført som kapitalforhøyelse, opp mot selskap.yaml.
#[test]
fn kontrollen_holder_kapitalforhoyelsen_mot_selskap_yaml() {
    let md = aaret_2026();
    // selskap.yaml uten forhøyelsen.
    let uten = sjekk(&md, Some(&Selskap::les(SELSKAP).unwrap())).unwrap();
    assert!(uten.avvik.iter().any(|a| a.contains("kapitalforhøyelse") && a.contains("selskap.yaml")), "{:?}", uten.avvik);
    // selskap.yaml med en annen deling mellom aksjekapital og overkurs (pålydende 300 kr, 50 nye aksjer).
    let annen = med_forhoyelse().replace("    aksjekapital: 30000", "    aksjekapital: 15000").replace("overkurs: 70000", "overkurs: 85000").replace("antall: 60", "antall: 30").replace("antall: 40", "antall: 20");
    let avvik = sjekk(&md, Some(&Selskap::les(&annen).unwrap())).unwrap().avvik;
    assert!(avvik.iter().any(|a| a.contains("30 000 kr") && a.contains("15 000 kr")), "{avvik:?}");
    // En forhøyelse i selskap.yaml som ikke er ført.
    let mut g = grunnlag(2027, &med_forhoyelse(), BANK_2027, Some(&md));
    let md27 = ferdig(&kjor(&mut g, SVAR_2027, &[])).to_string();
    let ny = med_forhoyelse().replace("registrert: 2026-05-12", "registrert: 2027-05-12").replace("vedtatt: 2026-04-02", "vedtatt: 2027-04-02");
    let avvik = sjekk(&md27, Some(&Selskap::les(&ny).unwrap())).unwrap().avvik;
    assert!(avvik.iter().any(|a| a.contains("kapitalforhøyelse") && a.contains("12.05.2027")), "{avvik:?}");
}

/// Protokollen viser aksjene og aksjekapitalen slik de er registrert på møtedatoen.
#[test]
fn protokollen_har_aksjene_etter_kapitalforhoyelsen() {
    let md = aaret_2026();
    let p = ekorn_core::dokumenter::protokoll(&md, &med_forhoyelse(), "20.05.2027", &[]).unwrap();
    assert!(p.contains("- Kari Eier, 120 aksjer") && p.contains("- Ola Eier, 80 aksjer"), "{p}");
    assert!(p.contains("60 000 kr") && !p.contains("- Kari Eier, 60 aksjer"), "{p}");
    // Uten forhøyelsen i selskap.yaml står aksjene som før.
    let mut g = grunnlag(2026, SELSKAP, "dato,beskrivelse,belop\n2026-03-31,Gebyr nettbank,-900\n", None);
    let saldo: Svarene = &[("fremfoert", "ingen", &[]), ("fjor", "ingen", &[]), ("kontoer", "nei", &[]), ("utenfor_ekorn", "nei", &[]), ("saldo", "oppgi", &[("belop", "29100")]), ("ubetalte", "ingen", &[]), ("utbytte", "ingen", &[])];
    let uten = ferdig(&kjor(&mut g, saldo, &[])).to_string();
    let p = ekorn_core::dokumenter::protokoll(&uten, SELSKAP, "20.05.2027", &[]).unwrap();
    assert!(p.contains("- Kari Eier, 60 aksjer") && p.contains("- Ola Eier, 40 aksjer"), "{p}");
}

/// Filene til myndighetene lages ikke for et år med eller etter en kapitalforhøyelse: de skal
/// vise de nye aksjene, og det gjør ikke Ekorn ennå.
#[test]
fn filene_til_myndighetene_lages_ikke_etter_en_kapitalforhoyelse() {
    let inn = ekorn_core::dokumenter::ConfigInn { formuesverdi_aksjer: Some(0), ..Default::default() };
    let md = aaret_2026();
    let feil = ekorn_core::dokumenter::config(&md, &med_forhoyelse(), &inn).err().expect("2026 lages ikke");
    assert!(feil.contains("12.05.2026") && feil.contains("regnskapsfører"), "{feil}");
    let mut g = grunnlag(2027, &med_forhoyelse(), BANK_2027, Some(&md));
    let md27 = ferdig(&kjor(&mut g, SVAR_2027, &[])).to_string();
    let feil = ekorn_core::dokumenter::config(&md27, &med_forhoyelse(), &inn).err().expect("2027 lages ikke");
    assert!(feil.contains("12.05.2026") && feil.contains("2027"), "{feil}");
}

/// Et utbytte vedtatt etter forhøyelsen skal også gi dekning for den nye aksjekapitalen
/// (aksjeloven § 8-1 første ledd): det som var igjen å dele ut i fjorårets regnskap, går ned
/// med økningen i aksjekapitalen.
#[test]
fn utbytte_etter_forhoyelsen_maa_dekke_den_nye_aksjekapitalen() {
    let selskap = med_forhoyelse().replace("  bankinnskudd: 30000\n", "  bankinnskudd: 80000\n  annen_egenkapital: 50000\n");
    let bank = format!("{BANK_2026}2026-09-01,Utbytte Kari Eier,-25000\n");
    let mut g = grunnlag(2026, &selskap, &bank, None);
    let vv = kjor(&mut g, SVAR_2026, INNSKUDD);
    let s = vv.neste.as_ref().expect("spørsmålet om utbetalingen");
    assert!(s.tekst.contains("Utbytte Kari Eier"), "{}", s.tekst);
    // 50 000 kr var igjen å dele ut, og 30 000 kr av det skal nå dekke ny aksjekapital.
    let sperret = s.valg.iter().find(|v| v.id == "vedtatt").expect("valget finnes").sperret.clone().expect("25 000 kr har ikke dekning");
    assert!(sperret.contains("forhøyet med 30 000 kr") && sperret.contains("20 000 kr igjen") && sperret.contains("§ 8-1"), "{sperret}");
    // 20 000 kr har dekning.
    let bank = format!("{BANK_2026}2026-09-01,Utbytte Kari Eier,-20000\n");
    let mut g = grunnlag(2026, &selskap, &bank, None);
    let vv = kjor(&mut g, SVAR_2026, INNSKUDD);
    let valg = vv.neste.as_ref().expect("spørsmålet om utbetalingen").valg.iter().find(|v| v.id == "vedtatt").cloned().expect("valget finnes");
    assert_eq!(valg.sperret, None);
}
