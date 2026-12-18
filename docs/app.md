# Appen

Bodil har en liten app som viser hvor regnskapet står og lar deg kjøre stegene med knapper i stedet for kommandoer. Den er skrevet i Rust og er ett program uten installasjon.

```bash
cd app && cargo build --release      # én gang, krever Rust (rustup.rs)
./app/target/release/bodil           # start i mappa der regnskapet ligger
```

Appen åpner nettleseren på en adresse som bare finnes på din maskin. Der ser du:

- hvert regnskapsår med stegene som er gjort, og neste steg
- de nærmeste fristene, med dager igjen
- et varsel hvis et låst år er endret

og kan kjøre: kontroll mot modellen, låsing, kontroll av låste år, og kryptert sikring.

## Hva appen er, og ikke er

Appen er et vindu, ikke en ny regnemotor. Knappene kjører de samme skriptene som kommandolinja (`scripts/` og modellen i `tla/`), så du trenger fortsatt Python, Java og `tla2tools.jar` for kontrollen (se [Formell kontroll og SAF-T](tla.md)) og `age` for sikringen. Selve bokføringen, protokollen og Wenche-fila lages fortsatt av Claude via skillene.

## Sikkerhet

- Appen lytter bare på `127.0.0.1`. Den kan ikke nås fra andre maskiner.
- Hver start lager en ny, tilfeldig nøkkel som ligger i adressen appen åpner. Uten den svarer appen ikke, så en annen nettside du har åpen kan ikke kjøre noe.
- Appen kan bare kjøre en fast liste med kommandoer. Ingenting fra nettleseren går til et skall.
- Ingenting sendes ut av maskinen, og siden laster ingenting fra nettet.

Valg: `bodil [MAPPE] [--port N] [--ikke-aapne]`.
