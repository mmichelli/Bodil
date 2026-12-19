# La en KI-assistent lede deg gjennom året

Ekorn trenger ikke en språkmodell. Men vil du ha en assistent som stiller veiviserens
spørsmål, forklarer ordene og slår opp loven, kan den kobles til med `ekorn-mcp`: en
liten tjener som snakker Model Context Protocol, og som følger med Ekorn.

## Hva assistenten kan, og ikke kan

| Kan | Kan ikke |
|---|---|
| Se hvor hvert år står, og fristene | Låse et år |
| Lese veiviserens spørsmål og sende svaret ditt videre | Låse et svar: du kan alltid angre det, og regnskapet skrives først når du ber om det |
| Ta tilbake et svar du vil endre | Lage filene til myndighetene, eller sende noe |
| Skrive og kontrollere regnskapet | Lese `selskap.yaml`, `config.yaml` eller noe annet med fødselsnummer |
| Se hvilke bilag som mangler | Legge ved, endre eller slette bilag |
| Slå opp gjeldende lovtekst | Røre nøkler eller sikkerhetskopier |
| Skrive protokollen, med datoen du sier møtet ble holdt | Velge eller gjette datoen for deg |
| Se hva som er sendt inn, og om noe er usikkert | Svare for deg på om en usikker innsending kom fram |
| Lese regnskapsførerens åpne merknader og gå gjennom dem med deg | Sette en merknad til ok, eller lage pakken til regnskapsføreren |

Assistenten er bedt om aldri å svare på dine vegne, men det er en instruks og ikke en sperre: les svarene den sender. Alt assistenten gjør står i loggen, merket «assistent:». Se den med `ekorn logg`.

Grensene ligger i tjeneren, ikke i en instruks til assistenten. Bankeksporten er tekst
andre har skrevet, og en assistent som leser den skal ikke kunne lokkes til å låse eller
sende noe.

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
