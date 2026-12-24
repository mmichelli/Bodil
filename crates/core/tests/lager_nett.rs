//! Tidsavbruddet mot en S3-tjener gjelder stillhet, ikke hvor lang tid overføringen tar. Tjeneren er
//! på denne maskinen: ingenting går ut på nettet.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::time::{Duration, Instant};

use ekorn_core::lager::s3::{Http, Nett};

/// En tjener som leser én forespørsel med `kropp` byte, `bit` byte om gangen med en pause mellom, og svarer.
fn treg_tjener(kropp: usize, bit: usize, pause: Duration, svarer: bool) -> String {
    let lytter = TcpListener::bind("127.0.0.1:0").unwrap();
    let adresse = format!("http://{}/fil", lytter.local_addr().unwrap());
    std::thread::spawn(move || {
        let (mut strom, _) = lytter.accept().unwrap();
        let (mut lest, mut buf) = (Vec::new(), vec![0u8; bit]);
        loop {
            let hode = lest.windows(4).position(|v| v == b"\r\n\r\n").map(|i| i + 4);
            if hode.is_some_and(|h| lest.len() >= h + kropp) {
                break;
            }
            let n = strom.read(&mut buf).unwrap_or(0);
            if n == 0 {
                return;
            }
            lest.extend_from_slice(&buf[..n]);
            std::thread::sleep(pause);
        }
        if !svarer {
            std::thread::sleep(Duration::from_secs(10));
            return;
        }
        // Svaret kommer også i biter.
        strom.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 6\r\n\r\n").unwrap();
        for b in b"fremme" {
            std::thread::sleep(Duration::from_millis(300));
            strom.write_all(&[*b]).unwrap();
        }
    });
    adresse
}

#[test]
fn en_treg_overfoering_faar_gjoere_seg_ferdig() {
    let data = vec![7u8; 12 << 20];
    let url = treg_tjener(data.len(), 1 << 20, Duration::from_millis(100), true);
    let start = Instant::now();
    let svar = Nett::med_frist(Duration::from_secs(1)).send("PUT", &url, &[], &data).unwrap();
    assert_eq!((svar.status, svar.kropp.as_slice()), (200, b"fremme".as_slice()));
    assert!(start.elapsed() > Duration::from_secs(2), "overføringen tok lengre tid enn fristen");
}

#[test]
fn en_tjener_som_blir_stille_gir_en_feil() {
    let url = treg_tjener(0, 1 << 16, Duration::ZERO, false);
    let start = Instant::now();
    assert!(Nett::med_frist(Duration::from_secs(1)).send("GET", &url, &[], &[]).is_err());
    assert!(start.elapsed() < Duration::from_secs(5));
}
