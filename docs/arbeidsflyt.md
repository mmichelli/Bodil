# Arbeidsflyt og låsing

Et innsendt år skal ikke kunne endres uten at det synes (bokføringsloven § 4 om sporbarhet og § 13 om sikring av regnskapsmateriale: slå opp med `ekorn lov bokfl 4`). Ekorn gjør det med en lås per år, en kryptert kopi utenfor maskinen, og en fast vei gjennom året. Alt gjøres i appen (`ekorn-app`) eller med `ekorn` i terminalen. Git er valgfritt: bruker du det, står det til slutt hvordan.

## Et regnskapsår, steg for steg

`ekorn` (uten noe mer) viser hvor hvert år står, hva som er neste steg og de nærmeste fristene. I vinduet står det samme på årskortet, med en knapp for neste steg.

1. **Før året:** `ekorn foer 2025 --bank <fila fra banken>`. Veiviseren fører det reglene avgjør og spør deg om resten, ett spørsmål om gangen. Svarene lagres i `2025/svar.yaml`, så du kan avslutte og fortsette. Når alt er besvart, skrives `2025/regnskap.md`, kontrollert mot bokføringsmodellen, med `spesifikasjoner.md` og `saf-t.xml`.
2. **Legg ved bilag:** `ekorn bilag 2025` viser hva året trenger. `ekorn bilag 2025 <nr> <fil>` legger ved et dokument.
3. **Send til regnskapsføreren:** `ekorn regnskapsforer 2025` lager en pakke med alt regnskapsføreren trenger (se under). Svaret kommer tilbake som `regnskapsforer.yaml`.
4. **Protokoll:** `ekorn protokoll 2025` lager protokollen for generalforsamlingen.
5. **Tallgrunnlag og filer til myndighetene:** `ekorn config 2025` og `ekorn innsending 2025`. Ekorn sender ingenting her.
6. **Send inn:** `ekorn send 2025 <dokument>` (`docs/maskinporten.md`), eller årsregnskapet selv i Altinn (skattemeldingen og aksjonærregisteroppgaven kan bare sendes fra et regnskapsprogram). Ekorn sender bare når regnskapsføreren ikke har åpne merknader.
7. **Lås året** når innsendingen er bekreftet: `ekorn laas 2025`. Ekorn spør først: en lås kan ikke angres.
8. **Sikre året:** `ekorn sikre 2025 --til <mappe>`.

`ekorn sjekk 2025` kontrollerer regnskapet på nytt når du vil. Stemmer noe ikke, rettes grunnlaget (bankeksporten, et svar med `ekorn foer 2025 --angre <id>`, eller `selskap.yaml`), og veiviseren skriver regnskapet på nytt. `regnskap.md`, `config.yaml` og `bilag.yaml` redigeres ikke for hånd: kontrollen oppdager det.

## Til regnskapsføreren og tilbake

Få en regnskapsfører til å se over året, i hvert fall det første. Pakken er laget for det:

```bash
ekorn regnskapsforer 2025                      # mappa regnskapsforer-2025 her
ekorn regnskapsforer 2025 --zip ~/til-rf.zip   # eller én zip-fil
```

I vinduet er det knappen «Lag pakke til regnskapsføreren» på årskortet.

Pakken har `README.md` (hva den inneholder, hva Ekorn har og ikke har kontrollert, og hvordan regnskapsføreren svarer), gjennomgangen, regnskapet, spesifikasjonene, SAF-T, saldobalanse og hovedbok som CSV (semikolon og desimalkomma, åpnes rett i Excel), protokollen, filene til myndighetene, bilagene med sjekksum og én nummerering, en oversikt over hva som er sendt inn og når, og et utkast til uttalelse fra styret til signering.

Filer med fødselsnummer (`config.yaml`, underskjemaene til aksjonærregisteroppgaven) er bare med når du ber om det, med `--med-fodselsnummer`, og ligger da i en egen mappe, `med-fodselsnummer/`. `selskap.yaml` og nøkler er aldri med. Send pakken på en sikker måte: den har alle transaksjonene og bilagene.

Regnskapsføreren svarer i `regnskapsforer.yaml` i pakken. Legg svaret inn:

```bash
ekorn regnskapsforer 2025 --legg-inn regnskapsforer.yaml
ekorn regnskapsforer 2025 --merknader          # hva står åpent, og hva du kan gjøre
```

Gjelder en merknad et svar i veiviseren, viser Ekorn kommandoen som tar det tilbake (`ekorn foer 2025 --angre <id>`) og regnskapsførerens forslag. Så lenge en merknad ikke har status `ok`, lager Ekorn ikke filene til myndighetene og sender ingenting. Har regnskapsføreren merket året som gjennomgått, viser `ekorn` om noe i grunnlaget er endret etterpå, og hvilke filer. Formatet står i [Regnskapsføreren](regnskapsforer.md).

## Hva låsen er

`ekorn laas <år>` skriver `<år>/laast.json` med:

- SHA-256 av hver fil i årets mappe, også de som ikke ligger i git (bankeksport, bilag, `saf-t.xml`, `config.yaml`)
- utgående balanse
- hashen av forrige års lås, slik at årene henger sammen i en kjede

Fra da av regner `ekorn kontroller` ut alt på nytt og stopper på:

| Funn | Betyr |
|---|---|
| En fil er endret, slettet eller lagt til | Det låste året er rørt |
| Forrige års lås er endret | Kjeden er brutt |
| Neste års inngående balanse er ikke lik utgående | Det nye året bygger ikke på det som ble sendt inn |

`ekorn` viser det samme øverst når et låst år er endret, og Ekorn skriver aldri nye filer i et låst år.

## Rette en feil i et låst år

Ikke endre det låste året. Veiviseren kan ikke føre rettelsen ennå, så ta den med en regnskapsfører: det blir et rettebilag i det åpne året, med en forklaring som viser til det opprinnelige bilaget. Påvirker feilen skattemeldingen eller årsregnskapet som er sendt inn, må også det som er levert rettes. Å rette det bare i årets regnskap er ikke nok.

Har du endret en fil i et låst år ved et uhell, legg den tilbake fra den sikrede kopien (eller fra git).

## Sikre året utenfor maskinen

Bankeksport, bilag og SAF-T-fila er oppbevaringspliktige i fem år. `ekorn sikre` pakker hele det låste året til én kryptert fil og legger den i en mappe du velger:

```bash
ekorn ny-nokkel                                # én gang
ekorn sikre 2025 --til ~/Jottacloud/regnskap
ekorn les-kopi ~/Jottacloud/regnskap/2025.tar.gz.age   # prøv kopien
```

- **Mappa** kan være en skymappe som synkroniseres, en ekstern disk, eller en bøtte montert som mappe. Velg et sted i Norge eller EØS (bokføringsloven § 13, bokføringsforskriften § 7-5).
- **Fila** er kryptert med [age](https://age-encryption.org). Den som har fila uten nøkkelen, kan ikke lese noe.
- **Kopien leses tilbake** med en gang og sjekkes fil for fil mot låsen.
- **Flere lesere:** legg regnskapsførerens offentlige nøkkel på en egen linje i `mottakere.txt` før du sikrer, så kan begge åpne fila.

!!! danger "Nøkkelen"
    Nøkkelen ligger i `~/.config/ekorn/nokkel.txt`. Mister du den, kan ingen sikrede år leses igjen, og det er i seg selv et brudd på oppbevaringsplikten. Skriv den ut, og lagre den i en passordbehandler. Legg den aldri i git eller sammen med kopiene.

## Med git

Git er ikke nødvendig, men gir en historikk som ikke kan skrives om uten at det synes. `ekorn start` lager en `.gitignore` som holder fødselsnummer, nøkler, bilag, bankeksport og pakkene til regnskapsføreren utenfor. Låsen har sjekksummen av filene, men ikke innholdet. Kontroller på maskinen som har alt med `ekorn kontroller --streng`: da er en fil som mangler også en feil.

Bruker du git, commit etter hvert steg, og tagg året når det er låst (`git tag -a innsendt/2025`). På GitHub kan du verne taggene (**Settings → Rules → Rulesets**: mønster `innsendt/*`, «Restrict updates» og «Restrict deletions»).

!!! warning "Grensene"
    Dette gjør endringer synlige og beviselige. Det hindrer deg ikke i å slette både mappa og kopiene, og det er ikke et system Skatteetaten kjenner ved navn. Om det er nok til å oppfylle kravet om «elektronisk regnskapssystem» fra 2030, er et spørsmål for regnskapsføreren (se [lovendringer fra 2027](tla.md#lovendringer-fra-2027)).
