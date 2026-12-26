//! Årsregnskapet mot Brønnøysunds eget skjema (skjema/aarsregnskap/). Alt Ekorn skriver skal
//! finnes der det står, i skjemaets rekkefølge, med skjemaets orid, og det påkrevde skal
//! være med.

use std::path::{Path, PathBuf};

use ekorn_core::innsending::{aarsregnskap, config};
use serde_json::Value;

fn rot() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn skjema(navn: &str) -> Value {
    let fil = rot().join("skjema/aarsregnskap").join(navn);
    serde_json::from_str(&std::fs::read_to_string(&fil).unwrap_or_else(|e| panic!("{}: {e}", fil.display()))).unwrap()
}

/// Typen etter `#/$defs/`.
fn type_i<'a>(spes: &'a Value) -> Option<&'a str> {
    spes.get("$ref").or_else(|| spes.get("items").and_then(|i| i.get("$ref"))).and_then(Value::as_str).map(|r| r.trim_start_matches("#/$defs/"))
}

/// Egenskapene til en type i skjemaets rekkefølge, og navnene som er påkrevd.
fn egenskaper<'a>(defs: &'a Value, navn: &str) -> (Vec<(&'a str, &'a Value)>, Vec<&'a str>) {
    let t = &defs[navn];
    let blokker: Vec<&Value> = std::iter::once(t).chain(t.get("allOf").and_then(Value::as_array).into_iter().flatten()).collect();
    let mut alle = Vec::new();
    let mut krav = Vec::new();
    for b in blokker {
        alle.extend(b.get("properties").and_then(Value::as_object).into_iter().flatten().map(|(k, v)| (k.as_str(), v)));
        krav.extend(b.get("required").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str));
    }
    (alle, krav)
}

fn er_attributt(spes: &Value) -> bool {
    spes.get("@xsdAttribute").and_then(Value::as_bool).unwrap_or(false)
}

fn sjekk_element(n: roxmltree::Node, type_navn: &str, defs: &Value, sti: &str, feil: &mut Vec<String>) {
    let (alle, krav) = egenskaper(defs, type_navn);
    for a in n.attributes() {
        // Altinn legger selv en rad-id på rader som kan gjentas. Den står ikke i skjemaet.
        if a.name() == "altinnRowId" {
            continue;
        }
        match alle.iter().find(|(k, s)| *k == a.name() && er_attributt(s)) {
            None => feil.push(format!("{sti}: attributtet {} finnes ikke i skjemaet", a.name())),
            Some((_, s)) => {
                if let Some(fast) = s.get("const").and_then(Value::as_str).filter(|fast| *fast != a.value()) {
                    feil.push(format!("{sti}: {}=\"{}\", skjemaet har \"{fast}\"", a.name(), a.value()));
                }
            }
        }
    }
    for (k, s) in &alle {
        if er_attributt(s) && krav.contains(k) && n.attribute(*k).is_none() {
            feil.push(format!("{sti}: attributtet {k} mangler"));
        }
    }
    let barn: Vec<roxmltree::Node> = n.children().filter(|b| b.is_element()).collect();
    let elementer: Vec<(&str, &Value)> = alle.iter().filter(|(k, s)| !er_attributt(s) && *k != "value").copied().collect();
    if alle.iter().any(|(k, _)| *k == "value") || elementer.is_empty() {
        // Et felt med en verdi: tekst, og ingen elementer under.
        if !barn.is_empty() {
            feil.push(format!("{sti}: har elementer under seg, men er et felt med en verdi"));
        }
        if let Some((_, s)) = alle.iter().find(|(k, _)| *k == "value") {
            let verdi = n.text().unwrap_or("");
            let heltall = type_i(s).map(|t| &defs[t]).is_some_and(|t| t.get("type").and_then(Value::as_str) == Some("integer"));
            if heltall && verdi.parse::<i64>().is_err() {
                feil.push(format!("{sti}: «{verdi}» er ikke et helt tall"));
            }
        }
        return;
    }
    let mut forrige = 0;
    let mut sett: Vec<&str> = Vec::new();
    for b in &barn {
        let navn = b.tag_name().name();
        let Some(plass) = elementer.iter().position(|(k, _)| *k == navn) else {
            feil.push(format!("{sti}: elementet {navn} finnes ikke her i skjemaet"));
            continue;
        };
        let spes = elementer[plass].1;
        if plass < forrige {
            feil.push(format!("{sti}: {navn} står etter {}, skjemaet har det foran", elementer[forrige].0));
        }
        forrige = forrige.max(plass);
        let kan_gjentas = spes.get("type").and_then(Value::as_str) == Some("array");
        if sett.contains(&navn) && !kan_gjentas {
            feil.push(format!("{sti}: {navn} står flere ganger, men kan bare stå én gang"));
        }
        sett.push(navn);
        if let Some(t) = type_i(spes) {
            sjekk_element(*b, t, defs, &format!("{sti}/{navn}"), feil);
        }
    }
    for k in krav {
        if elementer.iter().any(|(e, _)| *e == k) && !sett.contains(&k) {
            feil.push(format!("{sti}: elementet {k} mangler"));
        }
    }
}

/// Alt som er galt med dokumentet etter skjemaet. Tom liste betyr at det følger skjemaet.
fn avvik(xml: &str, skjema: &Value) -> Vec<String> {
    let dok = roxmltree::Document::parse(xml).unwrap();
    let rot = dok.root_element();
    let mut feil = Vec::new();
    let navnerom = skjema["@xsdSchemaAttributes"]["TargetNamespace"].as_str().unwrap();
    if rot.tag_name().name() != skjema["@xsdRootElement"].as_str().unwrap() || rot.tag_name().namespace() != Some(navnerom) {
        feil.push(format!("roten er {:?}", rot.tag_name()));
    }
    sjekk_element(rot, type_i(&skjema["oneOf"][0]).unwrap(), &skjema["$defs"], "melding", &mut feil);
    feil
}

fn configer() -> Vec<(String, String)> {
    let mappe = rot().join("tests/fixtures");
    let mut ut: Vec<(String, String)> = std::fs::read_dir(&mappe)
        .unwrap()
        .filter_map(|f| f.unwrap().file_name().to_str().filter(|n| n.starts_with("config.") && n.ends_with(".yaml")).map(str::to_string))
        .map(|n| (n.clone(), std::fs::read_to_string(mappe.join(&n)).unwrap()))
        .collect();
    ut.sort();
    ut
}

fn filer(yaml: &str) -> Vec<(String, String)> {
    let r = config::les_aarsregnskap(yaml).unwrap();
    let mut n = 0;
    aarsregnskap::bygg_filer(&r, "2027-01-02", &mut || {
        n += 1;
        format!("rad-{n}")
    })
}

fn xml<'a>(filer: &'a [(String, String)], slutt: &str) -> &'a str {
    &filer.iter().find(|(navn, _)| navn.ends_with(slutt)).unwrap().1
}

#[test]
fn alt_ekorn_skriver_foelger_broennoeysunds_skjema() {
    let (hoved, under) = (skjema("RR0002H_M.schema.json"), skjema("RR0002U_M.schema.json"));
    let configer = configer();
    assert!(configer.len() >= 9, "{} configer", configer.len());
    for (navn, yaml) in &configer {
        let f = filer(yaml);
        assert_eq!(avvik(xml(&f, "_hovedskjema.xml"), &hoved), Vec::<String>::new(), "{navn}, hovedskjema");
        assert_eq!(avvik(xml(&f, "_underskjema.xml"), &under), Vec::<String>::new(), "{navn}, underskjema");
    }
}

/// Kontrollen over er ikke tom: den ser feil orid, feil rekkefølge, ukjente elementer, et
/// element som står to ganger, og en påkrevd attributt som mangler.
#[test]
fn kontrollen_mot_skjemaet_ser_feilene() {
    let under = skjema("RR0002U_M.schema.json");
    let (_, yaml) = configer().into_iter().find(|(n, _)| n == "config.golden.yaml").unwrap();
    let f = filer(&yaml);
    let god = xml(&f, "_underskjema.xml");
    assert_eq!(avvik(god, &under), Vec::<String>::new());
    let galt = |fra: &str, til: &str| {
        assert!(god.contains(fra), "{fra} står ikke i dokumentet");
        avvik(&god.replacen(fra, til, 1), &under).join("\n")
    };
    assert!(galt(r#"<aarets orid="219">"#, r#"<aarets orid="218">"#).contains(r#"orid="218", skjemaet har "219""#));
    assert!(galt(r#"<sumEiendeler><aarets orid="219">"#, r#"<sumEiendeler><fjoraarets orid="7127">0</fjoraarets><aarets orid="219">"#).contains("aarets står etter fjoraarets, skjemaet har det foran"));
    assert!(galt("<sumEiendeler>", "<sumAlt>1</sumAlt><sumEiendeler>").contains("elementet sumAlt finnes ikke her"));
    assert!(galt("<sumEiendeler>", "<sumEiendeler><aarets orid=\"219\">1</aarets></sumEiendeler><sumEiendeler>").contains("kan bare stå én gang"));
    assert!(galt(" versjon=\"1.1\"", "").contains("attributtet versjon mangler"));
    assert!(galt(r#"<aarets orid="219">"#, r#"<aarets orid="219">x"#).contains("ikke et helt tall"));
}

/// Renter Ekorn fører er renter til banken eller til en långiver: «Annen rentekostnad».
/// Linjen foran i skjemaet er «Rentekostnad til foretak i samme konsern».
#[test]
fn rentekostnadene_staar_som_annen_rentekostnad() {
    let (_, yaml) = configer().into_iter().find(|(n, _)| n == "config.golden.yaml").unwrap();
    let yaml = yaml.replacen("  rentekostnader: 0", "  rentekostnader: 250", 1);
    let r = config::les_aarsregnskap(&yaml).unwrap();
    assert_eq!(r.resultat.rentekostnader, 250.0);
    let under = aarsregnskap::underskjema(&r.i_hele_kroner(), &mut || "rad".to_string());
    assert!(under.contains(r#"<annenRentekostnad><aarets orid="2216">250</aarets><fjoraarets orid="7039">"#), "{under}");
    assert!(!under.contains("<rentekostnad>"), "{under}");
    assert_eq!(avvik(&under, &skjema("RR0002U_M.schema.json")), Vec::<String>::new());
}
