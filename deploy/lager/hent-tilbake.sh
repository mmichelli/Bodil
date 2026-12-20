#!/bin/sh
# Setter lagringsstedet opp igjen fra en sikkerhetskopi tatt med ./kopi.sh, på en maskin der
# data/ er tom (docs/lager-drift.md).
#
#   ./hent-tilbake.sh /mnt/annen-disk/ekorn-lager
#
# Henter metadata, datablokker og garage.toml, og gjør det siste øyeblikksbildet til
# databasen. Skriver aldri over noe: finnes data/meta fra før, stopper skriptet. Start
# tjenesten etterpå med ./sett-opp.sh, med de samme adressene som før.
set -eu

KILDE=${1:?Oppgi hvor sikkerhetskopien ligger: en mappe, eller bruker@maskin:mappe}
cd "$(dirname "$0")"
command -v rsync >/dev/null || { echo "Skriptet trenger rsync (apt install rsync). Ingenting er gjort."; exit 1; }
DATA=${DATA:-data}

[ -z "$(ls -A "$DATA/meta" 2>/dev/null)" ] || { echo "$DATA/meta er ikke tom. Ingenting er hentet: skriptet skriver aldri over en tjener som finnes."; exit 1; }
[ ! -f garage.toml ] || { echo "garage.toml finnes fra før. Flytt den unna først: sikkerhetskopien har sin egen."; exit 1; }
mkdir -p "$DATA/meta" "$DATA/data"
rsync -a "$KILDE/meta/" "$DATA/meta/"
rsync -a "$KILDE/data/" "$DATA/data/"
rsync -a "$KILDE/garage.toml" garage.toml
chmod 600 garage.toml

# Det nyeste øyeblikksbildet blir databasen (navnene er tidspunkter, så det siste er nyest).
SISTE=$(ls "$DATA/meta/snapshots" | sort | tail -n 1)
[ -n "$SISTE" ] || { echo "Sikkerhetskopien har ikke noe øyeblikksbilde av metadataene."; exit 1; }
if [ -d "$DATA/meta/snapshots/$SISTE" ]; then
	cp "$DATA/meta/snapshots/$SISTE/db.sqlite" "$DATA/meta/db.sqlite"
else
	cp "$DATA/meta/snapshots/$SISTE" "$DATA/meta/db.sqlite"
fi
cat <<TEKST
Hentet tilbake fra øyeblikksbildet $SISTE.

Start tjenesten med ./sett-opp.sh og de samme adressene som før. Det som ble lagret etter
øyeblikksbildet, er ikke med: be folk kjøre årskontrollen i Ekorn, så legger den kopiene
som mangler, tilbake.
TEKST
