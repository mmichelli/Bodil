# Drive et lagringssted for venner

Har du en maskin i Norge, kan venner legge kopiene av regnskapet sitt hos deg. Ekorn gjør jobben: hver venn får sin egen bøtte, sin egen nøkkel og en kvote, og en **invitasjon** (én linje) å lime inn i sin Ekorn. Alt gjøres i vinduet. Ekorn trenger ingen egen tjeneste: tjeneren er [Garage](https://garagehq.deuxfleurs.fr), en åpen S3-tjener laget for små oppsett.

Vennens kopier er kryptert før de forlater vennens maskin. Du ser bare krypterte filer, og kan ikke lese regnskapet.

## Det du påtar deg

- Maskinen står i **Norge** (regnskapet skal oppbevares her, bokføringsforskriften § 7-5: `ekorn lov bokff 7-5`).
- Den svarer det meste av tiden. Ekorn tåler at et lagringssted er borte en stund, men sier fra til vennen i årskontrollen.
- Du sletter ikke noe før vennen ber om det. Ekorn sletter aldri en kopi før fem år etter regnskapsårets slutt, og sletter aldri en venns bøtte.
- Du sier fra i god tid hvis du slutter, så vennen kan legge til et annet lagringssted.

## 1. Sett opp tjeneren

Du trenger en maskin i Norge med Docker: en liten VPS hos en norsk leverandør, eller en maskin hjemme som kan nås utenfra. Pek to navn på maskinen (DNS), ett vennene bruker og ett bare du bruker, for eksempel `s3.dittdomene.no` og `admin.dittdomene.no`. Åpne port 80 og 443.

Kopier mappa `deploy/lager` fra Ekorn til maskinen, og kjør:

```
./sett-opp.sh s3.dittdomene.no admin.dittdomene.no 100G
```

Skriptet

- lager `garage.toml` med nye hemmeligheter, bare lesbar for deg (en fil som finnes, skrives aldri over),
- starter Garage og Caddy, som henter https-sertifikater fra Let's Encrypt,
- gir Garage så mye av disken som du ba om (`100G`),
- og skriver adressene og **admin-tokenet** du trenger i neste steg.

Det kan kjøres på nytt uten å endre noe. `garage.toml`, `.env` og `data/` holdes utenfor git.

**Ta vare på `garage.toml`**: den har hemmelighetene til tjeneren.

### Sikkerhetskopi av tjeneren

Tjeneren er én maskin. Sikkerhetskopien er det som redder den når disken ryker. Oppgi hvor den skal ligge når du setter opp:

```sh
KOPI_TIL=/mnt/annen-disk/ekorn-lager ./sett-opp.sh s3.dittdomene.no admin.dittdomene.no 100G
```

Målet er en mappe på en annen disk, eller en annen maskin over ssh (`bruker@maskin:mappe`, med `rsync`). Velg et sted som ikke står ved siden av tjeneren, og som bare du kommer til: kopien har `garage.toml` med hemmelighetene. Det folk har lagret, er kryptert fra før.

Da kjører `./kopi.sh` én gang med det samme, og deretter hver natt. Skriptet ber Garage ta et øyeblikksbilde av metadataene mens tjeneren går, og kopierer det, datablokkene og `garage.toml` til målet. Blokker slettes aldri i målet. Går noe galt, står det i `kopi.log`.

Når en kopi er tatt, skriver skriptet datoen i `paamelding/kopi.json`. Et lagringssted alle kan bruke, svarer med den datoen når en Ekorn spør hvem stedet er. Folk ser den når de legger til stedet, og **årskontrollen i Ekorn spør på nytt** og sier fra når datoen mangler eller er eldre enn 35 dager. Datoen er ditt ord: Ekorn kan ikke se inn i tjeneren. Det Ekorn selv kontrollerer en gang i året, er at hver kopi kan hentes og låses opp.

**Hente tilbake.** På en ny maskin, i en tom `deploy/lager`:

```sh
./hent-tilbake.sh /mnt/annen-disk/ekorn-lager
./sett-opp.sh s3.dittdomene.no admin.dittdomene.no 100G
```

Det første henter alt og gjør det siste øyeblikksbildet til databasen. Det skriver aldri over en tjener som finnes. Det som ble lagret etter øyeblikksbildet, er ikke med: be folk kjøre årskontrollen, som legger tilbake kopiene som mangler.

**Forrådet teller som tre.** Forrådet er Ekorns eget lagringssted. Den som bruker stedet Ekorn foreslår, trenger ikke flere lagringssteder. Da finnes regnskapet tre steder: originalen på eierens maskin, kopien på tjeneren, og tjenerens sikkerhetskopi på en annen disk eller maskin. Tjeneren trenger altså én sikkerhetskopi, ikke tre kopier. Det er et løfte fra den som driver stedet: uten sikkerhetskopien er det bare to. Andre lagringssteder (en invitasjon, en mappe, en S3-lagring) teller som ett hver, som før.

Uten sikkerhetskopi virker stedet også, men da sier Ekorn til folk at stedet ikke oppgir noen, og det er de andre lagringsstedene deres som redder dem.

Vil du heller sette opp Garage selv, gjør det etter Garages dokumentasjon. Ekorn trenger Garage versjon 2 eller nyere, med admin-API-et bak https.

## 2. Koble Ekorn til tjeneren

I vinduet: **Lagring**, nederst **Driv et lagringssted for venner …**. Fyll inn navnet vennene ser (for eksempel «Hos Ola»), S3-adressen, admin-adressen, regionen (`garage`), hvordan vennene når deg, kvoten per venn, og admin-tokenet. Trykk **Koble til og sjekk**.

Ekorn sjekker at tjeneren svarer og godtar tokenet før noe lagres. Oppsettet ligger i `~/.config/ekorn/drift.yaml`, og tokenet for seg i `drift.hemmelig`, som bare du kan lese. Tokenet står aldri i loggen.

## 3. Inviter en venn

Skriv vennens navn og trykk **Lag invitasjon**. Ekorn lager

- en bøtte, `ekorn-<navn>` (æ, ø og å skrives ae, oe og aa),
- en nøkkel med lese- og skrivetilgang bare til den bøtta (vennen eier den ikke, og kan ikke lage flere),
- og kvoten du valgte (1 GB som standard: mye for et holdingselskap).

Feiler et steg underveis, tar Ekorn bort det som ble laget, så du kan prøve igjen.

Koden vises **én gang**, med en knapp som kopierer den. Den føres ikke i loggen, og utklippstavla tømmes når du lukker dialogen.

**Koden er et passord**: den gir tilgang til bøtta. Den er omkodet, ikke kryptert, så den som har den, kan legge filer i bøtta, hente dem og slette dem (men ikke lese kopiene: de er kryptert med vennens egen nøkkel). Gi den på en trygg måte: i en delt passordbehandler, i en melding som slettes etterpå, eller ansikt til ansikt. Ikke i en vanlig e-post, og ikke i en gruppechat.

Vennen limer den inn under **Lagring** («En invitasjon»). Ekorn prøver lagringsstedet med en gang.

## Vennene

Lista viser hver venn med hvor mye de bruker av kvoten. Den hentes fra tjeneren når du åpner siden, og når du trykker på pila.

- **Ny kode**: når vennen har mistet koden, eller den kan ha kommet på avveie. Ekorn lager en ny nøkkel og tar bort den gamle, så den gamle koden slutter å virke. Bøtta og kopiene står. Vennen fjerner det gamle lagringsstedet i sin Ekorn og limer inn den nye koden.
- **Steng ute**: når en venn slutter. Nøkkelen tas bort, og koden virker ikke lenger. **Bøtta står**: slett den først når vennen sier at kopiene ligger andre steder, og tidligst fem år etter siste regnskapsår i den. Ekorn sletter den ikke; det gjør du med Garage selv (`garage bucket delete`).
- **Sjekk tjeneren** sier om alle lagringsnodene svarer.

Ekorn rører bare bøtter som begynner med `ekorn-`.

## Et lagringssted alle kan bruke

Vil du la hvem som helst bruke lagringsstedet, uten at du lager en invitasjon til hver, kjører du **påmeldingen** ved siden av Garage. Da spør en Ekorn om en plass og får den med en gang: en egen bøtte med tilfeldig navn, en egen nøkkel og en kvote. Ingen konto, og ingenting om selskapet sendes. Påmeldingen er Ekorn selv (`ekorn lager paamelding`), og står bak samme adresse som S3.

```
./sett-opp.sh s3.dittdomene.no admin.dittdomene.no 100G aapent "Forrådet" "Ola, ola@example.no" 200
```

De tre siste er navnet folk ser, hvem som driver og hvordan de nås, og plassen per selskap i MB. Skriptet laster ned siste utgivelse av Ekorn for Linux (eller bruker programmet `ekorn` hvis det ligger i mappa), skriver `paamelding/drift.yaml`, og starter påmeldingen sammen med Garage og Caddy. Admin-tokenet går inn som miljøvariabel fra `.env`, som bare du kan lese.

Slik blir folk med:

- I vinduet: **Lagring**, **En invitasjon**, og lim inn adressen (`https://s3.dittdomene.no`). Ekorn viser hvem stedet er, hvor det ligger og hvor stor plassen er, før noe legges til.
- I terminalen: `ekorn lager bli-med --adresse https://s3.dittdomene.no`.
- Er Ekorn bygget med `EKORN_STANDARD_LAGER=https://s3.dittdomene.no`, står **Forrådet** først under Lagring, og `ekorn lager bli-med --standard` virker uten adresse. Miljøvariabelen med samme navn peker en ferdig bygget Ekorn et annet sted.

Det som stopper misbruk, er at plassen er liten og at det er grenser:

| Grense | Standard | Valg |
|---|---|---|
| Nye plasser per adresse per døgn | 3 | `--per-adresse` |
| Nye plasser i alt per døgn | 200 | `--per-dogn` |
| Plasser i alt på tjeneren | 2000 | `--i-alt` |

Med 200 MB per plass og 2000 plasser kan tjeneren i verste fall fylles med 400 GB: sett tallene etter disken du har. Er det fullt, sier påmeldingen det, og Ekorn ber eieren velge et annet sted. Tellingen per adresse ligger bare i minnet, og adressene skrives aldri til en fil eller logg. Påmeldingen skriver én linje hver gang den gir en plass.

Det du bør vite før du åpner for alle:

- Du vet ikke hvem som bruker stedet. Bøttene har tilfeldige navn, og innholdet er kryptert. Du kan se hvor mye hver bruker (lista over vennene), og stenge en bøtte ute.
- Ekorn sletter aldri en bøtte. En plass noen ba om og aldri brukte, står til du sletter den selv med Garage. Tomme bøtter kan slettes når som helst; bøtter med kopier tidligst fem år etter siste regnskapsår i dem.
- Mister noen maskinen og nøkkelen til plassen sin, kan de be om en ny plass. Den gamle blir stående. Kopiene deres ligger også på de to andre lagringsstedene Ekorn ber dem ha.
- Slutter du, si fra i god tid, der folk finner Ekorn. Årskontrollen sier fra til hver eier når stedet ikke svarer.

## Uten Garage

Driver du en annen S3-tjener (for eksempel MinIO), lager du bøtta, en nøkkel med tilgang bare til den bøtta, og en kvote selv, og lager invitasjonen i terminalen:

```
EKORN_S3_HEMMELIG=<den hemmelige nøkkelen> ekorn lager inviter \
  --navn "Hos Ola" --endpoint https://s3.example.no --bucket ekorn-kari \
  --region <region> --nokkel-id <nøkkel-id> --land NO --kontakt "Ola, 900 00 000"
```

Ekorn skriver koden én gang, og fører den ikke i loggen. Den ser slik ut: `ekorn-lager:…` og åtte tegn sjekksum til slutt, så en skrivefeil oppdages.

## Loggene på tjeneren

Alt ligger på tjeneren, og ingenting sendes noe sted.

| Hva | Hvor | Hva som står der |
|---|---|---|
| Sikkerhetskopier | `kopi.log` ved siden av skriptet | En linje med tidspunkt når en sikkerhetskopi begynner, og en når den er ferdig (størrelsen og øyeblikksbildet) eller mislyktes. De siste 2000 linjene. |
| Tilgang til lagringen | `docker compose logs garage` | En linje per forespørsel: tidspunkt, nøkkel-ID, metode og sti (bøtte og filnavn). Slik ser du hvilken plass som ble skrevet til eller lest fra, og når. |
| Påmeldinger | `docker compose logs paamelding` | En linje hver gang en plass gis. Aldri adressen til den som spurte. |
| Nettet foran | `docker compose logs caddy` | Sertifikater og feil. Caddy fører ikke hver forespørsel. |

Docker holder loggene til fem filer på 10 MB per tjeneste, så de fyller ikke disken. Innholdet i kopiene står aldri i noen logg: det er kryptert før det kommer til tjeneren. Caddy sender ikke adressen til den som spør, videre til Garage, så den står ikke i Garages logg.

## Slik er det testet

`crates/core/tests/lager_drift.rs` kjører mot en falsk Garage (også påmeldingen og grensene), og, når `EKORN_GARAGE` peker på Garage-programmet, mot en ekte Garage: koble til, invitere, vennen blir med og skriver, leser og låser opp en prøvefil, ny kode stenger den gamle ute, og å stenge virker. Påmeldingen prøves på samme måte på en ekte port: en Ekorn spør, blir med og prøver stedet, får nei når grensen er nådd, og søppel på porten gir et svar og ikke en heng.

Sikkerhetskopien er prøvd for hånd mot en ekte Garage uten Docker: `kopi.sh` kopierte, `hent-tilbake.sh` satte tjeneren opp i en tom mappe, og bøtta, nøkkelen og tildelingen var tilbake. Et objekt lagret før sikkerhetskopien ble hentet over S3 fra den gjenopprettede tjeneren, med den samme nøkkelen, og var likt bit for bit. Skriptene er ikke kjørt på en ekte tjener med Docker.
