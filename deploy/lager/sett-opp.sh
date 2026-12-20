#!/bin/sh
# Setter opp et lagringssted for venner på denne maskinen (docs/lager-drift.md).
#
#   ./sett-opp.sh s3.dittdomene.no admin.dittdomene.no 100G
#
# Et lagringssted alle kan bruke, uten invitasjoner (da kjører også påmeldingen):
#
#   ./sett-opp.sh s3.dittdomene.no admin.dittdomene.no 100G aapent "Ekorns lager" "Ola, ola@example.no" 200
#
# De tre siste er navnet folk ser, hvem som driver og hvordan de nås, og plassen per selskap
# i MB (200 når den ikke er oppgitt).
#
# Sikkerhetskopi hver natt, til en annen disk eller en annen maskin (se kopi.sh):
#
#   KOPI_TIL=/mnt/annen-disk/ekorn-lager ./sett-opp.sh s3.dittdomene.no admin.dittdomene.no 100G aapent …
#
# Begge navnene må peke på maskinen (DNS) før Caddy kan hente sertifikater. Kapasiteten er
# hvor mye av disken Garage kan bruke. Skriptet lager garage.toml med nye hemmeligheter
# (én gang: en fil som finnes, skrives aldri over), starter tjenesten og tildeler lagringen.
# Til slutt skriver det admin-tokenet, som du limer inn i Ekorn. Ingenting sendes noe sted.
set -eu

S3_VERT=${1:?Oppgi S3-adressen, for eksempel s3.dittdomene.no}
ADMIN_VERT=${2:?Oppgi admin-adressen, for eksempel admin.dittdomene.no}
KAPASITET=${3:-100G}
AAPENT=${4:-}
NAVN=${5:-Ekorns lager}
KONTAKT=${6:-}
KVOTE_MB=${7:-200}
# Der ferdige Ekorn-programmer lastes ned fra, når ./ekorn ikke ligger her fra før.
UTGIVELSER=${UTGIVELSER:-https://github.com/mmichelli/ekorn/releases}
# Hvordan garage-kommandoen kjøres. Testene setter den til et lokalt program.
GARAGE=${GARAGE:-docker compose exec -T garage /garage}
cd "$(dirname "$0")"

if [ ! -f garage.toml ]; then
	umask 077
	cat > garage.toml <<TOML
metadata_dir = "/var/lib/garage/meta"
data_dir = "/var/lib/garage/data"
db_engine = "sqlite"
replication_factor = 1
rpc_bind_addr = "[::]:3901"
rpc_public_addr = "127.0.0.1:3901"
rpc_secret = "$(openssl rand -hex 32)"

[s3_api]
s3_region = "garage"
api_bind_addr = "[::]:3900"

[admin]
api_bind_addr = "[::]:3903"
admin_token = "$(openssl rand -base64 32 | tr -d '\n=+/')"
TOML
	echo "Laget garage.toml med nye hemmeligheter. Ta vare på fila: den er nøkkelen til tjeneren."
fi

TOKEN=$(sed -n 's/^admin_token = "\(.*\)"$/\1/p' garage.toml)

if [ "$AAPENT" = aapent ]; then
	case "$KVOTE_MB" in '' | *[!0-9]*) echo "Plassen per selskap skal være et tall i MB, for eksempel 200."; exit 1 ;; esac
	[ -n "$KONTAKT" ] || { echo "Oppgi hvem som driver stedet og hvordan de nås, for eksempel \"Ola, ola@example.no\"."; exit 1; }
	# Påmeldingen er Ekorn selv. Ligger programmet her, brukes det. Ellers hentes siste utgivelse.
	if [ ! -x ekorn ]; then
		TAG=$(curl -fsSL -o /dev/null -w '%{url_effective}' "$UTGIVELSER/latest" | sed 's|.*/||')
		[ -n "$TAG" ] && [ "$TAG" != latest ] || { echo "Fant ingen utgivelse av Ekorn å laste ned. Legg programmet ekorn (Linux) i denne mappa og kjør skriptet på nytt."; exit 1; }
		FIL="ekorn-$TAG-linux-x86_64"
		curl -fsSL -o "$FIL.tar.gz" "$UTGIVELSER/download/$TAG/$FIL.tar.gz"
		curl -fsSL -o "$FIL.tar.gz.sha256" "$UTGIVELSER/download/$TAG/$FIL.tar.gz.sha256"
		sha256sum -c "$FIL.tar.gz.sha256" >/dev/null || { echo "Sjekksummen til $FIL.tar.gz stemmer ikke. Ingenting er satt opp."; exit 1; }
		tar xzf "$FIL.tar.gz" "$FIL/ekorn" && mv "$FIL/ekorn" ekorn && rmdir "$FIL" && rm "$FIL.tar.gz" "$FIL.tar.gz.sha256"
		chmod +x ekorn
		echo "Lastet ned Ekorn $TAG."
	fi
	# Oppsettet påmeldingen leser. Tokenet står ikke her: det går inn som miljøvariabel.
	mkdir -p paamelding
	q() { printf '%s' "$1" | sed 's/\\/\\\\/g; s/"/\\"/g'; }
	cat > paamelding/drift.yaml <<YAML
navn: "$(q "$NAVN")"
admin: "${ADMIN_INTERNT:-http://garage:3903}"
s3: "https://$S3_VERT"
region: "garage"
land: "NO"
kontakt: "$(q "$KONTAKT")"
kvote_mb: $KVOTE_MB
YAML
fi

if [ -z "${UTEN_DOCKER:-}" ]; then
	umask 077
	printf 'S3_VERT=%s\nADMIN_VERT=%s\n' "$S3_VERT" "$ADMIN_VERT" > .env
	mkdir -p data/meta data/data data/caddy
	if [ "$AAPENT" = aapent ]; then
		printf 'EKORN_DRIFT_TOKEN=%s\nCOMPOSE_PROFILES=aapent\n' "$TOKEN" >> .env
	fi
	docker compose up -d
fi

# Vent til Garage svarer (status krever en tjener som kjører), og tildel lagringen hvis det
# ikke er gjort.
i=0
until $GARAGE status >/dev/null 2>&1; do
	i=$((i + 1))
	[ "$i" -lt 60 ] || { echo "Garage svarte ikke. Se docker compose logs garage."; exit 1; }
	sleep 1
done
NODE=$($GARAGE node id -q)
NODE=${NODE%%@*}
LAYOUT=$($GARAGE layout show)
if echo "$LAYOUT" | grep -q "No nodes currently have a role"; then
	$GARAGE layout assign -z hjemme -c "$KAPASITET" "$NODE" >/dev/null
	$GARAGE layout apply --version 1 >/dev/null
	echo "Tildelte $KAPASITET til lagringen."
fi

# Sikkerhetskopien: én gang nå, og så hver natt. Uten KOPI_TIL sies det fra at den mangler.
if [ -n "${KOPI_TIL:-}" ]; then
	./kopi.sh "$KOPI_TIL"
	LINJE="17 3 * * * root $(pwd)/kopi.sh '$KOPI_TIL' >> $(pwd)/kopi.log 2>&1"
	if [ -z "${UTEN_DOCKER:-}" ] && [ -d /etc/cron.d ] && [ -w /etc/cron.d ]; then
		printf '%s\n' "$LINJE" > /etc/cron.d/ekorn-lager
		echo "Sikkerhetskopien tas hver natt kl. 03.17 (/etc/cron.d/ekorn-lager)."
	else
		echo "Legg denne linja i /etc/cron.d/ekorn-lager, så tas sikkerhetskopien hver natt:"
		echo "  $LINJE"
	fi
else
	echo "Tjeneren har ingen sikkerhetskopi. Kjør skriptet igjen med KOPI_TIL=<mappe på en annen disk, eller bruker@maskin:mappe>."
fi

if [ "$AAPENT" = aapent ]; then
	cat <<TEKST

Påmeldingen kjører. Alle med en Ekorn kan nå få en egen plass på $KVOTE_MB MB:

  I vinduet:    Lagring, «En invitasjon», og lim inn https://$S3_VERT
  I terminalen: ekorn lager bli-med --adresse https://$S3_VERT

Skal dette være stedet Ekorn foreslår for alle, bygges Ekorn med
EKORN_STANDARD_LAGER=https://$S3_VERT (docs/lager-drift.md).
TEKST
fi
cat <<TEKST

Ferdig. I Ekorn: Lagring, «Driv et lagringssted for venner …», og fyll inn:

  S3-adressen:    https://$S3_VERT
  Admin-adressen: https://$ADMIN_VERT
  Region:         garage
  Admin-token:    $TOKEN

Tokenet gir full tilgang til tjeneren. Lim det inn i Ekorn, og ikke send det til noen.
TEKST
