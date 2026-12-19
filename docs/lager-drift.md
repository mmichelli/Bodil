# Drive et lagringssted for venner

Venner som ikke er tekniske, lager ikke S3-nøkler selv. En av oss kan i stedet kjøre en S3-tjener i Norge, lage én bøtte og én nøkkel per venn, og gi vennen en **invitasjon**: én linje vennen limer inn i Ekorn. Ekorn trenger ingen egen tjeneste til dette.

Vennens kopier er kryptert før de forlater vennens maskin. Den som driver lagringsstedet, ser bare krypterte filer, og kan ikke lese regnskapet.

## Det du påtar deg

- Maskinen står i **Norge** (regnskapet skal oppbevares her, bokføringsforskriften § 7-5: `ekorn lov bokff 7-5`).
- Den svarer det meste av tiden. Ekorn tåler at et lagringssted er borte en stund, men sier fra til vennen i årskontrollen.
- Du sletter ikke noe før vennen ber om det. Ekorn sletter aldri en kopi før fem år etter regnskapsårets slutt.
- Du sier fra i god tid hvis du slutter, så vennen kan legge til et annet lagringssted.

## Tjeneren

To vanlige S3-kompatible tjenere som kan kjøres på en liten VPS hos en norsk leverandør eller på en maskin hjemme:

- **Garage** (garagehq.deuxfleurs.fr): laget for små oppsett på flere maskiner, også hjemme. Installasjon og oppsett av klyngen står i prosjektets dokumentasjon.
- **MinIO** (min.io): én tjener, mye brukt. Installasjon står i prosjektets dokumentasjon.

Uansett tjener:

- Bruk **https** med et gyldig sertifikat (for eksempel fra Let's Encrypt bak en omvendt proxy). Ekorn tar bare imot `http://` for adresser på samme maskin, til testing.
- Ta selv sikkerhetskopi av tjenerens disk, eller kjør den på flere maskiner (Garage gjør det innebygd). Vennen har uansett minst to andre lagringssteder.
- Et holdingselskap bruker noen megabyte i året.

## Én bøtte og én nøkkel per venn

Gi hver venn sin egen bøtte og sin egen nøkkel, med tilgang bare til den bøtta. Da kan ingen venn se eller fylle opp en annens.

Med Garage (versjon 1, sjekk mot dokumentasjonen for din versjon):

```
garage bucket create ekorn-kari
garage key create ekorn-kari
garage bucket allow --read --write ekorn-kari --key ekorn-kari
garage bucket set-quotas ekorn-kari --max-size 1GiB
```

`garage key create` skriver ut nøkkel-id-en og den hemmelige nøkkelen. Ta vare på dem til invitasjonen er laget, og ikke lenger.

Med MinIO lager du bøtta, en bruker eller tilgangsnøkkel med en policy som bare gir tilgang til den bøtta, og en kvote, med klienten `mc`. Kommandoene har endret seg mellom versjoner: se prosjektets dokumentasjon.

**Kvote.** Sett en øvre grense per bøtte (1 GiB er mye for et holdingselskap), så en feil hos én venn ikke fyller disken for alle.

## Lag invitasjonen

```
EKORN_S3_HEMMELIG=<den hemmelige nøkkelen> ekorn lager inviter \
  --navn "Hos Ola" --endpoint https://s3.example.no --bucket ekorn-kari \
  --region garage --nokkel-id <nøkkel-id> --land NO --kontakt "Ola, 900 00 000"
```

Uten `EKORN_S3_HEMMELIG` spør Ekorn etter nøkkelen uten å vise den. Regionen er den tjeneren er satt opp med (Garage: `s3_region` i oppsettet).

Ekorn skriver koden **én gang**, og fører den ikke i loggen. Den ser slik ut: `ekorn-lager:…` og åtte tegn sjekksum til slutt, så en skrivefeil oppdages.

## Gi koden til vennen

**Koden er et passord**: den gir tilgang til bøtta. Den er omkodet, ikke kryptert, så den som har den, kan legge filer i bøtta, hente dem og slette dem (men ikke lese kopiene: de er kryptert med vennens egen nøkkel). Gi den på en trygg måte: i en delt passordbehandler, i en melding som slettes etterpå, eller ansikt til ansikt. Ikke i en vanlig e-post, og ikke i en gruppechat.

Vennen limer den inn i vinduet under «Lagring», eller kjører `ekorn lager bli-med` og limer den inn når Ekorn spør. Ekorn prøver lagringsstedet med en gang. Den hemmelige nøkkelen lagres bare i en fil på vennens maskin som bare vennen kan lese, aldri i `lager.yaml` eller i regnskapsmappa.

Kommer koden på avveie: lag en ny nøkkel for bøtta, slett den gamle, og lag en ny invitasjon.

## Når en venn slutter

Vennen fjerner lagringsstedet med `ekorn lager fjern <navn>`. Slett bøtta først når vennen sier at kopiene ligger andre steder, og tidligst fem år etter siste regnskapsår i den.
