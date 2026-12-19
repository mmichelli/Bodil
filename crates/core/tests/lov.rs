//! Lovoppslaget skal gi samme tekst som det tidligere Python-skriptet ga for de samme filene.

use ekorn_core::lov;
use std::path::Path;

const HTML: &str = r##"<!DOCTYPE html><html><head><title>Lov om test (testloven)</title></head><body>
<dl><dt class="legacyID">Datokode</dt><dd class="legacyID">LOV-2000-01-01-1</dd><dt class="lastChangeInForce">Siste</dt><dd class="lastChangeInForce">2026-01-01</dd><dt class="refid">Ref</dt><dd class="refid"><a href="x">lov/2000-01-01-1</a></dd></dl>
<ul><li><a href="#p">§ 1-1. Innholdsfortegnelsen skal ikke med</a></li></ul>
<article class="legalArticle" data-name="§ 1-1"><h3>§ 1-1. Formål &amp; virkeområde</h3><article class="legalP">(1) Første   ledd.</article><article class="legalP">(2) Andre ledd:<ul><li data-name="a)">punkt a</li><li data-name="b)">punkt b</li></ul></article></article>
<article class="legalArticle" data-name="§ 1-2"><h3>§ 1-2. Annet</h3><article class="legalP">Selskapet kan &lt;ikke&gt; dele ut tilleggsutbytte.</article></article>
</body></html>"##;

#[test]
fn paragrafer_leses_med_ledd_og_listepunkter() {
    let l = lov::les(HTML);
    assert_eq!(l.tittel, "Lov om test (testloven)");
    assert_eq!(l.meta["refid"], "lov/2000-01-01-1");
    assert_eq!(l.paragrafer.len(), 2);
    assert_eq!(l.paragrafer[0].0, "§1-1");
    assert_eq!(l.paragrafer[0].1, "§ 1-1. Formål & virkeområde\n\n(1) Første ledd.\n\n(2) Andre ledd:\n a) punkt a\n b) punkt b");
    assert!(l.paragrafer[1].1.ends_with("Selskapet kan <ikke> dele ut tilleggsutbytte."));
}

#[test]
fn ukjent_lov_og_paragraf_gir_hjelp() {
    let t = tempfile::tempdir().unwrap();
    let e = lov::finn_lov(t.path(), "grunnloven").unwrap_err();
    assert!(e.contains("aksjeloven") && e.contains("asl"), "{e}");
    let e = lov::vis(t.path(), "asl", "8-1").unwrap_err();
    assert!(e.contains("ekorn lov --oppdater"), "{e}");
    assert_eq!(lov::mangler(t.path(), false).len(), 2);
}

#[test]
fn arkivet_pakkes_ut_uten_at_andre_filer_skrives() {
    let t = tempfile::tempdir().unwrap();
    let mut tarfil = tar::Builder::new(Vec::new());
    for (sti, innhold) in [("nl/nl-19970613-044.xml", HTML), ("nl/annen-lov.xml", "x"), ("../utenfor.xml", "x")] {
        let mut h = tar::Header::new_gnu();
        h.set_size(innhold.len() as u64);
        h.set_mode(0o644);
        let _ = h.set_path(sti).or_else(|_| { h.as_gnu_mut().unwrap().name[..sti.len()].copy_from_slice(sti.as_bytes()); Ok::<(), std::io::Error>(()) });
        h.set_cksum();
        tarfil.append(&h, innhold.as_bytes()).unwrap();
    }
    let mut bz = bzip2::write::BzEncoder::new(Vec::new(), bzip2::Compression::fast());
    std::io::Write::write_all(&mut bz, &tarfil.into_inner().unwrap()).unwrap();
    let arkiv = bz.finish().unwrap();
    assert_eq!(lov::pakk_ut(t.path(), "gjeldende-lover", &arkiv, "2026-12-18").unwrap(), 1);
    assert!(!t.path().join(".lovdata/gjeldende-lover/nl/annen-lov.xml").exists());
    assert!(!t.path().join(".lovdata/utenfor.xml").exists() && !t.path().join("utenfor.xml").exists());
    let ut = lov::vis(t.path(), "aksjeloven", "§ 1-1").unwrap();
    assert!(ut.starts_with("Lov om test (testloven)\nLOV-2000-01-01-1, siste endring i kraft 2026-01-01. Hentet fra Lovdata 2026-12-18.\nhttps://lovdata.no/lov/2000-01-01-1/§1-1\n\n§ 1-1."), "{ut}");
    assert!(lov::vis(t.path(), "asl", "1").unwrap_err().contains("Mente du §1-1, §1-2?"));
    let s = lov::sok(t.path(), "TILLEGGSUTBYTTE", Some("asl")).unwrap();
    assert!(s.contains("aksjeloven § 1-2. Annet") && s.ends_with("1 paragraf nevner «TILLEGGSUTBYTTE».\n"), "{s}");
}

/// Når de ekte filene er hentet (EKORN_LOVDATA peker på mappa over `.lovdata`), skal
/// utskriften være lik fasiten fra det tidligere skriptet.
#[test]
fn ekte_lovfiler_gir_samme_tekst_som_fasiten() {
    let (Ok(rot), Ok(fasit)) = (std::env::var("EKORN_LOVDATA"), std::env::var("EKORN_LOVFASIT")) else { return };
    for (l, p) in [("asl", "8-1"), ("asl", "5-16"), ("bokfl", "13"), ("bokff", "5-5-1"), ("bokff", "7-8"), ("sktl", "6-22"), ("sktl", "2-38"), ("rskl", "6-1"), ("sktfvl", "8-2")] {
        let vent = std::fs::read_to_string(Path::new(&fasit).join(format!("lov_{l}_{p}.txt"))).unwrap();
        assert_eq!(lov::vis(Path::new(&rot), l, p).unwrap(), vent, "{l} {p}");
    }
    assert_eq!(lov::sok(Path::new(&rot), "mellombalanse", None).unwrap(), std::fs::read_to_string(Path::new(&fasit).join("lov_sok.txt")).unwrap());
    assert_eq!(lov::liste(), std::fs::read_to_string(Path::new(&fasit).join("lov_liste.txt")).unwrap());
}

/// Størrelsen ble skrevet én gang per datasett, altså to ganger. Nå én gang, før nedlastingen.
#[test]
fn stoerrelsen_sies_en_gang_foer_nedlastingen() {
    let t = tempfile::tempdir().unwrap();
    let mut meldinger: Vec<String> = Vec::new();
    let mut hentet = Vec::new();
    let arkiv = |filer: &[&str]| {
        let mut tarfil = tar::Builder::new(Vec::new());
        for sti in filer {
            let mut h = tar::Header::new_gnu();
            h.set_size(HTML.len() as u64);
            h.set_mode(0o644);
            h.set_path(sti).unwrap();
            h.set_cksum();
            tarfil.append(&h, HTML.as_bytes()).unwrap();
        }
        let mut bz = bzip2::write::BzEncoder::new(Vec::new(), bzip2::Compression::fast());
        std::io::Write::write_all(&mut bz, &tarfil.into_inner().unwrap()).unwrap();
        bz.finish().unwrap()
    };
    lov::hent_med(t.path(), false, "2026-12-19", |m| meldinger.push(m.to_string()), |url| {
        hentet.push(url.to_string());
        let filer: Vec<&str> = lov::LOVER.iter().filter(|l| url.contains(l.2)).map(|l| l.3).collect();
        Ok(arkiv(&filer))
    })
    .unwrap();
    assert_eq!(hentet.len(), 2);
    assert_eq!(meldinger.iter().filter(|m| m.contains("100 MB")).count(), 1, "{meldinger:?}");
    assert!(meldinger[0].contains("100 MB"), "{meldinger:?}");
    // Når alt er hentet, lastes ingenting ned og ingenting sies.
    meldinger.clear();
    lov::hent_med(t.path(), false, "2026-12-19", |m| meldinger.push(m.to_string()), |_| panic!("skal ikke lastes ned")).unwrap();
    assert!(meldinger.is_empty());
}

#[test]
fn lovnavn_uten_norske_bokstaver_kjennes_igjen() {
    let t = tempfile::tempdir().unwrap();
    for navn in ["bokforingsforskriften", "bokfoeringsforskriften", "Bokforingsloven", "skatteforvaltningsloven"] {
        if let Err(e) = lov::finn_lov(t.path(), navn) {
            assert!(!e.contains("Kjenner ikke loven"), "{navn}: {e}");
        }
    }
    assert!(lov::finn_lov(t.path(), "bokforingsgreier").unwrap_err().contains("Kjenner ikke loven"));
}
