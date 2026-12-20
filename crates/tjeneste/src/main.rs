//! `ekorn-tjeneste`: Ekorn som hjelpeprogram for appene på Mac og Windows. Appen starter
//! det og snakker med det over standard inn og ut, ett JSON-objekt per linje
//! (`docs/tjeneste.md`).

fn main() {
    ekorn_tjeneste::kjoer(std::io::BufReader::new(std::io::stdin()), std::io::stdout(), ekorn_tjeneste::nett());
}
