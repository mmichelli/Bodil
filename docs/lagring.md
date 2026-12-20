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
3. **Den første kopien.** Et år kopieres når det er sendt inn og låst, for da endres det ikke lenger. Til da er lagringsstedene klare, og du trenger ikke gjøre noe. Lås aldri et år bare for å få en kopi: låsen er for et år som er sendt inn, og skrives ikke på nytt. Når året er låst: `ekorn lager sikre <år>`, eller «Lag kopien». Hver kopi leses tilbake og sjekkes.

Legg til **minst tre** lagringssteder. Med to kan ett forsvinne og det andre svikte før du merker det, og da er året tapt. Ekorn sier fra så lenge du har færre. Unntaket er **Forrådet**, Ekorns eget lagringssted: det tar sin egen sikkerhetskopi av tjeneren og teller derfor som alle tre. Da ligger regnskapet på maskinen din, på tjeneren og i tjenerens sikkerhetskopi (`docs/lager-drift.md`).

Ekorn kontakter et lagringssted bare når du ber om det: når du legger det til, prøver det, lager en kopi, kontrollerer eller henter tilbake. `ekorn`, `ekorn lager` og vinduet viser det Ekorn sist så, og kontakter ingen.

## Ta vare på nøkkelen

Kopiene låses opp med nøkkelen fra `ekorn ny-nokkel` (`~/.config/ekorn/nokkel.txt`). Mister du både maskinen og nøkkelen, kan ingen lese kopiene: heller ikke Ekorn.

`ekorn lager gjenopprettingsark [--til <mappe>]`, eller «Skriv ut gjenopprettingsark», lager en side med nøkkelen, signeringsnøkkelen, hvor kopiene ligger, og hvordan et år hentes tilbake uten Ekorn. Fila legges i mappa du velger med `--til`, ellers i hjemmemappa di, og bare du kan lese den. Ekorn skriver den aldri i regnskapsmappa, og nekter en mappe der: den kan havne i git. Ekorn viser hvor fila ligger. Skriv den ut, legg arket et trygt sted, og slett fila.

I vinduet kan du også trykke **Kopier nøkkelen** og lime den inn i passordbehandleren din som et sikkert notat. Utklippstavla tømmes etter ett minutt, og når du lukker Lagring. På Linux legger vinduet dessuten en kopi i maskinens nøkkelring (GNOME Keyring, KWallet), og tilbyr å hente den tilbake hvis nøkkelfila blir borte. Den kopien ligger på samme maskin, så den erstatter ikke arket eller passordbehandleren. Legg aldri nøkkelen sammen med kopiene.

## Det du ser

- **Én linje øverst** sier hvor trygt det er, for eksempel «3 kopier, alle kontrollert 19.12.2026. Ingen kan lese dem uten nøkkelen din.» Før noe er kopiert, telles bare lagringssteder der siste prøve gikk bra som klare, og Ekorn sier hvor mange som ikke virker.
- **Hvert lagringssted** er grønt (i orden, med datoen det sist ble sjekket), gult (ikke prøvd, mangler en kopi, eller ikke kontrollert på over et år) eller rødt (svarte ikke, eller sviktet). Gult og rødt sier hva du gjør.
- **Hvert år** står som sikret bare når Ekorn så to hele kopier ved siste kontroll, og ingen av dem har sviktet siden.
- `ekorn` (uten noe mer) har én linje om lagringen: neste årskontroll, eller at du har for få lagringssteder.

## Årskontrollen

`ekorn lager kontroller`, eller «Kontroller nå». Ekorn henter hver kopi fra hvert lagringssted, låser den opp, og sjekker den mot den signerte lista og mot låsen. Mangler en kopi, eller er den endret, legges en hel kopi der på nytt. Finnes ingen hel kopi noe sted, lages en ny fra originalen når den er uendret. Resultatet står i `fortegnelse.md`. Ekorn minner deg på kontrollen når det er gått et år.

**Prøv å hente tilbake** (`ekorn lager hent-tilbake <år>`) gjør en full gjenoppretting til en midlertidig mappe og viser filene. Ingenting i regnskapsmappa endres.

## Fortegnelsen

Ekorn skriver `fortegnelse.md` i regnskapsmappa, på bokmål: hva som er sikkerhetskopiert, hvor ofte, hvor originalen og hver kopi ligger (med land), og dato og resultat for siste test. Den ligger også i hver kopi, slik den var da kopien ble laget.

## Utenfor Norge

Ekorn spør hvilket land hvert lagringssted ligger i. Ligger det i et annet EØS-land, Storbritannia eller Sveits, sier Ekorn fra og skriver et brev til skattekontoret (`brev-til-skattekontoret-<navn>.md`) etter bokføringsforskriften § 7-5. Les det, fyll ut det som står i klammer, og send det selv. Andre land avvises.

## Regnskapsføreren

`ekorn lager regnskapsforer <offentlig nøkkel>` legger regnskapsføreren til, så nye kopier kan leses av regnskapsføreren. Lista over kopiene er signert med din nøkkel, så en endring oppdages. Med `--eldre` krypteres eldre år på nytt. `--fjern` tar regnskapsføreren ut igjen; en kopi regnskapsføreren allerede har hentet, kan ikke tas tilbake.

## Sletting

Ekorn sletter aldri en kopi før fem år etter regnskapsårets slutt. Etter det: `ekorn lager rydd <år>` (bare i mapper; i S3-lagring sletter du selv). `ekorn lager fjern <navn>` tar et lagringssted ut av lista uten å slette noe der.

## Hvor ting ligger

| Hva | Hvor |
|---|---|
| Lagringsstedene (`lager.yaml`) | `~/.config/ekorn/`, aldri i regnskapsmappa: der kan nøklene havne ved siden av regnskapet og i git. `EKORN_LAGER` flytter mappa, og er bare til testing |
| Hemmelige nøkler til S3 | `~/.config/ekorn/s3-<navn>.hemmelig`, rettigheter 0600, eller `EKORN_S3_HEMMELIG_<NAVN>` |
| Signeringsnøkkelen | `~/.config/ekorn/lager-signering.txt`, 0600, lages første gang |
| Lista over kopiene, signert | `sikring/lager.json` og `.sig` i regnskapsmappa, og i hvert lagringssted |
| Siste kontroll | `sikring/kontroll.json` |
| Kopiene | `ekorn/<org.nr.>/<år>.tar.gz.age` i hvert lagringssted |

Formatet er åpent: en tar.gz kryptert med [age](https://age-encryption.org). Et år kan leses uten Ekorn med `age -d -i nokkel.txt 2025.tar.gz.age | tar xz`.

Vil du drive et lagringssted for venner, se [lager-drift.md](lager-drift.md).
