# Kom i gang

Engangsoppsett. Etterpå fører du ett år av gangen, se [Slik går et år](bruk.md).

## 1. Bygg appen

Ferdige nedlastinger kommer med neste utgivelse, under Releases på GitHub. Til da bygger du fra kildekoden. Du trenger [Rust](https://rustup.rs), og for vinduet GTK 4 og libadwaita (Linux).

```bash
sudo apt install libgtk-4-dev libadwaita-1-dev     # Ubuntu 24.04 eller nyere, bare for appen
git clone https://github.com/mmichelli/ekorn && cd ekorn
cargo build --release
```

Du får to programmer i `target/release/`: `ekorn-app` (vinduet) og `ekorn` (terminalen). De gjør det samme og leser de samme filene, så du kan bytte fritt. Legg dem gjerne et sted som ligger i `PATH`.

## 2. Lag mappa for regnskapet

Regnskapet ligger i en vanlig mappe du velger selv. Appen leser mappa den startes i.

```bash
mkdir ~/holding && cd ~/holding
ekorn start          # lager selskap.yaml (en mal) og .gitignore
```

Fyll inn `selskap.yaml`: navn, org.nr., aksjekapital, aksjonærer, eierposter og åpningsbalansen (det som sto i balansen 31.12 året før det første året du fører i Ekorn). Fila forklarer hvert felt. I vinduet gjør «Fyll inn selskapet» det samme i et skjema, og kan søke opp selskapet i Brønnøysundregistrene og fylle inn det som står der, og hente åpningsbalansen fra det siste innsendte årsregnskapet. Skjemaet har plass til flere aksjonærer. Har du ikke tallene til åpningsbalansen for hånden, kan du lagre selskapet likevel: oversikten sier at åpningsbalansen ikke er ferdig, skjemaet kan åpnes igjen, og ingen år føres før den går opp. Tallene står i balansen i fjorårets årsregnskap, som er offentlig hos Brønnøysundregistrene, eller hos regnskapsføreren som sendte det inn. Fila inneholder fødselsnummer, og skal aldri i git.

Ble selskapet stiftet ved at du skjøt inn aksjer i et annet selskap i stedet for penger, sett `tinginnskudd_ved_stiftelse` til den delen av aksjekapitalen.

## 3. Start

```bash
ekorn-app        # vindu
ekorn            # terminal: viser hvor du står og hva som er neste steg
```

Deretter: last ned fjorårets transaksjoner som CSV fra nettbanken, og start veiviseren med `ekorn foer <år> --bank <fila>` eller knappen «Før året».

`ekorn hjelp` viser alle kommandoene.

## Git eller bare en mappe?

Ekorn trenger ikke git. Men legger du mappa i et **privat** git-repo, får du historikk over hva regnskapet sa når, og en kopi utenfor maskinen.

Det er trygt fordi det sensitive holdes utenfor fra start. Kopier `.gitignore` fra Ekorn-repoet til mappa di, og behold den som den er: den holder `selskap.yaml`, `<år>/config.yaml`, aksjonærregisterfilene, nøkler, bilag og bankeksporten ute. Sjekk med `git status` før første push. Repoet må være privat: også uten fødselsnummer er regnskapstall private.

Uansett valg: **bilagene skal oppbevares i fem år**, og de ligger ikke i git. Kopiene på lagringsstedene (`ekorn lager`) tar med alt, også bilag og bankeksport. Se [Lagring](lagring.md).

## Sende inn

Ekorn sender aksjonærregisteroppgaven, årsregnskapet og skattemeldingen selv, med `ekorn send <år> <dokument>` eller «Send inn» i vinduet. Første gang trenger selskapet et oppsett hos Maskinporten. Nøkkelen tar minutter, men resten venter på godkjenninger, så begynn i god tid før fristen. Se [Innsending fra Ekorn: Maskinporten](maskinporten.md). Prøv testmiljøet først. Årsregnskapet signerer du i Altinn med BankID.

Aksjonærregisteroppgaven kan ikke lenger leveres i Altinn: siden juni 2026 sendes den bare fra et regnskapsprogram, som Ekorn eller Wenche.

Du kan også sende med **Wenche**:

- **Hostet ([wenche.cloud](https://wenche.cloud)):** ingenting å installere. Du laster opp `config.yaml` i nettleseren.
- **Lokalt:** `pipx install wenche` og oppsett av Maskinporten, se [Wenche-dokumentasjonen](https://olefredrik.github.io/Wenche/).

Se [Ekorn og Wenche](ekorn-og-wenche.md), også om personvern.

!!! tip "Fører du allerede med Claude Code?"
    Den opprinnelige måten, der Claude Code fører regnskapet med skillene `/bokforing`, `/protokoll` og `/wenche-config`, virker fortsatt. Veiviseren er laget for at du ikke skal trenge den.
