#!/usr/bin/env bash
# Mapper med eksempelselskapet i flere tilstander, til skjermbildene av appene på Windows
# og Mac. Alt går gjennom hjelpeprogrammet, slik en app ville gjort det.
#
#   scripts/demo-mapper.sh <ekorn-tjeneste> <mappe>
#
# Hjelpeprogrammet skal være bygget med `--features falsk-transport`: sendingen i
# testmiljøet går da til en falsk transport, og ingenting forlater maskinen.
#
# Under <mappe> lages:
#   tom/         en tom regnskapsmappe
#   bank/        selskapet og 2025, uten fila fra banken
#   spoersmaal/  2025 med fila fra banken, ved første spørsmål i veiviseren
#   ferdig/      alle spørsmålene svart, regnskapet ikke skrevet
#   holding/     2025 ført, protokoll og filer laget, aksjonærregisteret sendt i testmiljøet
#   laast/       som holding/, med 2025 låst
#   uferdig/     selskapet lagret fra skjemaet med to aksjonærer og en åpningsbalanse som
#                ikke går opp ennå (syntetiske fødselsnumre)
# og miljøet appen skal startes med, i <mappe>/miljo.env (EKORN_UTSEENDE, EKORN_OPPSETT,
# EKORN_LAGER, EKORN_NOKKEL), så ingenting havner der eierens egne filer ligger.
set -euo pipefail
tjeneste=$1
ut=$2
rot=$(cd "$(dirname "$0")/.." && pwd)

# Stier som både Rust og JSON tåler, også på Windows: C:/… i stedet for C:\….
sti() { if command -v cygpath >/dev/null; then cygpath -m "$1"; else echo "$1"; fi; }

rm -rf "$ut"
mkdir -p "$ut"/{tom,bank,spoersmaal,ferdig,holding,laast,uferdig,utseende,maskinporten,lager,nokkel,kopier}
U=$(sti "$ut")
export EKORN_UTSEENDE="$U/utseende" EKORN_OPPSETT="$U/maskinporten" EKORN_LAGER="$U/lager" EKORN_NOKKEL="$U/nokkel/ekorn-nokkel.txt" EKORN_SPRAK=nb
unset EKORN_MAPPE
printf 'EKORN_UTSEENDE=%s\nEKORN_OPPSETT=%s\nEKORN_LAGER=%s\nEKORN_NOKKEL=%s\n' "$EKORN_UTSEENDE" "$EKORN_OPPSETT" "$EKORN_LAGER" "$EKORN_NOKKEL" >"$ut/miljo.env"

cp "$rot/bankeksport.example.csv" "$ut/bank.csv"
for m in bank spoersmaal ferdig holding; do
  cp "$rot/selskap.example.yaml" "$ut/$m/selskap.yaml"
  mkdir "$ut/$m/2025"
done

# Kjører linjene på standard inn gjennom hjelpeprogrammet med mappa åpen, og stopper på
# det første svaret som ikke er ok.
kjoer() {
  local mappe=$1
  EKORN_MAPPE="$U/$mappe" "$tjeneste" | while IFS= read -r linje; do
    case $linje in
      *'"ok":false'*) echo "demo-mapper: $mappe: ${linje:0:400}" >&2; exit 1 ;;
    esac
  done
}

# Svarer på en dialog som eieren gjør: kommandoen med det eieren skrev og avtrykket dialogen
# hadde av det den viste.
#   bekreft <mappe> <feltene som åpner dialogen> <kommandoen uten «}»>
bekreft() {
  local avtrykk
  avtrykk=$(echo '{"cmd":"dialog",'"$2"'}' | EKORN_MAPPE="$U/$1" "$tjeneste" | grep -o '"avtrykk":"[0-9a-f]*"' | head -1)
  echo "$3,$avtrykk}" | kjoer "$1"
}

# Svarene i veiviseren for eksempelselskapet, som i crates/tjeneste/tests/okt.rs.
svar() {
  echo '{"cmd":"veiviser_bank","aar":2025,"path":"'"$U/bank.csv"'"}'
  for s in \
    '"valg":"ingen"' \
    '"valg":"tall","felt":{"andre_driftskostnader":"100"}' \
    '"valg":"stemmer"' \
    '"valg":"laan_inn"' \
    '"valg":"vedtatt","felt":{"vedtaksdato":"2025-06-01","slag":"ordinaert","fjor_godkjent":"2025-06-01"}' \
    '"valg":"nei"' \
    '"valg":"nei"' \
    '"valg":"ja"' \
    '"valg":"langsiktig"' \
    '"valg":"oppgi","felt":{"belop":"67413"}' \
    '"valg":"ingen"' \
    '"valg":"ingen"'; do
    echo '{"cmd":"veiviser_svar","aar":2025,'"$s"'}'
  done
}

echo '{"cmd":"veiviser_bank","aar":2025,"path":"'"$U/bank.csv"'"}' | kjoer spoersmaal
svar | kjoer ferdig
{
  svar
  echo '{"cmd":"veiviser_skriv","aar":2025}'
  echo '{"cmd":"protokoll","aar":2025,"dato":"20.05.2026"}'
  echo '{"cmd":"tallgrunnlag","aar":2025,"verdi":"50000"}'
  echo '{"cmd":"filer","aar":2025}'
  echo '{"cmd":"send_lag_noekkel","bekreftelse":"nøkkel"}'
  echo '{"cmd":"send_lagre_klient","klient_id":"demo-klient","kid":"demo-kid"}'
} | kjoer holding
bekreft holding '"hva":"send","aar":2025,"dokument":"aksjonaerregister"' '{"cmd":"send","aar":2025,"hva":"aksjonaerregister","bekreftelse":"send"'

cp -r "$ut/holding/." "$ut/laast/"
bekreft laast '"hva":"laas","aar":2025' '{"cmd":"laas","aar":2025,"bekreftelse":"2025"'
echo '{"cmd":"lager_mappe","path":"'"$U/kopier"'","land":"NO","bekreftelse":"legg til"}' | kjoer laast

# Selskapet fra skjemaet: to aksjonærer, og bare bankinnskuddet i åpningsbalansen.
echo '{"cmd":"skjema_lagre","felt":{"navn":"Fjellbekk Invest AS","org_nummer":"915429882","stiftelsesdato":"14.03.2022","aksjekapital":"30000","antall_aksjer":"300","adresse":"Bekkveien 2, 0450 Oslo","leder":"Jonas Fjell","epost":"jonas@example.no","bankinnskudd":"12000"},"aksjonaerer":[{"navn":"Jonas Fjell","fodselsnummer":"24847799354","antall_aksjer":"200"},{"navn":"Ida Fjell","fodselsnummer":"15876510089","antall_aksjer":"100"}]}' | kjoer uferdig

# Mappene som er brukt, til «Bytt selskap» og startskjermen: holding sist, så den står først.
for m in tom laast holding; do echo '{"cmd":"state"}' | kjoer $m; done
echo "demo-mapper: ferdig i $U"
