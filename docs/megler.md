# Børsnoterte aksjer og aksjefond på konto hos megler

Har selskapet en konto hos en megler med børsnoterte aksjer i selskaper i Norge og andre EØS-land, eller andeler i norske aksjefond, fører Ekorn den fra en fil med årets bevegelser der, ved siden av bankfila. Regnskapsreglene står i [modellen](modellen.md#børsnoterte-aksjer).

## Fila

Ekorn leser ikke meglerens egen eksport. Du lager en CSV med seks kolonner fra oversikten over transaksjoner hos megleren, én linje per bevegelse:

```
dato;type;verdipapir;isin;antall;belop
2026-02-02;innskudd;;;;50000
2026-02-03;kjop;Equinor;NO0010096985;100;30029
2026-05-20;utbytte;Equinor;NO0010096985;;400
2026-06-30;gebyr;;;;99
2026-09-01;salg;Equinor;NO0010096985;40;13000
2026-11-01;uttak;;;;5000
```

| Type | Hva det er | Beløpet |
|---|---|---|
| `innskudd` | Penger fra selskapets bankkonto til kontoen hos megleren | Det som kom inn |
| `uttak` | Penger fra megleren tilbake til bankkontoen | Det som gikk ut |
| `kjop` | Kjøp av aksjer eller andeler. Trenger `isin` og `antall` | Det du betalte, med kurtasjen |
| `salg` | Salg av aksjer eller andeler. Trenger `isin` og `antall` | Det du fikk, etter kurtasjen |
| `utbytte` | Utbytte, eller utdeling fra et fond, satt inn på kontoen. Trenger `isin` | Det som kom inn. Er det trukket kildeskatt i utlandet: hele utbyttet, før kildeskatten |
| `kildeskatt` | Kildeskatt et annet land har trukket av utbyttet. Trenger `isin` | Det som ble trukket |
| `rente` | Renter megleren har godskrevet kontoen | Det som kom inn |
| `gebyr` | Gebyr megleren har trukket fra kontoen, utenom kurtasje | Det som gikk ut |

Beløpet skrives uten fortegn: typen sier om pengene gikk inn eller ut. Skilletegnet er semikolon eller komma, datoen `ÅÅÅÅ-MM-DD` eller `DD.MM.ÅÅÅÅ`, og rekkefølgen kan være eldste eller nyeste først. Antallet er hele aksjer, eller andeler i et fond med inntil fire desimaler (`12,3456`). Fila har bare linjer fra det året du fører, og en konto uten bevegelser i året har bare overskriften.

```bash
ekorn foer 2026 --bank ~/Nedlastinger/kontoutskrift.csv --megler ~/Nedlastinger/megler.csv
```

I vinduet ber veiviseren om fila når den trengs: når selskapet hadde noe hos megleren ved inngangen til året, når du svarer at penger på en banklinje er flyttet til en megler, og når du svarer at selskapet har en konto hos en megler på spørsmålet om andre kontoer. Da viser den «Velg fila fra megleren …», og går videre når fila er lagt inn. Fra terminalen stopper året på det samme svaret til fila er lagt ved, og spørsmålet om andre kontoer stilles på nytt etterpå, siden det da gjelder begge kontoene.

Ekorn kopierer fila inn i `2026/megler.csv` og lar originalen stå. Kan den ikke leses, legges den ikke inn, og meldingen sier hvilken linje som er feil. Som bankfila ligger den ikke i git, men den blir med i låsen og i den krypterte kopien.

## Aksjer i selskaper i andre EØS-land

Fritaksmetoden gjelder også aksjer i selskaper som hører hjemme i et annet EØS-land (skatteloven § 2-38 annet ledd a), så Ekorn fører dem som de norske: gevinst er skattefri, tap gir ikke fradrag, og tre prosent av utbyttet er skattepliktig.

- **Landene:** Sverige, Danmark, Finland, Island, Tyskland, Frankrike, Nederland, Belgia, Østerrike, Italia, Spania, Portugal, Hellas, Luxembourg, Polen, Tsjekkia, Slovakia, Slovenia og Kroatia. Lista er Ekorns egen: EØS-land der den alminnelige selskapsskatten ligger godt over to tredjedeler av den norske, så landet ikke er et lavskatteland (skatteloven § 10-63). For et lavskatteland i EØS gjelder fritaksmetoden bare når selskapet er reelt etablert der (§ 2-38 tredje ledd a), og det vurderer Ekorn ikke. Utenfor EØS gjelder den ikke for slike aksjer (§ 2-38 tredje ledd b til d).
- **Du bekrefter landet.** Landkoden i ISIN-nummeret sier hvor verdipapiret er utstedt. Veiviseren spør om selskapet hører hjemme der. Et depotbevis (for eksempel et svensk SDR) på en aksje i et selskap utenfor EØS er ikke en aksje i et svensk selskap, og stopper året.
- **Kildeskatt.** Har landet trukket skatt av utbyttet, skriver du utbyttet med hele beløpet og kildeskatten på en egen linje:

  ```
  2026-04-10;utbytte;Volvo B;SE0000115446;;1000
  2026-04-10;kildeskatt;Volvo B;SE0000115446;;150
  ```

  Kildeskatten føres som skattekostnad. Den gir ikke fradrag i norsk skatt: «Det gis ikke fradrag for skatt betalt i fremmed stat av inntekt som er skattepliktig etter § 2-38 sjette ledd» (skatteloven § 16-20 første ledd). Ekorn trekker den heller ikke fra i inntekten. I skattemeldingen legges skattekostnaden til, slik at den ikke reduserer skattepliktig inntekt.
- **Beløpene er i kroner,** slik megleren har ført dem på kontoen. En konto i annen valuta hos megleren er utenfor.
- **For mye trukket kildeskatt** kan søkes tilbake fra landet når skatteavtalen med Norge gir lavere sats. En slik tilbakebetaling fører Ekorn ikke: avklar den med regnskapsfører.

## Andeler i aksjefond

Ekorn fører andeler i norske aksjefond sammen med aksjene, når aksjeandelen i fondet har vært over 80 prosent ved inngangen til hvert år selskapet har eid andelene. Da gjelder fritaksmetoden hele gevinsten, og en utdeling skattlegges som utbytte (skatteloven § 10-20). Aksjeandelen står i årsoppgaven fra fondet. Veiviseren spør hva hvert verdipapir er, og du bekrefter aksjeandelen der.

- **Kjøpt rett fra bankkontoen?** Skriv et `innskudd` og et `kjop` med samme dato og beløp. Da står ingenting igjen hos forvalteren, og du svarer 0 på spørsmålet om innskuddet 31.12.
- **I balansen** står andelene sammen med aksjene på «Markedsbaserte aksjer», til det laveste av kostpris og verdien 31.12, hvert fond for seg. Regnskapsloven § 6-2 har også linja «Andre markedsbaserte finansielle instrumenter». Vil regnskapsføreren ha andelene der, er det en omplassering mellom to linjer under investeringer, uten virkning for resultat eller skatt. I skattemeldingen deler aksjer og andeler posten 1810.
- **I formuen** bak aksjene i selskapet teller andelene med andelsverdien 31.12 (skatteloven § 4-12).
- **Utenfor:** kombinasjonsfond og rentefond (aksjeandel på 80 prosent eller lavere), børshandlede fond og utenlandske fond. Da stopper året.

## Det Ekorn gjør med den

- **Overføringer** står både i banken og hos megleren. Ekorn finner linja i bankfila med samme beløp innen fem dager, og fører overføringen én gang. Finner den ikke paret, stopper året: pengene kan ha gått til eller fra en annen konto.
- **Kjøp og salg** holdes orden på per verdipapir. Ved et salg går de eldste aksjene ut først (skatteloven § 10-36), og gevinsten eller tapet er det du fikk minus kostprisen deres.
- **Utbytte, renter og gebyr** føres som i modellen. Utbytte får 3 %-sjablonen.
- **Kontoen hos megleren kan ikke stå i minus.** Et kjøp for mer enn det som står der, stopper året: kreditt hos megleren er utenfor det Ekorn fører.

Til slutt i året spør veiviseren om tre ting:

1. Om alle verdipapirene er aksjer i norske aksjeselskaper eller allmennaksjeselskaper. Fond, egenkapitalbevis, obligasjoner og andre papirer fører Ekorn ikke, og året stopper.
2. Hva som sto på kontoen hos megleren 31.12. Stemmer det ikke med det fila gir, stopper året til feilen er funnet.
3. Markedsverdien 31.12 av hvert verdipapir, fra oppgaven fra megleren. Er den lavere enn det aksjene står til, skrives de ned. Er den høyere, føres en tidligere nedskrivning tilbake, høyst opp til kostprisen.

To bilag kreves: oversikten fra megleren over alle transaksjonene i året, og oppgaven over innskudd og beholdning 31.12.

## Innsendingen

`ekorn config <år>` og `ekorn innsending <år>` virker som for andre år. Dette er det som er særskilt for et år med konto hos megler:

| | Årsregnskapet | Næringsspesifikasjonen |
|---|---|---|
| Aksjene, til det de står til i balansen | Markedsbaserte aksjer, under investeringer blant omløpsmidlene | 1810 |
| Innskuddet hos megleren | Egen linje under bankinnskudd, kontanter og lignende | 1920, sammen med banken |
| Nedskrivning | Nedskrivning av finansielle eiendeler | 8115 |
| Reversering av nedskrivning, også den som løses opp når nedskrevne aksjer selges | Annen finansinntekt, på egen linje | 8079 |
| Gevinst og tap ved salg | Som for andre aksjer | 8074 og 8174 |
| Utbytte | Utbytte fra andre aksjer | 8090 |
| Kildeskatt trukket i utlandet på utbytte | Skattekostnad på ordinært resultat, sammen med årets skatt | 8300, og lagt til i inntekten som skattekostnad |

- **Skatten.** Nedskrivningen gir ikke fradrag, og reverseringen er ikke inntekt. De står som permanente forskjeller i næringsspesifikasjonen, sammen med gevinst, tap og utbytte (fritaksmetoden, skatteloven § 2-38). Av utbyttet er 3 % skattepliktig.
- **Formuen bak aksjene i selskapet.** De børsnoterte aksjene teller med markedsverdien 31.12, ikke med det de står til i balansen (skatteloven § 4-12). Ekorn henter tallet fra regnskapet. Formuesverdien `ekorn config` spør om, gjelder bare aksjer som ikke er børsnoterte.
- **Notene.** Noten om de børsnoterte aksjene står i `regnskap.md`. Den sendes ikke med: Ekorn sender det skjemaet har felt for, som for de andre notene.
- **Salg av aksjer som er skrevet ned.** Gevinsten eller tapet regnes mot kostprisen, og nedskrivningen på de solgte aksjene føres tilbake på linja for reversering. Summen er den samme som om tapet var regnet mot den nedskrevne verdien, og skatten er uendret.
- **Uten fritaksmetoden** lager Ekorn ikke skattemeldingen for et år med konto hos megler.

Linjene i årsregnskapet er kontrollert mot skjemaet Brønnøysund oppgir, og skattemeldingen mot Skatteetatens skjema og kodelister. Regnestykkene Brønnøysund kontrollerer når årsregnskapet kommer inn, står ikke i skjemaet.

## Året etter

`regnskap.md` har beholdningen 31.12 under «Børsnoterte aksjer», med hvert kjøp som fortsatt står der. Neste år starter derfra, og trenger en ny `megler.csv` for det året.

## Første året i Ekorn

Eide selskapet børsnoterte aksjer ved årets start, står de i `selskap.yaml`, ett innslag per kjøp som fortsatt står der:

```yaml
aapningsbalanse:
  innskudd_hos_megler: 2000        # penger på kontoen hos megleren 01.01
boersnoterte_aksjer:
  - isin: "NO0010096985"
    navn: "Equinor"
    kjopt: "2024-05-01"
    antall: 100
    kostpris: 30029                # det du betalte, med kurtasjen
    nedskrevet: 0                  # det posten var skrevet ned med i balansen 31.12 året før
```

Kostprisen minus nedskrivningen er det aksjene sto til i balansen. Kjøpsdatoen avgjør hvilke aksjer som selges først.

Skjemaet for selskapet i vinduet har ikke felt for dette. Legg linjene inn i `selskap.yaml` selv: skjemaet lar dem stå når det lagres på nytt, og regner dem med når det summerer åpningsbalansen.

## Det som stopper året

- Verdipapirer fra land utenfor lista over (USA, Storbritannia, Sveits, Irland og andre), depotbevis, andre fond enn norske aksjefond, og annet enn aksjer og andeler.
- Kildeskatt som er større enn årets utbytte fra verdipapiret, og kildeskatt på et norsk verdipapir.
- Splitt, fusjon, emisjon, tegningsretter og annet som endrer antall aksjer uten et kjøp eller salg.
- Tilbakebetaling av innbetalt kapital fra et selskap du eier aksjer i. Den er ikke utbytte: den reduserer kostprisen, og Ekorn fører den ikke. Skriv den ikke som `utbytte` i fila.
- Deler av en aksje. Deler av en andel i et aksjefond går bra.
- En overføring som bare står ett sted, eller som krysser årsskiftet.
- Kreditt hos megleren.

Da må en regnskapsfører føre året. `ekorn gjennomgang <år>` lager det de trenger.
