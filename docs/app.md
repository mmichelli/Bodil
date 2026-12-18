# Appen

Bodil har en app som viser hvor hvert regnskapsår står, hva som er neste steg, og når fristene er. Den låser året, kontrollerer låste år og lager den krypterte sikkerhetskopien med knapper. Appen er skrevet i Rust og bruker plattformens eget grensesnitt. Den er ikke en nettside i et vindu, og den sender ingenting ut av maskinen.

![Appen på Linux](app.png)

## Oppbygging

| Del | Innhold |
|---|---|
| `crates/core` | All logikk: status, frister, låsing, kontroll og kryptert sikring. Ingen `unsafe`, ingen avhengighet til et grensesnitt |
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
bodil kontroller [--streng]    regn ut alle låser på nytt
bodil laas <år>                lås et innsendt år
bodil ny-nokkel                lag krypteringsnøkkel
bodil sikre <år> --til <mappe> kryptert kopi av et låst år
bodil les-kopi <fil>           prøv at en kopi kan leses
```

## Hva appen ikke gjør ennå

Bokføringen, kontrollen mot modellen og SAF-T-fila lages fortsatt av skillene og `scripts/tla_sjekk.py`. Appen viser om stegene er gjort, men utfører dem ikke.

## Tester

`cargo test --workspace` kjører kjernens tester: et år fra tom mappe til sikret kopi, at endring, sletting og tillegg i et låst år oppdages, at år låses i rekkefølge, og at en skadet kopi eller feil nøkkel ikke kan leses.
