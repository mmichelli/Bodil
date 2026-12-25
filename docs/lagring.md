# Lagring: kopiene av regnskapet

Regnskapet skal oppbevares i fem år etter regnskapsårets slutt, sikret mot tap, og med en sikkerhetskopi som ligger et annet sted enn originalen og testes minst en gang i året (bokføringsloven § 13, bokføringsforskriften § 7-2: slå opp teksten med `ekorn lov bokfl 13` og `ekorn lov bokff 7-2`). Ekorn gjør det for deg med **lagringssteder**: steder Ekorn kan legge en kryptert kopi av hvert låst år, og hente den igjen.

Ingen kan lese kopiene uten nøkkelen din. Lagringsstedene ser bare krypterte filer.

## Kom i gang: tre steg

Åpne «Lagring» i vinduet (knappen med disken øverst til høyre), eller kjør `ekorn lager`. Ekorn viser hvilket steg du står på.

1. **Velg hvor kopiene skal ligge.** Fire måter:
   - **Forrådet**, Ekorns eget lagringssted, når utgaven din av Ekorn har det: «Forrådet» i vinduet, eller `ekorn lager bli-med --standard`. Ekorn spør stedet hvem det er og viser deg det, og ber så om en plass. Ingen konto, og ingenting om selskapet sendes. Har du fått adressen til et annet åpent lagringssted, limer du den inn der invitasjonen limes inn, eller kjører `ekorn lager bli-med --adresse https://…`.
   - **En invitasjon** fra noen som driver et lagringssted for venner: `ekorn lager bli-med` (Ekorn spør etter koden uten å vise den), eller lim den inn i vinduet.
   - **En mappe:** en USB-disk, en NAS, eller en mappe Jottacloud eller Syncthing speiler. `ekorn lager legg-til mappe <sti> --land NO`
   - **S3-lagring** hos en leverandør i Norge: `ekorn lager legg-til s3 <adresse> <bøtte> --region <region> --nokkel-id <id> --land NO`. Den hemmelige nøkkelen spørres om uten at den vises (eller settes i `EKORN_S3_HEMMELIG`).
2. **Prøv det.** Ekorn skriver en prøvefil, leser den tilbake, låser den opp og sletter den, med en gang du legger til et lagringssted. Prøven trenger krypteringsnøkkelen fra `ekorn ny-nokkel` (vinduet lager den selv). Den er ikke det samme som passordet eller nøkkelen til lagringsstedet. Finnes den ikke ennå, legges stedet til, og Ekorn sier at nøkkelen er neste steg. Senere: `ekorn lager test [<navn>]`, eller «Prøv».
3. **Den første kopien.** Et år kopieres når det er sendt inn og låst, for da endres det ikke lenger. Til da kan du ha en arbeidskopi (under). Lås aldri et år bare for å få en kopi: låsen er for et år som er sendt inn, og skrives ikke på nytt. Når året er låst: `ekorn lager sikre <år>`, eller «Lag kopien». Hver kopi leses tilbake og sjekkes.

Legg til **minst tre** lagringssteder. Med to kan ett forsvinne og det andre svikte før du merker det, og da er året tapt. Ekorn sier fra så lenge du har færre. **Forrådet**, Ekorns eget lagringssted, tar sin egen sikkerhetskopi og teller som to. Det tredje skal ikke hvile på Ekorn: en USB-disk hjemme, en NAS, eller en mappe en skytjeneste speiler. Blir Forrådet hacket, lagt ned eller drevet feil, har du da fortsatt en kopi ingen der kan røre. Et år er sikret når det finnes en hel kopi på to steder som ikke hviler på hverandre (`docs/lager-drift.md`).

## Det du holder på med

Et år som ikke er låst, finnes bare på maskinen din til du ber om noe annet. `ekorn lager arbeidskopi`, eller «Kopier nå, og hold kopien oppdatert» i vinduet, legger en kryptert kopi av `selskap.yaml`, loggen og årene som ikke er låst, i lagringsstedene. Fra da av holder Ekorn den oppdatert: mens vinduet er åpent, og når du fører i terminalen, men bare når noe er endret og høyst en gang i timen. `ekorn lager arbeidskopi --av` slutter med det.

- **Bare du kan lese den.** Den har fødselsnumrene, og krypteres derfor ikke til regnskapsføreren, også når regnskapsføreren kan lese kopiene av låste år.
- De tre siste dagene noe ble endret, ligger i hvert lagringssted. Er en feil kommet med i den siste, er de to før der fortsatt. Bilagene ligger i en egen pakke som bare sendes når et bilag er endret, og de to siste pakkene står. Et bilag du slettet for flere endringer siden, kan derfor mangle i en eldre kopi.
- **Hent den** med `ekorn lager arbeidskopi --hent <ny mappe>`. Bare en kopi signert med nøkkelen din åpnes. Ingenting i regnskapsmappa endres.
- Den erstatter ikke kopien av et låst år, og teller ikke som sikret.

## Når Ekorn kontakter et lagringssted

Ekorn kontakter et lagringssted bare når du ber om det: når du legger det til, prøver det, lager en kopi, kontrollerer eller henter tilbake, og når du har bedt om at arbeidskopien holdes oppdatert. `ekorn`, `ekorn lager` og vinduet viser det Ekorn sist så, og kontakter ingen.

## Hvem som kan lese kopiene

Kopiene krypteres til nøklene i `mottakere.txt` i regnskapsmappa. Mappa kan ligge i git eller i en delt mappe, og den som kan skrive der, kunne lagt til sin egen nøkkel. Derfor er lista signert med signeringsnøkkelen din (`mottakere.txt.sig`), og Ekorn krypterer ikke til en nøkkel du ikke har godkjent: står det en nøkkel i lista som ikke er signert av deg, lages ingen kopi før du har sett lista og godkjent den.

- `ekorn lager mottakere` viser hver nøkkel med merknaden, og merker en nøkkel du ikke har godkjent før med «NY».
- `ekorn lager mottakere godkjenn` viser lista og spør. Du skriver `ja` ved tastaturet: et svar fra et skript eller en pipe godtas ikke. `ekorn lager sikre` og `ekorn sikre` spør det samme når lista ikke er godkjent og du sitter ved en terminal. I vinduet står lista under Lagring, med knappen «Godkjenn lista», på Linux, Mac og Windows.
- `ekorn ny-nokkel` og `ekorn lager regnskapsforer` signerer lista selv, men bare når lista allerede er godkjent. `ekorn lager regnskapsforer` må kjøres i en terminal. Regnskapsførerens nøkkel vises, så du kan sjekke at det er den du fikk.
- Ekorn husker på maskinen hvilken liste du sist godkjente (`~/.config/ekorn/mottakere-godkjent.json`), så en eldre godkjent liste lagt tilbake (for eksempel med regnskapsføreren du har tatt ut) godtas ikke.

Linja øverst sier hvem som kan lese kopiene: «Ingen kan lese dem uten nøkkelen din», eller nøkkelen din og hver av de andre med merknad.

**Fra 1.5.0:** mappa har en `mottakere.txt` uten signatur. Første gang du lager en kopi, sier Ekorn at lista ikke er godkjent. Se over den, fjern linjer du ikke kjenner, og kjør `ekorn lager mottakere godkjenn` (eller trykk «Godkjenn lista»).

## Ta vare på nøklene

`ekorn ny-nokkel` lager to filer i `~/.config/ekorn`, og begge må tas vare på:

- `nokkel.txt` låser opp kopiene. Mister du både maskinen og denne, kan ingen lese kopiene: heller ikke Ekorn.
- `lager-signering.txt` viser at kopiene, lista over dem og låsene er dine. Mister du den, kan du fortsatt åpne alt, men Ekorn kan ikke se hvem som har laget det, og spør deg.

`ekorn lager gjenopprettingsark [--til <mappe>]`, eller «Skriv ut gjenopprettingsark», lager en side med nøkkelen, signeringsnøkkelen, hvor kopiene ligger, tilgangen til S3-stedene (en kode for `ekorn lager bli-med`), og hvordan alt hentes tilbake, med og uten Ekorn. Fila legges i mappa du velger med `--til`, ellers i hjemmemappa di, og bare du kan lese den. Ekorn skriver den aldri i regnskapsmappa, og nekter en mappe der: den kan havne i git. Ekorn viser hvor fila ligger. Skriv den ut, legg arket et trygt sted, og slett fila.

**Skriv ut et nytt ark etter oppgraderingen til 1.6.1.** Et ark fra 1.5.0 kan mangle signeringsnøkkelen, og ingen ark før 1.6.1 har tilgangen til S3-stedene. Lagring og `ekorn doktor` sier fra til du har gjort det, og igjen når du legger til et nytt sted på nett.

I vinduet kan du også trykke **Kopier nøkkelen** og lime den inn i passordbehandleren din som et sikkert notat. Utklippstavla tømmes etter ett minutt, og når du lukker Lagring. Vinduet legger dessuten en kopi i maskinens nøkkelring (GNOME Keyring eller KWallet på Linux, Nøkkelring på Mac, Legitimasjonsbehandling på Windows), og tilbyr å hente den tilbake hvis nøkkelfila blir borte. Den kopien ligger på samme maskin, så den erstatter ikke arket eller passordbehandleren. Legg aldri nøkkelen sammen med kopiene.

## Det du ser

- **Én linje øverst** sier hvor trygt det er, for eksempel «3 kopier, alle kontrollert 19.12.2026. Ingen kan lese dem uten nøkkelen din.» Før noe er kopiert, telles bare lagringssteder der siste prøve gikk bra som klare, og Ekorn sier hvor mange som ikke virker.
- **Hvert lagringssted** er grønt (i orden, med datoen det sist ble sjekket), gult (ikke prøvd, mangler en kopi, eller ikke kontrollert på over et år) eller rødt (svarte ikke, eller sviktet). Gult og rødt sier hva du gjør.
- **Hvert år** står som sikret bare når Ekorn så to hele kopier ved siste kontroll, og ingen av dem har sviktet siden.
- `ekorn` (uten noe mer) har én linje om lagringen: neste årskontroll, eller at du har for få lagringssteder.

## Årskontrollen

`ekorn lager kontroller`, eller «Kontroller nå». Ekorn henter hver kopi fra hvert lagringssted, låser den opp, og sjekker den mot den signerte lista og mot låsen. Mangler en kopi, eller er den endret, legges en hel kopi der på nytt. Finnes ingen hel kopi noe sted, lages en ny fra originalen når den er uendret, og et sted tar imot den. Svarer ingen steder, eller passer ikke nøkkelen til kopiene, endres verken lista eller kopiene, og det teller ikke som en årskontroll. Resultatet står i `fortegnelse.md`. Ekorn minner deg på kontrollen når det er gått et år.

**Prøv å hente tilbake** (`ekorn lager hent-tilbake <år>`) gjør en full gjenoppretting til en midlertidig mappe bare du kan lese, viser filene og sletter den igjen. Med `--til <mappe>` lages mappa (den må ikke finnes fra før), bare du kan lese den, og filene blir liggende der. Ingenting i regnskapsmappa endres.

## På en ny maskin

1. Legg nøklene fra arket i `~/.config/ekorn/nokkel.txt` og `lager-signering.txt`, og kjør `chmod 600` på dem.
2. Lag regnskapsmappa (`ekorn start <mappe>`), og skriv organisasjonsnummeret i `selskap.yaml`: det sier hvilke kopier som er dine.
3. Legg til lagringsstedene: `ekorn lager bli-med` med koden fra arket, eller `ekorn lager legg-til mappe …`.
4. Kjør `ekorn ny-nokkel`. Den skriver ikke over nøkkelen du la inn, men tar den i bruk i den nye mappa.
5. `ekorn lager hent-tilbake <år> --til <ny mappe>`, eller «Kontroller nå» i vinduet. Ekorn viser lista den fant, med selskapet, datoen og årene, og bruker den først når du sier ja.
6. Hadde du en arbeidskopi: `ekorn lager arbeidskopi --hent <ny mappe>` henter `selskap.yaml` og årene som ikke er låst.

Finner ikke Ekorn noen liste, sier den hva hvert sted svarte. Ekorn husker på maskinen når lista sist ble signert, og tar aldri i bruk en eldre liste eller en fra et annet selskap uten at du har sett det. En liste som ikke er signert med nøkkelen din, kan du bare godta i en terminal.

## En kopi noen andre har laget

age viser ikke hvem som laget en kopi: alle med den offentlige nøkkelen din kan lage en som ser riktig ut. `ekorn les-kopi` ser derfor etter kopien, med sjekksummen sin, i en liste signert med din nøkkel: `lager.json` og kvitteringene fra `ekorn sikre`, i `sikring/` og ved siden av kopien. Den sier hvilket år og selskap kopien gjelder, og pakker ut filene med `--til <ny mappe>`.

Står kopien ikke i noen slik liste, sier Ekorn hvorfor, og spør i terminalen om du vil åpne den likevel. Det gjelder kopier fra Ekorn 1.5.0 (kvitteringen var ikke signert), kopier fra `ekorn sikre` i 1.6.0 på en ny maskin (kvitteringen lå bare i regnskapsmappa), og alle kopier når signeringsnøkkelen er borte. Du blir aldri stengt ute fra ditt eget regnskap, men sammenlign tallene med det du sendte inn.

 Årskontrollen og «hent tilbake» sjekker mot den samme signerte lista. Gjenopprettingsarket har den offentlige signeringsnøkkelen og stegene for å sjekke en kopi med `openssl` og `sha256sum` uten Ekorn.

## Låsen

`<år>/laast.json` har sjekksummen til hver fil i året, og oppdager at en fil er endret, lagt til eller slettet. Men den som kan skrive i mappa, kan også skrive låsen på nytt, eller slette den. Låsen viser altså en endring, men beviser ikke hva som ble sendt inn. Det gjør en tagg (`innsendt/<år>`) som er pushet til et annet sted, og signaturen:

- Fra 1.6.0 signeres låsen med signeringsnøkkelen din når året låses (`<år>/laast.json.sig`). En lås som ikke stemmer med signaturen, er en feil, og stopper innsendingen. En lås fra før 1.6.0 har ingen signatur, godtas med en merknad, og skrives ikke på nytt.
- Fra 1.6.1 står den offentlige delen av nøkkelen ved siden av signaturen. En lås signert med en annen nøkkel enn den du har nå, er en merknad, ikke en feil. Ekorn 1.6.0 kan ikke lese en slik signatur: oppgrader Ekorn på alle maskinene du bruker.
- Ekorn husker på maskinen hvilke låser som var signert. Blir en signatur borte, er det en feil. Vet du at låsen er riktig, godtar du den slik den står i en terminal med `ekorn lager signering godkjenn`.
- Har et år taggen `innsendt/<år>` med låsen fra denne mappa, men ingen lås nå, eller viser låsen for året etter til en lås som mangler, er det en feil.
- Låsen tar ikke med `__pycache__`. Finnes en slik mappe i et år, låses ikke året, og i et låst år er den en feil.

## Er signeringsnøkkelen borte

Ekorn lager ikke en ny i det stille når noe alt er signert. Legg den tilbake fra arket. Har du den ikke lenger, lag en ny i en terminal: `ekorn lager signering ny`. Godkjenn så hvem som kan lese kopiene på nytt, kjør årskontrollen (Ekorn viser lista og spør), og skriv ut et nytt ark.

## Fortegnelsen

Ekorn skriver `fortegnelse.md` i regnskapsmappa, på bokmål: hva som er sikkerhetskopiert, hvor ofte, hvor originalen og hver kopi ligger (med land), og dato og resultat for siste test. Den ligger også i hver kopi, slik den var da kopien ble laget.

## Utenfor Norge

Ekorn spør hvilket land hvert lagringssted ligger i. Ligger det i et annet EØS-land, Storbritannia eller Sveits, sier Ekorn fra og skriver et brev til skattekontoret (`brev-til-skattekontoret-<navn>.md`) etter bokføringsforskriften § 7-5. Les det, fyll ut det som står i klammer, og send det selv. Andre land avvises.

## Regnskapsføreren

`ekorn lager regnskapsforer <offentlig nøkkel>` legger regnskapsføreren til, så nye kopier kan leses av regnskapsføreren. Lista over kopiene er signert med din nøkkel, så en endring oppdages. Gi regnskapsføreren den offentlige signeringsnøkkelen din (`ekorn lager signering` viser den, og den er ikke hemmelig). Regnskapsføreren sjekker da kopien med `ekorn les-kopi <fil> --signert-av <nøkkel>`. Lista (`lager.json` og `.sig`) eller kvitteringen må ligge ved siden av fila. Med `--eldre` krypteres eldre år på nytt. `--fjern` tar regnskapsføreren ut igjen; en kopi regnskapsføreren allerede har hentet, kan ikke tas tilbake.

## Sletting

Ekorn sletter aldri en kopi før fem år etter regnskapsårets slutt. Etter det: `ekorn lager rydd <år>` (bare i mapper; i S3-lagring sletter du selv). `ekorn lager fjern <navn>` tar et lagringssted ut av lista uten å slette noe der.

## Hvor ting ligger

| Hva | Hvor |
|---|---|
| Lagringsstedene (`lager.yaml`) | `~/.config/ekorn/`, aldri i regnskapsmappa: der kan nøklene havne ved siden av regnskapet og i git. `EKORN_LAGER` flytter mappa, og er bare til testing |
| Hemmelige nøkler til S3 | `~/.config/ekorn/s3-<navn>.hemmelig`, rettigheter 0600, eller `EKORN_S3_HEMMELIG_<NAVN>` |
| Signeringsnøkkelen | `~/.config/ekorn/lager-signering.txt`, 0600, lages av `ekorn ny-nokkel`. Ekorn bruker den ikke hvis andre kan lese den, og det samme gjelder `nokkel.txt` og `maskinporten_privat.pem` |
| Hvem som kan lese kopiene | `mottakere.txt` og `mottakere.txt.sig` i regnskapsmappa, og den sist godkjente lista i `~/.config/ekorn/mottakere-godkjent.json` |
| Låsens signatur | `<år>/laast.json.sig` |
| Det maskinen husker å ha signert | `~/.config/ekorn/signert.json` |
| Kvitteringen fra `ekorn sikre --til` | `sikring/<år>.json` og `.sig`, og `<år>.tar.gz.age.json` og `.sig` ved siden av kopien |
| Lista over kopiene, signert | `sikring/lager.json` og `.sig` i regnskapsmappa, og i hvert lagringssted |
| Siste kontroll | `sikring/kontroll.json` |
| Kopiene | `ekorn/<org.nr.>/<år>.tar.gz.age` i hvert lagringssted |

Formatet er åpent: en tar.gz kryptert med [age](https://age-encryption.org). Et år kan leses uten Ekorn med `age -d -i nokkel.txt 2025.tar.gz.age | tar xz`, etter at du har sjekket kopien mot den signerte lista (se gjenopprettingsarket).

Filer med fødselsnummer eller nøkler (`config.yaml`, `selskap.yaml`, aksjonærregisteret, pakken til regnskapsføreren, nøklene) skrives slik at bare du kan lese dem (0600, mapper 0700). På Windows arver filene rettighetene til mappa: Ekorn setter ingen egen tilgangsliste der, så legg regnskapsmappa og `%USERPROFILE%\.config\ekorn` et sted bare du har tilgang til. Uten `HOME` (eller `USERPROFILE`) stopper Ekorn i stedet for å legge nøklene i mappa du står i.

Vil du drive et lagringssted for venner, se [lager-drift.md](lager-drift.md).
