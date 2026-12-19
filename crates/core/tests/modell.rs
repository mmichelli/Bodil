//! Bokføringsmodellen i Rust. Forventningene er de samme som tla/Ekorn.tla gir.
//! Ingen av testene trenger Java: TLC kjøres for seg (se docs/tla.md).

use ekorn_core::modell::{Aapning, Hendelse as H, Tilstand};
use ekorn_core::spor::{self, klassifiser, sjekk, Selskap};

const FIXTURE: &str = include_str!("../../../tests/fixtures/regnskap/regnskap.2025.md");
const SELSKAP: &str = include_str!("../../../selskap.example.yaml");

fn aapning() -> Aapning {
    Aapning { bank: 4_500_000, andre: 5_000_000, aksjekapital: 3_000_000, annen_ek: 1_500_000, laan: 5_000_000, ..Default::default() }
}

fn kjor(hendelser: &[H]) -> Tilstand {
    let mut t = Tilstand::ny(&aapning());
    for h in hendelser {
        let (neste, bilag) = t.utfoer(h).unwrap_or_else(|| panic!("nektet: {h:?}"));
        for b in &bilag {
            assert_eq!(b.iter().map(|(_, v)| v).sum::<i64>(), 0, "bilaget går ikke i null: {b:?}");
        }
        t = neste;
        assert_eq!(t.brutt_invariant(), None, "etter {h:?}");
    }
    t
}

fn tall(t: &Tilstand, felt: &str) -> i64 {
    t.beregnet().into_iter().find(|(k, _)| *k == felt).unwrap_or_else(|| panic!("mangler {felt}")).1
}

fn med(endringer: &[(&str, &str)]) -> spor::Sjekk {
    let mut tekst = FIXTURE.to_string();
    for (gammel, ny) in endringer {
        assert!(tekst.contains(gammel), "fixturet har ikke lenger: {gammel}");
        tekst = tekst.replace(gammel, ny);
    }
    sjekk(&tekst, None).unwrap()
}

fn har(s: &spor::Sjekk, deler: &[&str]) -> bool {
    s.avvik.iter().any(|a| deler.iter().all(|d| a.contains(d)))
}

// --- Modellen -----------------------------------------------------------------

#[test]
fn aapningsbalansen_gaar_opp() {
    let t = Tilstand::ny(&aapning());
    assert_eq!(t.brutt_invariant(), None);
    assert_eq!(t.saldo[&1920], 4_500_000);
    assert_eq!(t.saldo[&2250], -5_000_000);
    assert_eq!(t.fri_ek_sist, 1_500_000);
}

#[test]
fn ubalansert_aapning_bryter_proevebalansen() {
    let t = Tilstand::ny(&Aapning { bank: 4_400_000, ..aapning() });
    assert_eq!(t.brutt_invariant(), Some("Proevebalanse"));
}

#[test]
fn fixtureaaret_haand_for_haand() {
    let t = kjor(&[
        H::Driftskostnad { belop: 5_000 },
        H::UtbytteMottatt { belop: 1_250_000, andel: 2500 },
        H::InnskuddEier { belop: 2_000_000 },
        H::UtbytteVedtatt { belop: 1_000_000 },
        H::Driftskostnad { belop: 2_500 },
        H::Driftskostnad { belop: 5_000 },
        H::Renteinntekt { belop: 3_800 },
        H::Aarsslutt { ubetalt: 0, avsetning: 0 },
    ]);
    for (felt, verdi) in [
        ("bankinnskudd", 6_741_300),
        ("annen_egenkapital", 1_735_000),
        ("laan_fra_aksjonaer", 7_000_000),
        ("betalbar_skatt", 6_300),
        ("skattekostnad", 6_300),
        ("skattepliktig_utbytte", 37_500),
        ("skattepliktig_inntekt_foer_fradrag", 28_800),
        ("aarsresultat", 1_235_000),
        ("sum_eiendeler", 11_741_300),
        ("sum_egenkapital_og_gjeld", 11_741_300),
        ("utbytte_vedtatt_i_aaret", 1_000_000),
        ("utbytte_utbetalt", 1_000_000),
    ] {
        assert_eq!(tall(&t, felt), verdi, "{felt}");
    }
    assert_eq!(t.aar_nr, 1);
    assert!(t.ub.iter().filter(|(k, _)| **k >= 3000).map(|(_, v)| v).sum::<i64>() == 0, "resultatkontoene er disponert");
    assert_eq!(t.ub[&8300], 6_300);
    assert!(t.saldo.iter().all(|(k, v)| *k < 3000 || *v == 0), "resultatkontoene starter neste år på null");
}

#[test]
fn vaktene_nekter() {
    let t = Tilstand::ny(&aapning());
    let nektes = |t: &Tilstand, h: H| assert!(t.utfoer(&h).is_none(), "skulle vært nektet: {h:?}");
    nektes(&t, H::NedbetalingLaan { belop: 5_000_001 });
    assert!(t.utfoer(&H::NedbetalingLaan { belop: 5_000_000 }).is_some());
    nektes(&t, H::UtbetalingAvsetning { belop: 1 });
    nektes(&t, H::UtbytteVedtatt { belop: 1_500_001 });
    assert!(t.utfoer(&H::UtbytteVedtatt { belop: 1_500_000 }).is_some());
    nektes(&t, H::SkattBetalt { belop: 1 });
    nektes(&t, H::LeverandorBetalt { belop: 1 });
    nektes(&t, H::Salg { belop: 100, kost: 100, datter: true });
    nektes(&t, H::Salg { belop: 100, kost: 5_000_001, datter: false });
    nektes(&t, H::Driftskostnad { belop: 0 });
    nektes(&t, H::Renteinntekt { belop: -5 });
    nektes(&t, H::UtbytteMottatt { belop: 100, andel: 0 });
    nektes(&t, H::UtbytteMottatt { belop: 100, andel: 10_001 });
    nektes(&t, H::Aarsslutt { ubetalt: -1, avsetning: 0 });
    // Avsetning uten dekning: fri egenkapital er 15 000.
    nektes(&t, H::Aarsslutt { ubetalt: 0, avsetning: 1_500_001 });
    assert!(t.utfoer(&H::Aarsslutt { ubetalt: 0, avsetning: 1_500_000 }).is_some());
}

#[test]
fn vedtatt_utbytte_summeres_mot_samme_grunnlag() {
    let t = kjor(&[H::UtbytteVedtatt { belop: 1_000_000 }]);
    assert!(t.utfoer(&H::UtbytteVedtatt { belop: 500_001 }).is_none());
    assert!(t.utfoer(&H::UtbytteVedtatt { belop: 500_000 }).is_some());
}

#[test]
fn utbytte_over_og_under_90_prosent_i_samme_aar_flagges() {
    let over = kjor(&[H::UtbytteMottatt { belop: 100, andel: 9001 }]);
    assert!(over.utfoer(&H::UtbytteMottatt { belop: 100, andel: 9000 }).is_none());
    assert!(over.utfoer(&H::UtbytteMottatt { belop: 100, andel: 1999 }).is_some());
    let under = kjor(&[H::UtbytteMottatt { belop: 100, andel: 2000 }]);
    assert!(under.utfoer(&H::UtbytteMottatt { belop: 100, andel: 9001 }).is_none());
}

#[test]
fn sjablonen_rundes_opp_og_skatten_ned_til_hel_krone() {
    // 3 % av 1,00 kr er 3 øre: sjablonen rundes opp til 1 kr. 22 % av 1 kr er 22 øre, og
    // skatten rundes ned til nærmeste hele krone (skattebetalingsforskriften § 10-4-4): 0 kr.
    let t = kjor(&[H::UtbytteMottatt { belop: 100, andel: 1000 }, H::Aarsslutt { ubetalt: 0, avsetning: 0 }]);
    assert_eq!(tall(&t, "skattepliktig_utbytte"), 100);
    assert_eq!(tall(&t, "skattekostnad"), 0);
    // 288 kr skattepliktig gir 63,36 kr: 63 kr. 1 000 kr gir nøyaktig 220 kr.
    let t = kjor(&[H::Renteinntekt { belop: 28_800 }, H::Aarsslutt { ubetalt: 0, avsetning: 0 }]);
    assert_eq!(tall(&t, "skattekostnad"), 6_300);
    let t = kjor(&[H::Renteinntekt { belop: 100_000 }, H::Aarsslutt { ubetalt: 0, avsetning: 0 }]);
    assert_eq!(tall(&t, "skattekostnad"), 22_000);
    // 4,54 kr gir 99,88 øre: 0 kr.
    let t = kjor(&[H::Renteinntekt { belop: 454 }, H::Aarsslutt { ubetalt: 0, avsetning: 0 }]);
    assert_eq!(tall(&t, "skattekostnad"), 0);
    // Over 90 %: fullt fritatt.
    let t = kjor(&[H::UtbytteMottatt { belop: 1_000_000, andel: 10_000 }, H::Aarsslutt { ubetalt: 0, avsetning: 0 }]);
    assert_eq!(tall(&t, "skattepliktig_utbytte"), 0);
    assert_eq!(tall(&t, "skattekostnad"), 0);
}

#[test]
fn underskudd_fremfoeres_og_brukes() {
    let aar1 = kjor(&[H::Driftskostnad { belop: 50_000 }, H::Aarsslutt { ubetalt: 10_000, avsetning: 0 }]);
    assert_eq!(aar1.fremfoert, 60_000);
    assert_eq!(tall(&aar1, "skattekostnad"), 0);
    assert_eq!(tall(&aar1, "leverandoergjeld"), 10_000);
    assert_eq!(tall(&aar1, "andre_driftskostnader"), 60_000);
    // År to: 1 000 kr i renter. 600 kr av underskuddet brukes, skatt av 400 kr er 88 kr.
    let mut t = aar1;
    for h in [H::LeverandorBetalt { belop: 10_000 }, H::Renteinntekt { belop: 100_000 }, H::Aarsslutt { ubetalt: 0, avsetning: 0 }] {
        t = t.utfoer(&h).unwrap().0;
        assert_eq!(t.brutt_invariant(), None);
    }
    assert_eq!(tall(&t, "anvendt_fremfoert_underskudd"), 60_000);
    assert_eq!(tall(&t, "skattekostnad"), 8_800);
    assert_eq!(t.fremfoert, 0);
    assert_eq!(tall(&t, "andre_driftskostnader"), 0, "betaling av fjorårets regning er ikke en ny kostnad");
    assert_eq!(t.aar_nr, 2);
}

#[test]
fn salg_gir_gevinst_eller_tap_utenfor_skatten() {
    let t = kjor(&[H::Salg { belop: 6_000_000, kost: 5_000_000, datter: false }, H::Aarsslutt { ubetalt: 0, avsetning: 0 }]);
    assert_eq!(tall(&t, "gevinst_ved_realisasjon_av_aksjer"), 1_000_000);
    assert_eq!(tall(&t, "andre_aksjer"), 0);
    assert_eq!(tall(&t, "skattekostnad"), 0);
    let t = kjor(&[H::Salg { belop: 2_000_000, kost: 2_500_000, datter: false }, H::Aarsslutt { ubetalt: 0, avsetning: 0 }]);
    assert_eq!(tall(&t, "tap_ved_realisasjon_av_aksjer"), 500_000);
    assert_eq!(tall(&t, "andre_aksjer"), 2_500_000);
}

#[test]
fn avsetning_blir_gjeld_og_utbetalingen_roerer_ikke_egenkapitalen() {
    let t = kjor(&[H::Aarsslutt { ubetalt: 0, avsetning: 1_000_000 }]);
    assert_eq!(tall(&t, "avsatt_utbytte"), 1_000_000);
    assert_eq!(tall(&t, "annen_egenkapital"), 500_000);
    let t2 = t.utfoer(&H::UtbetalingAvsetning { belop: 1_000_000 }).unwrap().0;
    assert_eq!(t2.bal.annen_ek, t.bal.annen_ek);
    assert_eq!(t2.bal.avsatt, 0);
    assert_eq!(t2.brutt_invariant(), None);
}

// --- Fra regnskap.md til hendelser --------------------------------------------

#[test]
fn klassifisering() {
    let k = |b, klass| klassifiser(b, klass, "x", None).unwrap();
    assert_eq!(k(2_000_000, "Lån fra aksjonær (innskudd)"), H::InnskuddEier { belop: 2_000_000 });
    assert_eq!(k(-500_000, "Reduserer lån fra aksjonær"), H::NedbetalingLaan { belop: 500_000 });
    assert_eq!(k(-100, "Reduserer avsatt utbytte"), H::UtbetalingAvsetning { belop: 100 });
    assert_eq!(k(-100, "Utbytte vedtatt i året"), H::UtbytteVedtatt { belop: 100 });
    assert_eq!(k(-100, "Betalbar skatt"), H::SkattBetalt { belop: 100 });
    assert_eq!(k(-100, "Reduserer leverandørgjeld"), H::LeverandorBetalt { belop: 100 });
    assert_eq!(k(100, "Utbytte fra andre aksjer (12,5 %)"), H::UtbytteMottatt { belop: 100, andel: 1250 });
    assert_eq!(k(6_000_000, "Salg av eierpost (andre aksjer, kostpris 50 000)"), H::Salg { belop: 6_000_000, kost: 5_000_000, datter: false });
    assert_eq!(k(-100, "Kjøp av eierpost (datterselskap)"), H::Kjop { belop: 100, datter: true });
    assert_eq!(k(-100, "Rentekostnader"), H::Debetrente { belop: 100 });
    assert_eq!(k(100, "Andre finansinntekter"), H::Renteinntekt { belop: 100 });
}

#[test]
fn feil_fortegn_og_ukjent_avvises() {
    for (belop, klass) in [
        (100, "Andre driftskostnader"),
        (-100, "Andre finansinntekter"),
        (-100, "Noe helt annet"),
        (100, "Salg av eierpost (andre aksjer)"),
        (100, "Utbytte fra andre aksjer (25 %)"),
        (100, "Utbytte fra datterselskap (19,99 %)"),
        (100, "Utbytte fra datterselskap"),
    ] {
        assert!(klassifiser(belop, klass, "x", None).is_err(), "skulle vært avvist: {belop} {klass}");
    }
}

#[test]
fn eierandel_fra_selskap_yaml() {
    let selskap = Selskap::les(SELSKAP).unwrap();
    assert_eq!(selskap.navn, "Eksempel Holding AS");
    assert_eq!(selskap.aksjekapital, 3_000_000);
    let h = klassifiser(100, "Utbytte fra datterselskap", "Utbytte fra Fjordheim Teknologi AS", Some(&selskap)).unwrap();
    assert_eq!(h, H::UtbytteMottatt { belop: 100, andel: 2500 });
}

#[test]
fn selskap_yaml_gir_aapningsbalansen_foerste_aar() {
    let selskap = Selskap::les(SELSKAP).unwrap();
    // Uten fjorårskolonne i balansen.
    let tekst: String = FIXTURE
        .lines()
        .map(|l| if l.starts_with('|') && l.matches('|').count() == 4 { format!("{}|", l.trim_end_matches('|').rsplit_once('|').unwrap().0) } else { l.to_string() })
        .collect::<Vec<_>>()
        .join("\n");
    let s = sjekk(&tekst, Some(&selskap)).unwrap();
    assert!(s.avvik.is_empty(), "{:?}", s.avvik);
    assert!(s.merknader.iter().any(|m| m.contains("selskap.yaml")));
    assert!(sjekk(&tekst, None).is_err(), "uten selskap.yaml kan åpningsbalansen ikke fastslås");
}

#[test]
fn spor_fra_fixture() {
    let s = med(&[]);
    let typer: Vec<&str> = s.spor.iter().map(|p| p.hendelse.navn()).collect();
    assert_eq!(typer, ["driftskostnad", "utbytte_mottatt", "innskudd_eier", "utbytte_vedtatt", "driftskostnad", "driftskostnad", "renteinntekt", "aarsslutt"]);
    assert_eq!(s.spor[0].bilag, "Bankeksport 2025 nr. 1");
    assert_eq!(s.spor[7].bilag, "Årsoppgjør 2025");
    assert_eq!(s.aar, 2025);
    assert_eq!(s.navn, "Eksempel Holding AS");
}

#[test]
fn bilag_fra_loggen_brukes() {
    let s = med(&[
        ("| Dato | Beskrivelse | Beløp | Klassifisert som |\n|---|---|--:|---|", "| Dato | Beskrivelse | Beløp | Klassifisert som | Bilag |\n|---|---|--:|---|---|"),
        ("| -50 | Andre driftskostnader |\n| 2025-03-31", "| -50 | Andre driftskostnader | Faktura 17 |\n| 2025-03-31"),
    ]);
    assert_eq!(s.spor[0].bilag, "Faktura 17");
    assert_eq!(s.spor[1].bilag, "Bankeksport 2025 nr. 2");
}

// --- Hele kontrollen ----------------------------------------------------------

#[test]
fn gyldig_aar_gaar_gjennom() {
    let s = med(&[]);
    assert!(s.avvik.is_empty(), "{:?}", s.avvik);
    let b = |felt: &str| s.beregnet.iter().find(|(k, _)| *k == felt).unwrap().1;
    assert_eq!((b("skattekostnad"), b("bankinnskudd"), b("annen_egenkapital")), (6_300, 6_741_300, 1_735_000));
    assert_eq!(s.journal.len(), 7 + 4, "ett bilag per transaksjon og fire ved årsavslutning");
    assert_eq!(s.tilstander.len(), 9, "åpning pluss én tilstand per hendelse");
}

#[test]
fn feil_sluttall_fanges() {
    assert!(har(&med(&[("| Bankinnskudd | 67 413 |", "| Bankinnskudd | 67 400 |")]), &["Bankinnskudd", "67 400 kr", "67 413 kr"]));
}

#[test]
fn feil_skatt_fanges() {
    assert!(har(&med(&[("| Skattekostnad | 63 |", "| Skattekostnad | 64 |")]), &["Skattekostnad"]));
}

#[test]
fn feilklassifisert_transaksjon_fanges() {
    let s = med(&[("| Utbytte vedtatt i året |", "| Lån fra aksjonær (nedbetaling) |")]);
    assert!(har(&s, &["Annen egenkapital"]) && har(&s, &["Lån fra aksjonær"]), "{:?}", s.avvik);
}

#[test]
fn nedbetaling_over_laanet_nektes() {
    let s = med(&[("| Utbytte til aksjonaer | -10 000 | Utbytte vedtatt i året |", "| Utbytte til aksjonaer | -80 000 | Lån fra aksjonær (nedbetaling) |")]);
    assert!(har(&s, &["tillater ikke hendelse 4", "utestående lån"]), "{:?}", s.avvik);
}

#[test]
fn utbytte_uten_dekning_nektes() {
    assert!(har(&med(&[("| Utbytte til aksjonaer | -10 000 |", "| Utbytte til aksjonaer | -20 000 |")]), &["§ 8-1"]));
}

#[test]
fn avsetning_uten_dekning_nektes() {
    let s = med(&[("| Avsatt for året (styrets forslag, vedtas i protokollen) | 0 |", "| Avsatt for året (styrets forslag, vedtas i protokollen) | 30 000 |")]);
    assert!(har(&s, &["kan ikke avsluttes"]), "{:?}", s.avvik);
}

#[test]
fn ubalansert_aapningsbalanse_fanges() {
    assert!(har(&med(&[("| Bankinnskudd | 67 413 | 45 000 |", "| Bankinnskudd | 67 413 | 44 000 |")]), &["åpningsbalansen"]));
}

#[test]
fn linjer_utenfor_modellen_skal_vaere_null() {
    assert!(har(&med(&[("| Salgsinntekter | 0 | 0 |", "| Salgsinntekter | 500 | 0 |")]), &["Salgsinntekter", "utenfor"]));
}

#[test]
fn transaksjon_utenfor_aaret_stopper_kontrollen() {
    let tekst = FIXTURE.replace("| 2025-01-15 | Gebyr kontohold", "| 2024-12-30 | Gebyr kontohold");
    assert!(sjekk(&tekst, None).unwrap_err().contains("utenfor 2025"));
}
