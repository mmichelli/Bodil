//! Bodil-appen: en lokal app for regnskapet til et passivt holdingselskap.
//!
//! Ett program uten installasjon. Det starter en webtjener som bare lytter på
//! denne maskinen (127.0.0.1), åpner nettleseren, og viser hvor hvert
//! regnskapsår står. Knappene kjører de samme skriptene som kommandolinja:
//! regnemotoren er fortsatt `scripts/` og den formelle modellen i `tla/`.
//! Ingenting sendes ut av maskinen.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{json, Value};
use tiny_http::{Header, Method, Request, Response, Server};

const SIDE: &str = include_str!("side.html");

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut rot: Option<PathBuf> = None;
    let mut port: u16 = 0;
    let mut aapne = true;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--port" => {
                i += 1;
                port = args.get(i).and_then(|p| p.parse().ok()).unwrap_or_else(|| avslutt("--port trenger et tall"));
            }
            "--ikke-aapne" => aapne = false,
            "-h" | "--help" => {
                println!("bodil [MAPPE] [--port N] [--ikke-aapne]\n\nStarter Bodil-appen for regnskapet i MAPPE (standard: mappa du står i).");
                return;
            }
            a if !a.starts_with('-') => rot = Some(PathBuf::from(a)),
            a => avslutt(&format!("Ukjent valg: {a}")),
        }
        i += 1;
    }
    let rot = rot
        .unwrap_or_else(|| std::env::current_dir().expect("fant ikke gjeldende mappe"))
        .canonicalize()
        .unwrap_or_else(|_| avslutt("Fant ikke mappa."));
    if !rot.join("scripts").join("bodil.py").exists() {
        avslutt(&format!(
            "{} er ikke et Bodil-repo (fant ikke scripts/bodil.py). Start appen i mappa der regnskapet ligger.",
            rot.display()
        ));
    }
    let python = finn_python().unwrap_or_else(|| avslutt("Fant ikke Python 3. Installer Python 3.10 eller nyere."));

    // Bare denne maskinen kan nå tjeneren, og bare den som har nøkkelen i adressen
    // kan kjøre noe. Nøkkelen er ny hver gang appen starter.
    let server = Server::http(("127.0.0.1", port)).unwrap_or_else(|e| avslutt(&format!("Kunne ikke starte: {e}")));
    let port = server.server_addr().to_ip().map(|a| a.port()).unwrap_or(port);
    let nokkel = tilfeldig_nokkel();
    let adresse = format!("http://127.0.0.1:{port}/?n={nokkel}");
    println!("Bodil kjører for {}\n  {adresse}\nTrykk Ctrl+C for å avslutte.", rot.display());
    if aapne {
        aapne_nettleser(&adresse);
    }
    for foresporsel in server.incoming_requests() {
        behandle(foresporsel, &rot, &python, &nokkel, port);
    }
}

fn avslutt(melding: &str) -> ! {
    eprintln!("{melding}");
    std::process::exit(2)
}

fn tilfeldig_nokkel() -> String {
    let mut b = [0u8; 24];
    getrandom::getrandom(&mut b).expect("fikk ikke tilfeldige tall fra systemet");
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn finn_python() -> Option<String> {
    for navn in ["python3", "python"] {
        if let Ok(ut) = Command::new(navn).arg("--version").output() {
            if ut.status.success() && String::from_utf8_lossy(&ut.stdout).starts_with("Python 3") {
                return Some(navn.to_string());
            }
        }
    }
    None
}

fn aapne_nettleser(adresse: &str) {
    let forsok = if cfg!(target_os = "macos") {
        Command::new("open").arg(adresse).spawn()
    } else if cfg!(target_os = "windows") {
        Command::new("cmd").args(["/C", "start", "", adresse]).spawn()
    } else {
        Command::new("xdg-open").arg(adresse).spawn()
    };
    if forsok.is_err() {
        println!("Åpne adressen over i nettleseren.");
    }
}

fn json_hode() -> Header {
    Header::from_bytes(&b"Content-Type"[..], &b"application/json; charset=utf-8"[..]).unwrap()
}

fn svar_json(f: Request, kode: u16, v: Value) {
    let _ = f.respond(Response::from_string(v.to_string()).with_status_code(kode).with_header(json_hode()));
}

fn hode<'a>(f: &'a Request, navn: &str) -> Option<&'a str> {
    f.headers().iter().find(|h| h.field.as_str().as_str().eq_ignore_ascii_case(navn)).map(|h| h.value.as_str())
}

fn behandle(mut f: Request, rot: &Path, python: &str, nokkel: &str, port: u16) {
    // Avvis alt som ikke er adressert til denne tjeneren (vern mot DNS-rebinding).
    let vert = hode(&f, "Host").unwrap_or("").to_string();
    if vert != format!("127.0.0.1:{port}") && vert != format!("localhost:{port}") {
        return svar_json(f, 403, json!({"feil": "Ukjent vert."}));
    }
    let url = f.url().to_string();
    let sti = url.split('?').next().unwrap_or("/").to_string();
    let i_adresse = url.split('?').nth(1).unwrap_or("").split('&').any(|p| p == format!("n={nokkel}"));
    let i_hode = hode(&f, "X-Bodil-Nokkel") == Some(nokkel);

    match (f.method().clone(), sti.as_str()) {
        (Method::Get, "/") if i_adresse => {
            let h = Header::from_bytes(&b"Content-Type"[..], &b"text/html; charset=utf-8"[..]).unwrap();
            let csp = Header::from_bytes(
                &b"Content-Security-Policy"[..],
                &b"default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; connect-src 'self'; base-uri 'none'; form-action 'none'"[..],
            )
            .unwrap();
            let _ = f.respond(Response::from_string(SIDE).with_header(h).with_header(csp));
        }
        (Method::Get, "/api/status") if i_hode => {
            let (ok, ut) = kjor(rot, python, &["scripts/bodil.py", "--json"]);
            match serde_json::from_str::<Value>(ut.trim()) {
                Ok(v) if ok => svar_json(f, 200, v),
                _ => svar_json(f, 500, json!({"feil": ut})),
            }
        }
        (Method::Post, "/api/kjor") if i_hode => {
            let mut kropp = String::new();
            if f.as_reader().take(4096).read_to_string(&mut kropp).is_err() {
                return svar_json(f, 400, json!({"feil": "Kunne ikke lese forespørselen."}));
            }
            let v: Value = serde_json::from_str(&kropp).unwrap_or(Value::Null);
            match kommando(&v) {
                Ok(arg) => {
                    let refs: Vec<&str> = arg.iter().map(String::as_str).collect();
                    let (ok, ut) = kjor(rot, python, &refs);
                    svar_json(f, 200, json!({"ok": ok, "utdata": ut}));
                }
                Err(e) => svar_json(f, 400, json!({"feil": e})),
            }
        }
        _ => svar_json(f, 404, json!({"feil": "Finnes ikke, eller mangler nøkkel."})),
    }
}

/// Oversetter en handling fra siden til en fast kommando. Bare disse kan kjøres,
/// og året må være et årstall: ingenting fra nettleseren går til et skall.
fn kommando(v: &Value) -> Result<Vec<String>, String> {
    let handling = v.get("handling").and_then(Value::as_str).unwrap_or("");
    let aar = || -> Result<String, String> {
        let a = v.get("aar").and_then(Value::as_u64).ok_or("Mangler år.")?;
        if (1900..=2999).contains(&a) { Ok(a.to_string()) } else { Err("Ugyldig år.".into()) }
    };
    match handling {
        "kontroller" => Ok(vec!["scripts/tla_sjekk.py".into(), aar()?]),
        "laas" => Ok(vec!["scripts/laas.py".into(), aar()?]),
        "kontroller_laas" => Ok(vec!["scripts/laas.py".into(), "--kontroller".into()]),
        "ny_nokkel" => Ok(vec!["scripts/sikre.py".into(), "--ny-nokkel".into()]),
        "sikre" => {
            let til = v.get("til").and_then(Value::as_str).unwrap_or("").trim().to_string();
            if til.is_empty() || til.starts_with('-') || til.contains('\0') {
                return Err("Oppgi mappa kopien skal ligge i.".into());
            }
            Ok(vec!["scripts/sikre.py".into(), aar()?, "--til".into(), til])
        }
        _ => Err("Ukjent handling.".into()),
    }
}

fn kjor(rot: &Path, python: &str, arg: &[&str]) -> (bool, String) {
    match Command::new(python).args(arg).current_dir(rot).env("PYTHONIOENCODING", "utf-8").output() {
        Ok(ut) => {
            let mut tekst = String::from_utf8_lossy(&ut.stdout).into_owned();
            let feil = String::from_utf8_lossy(&ut.stderr);
            // TLC skriver en JVM-merknad på stderr som ikke angår brukeren.
            for linje in feil.lines().filter(|l| !l.starts_with("Picked up ")) {
                tekst.push_str(linje);
                tekst.push('\n');
            }
            (ut.status.success(), tekst)
        }
        Err(e) => (false, format!("Kunne ikke starte {python}: {e}")),
    }
}

#[cfg(test)]
mod tester {
    use super::*;

    #[test]
    fn bare_kjente_handlinger() {
        assert_eq!(kommando(&json!({"handling": "kontroller", "aar": 2025})).unwrap(), ["scripts/tla_sjekk.py", "2025"]);
        assert_eq!(kommando(&json!({"handling": "laas", "aar": 2025})).unwrap(), ["scripts/laas.py", "2025"]);
        assert!(kommando(&json!({"handling": "rm", "aar": 2025})).is_err());
        assert!(kommando(&json!({"handling": "kontroller"})).is_err());
        assert!(kommando(&json!({"handling": "kontroller", "aar": "2025; rm -rf /"})).is_err());
        assert!(kommando(&json!({"handling": "kontroller", "aar": 12})).is_err());
    }

    #[test]
    fn sikre_krever_en_mappe_som_ikke_er_et_valg() {
        let k = kommando(&json!({"handling": "sikre", "aar": 2025, "til": "/tmp/kopi"})).unwrap();
        assert_eq!(k, ["scripts/sikre.py", "2025", "--til", "/tmp/kopi"]);
        assert!(kommando(&json!({"handling": "sikre", "aar": 2025, "til": ""})).is_err());
        assert!(kommando(&json!({"handling": "sikre", "aar": 2025, "til": "--ny-nokkel"})).is_err());
    }

    #[test]
    fn nokkelen_er_lang_og_ny_hver_gang() {
        let (a, b) = (tilfeldig_nokkel(), tilfeldig_nokkel());
        assert_eq!(a.len(), 48);
        assert_ne!(a, b);
    }
}
