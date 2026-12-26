# Regnskapsføreren

Ekorn er et hjelpeverktøy, ikke en regnskapsfører. Denne siden er for eieren som vil la en regnskapsfører se over året, og for regnskapsføreren som får pakken.

## Pakken

```bash
ekorn regnskapsforer <år>                       # mappa regnskapsforer-<år> i regnskapsmappa
ekorn regnskapsforer <år> --til <mappe>         # en annen mappe
ekorn regnskapsforer <år> --zip <fil>           # én zip-fil
ekorn regnskapsforer <år> --med-fodselsnummer   # også filene med fødselsnummer, i en egen mappe
```

På engelsk heter kommandoen også `ekorn accountant`. I vinduet er det knappen «Lag pakke til regnskapsføreren» på årskortet (uten filene med fødselsnummer).

| Fil | Hva |
|---|---|
| `README.md` | Hva pakken inneholder, hva Ekorn har og ikke har kontrollert, versjonen, og hvordan regnskapsføreren svarer |
| `gjennomgang.md` | Hva som bygger på eierens svar, hva reglene avgjorde, og funn (det samme som `ekorn gjennomgang`) |
| `regnskap.md`, `spesifikasjoner.md`, `saf-t.xml` | Regnskapet, spesifikasjonene og hovedboken i SAF-T |
| `saldobalanse.csv` | Konto, navn, inngående, bevegelse, utgående. Debet positivt, kredit negativt |
| `hovedbok.csv` | Én rad per postering: bilag, dato, konto, kontonavn, tekst, debet, kredit, referanse, og nummeret i `ekorn bilag` |
| `bilagsoversikt.md`, `bilag/` | Bilagene med nummeret i `ekorn bilag` (også først i filnavnet), sjekksum, og bilagsnummeret posteringen har i hovedboken og SAF-T. Det er to nummer, og `hovedbok.csv` viser fra hovedboksbilaget tilbake til dokumentet |
| `protokoll.md` | Protokollen fra generalforsamlingen |
| `innsendingsstatus.md` | Hva som er sendt inn fra Ekorn, når, med kvitteringen, og fristene. En frist som har gått ut, står rett ut |
| `uttalelse-fra-styret.md` | Utkast til uttalelse fra styret (representasjonsbrev), til gjennomlesing og signering |
| `innsending/` | Filene til myndighetene, uten aksjonærregisterets underskjema |
| `svar.yaml`, `bankeksport.csv`, `bilag.yaml` | Grunnlaget slik Ekorn har det |
| `megler.csv`, `megler-regneark.csv` | Bevegelsene på kontoen hos megleren, når selskapet har en, og den samme fila trygg å åpne i et regneark |
| `bankeksport-regneark.csv` | Den samme bankfila, trygg å åpne i et regneark: en celle som begynner med `=`, `+`, `-` eller `@` har fått `'` foran, så en tekst fra banken ikke blir en formel. Bilaget er `bankeksport.csv` |
| `regnskapsforer.yaml` | Her svarer regnskapsføreren. En tom mal, med lista over svarene og bilagene det kan vises til |
| `grunnlag.sha256` | Sjekksummen av hver fil i grunnlaget. Sjekksummen av denne fila er pakkens **versjon** |
| `sjekksummer.sha256` | Sjekksummen av hver fil i pakken (`sha256sum -c sjekksummer.sha256`) |
| `med-fodselsnummer/` | Bare med `--med-fodselsnummer`: `config.yaml` og underskjemaene til aksjonærregisteroppgaven, med en README |

CSV-filene er UTF-8 med BOM, semikolon og desimalkomma, så Excel med norske innstillinger åpner dem riktig.

`selskap.yaml` og nøkler er aldri med. Filer med fødselsnummer er bare med når eieren ber om det, og README-en sier hva som er utelatt. Ekorn leser også teksten i PDF-er og Office-dokumenter. Et bilde eller en skannet side kan den ikke lese: da nevnes bilaget med navn, så eieren kan se etter selv. Pakken legges aldri i en årsmappe, og en mappe eller fil som finnes fra før skrives bare over når den selv er en pakke fra Ekorn. `ekorn start` holder `regnskapsforer-*` utenfor git.

Ekorn lagrer grunnlaget for hver pakke i `<år>/regnskapsforer-pakker/<versjon>.sha256`, så det senere kan si hvilke filer som er endret siden regnskapsføreren så på dem.

## Svaret: `regnskapsforer.yaml`

Regnskapsføreren skriver i `regnskapsforer.yaml` fra pakken og sender den tilbake. Eieren legger den inn:

```bash
ekorn regnskapsforer <år> --legg-inn regnskapsforer.yaml
```

Fila kontrolleres før den legges i `<år>/regnskapsforer.yaml`. Kan den ikke leses, sier Ekorn hva som er galt og hvilken merknad det gjelder, og ingenting endres.

```yaml
merknader:
  - gjelder: "14.03.2025 Innskudd fra eier (20 000 kr)"
    status: endre
    kommentar: "Etter avtalen er dette en tilleggsinnbetaling av kapital, ikke et lån."
    forslag: "Tilleggsinnbetaling (kapital)"
  - bilag: 3
    status: mangler_dokument
    kommentar: "Fakturaen mangler. Kontoutskriften er ikke nok."
  - fil: protokoll.md
    status: spørsmål
    kommentar: "Var alle aksjonærene til stede, og ble innkallingen frafalt?"
  - gjelder: generelt
    status: mangler_dokument
    kommentar: "Send bankens årsoppgave for 2025 og fjorårets skattemelding."
  - gjelder: generelt
    status: ok
    kommentar: "Skatteberegningen er kontrollert."

gjennomgatt:
  dato: "2027-01-15"
  navn: "Kari Regnskap, autorisert regnskapsfører"
  versjon: "<versjonen fra README.md i pakken>"
```

Hver merknad har:

| Felt | |
|---|---|
| `gjelder`, `bilag` eller `fil` | Hva merknaden gjelder. Ett av dem |
| `status` | `ok`, `endre`, `mangler_dokument` eller `spørsmål` (også `sporsmal`) |
| `kommentar` | Det eieren skal vite eller gjøre |
| `forslag` | Valgfritt: regnskapsførerens forslag til svar |

**Hva en merknad gjelder** leses på innholdet, ikke på plassen i lista, så merknaden treffer det samme også når bankeksporten får en linje til:

- `gjelder: "<svaret>"`: et svar i veiviseren. Bruk teksten fra lista i malen (dato, tekst i banken og beløp, som «14.03.2025 Innskudd fra eier (20 000 kr)»), eller `gjelder` slik den står i `svar.yaml`. Svar som ikke gjelder en banklinje, har navnet sitt (for eksempel `fremfoert`). Dato og tekst fra banken, skrevet på en annen måte, går også, så lenge det bare passer på ett svar.
- `gjelder: "<banklinja>"`: en banklinje reglene førte uten å spørre, med teksten fra lista i malen.
- `bilag: <nr>`: et bilag, med nummeret fra `bilagsoversikt.md` og `ekorn bilag`.
- `fil: <navn>`: en fil i pakken.
- `gjelder: generelt`: året som helhet.

Finner Ekorn ikke det en merknad gjelder, vises den med teksten slik den står, og den er åpen likevel.

## Det eieren ser

`ekorn` og `ekorn status <år>` viser de åpne merknadene for hvert år, og om året er gjennomgått. `ekorn regnskapsforer <år> --merknader` viser hver merknad med det eieren kan gjøre:

```
  1. Endre: svaret på «Penger inn fra eier». Etter avtalen er dette en tilleggsinnbetaling av kapital, ikke et lån.
     Svaret ditt nå: Lån fra aksjonær
     Regnskapsførerens forslag: Tilleggsinnbetaling (kapital)
     Er du enig, ta tilbake svaret og svar på nytt (ekorn foer 2025 --angre linje-4).
```

En assistent kan lese de samme merknadene med verktøyet `regnskapsforer_merknader` i `ekorn-mcp`, og gå gjennom dem med eieren. Den svarer aldri på eierens vegne, og kan ikke sette en merknad til `ok`.

**Så lenge en merknad ikke er `ok`, lager `ekorn innsending` ingen filer, og `ekorn send` sender ingenting.** Det samme gjelder når fila ikke kan leses: da vet ikke Ekorn hva som står åpent. Det er regnskapsføreren som setter en merknad til `ok`, i en ny utgave av fila. For et låst år stopper merknadene ingenting.

## Gjennomgått

Når regnskapsføreren har gått gjennom året, skriver de `gjennomgatt` med dato, navn og versjonen fra pakkens README. Ekorn regner ut versjonen på nytt fra årsmappa: sjekksummen av `grunnlag.sha256`, som har sjekksummen av regnskapet, spesifikasjonene, SAF-T, protokollen, svarene, bankeksporten, bilagslista, bilagene og filene til myndighetene (ikke filene med fødselsnummer, kvitteringer eller låsen). Er noe endret etterpå, sier `ekorn` det, og hvilke filer, så eieren kan sende en ny pakke.

## Autorisert regnskapsfører i årsregnskapet

Har en autorisert regnskapsfører laget eller hjulpet med årsregnskapet, skal det stå i årsregnskapet til Regnskapsregisteret. Skriv det i `selskap.yaml`:

```yaml
regnskapsforer:
  navn: "Regnskap AS"
  bistand: utarbeidet   # eller: bistand
```

| `bistand` | «Årsregnskapet er utarbeidet av autorisert regnskapsfører» (orid 34670) | «Tjenestebistand fra ekstern autorisert regnskapsfører» (orid 34671) |
|---|---|---|
| (ikke satt) | nei | nei |
| `bistand` | nei | ja |
| `utarbeidet` | ja | ja |

Kontroller med regnskapsføreren hva som er riktig for dere. Filene til myndighetene blir utdaterte når dette endres: lag dem på nytt med `ekorn innsending <år>`. `navn` brukes i uttalelsen fra styret.

## Når regnskapsføreren sender inn, og du bare sammenligner

Fører regnskapsføreren selskapet, kan du føre det samme året i Ekorn for å se at dere kommer til det
samme. Skriv året i `selskap.yaml`:

```yaml
bare_sammenligning: [2026]
```

Da lager Ekorn filene som før, men sender dem ikke, verken fra terminalen eller appene. Skal du ta
over innsendingen, avtal det med regnskapsføreren først, og ta året ut av lista.
