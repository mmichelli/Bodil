#!/bin/sh
# Setter opp et lagringssted for venner på denne maskinen (docs/lager-drift.md). Kjøres som root.
#
#   sudo ./sett-opp.sh s3.dittdomene.no admin.dittdomene.no 100G
#
# Et lagringssted alle kan bruke, uten invitasjoner (da kjører også påmeldingen):
#
#   sudo ./sett-opp.sh s3.dittdomene.no admin.dittdomene.no 100G aapent "Forrådet" "Ola, ola@example.no" 200
#
# De tre siste er navnet folk ser, hvem som driver og hvordan de nås, og plassen per selskap
# i MB (200 når den ikke er oppgitt).
#
# Valg som miljøvariabler:
#
#   KOPI_TIL=/mnt/annen-disk/ekorn-lager   sikkerhetskopi hver natt, til en annen disk eller
#                                          en annen maskin (bruker@maskin:mappe, se kopi.sh)
#   ADMIN_TILLAT="203.0.113.7/32"          adressene som når admin-API-et. Uten: ingen
#   EKORN_VERSJON=v1.7.0                   Ekorn-utgaven påmeldingen kjører
#   EKORN_SHA256=<sjekksum>                sjekksummen du har kontrollert selv, når gh ikke finnes
#   ROTER=1                                lager nye admin-tokener og tar bort de gamle
#   VARSEL_URL=https://ntfy.sh/<emne>      adressen som får beskjed når disken blir full (en
#                                          POST med én linje tekst). Huskes til neste gang
#
# Begge navnene må peke på maskinen (DNS) før Caddy kan hente sertifikater. Kapasiteten er
# hvor mye av disken Garage kan bruke. Skriptet lager garage.toml med nye hemmeligheter
# (én gang: en fil som finnes, skrives aldri over), starter tjenesten og tildeler lagringen.
# Til slutt skriver det et admin-token som bare kan det Ekorn trenger, og som du limer inn i
# Ekorn. Ingenting sendes noe sted.
set -eu

S3_VERT=${1:?Oppgi S3-adressen, for eksempel s3.dittdomene.no}
ADMIN_VERT=${2:?Oppgi admin-adressen, for eksempel admin.dittdomene.no}
KAPASITET=${3:-100G}
AAPENT=${4:-}
NAVN=${5:-Forrådet}
KONTAKT=${6:-}
KVOTE_MB=${7:-200}
# Utgaven påmeldingen kjører. Den står fast her, og byttes når skriptet kommer i en ny utgave:
# skriptet henter aldri «siste» av seg selv.
EKORN_VERSJON=${EKORN_VERSJON:-v1.7.0}
EKORN_SHA256=${EKORN_SHA256:-}
EKORN_REPO=${EKORN_REPO:-mmichelli/Ekorn}
ADMIN_TILLAT=${ADMIN_TILLAT:-}
ROTER=${ROTER:-}
# Filer en bøtte kan ha, det samme som MAKS_FILER i crates/core/src/lager/drift.rs.
MAKS_FILER=200
# Brukeren tjenestene kjører som i containerne (compose.yaml).
TJENESTE=10001
# Hvordan garage-kommandoen kjøres. Testene setter den til et lokalt program.
GARAGE=${GARAGE:-docker compose exec -T garage /garage}
# Admin-funksjonene Ekorn bruker (crates/core/src/lager/drift.rs). Påmeldingen trenger ikke
# helsesjekken. Ingen av tokenene kan lese nøklene til bøttene, lage nye tokener eller endre
# tildelingen av disken.
OMFANG_PAAMELDING=ListBuckets,GetBucketInfo,CreateBucket,CreateKey,AllowBucketKey,UpdateBucket,DeleteKey,DeleteBucket
OMFANG_EIER=GetClusterHealth,$OMFANG_PAAMELDING
cd "$(dirname "$0")"
LAGER=$(pwd)

stopp() { echo "$1 Ingenting er satt opp."; exit 1; }
# Det som havner i Caddyfile, .env eller cron, sjekkes tegn for tegn: et navn med linjeskift,
# klammer eller anførselstegn kunne ellers lagt inn oppsett eller kommandoer.
for v in "$S3_VERT" "$ADMIN_VERT"; do
	case "$v" in '' | *[!A-Za-z0-9.-]*) stopp "«$v» er ikke et vertsnavn (bare bokstaver, tall, punktum og bindestrek)." ;; esac
done
case "$KAPASITET" in '' | *[!0-9KMGTBi]*) stopp "Kapasiteten skal være et tall med enhet, for eksempel 100G." ;; esac
case "$ADMIN_TILLAT" in *[!0-9A-Fa-f.:/\ ]*) stopp "ADMIN_TILLAT skal være IP-adresser eller nett (203.0.113.7/32), skilt med mellomrom." ;; esac
case "${VARSEL_URL:-}" in '' | https://*) ;; *) stopp "VARSEL_URL skal begynne med https://." ;; esac
case "$EKORN_VERSJON" in v[0-9]*) ;; *) stopp "EKORN_VERSJON skal være en utgave, for eksempel v1.6.1." ;; esac
case "${EKORN_VERSJON#v}" in *[!0-9.]*) stopp "EKORN_VERSJON skal være en utgave, for eksempel v1.6.1." ;; esac
case "$EKORN_SHA256" in '') ;; *[!0-9a-f]*) stopp "EKORN_SHA256 skal være 64 tegn 0-9 og a-f." ;; *) [ ${#EKORN_SHA256} -eq 64 ] || stopp "EKORN_SHA256 skal være 64 tegn 0-9 og a-f." ;; esac
trygg_sti() { case "$1" in '' | *[!A-Za-z0-9._/@:+-]*) return 1 ;; esac; }
if [ -n "${KOPI_TIL:-}" ]; then
	trygg_sti "$KOPI_TIL" || stopp "KOPI_TIL kan bare ha bokstaver, tall og . _ / @ : + - (ingen mellomrom)."
	trygg_sti "$LAGER" || stopp "Mappa $LAGER kan bare ha bokstaver, tall og . _ / @ : + - i navnet, når sikkerhetskopien skal i cron. Flytt den, for eksempel til /srv/ekorn-lager."
fi

if [ -z "${UTEN_DOCKER:-}" ]; then
	[ "$(id -u)" -eq 0 ] || stopp "Kjør skriptet som root (sudo ./sett-opp.sh …): det gir mappene til tjenestene og legger sikkerhetskopien i cron."
	if [ -n "$(find . -maxdepth 0 -perm /022)" ] || [ "$(stat -c %u .)" != 0 ]; then
		echo "Merk: mappa $LAGER kan endres av andre enn root. Den som kan det, kan endre det root kjører her. Gjør den til roots: chown -R root:root $LAGER && chmod -R go-w $LAGER"
	fi
fi

if [ ! -f garage.toml ]; then
	umask 077
	# Uten admin_token: et token her gir full tilgang. Tokenene Ekorn får, lages under med
	# garage admin-token, og kan bare det de trenger.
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
TOML
	echo "Laget garage.toml med nye hemmeligheter. Ta vare på fila: den er nøkkelen til tjeneren."
fi
umask 022

# En tjener satt opp før 1.6.0 har admin_token i garage.toml, og den ga påmeldingen full
# tilgang. Den tas bort: Ekorn bruker tokenene med begrenset tilgang i stedet.
OMSTART=
if grep -q '^admin_token' garage.toml; then
	sed -i '/^admin_token/d' garage.toml
	OMSTART=1
	echo "Tok bort admin_token fra garage.toml. Det gamle tokenet virker ikke lenger: lim inn det nye fra slutten av skriptet i Ekorn."
fi

# Ekorn-programmet til påmeldingen: lastes ned i utgaven over, og sjekkes før det brukes.
hent_ekorn() {
	fil="ekorn-$EKORN_VERSJON-linux-x86_64"
	tmp=$(mktemp -d)
	curl --proto =https --tlsv1.2 -fsSL -o "$tmp/$fil.tar.gz" "https://github.com/$EKORN_REPO/releases/download/$EKORN_VERSJON/$fil.tar.gz" ||
		{ rm -rf "$tmp"; stopp "Fant ikke $fil.tar.gz i utgivelsen $EKORN_VERSJON. Er den ikke gitt ut ennå (se github.com/$EKORN_REPO/releases), kjør med forrige utgave: EKORN_VERSJON=v<forrige> ./sett-opp.sh ..."; }
	if [ -n "$EKORN_SHA256" ]; then
		echo "$EKORN_SHA256  $tmp/$fil.tar.gz" | sha256sum -c - >/dev/null 2>&1 ||
			{ rm -rf "$tmp"; stopp "$fil.tar.gz har ikke sjekksummen i EKORN_SHA256."; }
	elif command -v gh >/dev/null; then
		# Attesten viser at fila ble bygget av nedlasting.yml i Ekorn-repoet, fra taggen.
		gh attestation verify "$tmp/$fil.tar.gz" --repo "$EKORN_REPO" \
			--signer-workflow "$EKORN_REPO/.github/workflows/nedlasting.yml" \
			--source-ref "refs/tags/$EKORN_VERSJON" >/dev/null ||
			{ rm -rf "$tmp"; stopp "gh attestation verify godtok ikke $fil.tar.gz. Er gh logget inn (gh auth login)? Utgaver før v1.6.1 har ingen attest: oppgi da sjekksummen du har kontrollert selv, som EKORN_SHA256=…"; }
	else
		rm -rf "$tmp"
		stopp "Programmet kan ikke kontrolleres her: installer gh (cli.github.com), eller kontroller fila på din egen maskin med gh attestation verify $fil.tar.gz --repo $EKORN_REPO --source-ref refs/tags/$EKORN_VERSJON og oppgi sha256sum-en som EKORN_SHA256=…"
	fi
	tar -xzf "$tmp/$fil.tar.gz" -C "$tmp" "$fil/ekorn"
	cp "$tmp/$fil/ekorn" ekorn.ny && chmod 0755 ekorn.ny && mv -f ekorn.ny ekorn
	echo "$EKORN_VERSJON" > ekorn.versjon
	rm -rf "$tmp"
	echo "Lastet ned Ekorn $EKORN_VERSJON, og kontrollerte den."
}

if [ "$AAPENT" = aapent ]; then
	case "$KVOTE_MB" in '' | *[!0-9]*) echo "Plassen per selskap skal være et tall i MB, for eksempel 200."; exit 1 ;; esac
	[ -n "$KONTAKT" ] || { echo "Oppgi hvem som driver stedet og hvordan de nås, for eksempel \"Ola, ola@example.no\"."; exit 1; }
	# Påmeldingen er Ekorn selv. Et program du har lagt her selv (uten ekorn.versjon), brukes som
	# det er. Ellers hentes utgaven i EKORN_VERSJON.
	if [ -x ekorn ] && [ ! -f ekorn.versjon ]; then
		echo "Bruker programmet ekorn som ligger i mappa. Skriptet har ikke kontrollert det."
	elif [ "$(cat ekorn.versjon 2>/dev/null)" != "$EKORN_VERSJON" ]; then
		hent_ekorn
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

# Tjenestene kjører som brukeren $TJENESTE i containerne. De får lese det de trenger, og
# skrive bare i data/. Programmet og oppsettet til påmeldingen er roots.
skriv_env() {
	umask 077
	{
		printf 'S3_VERT=%s\nADMIN_VERT=%s\n' "$S3_VERT" "$ADMIN_VERT"
		[ -z "$ADMIN_TILLAT" ] || printf 'ADMIN_TILLAT=%s\n' "$ADMIN_TILLAT"
		if [ "$AAPENT" = aapent ]; then
			printf 'EKORN_DRIFT_TOKEN=%s\nCOMPOSE_PROFILES=aapent\n' "$(cat hemmelig/paamelding 2>/dev/null)"
		fi
	} > .env
	umask 022
}
if [ -z "${UTEN_DOCKER:-}" ]; then
	mkdir -p data/meta data/data data/caddy
	for d in data/meta data/data data/caddy; do
		[ "$(stat -c %u "$d")" = "$TJENESTE" ] || chown -R "$TJENESTE:$TJENESTE" "$d"
	done
	chown "root:$TJENESTE" garage.toml && chmod 0640 garage.toml
	if [ -d paamelding ]; then
		chown -R "root:$TJENESTE" paamelding && chmod 0750 paamelding && chmod 0644 paamelding/*
		[ ! -f ekorn ] || { chown root:root ekorn && chmod 0755 ekorn; }
	fi
	skriv_env
	docker compose up -d garage
	[ -z "$OMSTART" ] || docker compose restart garage
fi

# Vent til Garage svarer (status krever en tjener som kjører), og tildel lagringen hvis det
# ikke er gjort.
i=0
until $GARAGE status >/dev/null 2>&1; do
	i=$((i + 1))
	[ "$i" -lt 60 ] || { echo "Garage svarte ikke. Se docker compose logs garage."; exit 1; }
	sleep 1
done
NODE=$($GARAGE node id -q 2>/dev/null)
NODE=${NODE%%@*}
LAYOUT=$($GARAGE layout show 2>/dev/null)
if echo "$LAYOUT" | grep -q "No nodes currently have a role"; then
	$GARAGE layout assign -z hjemme -c "$KAPASITET" "$NODE" >/dev/null
	$GARAGE layout apply --version 1 >/dev/null
	echo "Tildelte $KAPASITET til lagringen."
fi

# Admin-tokenene: ett til deg (Ekorn på din maskin), og ett til påmeldingen. Hvert kan bare
# funksjonene i omfanget. De lages én gang og ligger i hemmelig/, som bare root kan lese.
# ROTER=1 tar bort de gamle og lager nye.
token() {
	navn=$1 omfang=$2 fil=hemmelig/$3
	# ID-ene til tokenene med dette navnet. Et token er «ID.hemmelighet».
	ider=$($GARAGE admin-token list 2>/dev/null | awk -v n="$navn" '$3 == n { print $1 }')
	lagret=$(cat "$fil" 2>/dev/null || true)
	if [ -z "$ROTER" ] && [ -n "$lagret" ] && [ "$ider" = "${lagret%%.*}" ]; then
		return 1
	fi
	for id in $ider; do
		$GARAGE admin-token delete --yes "$id" >/dev/null 2>&1 || stopp "Fikk ikke tatt bort det gamle tokenet $navn ($id)."
	done
	t=$($GARAGE admin-token create -q --scope "$omfang" "$navn" 2>/dev/null | tr -d '\r\n')
	[ -n "$t" ] || stopp "Garage laget ikke tokenet $navn."
	(umask 077 && printf '%s\n' "$t" > "$fil")
}
(umask 077 && mkdir -p hemmelig)
NYTT=
if token ekorn-eier "$OMFANG_EIER" eier; then NYTT=1; fi
if [ "$AAPENT" = aapent ]; then
	token ekorn-paamelding "$OMFANG_PAAMELDING" paamelding || true
fi
if [ -z "${UTEN_DOCKER:-}" ]; then
	skriv_env
	docker compose up -d
	# Caddy og påmeldingen leser oppsettet og programmet bare når de starter: uten dette ville
	# en oppgradering ikke gjelde før neste omstart.
	docker compose up -d --force-recreate --no-deps caddy
	[ "$AAPENT" != aapent ] || docker compose up -d --force-recreate --no-deps paamelding
fi

# Plassene fra før 1.6.1 har ingen grense for antall filer, og kan ha påbegynte opplastinger i
# deler, som er stengt nå. En grense du har satt selv, står. Kvoten i MB røres ikke.
for b in $($GARAGE bucket list 2>/dev/null | grep -oE 'ekorn-[a-z0-9-]+' | sort -u); do
	case "$($GARAGE bucket info "$b" 2>/dev/null)" in
	*'maximum number of objects'*) ;;
	*) $GARAGE bucket set-quotas --max-objects "$MAKS_FILER" "$b" >/dev/null 2>&1 && echo "$b kan nå ha høyst $MAKS_FILER filer." ;;
	esac
	$GARAGE bucket cleanup-incomplete-uploads --older-than 1h "$b" >/dev/null 2>&1 || true
done

# Diskvakta: én gang i timen, også uten sikkerhetskopi. Adressen den varsler, ligger i
# hemmelig/, ikke i cron: den som kjenner den, kan sende falske varsler.
if [ -n "${VARSEL_URL:-}" ]; then
	(umask 077 && printf '%s\n' "$VARSEL_URL" > hemmelig/varsel)
fi
if [ -z "${UTEN_DOCKER:-}" ] && [ -d /etc/cron.d ] && trygg_sti "$LAGER"; then
	install -d -o root -g root -m 0755 /usr/local/lib/ekorn-lager
	install -o root -g root -m 0755 diskvakt.sh /usr/local/lib/ekorn-lager/diskvakt.sh
	printf '%s\n' "23 * * * * root LAGER='$LAGER' /usr/local/lib/ekorn-lager/diskvakt.sh" > /etc/cron.d/ekorn-lager-disk
	chmod 0644 /etc/cron.d/ekorn-lager-disk
	echo "Diskvakta ser etter hver time, og sier fra når disken er 80 % full (journalctl -t ekorn-lager)."
else
	echo "Kjør diskvakt.sh hver time fra cron, så får du vite det før disken er full."
fi
[ -s hemmelig/varsel ] || echo "Ingen adresse får varselet om full disk. Oppgi en med VARSEL_URL=https://…, eller se i systemloggen."

# Sikkerhetskopien: én gang nå, og så hver natt. Uten KOPI_TIL sies det fra at den mangler.
# Cron kjører en kopi av kopi.sh som bare root kan endre, ikke den i denne mappa.
if [ -n "${KOPI_TIL:-}" ]; then
	./kopi.sh "$KOPI_TIL"
	SKRIPT=/usr/local/lib/ekorn-lager/kopi.sh
	LOGG=/var/log/ekorn-lager-kopi.log
	LINJE="17 3 * * * root LAGER='$LAGER' LOGG='$LOGG' $SKRIPT '$KOPI_TIL' >> $LOGG 2>&1"
	if [ -z "${UTEN_DOCKER:-}" ] && [ -d /etc/cron.d ]; then
		install -d -o root -g root -m 0755 /usr/local/lib/ekorn-lager
		install -o root -g root -m 0755 kopi.sh "$SKRIPT"
		printf '%s\n' "$LINJE" > /etc/cron.d/ekorn-lager
		chmod 0644 /etc/cron.d/ekorn-lager
		echo "Sikkerhetskopien tas hver natt kl. 03.17 ($SKRIPT, /etc/cron.d/ekorn-lager). Loggen er $LOGG."
	else
		echo "Legg kopi.sh i $SKRIPT (eid av root, 0755), og denne linja i /etc/cron.d/ekorn-lager, så tas sikkerhetskopien hver natt:"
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

if [ -n "$ADMIN_TILLAT" ]; then
	TILGANG="Admin-adressen svarer bare $ADMIN_TILLAT."
else
	TILGANG="Admin-adressen er stengt for alle. Kjør skriptet igjen med ADMIN_TILLAT=<din IP-adresse> når du skal koble Ekorn til."
fi
if [ -n "$NYTT" ]; then
	cat <<TEKST

Ferdig. I Ekorn for Linux: Lagring, «Driv et lagringssted for venner …», og fyll inn:

  S3-adressen:    https://$S3_VERT
  Admin-adressen: https://$ADMIN_VERT
  Region:         garage
  Admin-token:    $(cat hemmelig/eier)

$TILGANG
Tokenet kan lage og stenge plasser, men ikke lese nøklene til dem. Lim det inn i Ekorn, og
ikke send det til noen. Det ligger også i $LAGER/hemmelig/eier, som bare root kan lese.
TEKST
else
	cat <<TEKST

Ferdig. Admin-tokenet er det samme som før ($LAGER/hemmelig/eier). ROTER=1 lager et nytt.
$TILGANG
TEKST
fi
