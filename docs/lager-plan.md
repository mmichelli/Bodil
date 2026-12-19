# Plan: Ekorn-lageret, kryptert oppbevaring som hvem som helst kan drive

Status: plan, ikke bygget. Skrevet desember 2026.

Ekorn kjører på eierens maskin. Regnskapet skal likevel oppbevares i fem år, sikret mot
tap, og en kopi skal ligge et annet sted enn originalen. Lageret er tjenesten som tar vare
på den kopien. Det skal virke for meg og venner først, og ingen skal være avhengig av at
én person driver det: kan jeg ikke lenger, skal hvem som helst kunne ta over.

## Hva loven krever

Hentet med `ekorn lov` (Lovdata, desember 2026). Teksten er lov og forskrift, ikke en
tolkning: regnskapsfører bør se over hvordan vi leser den.

| Krav | Hjemmel | Hva det betyr for lageret |
|---|---|---|
| Årsregnskap, spesifikasjoner og dokumentasjon oppbevares i fem år etter regnskapsårets slutt | bokfl. § 13 annet ledd | Et år slettes aldri før fem år er gått, heller ikke om eieren ber om det ved en feil |
| «Betryggende sikret mot ødeleggelse, tap og endring» | bokfl. § 13 tredje ledd | Minst to kopier på ulike steder, og ingen kan endre en kopi uten at det oppdages |
| Kan legges fram i lesbar form og skrives ut i hele perioden | bokfl. § 13 | Formatet er åpent og dokumentert, og kan leses uten tjenesten (`ekorn les-kopi`) |
| Oppbevares i Norge, eller elektronisk i et annet EØS-land, Storbritannia eller Sveits | bokfl. § 13, bokff. § 7-5 | Lagre i Norge er enklest. Ligger en kopi i et annet land, skal eieren skriftlig informere skattekontoret: Ekorn lager brevet |
| Sikkerhetskopi, oppbevart adskilt fra originalen, testet minst en gang i året | bokff. § 7-2 | Ekorn prøver å hente og lese kopien hvert år, og skriver ned at det ble gjort |
| Fortegnelse over hva som er sikkerhetskopiert, hvor ofte, og hvor original og kopi ligger, oppbevart i fem år | bokff. § 7-2 | Ekorn skriver fortegnelsen selv, og den ligger i kopien |
| De samme reglene gjelder for sikkerhetskopien | bokff. § 7-2 | Også lageret må ligge i Norge eller EØS |

**Må sjekkes:** bokføringsloven endres fra 1. januar 2027 (lov 19. juni 2026 nr. 39), og
bokff. § 7-7 og § 7-8 fra samme dato (forskrift 29. september 2026 nr. 1933). Lovteksten
Ekorn har lastet ned, er gjeldende tekst og viser ikke endringene. De må leses før lageret
bygges.

## Prinsippene

1. **Lageret ser aldri innholdet.** Alt krypteres på eierens maskin med age før det
   sendes, slik `ekorn sikre` allerede gjør. Den som driver et lager, ser bare krypterte
   biter, størrelser og tidspunkter.
2. **Lageret er dumt.** Det tar imot og leverer ut biter. All logikk ligger i Ekorn. Da er
   et lager lite, billig og lett å drive, og lett å bytte ut.
3. **Ingen er nødvendig.** Hver eier lagrer hos minst to lagre, drevet av forskjellige
   folk. Forsvinner ett, merker Ekorn det ved neste kontroll og kopierer til et nytt.
4. **Ingen kan endre noe i det stille.** Hvert år er en liste over biter med sjekksummer,
   signert med eierens nøkkel. Et lager som endrer, sletter eller bytter ut noe, blir
   avslørt av Ekorn.
5. **Åpen protokoll.** Protokollen er en side i dette repoet. Hvem som helst kan skrive et
   lager, men de fleste vil kjøre det vi lager.

## Hvordan det henger sammen

```
  eierens maskin                         lagre (drevet av ulike folk)
 ┌──────────────────────────┐           ┌───────────────────────┐
 │ Ekorn                    │  HTTPS    │ ekorn-lager (Norge)   │
 │  krypterer med age       │──────────▶│  biter + signerte     │
 │  signerer årslista       │           │  årslister            │
 │  kontrollerer hvert år   │           └───────────────────────┘
 │  skriver fortegnelsen    │           ┌───────────────────────┐
 │                          │──────────▶│ ekorn-lager (Norge)   │
 └──────────────────────────┘           └───────────────────────┘
```

- **Biter.** Et år pakkes og krypteres som i dag (`tar.gz` + age). Fila deles i biter, og
  hver bit får navn etter sjekksummen av det krypterte innholdet. Samme bit lagres én gang.
- **Årsliste.** For hvert år: hvilke biter, sjekksum for hele kopien, tidspunkt, og hvilke
  lagre den ligger hos. Den signeres med eierens nøkkel (ed25519) og lagres hos alle.
- **Logg.** Hver konto har en logg som bare kan legges til i, der hver linje viser til
  sjekksummen av linja før. Et lager kan ikke skjule at noe er fjernet.
- **Sletting.** Et lager sletter ikke et år før fem år etter regnskapsårets slutt, selv om
  kontoen ber om det. Kjører lageret på S3-lagring, brukes «object lock» som håndhever
  det samme hos lagringsleverandøren.

## Innlogging og BankID

En konto er en nøkkel. Hver forespørsel signeres med eierens nøkkel, så det trengs ingen
passord, og et lager som blir hacket, har ingen passord å miste.

BankID trengs til to ting, ikke til daglig bruk:

1. **Å vite hvem kontoen er.** Når en konto opprettes, kobles den til en person og et
   selskap. Det hindrer at hvem som helst fyller lageret, og gjør det mulig å hjelpe noen
   som har mistet alt.
2. **Å komme tilbake etter at maskinen er borte.** Da beviser BankID hvem du er, og du kan
   hente de krypterte kopiene. Men BankID kan ikke låse dem opp. Det kan bare nøkkelen.

Fødselsnummer lagres ikke på lageret: bare en sjekksum av det, så kontoen kan finnes igjen.

**Valg av BankID-løsning (må avgjøres):** BankID får en tjeneste gjennom en formidler
(f.eks. Signicat eller Idura/Criipto) eller med egen avtale. Det koster per innlogging og
krever et selskap som kunde. Pris og vilkår må hentes fra dem: de er ikke sjekket her.
For desentral drift betyr det at hvert lager må ha sin egen avtale, eller at ett lager
står for BankID og gir de andre en signert bekreftelse («denne nøkkelen tilhører en
verifisert eier»). Det siste er enklere, men gjør det ene lageret viktigere.

Første versjon for meg og venner trenger ikke BankID: en invitasjonskode fra den som
driver lageret er nok. BankID kommer når flere enn vennene skal bruke det.

## Nøkkelen er det vanskelige

Mister eieren nøkkelen, er kopiene verdiløse, og ingen kan hjelpe. Det er prisen for at
lageret aldri ser innholdet. Ekorn skal derfor gjøre det vanskelig å miste den:

1. **Gjenopprettingskode på papir.** En kode eieren skriver ut og legger i en skuff.
   Nøkkelen krypteres med den (age med passfrase), og den krypterte nøkkelen ligger på
   lagrene. Koden alene låser opp.
2. **Nøkkelbiter hos venner.** Nøkkelen deles i fem biter, der hvilke som helst tre låser
   opp (Shamir). Bitene gis til venner, eller til regnskapsføreren. Ingen av dem kan lese
   noe alene. Dette passer for en gruppe som allerede hjelper hverandre.
3. **Ekorn spør hvert år** om eieren fortsatt har koden, og prøver bitene i
   årskontrollen uten å sende dem noe sted.

## Desentralt: slik kan folk hjelpe og ta over

| Hvem | Hva de gjør |
|---|---|
| **Driver et lager** | Kjører `ekorn-lager` på en maskin eller VPS i Norge. Ett program, en mappe eller S3-bøtte, og et domenenavn. Bestemmer selv hvem som slipper inn og hvor mye plass hver får |
| **Holder en nøkkelbit** | Tar vare på én av fem biter for en venn. Trenger bare Ekorn, ingen server |
| **Speiler et annet lager** | Et lager kan ta kopi av et annets krypterte biter, så eierne der har en ekstra kopi uten å gjøre noe |
| **Tester gjenoppretting** | Prøver å hente tilbake et år på en ny maskin, og melder det som var vanskelig |
| **Skriver kode og oversettelser** | Repoet er åpent. Protokollen er dokumentert, så noen kan skrive et eget lager |

**Å ta over.** Siden alt er kryptert og signert av eieren, trenger ingen tillatelse fra
den gamle driveren for å ta over:

- Et nytt lager settes opp og legges i lista over lagre.
- Ekorn hos hver eier merker at det gamle lageret ikke svarer, og kopierer fra det andre
  lageret eller fra egen maskin til det nye. Eieren får beskjed om hva som skjedde.
- En driver som vil slutte, kan selv gi beskjed: lageret svarer da «flyttet» med en
  signert henvisning, og leser bare ut i en overgangstid.

**Lista over lagre.** En signert fil i repoet: navn, adresse, land, kontakt, hvem som
slipper inn, og når lageret sist svarte. Ekorn velger to i Norge (eller i EØS, med
brevet til skattekontoret). Hvem som får legge til et lager, avgjøres i repoet, med
pull request.

## Kostnad

Et passivt holdingselskap har lite regnskap: noen hundre kilobyte i året, noen megabyte
med bilag. Selv tusen selskaper i fem år får plass på en liten maskin. Kostnaden er
driften (maskin, domenenavn, tid), og BankID hvis det tas i bruk. Hvert lager setter egne
vilkår. Pris for lagring og BankID må hentes fra leverandørene før noe lovnes.

## Hvordan vi sjekker at det holder

Som for bokføringen og innsendingen lages en TLA+-modell før koden: eiere, lagre som
forsvinner, kommer tilbake eller lyver, lagre som tar over, nøkler som mistes, og
årskontrollen. Invariantene:

- Et år som er sikret, finnes lesbart på minst ett lager i fem år, så lenge minst ett
  lager lever og eieren har nøkkelen eller tre av fem biter.
- Et lager som endrer eller sletter noe, blir oppdaget ved neste årskontroll.
- Ingenting slettes før fem år etter regnskapsårets slutt.
- Et lager kan aldri lese innholdet.
- Ekorn sier aldri at et år er sikret hvis det ikke er det.

Hvert punkt får en motprøve, slik `scripts/innsending_tla.sh` har.

## Rekkefølgen

| Steg | Hva | Gir eieren |
|---|---|---|
| 0 | Protokollen skrevet ned, TLA+-modellen, og endringene i loven fra 2027 lest | Et grunnlag som er sjekket |
| 1 | Samme format i en vanlig mappe: USB, NAS, Syncthing eller en skymappe. Årskontroll og fortegnelse | Det loven krever, uten noen server, med en gang |
| 2 | `ekorn-lager`, ett program i Rust, ett lager drevet av meg, invitasjon for venner | Kopi utenfor huset uten å tenke på det |
| 3 | Andre lager drevet av en venn, kopiering mellom lagre, og en prøve på å ta over | Ingen er avhengig av meg |
| 4 | Gjenopprettingskode og nøkkelbiter | En mistet maskin er ikke et mistet regnskap |
| 5 | BankID gjennom en formidler, for nye kontoer og for å komme tilbake | Kan brukes av flere enn vennene |
| 6 | Lista over lagre, og en side om å drive et lager | Hvem som helst kan bidra |

## Avgjort

**Hvor: bare Norge.** Loven tillater EØS, Storbritannia og Sveits, men da skal hver eier
skriftlig informere skattekontoret om hvor kopien ligger og hvordan kontrollmyndighetene
får tilgang (bokff. § 7-5), og skattekontoret kan kreve den tilbake til Norge. Lagre i
Norge gir ingen slik plikt. Derfor:

- Et lager i lista skal ha både maskin og lagring i Norge. Driveren oppgir hvor, og
  Ekorn viser det.
- Ekorn velger bare lagre i Norge. Eieren kan selv legge til et lager utenfor Norge, og
  får da brevet til skattekontoret ferdig skrevet, og beskjed om at det må sendes.
- Fortegnelsen etter bokff. § 7-2 sier hvor originalen og hver kopi ligger, med land.

**Hvordan: slik loven krever det.**

- Fem år etter regnskapsårets slutt for hele årsmappa, også bilag og avtaler (de har
  bare krav om tre år og seks måneder, men å skille dem gir lite og kan gå galt).
- Minst to lagre, drevet av ulike folk, i tillegg til originalen på eierens maskin.
- Årskontroll: Ekorn henter, låser opp og sjekker kopien minst en gang i året, og
  skriver resultatet i fortegnelsen.
- Formatet er åpent og kan leses med `ekorn les-kopi` uten noe lager, og skrives ut.

**Hvem betaler: den som driver et lager, betaler sin egen drift.** Det er lite: en liten
maskin og et domenenavn. BankID koster per innlogging, og den betales av den som har
avtalen med formidleren. Derfor:

- Første versjon bruker invitasjonskode, ikke BankID. Det koster ingenting utover maskinen.
- Når BankID tas i bruk, brukes det bare når en konto opprettes og når noen skal komme
  tilbake etter å ha mistet maskinen, ikke ved hver sikring. Det holder kostnaden nede.
- Et lager kan be om et bidrag fra dem som bruker det. Ekorn tar ikke betalt og formidler
  ikke betaling.

**Regnskapsføreren får lese.** Regnskapsføreren lager sin egen nøkkel med Ekorn, og
eieren legger den offentlige delen til som mottaker (`mottakere.txt`, slik `ekorn sikre`
allerede virker). Da kan regnskapsføreren hente og lese kopiene for å se over og hjelpe,
men ikke endre dem: årslistene er signert med eierens nøkkel. Tilgangen er eierens valg
og vises i fortegnelsen.

- Tilgang gjelder kopier laget etter at regnskapsføreren ble lagt til. Eldre år krypteres
  på nytt med regnskapsføreren som mottaker når eieren ber om det.
- Fjernes regnskapsføreren, krypteres nye kopier uten. En kopi regnskapsføreren allerede
  har hentet, kan ikke tas tilbake. Ekorn sier det rett ut når tilgangen fjernes.
- Regnskapsføreren kan også holde en av de fem nøkkelbitene.

## Det som må avgjøres

1. BankID: hvilken formidler, og hvem som har avtalen.
2. Hvor mye plass hver eier får på et lager.
3. Hvem som bestemmer over lista over lagre.
4. Hva lageret heter.
