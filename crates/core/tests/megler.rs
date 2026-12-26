//! Kontoen hos megleren: lesing av fila, beholdningen med først inn, først ut, og
//! verdsettingen 31.12. Alt som føres, går gjennom bokføringsmodellen.

use std::collections::BTreeMap;

use ekorn_core::megler::{les_megler, Parti, Portefolje, Slag, ANDEL};
use ekorn_core::modell::{Aapning, Hendelse as H, Tilstand};

const EQNR: &str = "NO0010096985";
const DNB: &str = "NO0010161896";

fn fil(linjer: &[&str]) -> String {
    format!("dato;type;verdipapir;isin;antall;belop\n{}\n", linjer.join("\n"))
}

fn parti(isin: &str, dato: &str, antall: i64, kost: i64) -> Parti {
    Parti { isin: isin.into(), navn: "Selskap ASA".into(), dato: dato.into(), antall: antall * ANDEL, kost }
}

/// Fører hele fila og gir hendelsene.
fn foer(p: &mut Portefolje, csv: &str) -> Vec<H> {
    les_megler(csv, 2026).unwrap().iter().map(|l| p.foer(l).unwrap()).collect()
}

fn verdier(par: &[(&str, i64)]) -> BTreeMap<String, i64> {
    par.iter().map(|(i, v)| (i.to_string(), *v)).collect()
}

#[test]
fn fila_leses_med_typer_antall_og_beloep() {
    let l = les_megler(&fil(&["2026-02-01;Innskudd;;;;50 000,00", "02.02.2026;Kjøp;Equinor;NO0010096985;100;30 029,00", "2026-06-01;utbytte;Equinor;NO0010096985;;370,50", "2026-07-01;GEBYR;;;;99", "2026-08-01;rente;;;;12,34", "2026-09-01;salg;Equinor;NO0010096985;40;13 000", "2026-10-01;uttak;;;;1000"]), 2026).unwrap();
    assert_eq!(l.iter().map(|x| x.slag).collect::<Vec<_>>(), [Slag::Innskudd, Slag::Kjop, Slag::Utbytte, Slag::Gebyr, Slag::Rente, Slag::Salg, Slag::Uttak]);
    assert_eq!((l[1].dato.as_str(), l[1].isin.as_str(), l[1].antall, l[1].belop, l[1].nr), ("2026-02-02", EQNR, 100 * ANDEL, 3_002_900, 2));
    assert_eq!((l[2].belop, l[4].belop), (37_050, 1_234));
    // Komma som skilletegn og «beløp» i overskriften går også.
    let l = les_megler("dato,type,verdipapir,isin,antall,beløp\n2026-02-01,innskudd,,,,500\n", 2026).unwrap();
    assert_eq!(l[0].belop, 50_000);
}

#[test]
fn en_eksport_med_nyeste_linje_foerst_snus() {
    let l = les_megler(&fil(&["2026-03-01;salg;Equinor;NO0010096985;10;3000", "2026-02-02;kjop;Equinor;NO0010096985;10;2500", "2026-02-02;innskudd;;;;2500"]), 2026).unwrap();
    assert_eq!(l.iter().map(|x| x.slag).collect::<Vec<_>>(), [Slag::Innskudd, Slag::Kjop, Slag::Salg]);
}

#[test]
fn det_ekorn_ikke_foerer_stopper_med_en_forklaring() {
    let feil = |linje: &str| les_megler(&fil(&[linje]), 2026).unwrap_err();
    assert!(feil("2026-02-02;kjop;Apple;US0378331005;10;2500").contains("landkoden US"), "{}", feil("2026-02-02;kjop;Apple;US0378331005;10;2500"));
    // Deler av en andel leses: veiviseren spør hva verdipapiret er. Mer enn fire desimaler er ikke et antall.
    assert_eq!(les_megler(&fil(&["2026-02-02;kjop;Fond;NO0010096985;10,5;2500"]), 2026).unwrap()[0].antall, 105_000);
    assert!(feil("2026-02-02;kjop;Fond;NO0010096985;10,55555;2500").contains("fire desimaler"));
    assert!(feil("2026-02-02;splitt;Equinor;NO0010096985;10;0").contains("splitt"));
    assert!(feil("2026-02-02;kjop;Equinor;NO0010096986;10;2500").contains("ISIN"));
    assert!(feil("2026-02-02;kjop;Equinor;;10;2500").contains("ISIN"));
    assert!(feil("2026-02-02;kjop;Equinor;NO0010096985;;2500").contains("antall"));
    assert!(feil("2026-02-02;kjop;Equinor;NO0010096985;0;2500").contains("antall"));
    assert!(feil("2026-02-02;gebyr;;;;-99").contains("beløp"));
    assert!(feil("2026-02-02;gebyr;;;;0").contains("beløp"));
    assert!(feil("2025-12-31;gebyr;;;;99").contains("2026"));
    assert!(les_megler("dato;type;isin;antall\n", 2026).unwrap_err().contains("kolonne"));
}

#[test]
fn foerst_kjoept_er_foerst_solgt() {
    let mut p = Portefolje::ny(vec![], vec![]).unwrap();
    let h = foer(&mut p, &fil(&["2026-02-01;innskudd;;;;20000", "2026-02-02;kjop;Equinor;NO0010096985;100;10000", "2026-03-02;kjop;Equinor;NO0010096985;50;7500", "2026-04-02;salg;Equinor;NO0010096985;120;15000"]));
    // De 100 første (10 000 kr) og 20 av de 50 neste (3 000 kr) er solgt.
    assert_eq!(h[3], H::SalgMarked { belop: 1_500_000, kost: 1_300_000, nedskrevet: 0 });
    assert_eq!((p.kost(), p.antall(EQNR)), (450_000, 30 * ANDEL));
    assert_eq!(h[..3], [H::TilMegler { belop: 2_000_000 }, H::KjopMarked { belop: 1_000_000 }, H::KjopMarked { belop: 750_000 }]);
}

#[test]
fn oerene_gaar_opp_naar_et_parti_selges_i_deler() {
    let mut p = Portefolje::ny(vec![parti(EQNR, "2024-05-01", 3, 10_000)], vec![]).unwrap();
    let h = foer(&mut p, &fil(&["2026-04-02;salg;Equinor;NO0010096985;1;50", "2026-04-03;salg;Equinor;NO0010096985;2;100"]));
    assert_eq!(h, [H::SalgMarked { belop: 5_000, kost: 3_333, nedskrevet: 0 }, H::SalgMarked { belop: 10_000, kost: 6_667, nedskrevet: 0 }]);
    assert_eq!((p.kost(), p.antall(EQNR)), (0, 0));
}

#[test]
fn salg_av_mer_enn_selskapet_eier_stopper() {
    let mut p = Portefolje::ny(vec![parti(EQNR, "2024-05-01", 10, 10_000)], vec![]).unwrap();
    let l = les_megler(&fil(&["2026-04-02;salg;Equinor;NO0010096985;11;50", "2026-04-02;salg;DNB;NO0010161896;1;50", "2026-04-02;utbytte;DNB;NO0010161896;;50"]), 2026).unwrap();
    assert!(p.foer(&l[0]).unwrap_err().contains("10"));
    assert!(p.foer(&l[1]).is_err());
    // Utbytte fra aksjer selskapet aldri har eid, er noe annet enn det ser ut som.
    assert!(p.foer(&l[2]).is_err());
    assert_eq!(p.antall(EQNR), 10 * ANDEL, "en avvist linje endrer ingenting");
}

#[test]
fn utbytte_kan_komme_etter_at_aksjene_er_solgt() {
    let mut p = Portefolje::ny(vec![parti(EQNR, "2024-05-01", 10, 10_000)], vec![]).unwrap();
    let h = foer(&mut p, &fil(&["2026-04-02;salg;Equinor;NO0010096985;10;150", "2026-04-20;utbytte;Equinor;NO0010096985;;37"]));
    assert_eq!(h[1], H::UtbytteMarked { belop: 3_700 });
}

#[test]
fn hver_aksje_verdsettes_for_seg_til_laveste_av_kost_og_marked() {
    let mut p = Portefolje::ny(vec![parti(EQNR, "2024-05-01", 100, 1_000_000), parti(DNB, "2024-06-01", 50, 500_000)], vec![]).unwrap();
    // Equinor har falt til 8 000 kr, DNB har steget til 9 000 kr. Stigningen veier ikke opp fallet.
    assert_eq!(p.verdsett(&verdier(&[(EQNR, 800_000), (DNB, 900_000)])).unwrap(), [H::NedskrivningMarked { belop: 200_000 }]);
    assert_eq!((p.kost(), p.nedskrevet(), p.nedskrevet_paa(EQNR), p.nedskrevet_paa(DNB)), (1_500_000, 200_000, 200_000, 0));
    // Året etter er Equinor oppe i 9 500 kr og DNB nede i 4 000 kr.
    assert_eq!(p.verdsett(&verdier(&[(EQNR, 950_000), (DNB, 400_000)])).unwrap(), [H::ReverseringMarked { belop: 150_000 }, H::NedskrivningMarked { belop: 100_000 }]);
    // Over kostpris skrives ingenting opp.
    assert_eq!(p.verdsett(&verdier(&[(EQNR, 5_000_000), (DNB, 400_000)])).unwrap(), [H::ReverseringMarked { belop: 50_000 }]);
    assert_eq!(p.verdsett(&verdier(&[(EQNR, 5_000_000), (DNB, 400_000)])).unwrap(), []);
    assert_eq!((p.nedskrevet_paa(EQNR), p.nedskrevet_paa(DNB)), (0, 100_000));
}

#[test]
fn verdsettingen_krever_en_verdi_for_alt_selskapet_eier_og_ikke_noe_annet() {
    let mut p = Portefolje::ny(vec![parti(EQNR, "2024-05-01", 100, 1_000_000), parti(DNB, "2024-06-01", 50, 500_000)], vec![]).unwrap();
    assert!(p.verdsett(&verdier(&[(EQNR, 800_000)])).unwrap_err().contains(DNB));
    assert!(p.verdsett(&verdier(&[(EQNR, 800_000), (DNB, 1), ("NO0003054108", 5)])).unwrap_err().contains("NO0003054108"));
    assert!(p.verdsett(&verdier(&[(EQNR, -1), (DNB, 1)])).is_err());
    assert_eq!(p.nedskrevet(), 0, "en avvist verdsetting endrer ingenting");
}

#[test]
fn salg_av_nedskrevne_aksjer_tar_med_sin_del_av_nedskrivningen() {
    // 100 aksjer til 10 000 kr, skrevet ned med 2 000 kr ved inngangen til året.
    let mut p = Portefolje::ny(vec![parti(EQNR, "2024-05-01", 100, 1_000_000)], vec![(EQNR.into(), 200_000)]).unwrap();
    let h = foer(&mut p, &fil(&["2026-04-02;salg;Equinor;NO0010096985;25;2200"]));
    assert_eq!(h, [H::SalgMarked { belop: 220_000, kost: 250_000, nedskrevet: 50_000 }]);
    assert_eq!((p.kost(), p.nedskrevet()), (750_000, 150_000));
    // Selges resten, går resten av nedskrivningen ut.
    let h = foer(&mut p, &fil(&["2026-05-02;salg;Equinor;NO0010096985;75;9000"]));
    assert_eq!(h, [H::SalgMarked { belop: 900_000, kost: 750_000, nedskrevet: 150_000 }]);
    assert_eq!((p.kost(), p.nedskrevet()), (0, 0));
}

#[test]
fn aapningen_maa_henge_sammen() {
    assert!(Portefolje::ny(vec![parti(EQNR, "2024-05-01", 0, 1_000)], vec![]).is_err());
    assert!(Portefolje::ny(vec![parti(EQNR, "2024-05-01", 10, -1)], vec![]).is_err());
    assert!(Portefolje::ny(vec![parti("US0378331005", "2024-05-01", 10, 1_000)], vec![]).is_err());
    // Nedskrevet mer enn kostprisen, eller på noe selskapet ikke eier.
    assert!(Portefolje::ny(vec![parti(EQNR, "2024-05-01", 10, 1_000)], vec![(EQNR.into(), 1_001)]).is_err());
    assert!(Portefolje::ny(vec![parti(EQNR, "2024-05-01", 10, 1_000)], vec![(DNB.into(), 1)]).is_err());
    // Partiene sorteres etter kjøpsdato, så det eldste selges først uansett rekkefølgen de står i.
    let mut p = Portefolje::ny(vec![parti(EQNR, "2025-05-01", 10, 2_000), parti(EQNR, "2024-05-01", 10, 1_000)], vec![]).unwrap();
    assert_eq!(foer(&mut p, &fil(&["2026-04-02;salg;Equinor;NO0010096985;10;15"])), [H::SalgMarked { belop: 1_500, kost: 1_000, nedskrevet: 0 }]);
}

#[test]
fn et_helt_aar_gaar_gjennom_modellen_og_stemmer_med_beholdningen() {
    let mut p = Portefolje::ny(vec![parti(DNB, "2024-06-01", 50, 500_000)], vec![(DNB.into(), 80_000)]).unwrap();
    let aapning = Aapning { bank: 5_000_000, megler: 100_000, marked: 500_000, marked_ned: 80_000, aksjekapital: 3_000_000, annen_ek: 2_520_000, ..Aapning::default() };
    let mut t = Tilstand::ny(&aapning);
    assert_eq!(t.brutt_invariant(), None);
    let mut hendelser = foer(&mut p, &fil(&[
        "2026-02-01;innskudd;;;;40000",
        "2026-02-02;kjop;Equinor;NO0010096985;100;30029",
        "2026-03-10;kjop;Equinor;NO0010096985;30;9900",
        "2026-05-20;utbytte;Equinor;NO0010096985;;481",
        "2026-06-30;gebyr;;;;99",
        "2026-08-15;salg;DNB;NO0010161896;20;2300",
        "2026-09-01;salg;Equinor;NO0010096985;110;36000",
        "2026-12-31;rente;;;;12,34",
    ]));
    hendelser.extend(p.verdsett(&verdier(&[(EQNR, 500_000), (DNB, 330_000)])).unwrap());
    hendelser.push(H::Aarsslutt { ubetalt: 0, avsetning: 0 });
    for h in &hendelser {
        t = t.utfoer(h).unwrap_or_else(|| panic!("modellen nektet {h:?}")).0;
        assert_eq!(t.brutt_invariant(), None, "{h:?}");
    }
    assert_eq!((t.bal.marked, t.bal.marked_ned), (p.kost(), p.nedskrevet()));
    // Igjen: 20 Equinor (kost 6 600 kr) til markedsverdien 5 000 kr, og 30 DNB til kostprisen 3 000 kr:
    // de er verdt 3 300 kr, så nedskrivningen på 480 kr er reversert, men ikke mer.
    assert_eq!((p.antall(EQNR), p.antall(DNB)), (20 * ANDEL, 30 * ANDEL));
    assert_eq!(t.bal.marked - t.bal.marked_ned, 500_000 + 300_000);
}

#[test]
fn tilfeldige_kjoep_salg_og_verdsettinger_godtas_alltid_av_modellen() {
    use ekorn_core::tla::Tilfeldig;
    const PAPIRER: [&str; 3] = [EQNR, DNB, "NO0003054108"];
    for froe in 1..=20 {
        let mut r = Tilfeldig(froe);
        let mut p = Portefolje::ny(vec![], vec![]).unwrap();
        let mut t = Tilstand::ny(&Aapning { megler: 1_000_000_000_000, aksjekapital: 1_000_000_000_000, ..Aapning::default() });
        for steg in 0..400 {
            let isin = PAPIRER[r.neste(3) as usize];
            let hendelser = match r.neste(5) {
                0 | 1 => vec![p.foer(&linje(Slag::Kjop, isin, 1 + r.neste(50) as i64, 1 + r.neste(1_000_000) as i64)).unwrap()],
                2 | 3 if p.antall(isin) > 0 => vec![p.foer(&linje(Slag::Salg, isin, 1 + r.neste((p.antall(isin) / ANDEL) as u64) as i64, 1 + r.neste(1_000_000) as i64)).unwrap()],
                _ => p.verdsett(&PAPIRER.iter().filter(|i| p.antall(i) > 0).map(|i| (i.to_string(), r.neste(2_000_000) as i64)).collect()).unwrap(),
            };
            for h in &hendelser {
                t = t.utfoer(h).unwrap_or_else(|| panic!("frø {froe}, steg {steg}: modellen nektet {h:?}")).0;
            }
            assert_eq!(t.brutt_invariant(), None, "frø {froe}, steg {steg}");
            assert_eq!((t.bal.marked, t.bal.marked_ned), (p.kost(), p.nedskrevet()), "frø {froe}, steg {steg}");
            assert!(PAPIRER.iter().all(|i| p.nedskrevet_paa(i) <= p.partier().filter(|x| x.isin == *i).map(|x| x.kost).sum::<i64>()));
        }
    }
}

fn linje(slag: Slag, isin: &str, antall: i64, belop: i64) -> ekorn_core::megler::Meglerlinje {
    ekorn_core::megler::Meglerlinje { nr: 1, dato: "2026-03-01".into(), slag, verdipapir: "Selskap ASA".into(), isin: isin.into(), antall: antall * ANDEL, belop }
}
