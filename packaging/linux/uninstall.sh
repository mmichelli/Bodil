#!/usr/bin/env bash
# Fjern programmet. Regnskapsmappene dine og innstillingene står igjen.
set -euo pipefail
DATA="${XDG_DATA_HOME:-$HOME/.local/share}"
rm -rf "$HOME/.local/lib/ekorn" "$HOME/.local/bin/ekorn" "$HOME/.local/bin/ekorn-app" "$HOME/.local/bin/ekorn-mcp" \
  "$DATA/applications/no.michelli.Ekorn.desktop" "$DATA/icons/hicolor/256x256/apps/no.michelli.Ekorn.png"
echo "Ekorn er fjernet. Regnskapet ditt ligger der du hadde det. / Ekorn is removed. Your accounts are where you kept them."
