# Innsending fra Ekorn: Maskinporten

*In English: [maskinporten.en.md](maskinporten.en.md).*

Ekorn sender aksjonærregisteroppgaven, årsregnskapet og skattemeldingen selv. Flyten er
prøvd mot opptak av svar, ikke mot de ekte tjenestene. Prøv den mot testmiljøet først.
Produksjon er åpent, men bare gjennom porten under.

| Dokument | Kommando | Levert når |
|---|---|---|
| Aksjonærregisteroppgaven (RF-1086) | `ekorn send 2025 aksjonaerregister` | Skatteetaten har godtatt bekreftelsen |
| Årsregnskapet | `ekorn send 2025 aarsregnskap` | Du har signert i Altinn med BankID |
| Skattemeldingen med næringsspesifikasjon | `ekorn send 2025 skattemelding` | Du har trykket «Send inn» i Altinn med BankID |

Myndighetene slipper ikke inn et program uten at selskapet har gitt det en nøkkel.
Ordningen heter Maskinporten og drives av Digdir. Dette gjøres én gang.

## Hvor lang tid det tar

Ekorns del, nøkkelen og prøven av innloggingen, tar minutter. Resten venter på andre: at
selskapet godtar Digdirs bruksvilkår, at Skatteetaten gir selskapet tilgang til
aksjonærregisteret, og at en systembruker godkjennes for selskapet i Altinn. Hvor lang tid
godkjenningene tar, avhenger av dem, og det kan ikke Ekorn love noe om. Begynn i god tid før
den første fristen. Er fristen nær og oppsettet ikke klart, lever årsregnskapet selv
i Altinn i år. Skattemeldingen og aksjonærregisteroppgaven kan et aksjeselskap bare levere fra
et regnskaps- eller årsoppgjørsprogram: spør en regnskapsfører om å levere dem for deg.

I vinduet ligger det samme under «Send inn» på årskortet.

## Det du trenger

1. **En klient i Maskinporten.** Den lages i Digdirs selvbetjening
   (sjolvbetjening.samarbeid.digdir.no) av en som kan logge inn på vegne av selskapet.
   Selskapet må først ha godtatt Digdirs bruksvilkår. Det finnes en egen selvbetjening
   for testmiljøet.
2. **Tilganger (scopes) på klienten:**
   - `skatteetaten:innrapporteringaksjonaerregisteroppgave` for aksjonærregisteroppgaven.
     Skatteetaten må gi selskapet tilgang før scopet kan velges.
   - `altinn:instances.read` og `altinn:instances.write` for årsregnskapet.
   - `skatteetaten:formueinntekt/skattemelding`, `altinn:instances.read` og
     `altinn:instances.write` for skattemeldingen. Ekorn ber om ett token med
     alle tre, og et systembruker-token for selskapet (`authorization_details` med
     `urn:altinn:systemuser` og selskapets org.nr.). Systembrukeren må
     være godkjent for selskapet i Altinn, med tilgang til Altinn-appen
     `skd/formueinntekt-skattemelding-v2`. Det oppsettet gjør ikke Ekorn.
3. **En nøkkel.** Den lager Ekorn.

## Stegene

```
ekorn maskinporten nokkel
```

lager tre filer i `~/.config/ekorn/`:

| Fil | Hva |
|---|---|
| `maskinporten_privat.pem` | Den hemmelige nøkkelen. Deles aldri, og skal aldri i regnskapsmappa eller i git |
| `maskinporten_offentlig.pem` | Den du laster opp på klienten i selvbetjeningen |
| `maskinporten.yaml` | Her skriver du klient-ID-en, nøkkel-ID-en (`kid`) du fikk ved opplastingen, og miljøet |

En nøkkel overskrives aldri. Vil du bytte, flytt de gamle filene vekk først.

```
ekorn maskinporten test
```

prøver innloggingen og sier hva som er galt hvis den ikke går. Den sender ingenting til
myndighetene.

```
ekorn innsending 2025
ekorn send 2025 aksjonaerregister
```

viser hva som sendes, og sender først når du har bekreftet. Bekreftelsen må skrives ved
tastaturet: `ekorn send` (og `ekorn laas`) avviser svar fra et skript, en pipe eller en
AI-assistent med skall, og sier at du kan kjøre kommandoen selv eller bruke vinduet. Hvert kall vises med mottaker,
steg og svar, og hvert forsøk havner i loggen (`ekorn logg 2025`), også de som feiler eller
avbrytes. Tokener, innholdet i filene og fødselsnummer skrives aldri til skjerm eller logg.
Kvitteringen lagres i `2025/innsending/kvittering_<dokument>.json`, med sjekksummen av det
som ble sendt.

## Skattemeldingen

`ekorn send 2025 skattemelding` gjør dette:

1. Henter den forhåndsutfylte skattemeldingen hos Skatteetaten
   (`GET /api/skattemelding/v2/2025/<orgnr>`), for partsnummeret og dokument-id-en.
2. Bygger skattemeldingen og næringsspesifikasjonen fra `2025/config.yaml`, med dem.
3. Validerer hos Skatteetaten (`POST /api/skattemelding/v2/valider/2025/<orgnr>`).
   Valideringen lagrer ingenting. Avvises den, vises avvikene med kode og forklaring, og
   ingenting lastes opp.
4. Oppretter en innsending i Altinn-appen `skd/formueinntekt-skattemelding-v2`, setter
   inntektsåret, laster opp konvolutten og fører den fram til bekreftelse.
5. Du logger inn i Altinn med BankID og trykker «Send inn». Skatteetaten krever personlig
   innlogging for det siste steget. Før det er skattemeldingen ikke levert.

Er skattemeldingen skjønnsfastsatt (ikke levert i tide), blir en ny innsending en klage.
Den sender ikke Ekorn: lever den i Altinn.

## Produksjon

Velg **Produksjon** under «Sender til» på Maskinporten-kortet i «Send inn» (eller skriv
`miljo: produksjon` i `~/.config/ekorn/maskinporten.yaml`), så sender Ekorn til myndighetene
på ordentlig. Ekorn spør før det bytter. Produksjon trenger en egen klient fra Digdirs vanlige
selvbetjening: legg inn klient-ID-en og kid under «Endre klient-ID og kid». Ekorn sender da bare når alt dette holder:

- Året har ingen avvik (det samme som `ekorn sjekk` og status viser), og er ikke låst.
- Protokollen og alle påkrevde bilag finnes (`ekorn bilag 2025`).
- `selskap.yaml` har ikke eksempeldataene.
- Du har lest forhåndsvisningen, som sier tydelig at dette er den ekte innsendingen og
  ikke kan tas tilbake, og skrevet **selskapets organisasjonsnummer**. `send` er ikke nok.

I testmiljøet bekrefter du med `send`.

## Når noe går galt underveis

- **Én innsending om gangen.** Mens en innsending pågår, ligger `2025/innsending/.sender`.
  En ny innsending for året, fra terminalen eller vinduet, og `ekorn laas`, venter til den
  er borte. En `.sender` etter et avbrutt forsøk (eldre enn 15 minutter) gjøres om til
  «usikker».
- **Feil før siste steg:** ingenting er levert, og meldingen sier hva som er gjort. Et
  hovedskjema uten bekreftelse, eller en innsending i Altinn som ikke er ført fram, regnes
  ikke som levert.
- **Svaret på siste steg kom ikke fram** (bekreftelsen av RF-1086, eller «neste» i
  Altinn): dokumentet kan ha kommet fram. Ekorn merker det som usikkert
  (`usikker_<dokument>.json`) og ber deg se i Altinn-innboksen. Si så fra hva du fant:

  ```
  ekorn send 2025 aarsregnskap --funnet       # kvitteringen skrives
  ekorn send 2025 aarsregnskap --ikke-funnet  # kan sendes på nytt
  ```
- **Et nytt forsøk som feiler** sletter eller overskriver aldri en kvittering fra før.
- **Årsregnskapet sendes ikke på nytt** mens det er usikkert eller har en kvittering, så
  du ikke får to til signering.
- **Status:** hvert dokument er `sender`, `usikker`, `ikke_sendt`, `sendt_men_endret`
  (filene er laget på nytt etter at de ble sendt) eller `sendt`.

## Det som ikke er med ennå

- **Klage på skjønnsfastsatt skattemelding.**
- **Oppsett av systembrukeren i Altinn** for skattemeldingen. Det gjør du i Altinn.
- **Signeringen av årsregnskapet og «Send inn» for skattemeldingen.** Det gjør du selv i
  Altinn med BankID. Et program kan ikke gjøre det for deg.

## Testdata

Skatteetatens testmiljø bruker syntetiske selskaper og personer fra Tenor
(testdata.skatteetaten.no), som krever innlogging med ID-porten. Bruk aldri ekte
fødselsnummer i testmiljøet.
