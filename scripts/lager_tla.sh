#!/usr/bin/env bash
# Modellsjekker tla/Lager.tla (kryptert oppbevaring hos flere lagre, docs/lager-plan.md), og viser at hver vakt
# i utformingen trengs: hver motprøve fjerner én vakt, og TLC skal da finne et brudd på
# invarianten vakta beskytter. Finner den ikke bruddet, er vakta (eller invarianten) tom.
# Trenger Java og tla2tools.jar (TLA2TOOLS_JAR eller tla/tla2tools.jar).
# Dette er en kontroll av utformingen. Brukere av Ekorn trenger den ikke.
set -euo pipefail
rot="$(cd "$(dirname "$0")/.." && pwd)"
jar="${TLA2TOOLS_JAR:-$rot/tla/tla2tools.jar}"
[ -f "$jar" ] || { echo "Fant ikke tla2tools.jar ($jar)." >&2; exit 2; }
command -v java >/dev/null || { echo "Fant ikke java." >&2; exit 2; }
tmp="$(mktemp -d)"; trap 'rm -rf "$tmp"' EXIT

kjor() { # <mappe> <cfg> -> TLCs utdata
  (cd "$1" && java -XX:+UseParallelGC -cp "$jar" tlc2.TLC -workers auto -metadir "$1/states" -config "$2" Lager.tla 2>&1) || true
}

m="$tmp/hel"; mkdir -p "$m"; cp "$rot"/tla/Lager.tla "$rot"/tla/MCLager.cfg "$m"/
ut="$(kjor "$m" MCLager.cfg)"
grep -q "No error has been found" <<<"$ut" || { echo "Lager.tla bryter en invariant:"; grep -E "Invariant|Error" <<<"$ut" | head; exit 1; }
tilstander="$(grep -oE '[0-9]+ distinct states found' <<<"$ut" | tail -1)"

# Motprøve: <navn> <invariant som skal brytes> <perl-uttrykk som fjerner vakta>
motproeve() {
  local navn="$1" inv="$2" endring="$3" m="$tmp/$1"
  mkdir -p "$m"; cp "$rot"/tla/Lager.tla "$m"/
  perl -0pi -e "$endring" "$m/Lager.tla"
  cmp -s "$rot/tla/Lager.tla" "$m/Lager.tla" && { echo "Motprøven «$navn» endret ingenting i Lager.tla."; exit 1; }
  sed "s/^INVARIANTS.*/INVARIANTS $inv/; /^    [A-Z][A-Za-z]*$/d" "$rot/tla/MCLager.cfg" > "$m/MC.cfg"
  kjor "$m" MC.cfg | grep -q "Invariant $inv is violated" || { echo "Motprøven «$navn» ble ikke fanget av $inv."; exit 1; }
  echo "  fanget: $navn ($inv)"
}

echo "Motprøver (hver fjerner én vakt):"
motproeve to-lagre-holder-ikke Varig 's/    \/\\ Cardinality\(lever \\cap i_lista\) >= 3\n//'
motproeve ingen-ny-kopi-i-kontrollen Varig 's/Cardinality\(ny\[a\]\) = Maks\(Cardinality\(Hele\(a\)\), Min2\(Cardinality\(lever \\cap i_lista\)\)\)/ny[a] = Hele(a)/'
motproeve endret-kopi-blir-liggende IngenEndretEtterKontroll 's/ELSE IF kopi\[l\]\[a\] = "endret" THEN "ingen"   \\\* den endrede kastes\n\s*//'
motproeve sletting-foer-fristen IngenSlettingFoerFristen 's/    \/\\ Utloept\(a\)\n    \/\\ kopi\x27 = \[kopi EXCEPT !\[l\]\[a\] = "ingen"\]/    \/\\ kopi\x27 = [kopi EXCEPT ![l][a] = "ingen"]/'
motproeve sikret-uten-svikt SikretErSant 's/kopi\[l\]\[a\] = "hel" \\\/ l \\in svikt/kopi[l][a] = "hel"/'

for inv in KanForsvinne KanSikres KanUtloepe; do
  m="$tmp/naas-$inv"; mkdir -p "$m"; cp "$rot"/tla/Lager.tla "$m"/
  sed "s/^INVARIANTS.*/INVARIANTS $inv/; /^    [A-Z][A-Za-z]*$/d" "$rot/tla/MCLager.cfg" > "$m/MC.cfg"
  kjor "$m" MC.cfg | grep -q "Invariant $inv is violated" || { echo "$inv brytes ikke: den delen av modellen nås aldri."; exit 1; }
done
echo "OK: Lager.tla holder ($tilstander), alle 5 motprøvene ble fanget, og svikt, sikring og utløpt oppbevaringstid nås."
