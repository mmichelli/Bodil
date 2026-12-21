#!/usr/bin/env bash
# Bygger nedlastingene på egen maskin (Linux), uten GitHub:  scripts/bygg-lokalt.sh [linux] [mac] [windows]
# Uten argumenter bygges alle tre. Filene legges i target/lokal/.
#
#   linux     terminalprogrammet, assistenttjeneren og vinduet, med install.sh
#   mac       terminalprogrammet og assistenttjeneren for Apple silicon, krysskompilert i en container
#   windows   terminalprogrammet og assistenttjeneren, krysskompilert i en container
#
# Mac-appen (SwiftUI) og Windows-appen (WinUI) kan ikke bygges her: de trenger Xcode og Windows
# (apps/mac/make-app.sh på en Mac, .github/workflows/windows.yml).
#
# Filene er til prøving. En utgivelse bygges av GitHub Actions fra taggen, for bare de filene får
# attesten som viser hvor de kommer fra.
set -euo pipefail
cd "$(dirname "$0")/.."
BILDE=ghcr.io/rust-cross/cargo-zigbuild@sha256:e98041d7748fa23021dc2ceabd710cf86548bdec7e934da7cc6c152f15566e69
VERSJON=$(git describe --tags --always --dirty)
UT=target/lokal
KRYSS=$PWD/target/kryss

# kryss <mål> <navn> <endelse på programmene>
kryss() {
  local maal=$1 navn=$2 ende=$3
  mkdir -p "$KRYSS/cargo" "$KRYSS/target"
  # Kildekoden er skrivebeskyttet i containeren; bare target/kryss kan skrives.
  docker run --rm --user "$(id -u):$(id -g)" \
    -v "$PWD:/kilde:ro" -v "$KRYSS/cargo:/cargo" -v "$KRYSS/target:/ut" \
    -e HOME=/tmp -e CARGO_HOME=/cargo -e CARGO_TARGET_DIR=/ut -w /kilde \
    "$BILDE" cargo zigbuild --release --locked --target "$maal" -p ekorn -p ekorn-mcp
  rm -rf "${UT:?}/$navn"; mkdir -p "$UT/$navn"
  cp "$KRYSS/target/$maal/release/ekorn$ende" "$KRYSS/target/$maal/release/ekorn-mcp$ende" "$UT/$navn/"
  cp README.md LICENSE selskap.example.yaml selskap.example.en.yaml bankeksport.example.csv "$UT/$navn/"
  tar -C "$UT" -czf "$UT/$navn.tar.gz" "$navn"
}

mkdir -p "$UT"
[ $# -gt 0 ] || set -- linux mac windows
for plattform in "$@"; do
  navn="ekorn-$VERSJON-$plattform"
  case "$plattform" in
    linux)
      cargo build --release --locked -p ekorn -p ekorn-mcp -p ekorn-app
      packaging/linux/make-tarball.sh "$navn"
      mv "target/$navn.tar.gz" "$UT/"
      ;;
    mac) kryss aarch64-apple-darwin "$navn" "" ;;
    windows) kryss x86_64-pc-windows-gnu "$navn" .exe ;;
    *) echo "Ukjent plattform: $plattform (linux, mac eller windows)" >&2; exit 2 ;;
  esac
  echo "Laget $UT/$navn.tar.gz"
done
