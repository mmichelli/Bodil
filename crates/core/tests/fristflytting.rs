//! En frist etter skatteforvaltningsloven som ender på en lørdag, søndag eller helligdag,
//! flyttes til nærmeste virkedag (sktfvl. § 5-5, jf. domstolloven § 149 og
//! helligdagsloven § 2). Fristen til Regnskapsregisteret flyttes ikke: gebyret løper fra
//! 1. august (Brønnøysundregistrene), og den tidlige datoen er den trygge.

use chrono::NaiveDate;
use ekorn_core::kjerne::{forste_paaskedag, er_virkedag, frister_for};

fn d(a: i32, m: u32, dag: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(a, m, dag).unwrap()
}

fn frist(aar: i32, starter: &str) -> NaiveDate {
    frister_for(aar).into_iter().find(|(_, n)| n.starts_with(starter)).unwrap().0
}

#[test]
fn paaskedagen_regnes_ut() {
    assert_eq!(forste_paaskedag(2024), d(2024, 3, 31));
    assert_eq!(forste_paaskedag(2025), d(2025, 4, 20));
    assert_eq!(forste_paaskedag(2026), d(2026, 4, 5));
    assert_eq!(forste_paaskedag(2027), d(2027, 3, 28));
    assert_eq!(forste_paaskedag(2004), d(2004, 4, 11));
}

#[test]
fn helligdager_og_helger_er_ikke_virkedager() {
    assert!(!er_virkedag(d(2027, 1, 31)), "søndag");
    assert!(!er_virkedag(d(2026, 1, 31)), "lørdag");
    assert!(!er_virkedag(d(2004, 5, 31)), "annen pinsedag 2004");
    assert!(!er_virkedag(d(2011, 6, 2)), "Kristi himmelfartsdag 2011");
    assert!(!er_virkedag(d(2026, 12, 25)) && !er_virkedag(d(2027, 1, 1)));
    assert!(er_virkedag(d(2027, 2, 1)) && er_virkedag(d(2028, 5, 31)));
}

#[test]
fn aksjonaerregisteret_for_2026_er_1_februar_2027() {
    assert_eq!(frist(2026, "Aksjonærregisteroppgaven"), d(2027, 2, 1));
}

#[test]
fn fristene_for_2025_flyttes_fra_helgen() {
    assert_eq!(frist(2025, "Aksjonærregisteroppgaven"), d(2026, 2, 2));
    assert_eq!(frist(2025, "Skattemeldingen"), d(2026, 6, 1));
}

#[test]
fn en_frist_paa_en_virkedag_staar() {
    assert_eq!(frist(2027, "Aksjonærregisteroppgaven"), d(2028, 1, 31));
    assert_eq!(frist(2027, "Skattemeldingen"), d(2028, 5, 31));
}

#[test]
fn regnskapsregisteret_flyttes_ikke() {
    // 31.07.2027 er en lørdag.
    assert_eq!(frist(2026, "Årsregnskapet"), d(2027, 7, 31));
}

#[test]
fn generalforsamlingen_flyttes_ikke() {
    assert_eq!(frist(2025, "Ordinær"), d(2026, 6, 30));
}
