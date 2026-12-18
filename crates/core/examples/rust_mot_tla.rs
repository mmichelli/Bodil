//! Skriver RustData.tla og RustData.cfg for scripts/rust_mot_tla.sh.
//!
//!     cargo run --example rust_mot_tla -- <mappe> [frø] [lengde]
//!
//! Med BODIL_TLA_FEIL=1 skrives én tilstand feil med vilje, for å vise at TLC fanger det.

use bodil_core::tla;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mappe = std::path::PathBuf::from(args.first().expect("oppgi en mappe"));
    let froe = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(1);
    let lengde = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(40);
    let (a, spor, mut tilstander, mut proever) = tla::tilfeldig_forloep(froe, lengde, 6);
    match std::env::var("BODIL_TLA_FEIL").as_deref() {
        Ok("tilstand") => tilstander[lengde / 2].bal.bank += 1,
        Ok("vakt") => {
            let p = proever.iter_mut().flatten().next().expect("minst én prøve");
            p.1 = !p.1;
        }
        _ => {}
    }
    let (modul, cfg) = tla::modul(&a, &spor, &tilstander, &proever);
    std::fs::create_dir_all(&mappe).unwrap();
    std::fs::write(mappe.join("RustData.tla"), modul).unwrap();
    std::fs::write(mappe.join("RustData.cfg"), cfg).unwrap();
    println!("{} hendelser og {} prøvde vakter, frø {froe}.", spor.len(), proever.iter().map(Vec::len).sum::<usize>());
}
