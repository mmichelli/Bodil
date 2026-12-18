# Bodil

[![Lisens: MIT](https://img.shields.io/badge/lisens-MIT-blue)](LICENSE)
[![Skrevet i Rust](https://img.shields.io/badge/skrevet%20i-Rust-b7410e)](crates/)
[![Dokumentasjon](https://img.shields.io/badge/docs-mmichelli.github.io%2FBodil-teal)](https://mmichelli.github.io/Bodil/)

**Regnskap for et passivt holdingselskap, på din egen maskin.**

Et holdingselskap som bare eier aksjer og har en bankkonto, må likevel føre regnskap og levere årsregnskap, skattemelding og aksjonærregisteroppgave hvert år. Bodil er en lokal app som tar deg fra bankens CSV-fil til ferdige filer, ett spørsmål om gangen. Ingenting sendes ut av maskinen, og du trenger verken regnskapssystem eller abonnement.

![Veiviseren](docs/veiviser.png)

> **Bodil er et hjelpeverktøy, ikke en regnskapsfører.** Det appen lager må kontrolleres før innsending. La en regnskapsfører se over det første året. Driftsselskaper (ansatte, salg, mva) er utenfor det Bodil gjør. Se [Ansvar](docs/ansvar.md).

## Slik går et år

| Steg | Hva du gjør | Hva Bodil gjør |
|---|---|---|
| 1. Bank | Laster ned årets transaksjoner som CSV fra nettbanken | Leser fila, også norske formater med semikolon og egne inn/ut-kolonner |
| 2. Veiviser | Svarer på det bare du vet: hva en overføring til deg var, saldoen 31.12, ubetalte regninger, utbytte | Fører alt annet selv etter en [låst modell](docs/modellen.md), forklarer hvert valg, og stopper på det den ikke kan føre |
| 3. Bilag | Legger ved fakturaer, protokoller og årsoppgaven | Sier nøyaktig hvilke dokumenter året trenger og hvorfor, og oppdager om et bilag endres |
| 4. Gjennomgang | Sender én fil til regnskapsføreren, eller lar en AI-assistent lese den | Samler svar, regler, transaksjoner, skatteberegning og kontroller. Uten fødselsnummer |
| 5. Protokoll | Oppgir når generalforsamlingen ble holdt | Skriver protokollen fra det kontrollerte regnskapet |
| 6. Filer | Oppgir formuesverdien av aksjene | Lager årsregnskapet (RR-0002), skattemeldingen med næringsspesifikasjon og aksjonærregisteroppgaven (RF-1086) |
| 7. Lås | Bekrefter at alt er sendt inn | Låser året med sjekksummer, og lager en kryptert kopi du kan legge hvor du vil |

Hvert tall kontrolleres mot bokføringsmodellen før noe skrives. Alt som gjøres, står i en logg du kan lese.

## Status

Dette er under utvikling. Ærlig om hvor det står:

| | |
|---|---|
| Veiviser, bilag, protokoll, tallgrunnlag, innsendingsfiler, låsing, kryptert kopi | Ferdig, i terminalen (`bodil`) og i appen (`bodil-app`) |
| Linux-app (GTK 4 / libadwaita) | Ferdig |
| Mac- og Windows-app | Ikke bygget. Terminalprogrammet kan bygges der |
| Ferdige nedlastinger | Finnes ikke ennå. Du bygger fra kildekoden |
| Innsending fra appen (Maskinporten, Altinn, Skatteetaten) | Ikke bygget. Filene lages, og sendes foreløpig med [Wenche](https://github.com/olefredrik/Wenche) |
| Notene til årsregnskapet | Lages av Wenche |
| Nettbasert kryptert kopi med BankID | Planlagt |

## Kom i gang

```bash
sudo apt install libgtk-4-dev libadwaita-1-dev     # Ubuntu 24.04 eller nyere, bare for appen
git clone https://github.com/mmichelli/Bodil && cd Bodil
cargo build --release

mkdir ~/holding && cd ~/holding                    # mappa der regnskapet ditt skal ligge
/sti/til/Bodil/target/release/bodil start          # lager selskap.yaml: fyll inn selskapet ditt
/sti/til/Bodil/target/release/bodil-app            # vindu
/sti/til/Bodil/target/release/bodil                # eller terminal: viser hvor du står
```

Så: `bodil foer 2025 --bank <fila fra banken>`, og følg det appen sier. `bodil hjelp` viser alt. Mer i [Kom i gang](docs/kom-i-gang.md) og [Bruk](docs/bruk.md).

## Trenger jeg en AI?

Nei. Appen stiller spørsmålene selv, og regner selv.

Vil du ha noen å spørre underveis, kan en AI-assistent som [Claude Code](https://claude.com/claude-code) åpne mappa og lede deg gjennom året (`veiviser`-skillen) eller se over et ferdig år som en kritisk leser (`gjennomgang`-skillen). Assistenten bruker de samme kommandoene som deg, svarer aldri på dine vegne, og endrer ikke tallene.

## Personvern

- Alt ligger i en mappe på maskinen din. Appen kobler seg ikke til noe.
- Fødselsnummer står bare i `selskap.yaml`, `<år>/config.yaml` og aksjonærregisterfilene. De er unntatt fra git, og fødselsnummer skrives aldri i regnskapet, protokollen, loggen eller gjennomgangen.
- Bilag og bankeksport er også unntatt fra git, men blir med i låsen og i den krypterte kopien.
- Kopien krypteres med [age](https://age-encryption.org) og en nøkkel som bare du har. Mister du nøkkelen, kan ingen lese kopien.

## Hvordan vet jeg at det er riktig?

- Bokføringsmodellen er liten og låst: [modellen](docs/modellen.md) lister hver hendelse Bodil fører. Alt annet stopper den på.
- Modellen finnes også som formell spesifikasjon i TLA+ ([docs/tla.md](docs/tla.md)), og Rust-koden kontrolleres mot den. Det er utviklernes verktøy: du trenger verken Java eller TLA+.
- Innsendingsfilene valideres mot Skatteetatens og Brønnøysundregistrenes skjemaer, og sammenlignes med det Wenche lager for de samme tallene.
- Over 200 automatiske tester, og gjentatte brukertester med ulike typer brukere.

Det erstatter ikke at et menneske som kan regnskap ser over.

## Opphav og lisens

Bodil bygger på [olefredrik/Bodil](https://github.com/olefredrik/Bodil), som fører det samme regnskapet gjennom Claude Code, og på [Wenche](https://github.com/olefredrik/Wenche) for innsending. Denne utgaven legger til den lokale appen, veiviseren og kontrollene. Utgitt under [MIT-lisensen](LICENSE), «som det er», uten garanti.
