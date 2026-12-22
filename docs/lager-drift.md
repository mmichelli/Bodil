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

Kopier mappa `deploy/lager` fra Ekorn til maskinen, gjerne til en mappe bare root kan skrive i (for eksempel `/srv/ekorn-lager`), og kjør som root:

```
sudo ADMIN_TILLAT=203.0.113.7/32 ./sett-opp.sh s3.dittdomene.no admin.dittdomene.no 100G
```

Skriptet

- lager `garage.toml` med nye hemmeligheter (en fil som finnes, skrives aldri over),
- starter Garage og Caddy, som henter https-sertifikater fra Let's Encrypt,
- gir Garage så mye av disken som du ba om (`100G`),
- lager et **admin-token** som bare kan det Ekorn trenger (se under), og skriver det og adressene du trenger i neste steg.

Det kan kjøres på nytt uten å endre noe. `garage.toml`, `.env`, `hemmelig/` og `data/` holdes utenfor git.

**Ta vare på `garage.toml`**: den har hemmelighetene til tjeneren.

**Admin-adressen er stengt** for alle andre enn adressene i `ADMIN_TILLAT` (IP-adresser eller nett, skilt med mellomrom). Uten `ADMIN_TILLAT` svarer den ingen, og du kjører skriptet på nytt med din adresse når du skal koble Ekorn til. Caddy ser adressen forbindelsen kommer fra. Kommer du over IPv6 og Docker ikke har IPv6 slått på, ser Caddy Dockers egen adresse i stedet, og da slipper du ikke inn: bruk IPv4, eller slå på IPv6 i Docker. Garage krever i tillegg tokenet.

**Tokenet kan lite.** `garage.toml` har ikke noe `admin_token`. Skriptet lager to tokener med `garage admin-token`: `ekorn-eier` til deg og `ekorn-paamelding` til påmeldingen. Hvert kan bare admin-funksjonene Ekorn bruker (`ListBuckets`, `GetBucketInfo`, `CreateBucket`, `CreateKey`, `AllowBucketKey`, `UpdateBucket`, `DeleteKey`, `DeleteBucket`, og for deg i tillegg `GetClusterHealth`). Ingen av dem kan hente de hemmelige nøklene til bøttene, lage nye tokener eller endre tildelingen av disken. De ligger i `hemmelig/`, som bare root kan lese. Det Garage ikke kan skille på, er hvilken bøtte et kall gjelder: tokenet kan gi en ny nøkkel tilgang til en hvilken som helst bøtte. Det betyr at den som får tak i et token, kan slette det folk har lagret, men ikke lese det: det er kryptert.

**Tjenestene har lite å gå på.** Garage, påmeldingen og Caddy kjører som brukeren 10001, ikke root, uten rettigheter i kjernen (`cap_drop: [ALL]`, `no-new-privileges`), med et filsystem de bare kan skrive i der de må (`data/` og et lite `tmpfs`). Bildene står med sjekksum (`@sha256:…`) i `compose.yaml`, så et bilde som er byttet ut under samme navn, startes ikke. Caddys eget admin-endepunkt er av.

### Oppgradere en tjener satt opp før 1.6.0

Kjør `sett-opp.sh` på nytt som root, med de samme argumentene. Det

- tar bort `admin_token` fra `garage.toml` og starter Garage på nytt. Det gamle tokenet, som ga full tilgang, virker ikke lenger,
- lager de to tokenene, og skriver det nye du limer inn i Ekorn (Lagring, «Driv et lagringssted for venner …», koble til på nytt),
- gir `data/` til brukeren 10001,
- og legger sikkerhetskopien i cron på nytt, nå fra `/usr/local/lib/ekorn-lager/kopi.sh`.

Husk `ADMIN_TILLAT`: uten den er admin-adressen stengt etter oppgraderingen.

### Oppgradere til 1.6.1

Hent den nye mappa `deploy/lager`, og kjør `sett-opp.sh` på nytt som root med de samme argumentene (og `ADMIN_TILLAT` og `KOPI_TIL` som før). `garage.toml`, tokenene og kopiene står. Det

- stenger opplasting i deler (S3 multipart) i Caddy, og avbryter påbegynte opplastinger i plassene. Ekorn legger hver fil med én PUT. En opplasting i deler teller ikke i kvoten før den er ferdig, så påbegynte opplastinger kunne fylt disken,
- setter en grense på 200 filer på hver plass som ikke har en. En eier har én fil per år per selskap, og tre til (lista, signaturen og en prøvefil): ti selskaper med ti år hver er 130. Trenger noen flere, sett det selv med `garage bucket set-quotas --max-objects <antall> <bøtte>`: en grense som finnes, røres ikke,
- setter opp diskvakta (under),
- og starter Caddy og påmeldingen på nytt, så det nye oppsettet og programmet gjelder.

### Når disken blir full

`diskvakt.sh` kjører hver time fra cron. Er mer enn 80 % av disken brukt, skriver den det til systemloggen (`journalctl -t ekorn-lager`), og cron sender linja på e-post hvis maskinen kan det. Vil du ha beskjeden på telefonen, oppgi en adresse som tar imot en POST med tekst, for eksempel et emne hos ntfy: `VARSEL_URL=https://ntfy.sh/<et langt, tilfeldig navn>`. Den huskes i `hemmelig/varsel`. Linja har maskinnavnet og hvor full disken er, ikke noe om dem som bruker stedet.

### Sikkerhetskopi av tjeneren

Tjeneren er én maskin. Sikkerhetskopien er det som redder den når disken ryker. Oppgi hvor den skal ligge når du setter opp:

```sh
KOPI_TIL=/mnt/annen-disk/ekorn-lager ./sett-opp.sh s3.dittdomene.no admin.dittdomene.no 100G
```

Målet er en mappe på en annen disk, eller en annen maskin over ssh (`bruker@maskin:mappe`, med `rsync`). Velg et sted som ikke står ved siden av tjeneren, og som bare du kommer til: kopien har `garage.toml` med hemmelighetene. Det folk har lagret, er kryptert fra før.

Da kjører `./kopi.sh` én gang med det samme, og deretter hver natt. Skriptet ber Garage ta et øyeblikksbilde av metadataene mens tjeneren går, og kopierer det, datablokkene og `garage.toml` til målet. Blokker slettes aldri i målet. Går noe galt, står det i `/var/log/ekorn-lager-kopi.log`.

Cron kjører skriptet som root, og derfor ikke fra denne mappa: `sett-opp.sh` legger en kopi i `/usr/local/lib/ekorn-lager/kopi.sh`, eid av root, og cron-linja i `/etc/cron.d/ekorn-lager` peker dit. Endrer du `kopi.sh`, kjør `sett-opp.sh` igjen så kopien oppdateres. `KOPI_TIL` og mappa kan bare ha bokstaver, tall og `. _ / @ : + -`, så ingenting i dem kan bli en kommando i cron.

Når en kopi er tatt, skriver skriptet datoen i `paamelding/kopi.json`. Et lagringssted alle kan bruke, svarer med den datoen når en Ekorn spør hvem stedet er. Folk ser den når de legger til stedet, og **årskontrollen i Ekorn spør på nytt** og sier fra når datoen mangler eller er eldre enn 35 dager. Datoen er ditt ord: Ekorn kan ikke se inn i tjeneren. Det Ekorn selv kontrollerer en gang i året, er at hver kopi kan hentes og låses opp.

**Hente tilbake.** På en ny maskin, i en tom `deploy/lager`:

```sh
./hent-tilbake.sh /mnt/annen-disk/ekorn-lager
./sett-opp.sh s3.dittdomene.no admin.dittdomene.no 100G
```

Det første henter alt og gjør det siste øyeblikksbildet til databasen. Det skriver aldri over en tjener som finnes. Det som ble lagret etter øyeblikksbildet, er ikke med: be folk kjøre årskontrollen, som legger tilbake kopiene som mangler.

**Forrådet teller som to av tre.** Forrådet er Ekorns eget lagringssted. Kopien ligger på tjeneren og i tjenerens sikkerhetskopi på en annen disk eller maskin, men begge hviler på den samme som driver stedet. Ekorn ber derfor eieren om ett sted til som ikke gjør det (en USB-disk, en NAS, en mappe en skytjeneste speiler, eller en invitasjon fra noen andre), og regner ikke et år som sikret før kopien ligger der også. En plass til på den samme tjeneren teller ikke. Tjeneren trenger én sikkerhetskopi, og det er et løfte fra den som driver stedet. Andre lagringssteder teller som ett hver.

Uten sikkerhetskopi virker stedet også, men da sier Ekorn til folk at stedet ikke oppgir noen, og det er de andre lagringsstedene deres som redder dem.

Vil du heller sette opp Garage selv, gjør det etter Garages dokumentasjon. Ekorn trenger Garage versjon 2 eller nyere, med admin-API-et bak https.

## 2. Koble Ekorn til tjeneren

I Ekorn for Linux: **Lagring**, nederst **Driv et lagringssted for venner …** (Mac- og Windows-appen har ikke denne delen). Fyll inn navnet vennene ser (for eksempel «Hos Ola»), S3-adressen, admin-adressen, regionen (`garage`), hvordan vennene når deg, kvoten per venn, og admin-tokenet. Trykk **Koble til og sjekk**.

Ekorn sjekker at tjeneren svarer og godtar tokenet før noe lagres. Oppsettet ligger i `~/.config/ekorn/drift.yaml`, og tokenet for seg i `drift.hemmelig`, som bare du kan lese. Tokenet står aldri i loggen.

## 3. Inviter en venn

Skriv vennens navn og trykk **Lag invitasjon**. Ekorn lager

- en bøtte, `ekorn-<navn>` (æ, ø og å skrives ae, oe og aa),
- en nøkkel med lese- og skrivetilgang bare til den bøtta (vennen eier den ikke, og kan ikke lage flere),
- og kvoten du valgte (1 GB som standard: mye for et holdingselskap).

Feiler et steg underveis, tar Ekorn bort det som ble laget, så du kan prøve igjen.

Koden vises **én gang**, med en knapp som kopierer den. Den føres ikke i loggen, og utklippstavla tømmes når du lukker dialogen.

**Koden er et passord**: den gir tilgang til bøtta. Den er omkodet, ikke kryptert, så den som har den, kan legge filer i bøtta, hente dem og slette dem (men ikke lese kopiene: de er kryptert med vennens egen nøkkel). Gi den på en trygg måte: i en delt passordbehandler, i en melding som slettes etterpå, eller ansikt til ansikt. Ikke i en vanlig e-post, og ikke i en gruppechat.

**Regn med at tjeneren kan bli brutt seg inn i.** Den som tar over tjeneren, kan lese, endre, slette og legge til filer i alle bøttene. Kopiene er kryptert med vennens nøkkel, og lista over dem er signert med vennens signeringsnøkkel, som aldri ligger på tjeneren. Ekorn hos vennen låser derfor ikke opp en kopi som er byttet ut eller lagt til, og årskontrollen ser at en kopi mangler eller er endret, og legger den på plass igjen fra et annet lagringssted. Det tjeneren ikke kan beskytte, er at kopiene er der: derfor ber Ekorn hver venn ha minst tre lagringssteder. Nøkkelen Ekorn bruker for å styre Garage, skrives bare lesbar for deg i konfigurasjonsmappa.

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

De tre siste er navnet folk ser, hvem som driver og hvordan de nås, og plassen per selskap i MB. Skriptet skriver `paamelding/drift.yaml` og starter påmeldingen sammen med Garage og Caddy. Påmeldingen får tokenet `ekorn-paamelding` som miljøvariabel fra `.env`, som bare root kan lese.

**Programmet påmeldingen kjører**, er Ekorn for Linux i utgaven `EKORN_VERSJON` står på i skriptet (den utgaven skriptet kom med; aldri «siste»). Skriptet henter den over https og bruker den bare når den er kontrollert:

- Med `gh` på maskinen (og `gh auth login`): `gh attestation verify` må bekrefte at fila ble bygget av `nedlasting.yml` i `mmichelli/Ekorn`, fra taggen.
- Uten `gh`: kontroller fila på din egen maskin med `gh attestation verify ekorn-v1.6.1-linux-x86_64.tar.gz --repo mmichelli/Ekorn --source-ref refs/tags/v1.6.1`, og gi skriptet sjekksummen: `EKORN_SHA256=$(sha256sum …)`. Skriptet stopper hvis fila ikke har den.
- Linux-pakken har attest fra v1.6.1. For eldre utgaver finnes den ikke. Da er `EKORN_SHA256` eneste vei.

Legger du et `ekorn` du har bygget selv i mappa (uten `ekorn.versjon` ved siden av), brukes det som det er.

Slik blir folk med:

- I vinduet: **Lagring**, **En invitasjon**, og lim inn adressen (`https://s3.dittdomene.no`). Ekorn viser hvem stedet er, hvor det ligger og hvor stor plassen er, før noe legges til.
- I terminalen: `ekorn lager bli-med --adresse https://s3.dittdomene.no`.
- Er Ekorn bygget med `EKORN_STANDARD_LAGER=https://s3.dittdomene.no`, står **Forrådet** først under Lagring, og `ekorn lager bli-med --standard` virker uten adresse. Miljøvariabelen med samme navn peker en ferdig bygget Ekorn et annet sted.

Det som stopper misbruk, er at plassen er liten og at det er grenser:

| Grense | Standard | Valg |
|---|---|---|
| Nye plasser per adresse per døgn (for IPv6: per nett, /64) | 3 | `--per-adresse` |
| Filer per plass | 200 | `garage bucket set-quotas --max-objects` |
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
| Sikkerhetskopier | `/var/log/ekorn-lager-kopi.log` | En linje med tidspunkt når en sikkerhetskopi begynner, og en når den er ferdig (størrelsen og øyeblikksbildet) eller mislyktes. De siste 2000 linjene. |
| Tilgang til lagringen | `docker compose logs garage` | En linje per forespørsel: tidspunkt, nøkkel-ID, metode og sti (bøtte og filnavn). Slik ser du hvilken plass som ble skrevet til eller lest fra, og når. |
| Påmeldinger | `docker compose logs paamelding` | En linje hver gang en plass gis. Aldri adressen til den som spurte. |
| Nettet foran | `docker compose logs caddy` | Sertifikater og feil. Caddy fører ikke hver forespørsel. |

Docker holder loggene til fem filer på 10 MB per tjeneste, så de fyller ikke disken. Innholdet i kopiene står aldri i noen logg: det er kryptert før det kommer til tjeneren. Caddy sender ikke adressen til den som spør, videre til Garage, så den står ikke i Garages logg.

## Hvis lagringsserveren blir angrepet

Regn med at en tjener på nettet blir angrepet, og at den som prøver, har lest koden. Slik står det når noen har tatt over maskinen helt (root, Garage, påmeldingen og `garage.toml`):

**Det de ikke kan:**

- **Lese regnskapet.** Hver kopi er kryptert med [age](https://age-encryption.org) på eierens maskin, til eierens nøkkel (og regnskapsførerens, hvis eieren har lagt den til), før den sendes (`crates/core/src/sikre.rs`). Nøkkelen forlater aldri eierens maskin, og tjeneren har den ikke.
- **Bytte ut en kopi.** Lista over kopiene (`lager.json`) er signert med eierens ed25519-nøkkel. Årskontrollen godtar bare en kopi med den sjekksummen lista oppgir, som lar seg låse opp, og som har den samme låsen (`laas.json`) som ble sikret (`crates/core/src/lager.rs`, `kontroller_med`). En endret kopi telles som endret og erstattes med en hel. En liste som ikke er signert med eierens nøkkel, brukes ikke.
- **Komme videre til eierne.** Tjeneren får aldri eierens nøkler, fødselsnummer eller tilgang til Maskinporten. Ekorn snakker med den bare over https, og en invitasjon som peker et annet sted enn stedet sa, avvises.

**Det de kan:**

- **Slette eller holde tilbake** kopier og lister, eller svare med en eldre liste. Ekorn bruker den nyeste signerte lista den finner, og den i regnskapsmappa først.
- **Se metadata**: navnene på filene (`ekorn/<organisasjonsnummer>/<år>.tar.gz.age`), størrelsen, når de ble skrevet og lest, adressene forbindelsene kom fra, og innholdet i `lager.json` (årene, sjekksummene, navnene på lagringsstedene og antallet mottakere). Lista er signert, ikke kryptert.
- **Lyve om sikkerhetskopien.** Datoen i `paamelding/kopi.json` er den som driver sitt ord.

**Hvordan eierne merker det.** Årskontrollen (`ekorn lager kontroller`, og påminnelsen i appen) henter hver kopi fra hvert lagringssted og låser den opp. Mangler en kopi eller er den endret, står det i rapporten, og Ekorn legger en hel kopi tilbake fra et annet sted eller fra originalen. Svarer ikke stedet, sier kontrollen det. Den som bruker Forrådet alene (det teller som tre fordi tjeneren har sin egen sikkerhetskopi), har bare originalen hvis Forrådet blir slettet, til et annet sted er lagt til. Årskontrollen sier fra om at kopien mangler.

**Det du gjør:**

1. Ta maskinen av nettet, og sett opp en ny fra sikkerhetskopien (`hent-tilbake.sh`) om den er fra før angrepet.
2. Lag nye hemmeligheter: nye admin-tokener med `sudo ROTER=1 ./sett-opp.sh …` (de gamle slettes i Garage og virker ikke lenger), og lim det nye inn i Ekorn. Tror du `garage.toml` er lest, lag en ny `rpc_secret` også.
3. Gi alle vennene en ny kode (**Ny kode** i lista over vennene): de gamle nøklene kan være kopiert.
4. Si fra der folk finner stedet, og be dem kjøre årskontrollen.

## Slik er det testet

`crates/core/tests/lager_drift.rs` kjører mot en falsk Garage (også påmeldingen og grensene), og, når `EKORN_GARAGE` peker på Garage-programmet, mot en ekte Garage: koble til, invitere, vennen blir med og skriver, leser og låser opp en prøvefil, ny kode stenger den gamle ute, og å stenge virker. Påmeldingen prøves på samme måte på en ekte port: en Ekorn spør, blir med og prøver stedet, får nei når grensen er nådd, og søppel på porten gir et svar og ikke en heng.

Sikkerhetskopien er prøvd for hånd mot en ekte Garage uten Docker: `kopi.sh` kopierte, `hent-tilbake.sh` satte tjeneren opp i en tom mappe, og bøtta, nøkkelen og tildelingen var tilbake. Et objekt lagret før sikkerhetskopien ble hentet over S3 fra den gjenopprettede tjeneren, med den samme nøkkelen, og var likt bit for bit. Skriptene er ikke kjørt som root på en ekte tjener med Docker. Det som er prøvd for hånd i Docker: Garage v2.6.0 uten `admin_token`, som bruker 10001 med `read_only` og `cap_drop: [ALL]`; tokenet med begrenset omfang svarer på helsesjekken, men får nei på `ListKeys` og `CreateAdminToken`; påmeldingen med de samme begrensningene ga en plass med sitt eget token; Caddy starter som bruker 10001 på port 443, og admin-adressen avviser alle når `ADMIN_TILLAT` ikke er satt. Sperren for opplasting i deler er prøvd med Caddy 2.11 foran en ekte Garage: PUT, GET og HEAD går gjennom, og `POST`, `uploads` og `uploadId` får nei, også når navnet er kodet (`uploa%64Id`). `sett-opp.sh` er kjørt uten Docker (`UTEN_DOCKER=1`) mot en Garage i Docker: tokenene lages én gang, gjenbrukes, og byttes med `ROTER=1`, og argumenter med anførselstegn eller klammer stoppes.
