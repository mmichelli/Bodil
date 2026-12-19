# Arbeidsflyt og låsing

Et regnskap i git har ingen database som nekter deg å endre et gammelt bilag. Det har noe annet: en historikk som ikke kan skrives om uten at det synes. Denne siden beskriver hvordan grener, tagger og `scripts/laas.py` brukes slik at et innsendt år ikke kan endres uten spor (bokføringsloven § 4 om sporbarhet og § 13 om sikring av regnskapsmateriale, slå opp med `python3 scripts/lov.py bokfl 4`).

## Grener og tagger

| Navn | Hva | Levetid |
|---|---|---|
| `main` | Verktøyet og alle år som er ferdig behandlet. Bare via pull request | Alltid |
| `aar/<år>` | Bokføringen av ett regnskapsår, fra bankeksport til innsending | Til året er låst |
| `rettelse/<hva>` | En feil funnet etter låsing. Rettes med bilag i det åpne året | Kort |
| tagg `innsendt/<år>` | Peker på commiten der året ble låst. Flyttes aldri | Alltid |

## Et regnskapsår, steg for steg

```bash
git switch -c aar/2025 main
```

1. Før året med `bokforing`, avgjør utbytte, og kjør `python3 scripts/tla_sjekk.py 2025`. Commit etter hvert steg, så viser historikken hvordan tallene ble til.
2. Lag `protokoll` og `wenche-config`. Åpne en pull request mot `main` og la regnskapsfører se over den der, om dere vil.
3. Send inn med `ekorn send` (se [maskinporten.md](maskinporten.md)) eller med Wenche.
4. Lås året når alt er sendt inn og godkjent:

    ```bash
    python3 scripts/laas.py 2025
    git add 2025/ && git commit -m "Lås regnskapsåret 2025"
    git tag -a innsendt/2025 -m "Regnskapsåret 2025 er sendt inn"
    git push origin HEAD innsendt/2025
    ```

5. Flett pull requesten til `main` og slett grenen `aar/2025`.

## Hva låsen er

`laas.py <år>` skriver `<år>/laast.json` med:

- SHA-256 av hver fil i årets mappe, også de som ikke ligger i git (bankeksport, bilag, `saf-t.xml`, `config.yaml`)
- utgående balanse
- hashen av forrige års lås, slik at årene henger sammen i en kjede

Fra da av regner `python3 scripts/laas.py --kontroller` ut alt på nytt og stopper på:

| Funn | Betyr |
|---|---|
| En fil er endret, slettet eller lagt til | Det låste året er rørt |
| Låsen er ikke lik den som ble tagget | Noen har skrevet en ny lås over den gamle |
| Forrige års lås er endret | Kjeden er brutt |
| Neste års inngående balanse er ikke lik utgående | Det nye året bygger ikke på det som ble sendt inn |

Kontrollen kjøres tre steder: av GitHub på hver push og pull request (`.github/workflows/laas.yml`), av `tla_sjekk.py` før hvert årsoppgjør, og av deg når du vil. `tla_sjekk.py` skriver heller ikke nye spesifikasjoner eller ny SAF-T-fil for et låst år.

## Rette en feil i et låst år

Ikke endre det låste året. Lag en gren `rettelse/<hva>`, før et rettebilag i det åpne året med en forklaring som viser til det opprinnelige bilaget, og la det gå gjennom den vanlige kontrollen. Påvirker feilen skattemeldingen eller årsregnskapet som er sendt inn, er det en sak for regnskapsfører: da kan det være nødvendig å sende inn på nytt.

Har du endret en fil i et låst år ved et uhell, hent den tilbake:

```bash
git checkout innsendt/2025 -- 2025/regnskap.md
```

## Sett opp vernet på GitHub

Låsen er bare så sterk som stedet taggen ligger. Gjør dette én gang i det private repoet ditt (**Settings**):

1. **Rules → Rulesets → New tag ruleset:** mønster `innsendt/*`, med «Restrict updates» og «Restrict deletions». Da kan en tagg ikke flyttes eller slettes.
2. **Rules → Rulesets → New branch ruleset** for `main`: krev pull request, krev at statussjekken «Låste år er uendret» er grønn, og blokker force push.

## Hvor står jeg?

```bash
python3 scripts/ekorn.py
```

viser hvert år med hva som er gjort, hva som er neste steg, og de nærmeste fristene. Kommandoen endrer ingenting.

## Sikre året utenfor maskinen

Bankeksport, bilag og SAF-T-fila ligger ikke i git. `sikre.py` pakker hele det låste året til én kryptert fil og legger den i en mappe du velger:

```bash
python3 scripts/sikre.py --ny-nokkel                    # én gang
python3 scripts/sikre.py 2025 --til ~/Jottacloud/regnskap
```

- **Mappa** kan være en skymappe som synkroniseres, en ekstern disk, eller en bøtte montert som mappe. Velg et sted i Norge eller EØS (bokføringsloven § 13, bokføringsforskriften § 7-5).
- **Fila** er kryptert med [age](https://age-encryption.org). Den som har fila uten nøkkelen, kan ikke lese noe, så tjenesten du lagrer hos trenger ikke være en du stoler på med regnskapet.
- **Kopien leses tilbake** med en gang og sjekkes fil for fil mot låsen. Kvitteringen i `sikring/<år>.json` committes.
- **Flere lesere:** legg regnskapsførers offentlige nøkkel på en egen linje i `mottakere.txt` før du sikrer, så kan begge åpne fila.

```bash
python3 scripts/sikre.py --kontroller ~/Jottacloud/regnskap/2025.tar.gz.age   # prøv kopien
python3 scripts/sikre.py --gjenopprett <fil> --til <mappe>                    # hent alt tilbake
```

!!! danger "Nøkkelen"
    Nøkkelen ligger i `~/.config/ekorn/nokkel.txt`. Mister du den, kan ingen sikrede år leses igjen, og det er i seg selv et brudd på oppbevaringsplikten. Skriv den ut, og lagre den i en passordbehandler. Legg den aldri i git eller sammen med kopiene.

## Det som ikke ligger i git

Bankeksport, bilag, `saf-t.xml` og `config.yaml` er holdt utenfor git av personvernhensyn. Låsen har hashen deres, men ikke innholdet. De er oppbevaringspliktige i fem år: sikre dem med `sikre.py` som beskrevet over. På maskinen som har alt, kontroller med `python3 scripts/laas.py --kontroller --streng`: da er en fil som mangler også en feil.

!!! warning "Grensene"
    Dette gjør endringer synlige og beviselige. Det hindrer deg ikke i å slette både repoet og kopien på GitHub, og det er ikke et system Skatteetaten kjenner ved navn. Om det er nok til å oppfylle kravet om «elektronisk regnskapssystem» fra 2030, er et spørsmål for regnskapsfører (se [lovendringer fra 2027](tla.md#lovendringer-fra-2027)).

## Hvorfor ikke en database

En SQLite-fil ville gitt spørringer, men ikke sporbarhet: den er binær, så git kan ikke vise hva som ble endret mellom to versjoner, og en rad kan oppdateres uten at noe viser det. Tekstfilene er kilden, og hovedboken utledes fra dem på nytt hver gang av modellen. Trenger du spørringer på tvers av år, er SAF-T-filene laget for det, og de kan leses inn i hva som helst.
