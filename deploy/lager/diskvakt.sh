#!/bin/sh
# Sier fra når disken til lagringsstedet begynner å bli full (docs/lager-drift.md). Er den helt
# full, stopper Garage, og ingen får lagt inn eller hentet kopiene sine.
#
#   ./diskvakt.sh
#
# Er mer enn DISK_GRENSE prosent (80) brukt, skrives det til systemloggen (journalctl -t
# ekorn-lager -p crit) og til skjermen, som cron sender på e-post der maskinen kan det. Ligger
# det en adresse i hemmelig/varsel (sett-opp.sh, VARSEL_URL), sendes linja dit også.
# Avslutter med 1 når grensen er passert.
#
# ./sett-opp.sh legger skriptet i cron, én gang i timen, som en kopi bare root kan endre.
set -eu

cd "${LAGER:-$(dirname "$0")}"
DATA=${DATA:-data}
GRENSE=${DISK_GRENSE:-80}

full=
for m in "$DATA/data" "$DATA/meta"; do
	brukt=$(df -P "$m" | awk 'NR == 2 { sub("%", "", $5); print $5 }')
	[ "$brukt" -lt "$GRENSE" ] || full="$full $m er $brukt % full."
done
[ -n "$full" ] || exit 0

linje="Lagringsstedet på $(uname -n):$full Gjør disken større eller steng for nye plasser før den er full (docs/lager-drift.md)."
echo "$linje"
command -v logger >/dev/null && logger -t ekorn-lager -p daemon.crit -- "$linje"
# Adressen leses fra en fil bare root kan lese: den kan være hemmelig, og står da ikke i cron.
if [ -s hemmelig/varsel ]; then
	curl --proto =https --max-time 20 -fsS -o /dev/null --data-binary "$linje" "$(cat hemmelig/varsel)" || echo "Varselet kunne ikke sendes til adressen i hemmelig/varsel."
fi
exit 1
