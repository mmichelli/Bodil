# Hente transaksjonene fra Folio

Bruker selskapet [Folio](https://folio.no) som bank, kan Ekorn hente årets transaksjoner
rett derfra, i stedet for at du laster ned en fil selv. Det er den eneste forskjellen:
resultatet er `<år>/bankeksport.csv`, og resten av året går som ellers.

Hentingen **leser bare**. Hvert kall er en lesing av kontoer, transaksjoner og saldo.
Ekorn har ingen kode som kan betale eller flytte penger.

## Én gang: nøkkelen

1. Lag en API-nøkkel hos Folio på app.folio.no/til/api-tilgang mens du er innlogget.
   Velg **lesetilgang**, og kopier nøkkelen med en gang.
2. Lag en fil som heter `.env` i regnskapsmappa, med linja

   ```
   FOLIO_API_NOKKEL=din-nøkkel
   ```

   `.env` ligger ikke i git. Nøkkelen vises aldri på skjermen eller i loggen.

## Hvert år

```
ekorn folio 2025 --vis     # se hva som ville blitt hentet, uten å skrive noe
ekorn folio 2025           # legg det i 2025/bankeksport.csv
ekorn foer 2025            # før året
```

Har selskapet flere kontoer, viser Ekorn dem og ber deg velge: `--konto <nummer eller navn>`.

## Kontrollen

Ekorn henter saldoen 1.1 og 31.12 fra Folio og kontrollerer at inngående saldo pluss
årets transaksjoner gir utgående saldo. Står det `OK`, henger tallene sammen. Står det
`AVVIK`, mangler en transaksjon eller et beløp er uventet: kontroller mot kontoutskriften
før du fører. En bankeksport som finnes fra før overskrives aldri.

Hentingen er prøvd mot opptak av svar i det formatet Folio dokumenterer, ikke mot en
ekte konto i denne versjonen. Bruk `--vis` første gang, og se over linjene.
