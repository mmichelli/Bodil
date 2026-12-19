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

**Ta vare på `garage.toml`**: den har hemmelighetene til tjeneren. Ta sikkerhetskopi av `data/` som du vil, eller la være: vennene har uansett minst to andre lagringssteder.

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

Vennen limer den inn under **Lagring** («Lim inn en invitasjon»). Ekorn prøver lagringsstedet med en gang.

## Vennene

Lista viser hver venn med hvor mye de bruker av kvoten. Den hentes fra tjeneren når du åpner siden, og når du trykker på pila.

- **Ny kode**: når vennen har mistet koden, eller den kan ha kommet på avveie. Ekorn lager en ny nøkkel og tar bort den gamle, så den gamle koden slutter å virke. Bøtta og kopiene står. Vennen fjerner det gamle lagringsstedet i sin Ekorn og limer inn den nye koden.
- **Steng ute**: når en venn slutter. Nøkkelen tas bort, og koden virker ikke lenger. **Bøtta står**: slett den først når vennen sier at kopiene ligger andre steder, og tidligst fem år etter siste regnskapsår i den. Ekorn sletter den ikke; det gjør du med Garage selv (`garage bucket delete`).
- **Sjekk tjeneren** sier om alle lagringsnodene svarer.

Ekorn rører bare bøtter som begynner med `ekorn-`.

## Uten Garage

Driver du en annen S3-tjener (for eksempel MinIO), lager du bøtta, en nøkkel med tilgang bare til den bøtta, og en kvote selv, og lager invitasjonen i terminalen:

```
EKORN_S3_HEMMELIG=<den hemmelige nøkkelen> ekorn lager inviter \
  --navn "Hos Ola" --endpoint https://s3.example.no --bucket ekorn-kari \
  --region <region> --nokkel-id <nøkkel-id> --land NO --kontakt "Ola, 900 00 000"
```

Ekorn skriver koden én gang, og fører den ikke i loggen. Den ser slik ut: `ekorn-lager:…` og åtte tegn sjekksum til slutt, så en skrivefeil oppdages.

## Slik er det testet

`crates/core/tests/lager_drift.rs` kjører mot en falsk Garage, og, når `EKORN_GARAGE` peker på Garage-programmet, mot en ekte Garage: koble til, invitere, vennen blir med og skriver, leser og låser opp en prøvefil, ny kode stenger den gamle ute, og å stenge virker.
