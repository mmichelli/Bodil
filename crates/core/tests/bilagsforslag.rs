//! Forslag til hvilket bilag en PDF hører til. Ekorn foreslår, eieren bestemmer.

use std::fs;

use ekorn_core::bilagsforslag::{belop_i, datoer_i, foreslaa, tekst_fra_pdf, Kandidat, Styrke};
use ekorn_core::kjerne;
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

fn k(nr: usize, kr: i64, dato: &str, tekst: &str) -> Kandidat {
    Kandidat { nr, ore: kr * 100, dato: d(dato), tekst: tekst.to_string() }
}

fn treff(tekst: &str, kandidater: &[Kandidat]) -> Vec<(usize, Styrke)> {
    foreslaa(tekst, kandidater).iter().map(|f| (f.nr, f.styrke)).collect()
}

#[test]
fn sikkert_krever_beloep_dato_og_navnet_paa_den_som_fikk_pengene() {
    let kand = [k(1, 1250, "2025-02-15", "Regnskapsbyraa AS faktura 1042"), k(2, 50, "2025-01-15", "Gebyr"), k(3, 1250, "2025-09-15", "Advokat Hansen AS")];
    assert_eq!(treff("Regnskapsbyraa AS Fakturadato 03.02.2025 Å betale 1 250,00", &kand), [(1, Styrke::Sikkert)]);
    // Samme beløp, men fakturaen er fra en annen: det er ikke sikkert, og den riktige linja vises først.
    assert_eq!(treff("Advokat Hansen AS Fakturadato 03.02.2025 Å betale 1 250,00", &kand), [(1, Styrke::Mulig)]);
    assert_eq!(treff("ADVOKAT HANSEN AS Fakturadato 01.09.2025 Å betale 1 250,00", &kand), [(3, Styrke::Sikkert)]);
    // Uten dato i dokumentet kan to like beløp ikke skilles: begge vises, ingen er sikre.
    assert_eq!(treff("Å betale 1 250,00", &kand), [(1, Styrke::Mulig), (3, Styrke::Mulig)]);
    // Beløpet finnes ikke på noen linje: ingen forslag, og ingen gjetning på nærmeste beløp.
    assert!(treff("Å betale 1 251,00 03.02.2025", &kand).is_empty());
    // Beløpet stemmer, men fakturaen er datert etter betalingen: det sies, og er ikke et forslag å stole på.
    assert_eq!(treff("Gebyr Fakturadato 01.03.2025 Å betale 50,00", &kand), [(2, Styrke::DatoPasserIkke)]);
}

/// Et felles ord, et sted eller en del av et lengre ord er ikke navnet på den som fikk pengene.
#[test]
fn et_ord_som_bare_ligner_paa_navnet_gir_ikke_et_sikkert_treff() {
    for (tekst, bank, kr) in [
        ("Stroemleverandoeren AS\nFakturadato 10.03.2025\nFakturagebyr 49,00\nÅ betale 990,00", "Gebyr Regnskapsbyraaet Nord", 990),
        ("Stroemleverandoeren AS\nFakturadato 10.03.2025\nGebyr 49,00\nÅ betale 990,00", "Gebyr Regnskapsbyraaet", 990),
        ("Fagforlaget AS 10.03.2025 Bokhandelen Sum 500,00", "Hand Made Bok", 500),
        ("Roerlegger Olsen, 3916 Porsgrunn 10.03.2025 Sum 1 200,00", "Advokat Hansen Porsgrunn", 1200),
        ("Roerlegger Olsen, Havnegata 1, N-3916 PORSGRUNN 10.03.2025 Sum 1 200,00", "Advokat Hansen Porsgrunn", 1200),
        ("Regnskap Vest AS 10.03.2025 Sum 1 200,00", "Regnskap Nord AS", 1200),
    ] {
        assert_eq!(treff(tekst, &[k(1, kr, "2025-03-20", bank)]), [(1, Styrke::Mulig)], "{bank}");
    }
    // Navnet selv holder, også når banken har kuttet det, og når stedet er en del av navnet.
    for (tekst, bank) in [
        ("Revisor Berg AS 10.03.2025 Sum 5 000,00", "REVISOR BERG AS"),
        ("Regnskapsbyraaet Nord AS 10.03.2025 Sum 5 000,00", "Regnskapsbyra"),
        ("Porsgrunn Revisjon AS, 3916 Porsgrunn 10.03.2025 Sum 5 000,00", "Porsgrunn Revisjon"),
    ] {
        assert_eq!(treff(tekst, &[k(1, 5000, "2025-03-20", bank)]), [(1, Styrke::Sikkert)], "{bank}");
    }
}

/// Fjerde runde brukertester: sikre treff som var feil.
#[test]
fn en_varelinje_en_kreditnota_eller_et_siffer_foran_er_aldri_et_sikkert_treff() {
    let kand = [k(8, 2400, "2025-05-20", "Revisor Berg AS"), k(9, 625, "2025-05-20", "Storkjop AS")];
    // 2 400,00 er en varelinje. Fakturaen er på 4 015,00.
    assert_eq!(treff("Revisor Berg AS 02.05.2025 Vare 2 400,00 Frakt 1 615,00 Å betale 4 015,00", &kand), [(8, Styrke::Mulig)]);
    assert_eq!(treff("Kreditnota Revisor Berg AS 02.05.2025 Til gode -2 400,00", &kand), [(8, Styrke::Mulig)]);
    // «antall 1 625,00»: tallet kan være 625,00 med antallet 1 foran. Det er et mulig treff, ikke sikkert.
    assert_eq!(treff("Storkjop AS 02.05.2025 antall 1 625,00", &kand), [(9, Styrke::Mulig)]);
    assert_eq!(treff("Storkjop AS 02.05.2025 Å betale 625,00", &kand), [(9, Styrke::Sikkert)]);
}

#[test]
fn beloep_rett_etter_tekst_og_datoer_skrevet_paa_andre_maater_leses() {
    // Slik teksten kommer ut av en tabell i en PDF: uten mellomrom mellom cellene.
    assert_eq!(belop_i("Å betale1.250,00"), [125_000]);
    assert_eq!(belop_i("Totalt å betale1 250,00 Sum1250,00"), [125_000, 125_000]);
    assert_eq!(datoer_i("3. oktober 2025, 03/10/2025 og 03.10.25"), [d("2025-10-03"), d("2025-10-03"), d("2025-10-03")]);
    assert!(datoer_i("1. etasje 2025 og 12/2025").is_empty());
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
fn ekorn_foreslaar_bilag_for_et_foert_aar_uten_aa_legge_ved_noe() {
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
    fs::write(inn.join("faktura-1042.pdf"), pdf(&["Regnskapsbyraa AS", "Faktura 1042", "Fakturadato 03.02.2025", "A betale 1 250,00"])).unwrap();
    fs::write(inn.join("annet.pdf"), pdf(&["Kvittering 77,00 01.01.2025"])).unwrap();
    fs::write(inn.join("notat.txt"), "1 250,00").unwrap();
    let ehf = include_str!("data/ehf/faktura.xml").replace("2027-01-20", "2025-02-03").replace("2027-02-03", "2025-02-17").replace("6250.00", "1250.00").replace("Tallknuser Regnskap AS", "Regnskapsbyraa AS");
    // Kjøperen i eksempelselskapet er 123456789.
    fs::write(inn.join("ehf-1042.xml"), ehf.replace("915429882", "123456789")).unwrap();
    // En EHF til et annet selskap: forslaget står, men det sies.
    fs::write(inn.join("ehf-feil-kjoper.xml"), &ehf).unwrap();
    let funn = kjerne::foreslaa_bilag(rot, 2025, &inn).unwrap();
    assert_eq!(funn.len(), 4, "PDF-er og EHF-er leses, ikke annet: {funn:?}");
    let e = funn.iter().find(|f| f.fil.ends_with("ehf-1042.xml")).unwrap();
    assert!(e.forslag.len() == 1 && e.forslag[0].styrke == Styrke::Sikkert, "{e:?}");
    assert!(e.merknad.as_deref().is_some_and(|m| m.contains("Elektronisk faktura") && m.contains("Regnskapsbyraa AS")), "{e:?}");
    let feil = funn.iter().find(|f| f.fil.ends_with("ehf-feil-kjoper.xml")).unwrap();
    assert!(feil.merknad.as_deref().is_some_and(|m| m.contains("915429882")), "{feil:?}");
    let f = funn.iter().find(|f| f.fil.ends_with("faktura-1042.pdf")).unwrap();
    assert_eq!(f.forslag.len(), 1, "{f:?}");
    assert!(f.forslag[0].styrke == Styrke::Sikkert && f.forslag[0].gjelder.contains("1042") && f.merknad.is_none(), "{f:?}");
    let annet = funn.iter().find(|f| f.fil.ends_with("annet.pdf")).unwrap();
    assert!(annet.forslag.is_empty() && annet.merknad.as_deref().is_some_and(|m| m.contains("77,00")), "{annet:?}");
    // Ingenting er lagt ved: det gjør eieren.
    assert!(kjerne::bilag(rot, 2025).unwrap().iter().all(|r| r.filer.is_empty()));
    assert!(!rot.join("2025/bilag").exists() || fs::read_dir(rot.join("2025/bilag")).unwrap().next().is_none());
}

/// En PDF med lister inni lister, tusenvis av nivåer dypt, tømte stabelen og stoppet Ekorn
/// (RUSTSEC-2026-0187). Faller biblioteket tilbake, stopper hele testprogrammet her.
#[test]
fn en_pdf_med_dypt_nestede_lister_stopper_ikke_ekorn() {
    for dybde in [10_000, 200_000] {
        let mut b = pdf(&["Faktura"]);
        // I traileren, som står etter innholdslista: ellers er fila bare ødelagt, og avvises før listene leses.
        let trailer = b"trailer\n<< ";
        let i = b.windows(trailer.len()).position(|v| v == trailer).unwrap() + trailer.len();
        let nestet = format!("/X {}{} ", "[".repeat(dybde), "]".repeat(dybde));
        b.splice(i..i, nestet.bytes());
        let _ = tekst_fra_pdf(&b);
    }
}
