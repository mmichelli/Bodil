//! Oppsettet for innsending: nøkkelen og klientopplysningene til Maskinporten. De ligger
//! i brukerens egen konfigurasjonsmappe, aldri i regnskapsmappa og aldri i git.

use std::io::Write;
use std::path::{Path, PathBuf};

use super::maskinporten::{self, Klientdata};
use super::Miljo;
use crate::tr;

pub const NOEKKELFIL: &str = "maskinporten_privat.pem";
pub const OFFENTLIGFIL: &str = "maskinporten_offentlig.pem";
pub const OPPSETTFIL: &str = "maskinporten.yaml";

/// Mappa oppsettet ligger i: `EKORN_OPPSETT`, ellers `~/.config/ekorn`. Uten hjemmemappe er
/// den tom, og funksjonene under stopper med en feil i stedet for å bruke en mappe relativt
/// til der programmet startes.
pub fn mappe() -> PathBuf {
    if let Some(s) = std::env::var_os("EKORN_OPPSETT") {
        return PathBuf::from(s);
    }
    crate::privat::konfigmappe().unwrap_or_default()
}

fn sjekk_mappe(mappe: &Path) -> Result<(), String> {
    if mappe.as_os_str().is_empty() {
        return crate::privat::hjem().map(|_| ());
    }
    Ok(())
}

/// Lager nøkkelparet og en mal for klientopplysningene. En nøkkel overskrives aldri.
/// Returnerer stien til den offentlige nøkkelen, som er den som lastes opp.
pub fn ny_noekkel(mappe: &Path) -> Result<PathBuf, String> {
    sjekk_mappe(mappe)?;
    let privat = mappe.join(NOEKKELFIL);
    if privat.exists() {
        return Err(tr!("{fil} finnes allerede, og ingenting er endret. En nøkkel overskrives aldri: den som er lastet opp hos Digdir ville sluttet å virke.", fil = privat.display()));
    }
    let par = maskinporten::ny_noekkel(2048)?;
    std::fs::create_dir_all(mappe).map_err(|e| format!("{}: {e}", mappe.display()))?;
    // Mappa er eierens alene. Malen under er en fil eieren fyller ut, og står på bokmål.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(mappe, std::fs::Permissions::from_mode(0o700));
    }
    let mut valg = std::fs::OpenOptions::new();
    valg.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        valg.mode(0o600);
    }
    valg.open(&privat).and_then(|mut f| f.write_all(par.privat_pem.as_bytes())).map_err(|e| format!("{}: {e}", privat.display()))?;
    let offentlig = mappe.join(OFFENTLIGFIL);
    std::fs::write(&offentlig, &par.offentlig_pem).map_err(|e| format!("{}: {e}", offentlig.display()))?;
    let oppsett = mappe.join(OPPSETTFIL);
    if !oppsett.exists() {
        std::fs::write(&oppsett, "# Klienten du har laget i Digdirs selvbetjening for Maskinporten.\n# Ingen av verdiene er hemmelige, men nøkkelfila ved siden av er det.\nklient_id: \"\"   # Klient-ID (integrasjonens id)\nkid: \"\"         # ID-en nøkkelen fikk da du lastet opp den offentlige nøkkelen\nmiljo: test     # test eller produksjon\n").map_err(|e| format!("{}: {e}", oppsett.display()))?;
    }
    Ok(offentlig)
}

/// Skriver klient-ID-en og nøkkel-ID-en (kid) inn i `maskinporten.yaml`. Bare de to
/// linjene byttes: kommentarer, miljøet og alt annet står som før, og nøkkelfila røres
/// ikke. Finnes ikke fila, lages den for testmiljøet. Returnerer stien til fila.
pub fn lagre_klient(mappe: &Path, klient_id: &str, kid: &str) -> Result<PathBuf, String> {
    sjekk_mappe(mappe)?;
    let fil = mappe.join(OPPSETTFIL);
    let gyldig = |navn: &str, v: &str| -> Result<String, String> {
        let v = v.trim();
        if v.is_empty() || v.len() > 200 || !v.chars().all(|c| c.is_ascii_alphanumeric() || "-_.:".contains(c)) {
            return Err(tr!("{felt} ser ikke ut som en id fra Digdirs selvbetjening: den har bare bokstaver, tall, bindestrek, punktum og kolon. Ingenting er endret.", felt = navn));
        }
        Ok(v.to_string())
    };
    let (klient_id, kid) = (gyldig("klient_id", klient_id)?, gyldig("kid", kid)?);
    let foer = std::fs::read_to_string(&fil).unwrap_or_else(|_| "# Klienten du har laget i Digdirs selvbetjening for Maskinporten.\nmiljo: test     # test eller produksjon\n".into());
    let mut satt = [false, false];
    let mut linjer: Vec<String> = Vec::new();
    for linje in foer.lines() {
        let mut ny = linje.to_string();
        for (n, (navn, verdi)) in [("klient_id", &klient_id), ("kid", &kid)].into_iter().enumerate() {
            if let Some(rest) = linje.strip_prefix(navn).and_then(|r| r.strip_prefix(':')) {
                // Kommentaren bak verdien står igjen, med samme avstand.
                let kommentar = rest.find(" #").map(|i| format!("{}{}", " ".repeat(rest[..i].len() - rest[..i].trim_end().len()), &rest[i..]));
                ny = format!("{navn}: \"{verdi}\"{}", kommentar.unwrap_or_default());
                satt[n] = true;
            }
        }
        linjer.push(ny);
    }
    if !satt[1] {
        linjer.insert(0, format!("kid: \"{kid}\""));
    }
    if !satt[0] {
        linjer.insert(0, format!("klient_id: \"{klient_id}\""));
    }
    std::fs::create_dir_all(mappe).map_err(|e| format!("{}: {e}", mappe.display()))?;
    std::fs::write(&fil, linjer.join("\n") + "\n").map_err(|e| format!("{}: {e}", fil.display()))?;
    Ok(fil)
}

/// Bytter mellom testmiljøet og produksjon i oppsettet. Resten av fila står som den er.
/// En klient fra testmiljøets selvbetjening virker ikke i produksjon: den lages for seg.
pub fn sett_miljo(mappe: &Path, miljo: Miljo) -> Result<PathBuf, String> {
    sjekk_mappe(mappe)?;
    let fil = mappe.join(OPPSETTFIL);
    let foer = std::fs::read_to_string(&fil).map_err(|_| tr!("Fant ikke {fil}. Lagre klient-ID-en og nøkkel-ID-en først.", fil = fil.display()))?;
    let verdi = if miljo == Miljo::Prod { "produksjon" } else { "test" };
    let mut satt = false;
    let mut linjer: Vec<String> = foer
        .lines()
        .map(|linje| match linje.strip_prefix("miljo").and_then(|r| r.strip_prefix(':')) {
            Some(rest) => {
                satt = true;
                let kommentar = rest.find(" #").map(|i| format!("{}{}", " ".repeat(rest[..i].len() - rest[..i].trim_end().len()), &rest[i..]));
                format!("miljo: {verdi}{}", kommentar.unwrap_or_default())
            }
            None => linje.to_string(),
        })
        .collect();
    if !satt {
        linjer.push(format!("miljo: {verdi}"));
    }
    std::fs::write(&fil, linjer.join("\n") + "\n").map_err(|e| format!("{}: {e}", fil.display()))?;
    Ok(fil)
}

/// Leser klientopplysningene og nøkkelen. Meldingene sier hva som mangler, uten innhold fra nøkkelfila.
pub fn les(mappe: &Path) -> Result<(Klientdata, Miljo), String> {
    sjekk_mappe(mappe)?;
    let oppsett = mappe.join(OPPSETTFIL);
    let tekst = std::fs::read_to_string(&oppsett).map_err(|_| tr!("Fant ikke {fil}. Lag nøkkel og oppsett først (ekorn maskinporten nokkel)", fil = oppsett.display()))?;
    let y = yaml_rust2::YamlLoader::load_from_str(&tekst).ok().and_then(|d| d.into_iter().next()).ok_or_else(|| tr!("{fil} kan ikke leses som YAML. Rett fila, eller slett den og lag oppsettet på nytt (ekorn maskinporten nokkel)", fil = oppsett.display()))?;
    let felt = |navn: &str| y[navn].as_str().map(str::trim).filter(|v| !v.is_empty()).map(str::to_string).ok_or_else(|| tr!("{fil} mangler {felt}. Verdien står i Digdirs selvbetjening, på klienten du har laget.", fil = oppsett.display(), felt = navn));
    let (klient_id, kid) = (felt("klient_id")?, felt("kid")?);
    let miljo = match y["miljo"].as_str().unwrap_or("test").trim() {
        "test" => Miljo::Test,
        "produksjon" | "prod" => Miljo::Prod,
        annet => return Err(tr!("{fil}: miljo er «{verdi}». Skriv test eller produksjon.", fil = oppsett.display(), verdi = annet)),
    };
    let privat = mappe.join(NOEKKELFIL);
    if privat.exists() {
        crate::privat::sjekk_bare_eier(&privat)?;
    }
    let privat_pem = std::fs::read_to_string(&privat).map_err(|_| tr!("Fant ikke nøkkelen {fil}. Lag den først (ekorn maskinporten nokkel)", fil = privat.display()))?;
    Ok((Klientdata { klient_id, kid, privat_pem }, miljo))
}

#[cfg(test)]
mod tester {
    use super::*;

    #[test]
    fn miljoet_byttes_uten_aa_roere_resten() {
        let t = tempfile::tempdir().unwrap();
        let m = t.path();
        assert!(sett_miljo(m, Miljo::Prod).is_err(), "uten oppsett er det ingenting å bytte");
        lagre_klient(m, "abc", "kid-1").unwrap();
        crate::privat::skriv(&m.join(NOEKKELFIL), "nøkkel".as_bytes(), true).unwrap();
        sett_miljo(m, Miljo::Prod).unwrap();
        let tekst = std::fs::read_to_string(m.join(OPPSETTFIL)).unwrap();
        assert!(tekst.contains("miljo: produksjon     # test eller produksjon"), "{tekst}");
        assert!(tekst.contains("klient_id: \"abc\""));
        assert_eq!(les(m).unwrap().1, Miljo::Prod);
        sett_miljo(m, Miljo::Test).unwrap();
        assert_eq!(les(m).unwrap().1, Miljo::Test);
        // En fil uten linja får den.
        std::fs::write(m.join(OPPSETTFIL), "klient_id: \"abc\"\nkid: \"k\"\n").unwrap();
        sett_miljo(m, Miljo::Prod).unwrap();
        assert_eq!(les(m).unwrap().1, Miljo::Prod);
    }

    #[test]
    fn klient_id_og_kid_skrives_uten_aa_roere_resten() {
        let t = tempfile::tempdir().unwrap();
        let m = t.path();
        // Uten fil: en ny fil med de to feltene og testmiljøet.
        lagre_klient(m, " abc-123 ", "kid-1").unwrap();
        let tekst = std::fs::read_to_string(m.join(OPPSETTFIL)).unwrap();
        assert!(tekst.contains("klient_id: \"abc-123\"") && tekst.contains("kid: \"kid-1\"") && tekst.contains("miljo: test"), "{tekst}");
        // Malen fra ny_noekkel: kommentarene og miljøet står igjen, og feltene byttes.
        std::fs::write(m.join(OPPSETTFIL), "# Klienten\nklient_id: \"\"   # Klient-ID\nkid: \"\"         # ID-en\nmiljo: produksjon     # test eller produksjon\n").unwrap();
        lagre_klient(m, "ny-klient", "ny:kid").unwrap();
        let tekst = std::fs::read_to_string(m.join(OPPSETTFIL)).unwrap();
        assert_eq!(tekst, "# Klienten\nklient_id: \"ny-klient\"   # Klient-ID\nkid: \"ny:kid\"         # ID-en\nmiljo: produksjon     # test eller produksjon\n");
        // Nøkkelfila røres aldri, og den finnes ikke her.
        assert!(!m.join(NOEKKELFIL).exists());
        // Det som ikke kan være en id, skrives ikke.
        for (k, kid) in [("", "x"), ("x", " "), ("a\"b", "x"), ("a\nb", "x"), ("a b", "x"), ("x", &"k".repeat(201))] {
            assert!(lagre_klient(m, k, kid).is_err(), "{k:?} {kid:?}");
        }
        assert_eq!(std::fs::read_to_string(m.join(OPPSETTFIL)).unwrap(), tekst, "ingenting er endret");
    }
}
