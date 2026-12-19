//! Forslag til hvilket bilag en PDF hører til. Bodil foreslår, eieren bestemmer.

use std::fs;

use bodil_core::bilagsforslag::{belop_i, datoer_i, foreslaa, tekst_fra_pdf, Kandidat};
use bodil_core::kjerne;
use chrono::NaiveDate;

fn d(s: &str) -> NaiveDate {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
}

/// En liten, gyldig PDF med én side tekst, skrevet for hånd.
fn pdf(linjer: &[&str]) -> Vec<u8> {
    let innhold = format!("BT /F1 12 Tf 50 750 Td 14 TL {} ET", linjer.iter().map(|l| format!("({}) Tj T*", l.replace('\\', "\\\\").replace('(', "\\(").replace(')', "\\)"))).collect::<Vec<_>>().join(" "));
    let objekter = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>".to_string(),
        format!("<< /Length {} >>\nstream\n{innhold}\nendstream", innhold.len()),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".to_string(),
    ];
    let mut ut = b"%PDF-1.4\n".to_vec();
    let mut start = Vec::new();
    for (n, o) in objekter.iter().enumerate() {
        start.push(ut.len());
        ut.extend(format!("{} 0 obj\n{o}\nendobj\n", n + 1).bytes());
    }
    let xref = ut.len();
    ut.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objekter.len() + 1).bytes());
    for s in start {
        ut.extend(format!("{s:010} 00000 n \n").bytes());
    }
    ut.extend(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", objekter.len() + 1).bytes());
    ut
}

#[test]
fn beloep_og_datoer_leses_slik_norske_fakturaer_skriver_dem() {
    let t = "Faktura 1042  Fakturadato: 03.02.2025  Forfall 2025-02-17\nSum eks. mva 1 000,00\nMVA 25 % 250,00\nÅ betale NOK 1 250,00\nKontonr 1234.56.78901 Org.nr 987 654 321\nKr 12.500,50 og 99.90 og 400,-";
    assert_eq!(belop_i(t), [100_000, 25_000, 125_000, 1_250_050, 9_990, 40_000]);
    assert_eq!(datoer_i(t), [d("2025-02-03"), d("2025-02-17")]);
    assert!(belop_i("Telefon 22 33 44 55, ordre 20250203").is_empty());
    assert!(datoer_i("31.02.2025 og 2025-13-01").is_empty());
}

#[test]
fn ett_treff_paa_beloepet_med_fakturadato_foer_betalingen_er_et_forslag() {
    let k = [Kandidat { nr: 1, ore: 125_000, dato: d("2025-02-15") }, Kandidat { nr: 2, ore: 5_000, dato: d("2025-01-15") }, Kandidat { nr: 3, ore: 125_000, dato: d("2025-09-15") }];
    let f = foreslaa("Fakturadato 03.02.2025 Å betale 1 250,00", &k);
    assert_eq!(f.iter().map(|x| (x.nr, x.sikkert)).collect::<Vec<_>>(), [(1, true)]);
    // Uten dato i dokumentet kan to like beløp ikke skilles: begge vises, ingen er sikre.
    let f = foreslaa("Å betale 1 250,00", &k);
    assert_eq!(f.iter().map(|x| (x.nr, x.sikkert)).collect::<Vec<_>>(), [(1, false), (3, false)]);
    // Beløpet finnes ikke på noen linje: ingen forslag, og ingen gjetning på nærmeste beløp.
    assert!(foreslaa("Å betale 1 251,00 03.02.2025", &k).is_empty());
    // En faktura datert etter betalingen dokumenterer den ikke.
    assert!(foreslaa("Fakturadato 01.03.2025 Å betale 50,00", &k).is_empty());
}

#[test]
fn tekst_hentes_ut_av_en_pdf_og_en_fil_som_ikke_er_pdf_gir_en_forklaring() {
    let tekst = tekst_fra_pdf(&pdf(&["Faktura 1042", "Fakturadato 03.02.2025", "Sum 1 250,00"])).unwrap();
    assert!(tekst.contains("Faktura 1042") && belop_i(&tekst) == [125_000] && datoer_i(&tekst) == [d("2025-02-03")], "{tekst}");
    assert!(tekst_fra_pdf(b"ikke en pdf").unwrap_err().contains("PDF"));
    // En skannet side uten tekstlag har ingenting å lese.
    assert!(tekst_fra_pdf(&pdf(&[])).unwrap_err().contains("skann"));
}

#[test]
fn bodil_foreslaar_bilag_for_et_foert_aar_uten_aa_legge_ved_noe() {
    let t = tempfile::tempdir().unwrap();
    let rot = t.path();
    fs::create_dir(rot.join("2025")).unwrap();
    fs::write(rot.join("selskap.yaml"), include_str!("../../../selskap.example.yaml")).unwrap();
    fs::write(rot.join("2025/bankeksport.csv"), "dato,beskrivelse,belop\n2025-02-15,Regnskapsbyraa AS faktura 1042,-1250\n2025-03-01,Gebyr kontohold,-50\n").unwrap();
    // Svar til regningen står i bilagslista. Første valg uten felt er nok.
    while !kjerne::bilag(rot, 2025).unwrap().iter().any(|r| r.krav.gjelder.contains("1042")) {
        let s = kjerne::veiviser_naa(rot, 2025).unwrap().neste.expect("regningen skal kreve bilag");
        let valg = s.valg.iter().find(|v| v.felt.is_empty() && v.sperret.is_none() && !v.utenfor).unwrap_or_else(|| panic!("trenger felt: {}", s.id)).id.clone();
        if let kjerne::Svarutfall::Avvist(f) = kjerne::veiviser_svar(rot, 2025, &s, &valg, &[]).unwrap() {
            panic!("{}: {f}", s.id);
        }
    }
    let inn = rot.join("innboks");
    fs::create_dir(&inn).unwrap();
    fs::write(inn.join("faktura-1042.pdf"), pdf(&["Faktura 1042", "Fakturadato 03.02.2025", "A betale 1 250,00"])).unwrap();
    fs::write(inn.join("annet.pdf"), pdf(&["Kvittering 77,00 01.01.2025"])).unwrap();
    fs::write(inn.join("notat.txt"), "1 250,00").unwrap();
    let funn = kjerne::foreslaa_bilag(rot, 2025, &inn).unwrap();
    assert_eq!(funn.len(), 2, "bare PDF-er leses: {funn:?}");
    let f = funn.iter().find(|f| f.fil.ends_with("faktura-1042.pdf")).unwrap();
    assert_eq!(f.forslag.len(), 1, "{f:?}");
    assert!(f.forslag[0].sikkert && f.forslag[0].gjelder.contains("1042") && f.merknad.is_none(), "{f:?}");
    let annet = funn.iter().find(|f| f.fil.ends_with("annet.pdf")).unwrap();
    assert!(annet.forslag.is_empty() && annet.merknad.as_deref().is_some_and(|m| m.contains("77,00")), "{annet:?}");
    // Ingenting er lagt ved: det gjør eieren.
    assert!(kjerne::bilag(rot, 2025).unwrap().iter().all(|r| r.filer.is_empty()));
    assert!(!rot.join("2025/bilag").exists() || fs::read_dir(rot.join("2025/bilag")).unwrap().next().is_none());
}
