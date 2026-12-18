# Bruk

Det er ingen app å installere og starte, og ingen nettside. Du «kjører» Bodil ved å snakke med Claude Code: skillene ligger i `.claude/skills/` og oppdages automatisk når du åpner repoet.

## Samtalebasert eller kommandobasert?

Du starter en skill på én av to måter, og kan blande dem fritt:

- **Kommandobasert (eksplisitt):** skriv en skråstrek-kommando i chatten. Når du taster `/` dukker en liste opp, og du skal se `/bokforing`, `/protokoll`, `/wenche-config` og (valgfritt) `/folio-import` der.
- **Samtalebasert (la Claude velge):** be om det med vanlige ord, f.eks. «før regnskapet for 2026», så starter Claude riktig skill selv.

Begge gjør det samme. Skråstrek gir deg eksplisitt kontroll; vanlige ord er ofte nok når du vet hva du vil ha gjort.

!!! note "Én skill av gangen"
    Du kjører én skill, ser på resultatet, og går videre til neste. Claude sender **ingenting** selv. Innsendingen gjør du i Wenche helt til slutt. Og Claude stopper og spør hvis noe ikke passer den [låste modellen](modellen.md), i stedet for å gjette.

## Årshjul

For hvert regnskapsår kjører du skillene slik. Bytt ut `<år>` med året, f.eks. legg bankeksporten i `2026/bankeksport.csv`:

1. **`/bokforing`** → lager `<år>/regnskap.md` (resultatregnskap + balanse + skattemessige tall + transaksjonslogg). Finnes det ikke et Bodil-ført fjorår å hente det fra, spør Claude om fremførbart underskudd fra fjorårets skattemelding.
2. **Avgjør utbytte for året** sammen med Claude (kun hvis det er fri egenkapital å dele ut). Utbyttet avsettes som gjeld per 31.12 og utbetales året etter.
3. **Kontroller regnskapet** med `python3 scripts/tla_sjekk.py <år>`. Skriptet kjører transaksjonsloggen gjennom den [formelle modellen](tla.md), sammenligner hvert tall, og skriver hovedboken som SAF-T.
4. **`/protokoll`** → lager `<år>/protokoll.md` (godkjenner regnskapet og vedtar avsetningen, og er bilaget for den).
5. **`/wenche-config`** → lager `<år>/config.yaml` + en sjekkliste, og kjører `wenche valider-aarsregnskap` for deg.
6. **Overfør til Wenche og send inn** (se under).

Bruker selskapet Folio som bank, kan du la [Folio-integrasjonen](folio.md) hente bankeksporten automatisk før steg 1. Ellers laster du ned CSV-en fra banken selv.

!!! info "Frister"
    Aksjonærregisteroppgave 31. januar · skattemelding 31. mai · årsregnskap 31. juli. Merk: det manuelle skjemaet for aksjonærregisteroppgaven fases ut, så fra januar 2027 må også den gå via Wenche. `python3 scripts/frister.py` viser hva som står for tur, og `--ics` lager en kalenderfil med varsler (se [Frister og påminnelser](tla.md#frister-og-paminnelser)).

## Overfør til Wenche og send inn

`config.yaml` er broen til Wenche. Du sender inn på én av to måter:

- **Hostet ([wenche.cloud](https://wenche.cloud), anbefalt):** gå til wenche.cloud, koble selskapet til Altinn, og under **Tall** klikk **Hent tall fra Bodil** og last opp `<år>/config.yaml`. Ingen installasjon nødvendig.
- **Self-hosted (lokalt):** `cd <år> && wenche`, som laster `config.yaml` fra mappen.

Begge veier: gå gjennom fanene, fyll inn noter i **Dokumenter**-fanen, kontroller tallene, og send inn. Detaljer og personvern (fødselsnummer i `config.yaml`) står i [Bodil og Wenche](bodil-og-wenche.md).

## Lås året

Når innsendingen er bekreftet, lås året så det ikke kan endres uten spor:

```bash
python3 scripts/laas.py <år>
```

Skriptet skriver `<år>/laast.json` og viser kommandoene for commit, tagg og push. Hele arbeidsflyten med grener, tagger og rettelser står i [Arbeidsflyt og låsing](arbeidsflyt.md).
