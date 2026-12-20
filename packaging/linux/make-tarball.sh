#!/usr/bin/env bash
# Pakk Linux-programmene med installasjonen:  packaging/linux/make-tarball.sh [navn]
# Bygg først (cargo build --release -p ekorn -p ekorn-app -p ekorn-mcp). Lager target/<navn>.tar.gz,
# som standard target/ekorn-linux-x86_64.tar.gz.
set -euo pipefail
cd "$(dirname "$0")/../.."
N="${1:-ekorn-linux-x86_64}"
D="target/$N"
rm -rf "$D"; mkdir -p "$D"
cp target/release/ekorn target/release/ekorn-app target/release/ekorn-mcp "$D/"
cp packaging/linux/no.michelli.Ekorn.desktop packaging/icons/ekorn-256.png packaging/linux/install.sh packaging/linux/uninstall.sh "$D/"
cp README.md LICENSE selskap.example.yaml "$D/"
cp selskap.example.en.yaml bankeksport.example.csv "$D/" 2>/dev/null || true
tar -C target -czf "target/$N.tar.gz" "$N"
echo "Laget target/$N.tar.gz"
