# Bodil

[![Lisens: MIT](https://img.shields.io/badge/lisens-MIT-blue)](LICENSE)
[![Skrevet i Rust](https://img.shields.io/badge/skrevet%20i-Rust-b7410e)](crates/)
[![Nettsted](https://img.shields.io/badge/nettsted-mmichelli.github.io%2Fbodil-1b2a4a)](https://mmichelli.github.io/bodil/)

**Regnskap for et passivt holdingselskap, på din egen maskin.**

Et holdingselskap som bare eier aksjer og har en bankkonto, må likevel føre regnskap og levere årsregnskap, skattemelding og aksjonærregisteroppgave hvert år. Bodil er en gratis, lokal app som tar deg fra bankens CSV-fil til ferdige filer, ett spørsmål om gangen. Ingenting sendes ut av maskinen, og du trenger verken regnskapssystem, konto eller abonnement.

![Veiviseren](docs/veiviser.png)

> **Bodil er et hjelpeverktøy, ikke en regnskapsfører.** Det appen lager må kontrolleres før innsending. La en regnskapsfører se over det første året. Se [Grenser og ansvar](https://mmichelli.github.io/bodil/grenser/).

Nettstedet forklarer mer enn denne fila: **[mmichelli.github.io/bodil](https://mmichelli.github.io/bodil/)**. Der ligger også [regnskapsguiden](https://mmichelli.github.io/bodil/regnskap-for-holdingselskap/), 16 kapitler om hvordan regnskapet for et holdingselskap føres, med henvisning til paragrafene.

## Hvem det er for

**Passer:** et aksjeselskap som eier aksjer i andre selskaper og ellers bare har en bankkonto: bankgebyrer, bankrenter, noen få regninger, kanskje mottatt utbytte, lån fra eier og utbytte til eier.

**Passer ikke:** selskaper med ansatte, salg eller merverdiavgift, lån i banken eller kassekreditt, lån fra selskapet til eier, eller andre eiendeler enn aksjer og bank (eiendom, utlån, fond). Bodil stopper og sier fra når den møter noe den ikke kan føre. Den gjetter ikke. [Sjekk om selskapet passer](https://mmichelli.github.io/bodil/passer-det/).

## Et år i sju steg

| Steg | Hva du gjør | Hva Bodil gjør |
|---|---|---|
| 1. Bank | Laster ned årets transaksjoner som CSV fra nettbanken | Leser fila, også norske formater med semikolon og egne inn/ut-kolonner |
| 2. Veiviser | Svarer på det bare du vet: hva en overføring til deg var, saldoen 31.12, ubetalte regninger, utbytte | Fører alt annet selv etter en [låst modell](docs/modellen.md), forklarer hvert valg, og stopper på det den ikke kan føre |
| 3. Bilag | Legger ved fakturaer, protokoller og årsoppgaven | Sier hvilke dokumenter året trenger og hvorfor, og oppdager om et bilag endres |
| 4. Gjennomgang | Sender én fil til regnskapsføreren | Samler svar, regler, transaksjoner, skatteberegning og kontroller. Uten fødselsnummer |
| 5. Protokoll | Oppgir når generalforsamlingen ble holdt | Skriver protokollen fra det kontrollerte regnskapet |
| 6. Filer | Oppgir formuesverdien av aksjene | Lager årsregnskapet, skattemeldingen med næringsspesifikasjon og aksjonærregisteroppgaven |
| 7. Lås | Bekrefter at alt er sendt inn | Låser året med sjekksummer, og lager en kryptert kopi du kan legge hvor du vil |

Hvert tall kontrolleres mot bokføringsmodellen før noe skrives. Alt som gjøres, står i en logg du kan lese.

## Kom i gang

Det finnes ingen ferdige nedlastinger ennå. Du bygger fra kildekoden, med [Rust](https://rustup.rs) installert:

```bash
sudo apt install libgtk-4-dev libadwaita-1-dev     # Ubuntu 24.04 eller nyere, bare for vinduet
git clone https://github.com/mmichelli/bodil && cd bodil
cargo build --release

mkdir ~/holding && cd ~/holding                    # mappa der regnskapet ditt skal ligge
/sti/til/bodil/target/release/bodil start          # lager selskap.yaml: fyll inn selskapet ditt
/sti/til/bodil/target/release/bodil-app            # vindu
/sti/til/bodil/target/release/bodil                # eller terminal: viser hvor du står
```

Så: `bodil foer 2025 --bank <fila fra banken>`, og følg det appen sier. `bodil` uten noe mer viser hvor hvert år står og hva som er neste steg. `bodil hjelp` viser alle kommandoene. Mer i [Kom i gang](docs/kom-i-gang.md) og [Bruk](docs/bruk.md).

## Ærlig om hvor det står

| | |
|---|---|
| Veiviser, bilag, gjennomgang, protokoll, tallgrunnlag, filer til myndighetene, låsing, kryptert kopi | Ferdig, i terminalen (`bodil`) og i vinduet (`bodil-app`) |
| Linux-app (GTK 4 / libadwaita) | Ferdig |
| Mac- og Windows-app | Ikke bygget. Terminalprogrammet kan bygges der |
| Ferdige nedlastinger | Finnes ikke ennå |
| Innsending fra appen | Under arbeid. En prøveutgave sender bare til myndighetenes testmiljø, og ekte innsending er sperret. Du sender filene selv, foreløpig med [Wenche](https://github.com/olefredrik/Wenche) |
| Notene til årsregnskapet | Lages av Wenche |
| Driftsselskaper | Utenfor det Bodil gjør, og blir ikke bygget |

## Personvern

- Alt ligger i en mappe på maskinen din. Regnskapet føres uten nett.
- Fødselsnummer står bare i `selskap.yaml`, `<år>/config.yaml` og aksjonærregisterfilene. De er unntatt fra git, og fødselsnummer skrives aldri i regnskapet, protokollen, loggen eller gjennomgangen.
- Bilag og bankeksport er også unntatt fra git, men blir med i låsen og i den krypterte kopien.
- Kopien krypteres med [age](https://age-encryption.org) og en nøkkel som bare du har. Mister du nøkkelen, kan ingen lese kopien.

## Trenger jeg en AI-assistent?

Nei. Appen stiller spørsmålene selv, og regner selv.

Vil du ha noen å spørre underveis, kan en AI-assistent som kan lese mappa lede deg gjennom året (`veiviser`-skillen) eller se over et ferdig år som en kritisk leser (`gjennomgang`-skillen). Assistenten bruker de samme kommandoene som deg, svarer aldri på dine vegne, og endrer ikke tallene.

## Hvordan vet jeg at det er riktig?

- Bokføringsmodellen er liten og låst: [modellen](docs/modellen.md) lister hver hendelse Bodil fører. Alt annet stopper den på.
- Modellen finnes også som formell spesifikasjon, og koden kontrolleres mot den. Det er utviklernes verktøy: du trenger det ikke for å bruke appen.
- Filene til myndighetene valideres mot Skatteetatens og Brønnøysundregistrenes skjemaer.
- Automatiske tester, og gjentatte brukertester der hvert funn er blitt en test.

Det erstatter ikke at et menneske som kan regnskap ser over.

## Takk og opphav

Bodil er et selvstendig prosjekt som bygger på ideer og MIT-lisensiert kode fra to andre:

- **[olefredrik/Bodil](https://github.com/olefredrik/Bodil)**: den opprinnelige regnskapsmalen for passive holdingselskaper. Den låste bokføringsmodellen, arbeidsflyten og navnet kommer derfra. MIT-lisens.
- **[olefredrik/Wenche](https://github.com/olefredrik/Wenche)**: verktøyet for innsending til myndighetene. Måten filene til myndighetene bygges på er oversatt derfra til Rust, og Wenche er fortsatt veien for selve innsendingen. MIT-lisens.

Opphavsretten til den opprinnelige koden står i [LICENSE](LICENSE). Alle som er brukt og takket: [Takk til](https://mmichelli.github.io/bodil/takk/).

## Lisens

[MIT](LICENSE). Utgitt «som det er», uten garanti.

## For utviklere

Se [DEVELOPERS.md](DEVELOPERS.md): hvordan koden er lagt opp, hvordan den testes, og hvordan nettstedet bygges.
