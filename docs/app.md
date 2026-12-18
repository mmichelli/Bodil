# Appen

Bodil har en app som viser hvor hvert regnskapsår står, hva som er neste steg, og når fristene er. Den låser året, kontrollerer låste år og lager den krypterte sikkerhetskopien med knapper. Appen er skrevet i Rust og bruker plattformens eget grensesnitt. Den er ikke en nettside i et vindu, og den sender ingenting ut av maskinen.

![Appen på Linux](app.png)

## Oppbygging

| Del | Innhold |
|---|---|
| `crates/core` | All logikk: bokføringsmodellen, kontroll av regnskapet, status, frister, låsing og kryptert sikring. Ingen `unsafe`, ingen avhengighet til et grensesnitt |
| `crates/cli` | Programmet `bodil` for terminalen |
| `crates/gtk` | Programmet `bodil-app` for Linux, med GTK 4 og libadwaita |

Kjernen skriver de samme filene som Python-skriptene: `laast.json` fra appen godtas av `scripts/laas.py --kontroller`, og en kopi kryptert av appen kan leses med `scripts/sikre.py` eller `age`, og omvendt.

Mac og Windows er ikke bygget ennå. Planen er et eget grensesnitt per plattform (SwiftUI og WinUI 3) oppå den samme kjernen.

## Bygg og kjør

```bash
sudo apt install libgtk-4-dev libadwaita-1-dev   # Ubuntu 24.04 eller nyere
cargo build --release
cd <mappa med regnskapet>
/sti/til/bodil/target/release/bodil-app          # vindu
/sti/til/bodil/target/release/bodil              # terminal
```

Appen leser mappa den startes i. Sett `BODIL_MAPPE` for å peke et annet sted.

## Terminalen

```
bodil                          status for alle år, og frister
bodil sjekk <år>               kontroller regnskapet, skriv spesifikasjoner og SAF-T
bodil kontroller [--streng]    regn ut alle låser på nytt
bodil laas <år>                lås et innsendt år
bodil ny-nokkel                lag krypteringsnøkkel
bodil sikre <år> --til <mappe> kryptert kopi av et låst år
bodil les-kopi <fil>           prøv at en kopi kan leses
bodil innsending <år>          skriv filene til myndighetene fra <år>/config.yaml
bodil logg [<år>]              vis hva som er gjort, kontrollert og skrevet
      [--til <mappe>] [--partsnummer <n>]
```

**Loggen.** Hver kommando som kontrollerer eller skriver noe (`sjekk`, `innsending`, `kontroller`, `laas`, `sikre`, `les-kopi`, `ny-nokkel`), og hver knapp i appen, fører én linje i `logg/bodil.jsonl`: tidspunkt, Bodil-versjon, kommando, år, utfall (ok, avvik eller kunne ikke kjøres), meldingene som ble vist, og filene som ble skrevet med størrelse og SHA-256. Linjer legges bare til. `bodil logg` og Logg-knappen i appen viser den, nyeste først. Loggen inneholder aldri fødselsnummer (bare det som vises på skjermen, og filnavn og sjekksummer), og kan ligge i git sammen med regnskapet.

`bodil innsending <år>` skriver årsregnskapet til Brønnøysund (RR-0002) og aksjonærregisteroppgaven til Skatteetaten (RF-1086, ett underskjema per aksjonær) til `<år>/innsending/`, eller til `--til <mappe>`. Skattemeldingen kontrolleres alltid, og beregnet skatt vises ved siden av ført skattekostnad. Filene til skattemeldingen (RF-1028, næringsspesifikasjonen RF-1167 og konvolutten) skrives når `--partsnummer` er oppgitt: det er Skatteetatens nummer for selskapet, og står i den forhåndsutfylte skattemeldingen. Ingenting sendes. Hvert dokument kontrolleres for seg, og et dokument med feil skrives ikke. Aksjonærregisterfilene inneholder fødselsnummer og er unntatt fra git. Et låst år får ikke nye filer, bruk `--til`.

## Hva appen ikke gjør ennå

- Den kontrollerer et ført regnskap, men fører det ikke: bokføringen gjøres fortsatt av `bokforing`-skillen.
- Den validerer ikke SAF-T-fila mot Skatteetatens XSD og kjører ikke innholdskontrollen. Det gjør `scripts/tla_sjekk.py`, og CI validerer filene Rust skriver med `xmllint`.
- Den sender ikke inn. Årsregnskap, aksjonærregisteroppgave og skattemelding skrives som filer, men selve sendingen (Maskinporten, Altinn, Skatteetaten) og henting av den forhåndsutfylte skattemeldingen er ikke bygget inn ennå. Til da sendes det med Wenche.
- Notene til årsregnskapet og tekstsammendraget av skattemeldingen lages fortsatt av Wenche.
- Protokoll, `config.yaml`, lovoppslag og import fra Folio er fortsatt skill og skript.

## Tester

`cargo test --workspace` trenger verken Java eller Python. Testene dekker modellen regel for regel (vakter, avrunding, fremført underskudd, årsavslutning), lesingen av `regnskap.md`, hele kontrollen med feil lagt inn, SAF-T og spesifikasjoner mot fasit skrevet av Python-utgaven, årsregnskap, aksjonærregisteroppgave og skattemelding mot fasit skrevet av Wenche (46 tilfeller for aksjonærregisteret og 60 for skattemeldingen, med feilmeldingene), skatteberegningen regel for regel, filene til Skatteetaten mot skjemaene i `skjema/rf-1086/` og `skjema/skattemelding/` (med `xmllint` når det finnes, alltid i CI), og et år fra tom mappe til sikret kopi.

At Rust-modellen er den samme som `tla/Bodil.tla`, kontrolleres for seg med `scripts/rust_mot_tla.sh` (`tla.md`). Det er en kontroll av koden, og ingenting en bruker trenger.
