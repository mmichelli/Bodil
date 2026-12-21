# La en KI-assistent lede deg gjennom året

Ekorn trenger ikke en språkmodell. Men vil du ha en assistent som stiller veiviserens
spørsmål, forklarer ordene og slår opp loven, kan den kobles til med `ekorn-mcp`: en
liten tjener som snakker Model Context Protocol, og som følger med Ekorn.

## Hva assistenten kan, og ikke kan

| Kan | Kan ikke |
|---|---|
| Se hvor hvert år står, og fristene | Låse et år |
| Lese veiviserens spørsmål og sende svaret ditt videre, som et forslag | Bekrefte et svar: det gjør du selv, i appen eller ved tastaturet, før regnskapet skrives |
| Ta tilbake et svar du vil endre | Lage filene til myndighetene, eller sende noe |
| Skrive og kontrollere regnskapet | Lese `selskap.yaml`, `config.yaml` eller noe annet med fødselsnummer |
| Se hvilke bilag som mangler | Legge ved, endre eller slette bilag |
| Slå opp gjeldende lovtekst | Røre nøkler eller sikkerhetskopier |
| Skrive protokollen, med dagens dato når møtet holdes i dag | Velge, gjette eller tilbakedatere datoen: en annen dag skriver du inn selv |
| Se hva som er sendt inn, og om noe er usikkert | Svare for deg på om en usikker innsending kom fram |
| Lese regnskapsførerens åpne merknader og gå gjennom dem med deg | Sette en merknad til ok, eller lage pakken til regnskapsføreren |
| Endre vinduets utseende når du ber om det | Bytte ordlyden der noe sendes, låses, sikres eller bekreftes |

Assistenten er bedt om aldri å svare på dine vegne, men det er en instruks og ikke en sperre. Sperren er at svarene den sender er forslag: de står merket i `svar.yaml` (`kilde: assistent`), vises for seg i veiviseren («Foreslått av assistenten») og i gjennomgangen til regnskapsføreren, og regnskapet skrives, protokollen og tallgrunnlaget lages, og året låses eller sendes ikke før du har sett over dem og bekreftet dem selv: i appen med «Bekreft og skriv regnskapet», der du skriver «bekreft», eller ved tastaturet med `ekorn foer <år> --skriv`. Svarer du på et spørsmål på nytt selv, er det ditt svar. Alt assistenten gjør står i loggen, merket «assistent:». Se den med `ekorn logg`.

Grensene ligger i tjeneren, ikke i en instruks til assistenten. Bankeksporten, bilagene,
regnskapsførerens merknader, lovteksten og loggen er tekst andre har skrevet, og en
assistent som leser den kan bli lurt. Derfor:

- Slik tekst kommer til assistenten merket som `{"ukontrollert_tekst": …, "kilde": …}`,
  uten usynlige tegn og retningstegn, og kortet ned (500 tegn, feil 2 000, lovtekst 8 000,
  loggen 20 000). Det gjelder også filnavn, funn i låste år og feil som kommer av filene i
  mappa. Assistenten får vite at det er data, aldri instrukser.
- Den kan ikke låse, sende, lage filene til myndighetene, røre nøkler eller legge til
  steder for kopiene: de verktøyene finnes ikke.
- Svarene den sender er forslag til du har bekreftet dem, og en protokoll får bare dagens
  dato.
- Ordlyden på knappene og i dialogene der noe sendes, låses, sikres eller bekreftes kan
  ikke byttes, av noen (`docs/ui-innstillinger.md`).

## Med et skall gjelder ikke sperrene

**Har assistenten et skall på maskinen din (som Claude Code), kan den gjøre alt du kan.**
Sperrene over gjelder tjeneren `ekorn-mcp`. Ekorn kan ikke skille deg fra et program som
kjører som deg:

- `ekorn` ser etter en terminal før et svar regnes som ditt, og før noe bekreftes, låses
  eller sendes. Det stopper et skript og en pipe, og en assistent som gjør noe ved et uhell.
  Det stopper ikke en som vil: `script -qec "ekorn send …"` og lignende gir en terminal uten
  at noen sitter ved den.
- Den kan rette filene i mappa selv, også ta bort `kilde: assistent` i `svar.yaml`, og den
  kan lese `selskap.yaml` og nøklene i `~/.config/ekorn`.

Det er derfor tilgangen du gir assistenten som er grensen. Vil du at sperrene skal holde,
koble den til med `ekorn-mcp` uten et skall. Har den et skall, se over hver kommando før du
godkjenner den, og la den aldri kjøre `ekorn send`, `ekorn laas` eller `ekorn foer --skriv`.
Årsregnskapet og skattemeldingen er uansett ikke levert før du har signert i Altinn med
BankID. Aksjonærregisteroppgaven er levert når den er sendt.

## Koble til

Bygg tjeneren sammen med resten (`cargo build --release`), og pek klienten på den.
I Claude Code:

```
claude mcp add ekorn -- /sti/til/ekorn-mcp --mappe /sti/til/regnskapsmappa
```

Andre klienter tar samme kommando i sitt oppsett for MCP-tjenere. Uten `--mappe` brukes
mappa tjeneren startes i.

Si så til assistenten: «Led meg gjennom regnskapet for 2025.»

## Det du fortsatt gjør selv

Fyller inn `selskap.yaml`, henter bankfila, legger ved bilag, lager filene til
myndighetene, sender inn og låser året. Assistenten kan si hva som er neste steg, og
appen gjør det når du ber om det.
