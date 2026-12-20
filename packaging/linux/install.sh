#!/usr/bin/env bash
# Installer Ekorn for denne brukeren (uten root). Vinduet trenger GTK 4 og
# libadwaita, som GNOME og de fleste skrivebord har fra før.
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
LIB="$HOME/.local/lib/ekorn"
DATA="${XDG_DATA_HOME:-$HOME/.local/share}"
mkdir -p "$HOME/.local/lib" "$HOME/.local/bin" "$DATA/applications" "$DATA/icons/hicolor/256x256/apps"
# Programmene settes sammen ved siden av og tar plassen til de gamle i ett, så en
# installasjon som stopper halvveis (full disk) lar den forrige versjonen stå.
rm -rf "$LIB.new" && mkdir "$LIB.new"
install -m755 "$HERE/ekorn" "$HERE/ekorn-app" "$HERE/ekorn-mcp" "$LIB.new/"
rm -rf "$LIB.old"
if [ -d "$LIB" ]; then mv "$LIB" "$LIB.old"; fi
mv "$LIB.new" "$LIB"
rm -rf "$LIB.old"
for p in ekorn ekorn-app ekorn-mcp; do ln -sf "$LIB/$p" "$HOME/.local/bin/$p"; done
install -m644 "$HERE/ekorn-256.png" "$DATA/icons/hicolor/256x256/apps/no.michelli.Ekorn.png"
sed "s|^Exec=.*|Exec=$LIB/ekorn-app|" "$HERE/no.michelli.Ekorn.desktop" > "$DATA/applications/no.michelli.Ekorn.desktop"
command -v update-desktop-database >/dev/null && update-desktop-database "$DATA/applications" 2>/dev/null || true
echo "Ekorn er installert. Start den fra programmenyen, eller kjør ekorn-app (vinduet) eller ekorn (terminalen)."
echo "Ekorn is installed. Start it from your applications, or run ekorn-app (the window) or ekorn (the terminal)."
