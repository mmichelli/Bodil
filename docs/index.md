# Bodil

**Regnskap for et passivt holdingselskap, på din egen maskin.**

Et holdingselskap som bare eier aksjer og har en bankkonto, må likevel føre regnskap og levere årsregnskap, skattemelding og aksjonærregisteroppgave hvert år. Bodil er en lokal app som tar deg fra bankens CSV-fil til ferdige filer, ett spørsmål om gangen.

[Kom i gang →](kom-i-gang.md){ .md-button .md-button--primary }
[Slik går et år →](bruk.md){ .md-button }

![Veiviseren spør om en utbetaling til eier](veiviser.png)

## Tre ting Bodil lover

<div class="grid cards" markdown>

-   **Den spør bare om det bare du vet**

    Bankgebyrer, renter og utbytte fra selskapene du eier fører Bodil selv. Du svarer på resten: hva en overføring til deg var, saldoen 31.12, ubetalte regninger og utbytte. Hvert valg forklarer hva det gjør med regnskapet.

-   **Den gjetter ikke**

    Passer noe ikke i den [låste modellen](modellen.md), stopper Bodil og sier hvorfor. Et svar som ikke kan stemme, lagres ikke. Stemmer ikke saldoen med banken, føres ikke året før feilen er funnet.

-   **Den holder alt hos deg**

    Alt ligger i en mappe på maskinen din. Appen kobler seg ikke til noe. Fødselsnummer skrives aldri i regnskapet, protokollen eller loggen.

</div>

## Fra bankfil til låst år

1. **Bank.** Last ned årets transaksjoner som CSV fra nettbanken.
2. **Veiviser.** Svar på spørsmålene. Bodil fører, regner skatt og kontrollerer hvert tall.
3. **Bilag.** Bodil sier hvilke dokumenter året trenger, og hvorfor.
4. **Gjennomgang.** Én fil til regnskapsføreren med alt de trenger for å se over.
5. **Protokoll og filer.** Protokollen for generalforsamlingen, årsregnskapet, skattemeldingen og aksjonærregisteroppgaven.
6. **Lås og sikre.** Året låses med sjekksummer, og du får en kryptert kopi.

![Bilagene året trenger](bilag.png)

## Hvem passer det for?

**Passive holdingselskaper**: selskaper som eier aksjer i andre selskaper og ellers bare har bankkostnader og bankrenter, og eventuelt mottar og deler ut utbytte. Har selskapet ansatte, salg, mva, lån i banken eller lån til eier, er det utenfor det Bodil gjør, og appen sier fra.

!!! warning "Bodil er ikke en regnskapsfører"
    Bodil er et hjelpeverktøy. Det appen lager må kontrolleres før innsending, og en regnskapsfører bør se over det første året. Les [Ansvar](ansvar.md).

## Hvor langt er det kommet?

Veiviseren, bilagene, protokollen, innsendingsfilene, låsing og kryptert kopi er ferdige, i terminalen og i Linux-appen. Appen sender ikke inn selv ennå: filene lages, og sendes foreløpig med [Wenche](bodil-og-wenche.md). Mac- og Windows-app og ferdige nedlastinger finnes ikke ennå. Se [Appen](app.md) for detaljene.

## Trenger jeg en AI?

Nei. Vil du ha noen å spørre underveis, kan en AI-assistent som Claude Code lede deg gjennom året eller se over et ferdig år. Den bruker de samme kommandoene som deg, og svarer aldri på dine vegne. Se [Bruk](bruk.md#med-en-ai-assistent).

Bodil er gratis og åpen kildekode, og bygger på [olefredrik/Bodil](https://github.com/olefredrik/Bodil) og [Wenche](https://github.com/olefredrik/Wenche).
