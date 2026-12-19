//! Innsendingen mot opptak av svarene fra Maskinporten, Skatteetaten og Altinn.
//! Ingen test går ut på nettet.

use ekorn_core::sending::{self, altinn, maskinporten, skd, Foresporsel, Klient, Miljo, Svar, Transport};

/// Spiller av svar i rekkefølge og husker hva som ble sendt.
#[derive(Default)]
struct Opptak {
    svar: Vec<Result<Svar, String>>,
    sendt: Vec<Foresporsel>,
}

impl Opptak {
    fn ny(svar: Vec<(u16, &str)>) -> Self {
        Opptak { svar: svar.into_iter().rev().map(|(s, k)| Ok(Svar { status: s, kropp: k.as_bytes().to_vec() })).collect(), sendt: Vec::new() }
    }
}

impl Transport for Opptak {
    fn send(&mut self, f: &Foresporsel) -> Result<Svar, String> {
        self.sendt.push(f.clone());
        self.svar.pop().unwrap_or_else(|| panic!("uventet kall: {} {}", f.metode, f.url))
    }
}

fn hode<'a>(f: &'a Foresporsel, navn: &str) -> Option<&'a str> {
    f.hoder.iter().find(|(n, _)| n.eq_ignore_ascii_case(navn)).map(|(_, v)| v.as_str())
}

fn b64(s: &str) -> Vec<u8> {
    use base64::Engine;
    base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(s).unwrap()
}

fn noekkel() -> maskinporten::Noekkelpar {
    maskinporten::ny_noekkel(2048).unwrap()
}

#[test]
fn jwt_til_maskinporten_har_riktige_krav_og_gyldig_signatur() {
    let n = noekkel();
    let klient = maskinporten::Klientdata { klient_id: "min-klient".into(), kid: "min-kid".into(), privat_pem: n.privat_pem.clone() };
    let jwt = maskinporten::lag_jwt(&klient, Miljo::Test, "skatteetaten:innrapporteringaksjonaerregisteroppgave", Some("123456789"), 1_800_000_000, "jti-1").unwrap();
    let deler: Vec<&str> = jwt.split('.').collect();
    assert_eq!(deler.len(), 3);
    let hode: serde_json::Value = serde_json::from_slice(&b64(deler[0])).unwrap();
    assert_eq!(hode["alg"], "RS256");
    assert_eq!(hode["kid"], "min-kid");
    let krav: serde_json::Value = serde_json::from_slice(&b64(deler[1])).unwrap();
    assert_eq!(krav["iss"], "min-klient");
    assert_eq!(krav["aud"], "https://test.maskinporten.no/");
    assert_eq!(krav["scope"], "skatteetaten:innrapporteringaksjonaerregisteroppgave");
    assert_eq!(krav["iat"], 1_800_000_000u64);
    assert_eq!(krav["exp"], 1_800_000_119u64, "Maskinporten godtar høyst 120 sekunder");
    assert_eq!(krav["jti"], "jti-1");
    assert_eq!(krav["authorization_details"][0]["type"], "urn:altinn:systemuser");
    assert_eq!(krav["authorization_details"][0]["systemuser_org"]["ID"], "0192:123456789");
    assert!(maskinporten::signatur_stemmer(&jwt, &n.offentlig_pem).unwrap());
    // En endret nyttelast skal ikke bestå.
    let forfalsket = format!("{}.{}.{}", deler[0], deler[1].replacen('e', "f", 1), deler[2]);
    assert!(!maskinporten::signatur_stemmer(&forfalsket, &n.offentlig_pem).unwrap_or(false));
    // Uten organisasjon: ingen systembruker i kravet.
    let uten = maskinporten::lag_jwt(&klient, Miljo::Prod, "x", None, 1, "j").unwrap();
    let krav: serde_json::Value = serde_json::from_slice(&b64(uten.split('.').nth(1).unwrap())).unwrap();
    assert!(krav.get("authorization_details").is_none());
    assert_eq!(krav["aud"], "https://maskinporten.no/");
}

#[test]
fn noekkelen_vises_aldri_i_debug_eller_feil() {
    let n = noekkel();
    let klient = maskinporten::Klientdata { klient_id: "k".into(), kid: "kid".into(), privat_pem: n.privat_pem.clone() };
    let d = format!("{klient:?} {n:?}");
    assert!(!d.contains("PRIVATE KEY") && !d.contains(&n.privat_pem[40..80]), "{d}");
    let daarlig = maskinporten::Klientdata { klient_id: "k".into(), kid: "kid".into(), privat_pem: "-----BEGIN PRIVATE KEY-----\nikke en nøkkel\n-----END PRIVATE KEY-----".into() };
    let e = maskinporten::lag_jwt(&daarlig, Miljo::Test, "x", None, 1, "j").unwrap_err();
    assert!(!e.contains("ikke en nøkkel"), "{e}");
}

#[test]
fn token_hentes_og_veksles_og_avslag_forklares() {
    let n = noekkel();
    let kd = maskinporten::Klientdata { klient_id: "k".into(), kid: "kid".into(), privat_pem: n.privat_pem };
    let mut t = Opptak::ny(vec![(200, r#"{"access_token":"mp-token","token_type":"Bearer","expires_in":120,"scope":"x"}"#), (200, "\"altinn-token\"")]);
    let mut k = Klient::ny(&mut t, Miljo::Test);
    let mp = maskinporten::hent_token(&mut k, &kd, "altinn:instances.read altinn:instances.write", Some("123456789")).unwrap();
    assert_eq!(mp, "mp-token");
    assert_eq!(maskinporten::veksle_til_altinn(&mut k, &mp).unwrap(), "altinn-token");
    let journal = k.journal.clone();
    assert_eq!(t.sendt[0].url, "https://test.maskinporten.no/token");
    assert_eq!(hode(&t.sendt[0], "content-type"), Some("application/x-www-form-urlencoded"));
    let kropp = String::from_utf8(t.sendt[0].kropp.clone()).unwrap();
    assert!(kropp.starts_with("grant_type=urn%3Aietf%3Aparams%3Aoauth%3Agrant-type%3Ajwt-bearer&assertion="), "{kropp}");
    assert_eq!(t.sendt[1].url, "https://platform.tt02.altinn.no/authentication/api/v1/exchange/maskinporten");
    assert_eq!(hode(&t.sendt[1], "authorization"), Some("Bearer mp-token"));
    // Journalen sier hva som skjedde, uten token eller nøkkel.
    assert_eq!(journal.len(), 2);
    let tekst = journal.iter().map(|j| j.linje()).collect::<Vec<_>>().join("\n");
    assert!(tekst.contains("Maskinporten") && tekst.contains("200") && !tekst.contains("mp-token") && !tekst.contains("assertion"), "{tekst}");

    let mut t = Opptak::ny(vec![(400, r#"{"error":"invalid_grant","error_description":"Invalid assertion. Client authentication failed. Invalid JWT signature. (trace_id: abc)"}"#)]);
    let mut k = Klient::ny(&mut t, Miljo::Test);
    let e = maskinporten::hent_token(&mut k, &kd, "x", None).unwrap_err();
    let m = e.melding();
    assert!(m.contains("Maskinporten") && m.contains("invalid_grant") && m.contains("nøkkelen"), "{m}");
    assert!(m.contains("Ingenting er sendt"), "{m}");
}

#[test]
fn aksjonaerregisteroppgaven_sendes_i_tre_steg_med_ny_noekkel_per_kall() {
    // Svarene er eksemplene fra Skatteetatens API-dokumentasjon.
    let mut t = Opptak::ny(vec![
        (200, r#"{"hovedskjemaid": "0193de1a-d956-739e-980e-ab57ae7de73c"}"#),
        (200, ""),
        (200, ""),
        (200, r#"{"oppgavegiversLeveranseReferanse": "0193de1a-d956-739e-980e-ab57ae7de73c","dialogId": "0193d51a-ec30-7d58-b727-6ce65964d3d4","forsendelseId": "0193de1b-0483-740a-9e0b-f60a2d519638"}"#),
    ]);
    let mut k = Klient::ny(&mut t, Miljo::Test);
    let kv = skd::send_aksjonaerregister(&mut k, "mp", 2025, "<Skjema>H</Skjema>", &["<Skjema>U1</Skjema>".to_string(), "<Skjema>U2 24847799354</Skjema>".to_string()]).unwrap();
    assert_eq!(kv.forsendelse_id, "0193de1b-0483-740a-9e0b-f60a2d519638");
    assert_eq!(kv.dialog_id.as_deref(), Some("0193d51a-ec30-7d58-b727-6ce65964d3d4"));
    let journal = k.journal.clone();
    let url: Vec<&str> = t.sendt.iter().map(|f| f.url.as_str()).collect();
    assert_eq!(url, [
        "https://api-test.sits.no/api/aksjonaerregister/v1/2025/1086H",
        "https://api-test.sits.no/api/aksjonaerregister/v1/2025/0193de1a-d956-739e-980e-ab57ae7de73c/1086U",
        "https://api-test.sits.no/api/aksjonaerregister/v1/2025/0193de1a-d956-739e-980e-ab57ae7de73c/1086U",
        "https://api-test.sits.no/api/aksjonaerregister/v1/2025/0193de1a-d956-739e-980e-ab57ae7de73c/bekreft?antall_underskjema=2",
    ]);
    let noekler: std::collections::BTreeSet<&str> = t.sendt.iter().map(|f| hode(f, "idempotencyKey").expect("idempotencyKey er påkrevd")).collect();
    assert_eq!(noekler.len(), 4, "hvert kall skal ha sin egen idempotencyKey");
    assert!(t.sendt.iter().all(|f| f.metode == "POST" && hode(f, "authorization") == Some("Bearer mp")));
    assert_eq!(hode(&t.sendt[0], "content-type"), Some("application/xml"));
    // Fødselsnummer står i det som sendes, men aldri i journalen.
    assert!(!journal.iter().any(|j| j.linje().contains("24847799354")));
    assert_eq!(journal.len(), 4);
}

#[test]
fn begge_skrivemaater_av_hovedskjema_id_godtas_og_manglende_id_stopper() {
    let mut t = Opptak::ny(vec![(200, r#"{"hovedskjemaId": "abc"}"#), (200, r#"{"forsendelseId":"f"}"#)]);
    let mut k = Klient::ny(&mut t, Miljo::Prod);
    assert_eq!(skd::send_aksjonaerregister(&mut k, "mp", 2025, "<a/>", &[]).unwrap().forsendelse_id, "f");
    assert!(t.sendt[0].url.starts_with("https://api.skatteetaten.no/api/aksjonaerregister/v1/2025/"));

    let mut t = Opptak::ny(vec![(200, r#"{"noe":"annet"}"#)]);
    let mut k = Klient::ny(&mut t, Miljo::Test);
    let e = skd::send_aksjonaerregister(&mut k, "mp", 2025, "<a/>", &["<u/>".to_string()]).unwrap_err();
    assert!(e.melding().contains("hovedskjema") && t.sendt.len() == 1, "ingen underskjema skal sendes uten id");
}

#[test]
fn feil_midt_i_innsendingen_sier_hvor_langt_den_kom() {
    let mut t = Opptak::ny(vec![(200, r#"{"hovedskjemaid":"h1"}"#), (200, ""), (400, r#"{"kode":"AKSJ-012","melding":"Ugyldig fødselsnummer 24847799354 i underskjema","korrelasjonsid":"k-1"}"#)]);
    let mut k = Klient::ny(&mut t, Miljo::Test);
    let e = skd::send_aksjonaerregister(&mut k, "mp", 2025, "<a/>", &["<u/>".into(), "<u/>".into(), "<u/>".into()]).unwrap_err();
    let m = e.melding();
    assert!(m.contains("underskjema 2 av 3") && m.contains("HTTP 400") && m.contains("AKSJ-012") && m.contains("k-1"), "{m}");
    assert!(m.contains("ikke bekreftet"), "eieren må få vite at oppgaven ikke er levert: {m}");
    assert!(!m.contains("24847799354"), "fødselsnummer fra svaret skal ikke vises: {m}");
    assert_eq!(t.sendt.len(), 3, "det tredje underskjemaet og bekreftelsen sendes ikke");
}

#[test]
fn nettverksfeil_er_ikke_et_avslag() {
    let mut t = Opptak { svar: vec![Err("timed out".into())], sendt: Vec::new() };
    let mut k = Klient::ny(&mut t, Miljo::Test);
    let e = skd::send_aksjonaerregister(&mut k, "mp", 2025, "<a/>", &[]).unwrap_err();
    let m = e.melding();
    assert!(m.contains("fikk ikke svar") && m.contains("ikke sikkert"), "{m}");
    assert_eq!(e.status, None);
}

#[test]
fn aarsregnskapet_legges_i_altinn_og_venter_paa_signering() {
    let instans = r#"{"id":"50012345/abcd-1","data":[{"id":"d-hoved","dataType":"Hovedskjema"},{"id":"d-under","dataType":"Underskjema"}]}"#;
    let mut t = Opptak::ny(vec![(201, instans), (200, "{}"), (200, "{}"), (200, "{}")]);
    let mut k = Klient::ny(&mut t, Miljo::Test);
    let lenke = altinn::send_aarsregnskap(&mut k, "altinn", "123456789", "<melding>H</melding>", "<melding>U</melding>", None).unwrap();
    assert_eq!(lenke, "https://af.tt02.altinn.no/inbox");
    let base = "https://brg.apps.tt02.altinn.no/brg/aarsregnskap-vanlig-202406/instances";
    assert_eq!((t.sendt[0].metode.as_str(), t.sendt[0].url.as_str()), ("POST", base));
    assert_eq!(String::from_utf8(t.sendt[0].kropp.clone()).unwrap(), r#"{"instanceOwner":{"organisationNumber":"123456789"}}"#);
    assert_eq!((t.sendt[1].metode.as_str(), t.sendt[1].url.clone()), ("PUT", format!("{base}/50012345/abcd-1/data/d-hoved")));
    assert_eq!((t.sendt[2].metode.as_str(), t.sendt[2].url.clone()), ("PUT", format!("{base}/50012345/abcd-1/data/d-under")));
    assert_eq!((t.sendt[3].metode.as_str(), t.sendt[3].url.clone()), ("PUT", format!("{base}/50012345/abcd-1/process/next")));
    assert_eq!(hode(&t.sendt[1], "content-type"), Some("application/xml"));

    // Mangler instansen et dataelement, lastes ingenting opp.
    let mut t = Opptak::ny(vec![(201, r#"{"id":"1/2","data":[{"id":"x","dataType":"Hovedskjema"}]}"#), (200, "{}")]);
    let mut k = Klient::ny(&mut t, Miljo::Test);
    let e = altinn::send_aarsregnskap(&mut k, "a", "123456789", "<h/>", "<u/>", None).unwrap_err();
    assert!(e.melding().contains("Underskjema") && e.melding().contains("ikke signert"), "{}", e.melding());

    // 403: systembrukeren mangler rettigheten.
    let mut t = Opptak::ny(vec![(403, r#"{"title":"Forbidden","detail":"AUTH-00001"}"#)]);
    let mut k = Klient::ny(&mut t, Miljo::Prod);
    let e = altinn::send_aarsregnskap(&mut k, "a", "123456789", "<h/>", "<u/>", None).unwrap_err();
    assert!(e.melding().contains("Altinn") && e.melding().contains("HTTP 403") && e.melding().contains("tilgang"), "{}", e.melding());
    let _ = sending::NETTVERK;
}

/// Uavhengig kontroll: OpenSSL skal godta signaturen (kjøres når EKORN_OPENSSL=1).
#[test]
fn openssl_godtar_signaturen() {
    if std::env::var("EKORN_OPENSSL").is_err() {
        return;
    }
    let n = noekkel();
    let klient = maskinporten::Klientdata { klient_id: "k".into(), kid: "kid".into(), privat_pem: n.privat_pem.clone() };
    let jwt = maskinporten::lag_jwt(&klient, Miljo::Test, "x", Some("123456789"), 1, "j").unwrap();
    let (usignert, signatur) = jwt.rsplit_once('.').unwrap();
    let t = tempfile::tempdir().unwrap();
    std::fs::write(t.path().join("pub.pem"), &n.offentlig_pem).unwrap();
    std::fs::write(t.path().join("data"), usignert).unwrap();
    std::fs::write(t.path().join("sig"), b64(signatur)).unwrap();
    let ut = std::process::Command::new("openssl").current_dir(t.path()).args(["dgst", "-sha256", "-verify", "pub.pem", "-signature", "sig", "data"]).output().unwrap();
    assert!(String::from_utf8_lossy(&ut.stdout).contains("Verified OK"), "{:?}", ut);
    // Og OpenSSL kan lese den private nøkkelen Ekorn lager.
    std::fs::write(t.path().join("priv.pem"), &n.privat_pem).unwrap();
    assert!(std::process::Command::new("openssl").current_dir(t.path()).args(["pkey", "-in", "priv.pem", "-noout", "-check"]).status().unwrap().success());
}

#[test]
fn noekkel_og_oppsett_lages_en_gang_og_leses_med_tydelige_mangler() {
    use ekorn_core::sending::oppsett;
    let t = tempfile::tempdir().unwrap();
    let m = t.path().join("ekorn");
    assert!(oppsett::les(&m).unwrap_err().contains("ekorn maskinporten nokkel"));
    let offentlig = oppsett::ny_noekkel(&m).unwrap();
    assert!(std::fs::read_to_string(&offentlig).unwrap().starts_with("-----BEGIN PUBLIC KEY-----"));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(std::fs::metadata(m.join(oppsett::NOEKKELFIL)).unwrap().permissions().mode() & 0o777, 0o600);
    }
    let privat = std::fs::read_to_string(m.join(oppsett::NOEKKELFIL)).unwrap();
    assert!(oppsett::ny_noekkel(&m).unwrap_err().contains("overskrives aldri"));
    assert_eq!(std::fs::read_to_string(m.join(oppsett::NOEKKELFIL)).unwrap(), privat);
    // Malen er ikke fylt ut ennå.
    let e = oppsett::les(&m).unwrap_err();
    assert!(e.contains("klient_id") && !e.contains("PRIVATE"), "{e}");
    std::fs::write(m.join(oppsett::OPPSETTFIL), "klient_id: abc\nkid: k1\nmiljo: produksjon\n").unwrap();
    let (k, miljo) = oppsett::les(&m).unwrap();
    assert_eq!((k.klient_id.as_str(), k.kid.as_str(), miljo), ("abc", "k1", Miljo::Prod));
    assert!(maskinporten::lag_jwt(&k, miljo, "x", None, 1, "j").is_ok());
    std::fs::write(m.join(oppsett::OPPSETTFIL), "klient_id: abc\nkid: k1\nmiljo: live\n").unwrap();
    assert!(oppsett::les(&m).unwrap_err().contains("test eller produksjon"));
}

/// Med andre aksjer følger aksjenoten med som vedlegg (POST, dataType=Vedlegg), og Altinn må
/// ha virusskannet den før innsendingen går videre til signering. Som hos Wenche.
#[test]
fn aksjenoten_lastes_opp_som_vedlegg_og_venter_paa_virusskanning() {
    let instans = r#"{"id":"50012345/abcd-1","data":[{"id":"d-hoved","dataType":"Hovedskjema"},{"id":"d-under","dataType":"Underskjema"}]}"#;
    let skannet = |r: &str| format!(r#"{{"id":"50012345/abcd-1","data":[{{"id":"d-vedlegg","dataType":"Vedlegg","fileScanResult":"{r}"}}]}}"#);
    let (venter, ren) = (skannet("Pending"), skannet("Clean"));
    let mut t = Opptak::ny(vec![(201, instans), (200, "{}"), (200, "{}"), (201, r#"{"id":"d-vedlegg"}"#), (200, &venter), (200, &ren), (200, "{}")]);
    let mut k = Klient::ny(&mut t, Miljo::Test);
    altinn::send_aarsregnskap(&mut k, "altinn", "123456789", "<h/>", "<u/>", Some(("aarsregnskap_2025_123456789_aksjenote.pdf", "%PDF-1.4"))).unwrap();
    let base = "https://brg.apps.tt02.altinn.no/brg/aarsregnskap-vanlig-202406/instances/50012345/abcd-1";
    let v = &t.sendt[3];
    assert_eq!((v.metode.as_str(), v.url.as_str()), ("POST", format!("{base}/data?dataType=Vedlegg").as_str()));
    assert_eq!(hode(v, "content-type"), Some("application/pdf"));
    assert_eq!(hode(v, "content-disposition"), Some("attachment; filename=\"aarsregnskap_2025_123456789_aksjenote.pdf\""));
    assert_eq!(v.kropp, b"%PDF-1.4");
    assert_eq!((t.sendt[4].metode.as_str(), t.sendt[4].url.as_str()), ("GET", base));
    assert_eq!((t.sendt[5].metode.as_str(), t.sendt[5].url.as_str()), ("GET", base));
    assert_eq!((t.sendt[6].metode.as_str(), t.sendt[6].url.clone()), ("PUT", format!("{base}/process/next")));

    // Avvist av virusskanningen: ingenting går videre til signering.
    let infisert = skannet("Infected");
    let mut t = Opptak::ny(vec![(201, instans), (200, "{}"), (200, "{}"), (201, r#"{"id":"d-vedlegg"}"#), (200, &infisert)]);
    let mut k = Klient::ny(&mut t, Miljo::Test);
    let e = altinn::send_aarsregnskap(&mut k, "a", "123456789", "<h/>", "<u/>", Some(("n.pdf", "%PDF"))).unwrap_err();
    assert!(e.melding().contains("virusskanning") && e.melding().contains("ikke signert"), "{}", e.melding());
    assert_eq!(t.sendt.len(), 5);
}
