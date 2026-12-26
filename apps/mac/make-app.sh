#!/usr/bin/env bash
# Bygger «Ekorn.app» av Swift-pakken og Rust-programmene, og en diskfil å dele ut.
# Kjøres på en Mac med Xcode og Rust, fra roten av repoet:
#   apps/mac/make-app.sh
# Med UNIVERSELL=1 virker appen både på Apple silicon og Intel (rustup må ha begge målene).
# Appen har ingen logikk selv: den starter ekorn-tjeneste (docs/tjeneste.md) og tegner det
# den får. Prøvefunksjonen falsk-transport er aldri med i det som bygges her.
set -euo pipefail
cd "$(dirname "$0")/../.."
VERSJON=$(sed -n '/^\[workspace.package\]/,/^\[/s/^version *= *"\(.*\)"/\1/p' Cargo.toml)
PROGRAMMER=(ekorn-tjeneste ekorn ekorn-mcp)
MAAL=(); ARKITEKTUR=()
if [ "${UNIVERSELL:-}" = 1 ]; then
  MAAL=(--target aarch64-apple-darwin --target x86_64-apple-darwin)
  ARKITEKTUR=(--arch arm64 --arch x86_64)
fi
# ${X[@]+…}: bash 3.2 på macOS stopper på en tom liste med set -u.
cargo build --release --locked "${PROGRAMMER[@]/#/-p}" ${MAAL[@]+"${MAAL[@]}"}
swift build -c release --package-path apps/mac ${ARKITEKTUR[@]+"${ARKITEKTUR[@]}"}
SWIFT_UT=$(swift build -c release --package-path apps/mac ${ARKITEKTUR[@]+"${ARKITEKTUR[@]}"} --show-bin-path)
APP="target/Ekorn.app/Contents"
rm -rf "target/Ekorn.app"; mkdir -p "$APP/MacOS" "$APP/Resources"
# Ikonet, i størrelsene macOS vil ha. Mac-utgaven har luften rundt som macOS-ikoner har.
ICONS=target/Ekorn.iconset; rm -rf "$ICONS"; mkdir -p "$ICONS"
for s in 16 32 128 256 512; do
  sips -z $s $s packaging/icons/ekorn-mac-1024.png --out "$ICONS/icon_${s}x${s}.png" >/dev/null
  sips -z $((s*2)) $((s*2)) packaging/icons/ekorn-mac-1024.png --out "$ICONS/icon_${s}x${s}@2x.png" >/dev/null
done
iconutil -c icns "$ICONS" -o "$APP/Resources/Ekorn.icns"
# Appen heter EkornApp inni pakken: filsystemet skiller ikke Ekorn fra terminalprogrammet ekorn.
cp "$SWIFT_UT/Ekorn" "$APP/MacOS/EkornApp"
for p in "${PROGRAMMER[@]}"; do
  if [ "${UNIVERSELL:-}" = 1 ]; then
    lipo -create "target/aarch64-apple-darwin/release/$p" "target/x86_64-apple-darwin/release/$p" -output "$APP/MacOS/$p"
  else
    cp "target/release/$p" "$APP/MacOS/"
  fi
done
cat > "$APP/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleName</key><string>Ekorn</string>
<key>CFBundleDisplayName</key><string>Ekorn</string>
<key>CFBundleIdentifier</key><string>no.michelli.Ekorn</string>
<key>CFBundleExecutable</key><string>EkornApp</string>
<key>CFBundleIconFile</key><string>Ekorn</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>$VERSJON</string>
<key>CFBundleVersion</key><string>$VERSJON</string>
<key>CFBundleDevelopmentRegion</key><string>nb</string>
<key>CFBundleLocalizations</key><array><string>nb</string><string>en</string></array>
<key>LSApplicationCategoryType</key><string>public.app-category.finance</string>
<key>LSMinimumSystemVersion</key><string>14.0</string>
<key>NSHighResolutionCapable</key><true/>
<key>NSHumanReadableCopyright</key><string>MIT</string>
</dict></plist>
PLIST
codesign --force --deep -s - "target/Ekorn.app"
echo "Bygget target/Ekorn.app ($VERSJON)"
# En diskfil å dele ut: åpne den og dra appen til Programmer.
DMG=target/dmg; rm -rf "$DMG" target/Ekorn.dmg; mkdir -p "$DMG"
cp -R "target/Ekorn.app" "$DMG/"; ln -s /Applications "$DMG/Applications"
# hdiutil kan feile forbigående på GitHubs Mac-maskiner (ofte «Resource busy» mens systemet
# ennå leser mappa). Prøv derfor noen ganger, og vis meldingen fra hdiutil hver gang.
for forsoek in 1 2 3 4; do
  if hdiutil create -volname "Ekorn" -srcfolder "$DMG" -ov -format UDZO target/Ekorn.dmg; then
    break
  fi
  if [ "$forsoek" = 4 ]; then
    echo "Kunne ikke lage target/Ekorn.dmg etter fire forsøk." >&2
    exit 1
  fi
  echo "hdiutil feilet (forsøk $forsoek). Venter og prøver igjen." >&2
  sleep $((forsoek * 5))
done
echo "Bygget target/Ekorn.dmg"
