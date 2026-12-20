"""The Norwegian pages outside the guide: the front page, the pages in the menu,
the pages for the situations people arrive from, and the small print."""
from build import (DOCS, ENTRIES, LOOKED_UP, META, NAME, NET_NO, REPO, a, cards, closing, facts, faq_block, job, kv, limits_line, more, page_head, phase,
                   pose, rows, scene, section, shot, table, term, u)

WENCHE = "https://github.com/olefredrik/Wenche"
UPSTREAM = "https://github.com/olefredrik/Bodil"
G = "/regnskap-for-holdingselskap/"  # the guide's chapters live under this


def g(slug, text):
    return a(G + slug + "/", text)


def ask_panel():
    """The wizard's own question, word for word from the app, with the example company."""
    return """<figure class="panel ask" aria-label="Veiviseren spør hva en utbetaling til eier var">
    <p class="step">Før 2025 · steg 5 av 12</p>
    <p class="q">15.06.2025 gikk det ut 10 000 kr med teksten «Utbytte til aksjonaer». Hva er dette?</p>
    <p class="why">Det går penger til eier uten at det står et avsatt utbytte fra i fjor som dekker dem. Bare du vet hva utbetalingen er.</p>
    <ul>
      <li><b>Nedbetaling av lånet selskapet har fra deg</b>Reduserer «lån fra aksjonær». Verken resultat eller egenkapital påvirkes, og det er ikke utbytte.</li>
      <li><b>Utbytte vedtatt i år, med vedtak datert senest 15.06.2025</b>Reduserer egenkapitalen i år og går i aksjonærregisteroppgaven. Protokollen fra møtet som vedtok det, er bilaget.</li>
      <li class="stop"><b>Lån fra selskapet til deg</b>En fordring på aksjonær er utenfor det {N} fører, og har egne skatteregler.<span>Velger du dette, stopper veiviseren: en regnskapsfører må føre året.</span></li>
      <li class="stop"><b>Tilbakebetaling av innbetalt kapital</b>Krever egne vedtak og er utenfor det {N} fører.<span>Velger du dette, stopper veiviseren.</span></li>
    </ul>
    <p class="fine" style="padding-top:1rem">Spørsmålet slik appen stiller det, med eksempelselskapet som følger med.</p>
  </figure>"""


def deadlines_panel():
    return kv("Året har fire datoer", [
        ("Aksjonærregisteroppgaven<small>RF-1086, til Skatteetaten</small>", "31. januar", False),
        ("Skattemeldingen<small>med næringsspesifikasjon, til Skatteetaten</small>", "31. mai", False),
        ("Ordinær generalforsamling<small>godkjenner regnskapet, vedtar utbytte</small>", "30. juni", False),
        ("Årsregnskapet<small>til Regnskapsregisteret i Brønnøysund</small>", "31. juli", False),
    ], "Faller fristen til Skatteetaten på en lørdag, søndag eller helligdag, flyttes den til neste virkedag (skatteforvaltningsloven § 5-5), og {N} viser den flyttede datoen. Fristen til Regnskapsregisteret står: gebyret løper fra 1. august. «Legg til i kalenderen» i {N} legger fristene for ti år i kalenderen din, med varsel før hver.")


def where_panel():
    return kv("Hvor ting ligger", [
        ("Regnskapet og bankfila", "En mappe på din maskin", True),
        ("Bilagene", "Samme mappe", True),
        ("Fødselsnummer", "Aldri i regnskap, protokoll eller logg", True),
        ("Kopiene", "Kryptert, på lagringsstedene du velger", True),
        ("Nett", "Bare når du ber om det", True),
        ("Innsending", "Fra appen, når du bekrefter", False),
    ], "Innsendingen går rett til myndighetene. Sender du med den hostede utgaven av Wenche i stedet, laster du opp en fil med fødselsnummer dit. " + a(u("private"), "Les hva det betyr") + ".")


def status_panel():
    """The status as `ekorn` prints it: ✓ done, ○ not yet, and the next step."""
    return term("ekorn", """<span class="cmd">$ ekorn</span>
2025  <span class="ok">✓</span> Bankeksport  <span class="ok">✓</span> Ført  <span class="ok">✓</span> Kontrollert  <span class="ok">✓</span> Protokoll
      <span class="ok">✓</span> Klar til innsending  <span class="dim">○ Låst  ○ Sikret</span>
      Neste: Send Aksjonærregisteroppgaven (ekorn send
      2025 aksjonaerregister). Ekorn viser hva som
      sendes, og spør før noe går.

2026  <span class="ok">✓</span> Bankeksport  <span class="dim">○ Ført  ○ Kontrollert  ○ Protokoll</span>
      <span class="dim">○ Klar til innsending  ○ Låst  ○ Sikret</span>
      Neste: Før regnskapet for 2026 (ekorn foer 2026).

Frister:
  31.01.2027  om  44 dager  Aksjonærregisteroppgaven (RF-1086)
  31.05.2027  om 164 dager  Skattemeldingen for AS""")


def review_panel():
    return f"""<figure class="panel after"><p class="panel-title">gjennomgang-2025.md</p><ul>
    <li><div><b>Det som bygger på dine svar</b><p>Hva du svarte veiviseren, linje for linje.</p></div></li>
    <li><div><b>Det reglene avgjorde</b><p>Hver linje {NAME} førte selv, og regelen som avgjorde det.</p></div></li>
    <li><div><b>Skatteberegningen, steg for steg</b><p>Fra resultat til skattepliktig inntekt og skatt.</p></div></li>
    <li><div><b>Bilagene og kontrollene</b><p>Hva som er lagt ved, hva som mangler, og hva som ble kontrollert.</p></div></li>
  </ul><p class="fine">Én fil, uten fødselsnummer.</p></figure>"""


STATUS = [
    ("Veiviser, bilag, gjennomgang, protokoll, tallgrunnlag, filer til myndighetene, låsing og kryptert kopi", "Ferdig, i terminalen (<code>ekorn</code>) og i Linux-appen (<code>ekorn-app</code>)"),
    ("Linux-app (GTK 4 og libadwaita)", "Ferdig"),
    ("Mac- og Windows-app", "Ikke bygget. Terminalprogrammet kan bygges der"),
    ("Ferdige nedlastinger", "Kommer med neste utgivelse, under Releases på GitHub: Linux med vinduet, og terminalprogrammet for Mac og Windows. Til da bygger du fra kildekoden"),
    ("Innsending fra appen", "Ferdig: aksjonærregisteroppgaven, årsregnskapet og skattemeldingen, fra terminalen (<code>ekorn send</code>) og vinduet («Send inn»). Prøv testmiljøet først. Produksjon er åpen når du har sett hva som sendes og skrevet selskapets organisasjonsnummer. Krever et engangsoppsett hos Maskinporten. Årsregnskapet og skattemeldingen fullfører du i Altinn med BankID"),
    ("Lagring", "Ferdig: krypterte kopier av hvert låst år på minst tre lagringssteder du velger (mapper, S3-lagring i Norge eller en venns lagringssted), med årskontroll og gjenopprettingsark"),
    ("Aksjenoten i årsregnskapet", "Lages og sendes med årsregnskapet når selskapet eier «andre aksjer», som hos Wenche"),
    ("Driftsselskaper: ansatte, salg, mva", "Utenfor det {N} gjør, og blir ikke bygget"),
]


def status_table():
    return table(["", "Hvor det står"], STATUS, "status")


# ---- Front page ------------------------------------------------------------

META[("no", "home")] = (f"{NAME}: regnskap for holdingselskapet ditt, på din egen maskin",
                        "Et holdingselskap skal levere aksjonærregisteroppgave, skattemelding og årsregnskap hvert år, også når det nesten ikke har skjedd noe i det. {N} er en gratis app på din egen maskin som fører regnskapet fra bankfila og gjør innsendingene klare.",
                        "Holdingselskapet ditt skal levere tre ting i året.")


def home():
    return f"""<section class="hero">
  <div class="hero-text">
    <div class="hero-copy">
    <h1>Holdingselskapet ditt skal levere tre ting i&nbsp;året.</h1>
      <p class="lede">Aksjonærregisteroppgaven, skattemeldingen og årsregnskapet skal inn også i et år der kontoutskriften rommer tolv gebyrer og ett utbytte. {NAME} stiller de få spørsmålene som bare du kan svare på, fører regnskapet ut fra bankfila og gjør de tre innsendingene klare, slik at du kan sende dem.</p>
      <p class="get"><a class="button get-here" href="{u("check")}">Sjekk om selskapet passer</a><span class="fine">{NAME} er gratis og kjører på din egen maskin.</span></p>
    </div>
    {scene("home", f"{MASCOT_ALT} ved et skrivebord med en bærbar og en sjekkliste, tre permer på hylla og en skjære i vinduet", eager=True)}
  </div>
</section>

<section class="watch">
  <p class="watch-quote">«Sju linjer i banken i fjor. Likevel skal det føres regnskap.»</p>
  <div class="stage wide-demo">{shot("veiviser", "Veiviseren i appen spør hva en utbetaling på 10 000 kr til eier var, med fem valg og en forklaring under hvert", "Veiviseren i Linux-appen, med eksempelselskapet som følger med. Hvert valg sier hva det gjør med regnskapet.")}</div>
  <p class="more-link">{a(u("how"), "Slik går et år, steg for steg")}</p>
</section>

<section class="entry navy">
  <div class="entry-text">
    {pose("calendar")}
    <h2>Fristen er om noen uker, og jeg har ikke begynt.</h2>
    <p>De fleste åpner {NAME} fordi en dato nærmer seg, og derfor er det første du ser, hvilken frist som kommer først og hva som mangler før du kan levere til den. Alle tre innsendingene bygger på det samme regnskapet, så det er regnskapet du begynner med, uansett hvilken av dem som haster mest.</p>
    {more("deadline", "Når fristen nærmer seg")}
  </div>
  {deadlines_panel()}
</section>

<section class="entry flip">
  <div class="entry-text">
    {pose("papers")}
    <h2>Jeg flyttet penger mellom meg og selskapet. Hva var det, egentlig?</h2>
    <p>I et stille år er dette det eneste spørsmålet som krever skjønn, og det er her det er lett å gjøre noe ulovlig uten å vite det. {NAME} legger fram valgene du faktisk har, forklarer hva hvert av dem gjør med regnskapet, og nekter å føre videre når svaret ligger utenfor det den kan.</p>
    {more("loan", "Lån mellom deg og selskapet")}
  </div>
  {ask_panel()}
</section>

<section class="entry antler">
  <div class="entry-text">
    {pose("lock")}
    <h2>Holdingselskapet er formuen min. Den skal ikke ligge hos noen andre.</h2>
    <p>Regnskapet er en mappe på din egen maskin. {NAME} har ingen konto du logger inn på, og tar ikke kontakt med noen tjeneste før du selv ber om det. Når et år er sendt inn, låser {NAME} det med sjekksummer og legger krypterte kopier på minst tre lagringssteder som du velger, slik at fem års oppbevaring ikke hviler på én enkelt disk.</p>
    {more("private", "Hva som blir hos deg")}
  </div>
  {where_panel()}
</section>

<section class="entry">
  <div class="entry-text">
    <h2>Jeg vil at noen som kan dette, ser over én gang.</h2>
    <p>Det bør du gjøre, i hvert fall det første året. {NAME} samler det en regnskapsfører trenger for å kontrollere arbeidet, i én fil: svarene du ga, reglene som ble brukt, skatteberegningen og bilagene. Da kjøper du en gjennomgang av et ferdig år, som er en langt mindre jobb enn å føre det.</p>
    {more("review", "Når regnskapsføreren skal se over")}
  </div>
  {review_panel()}
</section>

<section class="entry flip">
  <div class="entry-text">
    <h2>Hvor står jeg nå?</h2>
    <p>Et holdingselskap tenker man på noen få ganger i året, og ingen husker i januar hvor de slapp i juli. Skriv <code>ekorn</code> eller åpne appen, så ser du hvert regnskapsår, hva som er gjort, hva som er neste steg, og hvor mange dager som gjenstår til hver frist.</p>
    {more("app", "Appen i bilder")}
  </div>
  {status_panel()}
</section>

<section class="more wide">
  <h2>Hva bringer deg hit?</h2>
  {cards([
      ("Første år med holdingselskap", "Hva selskapet må levere, hvilke tall du trenger fra stiftelsen, og hvorfor arbeidet går lettere i februar enn i juli.", a(u("first"), "Første år")),
      ("Må jeg ha regnskapsfører?", "Loven pålegger deg ikke å bruke en. Det finnes likevel gode grunner til å la en se over regnskapet, og de veier tyngst første gang.", a(u("needacc"), "Regnskapsfører eller ikke")),
      ("Selskapet har fått utbytte", "Fritaksmetoden gjør det meste av utbyttet skattefritt, men tre prosent av det kan bli skattepliktig, og det er eierandelen din som avgjør.", a(u("received"), "Mottatt utbytte")),
      ("Utbytte til deg selv", "Hvor mye selskapet har lov til å dele ut, hvem som vedtar det, og hvorfor en protokoll aldri skal dateres tilbake.", a(u("payout"), "Utbytte til eier")),
  ], "cards four")}
  {more("uses", "Alle situasjonene")}
</section>

<section class="more">
  <h2>Slik fører du regnskapet for et holdingselskap</h2>
  <div>
  {facts([
      ("Året, steg for steg", f"Arbeidet fra bankfil til låst år, i den rekkefølgen det må gjøres. {g('aret-steg-for-steg', 'Les kapitlet')}."),
      ("Hva som føres, linje for linje", f"Hver hendelse som kan stå i bankfila, og hvor i regnskapet den havner. {g('bokforingsmodellen', 'Les kapitlet')}."),
      ("Bilag og oppbevaring", f"Hva som må kunne dokumenteres, og hvor lenge du skal ta vare på det. {g('bilag', 'Les kapitlet')}."),
      ("Fritaksmetoden og tre prosent", f"Hvorfor holdingselskaper finnes, og hvilken del av inntekten som likevel er skattepliktig. {g('fritaksmetoden', 'Les kapitlet')}."),
  ])}
  {more("guide", "Hele regnskapsguiden, 16 kapitler")}
  </div>
</section>

<section class="more">
  <h2>Det du bør vite før du begynner</h2>
  <div>
  <p>{NAME} fører bare passive holdingselskaper, altså selskaper som eier aksjer og ellers bare har bankgebyrer, renter og utbytte. Den er et verktøy og ikke en regnskapsfører, så ansvaret for det som sendes inn, ligger hos deg som styre. Innsendingen fra appen er den nyeste delen, og første gang bør du derfor sende til myndighetenes testmiljø før du sender på ordentlig. Regelen som ligger under alt, er at {NAME} fører, du kontrollerer, og ingenting sendes før du har bekreftet det.</p>
  {status_table()}
  {more("limits", "Grenser og ansvar")}
  </div>
</section>
""" + closing()


MASCOT_ALT = "Ekornet"

# ---- Passer det? -----------------------------------------------------------

META[("no", "check")] = (f"Passer {NAME} for holdingselskapet ditt? Sju spørsmål",
                         f"Sju ja/nei-spørsmål som viser om selskapet ditt er et passivt holdingselskap {NAME} kan føre, eller om du bør bruke regnskapsfører i år.",
                         "Passer det for selskapet ditt?")


def check():
    qs = [
        ("Eier selskapet aksjer i andre selskaper, og har det en bankkonto?",
         "Det er dette et passivt holdingselskap er: aksjeposter på den ene siden, et bankinnskudd på den andre.",
         "Ja: gå videre. Nei: da er det ikke et holdingselskap i den forstand {N} bruker ordet."),
        ("Har selskapet ansatte, eller betaler det ut lønn?",
         "Lønn betyr arbeidsgiveravgift, skattetrekk og egne meldinger. Ingenting av det finnes i modellen.",
         "Ja: {N} passer ikke. Nei: gå videre."),
        ("Selger selskapet noe, sender det fakturaer, eller er det registrert for merverdiavgift?",
         "Da er det et driftsselskap. {N} har ingen kontoer for salg eller mva, og får det ikke.",
         "Ja: {N} passer ikke. Nei: gå videre."),
        ("Har selskapet lån i banken eller kassekreditt, eller sto kontoen i minus 31. desember?",
         "Gjeld til banken er utenfor modellen. Står kontoen i minus ved årsslutt, stopper veiviseren.",
         "Ja: bruk regnskapsfører. Nei: gå videre."),
        ("Har selskapet lånt penger til deg eller noen som står deg nær?",
         "Lån fra selskapet til en aksjonær har egne regler både i aksjeloven og i skatteloven. Veiviseren stopper på det. Lån den andre veien, fra deg til selskapet, går fint.",
         "Ja: bruk regnskapsfører. Nei: gå videre."),
        ("Eier selskapet annet enn aksjeposter og bankinnskudd?",
         "Eiendom, utlån til andre, fondsandeler eller andre plasseringer har ingen plass i modellen. Den har bare aksjer i datterselskap, investeringer i tilknyttet selskap, andre aksjer og bank.",
         "Ja: bruk regnskapsfører. Nei: gå videre."),
        ("Skjedde det noe med kapitalen i år, eller er aksjene utenlandske?",
         "Kapitalforhøyelse, tilbakebetaling av innbetalt kapital, fusjon og fisjon krever egne vedtak. Utenlandske aksjer kan falle utenfor fritaksmetoden. {N} flagger det og stopper.",
         "Ja: bruk regnskapsfører. Nei: da passer selskapet."),
    ]
    items = "".join(f'<li><h3>{q}</h3><p>{why}</p><p class="yes">{yes}</p></li>' for q, why, yes in qs)
    return page_head("Passer det for selskapet ditt?", f"Sju spørsmål. De tar to minutter, og sparer deg for å finne det ut halvveis i året.", "accountant", "Ekornet og en ugle med briller ser over en sjekkliste sammen") + f"""
<ol class="check">{items}</ol>
<div class="verdict">
  <div><h3>Bare «nei» fra spørsmål to og ut</h3><p>Da er selskapet et passivt holdingselskap, og {NAME} kan føre det. Utbytte inn, utbytte ut, kjøp og salg av norske aksjeposter og lån fra deg til selskapet er alt sammen innenfor.</p><p>{a(u("download"), "Kom i gang")} · {a(u("how"), "Se hvordan et år går")}</p></div>
  <div><h3>Ett «ja» eller flere</h3><p>Da er det beste rådet å bruke en regnskapsfører i år. {NAME} sier det samme selv: den stopper heller enn å gjette. Har du allerede begynt, lager <code>ekorn gjennomgang</code> det regnskapsføreren trenger for å ta over.</p><p>{a(u("needacc"), "Når du bør bruke regnskapsfører")}</p></div>
</div>
<section class="more">
  <h2>Hvorfor så strengt?</h2>
  {facts([
      ("En liten modell kan kontrolleres", f"{NAME} fører etter en låst liste med hendelser. Fordi lista er kort, kan hvert tall kontrolleres mot den. {g('bokforingsmodellen', 'Se hele modellen')}."),
      ("Den stopper heller enn å gjette", "Noe som ikke passer, blir flagget. Et svar som ikke kan stemme, lagres ikke. Stemmer ikke saldoen med banken, føres ikke året."),
      ("Du mister ikke arbeidet", "Stopper veiviseren, er svarene dine lagret, og gjennomgangen kan gis til en regnskapsfører."),
  ])}
</section>""" + closing()


# ---- Slik går et år --------------------------------------------------------

META[("no", "how")] = (f"Slik går et år med {NAME}: fra bankfil til låst år i sju steg",
                       "Bankfil, veiviser, bilag, gjennomgang, protokoll, filer til myndighetene og lås. Hva du gjør og hva appen gjør i hvert steg, for et passivt holdingselskap.",
                       "Fra bankfil til låst år, i sju steg")


def how():
    return page_head("Fra bankfil til låst år, i sju steg", "Du fører ett år av gangen, etter at året er slutt. Du gjør det bare du kan. Resten gjør appen, og den viser hva den gjorde.", "how", "Ekornet peker på en liste med sju punkter på veggen, der de tre første er krysset av") + f"""
  {phase("Føre", [
    ("1. Hent bankfila", "Last ned årets transaksjoner som CSV fra nettbanken. Appen leser komma og semikolon, norske datoer og beløp, og både én beløpskolonne og egne kolonner for inn og ut."),
    ("2. Svar på spørsmålene", "Veiviseren går gjennom året linje for linje. Bankgebyrer, renter og utbytte fra selskaper du eier, fører den selv. Den spør om resten: hva en overføring til deg var, saldoen 31.12, ubetalte regninger, og om styret foreslår utbytte."),
    ("Den gjetter ikke", "Et valg som ikke er lov, er sperret, med grunnen. Stemmer ikke saldoen med banken, stopper året til feilen er funnet. Svarene lagres underveis, så du kan avbryte og fortsette."),
  ])}
  {phase("Kontrollere", [
    ("3. Legg ved bilagene", f"Appen sier nøyaktig hvilke dokumenter året trenger, og hvorfor: fakturaer, protokollen bak et utbytte, årsoppgaven fra banken. Den oppdager om et bilag endres etterpå. {g('bilag', 'Om bilag')}."),
    ("4. La noen se over", f"Én fil med alt en regnskapsfører trenger: svarene dine, reglene, transaksjonene, skatteberegningen og kontrollene. Uten fødselsnummer. {a(u('review'), 'Om gjennomgangen')}."),
    ("5. Protokollen", f"Du oppgir når generalforsamlingen ble holdt. Appen skriver protokollen fra det kontrollerte regnskapet. Du leser, retter det som ikke stemmer med møtet, og signerer. {g('protokollen', 'Om protokollen')}."),
    ("Hvert tall kontrolleres", "Før noe skrives, kjøres transaksjonene gjennom bokføringsmodellen og sammenlignes tall for tall. Samtidig skrives spesifikasjonene og en SAF-T-fil."),
  ], " night")}
  {phase("Levere og låse", [
    ("6. Filene til myndighetene", f"Du oppgir formuesverdien av aksjene. Appen lager årsregnskapet (RR-0002), skattemeldingen med næringsspesifikasjon og aksjonærregisteroppgaven (RF-1086) som filer, og sender dem når du har sett hva som sendes og bekreftet. Årsregnskapet og skattemeldingen fullfører du i Altinn med BankID. {a(u('send'), 'Slik sender du inn')}."),
    ("7. Lås og sikre", f"Når du har fått bekreftet at alt er sendt inn, låser du året. Låsen har sjekksummen av hver fil. Så legger {NAME} krypterte kopier av året på lagringsstedene du har valgt, minst tre. {g('lasing-og-oppbevaring', 'Om låsing')} og {g('sikkerhetskopi', 'om kopiene')}."),
    ("Loggen", "Alt som gjøres, kontrolleres og skrives, står i en logg du kan lese: tidspunkt, kommando, utfall og filene som ble skrevet. Linjer legges bare til."),
  ])}
<section class="entry flip">
  <div class="entry-text">
    <h2>Appen vet hvor du står</h2>
    <p>Hvert år har et kort med stegene, og knappen for neste steg er framhevet. Fristene står ved siden av, med antall dager igjen. I terminalen gir <code>ekorn</code> det samme.</p>
    {more("app", "Appen i bilder")}
  </div>
  <figure class="panel">{shot("app", "Årskortet i appen: 2025 er ført og kontrollert, neste steg er protokollen, og fristene står til venstre")}</figure>
</section>
<section class="more">
  <h2>Trenger jeg en AI?</h2>
  {facts([
      ("Nei", "Appen stiller spørsmålene selv, og regner selv. Ingen språkmodell er med på å føre regnskapet."),
      ("Men du kan ha en å spørre", "Åpner du mappa med en AI-assistent som kan kjøre kommandoer, kan den lede deg gjennom veiviseren med vanlige ord, eller lese et ferdig år som en kritisk leser."),
      ("Den svarer aldri for deg", "Assistenten bruker de samme kommandoene som deg. Den svarer aldri på dine vegne, gjetter aldri et tall, og endrer ingenting når den ser over."),
  ])}
</section>
<section class="more"><h2>Før du begynner</h2><div>{limits_line()}</div></section>""" + closing()


# ---- Appen i bilder --------------------------------------------------------

META[("no", "app")] = (f"Slik bruker du {NAME}: appen i bilder, steg for steg",
                       "Årskortet, veiviseren, oppsummeringen og bilagene, med skjermbilder fra Linux-appen og kommandoene som gjør det samme i terminalen.",
                       "Appen i bilder")


def app():
    def step(n, name, title, text, pic, alt):
        return (f'<li id="{name}"><div class="guide-text"><h2><span>{n}</span>{title}</h2>{"".join(f"<p>{x}</p>" for x in text)}</div>{shot(pic, alt)}</li>')
    steps = [
        ("arskortet", "Årskortet viser hvor du står", ["Hvert regnskapsår har et kort. De grønne punktene er gjort, og knappen for neste steg er blå. Til venstre står fristene, med dager igjen.",
                                                   "I terminalen: <code>ekorn</code>."], "app", "Appens hovedvindu med årskortet for 2025, knapper for hvert steg og fristene til venstre"),
        ("veiviseren", "Veiviseren spør om én ting", ["<b>Åpne veiviseren</b> går gjennom året linje for linje. Den spør bare om det den ikke kan avgjøre selv, og hvert valg sier hva det gjør med regnskapet. Valg som stopper året, er merket.",
                                                  "I terminalen: <code>ekorn foer 2025 --bank kontoutskrift.csv</code>."], "veiviser", "Veiviseren spør hva en utbetaling på 10 000 kr til eier var"),
        ("ferdig", "Nøkkeltallene før noe skrives", ["Når alle spørsmål er besvart, ser du resultatet, balansen og skatten. Først når du bekrefter, skrives regnskapet, og det kontrolleres mot modellen.",
                                                 "Angrer du et svar: <code>a</code> i terminalen, eller <code>ekorn foer 2025 --angre &lt;id&gt;</code>."], "veiviser-ferdig", "Veiviseren når alle spørsmål er besvart, med nøkkeltallene for året"),
        ("bilagene", "Bilagene året trenger", ["<b>Bilag</b> viser hva som må dokumenteres, utledet av det som er ført, og hva som er påkrevd og anbefalt. Fila du legger ved, kopieres inn og får en sjekksum.",
                                            "I terminalen: <code>ekorn bilag 2025</code>, og <code>ekorn bilag 2025 3 protokoll.pdf</code>."], "bilag", "Listen over bilagene året trenger, med hva som er lagt ved og hva som mangler"),
    ]
    index = "".join(f'<li><a href="#{n}">{t}</a></li>' for n, t, *_ in steps)
    cmds = [
        ("<code>ekorn</code>", "Hvor hvert år står, neste steg og fristene"),
        ("<code>ekorn start</code>", "Lager <code>selskap.yaml</code> (en mal) i en ny mappe"),
        ("<code>ekorn foer &lt;år&gt; --bank &lt;fil&gt;</code>", "Veiviseren: fra bankfil til regnskap"),
        ("<code>ekorn sjekk &lt;år&gt;</code>", "Kontrollerer regnskapet på nytt, skriver spesifikasjoner og SAF-T"),
        ("<code>ekorn bilag &lt;år&gt;</code>", "Hvilke bilag året trenger, og hva som er lagt ved"),
        ("<code>ekorn gjennomgang &lt;år&gt; --til &lt;fil&gt;</code>", "Samlet oversikt til regnskapsfører"),
        ("<code>ekorn protokoll &lt;år&gt;</code>", "Protokollen for generalforsamlingen"),
        ("<code>ekorn config &lt;år&gt;</code>", "Tallgrunnlaget for innsendingen. Spør om formuesverdien av aksjene"),
        ("<code>ekorn innsending &lt;år&gt;</code>", "Filene til myndighetene. Sender ingenting"),
        ("<code>ekorn maskinporten nokkel</code> · <code>ekorn maskinporten test</code>", "Nøkkelen for innlogging hos myndighetene (én gang), og en prøve av innloggingen som ikke sender noe"),
        ("<code>ekorn send &lt;år&gt; aksjonaerregister|aarsregnskap|skattemelding</code>", "Sender til myndighetene. Viser hva som sendes, og spør først"),
        ("<code>ekorn laas &lt;år&gt;</code>", "Låser året når alt er sendt inn. Kan ikke angres"),
        ("<code>ekorn ny-nokkel</code> · <code>ekorn lager</code>", "Krypteringsnøkkel (én gang), og lagringsstedene: legg til, lag kopiene, årskontroll"),
        ("<code>ekorn lager sikre &lt;år&gt;</code> · <code>ekorn lager kontroller</code>", "Krypterte kopier av det låste året, og den årlige kontrollen av dem"),
        ("<code>ekorn kontroller</code>", "Regner ut alle låser på nytt, så du ser om et låst år er endret"),
        ("<code>ekorn logg [&lt;år&gt;]</code>", "Hva som er gjort, kontrollert og skrevet"),
    ]
    return page_head(f"Slik bruker du {NAME}", "Fire bilder av appen, og kommandoene som gjør det samme i terminalen. Appen og terminalen leser de samme filene, så du kan bytte fritt.", "download", "Ekornet ved en bærbar med en pil ned på skjermen og en eske ved siden av") + f"""
<section class="guide-index"><ol>{index}</ol><p class="fine guide-note">Bildene er fra Linux-appen, med eksempelselskapet som følger med. Mac- og Windows-app finnes ikke ennå.</p></section>
<ol class="guide">{"".join(step(i + 1, *s) for i, s in enumerate(steps))}</ol>
<section class="more"><h2>Alle kommandoene</h2><div>{table(["Kommando", "Hva den gjør"], cmds)}<p class="fine table-note"><code>ekorn hjelp</code> viser alt, med valgene. <code>--mappe &lt;mappe&gt;</code> bruker en annen mappe enn den du står i.</p></div></section>""" + closing()


# ---- Situasjoner (use cases) ------------------------------------------------

META[("no", "uses")] = (f"Hva bringer deg hit? Situasjonene {NAME} er laget for",
                        "Første år med holdingselskap, frist som nærmer seg, mottatt utbytte, lån mellom deg og selskapet, utbytte til deg selv, eller en regnskapsfører som skal se over.",
                        "Hva bringer deg hit?")


def uses():
    items = [
        ("Første år med holdingselskap", "Du har stiftet selskapet, og vet ikke helt hva det krever.", a(u("first"), "Første år")),
        ("Må jeg ha regnskapsfører?", "Du lurer på om tjue banklinjer i året virkelig trenger en.", a(u("needacc"), "Regnskapsfører eller ikke")),
        ("Fristen nærmer seg", "Det er en dato om få uker, eller den er allerede passert.", a(u("deadline"), "Når fristen nærmer seg")),
        ("Selskapet har fått utbytte", "Det kom penger fra et selskap du eier i, og du lurer på skatten.", a(u("received"), "Mottatt utbytte")),
        ("Lån mellom deg og selskapet", "Du har satt inn penger, eller tatt ut noen, og vet ikke hva det skal kalles.", a(u("loan"), "Lån mellom deg og selskapet")),
        ("Utbytte til deg selv", "Du vil ta ut penger, og vil gjøre det lovlig.", a(u("payout"), "Utbytte til eier")),
        ("Regnskapsføreren skal se over", "Du har ført året selv og vil ha en fagperson til å kontrollere.", a(u("review"), "Gjennomgangen")),
        ("Du er regnskapsføreren", "En kunde har sendt deg en gjennomgangsfil og en lenke hit.", a(u("accountant"), "For regnskapsføreren")),
    ]
    wrong = [
        ("Driftsselskaper", "Ansatte, salg, fakturaer eller mva. Bruk et regnskapsprogram eller en regnskapsfører.", ""),
        ("Lån i banken eller til eier", "Gjeld til banken og lån fra selskapet til deg er utenfor modellen.", ""),
        ("Når et gebyr allerede løper", f"Første innsending fra {NAME} krever et oppsett hos Maskinporten, og godkjenningene kan ta tid. Løper det et gebyr, bruk den raskeste veien som faktisk leverer i dag. {a(u('deadline'), 'Har du fått et brev?')}", ""),
        ("Når du vil ha noen å holde ansvarlig", "En regnskapsfører har faglig ansvar. Et gratis verktøy har ikke det.", ""),
    ]
    return page_head("Hva bringer deg hit?", "Ingen våkner og vil føre regnskap. Det er alltid noe som har skjedd, eller en dato som nærmer seg.", "filings", "Ekornet ved et skrivebord med tre konvolutter, to av dem krysset av, og en kalender på veggen") + f"""
<section class="more wide"><h2>Situasjonene</h2>{cards(items)}</section>
<section class="more wide"><h2>Når {NAME} er feil verktøy</h2>{cards(wrong, "cards four")}{more("check", "Ta sjekken: passer selskapet?")}</section>""" + closing()


# ---- Hvorfor ----------------------------------------------------------------

META[("no", "why")] = (f"Hvorfor {NAME}: jobbene den er laget for",
                       "Levere før fristen, slippe å betale for mye for tjue banklinjer, forstå det du signerer, og holde formuen din hos deg selv.",
                       f"Hvorfor {NAME}")


def why():
    jobs = [
        ("Når fristen er to uker unna", "vil jeg gjøre det jeg har, altså kontoutskriften, om til det myndighetene vil ha, så jeg slipper gebyr.", a(u("deadline"), "Fristen nærmer seg")),
        ("Når selskapet nesten ikke har transaksjoner", "vil jeg at innsatsen skal stå i forhold til det, så jeg ikke betaler abonnement for et selskap som sover.", a(u("alt"), f"{NAME} og alternativene")),
        ("Når jeg har flyttet penger mellom meg og selskapet", "vil jeg få vite hvilke valg jeg har og hva hvert betyr, så jeg ikke gjør noe ulovlig eller skattepliktig ved et uhell.", a(u("loan"), "Lån mellom deg og selskapet")),
        ("Når jeg vil ta ut penger", "vil jeg vite om sist godkjente balanse tillater det, så vedtaket er lovlig.", a(u("payout"), "Utbytte til deg selv")),
        ("Når året er ferdig", "vil jeg ha regnskapet, bilagene og protokollen på ett sted, så jeg kan legge dem fram hvis noen spør.", g("lasing-og-oppbevaring", "Låsing og oppbevaring")),
        ("Når jeg signerer som styre", "vil jeg vite hvorfor hvert tall er som det er, så jeg ikke signerer i blinde.", a(u("review"), "Gjennomgangen")),
        ("Når det gjelder min egen formue", "vil jeg at regnskapet og fødselsnummeret mitt blir hos meg.", a(u("private"), "Personvern")),
        ("Når noe er utenfor det verktøyet kan", "vil jeg få beskjed, i stedet for å få lov til å gjette.", a(u("limits"), "Grenser og ansvar")),
    ]
    return page_head(f"Hvorfor {NAME}", "Et holdingselskap er ikke jobben din. Du tenker på det fire ganger i året, hver gang fordi en dato nærmer seg.", "home", "Ekornet ved skrivebordet med en bærbar og en sjekkliste") + f"""
{job("«Selskapet eier noen aksjer og har en bankkonto. Jeg vil ha det levert, riktig, uten at det koster mer enn det er verdt.»")}
<section class="more wide"><h2>Jobbene</h2>{rows(jobs)}</section>
<section class="more"><h2>Tre ting {NAME} lover</h2>{facts([
    ("Den spør bare om det bare du vet", "Bankgebyrer, renter og utbytte fra selskapene du eier fører den selv. Du svarer på resten, og hvert valg forklarer hva det gjør med regnskapet."),
    ("Den gjetter ikke", "Passer noe ikke i den låste modellen, stopper den og sier hvorfor. Et svar som ikke kan stemme, lagres ikke."),
    ("Den holder alt hos deg", NET_NO),
])}</section>
<section class="more"><h2>Og tre ting den ikke lover</h2><div>{limits_line()}</div></section>""" + closing()


# ---- Spørsmål ---------------------------------------------------------------

META[("no", "faq")] = (f"Spørsmål om {NAME}: innsending, AI, personvern og ansvar",
                       f"Sender {NAME} inn selv? Trenger jeg en AI? Hvor ligger tallene mine? Hva om prosjektet stopper? Korte svar på det folk spør om først.",
                       f"Spørsmål om {NAME}")


def faq():
    qa = [
        (f"Sender {NAME} inn til Skatteetaten og Brønnøysund?", f"Ja, fra terminalen (<code>ekorn send</code>) og fra vinduet («Send inn»). Først må selskapet sette opp Maskinporten, én gang. Prøv mot testmiljøet først. I produksjon ser du nøyaktig hva som sendes, og skriver selskapets organisasjonsnummer for å bekrefte. Årsregnskapet signerer du etterpå i Altinn med BankID. {a(WENCHE, 'Wenche')}, et annet åpent verktøy, er fortsatt et alternativ. {a(u('send'), 'Slik sender du inn')}."),
        ("Er dette en regnskapsfører?", f"Nei. {NAME} er et hjelpeverktøy. Det den lager må kontrolleres før innsending, og du har selv ansvaret for det du sender inn. La en regnskapsfører se over det første året."),
        ("Trenger jeg en AI eller et abonnement?", "Nei. Appen stiller spørsmålene og regner selv, og ingen språkmodell fører regnskapet. Vil du ha noen å spørre underveis, kan en AI-assistent lede deg gjennom veiviseren eller se over et ferdig år. Den svarer aldri på dine vegne."),
        ("Hva koster det?", f"Ingenting. {NAME} er gratis og åpen kildekode, med MIT-lisens. Det finnes ingen betalt utgave."),
        ("Hvilke selskaper passer det for?", f"Passive holdingselskaper: selskaper som eier aksjer i andre selskaper og ellers bare har bankkostnader og bankrenter, og eventuelt mottar og deler ut utbytte. {a(u('check'), 'Ta sjekken')}."),
        ("Hva med Mac og Windows?", f"Appen med vindu finnes bare for Linux nå. Terminalprogrammet er skrevet i Rust og kan bygges på Mac og Windows. Ferdige nedlastinger kommer med neste utgivelse, under Releases på GitHub. Til da bygger du fra kildekoden. {a(u('download'), 'Kom i gang')}."),
        ("Hvor ligger tallene mine?", f"{NET_NO} {a(u('private'), 'Personvern')}."),
        ("Hvor ligger kopiene?", f"På minst tre lagringssteder du velger: mapper (en USB-disk, en NAS, en mappe Jottacloud speiler), S3-lagring hos en leverandør i Norge, eller en venns lagringssted med en invitasjonskode. Kopiene er kryptert med nøkkelen din, så lagringsstedet ser bare krypterte filer. Har du en maskin i Norge, kan du {a(u('storage'), 'drive et lagringssted selv')}. Steder utenfor EØS, Storbritannia og Sveits avvises. {g('sikkerhetskopi', 'Om kopiene')}."),
        ("Hvilke banker virker det med?", "Alle som lar deg laste ned transaksjonene som CSV. Appen leser komma og semikolon, norske datoer og beløp, og både én beløpskolonne og egne kolonner for inn og ut. Kjenner den ikke igjen kolonnene, sier den hvilke den fant."),
        ("Hvordan vet jeg at det er riktig?", f"Bokføringsmodellen er liten og låst, og hvert tall kontrolleres mot den før noe skrives. Filene til myndighetene valideres mot Skatteetatens og Brønnøysundregistrenes skjemaer, og sammenlignes med det Wenche lager for de samme tallene. Det erstatter ikke at et menneske som kan regnskap, ser over."),
        ("Hva om noe i året ikke passer?", f"Da stopper veiviseren og sier hvorfor. Svarene dine er lagret, og <code>ekorn gjennomgang</code> lager det en regnskapsfører trenger for å føre året."),
        ("Hva om jeg oppdager en feil etter at året er låst?", f"Et låst år endres aldri. Feilen rettes med et bilag i det åpne året. Påvirker den det som er sendt inn, er det en sak for regnskapsfører. {g('lasing-og-oppbevaring', 'Låsing og oppbevaring')}."),
        ("Hva om prosjektet stopper?", "Året ditt er en mappe med lesbare filer: regnskapet og protokollen som tekst, bilagene som de er, og hovedboken som SAF-T, et standardformat andre systemer kan lese. Ingenting er låst inne i appen."),
        ("Hvem lager det?", f"Et åpent prosjekt fra Norge, laget åpent på {a(REPO, 'GitHub')}. Det bygger på ideer og kode fra {a(UPSTREAM, 'olefredrik/Bodil')} og {a(WENCHE, 'Wenche')}. Feil og ideer tas imot med takk der. {a(u('credits'), 'Takk til')}."),
    ]
    return page_head("Spørsmål", "Det folk spør om først.", "accountant", "Ekornet og en ugle med briller ved skrivebordet, uglen holder en sjekkliste") + faq_block(qa) + closing()


# ---- Kom i gang (download) --------------------------------------------------

META[("no", "download")] = (f"Kom i gang med {NAME}: bygg fra kildekoden",
                            f"Ferdige nedlastinger kommer med neste utgivelse. Til da: slik bygger du {NAME} fra kildekoden på Linux, lager mappa for regnskapet, velger lagringssteder og starter det første året.",
                            f"Kom i gang med {NAME}")


def download():
    return page_head(f"Kom i gang", f"Ferdige nedlastinger kommer med neste utgivelse, under Releases på GitHub. Til da bygger du fra kildekoden. Det tar noen minutter, og gjøres én gang.", "download", "Ekornet ved en bærbar med en pil ned på skjermen og en eske ved siden av") + f"""
<section class="download">
  <h2>Hva som finnes nå</h2>
  <ul class="platforms">
    <li class="yours"><a class="button" href="{REPO}">Linux</a><span class="fine">App med vindu (GTK 4 og libadwaita) og terminalprogram. Bygges fra kildekoden. Ubuntu 24.04 eller nyere.</span></li>
    <li><a class="button" href="{REPO}">Mac</a><span class="fine">Ingen app ennå. Terminalprogrammet <code>ekorn</code> kan bygges med Rust.</span></li>
    <li><a class="button" href="{REPO}">Windows</a><span class="fine">Ingen app ennå. Terminalprogrammet <code>ekorn</code> kan bygges med Rust.</span></li>
  </ul>
  <p class="fine">Knappene går til kildekoden på GitHub. Ferdige nedlastinger kommer med neste utgivelse, under {a(REPO + "/releases", "Releases på GitHub")}, med en sjekksum for hver fil. Er du usikker på om selskapet passer, {a(u("check"), "ta sjekken først")}.</p>
</section>
<section class="article solo"><div class="prose">
<h2>1. Bygg</h2>
<p>Du trenger <a href="https://rustup.rs">Rust</a>. For vinduet trenger du i tillegg GTK 4 og libadwaita.</p>
<pre><code>sudo apt install libgtk-4-dev libadwaita-1-dev     # bare for appen med vindu
git clone {REPO} ekorn && cd ekorn
cargo build --release</code></pre>
<p>Du får to programmer i <code>target/release/</code>: <code>ekorn-app</code> (vinduet) og <code>ekorn</code> (terminalen). De gjør det samme og leser de samme filene. Legg dem gjerne et sted som ligger i <code>PATH</code>.</p>
<h2>2. Lag mappa for regnskapet</h2>
<pre><code>mkdir ~/holding && cd ~/holding
ekorn start          # lager selskap.yaml (en mal) og .gitignore</code></pre>
<p>I vinduet fyller du inn selskapet i et skjema («Fyll inn selskapet»), og Ekorn lager <code>selskap.yaml</code> av det. Skjemaet sjekker organisasjonsnummer, fødselsnummer og at åpningsbalansen går opp før noe lagres. Har selskapet flere aksjonærer, legges de til i fila etterpå.</p>
<p>I terminalen fyller du inn <code>selskap.yaml</code> selv: navn, organisasjonsnummer, aksjekapital, aksjonærer, eierposter og åpningsbalansen, altså det som sto i balansen 31.12 året før det første året du fører. Fila forklarer hvert felt. Den inneholder fødselsnummer, og skal aldri deles eller legges i git.</p>
<h2>3. Før det første året</h2>
<pre><code>ekorn-app                                   # vindu
ekorn foer 2025 --bank kontoutskrift.csv    # eller terminal</code></pre>
<p>Last ned fjorårets transaksjoner som CSV fra nettbanken først. {a(u("how"), "Slik går resten av året")}.</p>
<h2>Flere selskaper</h2>
<p>Hvert selskap har sin egen mappe, med sin egen <code>selskap.yaml</code>. I terminalen står du i mappa (<code>cd ~/holding</code>), eller oppgir den: <code>ekorn --mappe ~/annet-holding</code>. Med <code>EKORN_MAPPE</code> blir én mappe standard, i terminalen og i vinduet. Den går foran mappa du står i, og står du i et annet selskap, sier Ekorn fra. <code>--mappe</code> går foran begge. Kjører du <code>ekorn</code> i en mappe uten selskap, vises selskapene du har brukt. Vinduet åpner det du brukte sist, og «Åpne et annet selskap …» nederst i sidefeltet (<kbd>Ctrl</kbd>+<kbd>O</kbd>) bytter. Dialogen sier hvilket selskap som er åpent nå.</p>
<h2>Vil du prøve uten ditt eget selskap?</h2>
<p>Kildekoden har et eksempelselskap (<code>selskap.example.yaml</code>) og en eksempelfil fra banken (<code>bankeksport.example.csv</code>) med sju linjer. Kopier dem til en tom mappe, og før et år med oppdiktede tall.</p>
<h2>4. Velg lagringssteder</h2>
<pre><code>ekorn ny-nokkel                                   # én gang: nøkkelen kopiene krypteres med
ekorn lager legg-til mappe /media/usb --land NO   # eller «Lagring» i vinduet</code></pre>
<p>Legg til minst tre steder kopiene av hvert låst år skal ligge: mapper, S3-lagring i Norge, eller en venns lagringssted med en invitasjonskode. Skriv ut gjenopprettingsarket (<code>ekorn lager gjenopprettingsark</code>), og legg det et trygt sted. {g("sikkerhetskopi", "Om kopiene")}.</p>
<h2>5. Sett opp innsendingen</h2>
<p>For å sende fra appen trenger selskapet en klient hos Maskinporten. Det gjøres én gang, og noe av det venter på godkjenning fra andre, så begynn i god tid før den første fristen. {a(u("send"), "Slik sender du inn")}, og hele oppsettet steg for steg i {a(DOCS + "maskinporten.md", "docs/maskinporten.md")}.</p>
{limits_line()}
<p class="fine">Hele brukerveiledningen står også i {a(REPO + "#readme", "README")} på GitHub. Vil du bidra eller endre noe: {a(REPO + "/blob/main/DEVELOPERS.md", "DEVELOPERS.md")}.</p>
</div></section>""" + closing()


# ---- Sende inn ---------------------------------------------------------------

META[("no", "send")] = (f"Sende inn fra {NAME}: aksjonærregisteroppgaven, årsregnskapet og skattemeldingen",
                        f"{NAME} sender de tre innsendingene selv, fra terminalen eller vinduet. Slik virker det, hva du gjør i Altinn, oppsettet hos Maskinporten, og Wenche som alternativ.",
                        "Send inn fra appen")


def send():
    return page_head("Send inn fra appen", f"{NAME} sender aksjonærregisteroppgaven, årsregnskapet og skattemeldingen selv, fra terminalen eller med «Send inn» i vinduet. Du ser hva som sendes før noe går. Første gang trenger selskapet et oppsett hos Maskinporten.", "filings", "Ekornet ved et skrivebord med tre konvolutter, to av dem krysset av") + f"""
<section class="more"><h2>Slik sender du</h2>{facts([
    ("Fra terminalen", "<code>ekorn send 2025 aksjonaerregister</code>, <code>ekorn send 2025 aarsregnskap</code> eller <code>ekorn send 2025 skattemelding</code>."),
    ("Fra vinduet", "«Send inn» på årskortet, med én rad for hver innsending og hvor den står."),
    ("Du ser hva som sendes", "Mottakeren, filene og hvert steg vises, og ingenting går før du har bekreftet. Hvert forsøk står i loggen, også de som feiler, uten tokener, filinnhold eller fødselsnummer. Kvitteringen lagres i årets mappe."),
])}</section>
<section class="more"><h2>Testmiljøet først, så den ekte innsendingen</h2>{facts([
    ("Testmiljøet", "Myndighetene har et testmiljø med oppdiktede selskaper og personer. Prøv der først, og bekreft med <code>send</code>. Bruk aldri ekte fødselsnummer i testmiljøet."),
    ("Produksjon", "Den ekte innsendingen er åpen bak en port. Året må være uten avvik og ikke låst, protokollen og de påkrevde bilagene må finnes, og <code>selskap.yaml</code> kan ikke ha eksempeldata. Du ser at dette er den ekte innsendingen og ikke kan tas tilbake, og skriver selskapets organisasjonsnummer for å bekrefte."),
    ("Prøvd mot opptak", "Flyten er portet fra Wenche, med de samme adressene og tilgangene, og er prøvd mot opptak av svar fra tjenestene. Det er grunnen til at testmiljøet kommer først."),
])}</section>
<section class="more"><h2>Det siste steget gjør du selv</h2>{facts([
    ("Aksjonærregisteroppgaven", "{N} sender den og bekrefter den. Den er levert når Skatteetaten har godtatt bekreftelsen."),
    ("Årsregnskapet", "{N} legger det klart i Altinn. Det er levert når du har signert der med BankID."),
    ("Skattemeldingen", "{N} henter den forhåndsutfylte skattemeldingen, validerer hos Skatteetaten og legger den klar i Altinn. Den er levert når du har trykket «Send inn» der med BankID."),
    ("Hvis svaret blir borte", "Kommer ikke svaret på det siste steget fram, kan innsendingen likevel ha kommet fram. {N} sier at det er usikkert, og ber deg se i Altinn-innboksen. Så sier du fra hva du fant (<code>--funnet</code> eller <code>--ikke-funnet</code>). Årsregnskapet sendes ikke på nytt mens det er usikkert, så du ikke får to til signering."),
])}</section>
<section class="more"><h2>Oppsettet hos Maskinporten, én gang</h2><div>
<p>Myndighetene slipper ikke inn et program uten at selskapet har gitt det en nøkkel. Ordningen heter Maskinporten og drives av Digdir.</p>
<ul>
<li><strong>En klient</strong> i Digdirs selvbetjening, laget av en som kan logge inn på vegne av selskapet. Selskapet må først ha godtatt Digdirs bruksvilkår. Testmiljøet har sin egen selvbetjening.</li>
<li><strong>Tilganger på klienten.</strong> For aksjonærregisteroppgaven må Skatteetaten gi selskapet tilgang før den kan velges.</li>
<li><strong>En systembruker i Altinn</strong>, godkjent for selskapet, for skattemeldingen. Den setter ikke {NAME} opp. Wenche har kommandoer for det.</li>
<li><strong>Nøkkelen</strong> lager {NAME}: <code>ekorn maskinporten nokkel</code>, og <code>ekorn maskinporten test</code> prøver innloggingen uten å sende noe.</li>
</ul>
<p><strong>Hvor lang tid det tar:</strong> nøkkelen og prøven tar minutter. Resten venter på andre: bruksvilkårene hos Digdir, tilgangen fra Skatteetaten og systembrukeren i Altinn. Hvor lenge, avhenger av godkjenningene, og det kan vi ikke love noe om. Begynn i god tid før fristen. Haster det, bruk Wenche eller den veien som leverer i dag.</p>
<p>Hele oppsettet, steg for steg: {a(DOCS + "maskinporten.md", "docs/maskinporten.md")}.</p>
</div></section>
<section class="more wide"><h2>Eller med Wenche</h2><div><p>{a(WENCHE, "Wenche")} er et annet åpent verktøy som sender inn, og koden {NAME} sender med er portet derfra. Du gir Wenche tallgrunnlaget <code>config.yaml</code>, og skjemaet fylles ut fra det. Wenche lager notene til årsregnskapet, også aksjenoten {NAME} ikke lager ennå, og kan sende en klage på en skjønnsfastsatt skattemelding.</p></div>{cards([
    ("Hostet, i nettleseren", "Ingenting å installere. Du kobler selskapet til Altinn med BankID én gang, laster opp <code>config.yaml</code>, ser over, fyller inn det notene trenger, og sender.", "Fila inneholder fødselsnummer, og sendes dit når du laster den opp"),
    ("På din egen maskin", "Du installerer Wenche selv og setter opp Maskinporten. Da forlater fødselsnummeret aldri maskinen.", "Mer oppsett, alt blir lokalt"),
])}<p class="card-foot">Wenche er et eget prosjekt med egne vilkår. Hvordan den hostede tjenesten behandler det du laster opp, står i {a("https://olefredrik.github.io/Wenche/", "Wenches dokumentasjon")}.</p></section>
<section class="more"><h2>Etter at du har sendt</h2>{facts([
    ("Ta vare på kvitteringene", "{N} lagrer sin kvittering i årets mappe. Legg bekreftelsene fra Altinn og Skatteetaten ved året før du låser."),
    ("Lås året", f"<code>ekorn laas</code> låser året med sjekksummer. Det kan ikke angres, så appen spør først. {g('lasing-og-oppbevaring', 'Om låsing')}."),
    ("Lag kopiene", f"<code>ekorn lager sikre</code>, eller «Lag kopien» under «Lagring», legger en kryptert kopi av hele året, også bilag og bankfil, på lagringsstedene dine. {g('sikkerhetskopi', 'Om kopiene')}."),
])}</section>
<section class="more"><h2>Det du bør vite</h2><div>
<p>Dette er ikke med ennå: klage på en skjønnsfastsatt skattemelding og oppsettet av systembrukeren i Altinn. Signeringen av årsregnskapet og «Send inn» for skattemeldingen gjør du alltid selv i Altinn med BankID: et program kan ikke gjøre det for deg.</p>
{limits_line()}</div></section>""" + closing()


# ---- Driv et lagringssted ----------------------------------------------------

META[("no", "storage")] = (f"Driv et lagringssted for {NAME}: slik setter du opp en tjener",
                           f"Har du en maskin i Norge, kan andre legge de krypterte kopiene av regnskapet sitt hos deg. Slik setter du opp tjeneren, sikkerhetskopien og påmeldingen, og hvorfor det hjelper alle at det finnes flere.",
                           "Driv et lagringssted")


def storage():
    pre = 'style="background:var(--paper);box-shadow:0 0 0 1px var(--line);border-radius:14px;padding:1rem 1.2rem;overflow-x:auto;font:400 .9rem/1.6 ui-monospace,Menlo,Consolas,monospace"'
    drift = a(DOCS + "lager-drift.md", "docs/lager-drift.md")
    return page_head("Driv et lagringssted", f"Har du en maskin i Norge, kan andre legge de krypterte kopiene av regnskapet sitt hos deg. Oppsettet er ett skript, og du kan ikke lese det folk lagrer.", "lock", "Ekornet ved en låst eske med nøtter stablet i hyller bak") + f"""
{job("«Jeg har en tjener som står og går. Kan den gjøre nytte for flere enn meg?»")}
<section class="more"><h2>Jo flere lagringssteder, jo tryggere for alle</h2><div>
<p>Et regnskap skal oppbevares i fem år, og {NAME} legger en kryptert kopi av hvert låst år på lagringssteder eieren velger. Forrådet, {NAME}s eget lagringssted, tar sin egen sikkerhetskopi og er nok alene. Men ingen bør være avhengig av én som driver.</p>
<p>Finnes det flere lagringssteder, drevet av forskjellige folk, kan hver eier velge et par av dem. Da gjør det ingenting om ett legges ned, er borte en uke eller mister en disk: kopien ligger også hos de andre. Hvert nytt lagringssted gjør det lettere for alle å spre kopiene sine.</p>
<p>Det koster lite. Et holdingselskaps år er noen få megabyte, så de minste leide tjenerne holder lenge.</p>
</div></section>
<section class="more"><h2>Det du påtar deg</h2>{facts([
    ("Maskinen står i Norge", "Da slipper de som bruker stedet, å melde fra til skattekontoret om oppbevaring i utlandet (bokføringsforskriften § 7-5)."),
    ("Den svarer det meste av tiden", f"{NAME} tåler at et lagringssted er borte en stund, og sier fra til eieren i årskontrollen."),
    ("Du sletter ikke noe", f"{NAME} sletter aldri en kopi før fem år etter regnskapsårets slutt, og aldri en annens plass."),
    ("Du sier fra i god tid hvis du slutter", "Så de som bruker stedet, rekker å legge til et annet."),
    ("Du kan ikke lese noe", "Kopiene krypteres på eierens maskin før de sendes. Du ser krypterte filer, og hvilken plass som ble skrevet til og når."),
])}</section>
<section class="more"><h2>Det du trenger</h2>{facts([
    ("En maskin i Norge med Docker", "En liten leid tjener hos en norsk leverandør, eller en maskin hjemme som kan nås utenfra. Port 80 og 443 må være åpne."),
    ("To navn som peker på maskinen", "Ett folk bruker og ett bare du bruker, for eksempel <code>s3.dittdomene.no</code> og <code>admin.dittdomene.no</code>."),
    ("Et sted til sikkerhetskopien", "En annen disk, eller en annen maskin du når med ssh. Ikke ved siden av tjeneren."),
    ("Programmene", "<code>git</code>, <code>openssl</code> og <code>rsync</code>. Resten henter skriptet."),
])}</section>
<section class="more"><h2>Slik setter du det opp</h2><div>
<p><strong>1. Hent filene</strong> til maskinen, og gå til mappa med oppsettet.</p>
<pre {pre}><code>git clone {REPO} && cd ekorn/deploy/lager</code></pre>
<p><strong>2. Legg programmet <code>ekorn</code> for Linux i mappa.</strong> Ferdige nedlastinger kommer med neste utgivelse, og da henter skriptet det selv. Til da bygger du det ({a(u("download"), "Kom i gang")}) og kopierer <code>target/release/ekorn</code> hit.</p>
<p><strong>3. Kjør oppsettet.</strong> Én linje: adressene, hvor mye av disken lagringen kan bruke, navnet folk ser, hvem som driver og hvordan du nås, og plassen per selskap i MB. <code>KOPI_TIL</code> er der sikkerhetskopien skal ligge.</p>
<pre {pre}><code>KOPI_TIL=bruker@annen-maskin:ekorn-lager \\
  ./sett-opp.sh s3.dittdomene.no admin.dittdomene.no 100G \\
  aapent "Hos Ola" "Ola, ola@example.no" 200</code></pre>
<p>Skriptet lager hemmelighetene, starter lagringen med https, tar den første sikkerhetskopien og setter opp en ny hver natt. Det kan kjøres på nytt uten å endre noe. Til slutt skriver det adressene og et admin-token. Tokenet gir full tilgang til tjeneren: ikke send det til noen.</p>
<p><strong>4. Prøv selv.</strong> I {NAME}: «Lagring», «En invitasjon», og lim inn <code>https://s3.dittdomene.no</code>. {NAME} viser hvem stedet er og hvor det ligger, og prøver det med en gang.</p>
<p><strong>5. Del adressen.</strong> Alle med {NAME} kan bli med på samme måte. Ingen konto, og ingenting om selskapet sendes.</p>
<p class="fine">Vil du bare ha med venner, sløyfer du <code>aapent</code> og det som kommer etter. Da lager du en invitasjon til hver venn i vinduet: «Lagring», «Driv et lagringssted for venner …».</p>
</div></section>
<section class="more"><h2>Sikkerhetskopien</h2>{facts([
    ("Hver natt", "Skriptet <code>kopi.sh</code> kopierer alt til stedet du oppga, og skriver en linje med tidspunkt i <code>kopi.log</code>, også når det mislykkes."),
    ("Folk ser datoen", f"Stedet oppgir når det sist tok sikkerhetskopi. {NAME} viser datoen når noen legger til stedet, og årskontrollen sier fra hvis den mangler eller er eldre enn 35 dager."),
    ("Hente tilbake", "På en ny maskin: <code>./hent-tilbake.sh</code> med stedet sikkerhetskopien ligger, og så oppsettet på nytt med de samme adressene."),
    ("Hold den for deg selv", "Sikkerhetskopien har hemmelighetene til tjeneren. Det folk har lagret, er kryptert fra før."),
])}</section>
<section class="more"><h2>Grenser og logger</h2>{facts([
    ("Plassen er liten", "Hvert selskap får plassen du valgte, 200 MB om du ikke sier noe annet. Det holder til mange år."),
    ("Grenser mot misbruk", "Tre nye plasser per adresse per døgn, 200 i alt per døgn og 2000 i alt på tjeneren. Du kan endre tallene."),
    ("Tilgangsloggen", "En linje per forespørsel: tidspunkt, hvilken plass, og om det ble skrevet eller lest. Aldri adressen til den som spurte, og aldri innholdet."),
    ("Loggene fyller ikke disken", "De holdes til fem filer på 10 MB per tjeneste."),
])}</section>
<section class="more"><h2>Slik det står nå</h2><div>
<p>Påmeldingen, invitasjonene, sikkerhetskopien og gjenopprettingen er prøvd mot en ekte lagringstjener på en utviklermaskin. Skriptene er ikke kjørt på en leid tjener med Docker ennå, så regn med å måtte rette noe første gang, og si fra om det du finner på {a(REPO + "/issues", "GitHub")}.</p>
<p>Lagringen bak er {a("https://garagehq.deuxfleurs.fr", "Garage")}, en åpen S3-tjener laget for små oppsett. Alt i detalj, også hvordan du stenger ute en som slutter: {drift}.</p>
</div></section>""" + closing()


# ---- Personvern ---------------------------------------------------------------

META[("no", "private")] = (f"Regnskap på din egen maskin: hva som blir hos deg | {NAME}",
                           "Regnskapet ligger i en mappe på maskinen din, og appen kontakter ingen før du ber om det. Fødselsnummer skrives aldri i regnskapet, protokollen eller loggen. Og hva som skjer når du sender inn eller lager kopier.",
                           "Alt blir hos deg")


def private():
    return page_head("Alt blir hos deg", "Regnskapet ditt er en mappe på maskinen din. Appen har ingen konto, og kontakter ingen før du ber om det.", "private", "Ekornet ved en bærbar med et skjold på skjermen, persiennen er trukket for og en låst eske står på hylla") + f"""
{job("«Når det gjelder min egen formue, vil jeg at regnskapet og fødselsnummeret mitt blir hos meg.»")}
<section class="entry antler">
  <div class="entry-text">
    <h2>Hva som ligger hvor</h2>
    <p>Bankfila, regnskapet, bilagene, protokollen og loggen ligger i mappa du valgte. {NET_NO}</p>
  </div>
  {where_panel()}
</section>
<section class="more"><h2>Fødselsnummeret</h2>{facts([
    ("Bare der det må stå", "Fødselsnummer står i <code>selskap.yaml</code>, i tallgrunnlaget <code>&lt;år&gt;/config.yaml</code> og i filene til aksjonærregisteret. Aksjonærregisteroppgaven krever det."),
    ("Aldri i resten", "Det skrives ikke i regnskapet, protokollen, loggen eller gjennomgangen til regnskapsføreren."),
    ("Holdt utenfor git", "Bruker du git, holder <code>.gitignore</code> fra <code>ekorn start</code> de sensitive filene, bilagene og bankfila ute."),
    ("Bilag sjekkes", "En fil som inneholder et fødselsnummer fra <code>selskap.yaml</code>, legges ikke ved som bilag."),
])}</section>
<section class="more"><h2>Når noe forlater maskinen</h2>{facts([
    ("Når du sender inn fra appen", f"Filene går rett fra maskinen din til Skatteetaten og Altinn, gjennom Maskinporten. Aksjonærregisteroppgaven må ha fødselsnummer, så det sendes dit. Nøkkelen for Maskinporten ligger i <code>~/.config/ekorn/</code>, aldri i regnskapsmappa. {a(u('send'), 'Sende inn')}."),
    ("Når du sender med Wenche", "Bruker du den hostede utgaven av Wenche, laster du opp <code>config.yaml</code>, som inneholder fødselsnummer. Kjører du Wenche lokalt, forlater det ikke maskinen før innsendingen."),
    ("Når noen ser over", "Gjennomgangsfila er laget for å deles, og inneholder ikke fødselsnummer. Den inneholder regnskapstallene."),
    ("Når du lager kopier", f"Hver kopi er kryptert med {a('https://age-encryption.org', 'age')} og nøkkelen din før den forlater maskinen. Lagringsstedet ser bare krypterte filer, med organisasjonsnummer og årstall i filnavnet. Steder utenfor EØS, Storbritannia og Sveits avvises. {g('sikkerhetskopi', 'Om kopiene')}."),
    ("Når du søker opp selskapet", "Skjemaet for selskapet kan søke i Brønnøysundregistrenes åpne register og fylle inn navn, adresse, stiftelsesdato, aksjekapital og leder. Registeret får det du skriver i søkefeltet, og ikke noe annet. Elleve siffer sendes aldri: det kan være et fødselsnummer."),
    ("Når du bruker et åpent lagringssted", "Ekorn spør stedet hvem det er, og ber om en plass. Stedet får ikke vite noe om selskapet, og du trenger ingen konto. Det ser adressen forespørselen kom fra, og senere de krypterte kopiene."),
    ("Når du slår opp lovtekst", "<code>ekorn lov</code> henter Lovdatas åpne data og legger dem i mappa. Lovdata får en forespørsel om fila, ikke noe om selskapet."),
    ("Hvis du bruker en AI-assistent", "Da leser assistenten det du lar den lese, og det går til leverandøren av den. Appen trenger ingen assistent."),
])}</section>
<section class="more"><h2>Nøkkelen er ditt ansvar</h2><div><p>Kopiene kan bare leses med nøkkelen fra <code>ekorn ny-nokkel</code>. Mister du både maskinen og nøkkelen, kan ingen lese kopiene, heller ikke vi. Skriv ut gjenopprettingsarket (<code>ekorn lager gjenopprettingsark</code>), legg det et trygt sted, og legg det aldri sammen med kopiene. I vinduet kan du også kopiere nøkkelen til passordbehandleren din: utklippstavla tømmes etter ett minutt. På Linux legger appen i tillegg en kopi i maskinens egen nøkkelring, som redder en slettet nøkkelfil, men ikke en tapt maskin.</p>
<p>Dette nettstedet setter ingen informasjonskapsler og har ingen sporing.</p></div></section>""" + closing()


# ---- Grenser og ansvar ------------------------------------------------------

META[("no", "limits")] = (f"Grenser og ansvar: hva {NAME} ikke gjør",
                          f"{NAME} er et hjelpeverktøy, ikke en regnskapsfører. Den fører bare passive holdingselskaper, sender bare når du har bekreftet, og du har ansvaret for det du leverer.",
                          "Grenser og ansvar")


def limits():
    return page_head("Grenser og ansvar", f"Det {NAME} ikke gjør, sagt like tydelig som det den gjør.") + f"""
<section class="more"><h2>Tre ting først</h2>{facts([
    ("Den er ikke en regnskapsfører", "Den er et hjelpeverktøy for bokføring og dokumenter. Den er ikke regnskapsfører, revisor eller juridisk rådgiver, og ingen har faglig ansvar for det den lager."),
    ("Den sender bare når du har bekreftet", f"Årsregnskap, skattemelding og aksjonærregisteroppgave sendes fra appen når du har sett hva som sendes og bekreftet. Årsregnskapet og skattemeldingen fullfører du i Altinn med BankID. Innsendingen er ny: prøv testmiljøet først. {a(u('send'), 'Sende inn')}."),
    ("Bare passive holdingselskaper", f"Ansatte, salg, mva, lån i banken, lån til eier og andre eiendeler enn aksjer og bank er utenfor. {a(u('check'), 'Ta sjekken')}."),
])}</section>
<section class="more"><h2>Ansvaret er ditt</h2><div>
<p><strong>All bruk skjer på eget ansvar.</strong> Du har selv det fulle ansvaret for at det du sender inn til myndighetene, er korrekt og fullstendig. Verktøyet kan ta feil: en transaksjon kan bli ført feil, modellen kan passe dårlig for nettopp ditt selskap, eller en regel kan ha endret seg.</p>
<ul>
<li><strong>Kontroller alle tall og dokumenter</strong> før du sender noe inn.</li>
<li><strong>La en regnskapsfører eller revisor se over det første året</strong>, særlig skatteberegningen. Da har du en kontrollert mal for årene etter.</li>
<li><strong>Sørg for at selskapet faktisk passer modellen.</strong></li>
<li><strong>Du, ikke verktøyet, er ansvarlig</strong> overfor Skatteetaten, Brønnøysundregistrene og andre.</li>
</ul></div></section>
<section class="more"><h2>Det appen ikke gjør ennå</h2><div>{status_table()}
<ul style="margin-top:1.4rem">
<li>Den sender ikke klage på en skjønnsfastsatt skattemelding. Bruk Wenche eller Altinn.</li>
<li>Aksjenoten som kreves når selskapet eier «andre aksjer», er en kort standardnote (kostpris og bokført verdi), som Wenches. Vil du ha mer i noten, send med Wenche.</li>
<li>Den setter ikke opp systembrukeren i Altinn som skattemeldingen trenger. Wenche har kommandoer for det.</li>
<li>Innsendingen er prøvd mot opptak av svar fra tjenestene. Prøv den mot testmiljøet før den ekte innsendingen.</li>
<li>Knappene i vinduet er ikke dekket av automatiske tester. Logikken bak dem er det.</li>
</ul></div></section>
<section class="more"><h2>Det ingen vet ennå</h2><div>
<p>Bokføringsloven er endret med virkning fra 2027 og 2030. Fra 2030 skal bokføring skje i et elektronisk regnskapssystem, og om en mappe med tekstfiler, en modell og en lås oppfyller den definisjonen, er ikke avklart. Det må avklares med regnskapsfører før regnskapsåret 2030. {g("saf-t", "Mer om lovendringene")}.</p>
<p>Låsen gjør endringer synlige og beviselige. Den hindrer deg ikke i å slette både mappa og kopiene.</p></div></section>
<section class="more"><h2>Om guiden på dette nettstedet</h2><div>
<p>{a(u("guide"), "Regnskapsguiden")} forklarer regler slik prosjektet har forstått dem. Paragrafene den viser til, er slått opp i Lovdatas åpne data {LOOKED_UP}. Det er ikke rådgivning, lover endres, og der guiden sier «avklar med regnskapsfører», mener den det.</p>
<p>Verktøyet leveres «som det er», uten noen form for garanti. {a(u("terms"), "Vilkår")}.</p></div></section>""" + closing()


# ---- Takk til ---------------------------------------------------------------

META[("no", "credits")] = (f"Takk til: prosjektene {NAME} bygger på",
                           f"{NAME} bygger på ideer og MIT-lisensiert kode fra olefredrik/Bodil og Wenche, og på åpne data og skjemaer fra Lovdata, Skatteetaten og Brønnøysundregistrene.",
                           "Takk til")


def credits():
    projects = [
        (a(UPSTREAM, "olefredrik/Bodil"), "Ole Fredrik Lie", "Den opprinnelige malen for bokføring av passive holdingselskaper: den låste modellen, arbeidsflyten og dokumentasjonen dette prosjektet vokste ut av", "MIT"),
        (a(WENCHE, "Wenche"), "Ole Fredrik Lie", "Innsending til myndighetene. Koden som lager årsregnskapet (RR-0002), aksjonærregisteroppgaven (RF-1086), skatteberegningen, næringsspesifikasjonen og skattemeldingen, er portet derfra til Rust", "MIT"),
    ]
    data = [
        ("Skjemaer og kodelister for skattemeldingen, RF-1086 og SAF-T", "Skatteetaten", "Filene valideres mot dem", "Apache 2.0 (skattemeldingen), se <code>LISENSER/</code>"),
        (a("https://lovdata.no", "Lovdatas åpne data"), "Lovdata", "Lovtekstene guiden viser til", "Åpne data"),
        (a("https://age-encryption.org", "age"), "Filippo Valsorda med flere", "Kryptering av sikkerhetskopien", "Se prosjektet"),
        ("Schibsted Grotesk", "Schibsted", "Skriften på dette nettstedet", "SIL Open Font License"),
        ("Rust, GTK 4 og libadwaita", "Prosjektene bak dem", "Språket og grensesnittet appen er bygget med", "Se hvert prosjekt"),
    ]
    return page_head("Takk til", f"{NAME} er et eget prosjekt. Det står på skuldrene til to andre, og sier det tydelig.") + f"""
<section class="more wide"><h2>Prosjektene det bygger på</h2>{table(["Prosjekt", "Av", "Hva det har gitt", "Lisens"], projects)}
<p class="fine table-note">Begge er utgitt under MIT-lisensen. Lisensteksten for koden som er portet fra Wenche, ligger i {a(REPO + "/tree/main/LISENSER", "LISENSER/")} i kildekoden, og opphavsretten til det opprinnelige arbeidet står i {a(REPO + "/blob/main/LICENSE", "LICENSE")}.</p></section>
<section class="more"><h2>Hva som er nytt her</h2>{facts([
    ("En app som ikke trenger en AI", "Den opprinnelige malen førte regnskapet gjennom en AI-assistent. Her stiller en veiviser spørsmålene, og en modell i Rust regner."),
    ("Kontroller", "Hvert tall kontrolleres mot bokføringsmodellen, og filene valideres mot myndighetenes skjemaer."),
    ("Bilag, logg, lås og kryptert kopi", "Det som trengs for å kunne legge fram året fem år senere."),
])}</section>
<section class="more wide"><h2>Data, skjemaer og verktøy</h2>{table(["Hva", "Av", "Brukt til", "Lisens"], data)}</section>
<section class="more"><h2>Tegningene</h2><div><p>Ekornet og rommene er laget for dette prosjektet med en bildegenerator, i samme stil og med samme farger som søsterprosjektet <a href="https://github.com/mmichelli/elg">Elg</a>. Nettstedets oppsett og stilark er hentet derfra.</p></div></section>""" + closing()


# ---- Vilkår -----------------------------------------------------------------

META[("no", "terms")] = (f"Vilkår | {NAME}", f"{NAME}s vilkår med vanlige ord: MIT-lisensen, ingen garanti, ditt ansvar for det du sender inn, og dataene dine.", "Vilkår")


def terms():
    return page_head("Vilkår", "Med vanlige ord. Lisensteksten er den som gjelder.") + f"""
<section class="more"><h2>Lisensen</h2><div><p>{NAME} er utgitt under {a(REPO + "/blob/main/LICENSE", "MIT-lisensen")}. Du kan fritt bruke, endre og dele koden. Koden som er portet fra Wenche, og skjemaene fra Skatteetaten, har egne lisenser i {a(REPO + "/tree/main/LISENSER", "LISENSER/")}.</p></div></section>
<section class="more"><h2>Ingen garanti</h2><div><p>Programvaren leveres «som den er», uten garanti av noe slag og uten ansvar for utfallet av bruken. Det gjelder også tekstene på dette nettstedet: guiden er ikke regnskapsmessig, skattemessig eller juridisk rådgivning.</p></div></section>
<section class="more"><h2>Ditt ansvar</h2><div><p>Du er ansvarlig for regnskapet til selskapet ditt og for det du sender inn til myndighetene. Kontroller alt før innsending. {a(u("limits"), "Grenser og ansvar")}.</p></div></section>
<section class="more"><h2>Dataene dine</h2><div><p>Appen lagrer alt i mappa du velger, og kontakter ingen før du ber om det: når du sender inn, lager kopier på lagringsstedene dine eller henter lovtekst. Vi har ingen tjeneste, ingen konto og ingen kopi av noe. {a(u("private"), "Personvern")}.</p></div></section>
<section class="more"><h2>Andre tjenester</h2><div><p>Maskinporten, Altinn, Skatteetaten, Lovdata, lagringsstedene du velger, Wenche, banken din og en eventuell AI-assistent er andres tjenester med egne vilkår.</p></div></section>""" + closing()


# ---- Alternativene ----------------------------------------------------------

META[("no", "alt")] = (f"{NAME} og alternativene: regnskapsfører, regnskapsprogram eller selv",
                       f"En ærlig sammenligning for et passivt holdingselskap: regnskapsfører, vanlige regnskapsprogrammer, hostede tjenester for holdingselskaper, og {NAME}. Hva hver er best på.",
                       f"{NAME} og alternativene")


def alt():
    head = ["Jobben", NAME, "Hostet tjeneste for holdingselskaper", "Vanlig regnskapsprogram", "Regnskapsfører"]
    body = [
        ("Få de tre innsendingene levert", "Lager filene, teller dagene og sender, etter et engangsoppsett hos Maskinporten", "Ett produkt som også sender", "Sender selv", "Gjør alt"),
        ("Slippe å lære bokføring", "Vanlige spørsmål, låst modell", "Varierer", "Du må vite hvilken konto", "Gjør det for deg"),
        ("Være trygg på at det er riktig", "Kontroller, stopper heller enn å gjette, fil til gjennomgang. Ingen har ansvar", "Avhenger av tjenesten", "Modent, med kundestøtte", "Faglig ansvar"),
        ("Betale i forhold til arbeidet", "Gratis, ingen abonnement", "Ofte gratis eller betaling per innsending", "Løpende abonnement", "Honorar"),
        ("Ha tallene hos deg selv", "Lokalt, ingen konto. Krypterte kopier der du velger", "I skyen", "I skyen", "Hos regnskapsføreren"),
        ("Bruke det i dag, uten å bygge noe", "Ikke ennå: bygges fra kildekoden. Ferdige nedlastinger kommer med neste utgivelse", "Ja", "Ja", "Ja"),
    ]
    return page_head(f"{NAME} og alternativene", "Du har fire veier. Alle kan være riktige, og denne siden prøver å si når.", "guide", "Ekornet leser i en oppslått bok, med en stabel bøker og en liten ugle ved siden av") + f"""
<section class="more wide"><h2>Hvem som er best på hva</h2>{table(head, body)}
<p class="fine table-note">Vi oppgir ikke priser for andre: de endrer seg, og vi har ikke kunnet kontrollere dem. Sjekk hos hver leverandør. Tabellen beskriver typer av løsninger, ikke enkeltprodukter.</p></section>
<section class="more"><h2>Velg noe annet når</h2>{facts([
    ("Du vil ha én knapp som leverer", f"Da er et produkt som sender inn uten eget oppsett, enklere. {NAME} trenger et engangsoppsett hos Maskinporten, og du signerer i Altinn."),
    ("Et gebyr allerede løper", "Bruk veien som leverer i dag. Prøv noe nytt neste år, i februar."),
    ("Året ikke er et vanlig år", "Salg av utenlandske aksjer, kapitalendringer, lån til eier: bruk regnskapsfører."),
    ("Du vil ha noen å holde ansvarlig", "Det er det en regnskapsfører selger, og det er verdt noe."),
])}</section>
<section class="more"><h2>Velg {NAME} når</h2>{facts([
    ("Tallene skal bli hos deg", "Ingen konto, og ingen leverandør som kan endre prisen eller forsvinne med dataene. Kopiene ligger kryptert der du selv velger."),
    ("Du vil forstå det du signerer", "Hvert valg er forklart, hver regel er vist, og alt som ble gjort, står i en logg."),
    ("Du vil betale for en time, ikke et år", f"Før selv, og la en regnskapsfører {a(u('review'), 'se over fila')}."),
    ("Du er komfortabel med en terminal", "I dag må du bygge fra kildekoden. Det er den ærlige terskelen."),
])}</section>
<section class="more"><h2>Søsken, ikke konkurrenter</h2><div><p>{a(WENCHE, "Wenche")} kan sende inn det {NAME} fører, og innsendingen i {NAME} er portet derfra. {a(UPSTREAM, "olefredrik/Bodil")} er malen dette prosjektet vokste ut av. {a(u("credits"), "Takk til")}.</p></div></section>""" + closing()


# ---- For regnskapsføreren ---------------------------------------------------

META[("no", "accountant")] = (f"For regnskapsføreren: hva gjennomgangsfila fra {NAME} inneholder",
                              f"En kunde har ført holdingselskapet sitt med {NAME} og bedt deg se over. Hva verktøyet gjør, hva fila inneholder, og hva du særlig bør kontrollere.",
                              "For regnskapsføreren")


def accountant():
    return page_head("For regnskapsføreren", f"En kunde har ført holdingselskapet sitt med {NAME} og bedt deg se over. Dette er hva du har fått, og hva verktøyet ikke gjør.", "accountant", "En ugle med briller holder en sjekkliste, ekornet sitter ved skrivebordet ved siden av") + f"""
<section class="more"><h2>Kort om verktøyet</h2>{facts([
    ("En låst modell", f"Regnskapet føres fra bankens CSV etter en fast liste med hendelser. Det finnes ingen fri kontering. {g('bokforingsmodellen', 'Hele modellen')}."),
    ("Eieren svarer, modellen regner", "Det modellen ikke kan avgjøre, spør en veiviser eieren om. Svarene er lagret og står i fila du har fått."),
    ("Ingen språkmodell fører", "Tallene er regnet av et program, og kontrollert mot modellen."),
])}</section>
<section class="more"><h2>Hva fila inneholder</h2>{facts([
    ("Eierens svar", "Hva eieren svarte, linje for linje, og hvilke svar som strider mot bankteksten."),
    ("Det reglene avgjorde", "Hver transaksjon som ble ført uten spørsmål, og regelen som avgjorde det."),
    ("Transaksjonene og åpningsbalansen", "Alle linjene fra banken, og tallene året åpner med."),
    ("Skatteberegningen", "Steg for steg: resultat, fritaksmetoden med treprosentregelen, fremført underskudd, skatt."),
    ("Bilagene", "Hva året krever, hva som er lagt ved, og hva som mangler."),
    ("Kontrollene", "Hva som ble kontrollert, og utfallet."),
])}<p class="fine" style="grid-column:2">Fila inneholder ikke fødselsnummer.</p></section>
<section class="more"><h2>Det du særlig bør se på</h2><div><ul>
<li><strong>Åpningsbalansen og fremførbart underskudd.</strong> Det første året er de tastet inn av eieren.</li>
<li><strong>Utbetalinger til eier.</strong> Om det eieren kalte nedbetaling av lån eller vedtatt utbytte, faktisk var det, og om vedtaket finnes.</li>
<li><strong>Betalinger til det offentlige.</strong> Verktøyet trekker fra alle driftskostnader, og merker skatt, gebyr og mulkt for deg fordi de ikke alltid gir fradrag.</li>
<li><strong>Eierandelene.</strong> De styrer klassifiseringen i balansen og om treprosentregelen gjelder.</li>
<li><strong>Formuesverdien av aksjene.</strong> Den er oppgitt av eieren fra RF-1088.</li>
<li><strong>Notene.</strong> Sendes årsregnskapet fra {NAME}, fylles det skjemaet har felt for, som antall årsverk. Eier selskapet «andre aksjer», lages aksjenoten og sendes som vedlegg, som hos Wenche.</li>
</ul></div></section>
<section class="more"><h2>Finner du en feil</h2><div><p>Eieren retter grunnlaget, altså bankfila eller svaret, og kjører veiviseren på nytt. Regnskapet redigeres ikke for hånd: kontrollen oppdager det. Er året utenfor modellen, stopper verktøyet, og da er fila ment som grunnlag for at du fører året selv.</p>
<p>Verktøyet skriver også hovedboken som SAF-T Financial, hvis du vil lese den inn i ditt eget system.</p></div></section>""" + closing()


# ---- Entry pages: the situations people arrive from -------------------------

def entry(page, title, desc, headline, h1, lede, pic, alt, quote, blocks, does, ask=None, read=()):
    META[("no", page)] = (title, desc, headline)

    def make():
        out = page_head(h1, lede, pic, alt) + job(quote)
        for i, (h, items) in enumerate(blocks):
            out += section(h, facts(items) if isinstance(items, list) else f"<div>{items}</div>")
        out += f'<section class="more"><h2>Det {NAME} gjør med dette</h2><div><div class="note-box does"><ul>{"".join(f"<li>{d}</li>" for d in does)}</ul></div>'
        if ask:
            out += f'<div class="note-box warn"><h3>Avklar med regnskapsfører</h3><ul>{"".join(f"<li>{x}</li>" for x in ask)}</ul></div>'
        out += "</div></section>"
        if read:
            out += section("Les videre i guiden", '<ul class="rows">' + "".join(f'<li><h3>{g(s, t)}</h3><p>{d}</p><p class="row-note"></p></li>' for s, t, d in read) + "</ul>", wide=True)
        return out + closing()
    return make


first = entry(
    "first", "Første år med holdingselskap: hva må leveres, og når?",
    "Du har stiftet et holdingselskap og lurer på hva du har påtatt deg. Her står det hva selskapet må levere det første året, hvilke tall du trenger fra stiftelsen, og hvorfor det lønner seg å begynne i februar.",
    "Første år med holdingselskap",
    "Første år med holdingselskap", "Et holdingselskap er et aksjeselskap som alle andre, og det har regnskapsplikt og bokføringsplikt selv om det knapt skjer noe i det.",
    "how", "Ekornet peker på en liste med sju punkter på veggen",
    "«Jeg stiftet et holdingselskap fordi noen sa jeg burde. Hva har jeg egentlig sagt ja til?»",
    [("Hva du har sagt ja til", [
        ("Du skal føre regnskap", "Hver krone som går inn på eller ut av kontoen, skal bokføres og kunne dokumenteres, og det gjelder bankgebyrene like fullt som utbyttet."),
        ("Du har fire datoer i året", "Aksjonærregisteroppgaven, skattemeldingen, generalforsamlingen og årsregnskapet har hver sin frist. De tre innsendingene bygger på det samme regnskapet, så når det er ført, er det meste av arbeidet gjort."),
        ("Du skal ta vare på det i fem år", "Regnskapet, spesifikasjonene og bilagene skal oppbevares i fem år etter regnskapsårets slutt (bokføringsloven § 13), slik at du kan legge dem fram hvis noen spør."),
     ]),
     ("Det du trenger det første året", [
        ("Tallene fra stiftelsen", "Du trenger aksjekapitalen, hva som ble skutt inn da selskapet ble stiftet (penger eller aksjer), og kostprisen på hver aksjepost selskapet eier."),
        ("Åpningsbalansen", "Har selskapet eksistert en stund før du begynner å føre det selv, trenger du balansen per 31.12 året før og det fremførbare underskuddet. Tar du over etter en regnskapsfører, er det nettopp disse tallene du skal be om."),
        ("Bankfila", "Du laster ned alle transaksjonene fra 1. januar (eller fra stiftelsen) til 31. desember som en CSV-fil fra nettbanken."),
     ]),
     ("Begynn i februar", [
        ("Februar er bedre enn juli", "Ingen er gode til noe de gjør én gang i året, og aller minst to uker før fristen. Årsoppgaven fra banken kommer i januar, og fra da av har du det du trenger for å føre året i ro."),
        ("Formuesverdien kommer senere", "Skattemeldingen trenger formuesverdien av aksjene, og den står i RF-1088 fra selskapene du eier i. Regnskapet kan du føre lenge før den kommer."),
        ("La noen se over det første året", f"Det første året er det året en regnskapsfører har mest å tilføre, fordi et kontrollert år blir malen for alle de neste. {a(u('review'), 'Slik gjør du det med én fil')}."),
     ])],
    ["<code>ekorn start</code> lager <code>selskap.yaml</code>, og fila forklarer hvert felt, også innskudd av aksjer ved stiftelsen.",
     "Det første året spør veiviseren om fremførbart underskudd og fjorårets tall, og den kontrollerer at aksjene summerer seg til aksjekapitalen.",
     "Hver gang du åpner den, viser den de fire datoene og hvor mange dager som gjenstår til hver av dem."],
    ["Åpningsbalansen når selskapet har historikk du ikke selv har ført.",
     "Et første regnskapsår som er kortere eller lengre enn et kalenderår. Det er ikke et år du bør føre med {N} uten at en regnskapsfører har sett på det.",
     "Om selskapet har valgt bort revisjon. Det avgjøres ved stiftelsen eller av generalforsamlingen (aksjeloven § 7-6)."],
    [("aret-steg-for-steg", "Året, steg for steg", "Rekkefølgen arbeidet må gjøres i."), ("tre-innsendinger-og-frister", "Tre innsendinger og fire frister", "Hva som skal til hvem, og når."),
     ("sporsmal-til-regnskapsforer", "Hva du bør spørre en regnskapsfører om", "Særlig første år.")])

needacc = entry(
    "needacc", "Må et holdingselskap ha regnskapsfører? Og revisor?",
    "Loven krever ikke at et aksjeselskap bruker ekstern regnskapsfører. Styret har ansvaret uansett. Når du likevel bør bruke en, og hva en gjennomgang på én time dekker.",
    "Må jeg ha regnskapsfører?",
    "Må jeg ha regnskapsfører?", "Nei, loven krever det ikke. Men ansvaret er styrets uansett hvem som fører, og det finnes år der du bør bruke en.",
    "accountant", "Ekornet og en ugle med briller ved skrivebordet, uglen holder en sjekkliste",
    "«Tjue linjer i banken i året. Trenger jeg virkelig å betale noen for dette?»",
    [("Hva loven sier", [
        ("Ingen plikt til ekstern regnskapsfører", "Vi har ikke funnet noen regel som pålegger et aksjeselskap å bruke regnskapsfører. Plikten er å føre regnskap, ikke å kjøpe det."),
        ("Styret har ansvaret", "Styret skal holde seg orientert om selskapets økonomiske stilling og påse at regnskap og formuesforvaltning er gjenstand for betryggende kontroll (aksjeloven § 6-12). Det gjelder også når du er hele styret."),
        ("Alle i styret signerer", "Årsregnskapet skal signeres av samtlige styremedlemmer (regnskapsloven § 3-5)."),
     ]),
     ("Og revisor?", [
        ("Kan velges bort", "Generalforsamlingen kan beslutte at årsregnskapet ikke skal revideres når selskapet er under terskler for driftsinntekter, balansesum og ansatte (aksjeloven § 7-6). Stifterne kan gjøre det samme i stiftelsesdokumentet."),
        ("Tersklene står i forskrift", "Beløpene er fastsatt i forskrift, og vi har ikke slått dem opp. Et morselskap må oppfylle vilkårene for konsernet sett som en enhet."),
        ("Må registreres", "Beslutningen får ikke virkning før den er registrert i Foretaksregisteret."),
     ]),
     ("Bruk regnskapsfører likevel når", [
        ("Det er første år", "Da får du en kontrollert mal for årene etter. Det er det viktigste rådet på hele dette nettstedet."),
        ("Året er utenfor modellen", "Lån til eier, lån i banken, kapitalendringer, utenlandske aksjer eller andre eiendeler enn aksjer og bank."),
        ("Du har solgt en aksjepost", f"{NAME} fører salget, men gevinstberegning og fritaksmetodens unntak er verdt et blikk fra noen som kan det."),
        ("Du ikke vil bære det alene", "En regnskapsfører har faglig ansvar. Det har ikke et verktøy."),
     ])],
    ["Fører året fra bankfila, så det du kjøper av en regnskapsfører, kan være en gjennomgang og ikke hele året.",
     f"Lager én fil med alt som trengs for å se over. {a(u('review'), 'Om gjennomgangen')}.",
     "Stopper når året er utenfor det den kan, og sier at en regnskapsfører må føre det."],
    ["Om selskapet ditt oppfyller vilkårene for å velge bort revisjon.",
     "Hva en gjennomgang bør koste. Vi oppgir ingen priser: spør to."],
    [("sporsmal-til-regnskapsforer", "Hva du bør spørre en regnskapsfører om", "En liste du kan ta med."), ("bokforingsmodellen", "Hva som føres, linje for linje", "Så du vet hva som er gjort.")])

deadline = entry(
    "deadline", "Fristen nærmer seg: årsregnskap, skattemelding, aksjonærregisteroppgave",
    "Har du en frist om få uker, eller har du fått brev om forsinkelsesgebyr eller tvangsmulkt? Da leverer du først, for gebyret løper til du har levert. Her står det hva brevene betyr, hvor du finner beløpene, og når du bør velge en annen vei enn Ekorn.",
    "Fristen nærmer seg",
    "Fristen nærmer seg", "Lever først, og la alt annet vente til etterpå. Har du fått brev om gebyr eller mulkt, er det fordi noe mangler, og beløpet vokser helt til du har levert det.",
    "deadline", "Ekornet peker på en kalender der én dag er ringet inn, med et timeglass på skrivebordet",
    "«Jeg bare må få levert dette før fristen.»",
    [("De fire datoene", f"<div>{deadlines_panel()}</div>"),
     ("Har du fått et brev?", [
        ("Fra Regnskapsregisteret: forsinkelsesgebyr", "Dette brevet gjelder årsregnskapet, og det første du gjør, er å <strong>sende årsregnskapet</strong>. Er det ikke sendt før 1. august året etter regnskapsåret, løper gebyret til innsendingsplikten er oppfylt, men ikke i mer enn 26 uker (regnskapsloven § 8-3). Den dagen årsregnskapet er levert, slutter gebyret å vokse."),
        ("Fra Skatteetaten: tvangsmulkt", "Dette brevet gjelder skattemeldingen eller aksjonærregisteroppgaven, og også her begynner du med å <strong>levere det som mangler</strong>. Tvangsmulkten løper for hver dag og finnes for å få opplysningene levert (skatteforvaltningsloven § 14-1), så den slutter å vokse når du har levert. Samlet kan den ikke overstige 50 ganger rettsgebyret."),
        ("Betal gebyret i tide", "Blir forsinkelsesgebyret ikke betalt innen tre uker etter påkrav, svarer styremedlemmene solidarisk for det (§ 8-3 andre ledd). Er du hele styret, betyr det at kravet kan rettes mot deg personlig."),
        ("Deretter kan du søke om å slippe", "Regnskapsregisteret kan helt eller delvis ettergi gebyret når forsinkelsen skyldes forhold utenfor selskapets kontroll, eller når særlige rimelighetsgrunner tilsier det (§ 8-3 tredje ledd). Skatteetaten kan redusere eller frafalle påløpt mulkt av særlige grunner som forelå da den ble ilagt (§ 14-1 tredje ledd). Rekkefølgen er likevel den samme: du leverer først og søker etterpå."),
        ("Hva gjør jeg i dag?", "Skriv <code>ekorn brev gebyr</code> eller <code>ekorn brev tvangsmulkt</code>, så forklarer {N} hva brevet betyr, hvilke år i mappa som ikke er levert, og hva som er neste steg for hvert av dem."),
        ("Beløpene og hvordan du søker", f"Satsene, og hvordan du søker, står hos {a('https://www.brreg.no/', 'Brønnøysundregistrene på brreg.no')} (forsinkelsesgebyr) og {a('https://www.skatteetaten.no/', 'Skatteetaten på skatteetaten.no')} (tvangsmulkt). Beløpene endres fra år til år, så det er der du skal lese dem og ikke her."),
     ]),
     ("Rekkefølgen når det haster", [
        ("1. Regnskapet", "Alle tre innsendingene bygger på regnskapet, så før det er ført, har du ingenting å levere."),
        ("2. Den nærmeste innsendingen", "Aksjonærregisteroppgaven trenger aksjonærene og det utbyttet som er utbetalt. Skattemeldingen trenger i tillegg formuesverdien av aksjene."),
        ("3. Generalforsamlingen", "Årsregnskapet kan ikke sendes før generalforsamlingen har fastsatt det, og det skal skje innen seks måneder etter årets slutt (aksjeloven § 5-5, regnskapsloven § 3-1)."),
     ])],
    ["Hver gang du åpner {N}, viser den hvilken frist som kommer først, og hva som mangler før du kan levere til den.",
     "Et vanlig år krever få svar av deg, så lenge bankfila og tallene fra i fjor ligger klare.",
     f"{NAME} sender de tre innsendingene fra appen. Første gang trenger selskapet likevel et oppsett hos Maskinporten, og godkjenningene kan ta lengre tid enn du har. Er oppsettet ikke klart, bør du bruke den veien som får levert i dag. {a(u('send'), 'Sende inn')}."],
    ["En søknad om ettergivelse av gebyr eller mulkt.", "Hva du bør gjøre når det mangler innsendinger for flere år."],
    [("tre-innsendinger-og-frister", "Tre innsendinger og fire frister", "Hva, til hvem, og når."), ("aret-steg-for-steg", "Året, steg for steg", "Så det ikke haster neste år.")])

received = entry(
    "received", "Utbytte fra datterselskap til holdingselskap: fritaksmetoden og 3 %",
    "Holdingselskapet har mottatt utbytte. Hva fritaksmetoden betyr, når tre prosent likevel er skattepliktig, og hvorfor eierandelen over 90 prosent avgjør.",
    "Selskapet har fått utbytte",
    "Selskapet har fått utbytte", "Utbytte til et aksjeselskap er i hovedsak skattefritt. Det er grunnen til at holdingselskaper finnes. Men tre prosent av det er ofte skattepliktig likevel.",
    "dividend", "Ekornet ved et skrivebord med tre stabler mynter og en liste",
    "«Det kom utbytte inn på selskapets konto. Blir det skatt av det?»",
    [("Hovedregelen", [
        ("Fritaksmetoden", "Et aksjeselskap er fritatt for skatt på lovlig utdelt utbytte og på gevinst ved salg av aksjer, og har ikke fradrag for tap (skatteloven § 2-38 første og andre ledd)."),
        ("Tre prosent likevel", "Tre prosent av utbyttet som er fritatt, skal likevel anses som skattepliktig inntekt (§ 2-38 sjette ledd bokstav a)."),
        ("Ikke i konsern over 90 %", "Treprosentregelen gjelder ikke når selskapene tilhører samme konsern og morselskapet eier mer enn ni tideler av aksjene og har en tilsvarende del av stemmene (§ 2-38 sjette ledd bokstav c, jf. § 10-4)."),
     ]),
     ("Et regneeksempel", f"""<p>Holdingselskapet eier 40 % av et selskap og mottar 100 000 kr i utbytte. Det har 1 500 kr i bankgebyrer og 300 kr i renteinntekter.</p>
{table(["", "Beløp"], [("3 % av utbyttet", "3 000 kr"), ("Renteinntekter", "300 kr"), ("Driftskostnader", "− 1 500 kr"), ("Skattepliktig inntekt", "1 800 kr"), ("Skatt, med 22 % som {N} regner med", "396 kr")])}
<p>Hadde eierandelen vært over 90 %, ville utbyttet vært helt skattefritt, og året ville gitt et underskudd på 1 200 kr til fremføring.</p>"""),
     ("Det fritaksmetoden ikke dekker", [
        ("Lavskatteland og små poster utenfor EØS", "Paragrafen har unntak for selskaper i lavskatteland og for eierandeler utenfor EØS under ti prosent (§ 2-38 tredje ledd)."),
        ("Renter", "Renter fra banken er vanlig inntekt for selskapet og fullt skattepliktige."),
        ("Din egen skatt", "Fritaksmetoden gjelder selskapet. Tar du pengene videre ut til deg selv, er det en annen sak."),
     ])],
    ["Kjenner igjen utbytte fra et selskap du har oppgitt som eierpost, og fører det uten å spørre.",
     "Regner treprosentregelen etter eierandelen: over 90 % gir ingen skatt på utbyttet, 90 % eller lavere gir tre prosent.",
     "Fører skattekostnaden som egen linje og betalbar skatt i balansen når skattepliktig inntekt blir positiv.",
     "Ber om utbyttemeldingen fra selskapet som anbefalt bilag."],
    ["Utbytte fra utenlandske selskaper.", "Når stemmeandelen din er en annen enn eierandelen.", "Skattesatsen for året: vi har ikke slått den opp i Stortingets skattevedtak."],
    [("fritaksmetoden", "Fritaksmetoden og tre prosent", "Hele kapitlet."), ("skatt-og-underskudd", "Skatt og fremførbart underskudd", "Hvordan skatten regnes i et stille år."),
     ("datterselskap-eller-andre-aksjer", "Datterselskap eller andre aksjer", "De tre grensene: 20, 50 og 90 prosent.")])

loan = entry(
    "loan", "Lån fra aksjonær til AS, og penger ut igjen: hva var det?",
    "Du har satt penger inn i holdingselskapet eller tatt noen ut. Lån fra deg til selskapet, nedbetaling, utbytte eller lån til deg: hva hvert valg betyr, og hva som er utenfor.",
    "Lån mellom deg og selskapet",
    "Lån mellom deg og selskapet", "Penger inn fra deg er vanligvis et lån til selskapet. Penger ut er én av fire ting, og bare du vet hvilken.",
    "home", "Ekornet ved skrivebordet med en bærbar og en sjekkliste",
    "«Jeg flyttet penger mellom meg og selskapet. Hva var det, egentlig?»",
    [("Penger inn fra deg", [
        ("Et lån til selskapet", "Det vanlige. Selskapet skylder deg pengene. Det rører verken resultatet eller egenkapitalen."),
        ("Skriv en låneavtale", "Beløp, dato, rente eller ikke, og når det skal betales tilbake. Den er bilaget for gjelden."),
        ("Eller en kapitalforhøyelse", "Da krever det vedtak i generalforsamlingen og registrering i Foretaksregisteret, og aksjekapitalen endres. Det er utenfor det appen fører."),
     ]),
     ("Penger ut til deg", f"<div>{ask_panel()}</div>"),
     ("Hvorfor forskjellen betyr noe", [
        ("For deg", "Utbytte er skattepliktig for deg og går i aksjonærregisteroppgaven. Tilbakebetaling av et lån du har gitt, er ikke inntekt."),
        ("For selskapet", "Utbytte krever vedtak og dekning i sist godkjente balanse. Nedbetaling av lån krever bare at lånet finnes."),
        ("Lån til deg er noe annet", "Selskapet kan bare gi kreditt til en aksjonær innenfor det det kan dele ut som utbytte, og mot betryggende sikkerhet (aksjeloven § 8-7). For en personlig aksjonær regnes slik kreditt som utbytte ved skattleggingen (skatteloven § 10-11 fjerde ledd)."),
        ("Større avtaler", "Avtaler mellom selskapet og en aksjonær der selskapets ytelse er over 2,5 % av balansesummen, skal godkjennes av styret med en redegjørelse, med unntak blant annet under 100 000 kr (aksjeloven § 3-8)."),
     ])],
    ["Fører penger inn fra eier som lån fra aksjonær, og flagger hvis teksten tyder på kapitalforhøyelse.",
     "Spør hva en utbetaling var når den kan være flere ting, i stedet for å la en avsetning dekke den først.",
     "Sperrer nedbetaling utover det selskapet faktisk skylder deg.",
     "Stopper på lån fra selskapet til deg og på tilbakebetaling av kapital: da må en regnskapsfører føre året.",
     "Merker svar som strider mot bankteksten, som «utbytte» besvart som nedbetaling av lån."],
    ["Om en avtale mellom deg og selskapet krever styrebehandling etter § 3-8.", "Rente på lånet: renter til eier er utenfor modellen, og appen flagger dem.", "Alt som ligner lån fra selskapet til deg."],
    [("lan-fra-eier", "Lån fra eier", "Hele kapitlet."), ("utbytte-og-dekning", "Utbytte og dekning", "Når utbetalingen var utbytte.")])

payout = entry(
    "payout", "Utbytte fra holdingselskap til privat: hvor mye, og hvordan?",
    "Du vil ta ut utbytte fra holdingselskapet. Hva aksjeloven § 8-1 tillater, hvem som vedtar det, hvorfor protokollen aldri dateres tilbake, og hva som skjer med din egen skatt.",
    "Utbytte til deg selv",
    "Utbytte til deg selv", "Selskapet kan dele ut det som er igjen etter at aksjekapitalen og annen bundet egenkapital er dekket, regnet fra sist godkjente balanse.",
    "dividend", "Ekornet ved et skrivebord med tre stabler mynter og en liste",
    "«Kan jeg ta ut utbytte i år, og hvor mye?»",
    [("Hvor mye", [
        ("Dekning i sist godkjente balanse", "Selskapet kan bare dele ut utbytte så langt det etterpå har netto eiendeler som dekker aksjekapitalen og øvrig bundet egenkapital. Beregningen bygger på balansen i sist godkjente årsregnskap (aksjeloven § 8-1 første ledd)."),
        ("Forsvarlig egenkapital og likviditet", "I tillegg må selskapet ha en forsvarlig egenkapital og likviditet etter utdelingen (§ 8-1 fjerde ledd, jf. § 3-4). Det er en vurdering styret må gjøre, ikke et regnestykke."),
        ("Lån til aksjonær trekkes fra", "Kreditt til aksjonærer fra før balansedagen skal som hovedregel trekkes fra i det som kan deles ut (§ 8-1 andre ledd)."),
     ]),
     ("Hvem og når", [
        ("Generalforsamlingen vedtar", "Etter forslag fra styret, og aldri høyere enn styret har foreslått eller godtar (§ 8-2)."),
        ("To veier", f"Utbytte for regnskapsåret vedtas når årsregnskapet godkjennes. Det står da som avsatt utbytte i balansen 31.12. Utbytte kan også vedtas senere i året på grunnlag av sist godkjente regnskap."),
        ("Utbetaling innen seks måneder", "Utbetalingsdagen kan ikke settes senere enn seks måneder etter beslutningen (§ 8-3)."),
        ("Aldri tilbakedatert", "Vedtaket skal finnes før pengene går. Er utbyttet allerede utbetalt, kan ikke en protokoll skrevet etterpå late som den vedtok det."),
     ]),
     ("Din egen skatt", [
        ("Skattepliktig for deg", "Utbytte til en personlig aksjonær er skattepliktig inntekt, etter fradrag for skjerming, og oppjusteres med en faktor før det skattlegges (skatteloven § 10-11). Det er din skattemelding, ikke selskapets."),
        ("Rapporteres av selskapet", "Utdelt utbytte går i aksjonærregisteroppgaven, og derfra til din forhåndsutfylte skattemelding."),
     ])],
    ["Regner ut om et foreslått utbytte har dekning, og sperrer valget med grunnen når det ikke har det.",
     "Avsetter utbytte for året som gjeld i balansen, så utbetalingen året etter bare gjør opp gjelden.",
     "Krever et vedtak datert senest på betalingsdagen for utbytte vedtatt i løpet av året, og lager det ikke i ettertid.",
     "Skriver protokollen fra det kontrollerte regnskapet, og henter vedtaksdatoen til aksjonærregisteroppgaven året etter."],
    ["Om egenkapitalen og likviditeten er forsvarlig etter utdelingen. Appen regner dekning, ikke forsvarlighet.", "Utbytte på grunnlag av mellombalanse eller styrefullmakt: det fører ikke appen.", "Din personlige skatt av utbyttet."],
    [("utbytte-og-dekning", "Utbytte og dekning", "Hele kapitlet."), ("protokollen", "Protokollen", "Hva den skal inneholde, og hvem som signerer.")])

review = entry(
    "review", "Regnskapsføreren skal se over: én fil med alt de trenger",
    "Du har ført holdingselskapet selv og vil at en regnskapsfører ser over. Ekorn samler svarene dine, reglene, skatteberegningen og bilagene i én fil uten fødselsnummer.",
    "Regnskapsføreren skal se over",
    "Regnskapsføreren skal se over", "Gi dem én fil. Den viser hva du svarte, hva reglene avgjorde, hvordan skatten er regnet, og hva som er dokumentert.",
    "accountant", "En ugle med briller holder en sjekkliste, ekornet sitter ved skrivebordet ved siden av",
    "«Jeg vil at noen som kan dette, ser over én gang. Jeg vil betale for en time, ikke for et år.»",
    [("Slik gjør du det", f"""<pre style="background:var(--paper);box-shadow:0 0 0 1px var(--line);border-radius:14px;padding:1rem 1.2rem;overflow-x:auto;font:400 .9rem/1.6 ui-monospace,Menlo,Consolas,monospace">ekorn gjennomgang 2025 --til gjennomgang-2025.md</pre>
<p>Eller knappen <strong>Vis gjennomgangen</strong> på årskortet i appen. Send fila, og gjerne lenken til {a(u("accountant"), "siden for regnskapsføreren")}, som forklarer hva de har fått.</p>"""),
     ("Hva fila inneholder", f"<div>{review_panel()}</div>"),
     ("Når i året", [
        ("Etter bilagene, før protokollen", "Da kan det som blir funnet, rettes før noe er vedtatt eller sendt."),
        ("Særlig første år", "Da kontrolleres åpningsbalansen, underskuddet og måten du har svart på. Årene etter følger samme mønster."),
        ("Ved alt uvanlig", "Solgt en aksjepost, fått utbytte for første gang, eller tatt ut penger: la noen se på det året også."),
     ])],
    ["Samler alt i én fil, uten fødselsnummer.",
     "Merker det en regnskapsfører bør se på: betalinger til det offentlige ført som kostnad, og svar som strider mot bankteksten.",
     "Skriver ikke over andre filer enn en tidligere gjennomgang.",
     "Lar en AI-assistent lese den samme fila som en kritisk leser, hvis du vil ha en runde før regnskapsføreren. Assistenten endrer ingenting."],
    None,
    [("sporsmal-til-regnskapsforer", "Hva du bør spørre en regnskapsfører om", "Spørsmålene som gir mest for timen.")])


PAGES = {"home": home, "check": check, "how": how, "app": app, "uses": uses, "why": why, "faq": faq, "download": download, "send": send, "storage": storage,
         "private": private, "limits": limits, "credits": credits, "terms": terms, "alt": alt, "accountant": accountant,
         "first": first, "needacc": needacc, "deadline": deadline, "received": received, "loan": loan, "payout": payout, "review": review}
