# Formell kontroll (TLA+) og SAF-T

Claude fører regnskapet, men tallene skal ikke hvile på at Claude regnet riktig. Bodil har derfor en formell modell av den [låste bokføringsmodellen](modellen.md) i [TLA+](https://lamport.azurewebsites.net/tla/tla.html), og et skript som kjører hvert ført regnskapsår gjennom den.

Det gir tre kontroller:

| Kontroll | Hva den svarer på | Hvor |
|---|---|---|
| Modellsjekk | Er reglene selv konsistente, for alle tenkelige forløp? | `tla/MC.tla` |
| Sporsjekk | Følger *ditt* `regnskap.md` reglene, og stemmer tallene? | `scripts/tla_sjekk.py` |
| SAF-T | Er hovedboken gyldig i Skatteetatens standardformat? | `<år>/saf-t.xml` |

## Kjør sjekken for et år

```bash
python3 scripts/tla_sjekk.py 2025
```

Skriptet regner ikke selv. Det leser `2025/regnskap.md`, gjør transaksjonsloggen om til en rekke hendelser, og lar modellsjekkeren TLC kjøre dem gjennom `tla/Bodil.tla`. Modellen avgjør om hver hendelse er tillatt, fører en dobbelt hovedbok, og regner ut skatt, årsresultat og balanse. Deretter sammenlignes hver linje i `regnskap.md` med det modellen kom fram til.

- **Exit 0:** transaksjonsloggen er et lovlig forløp, og alle tall stemmer.
- **Exit 1:** avvik. Skriptet sier hvilken linje som er feil, eller hvilken transaksjon modellen ikke tillater og hvorfor (for eksempel en nedbetaling større enn lånet, eller utbytte uten dekning etter aksjeloven § 8-1).
- **Exit 2:** sjekken kunne ikke kjøres (mangler Java, `tla2tools.jar` eller input).

### Dette trenger du

- **Java** 11 eller nyere.
- **TLA+-verktøyene** (`tla2tools.jar`), lastet ned én gang til `tla/` (fila er gitignored):

    ```bash
    curl -L -o tla/tla2tools.jar https://github.com/tlaplus/tlaplus/releases/download/v1.7.4/tla2tools.jar
    ```

- **PyYAML** for å lese `selskap.yaml`, og **lxml** eller `xmllint` for å validere SAF-T-fila.

## SAF-T Financial

[SAF-T Financial](https://www.skatteetaten.no/saf-t) er Skatteetatens standardformat for utveksling av regnskapsdata, og det regnskapssystemer eksporterer. Når sporsjekken går gjennom, skriver skriptet hovedboken modellen førte som `<år>/saf-t.xml` og validerer den mot Skatteetatens XSD (bundlet i `skjema/saf-t/`, hentet fra [Skatteetaten/saf-t](https://github.com/Skatteetaten/saf-t)).

- Versjon 1.30 brukes til og med regnskapsåret 2026, og 1.40 fra 2027, slik Skatteetaten krever. Overstyr med `--saft-versjon`.
- Fila er gitignored: den inneholder alle transaksjonene dine.
- Hver konto har grupperingskode mot næringsspesifikasjonen, slik 1.30 krever. Kontoplanen står i `tla/Bodil.tla` og `scripts/tla_sjekk.py`.

Med `--wenche` importeres fila i tillegg med `wenche importer-saft`, og tallene Wenche leser ut sammenlignes med modellens. Det er en uavhengig kontroll av at hovedboken gir de samme tallene som `config.yaml`. Wenche kan også ta imot SAF-T-fila direkte i stedet for `config.yaml` (**Tall** → importer fra SAF-T).

!!! warning "Hva dette ikke beviser"
    XSD-valideringen sjekker formatet, ikke innholdet: at en konto har fått *riktig* grupperingskode, og at en transaksjon er klassifisert riktig i utgangspunktet, kan ingen av kontrollene avgjøre. Sporsjekken beviser at regnskapet følger modellen, ikke at modellen passer selskapet ditt eller at loven er tolket riktig. La regnskapsfører se over, særlig første år. Om selskapet er pliktig til å kunne levere SAF-T, er også et spørsmål for regnskapsfører: Bodil lager fila uansett.

## Hva modellen sier

`tla/Bodil.tla` er lesbar også uten å kunne TLA+: hver hendelse i den låste modellen er én navngitt aksjon med vilkårene sine, og hver egenskap er én navngitt formel. Egenskapene som sjekkes:

- **Balansen går opp**, også midt i året, og hovedbokens prøvebalanse går i null.
- **Hovedboken stemmer med balansen** konto for konto.
- **Ingen negative poster:** lån fra aksjonær, leverandørgjeld, betalbar skatt, avsatt utbytte, eierposter og fremførbart underskudd.
- **Utbytte har dekning** i fri egenkapital (aksjeloven § 8-1), både en avsetning og et utbytte vedtatt i løpet av året.
- **Oppgjør av avsatt utbytte rører ikke egenkapitalen**, og bevegelser i lån fra aksjonær rører verken resultat eller egenkapital.
- **Betaling av skatt og leverandørgjeld er ikke en ny kostnad.**
- **Skatt betales ikke** så lenge det står fremførbart underskudd igjen.
- **Et avsluttet år er disponert fullt ut:** resultatkontoene går i null.

Modellsjekken prøver alle hendelsesforløp innenfor små grenser (to år, noen få hendelser per år, små beløp valgt for å treffe avrunding og tak):

```bash
cd tla && java -cp tla2tools.jar tlc2.TLC -config MC.cfg MC.tla
```

Den går gjennom rundt 3,6 millioner tilstander og tar et kvarters tid, og kjøres i CI når modellen endres. **Endres den låste modellen i `CLAUDE.md` eller i `bokforing`-skillen, skal `tla/Bodil.tla` endres i samme PR.**

## Hjemmel for hver regel

Hver egenskap i modellen bygger på en bestemmelse du kan slå opp i gjeldende lovtekst:

| Regel i modellen | Hjemmel | Slå opp |
|---|---|---|
| Utbytte bare innenfor fri egenkapital, regnet fra sist godkjente balanse | Aksjeloven § 8-1 | `lov.py asl 8-1` |
| Utbytte vedtas av generalforsamlingen etter styrets forslag | Aksjeloven § 8-2 | `lov.py asl 8-2` |
| Ordinær generalforsamling innen seks måneder | Aksjeloven § 5-5 | `lov.py asl 5-5` |
| Datterselskap ved bestemmende innflytelse | Regnskapsloven § 1-3 | `lov.py rskl 1-3` |
| Skattekostnad som egen linje før årsresultatet | Regnskapsloven § 6-1 | `lov.py rskl 6-1` |
| Årsregnskapet sendes inn senest én måned etter fastsetting | Regnskapsloven § 8-2 | `lov.py rskl 8-2` |
| Tre prosent av fritatt utbytte er skattepliktig, unntatt i konsern | Skatteloven § 2-38 | `lov.py sktl 2-38` |
| Konsern krever mer enn 90 % | Skatteloven § 10-4 | `lov.py sktl 10-4` |
| Hovedbok med bokførings- og kontospesifikasjon | Bokføringsloven § 5 | `lov.py bokfl 5` |
| Gjengivelse i standardisert form (SAF-T) | Bokføringsforskriften § 7-8 | `lov.py bokff 7-8` |

```bash
python3 scripts/lov.py asl 8-1            # én paragraf
python3 scripts/lov.py --sok "utbytte" asl # søk
python3 scripts/lov.py --oppdater          # hent ny tekst før årsoppgjøret
```

Skriptet henter [Lovdatas åpne datasett](https://api.lovdata.no) (gjeldende lover og sentrale forskrifter, ajourført) til `.lovdata/`, som er gitignored, og viser når teksten sist ble endret. Det dekker lov og forskrift, ikke forarbeider, rettspraksis, Skatteetatens uttalelser eller regnskapsstandardene.

!!! note "Modellen er en tolkning"
    TLA+-modellen er Bodils lesning av disse bestemmelsene for ett snevert tilfelle, et passivt holdingselskap. Den er ikke en formalisering av loven, og noe slikt finnes ikke. Bokføringsloven § 5 krever for eksempel også spesifikasjon av uttak til eiere, som Bodil ikke lager som egen rapport.

## Betegnelser i transaksjonsloggen

Sporsjekken leser kolonnen «Klassifisert som» i transaksjonsloggen. `bokforing` skriver derfor en av disse betegnelsene først i cella (fri tekst kan følge etter):

| Betegnelse | Hendelse |
|---|---|
| `Lån fra aksjonær (innskudd)` / `(nedbetaling)` | Penger inn fra / ut til eier som lån |
| `Avsatt utbytte (utbetaling)` | Utbetaling av tidligere avsatt utbytte |
| `Utbytte vedtatt i året` | Utbytte vedtatt og utbetalt i året |
| `Utbytte fra datterselskap (NN %)` | Mottatt utbytte, eierandel 20 % eller mer |
| `Utbytte fra andre aksjer (NN %)` | Mottatt utbytte, eierandel under 20 % |
| `Andre finansinntekter` | Renteinntekt fra banken |
| `Rentekostnader` | Renter belastet av banken |
| `Andre driftskostnader` | Alle andre utbetalinger |
| `Kjøp av eierpost (datterselskap)` / `(andre aksjer)` | Kjøp av aksjer |
| `Salg av eierpost (datterselskap, kostpris N)` / `(andre aksjer, kostpris N)` | Salg av aksjer |
| `Betalbar skatt` | Betaling av skatt |
| `Leverandørgjeld` | Betaling av fjorårets ubetalte regning |

## Frister og påminnelser

```bash
python3 scripts/frister.py          # hva som står for tur nå
python3 scripts/frister.py --ics    # lag frister.ics til kalenderen din
```

Kalenderfila har de faste fristene som årlige hendelser med varsel 21, 7 og 1 dag før. Importer den én gang i kalenderen du bruker.
