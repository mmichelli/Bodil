# Innsending fra Ekorn: Maskinporten

Ekorn kan sende aksjonærregisteroppgaven og årsregnskapet selv, uten Wenche. I denne
versjonen er det **bare åpnet mot myndighetenes testmiljø**. Koden er skrevet mot
dokumentasjonen og prøvd mot opptak av svar, ikke mot de ekte tjenestene. Til den er
prøvd der, sender du på ordentlig med Wenche (`docs/arbeidsflyt.md`).

Myndighetene slipper ikke inn et program uten at selskapet har gitt det en nøkkel.
Ordningen heter Maskinporten og drives av Digdir. Dette gjøres én gang.

## Det du trenger

1. **En klient i Maskinporten.** Den lages i Digdirs selvbetjening
   (sjolvbetjening.samarbeid.digdir.no) av en som kan logge inn på vegne av selskapet.
   Selskapet må først ha godtatt Digdirs bruksvilkår. Det finnes en egen selvbetjening
   for testmiljøet.
2. **Tilganger (scopes) på klienten:**
   - `skatteetaten:innrapporteringaksjonaerregisteroppgave` for aksjonærregisteroppgaven.
     Skatteetaten må gi selskapet tilgang før scopet kan velges.
   - `altinn:instances.read` og `altinn:instances.write` for årsregnskapet.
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

viser hvilke filer som sendes, og sender først når du har skrevet `send`. Hvert kall
vises med mottaker, steg og svar, og havner i loggen (`ekorn logg 2025`). Tokener,
innholdet i filene og fødselsnummer skrives aldri til skjerm eller logg. Kvitteringen
lagres i `2025/innsending/kvittering_aksjonaerregister.json`.

## Det som ikke er med ennå

- **Produksjon.** Sperret til flyten er prøvd mot testmiljøet.
- **Skattemeldingen.** Filene lages (`ekorn innsending`), men sendes med Wenche.
- **Årsregnskap når selskapet eier «andre aksjer».** Da kreves en note som vedlegg, og
  den lager ikke Ekorn ennå.
- **Signeringen av årsregnskapet.** Den gjør du selv i Altinn med BankID. Et program kan
  ikke gjøre det for deg.

## Testdata

Skatteetatens testmiljø bruker syntetiske selskaper og personer fra Tenor
(testdata.skatteetaten.no), som krever innlogging med ID-porten. Bruk aldri ekte
fødselsnummer i testmiljøet.
