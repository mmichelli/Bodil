#!/bin/sh
# Tar sikkerhetskopi av lagringsstedet (docs/lager-drift.md), og skriver ned at det er gjort.
#
#   ./kopi.sh /mnt/annen-disk/ekorn-lager
#   ./kopi.sh bruker@annen-maskin:ekorn-lager
#
# Målet er en mappe på en annen disk, eller en annen maskin over ssh (rsync). Kopien har
# Garages metadata (et øyeblikksbilde tatt av Garage selv), alle datablokkene og garage.toml.
# Det folk har lagret, er kryptert fra før. garage.toml har hemmelighetene til tjeneren, så
# målet skal være et sted bare du kommer til.
#
# Ingenting slettes i målet uten at det er borte her i minst to øyeblikksbilder. Går noe galt,
# skrives ingen dato, og Ekorn hos folk viser den forrige. Kjør skriptet hver natt:
# ./sett-opp.sh setter det opp når KOPI_TIL er oppgitt. Cron kjører da en kopi av skriptet i
# /usr/local/lib/ekorn-lager, som bare root kan endre, med LAGER satt til mappa med tjeneren
# og LOGG til /var/log/ekorn-lager-kopi.log.
set -eu

MAAL=${1:?Oppgi hvor sikkerhetskopien skal ligge: en mappe på en annen disk, eller bruker@maskin:mappe}
cd "${LAGER:-$(dirname "$0")}"
LOGG=${LOGG:-kopi.log}
command -v rsync >/dev/null || { echo "Skriptet trenger rsync (apt install rsync). Ingenting er gjort."; exit 1; }
GARAGE=${GARAGE:-docker compose exec -T garage /garage}
DATA=${DATA:-data}

# Hver linje får tidspunkt, så loggen viser når hver sikkerhetskopi ble tatt, og når en
# mislyktes. Loggen holdes kort: de siste 2000 linjene.
naa() { date '+%Y-%m-%d %H:%M:%S'; }
ferdig() {
	kode=$?
	[ "$kode" -eq 0 ] || echo "$(naa) Sikkerhetskopien til $MAAL mislyktes (kode $kode). Datoen Ekorn viser, er ikke flyttet."
}
trap ferdig EXIT
if [ -f "$LOGG" ] && [ "$(wc -l < "$LOGG")" -gt 2000 ]; then
	kort=$(mktemp)
	tail -n 2000 "$LOGG" > "$kort" && cat "$kort" > "$LOGG"
	rm -f "$kort"
fi
echo "$(naa) Sikkerhetskopi til $MAAL begynner."

[ -d "$DATA/meta" ] && [ -d "$DATA/data" ] || { echo "Fant ikke $DATA/meta og $DATA/data. Er lagringsstedet satt opp her?"; exit 1; }
case "$MAAL" in
*:*) ;;
*) mkdir -p "$MAAL" ;;
esac

# Garage tar et helt øyeblikksbilde av metadataene mens tjeneren går. Det legges i
# meta/snapshots, og Garage rydder selv bort de eldste.
$GARAGE meta snapshot >/dev/null
[ -n "$(ls -A "$DATA/meta/snapshots" 2>/dev/null)" ] || { echo "Garage laget ikke noe øyeblikksbilde. Ingenting er kopiert."; exit 1; }

# Metadata uten den levende databasen (øyeblikksbildet er den som kan brukes), så blokkene.
# Blokker slettes aldri i målet: en tom disk her skal ikke tømme sikkerhetskopien.
rsync -a --delete --exclude '/db.sqlite' --exclude '/db.sqlite-*' "$DATA/meta/" "$MAAL/meta/"
rsync -a "$DATA/data/" "$MAAL/data/"
rsync -a garage.toml "$MAAL/garage.toml"

# Datoen Ekorn hos folk får se. Bare når alt over gikk bra. Fila skrives under et navn ingen
# kan ha lagt der på forhånd (mktemp), og flyttes så på plass.
if [ -d paamelding ]; then
	ny=$(mktemp paamelding/.kopi.json.XXXXXX)
	printf '{"dato": "%s"}\n' "$(date +%Y-%m-%d)" > "$ny"
	chmod 0644 "$ny"
	mv -f "$ny" paamelding/kopi.json
fi
echo "$(naa) Sikkerhetskopien ligger i $MAAL: $(du -sh "$DATA/data" | cut -f1) data, øyeblikksbildet $(ls "$DATA/meta/snapshots" | sort | tail -n 1)."
