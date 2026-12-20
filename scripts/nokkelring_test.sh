#!/bin/sh
# Prøver nøkkelringen mot en ekte GNOME Keyring i en egen D-Bus-økt (apt install gnome-keyring).
# Rører ikke din egen nøkkelring: økta og hjemmemappa er midlertidige.
set -eu
cd "$(dirname "$0")/.."
T=$(mktemp -d)
HOME="$T" XDG_DATA_HOME="$T/data" XDG_RUNTIME_DIR="$T" EKORN_NOKKELRING=1 dbus-run-session -- sh -c '
	printf proeve | gnome-keyring-daemon --unlock --components=secrets >/dev/null
	cargo test --release -p ekorn-app nokkelring'
