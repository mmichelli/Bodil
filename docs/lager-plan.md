# Plan: oppbevaringen av regnskapet

Status: steg 1, 2, 3 og 5 er bygget (desember 2026): lagringssteder som mapper og S3, årskontroll, fortegnelse, regnskapsfører og siden «Lagring» i vinduet, se `docs/lagring.md`. Steg 0 (endringene i loven fra 2027) og steg 4 (gjenopprettingskode og nøkkelbiter) gjenstår; i stedet for steg 4 finnes et gjenopprettingsark med nøkkelen, til å skrive ut. Skrevet desember 2026, revidert samme måned.

Ekorn kjører på eierens maskin. Regnskapet skal likevel oppbevares i fem år, sikret mot
tap, og en sikkerhetskopi skal ligge et annet sted enn originalen. Denne planen sier
hvordan, med det som allerede finnes.

## Konklusjonen: vi lager ikke en egen tjeneste

Første utgave av planen var en egen lagringstjeneste med BankID. Det meste av den finnes
allerede, og er bedre prøvd enn det vi ville laget:

| Behov | Finnes allerede |
|---|---|
| Lagring i Norge, billig | Jottacloud (filer lagres i Norge, gratis inntil 5 GB for bedrift) og Jottacore (S3-lagring i Norge, oppgitt til 89 kr per TB i måneden). Et holdingselskap bruker noen megabyte i året |
| Kryptering før opplasting | age, som `ekorn sikre` allerede bruker. Da spiller det ingen rolle at lagringen selv ikke er ende-til-ende-kryptert |
| Kopier hos venner, uten sentral server | Syncthing (en mappe som speiles mellom maskiner), eller en S3-tjener som venner kjører sammen (for eksempel Garage eller MinIO) |
| Innlogging | Den gjør lagringstjenesten. Ekorn trenger ikke BankID, og ingen må betale for den |
| Sikkerhetskopiprogram | restic, Kopia og Borg. De passer for store mengder. Ekorns år er små, og et åpent format (tar.gz kryptert med age) kan leses med vanlige verktøy i fem år uten Ekorn |

Det som ikke finnes, og som Ekorn skal gjøre, er det loven krever av akkurat regnskap: å
holde det i Norge i fem år, sjekke kopiene hvert år, skrive fortegnelsen, aldri slette for
tidlig, og la regnskapsføreren lese. Det er et tynt lag i Ekorn, ikke en server.

Priser og vilkår over er hentet fra leverandørenes sider i desember 2026 og må sjekkes på
nytt før de nevnes for brukere.

## Hva loven krever

Hentet med `ekorn lov` (Lovdata, desember 2026). Teksten er lov og forskrift, ikke en
tolkning: regnskapsfører bør se over hvordan vi leser den.

| Krav | Hjemmel | Hva Ekorn gjør |
|---|---|---|
| Årsregnskap, spesifikasjoner og dokumentasjon oppbevares i fem år etter regnskapsårets slutt | bokfl. § 13 annet ledd | Sletter aldri en kopi før fem år er gått, og varsler om en kopi som forsvinner før |
| «Betryggende sikret mot ødeleggelse, tap og endring» | bokfl. § 13 tredje ledd | Minst to kopier utenfor eierens maskin, på ulike steder. Hver kopi har sjekksum i en liste signert med eierens nøkkel |
| Kan legges fram i lesbar form og skrives ut i hele perioden | bokfl. § 13 | Åpent format, lesbart med `ekorn les-kopi`, og med age og tar uten Ekorn |
| Oppbevares i Norge, eller elektronisk i et annet EØS-land, Storbritannia eller Sveits | bokfl. § 13, bokff. § 7-5 | Bare lagring i Norge foreslås (se under) |
| Sikkerhetskopi, adskilt fra originalen, testet minst en gang i året | bokff. § 7-2 | Årskontroll: henter, låser opp og sjekker hver kopi, og skriver resultatet ned |
| Fortegnelse over hva som er sikkerhetskopiert, hvor ofte, og hvor original og kopi ligger, oppbevart i fem år | bokff. § 7-2 | Ekorn skriver fortegnelsen og legger den i hver kopi |
| Samme regler for sikkerhetskopien som for originalen | bokff. § 7-2 | Også kopiene skal ligge i Norge |

**Må sjekkes:** bokføringsloven endres fra 1. januar 2027 (lov 19. juni 2026 nr. 39), og
bokff. § 7-7 og § 7-8 fra samme dato (forskrift 29. september 2026 nr. 1933). Lovteksten
Ekorn har lastet ned, viser ikke endringene. De må leses før dette bygges.

## Avgjort

**Hvor: bare Norge.** Loven tillater EØS, Storbritannia og Sveits, men da skal eieren
skriftlig informere skattekontoret om hvor kopien ligger og hvordan kontrollmyndighetene
får tilgang (bokff. § 7-5), og skattekontoret kan kreve den tilbake til Norge. Lagring i
Norge gir ingen slik plikt. Ekorn spør hvor hvert lager ligger, skriver det i
fortegnelsen, og sier fra hvis eieren velger et sted utenfor Norge: da lager Ekorn brevet
til skattekontoret.

**Hvem betaler: hver eier sin egen lagring.** For et holdingselskap er det gratis eller
noen kroner i året. En venn som kjører en kopi for andre, betaler sin egen maskin. Ekorn
tar ikke betalt og formidler ikke betaling. BankID trengs ikke.

**Regnskapsføreren får lese.** Regnskapsføreren lager sin egen nøkkel med Ekorn, og
eieren legger den offentlige delen til som mottaker (`mottakere.txt`, slik `ekorn sikre`
allerede virker). Da kan regnskapsføreren lese kopiene for å se over og hjelpe, men ikke
endre dem uten at det oppdages: lista er signert med eierens nøkkel.

- Tilgang gjelder kopier laget etter at regnskapsføreren ble lagt til. Eldre år krypteres
  på nytt med regnskapsføreren som mottaker når eieren ber om det.
- Fjernes regnskapsføreren, krypteres nye kopier uten. En kopi regnskapsføreren allerede
  har hentet, kan ikke tas tilbake, og Ekorn sier det rett ut.

## Hvordan det virker

Et **lager** er et sted Ekorn kan legge en fil og hente den igjen. Ekorn kjenner tre slag:

1. **En mappe.** En USB-disk, en NAS, eller en mappe som Jottacloud eller Syncthing
   speiler. Ekorn skriver fila. Hvordan den kommer videre, er mappas sak.
2. **S3-lagring.** Jottacore eller en annen leverandør i Norge, eller en S3-tjener venner
   kjører. Nøkkelen til lagringen ligger i eierens konfigurasjonsmappe, aldri i
   regnskapsmappa.
3. **En venns Syncthing-mappe.** Som 1, men speilet til en venns maskin. Vennen ser bare
   krypterte filer.

For hvert sikret år:

- Året pakkes og krypteres med age som i dag, til eieren og eventuelt regnskapsføreren.
- Fila legges i hvert lager. Lista over år, sjekksummer og lagre signeres med eierens
  nøkkel og legges ved.
- **Årskontrollen** (en gang i året, og når eieren ber om det): Ekorn henter hver kopi,
  låser den opp, sjekker sjekksummen, og kopierer på nytt der en kopi mangler eller er
  endret. Resultatet står i fortegnelsen og vises i `ekorn` og i vinduet.

**Minst tre lagre.** Modellsjekken fant dette (se under): med to lagre kan ett forsvinne,
og svikter det andre før eieren har lagt til et nytt, er året tapt. Ekorn ber derfor om
tre lagre, og varsler så snart færre enn tre svarer.

## Nøkkelen er det vanskelige

Mister eieren nøkkelen, er kopiene verdiløse, og ingen kan hjelpe. Det er prisen for at
ingen lagring kan lese innholdet. Ekorn skal derfor gjøre det vanskelig å miste den:

1. **Gjenopprettingskode på papir.** Nøkkelen krypteres med en kode eieren skriver ut, og
   den krypterte nøkkelen ligger i hvert lager. Koden alene låser opp.
2. **Nøkkelbiter hos venner.** Nøkkelen deles i fem biter, der hvilke som helst tre låser
   opp (Shamir). Bitene gis til venner, eller én til regnskapsføreren. Ingen av dem kan
   lese noe alene.
3. **Ekorn spør hvert år** om eieren fortsatt har koden.

## Slik kan andre hjelpe

| Hvem | Hva de gjør |
|---|---|
| **Speiler en mappe for en venn** | Kjører Syncthing og deler en mappe. Ser bare krypterte filer |
| **Kjører lagring sammen** | Noen venner kjører en S3-tjener på hver sin maskin i Norge, og lar hverandre bruke den |
| **Holder en nøkkelbit** | Tar vare på én av fem biter for en venn |
| **Tester gjenoppretting** | Prøver å hente tilbake et år på en ny maskin, og melder det som var vanskelig |
| **Skriver kode** | Repoet er åpent, og formatet er dokumentert |

Ingen er nødvendig: forsvinner en venn eller en leverandør, merker Ekorn det i
årskontrollen og ber eieren legge til et nytt lager. Kopien finnes fortsatt i de andre.

## Modellsjekken

`tla/Lager.tla` beskriver lagre som forsvinner, sletter eller endrer en kopi i det stille,
nye lagre som kommer til, årskontrollen og fristen på fem år. `scripts/lager_tla.sh`
kjører den, og viser med fem motprøver at hver vakt trengs:

| Vakt | Uten den |
|---|---|
| Minst tre lagre | Et år kan gå tapt etter to svikt |
| Årskontrollen kopierer på nytt | Et år går tapt etter to svikt i ulike år |
| En endret kopi kastes og erstattes | En endret kopi blir liggende |
| Ingen sletting før fem år er gått | En kopi kan slettes for tidlig |
| «Sikret» tar hensyn til svikt siden sist kontroll | Ekorn kan si at et år er sikret når det ikke er det |

Antakelsen modellen gjør, og som Ekorn ikke kan garantere: mellom to kontroller svikter
høyst ett lager, og eieren legger til et nytt når Ekorn ber om det.

## Rekkefølgen

| Steg | Hva | Gir eieren |
|---|---|---|
| 0 | Endringene i loven fra 2027 lest. Formatet skrevet ned | Et grunnlag som er sjekket |
| 1 | Lagre som mapper, årskontroll og fortegnelse | Det loven krever, med USB, NAS, Jottacloud eller Syncthing |
| 2 | Regnskapsføreren som mottaker | Regnskapsføreren kan se over og hjelpe |
| 3 | S3-lagring | Jottacore eller venners S3-tjener |
| 4 | Gjenopprettingskode og nøkkelbiter | En mistet maskin er ikke et mistet regnskap |
| 5 | Vinduet viser lagrene, årskontrollen og fortegnelsen | Ingen terminal |

## Det som må avgjøres

1. Om regnskapsføreren også skal holde en nøkkelbit.
2. Om Ekorn skal foreslå en bestemt leverandør, eller bare forklare hva som passer.
