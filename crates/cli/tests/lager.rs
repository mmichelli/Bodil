//! `ekorn lager` fra terminalen: oppsett i tre steg, sikring, årskontroll, invitasjon, og at
//! ingen hemmelighet står i det som vises, i lager.yaml eller i loggen. Ingenting går ut på
//! nettet: S3-adressen i testen er en lukket port på denne maskinen.

use std::fs;
use std::path::Path;
use std::process::Command;

const REGNSKAP: &str = include_str!("../../../tests/fixtures/regnskap/regnskap.2025.md");
const HEMMELIG: &str = "SuperHemmeligS3NokkelSomAldriSkalVises42";

fn kjor(rot: &Path, konfig: &Path, args: &[&str], miljo: &[(&str, &str)]) -> (i32, String) {
    let mut k = Command::new(env!("CARGO_BIN_EXE_ekorn"));
    k.env("EKORN_PROEVE_TASTATUR", "1");
    k.arg("--mappe").arg(rot).args(args).env("EKORN_LAGER", konfig).env("EKORN_NOKKEL", konfig.join("nokkel.txt")).env_remove("EKORN_S3_HEMMELIG").env_remove("EKORN_LAGER_KODE");
    for (n, v) in miljo {
        k.env(n, v);
    }
    let ut = k.stdin(std::process::Stdio::null()).output().unwrap();
    (ut.status.code().unwrap(), String::from_utf8_lossy(&ut.stdout).into_owned() + &String::from_utf8_lossy(&ut.stderr))
}

#[test]
fn oppsett_sikring_kontroll_og_invitasjon_uten_at_hemmeligheter_vises() {
    let t = tempfile::tempdir().unwrap();
    let base = t.path().canonicalize().unwrap();
    let (rot, konfig) = (base.join("selskap"), base.join("konfig"));
    fs::create_dir_all(rot.join("2025")).unwrap();
    fs::write(rot.join("selskap.yaml"), "selskap:\n  navn: \"Test Holding AS\"\n  org_nummer: \"123456785\"\n").unwrap();
    fs::write(rot.join("2025/regnskap.md"), REGNSKAP).unwrap();
    fs::write(rot.join("2025/bankeksport.csv"), "dato\n").unwrap();
    let mut alt = String::new();
    let mut k = |args: &[&str], miljo: &[(&str, &str)]| {
        let (kode, ut) = kjor(&rot, &konfig, args, miljo);
        alt += &ut;
        (kode, ut)
    };
    let (kode, ut) = k(&["laas", "2025", "--ja"], &[]);
    assert_eq!(kode, 0, "{ut}");
    // Steg 1: ingenting er satt opp.
    let (_, ut) = k(&["lager"], &[]);
    assert!(ut.contains("Ingen kopier ennå") && ut.contains("Steg 1 av 3"), "{ut}");
    let (_, ut) = k(&[], &[]);
    assert!(ut.contains("Lagring: ingen lagringssteder er satt opp"), "{ut}");
    let (kode, ut) = k(&["ny-nokkel"], &[]);
    assert_eq!(kode, 0, "{ut}");
    // Et lagringssted uten land avvises.
    for n in ["usb", "nas", "jotta"] {
        fs::create_dir_all(base.join(n)).unwrap();
    }
    let (kode, ut) = k(&["lager", "legg-til", "mappe", base.join("usb").to_str().unwrap()], &[]);
    assert_eq!(kode, 2, "{ut}");
    assert!(ut.contains("--land NO"), "{ut}");
    // Steg 1 og 2: legges til og prøves med en gang.
    for n in ["usb", "nas", "jotta"] {
        let (kode, ut) = k(&["lager", "legg-til", "mappe", base.join(n).to_str().unwrap(), "--land", "NO"], &[]);
        assert_eq!(kode, 0, "{ut}");
        assert!(ut.contains(&format!("{n} virker")), "{ut}");
    }
    let (_, ut) = k(&["lager"], &[]);
    assert!(ut.contains("Steg 3 av 3") && ut.contains("ekorn lager sikre 2025"), "{ut}");
    // Steg 3.
    let (kode, ut) = k(&["lager", "sikre", "2025"], &[]);
    assert_eq!(kode, 0, "{ut}");
    let (_, ut) = k(&["lager"], &[]);
    assert!(ut.contains("3 kopier, alle kontrollert") && ut.contains("Ingen kan lese dem uten nøkkelen din."), "{ut}");
    assert!(!ut.contains("Steg "), "{ut}");
    let (_, ut) = k(&[], &[]);
    assert!(ut.contains("Lagring: 3 lagringssteder. Neste årskontroll innen"), "{ut}");
    let (kode, ut) = k(&["lager", "kontroller"], &[]);
    assert_eq!(kode, 0, "{ut}");
    assert!(ut.contains("Årskontrollen fant ingenting galt."), "{ut}");
    let (kode, ut) = k(&["lager", "hent-tilbake", "2025"], &[]);
    assert_eq!(kode, 0, "{ut}");
    assert!(ut.contains("regnskap.md") && ut.contains("Den opplåste kopien er slettet igjen, og ingenting i regnskapsmappa er endret"), "{ut}");
    // Med --til blir filene liggende i en ny mappe bare eieren kan lese.
    let til = konfig.parent().unwrap().join("hentet");
    let (kode, ut) = k(&["lager", "hent-tilbake", "2025", "--til", til.to_str().unwrap()], &[]);
    assert_eq!(kode, 0, "{ut}");
    assert!(til.join("2025/regnskap.md").exists() && ut.contains("som bare du kan lese"), "{ut}");
    let (kode, ut) = k(&["lager", "hent-tilbake", "2025", "--til", til.to_str().unwrap()], &[]);
    assert_ne!(kode, 0, "{ut}");
    assert!(ut.contains("finnes fra før"), "{ut}");
    let (kode, ut) = k(&["lager", "rydd", "2025"], &[]);
    assert_eq!(kode, 2);
    assert!(ut.contains("Ingenting er slettet"), "{ut}");

    // En av oss lager en invitasjon. Koden vises én gang, og er det eneste som har hemmeligheten.
    // Utdataene fra inviter er koden selv, og står med vilje ikke i `alt`.
    let (kode, ut) = kjor(&rot, &konfig, &["lager", "inviter", "--navn", "Hos Ola", "--endpoint", "http://127.0.0.1:9", "--bucket", "kari", "--region", "no-1", "--nokkel-id", "GK-test", "--land", "NO", "--kontakt", "Ola"], &[("EKORN_S3_HEMMELIG", HEMMELIG)]);
    assert_eq!(kode, 0, "{ut}");
    assert!(ut.contains("er et passord"), "{ut}");
    let kode_linje = ut.lines().find(|l| l.starts_with("ekorn-lager:")).unwrap().to_string();
    assert!(!ut.contains(HEMMELIG));
    // Vennen limer den inn. Lagringsstedet svarer ikke (en lukket port), og Ekorn sier det.
    let (kode, ut) = k(&["lager", "bli-med"], &[("EKORN_LAGER_KODE", &kode_linje)]);
    assert_eq!(kode, 0, "{ut}");
    assert!(ut.contains("La til lagringsstedet hos-ola") && ut.contains("hos-ola virker ikke ennå") && ut.contains("Ingenting er tapt"), "{ut}");
    // En skrivefeil i koden oppdages.
    let mut feil = kode_linje.clone().into_bytes();
    feil[30] = if feil[30] == b'x' { b'y' } else { b'x' };
    let (kode, ut) = k(&["lager", "bli-med", &String::from_utf8(feil).unwrap()], &[]);
    assert_eq!(kode, 2);
    assert!(ut.contains("skrivefeil"), "{ut}");
    let (_, ut) = k(&["lager"], &[]);
    assert!(ut.contains("✗ hos-ola"), "{ut}");

    let yaml = fs::read_to_string(konfig.join("lager.yaml")).unwrap();
    let logg = fs::read_to_string(rot.join("logg/ekorn.jsonl")).unwrap_or_default();
    let eier = fs::read_to_string(konfig.join("nokkel.txt")).unwrap();
    let eier = eier.lines().find(|l| l.starts_with("AGE-SECRET-KEY-")).unwrap();
    for (hva, tekst) in [("utdata", &alt), ("lager.yaml", &yaml), ("loggen", &logg)] {
        assert!(!tekst.contains(HEMMELIG), "S3-nøkkelen står i {hva}");
        assert!(!tekst.contains(&kode_linje[12..60]), "invitasjonen står i {hva}");
        assert!(!tekst.contains(eier), "age-nøkkelen står i {hva}");
    }
    assert!(fs::read_to_string(konfig.join("s3-hos-ola.hemmelig")).unwrap().contains(HEMMELIG));
}

/// Kjører kommandoen med et svar på standard inn. `tastatur`: som om eieren satt der.
fn svar_ved(rot: &Path, konfig: &Path, args: &[&str], svar: &str, tastatur: bool) -> (i32, String) {
    use std::io::Write;
    let mut k = Command::new(env!("CARGO_BIN_EXE_ekorn"));
    k.arg("--mappe").arg(rot).args(args).env("EKORN_LAGER", konfig).env("EKORN_NOKKEL", konfig.join("nokkel.txt")).env_remove("EKORN_PROEVE_TASTATUR");
    if tastatur {
        k.env("EKORN_PROEVE_TASTATUR", "1");
    }
    let mut barn = k.stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped()).spawn().unwrap();
    // Avviser den før den leser, er røret lukket.
    let _ = barn.stdin.take().unwrap().write_all(svar.as_bytes());
    let ut = barn.wait_with_output().unwrap();
    (ut.status.code().unwrap(), String::from_utf8_lossy(&ut.stdout).into_owned() + &String::from_utf8_lossy(&ut.stderr))
}

/// Et selskap med 2025 ført men ikke låst, og en tom konfigurasjonsmappe.
fn nytt_selskap(base: &Path) -> (std::path::PathBuf, std::path::PathBuf) {
    let (rot, konfig) = (base.join("selskap"), base.join("konfig"));
    fs::create_dir_all(rot.join("2025")).unwrap();
    fs::create_dir_all(&konfig).unwrap();
    fs::write(rot.join("selskap.yaml"), "selskap:\n  navn: \"Test Holding AS\"\n  org_nummer: \"123456785\"\n").unwrap();
    fs::write(rot.join("2025/regnskap.md"), REGNSKAP).unwrap();
    fs::write(rot.join("2025/bankeksport.csv"), "dato\n").unwrap();
    (rot, konfig)
}

#[test]
fn en_ny_bruker_faar_vite_hva_som_er_neste_steg_uten_at_noe_ser_feil_ut() {
    let t = tempfile::tempdir().unwrap();
    let base = t.path().canonicalize().unwrap();
    let (rot, konfig) = nytt_selskap(&base);
    // Minst tre sies med en gang.
    let (_, ut) = kjor(&rot, &konfig, &["lager"], &[]);
    assert!(ut.contains("Du trenger minst 3 lagringssteder"), "{ut}");
    // «vis», som hjelpen nevner, er det samme.
    let (kode, vis) = kjor(&rot, &konfig, &["lager", "vis"], &[]);
    assert_eq!((kode, vis.contains("Du trenger minst 3 lagringssteder")), (0, true), "{vis}");
    // Invitasjonen: verten får vite hva koden er, og hva som følger med.
    let (kode, ut) = kjor(&rot, &konfig, &["lager", "inviter", "--navn", "Hos Ola", "--endpoint", "http://127.0.0.1:9", "--bucket", "kari", "--region", "no-1", "--nokkel-id", "GK-test", "--land", "NO"], &[("EKORN_S3_HEMMELIG", HEMMELIG)]);
    assert_eq!(kode, 0, "{ut}");
    for del in ["omkodet, ikke kryptert", "som et passord", "lag en ny nøkkel", "ett av minst tre", "ekorn lager bli-med", "krypteringsnøkkel"] {
        assert!(ut.contains(del), "mangler «{del}»: {ut}");
    }
    let kode_linje = ut.lines().find(|l| l.starts_with("ekorn-lager:")).unwrap().to_string();
    // Vennen har ingen krypteringsnøkkel ennå: stedet er lagt til, og nøkkelen er neste steg.
    // Ingenting prøves, så ingenting går ut på nettet.
    let (kode, ut) = kjor(&rot, &konfig, &["lager", "bli-med"], &[("EKORN_LAGER_KODE", &kode_linje)]);
    assert_eq!(kode, 0, "{ut}");
    assert!(ut.contains("La til lagringsstedet hos-ola") && ut.contains("Dette er 1 av minst 3") && ut.contains("hos-ola er lagt til") && ut.contains("krypteringsnøkkelen"), "{ut}");
    for ord in ["virker ikke", "Ingenting er tapt", "Sjekk nettet", "Sjekk at disken", "..", "proxy"] {
        assert!(!ut.contains(ord), "«{ord}»: {ut}");
    }
    // Årskontrollen uten kopier sier ikke at alt er i orden.
    let (_, ut) = kjor(&rot, &konfig, &["lager", "kontroller"], &[]);
    assert!(ut.contains("Ingen år er kopiert ennå") && !ut.contains("fant ingenting galt"), "{ut}");
    // Et år som ikke er låst, sikres ikke, og ingen blir bedt om å låse det.
    let (_, ut) = kjor(&rot, &konfig, &["lager", "sikre", "2025"], &[]);
    assert!(ut.contains("sendt inn og låst") && !ut.contains("ekorn laas"), "{ut}");
    // Hent tilbake uten kopi: sier hvorfor det ikke finnes noen, og sender ikke eieren
    // videre til årskontrollen, som heller ikke har noe å kontrollere.
    let (_, ut) = kjor(&rot, &konfig, &["lager", "hent-tilbake", "2025"], &[]);
    assert!(ut.contains("2025 er ikke kopiert ennå") && ut.contains("sendt inn og låst") && !ut.contains("ekorn lager kontroller") && !ut.contains("Trykk"), "{ut}");
}

/// Hege: arket havnet i den midlertidige mappa, som kan tømmes. Uten --til legges det i
/// hjemmemappa.
#[test]
fn gjenopprettingsarket_legges_i_hjemmemappa_uten_til() {
    let t = tempfile::tempdir().unwrap();
    let (rot, konfig, hjem) = (t.path().join("regnskap"), t.path().join("konfig"), t.path().join("hjem"));
    for m in [&rot, &konfig, &hjem] {
        std::fs::create_dir_all(m).unwrap();
    }
    std::fs::write(rot.join("selskap.yaml"), include_str!("../../../selskap.example.yaml")).unwrap();
    let (kode, ut) = kjor(&rot, &konfig, &["ny-nokkel"], &[]);
    assert_eq!(kode, 0, "{ut}");
    let (kode, ut) = kjor(&rot, &konfig, &["lager", "gjenopprettingsark"], &[("HOME", hjem.to_str().unwrap())]);
    assert_eq!(kode, 0, "{ut}");
    let ark: Vec<_> = std::fs::read_dir(&hjem).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    assert!(ark.iter().any(|n| n.starts_with("ekorn-gjenopprettingsark-")), "{ark:?} {ut}");
    // Windows skriver den fulle stien, uten kortnavn og uten `\\?\` foran.
    let full = hjem.canonicalize().unwrap().display().to_string();
    let vist = full.strip_prefix(r"\\?\").unwrap_or(&full);
    assert!(ut.contains(hjem.to_str().unwrap()) || ut.contains(vist), "{ut}");
}

#[test]
fn gjenopprettingsarket_sier_hvor_det_ligger_og_kan_legges_i_en_valgt_mappe() {
    let t = tempfile::tempdir().unwrap();
    let base = t.path().canonicalize().unwrap();
    let (rot, konfig) = nytt_selskap(&base);
    let (kode, ut) = kjor(&rot, &konfig, &["ny-nokkel"], &[]);
    assert_eq!(kode, 0, "{ut}");
    let papir = base.join("papir");
    fs::create_dir_all(&papir).unwrap();
    let (kode, ut) = kjor(&rot, &konfig, &["lager", "gjenopprettingsark", "--til", papir.to_str().unwrap()], &[]);
    assert_eq!(kode, 0, "{ut}");
    let fil = fs::read_dir(&papir).unwrap().next().unwrap().unwrap().path();
    // Stien står alene på en linje, så den er lett å se og kopiere.
    assert!(ut.lines().any(|l| l.trim() == fil.display().to_string()), "{ut}");
    assert!(ut.contains("Skriv det ut") && ut.contains("slett fila"), "{ut}");
    let (kode, ut) = kjor(&rot, &konfig, &["lager", "gjenopprettingsark", "--til", rot.to_str().unwrap()], &[]);
    assert_eq!(kode, 2, "{ut}");
    assert!(ut.contains("git") && ut.contains("Ingenting er skrevet"), "{ut}");
    assert!(!fs::read_dir(&rot).unwrap().any(|e| e.unwrap().file_name().to_string_lossy().contains("gjenoppretting")));
}

#[test]
fn konfigurasjon_i_regnskapsmappa_forklares() {
    let t = tempfile::tempdir().unwrap();
    let base = t.path().canonicalize().unwrap();
    let (rot, _) = nytt_selskap(&base);
    fs::create_dir_all(base.join("usb")).unwrap();
    let (kode, ut) = kjor(&rot, &rot.join("konfig"), &["lager", "legg-til", "mappe", base.join("usb").to_str().unwrap(), "--land", "NO"], &[]);
    assert_eq!(kode, 2, "{ut}");
    assert!(ut.contains("git") && ut.contains("EKORN_LAGER er bare til testing"), "{ut}");
}

#[test]
fn status_og_lager_kontakter_ingen_lagringssteder() {
    use std::net::TcpListener;
    let t = tempfile::tempdir().unwrap();
    let base = t.path().canonicalize().unwrap();
    let (rot, konfig) = nytt_selskap(&base);
    let (kode, ut) = kjor(&rot, &konfig, &["laas", "2025", "--ja"], &[]);
    assert_eq!(kode, 0, "{ut}");
    let (kode, ut) = kjor(&rot, &konfig, &["ny-nokkel"], &[]);
    assert_eq!(kode, 0, "{ut}");
    // Et S3-lagringssted på en port Ekorn ikke skal røre uten at du ber om det.
    let tjener = TcpListener::bind("127.0.0.1:0").unwrap();
    tjener.set_nonblocking(true).unwrap();
    let port = tjener.local_addr().unwrap().port();
    fs::write(konfig.join("lager.yaml"), format!("original_land: \"NO\"\nlagre:\n  - navn: \"venn\"\n    slag: \"s3\"\n    endpoint: \"http://127.0.0.1:{port}\"\n    bucket: \"kari\"\n    region: \"no-1\"\n    nokkel_id: \"GK-test\"\n    land: \"NO\"\n")).unwrap();
    let hemmelig = konfig.join("s3-venn.hemmelig");
    fs::write(&hemmelig, format!("{HEMMELIG}\n")).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&hemmelig, fs::Permissions::from_mode(0o600)).unwrap();
    }
    for args in [&[][..], &["lager"][..], &["status"][..]] {
        let (_, ut) = kjor(&rot, &konfig, args, &[]);
        assert!(tjener.accept().is_err(), "ekorn {args:?} kontaktet lagringsstedet: {ut}");
    }
    // `ekorn lager test` er det som kontakter det.
    let ut = std::thread::spawn(move || kjor(&rot, &konfig, &["lager", "test"], &[]));
    let mut kontaktet = false;
    for _ in 0..200 {
        if let Ok((s, _)) = tjener.accept() {
            kontaktet = true;
            drop(s);
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    let (_, ut) = ut.join().unwrap();
    assert!(kontaktet, "ekorn lager test kontaktet ikke lagringsstedet: {ut}");
}

/// Uten hjemmemappe stopper Ekorn, i stedet for å legge nøklene i `.config/ekorn` der
/// programmet startes.
#[test]
fn uten_hjemmemappe_legges_ingen_noekler_i_mappa_du_staar_i() {
    let t = tempfile::tempdir().unwrap();
    let rot = t.path().join("selskap");
    fs::create_dir_all(&rot).unwrap();
    for args in [&["ny-nokkel"][..], &["lager"][..], &["maskinporten", "nokkel"][..]] {
        let mut k = Command::new(env!("CARGO_BIN_EXE_ekorn"));
        k.current_dir(&rot).arg("--mappe").arg(&rot).args(args).env("LANG", "nb_NO.UTF-8");
        for n in ["HOME", "USERPROFILE", "EKORN_LAGER", "EKORN_NOKKEL", "EKORN_OPPSETT", "EKORN_SPRAK", "LC_ALL", "LC_MESSAGES"] {
            k.env_remove(n);
        }
        let ut = k.env("EKORN_UTSEENDE", t.path().join("utseende")).stdin(std::process::Stdio::null()).output().unwrap();
        let tekst = String::from_utf8_lossy(&ut.stdout).into_owned() + &String::from_utf8_lossy(&ut.stderr);
        assert_ne!(ut.status.code(), Some(0), "{args:?}: {tekst}");
        assert!(tekst.contains("HOME er ikke satt"), "{args:?}: {tekst}");
        assert!(!rot.join(".config").exists(), "{args:?}");
    }
}

/// En nøkkel lagt til i mottakere.txt får ingen kopier før eieren har sett lista og godkjent
/// den ved tastaturet.
#[test]
fn en_ny_mottaker_maa_godkjennes_ved_tastaturet() {
    use std::io::Write;
    let t = tempfile::tempdir().unwrap();
    let base = t.path().canonicalize().unwrap();
    let (rot, konfig) = (base.join("selskap"), base.join("konfig"));
    fs::create_dir_all(rot.join("2025")).unwrap();
    fs::write(rot.join("selskap.yaml"), "selskap:\n  navn: \"Test Holding AS\"\n  org_nummer: \"123456785\"\n").unwrap();
    fs::write(rot.join("2025/regnskap.md"), REGNSKAP).unwrap();
    fs::write(rot.join("2025/bankeksport.csv"), "dato\n").unwrap();
    let k = |args: &[&str]| kjor(&rot, &konfig, args, &[]);
    assert_eq!(k(&["laas", "2025", "--ja"]).0, 0);
    assert_eq!(k(&["ny-nokkel"]).0, 0);
    let (kode, ut) = k(&["lager", "mottakere"]);
    assert_eq!(kode, 0, "{ut}");
    assert!(ut.contains("Du har godkjent lista") && ut.contains("(din nøkkel)"), "{ut}");
    let fremmed = "age1qyqszqgpqyqszqgpqyqszqgpqyqszqgpqyqszqgpqyqszqgpqyqs3290gq";
    let mut f = fs::OpenOptions::new().append(true).open(rot.join("mottakere.txt")).unwrap();
    writeln!(f, "{fremmed}  # eier").unwrap();
    let (kode, ut) = k(&["sikre", "2025", "--til", base.join("kopi").to_str().unwrap()]);
    assert_ne!(kode, 0, "{ut}");
    assert!(ut.contains("Ekorn krypterer ikke kopiene før du har godkjent") && ut.contains(fremmed), "{ut}");
    assert!(!base.join("kopi/2025.tar.gz.age").exists());
    let (_, ut) = k(&["lager", "mottakere"]);
    assert!(ut.contains(&format!("{fremmed}  (eier)  NY: ikke godkjent før")), "{ut}");

    // En pipe er ikke eieren, heller ikke når den svarer riktig. Det samme gjelder å legge til
    // en regnskapsfører.
    let godkjenn = |svar: &str| svar_ved(&rot, &konfig, &["lager", "mottakere", "godkjenn"], svar, true);
    let foer = fs::read(rot.join("mottakere.txt.sig")).unwrap();
    for args in [&["lager", "mottakere", "godkjenn"][..], &["lager", "regnskapsforer", "age1zvkyg2lqzraa2lnjvqej32nkuu0ues2s82hzrye869xeexvn73equnujwj"][..]] {
        let (kode, ut) = svar_ved(&rot, &konfig, args, "ja\n", false);
        assert_ne!(kode, 0, "{ut}");
        assert!(ut.contains("må bekreftes av eieren ved tastaturet"), "{ut}");
    }
    assert!(fs::read(rot.join("mottakere.txt.sig")).unwrap() == foer && !fs::read_to_string(rot.join("mottakere.txt")).unwrap().contains("age1zvkyg2"));
    let (kode, ut) = godkjenn("nei\n");
    assert_ne!(kode, 0, "{ut}");
    assert!(ut.contains(fremmed) && ut.contains("Lista er ikke godkjent"), "{ut}");
    let (kode, ut) = godkjenn("ja\n");
    assert_eq!(kode, 0, "{ut}");
    assert!(ut.contains("Lista er godkjent og signert"), "{ut}");
    let (kode, ut) = k(&["sikre", "2025", "--til", base.join("kopi").to_str().unwrap()]);
    assert_eq!(kode, 0, "{ut}");
    assert!(ut.contains("kryptert til 2 mottakere"), "{ut}");
}

/// Hele veien tilbake i terminalen: `ny-nokkel` sier at begge filene må tas vare på, og en
/// kopi Ekorn ikke kan se at eieren har laget, åpnes bare når eieren svarer ja ved tastaturet.
#[test]
fn en_kopi_med_usikkert_opphav_aapnes_bare_ved_tastaturet() {
    let t = tempfile::tempdir().unwrap();
    let base = t.path().canonicalize().unwrap();
    let (rot, konfig) = nytt_selskap(&base);
    let k = |args: &[&str]| kjor(&rot, &konfig, args, &[]);
    let (kode, ut) = k(&["ny-nokkel"]);
    assert_eq!(kode, 0, "{ut}");
    assert!(ut.contains("begge nøkkelfilene") && ut.contains("lager-signering.txt"), "{ut}");
    assert_eq!(k(&["laas", "2025", "--ja"]).0, 0);
    fs::create_dir_all(base.join("usb")).unwrap();
    assert_eq!(k(&["lager", "legg-til", "mappe", base.join("usb").to_str().unwrap(), "--land", "NO"]).0, 0);
    assert_eq!(k(&["lager", "sikre", "2025"]).0, 0);
    let (_, ut) = k(&["lager", "signering"]);
    let offentlig = ekorn_core::lager::signering_offentlig(&ekorn_core::lager::Oppsett { mappe: konfig.clone(), nokkel: konfig.join("nokkel.txt") }).unwrap();
    assert!(ut.contains(&offentlig), "{ut}");

    // En ny maskin med bare den første nøkkelen.
    let (ny, nykonfig) = (base.join("ny"), base.join("nykonfig"));
    fs::create_dir_all(&nykonfig).unwrap();
    fs::create_dir_all(&ny).unwrap();
    fs::copy(rot.join("selskap.yaml"), ny.join("selskap.yaml")).unwrap();
    fs::copy(konfig.join("nokkel.txt"), nykonfig.join("nokkel.txt")).unwrap();
    let kopi = base.join("usb/ekorn/123456785/2025.tar.gz.age");
    let til = base.join("hentet");
    let les = ["les-kopi", kopi.to_str().unwrap(), "--til", til.to_str().unwrap()];
    for (svar, tastatur) in [("ja\n", false), ("nei\n", true)] {
        let (kode, ut) = svar_ved(&ny, &nykonfig, &les, svar, tastatur);
        assert_ne!(kode, 0, "{ut}");
        assert!(ut.contains("ikke låst opp") && !til.exists(), "{ut}");
    }
    let (kode, ut) = svar_ved(&ny, &nykonfig, &les, "ja\n", true);
    assert_eq!(kode, 0, "{ut}");
    assert!(ut.contains("Kopi av 2025.") && ut.contains("kunne ikke se hvem som har laget kopien") && til.join("2025/regnskap.md").exists(), "{ut}");
    // Med den offentlige signeringsnøkkelen vet Ekorn hvem som laget den, og spør ikke.
    let (kode, ut) = svar_ved(&ny, &nykonfig, &["les-kopi", "--signert-av", &offentlig, kopi.to_str().unwrap()], "", false);
    assert_eq!(kode, 0, "{ut}");
    assert!(ut.contains("Kopi av 2025 for org.nr. 123456785.") && !ut.contains("kunne ikke se"), "{ut}");

    // Lagringsstedet: lista vises med selskap og år, og tas i bruk når eieren svarer ja.
    assert_eq!(kjor(&ny, &nykonfig, &["lager", "legg-til", "mappe", base.join("usb").to_str().unwrap(), "--land", "NO"], &[]).0, 0);
    let hent = ["lager", "hent-tilbake", "2025"];
    let (kode, ut) = svar_ved(&ny, &nykonfig, &hent, "ja\n", false);
    assert_ne!(kode, 0, "{ut}");
    assert!(ut.contains("org.nr. 123456785") && ut.contains("År: 2025") && !ut.contains("riginalen"), "{ut}");
    let (kode, ut) = svar_ved(&ny, &nykonfig, &hent, "ja\n", true);
    assert_eq!(kode, 0, "{ut}");
    assert!(ut.contains("Hentet 2025 fra usb"), "{ut}");

    // Den gamle maskinen mister signeringsnøkkelen: en ny lages bare ved tastaturet.
    fs::remove_file(konfig.join("lager-signering.txt")).unwrap();
    let ny_signering = ["lager", "signering", "ny"];
    assert_ne!(svar_ved(&rot, &konfig, &ny_signering, "ja\n", false).0, 0);
    assert!(!konfig.join("lager-signering.txt").exists());
    assert_eq!(svar_ved(&rot, &konfig, &ny_signering, "ja\n", true).0, 0);
    let (kode, ut) = k(&["kontroller"]);
    assert_eq!(kode, 0, "{ut}");
    assert!(ut.contains("signert med en annen nøkkel"), "{ut}");
}
