#!/usr/bin/env bash
# Kontrollerer at Rust-modellen (crates/core/src/modell.rs) og tla/Ekorn.tla er
# samme modell: Rust kjører tilfeldige hendelsesforløp, TLC kjører de samme.
# Trenger Java og tla2tools.jar (TLA2TOOLS_JAR eller tla/tla2tools.jar).
# Dette er en kontroll av koden. Brukere av Ekorn trenger den ikke.
#
#     scripts/rust_mot_tla.sh [antall forløp] [lengde]
set -euo pipefail
rot="$(cd "$(dirname "$0")/.." && pwd)"
jar="${TLA2TOOLS_JAR:-$rot/tla/tla2tools.jar}"
[ -f "$jar" ] || { echo "Fant ikke tla2tools.jar ($jar)." >&2; exit 2; }
command -v java >/dev/null || { echo "Fant ikke java." >&2; exit 2; }
antall="${1:-10}"; lengde="${2:-40}"
tmp="$(mktemp -d)"; trap 'rm -rf "$tmp"' EXIT
cargo build -q --release --manifest-path "$rot/Cargo.toml" -p ekorn-core --example rust_mot_tla
kjor() { # <mappe> -> TLCs utdata
  cp "$rot"/tla/{Ekorn,Spor,Rust}.tla "$1"/
  (cd "$1" && java -XX:+UseParallelGC -cp "$jar" tlc2.TLC -workers 1 -metadir "$1/states" -config RustData.cfg RustData.tla 2>&1) || true
}
for froe in $(seq 1 "$antall"); do
  m="$tmp/$froe"; mkdir -p "$m"
  "$rot/target/release/examples/rust_mot_tla" "$m" "$froe" "$lengde"
  ut="$(kjor "$m")"
  grep -q "No error has been found" <<<"$ut" || { echo "Frø $froe: Rust og TLA+ er uenige."; grep -E "Invariant|Error|i = " <<<"$ut" | head -20; exit 1; }
done
# Motprøve: en feil lagt inn med vilje skal fanges, ellers sier ikke kontrollen noe.
for feil in tilstand vakt; do
  m="$tmp/feil-$feil"; mkdir -p "$m"
  EKORN_TLA_FEIL=$feil "$rot/target/release/examples/rust_mot_tla" "$m" 1 "$lengde" >/dev/null
  forventet=$([ "$feil" = tilstand ] && echo RustStemmer || echo RustVakter)
  kjor "$m" | grep -q "Invariant $forventet is violated" || { echo "Motprøven «$feil» ble ikke fanget av $forventet."; exit 1; }
done
echo "OK: $antall forløp à $lengde hendelser stemmer med tla/Ekorn.tla, og begge motprøvene ble fanget."
