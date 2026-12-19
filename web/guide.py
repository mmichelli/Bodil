"""«Slik fører du regnskapet for et holdingselskap»: the guide, one chapter per page.

Every legal statement here was read in the law's current text with
`ekorn lov <lov> <paragraf>` (then still `scripts/lov.py`) on the day in build.LOOKED_UP.  A
chapter lists the paragraphs it rests on; add one only after reading it, and
write «avklar med regnskapsfører» where the text does not settle the matter.
"""
import re

from build import LOOKED_UP, META, NAME, SLUG, a, closing, limits_line, page_head, scene, shot, table, u

BASE = SLUG["no"]["guide"]
LAW = {"asl": ("aksjeloven", "lov/1997-06-13-44"), "bokfl": ("bokføringsloven", "lov/2004-11-19-73"), "bokff": ("bokføringsforskriften", "forskrift/2004-12-01-1558"),
       "rskl": ("regnskapsloven", "lov/1998-07-17-56"), "sktl": ("skatteloven", "lov/1999-03-26-14"), "sktfvl": ("skatteforvaltningsloven", "lov/2016-05-27-14")}


def law(code, par, what):
    name, path = LAW[code]
    return f'<li><a href="https://lovdata.no/{path}/§{par.replace(" ", "")}">{name} § {par}</a>: {what}</li>'


def c(slug, text):
    return a("/" + BASE + slug + "/", text)


def box(title, items, cls=""):
    return f'<div class="note-box{" " + cls if cls else ""}"><h3>{title}</h3><ul>{"".join(f"<li>{x}</li>" for x in items)}</ul></div>'


MODEL = [
    ("Penger inn fra eier", "Lån fra aksjonær (gjeld). Tyder teksten på kapitalforhøyelse eller tilleggsinnbetaling, flagges det, og du blir spurt"),
    ("Utbytte mottatt fra en eierpost", "Finansinntekt: utbytte fra datterselskap ved eierandel på 20 % eller mer, ellers utbytte fra andre aksjer"),
    ("Penger ut til eier, opp til utestående avsatt utbytte", "Reduserer avsatt utbytte (gjeld), ikke egenkapitalen. Har selskapet også lån fra aksjonær, blir du spurt om det er utbytte eller nedbetaling"),
    ("Penger ut til eier, bekreftet som nedbetaling, opp til utestående lån fra aksjonær", "Reduserer lån fra aksjonær (gjeld), ikke egenkapitalen"),
    ("Penger ut til eier utover det", "Flagges, og du blir spurt: nedbetaling av lån fra aksjonær, utbytte vedtatt i året, lån til aksjonær, eller tilbakebetaling av kapital"),
    ("Utbytte for regnskapsåret (styrets forslag, ikke en banklinje)", "Avsatt utbytte (kortsiktig gjeld). Reduserer egenkapitalen i året det gjelder"),
    ("Renteinntekt fra banken", "Annen finansinntekt. Fullt skattepliktig, ingen fritaksmetode"),
    ("Renter banken belaster kontoen (debetrenter)", "Rentekostnad"),
    ("Renter på lån i banken, til eier eller til Skatteetaten", "Flagges, og du blir spurt. Et lån i banken er utenfor modellen"),
    ("Alle andre utbetalinger", "Driftskostnad. Går betalingen til det offentlige (skatt, gebyr, mulkt), merkes den: den gir ikke alltid fradrag"),
    ("Kontoen står i minus 31.12", "Flagges, og året stopper. Gjeld til banken er utenfor modellen"),
    ("Kjøp av eierpost", "Finansielt anleggsmiddel til kostpris: aksjer i datterselskap ved kontroll (over 50 % av stemmene), investeringer i tilknyttet selskap ved betydelig innflytelse (normalt 20 % av stemmene eller mer), ellers andre aksjer"),
    ("Salg av eierpost", "Kostprisen ut av balansen. Forskjellen mot salgssummen er gevinst eller tap ved realisasjon av aksjer, en finanspost"),
    ("Betaling av skatt til Skatteetaten", "Reduserer betalbar skatt (gjeld). Ikke en kostnad"),
    ("Fjorårets skatt som ikke kreves inn, fordi skatteoppgjøret viser under 100 kr (ikke en banklinje)", "Betalbar skatt går ut mot årets skattekostnad, som blir like mye lavere. Var skatten 100 kr eller mer, eller krevde Skatteetaten et annet beløp, flagges det"),
    ("Regning for året som er ubetalt 31.12 (ikke en banklinje)", "Driftskostnad i året, med leverandørgjeld som motpost. Betalingen året etter er ikke en ny kostnad"),
]

BILAG = [
    ("En kostnad som ikke er bankgebyr, eller en ubetalt regning", "Faktura eller kvittering", "påkrevd"),
    ("Utbytte vedtatt og utbetalt i året", "Protokollen fra generalforsamlingen som vedtok det", "påkrevd"),
    ("Kjøp eller salg av aksjer", "Avtale eller sluttseddel", "påkrevd"),
    ("Betaling av skatt", "Skatteoppgjøret", "påkrevd"),
    ("Skatt under 100 kr som ikke kreves inn", "Skatteoppgjøret", "påkrevd"),
    ("Bankinnskuddet 31.12", "Årsoppgaven fra banken", "påkrevd"),
    ("Lån fra deg til selskapet", "Låneavtale", "anbefalt"),
    ("Utbytte mottatt", "Utbyttemelding fra selskapet", "anbefalt"),
]

DATES = [
    ("31. januar", "Aksjonærregisteroppgaven (RF-1086)", "Skatteetaten", "Aksjekapitalen, hvem som eier aksjene, endringer i året og utdelt utbytte"),
    ("31. mai", "Skattemeldingen, med næringsspesifikasjon", "Skatteetaten", "Det ferdige regnskapet og formuesverdien av aksjene selskapet eier"),
    ("30. juni", "Ordinær generalforsamling", "Selskapet selv", "Årsregnskapet til godkjenning, og styrets forslag om utbytte"),
    ("31. juli", "Årsregnskapet", "Regnskapsregisteret i Brønnøysund", "Det fastsatte årsregnskapet med noter, og datoen det ble fastsatt"),
]

CH = []


def chapter(slug, short, title, desc, lede, body, does=(), ask=(), laws=(), pic=""):
    CH.append(dict(slug=slug, short=short, title=title, desc=desc, lede=lede, body=body, does=does, ask=ask, laws=laws, pic=pic))


chapter("aret-steg-for-steg", "Året, steg for steg",
        "Regnskap for holdingselskap, steg for steg: året fra bankfil til låst år",
        "Slik gjør du regnskapet for et passivt holdingselskap selv: rekkefølgen arbeidet må gjøres i, fra årsoppgaven kommer i januar til året er låst og oppbevart.",
        "Arbeidet har en annen rekkefølge enn fristene. Regnskapet kommer først, fordi alt som skal leveres, leses ut av det.",
        f"""<h2>Hvorfor et selskap som «ikke gjør noe» må føre regnskap</h2>
<p>Et holdingselskap er et aksjeselskap. Den som har regnskapsplikt etter regnskapsloven, har bokføringsplikt (bokføringsloven § 2), og det gjelder uansett hvor lite som skjer. Tolv bankgebyrer og en rente er tolv posteringer og en til.</p>
<p>Det gode er at et <em>passivt</em> holdingselskap bare har noen få slags hendelser. Lærer du dem én gang, er hvert år likt.</p>
<h2>Rekkefølgen</h2>
<ol>
<li><strong>Januar: samle grunnlaget.</strong> Last ned alle transaksjonene for fjoråret fra nettbanken, og ta vare på årsoppgaven fra banken. Den dokumenterer bankinnskuddet 31.12.</li>
<li><strong>Før året.</strong> Gå gjennom hver linje i banken og avgjør hva den var. De fleste avgjør seg selv. {c("bokforingsmodellen", "Hva som føres, linje for linje")}.</li>
<li><strong>Ta med det som ikke står i banken.</strong> Regninger for året som ikke var betalt 31.12, og styrets forslag om utbytte.</li>
<li><strong>Stem av.</strong> Saldoen regnskapet gir, skal være lik saldoen banken oppgir 31.12. Er den ikke det, mangler det en linje eller noe er ført feil. Finn det før du går videre.</li>
<li><strong>Dokumenter.</strong> Legg fram et bilag for det som krever det. {c("bilag", "Bilag og dokumentasjon")}.</li>
<li><strong>Regn skatten.</strong> I et stille år blir den som regel null. {c("skatt-og-underskudd", "Skatt og underskudd")}.</li>
<li><strong>La noen se over</strong>, særlig første år. {c("sporsmal-til-regnskapsforer", "Hva du bør spørre om")}.</li>
<li><strong>Lever aksjonærregisteroppgaven</strong> (31. januar). Har du ikke rukket å føre hele året, trenger du i alle fall aksjonærene og utdelt utbytte.</li>
<li><strong>Lever skattemeldingen</strong> (31. mai). Den trenger formuesverdien av aksjene, som kommer i RF-1088 fra selskapene du eier i.</li>
<li><strong>Hold generalforsamling</strong> (innen 30. juni), godkjenn regnskapet og vedta eventuelt utbytte. Skriv protokoll. {c("protokollen", "Protokollen")}.</li>
<li><strong>Send årsregnskapet</strong> til Regnskapsregisteret, senest én måned etter at det er fastsatt og før 1. august.</li>
<li><strong>Lås og oppbevar.</strong> Regnskapet og bilagene skal kunne legges fram i fem år. {c("lasing-og-oppbevaring", "Låsing og oppbevaring")}.</li>
</ol>
<h2>Det samme, med {NAME}</h2>
{table(["Steg", "Du gjør", f"{NAME} gjør"], [
    ("1. Bank", "Laster ned årets transaksjoner som CSV", "Leser fila, også norske formater med semikolon og egne inn- og ut-kolonner"),
    ("2. Veiviser", "Svarer på det bare du vet", "Fører resten etter den låste modellen, forklarer hvert valg, og stopper på det den ikke kan føre"),
    ("3. Bilag", "Legger ved fakturaer, protokoller og årsoppgaven", "Sier hvilke dokumenter året trenger og hvorfor, og oppdager om et bilag endres"),
    ("4. Gjennomgang", "Sender én fil til regnskapsføreren", "Samler svar, regler, transaksjoner, skatteberegning og kontroller. Uten fødselsnummer"),
    ("5. Protokoll", "Oppgir når generalforsamlingen ble holdt", "Skriver protokollen fra det kontrollerte regnskapet"),
    ("6. Filer og innsending", "Oppgir formuesverdien av aksjene, bekrefter innsendingen, og signerer i Altinn med BankID", "Lager årsregnskapet, skattemeldingen og aksjonærregisteroppgaven, og sender dem når du har bekreftet"),
    ("7. Lås", "Bekrefter at alt er sendt inn", "Låser året med sjekksummer, og legger krypterte kopier på lagringsstedene dine"),
])}
<h2>Tre vanlige feil</h2>
<ul>
<li><strong>Å begynne i juli.</strong> Da er generalforsamlingsfristen passert, formuesverdien er glemt, og alt haster.</li>
<li><strong>Å rette resultatet i stedet for grunnlaget.</strong> Stemmer ikke et tall, er det en banklinje eller en avgjørelse som er feil. Rett den, og regn på nytt.</li>
<li><strong>Å la en overføring til seg selv «være noe».</strong> Den må være én bestemt ting, og det må kunne dokumenteres. {c("lan-fra-eier", "Lån fra eier")} og {c("utbytte-og-dekning", "utbytte")}.</li>
</ul>""",
        ["Viser hvor hvert år står og hva som er neste steg, med <code>ekorn</code> eller på årskortet i appen.",
         "Stopper året hvis saldoen ikke stemmer med banken.",
         "Lagrer svarene underveis, så du kan avbryte og fortsette."],
        ["Om du har et år som avviker fra kalenderåret."],
        [("bokfl", "2", "regnskapspliktige har bokføringsplikt"), ("bokfl", "4", "de grunnleggende bokføringsprinsippene"),
         ("asl", "5-5", "ordinær generalforsamling innen seks måneder"), ("rskl", "8-2", "årsregnskapet sendes senest én måned etter fastsetting")], pic="how")

chapter("tre-innsendinger-og-frister", "Tre innsendinger, fire frister",
        "Holdingselskap: hva må leveres, og når? Tre innsendinger og fire frister",
        "Aksjonærregisteroppgaven 31. januar, skattemeldingen 31. mai, generalforsamling 30. juni og årsregnskapet 31. juli. Hva hver er, hvem som får den, og hva som skjer om du er sen.",
        "Tre ting skal sendes til myndighetene, og én ting skal skje i selskapet. Datoene er de samme hvert år.",
        f"""{table(["Når", "Hva", "Til hvem", "Du trenger"], DATES)}
<p class="fine">Fristene 31. januar og 31. mai er de {NAME} viser. Vi har ikke slått opp forskriftene de følger av, og en dato som faller på en helg, kan flytte seg: sjekk hos Skatteetaten. Fristene 30. juni og 31. juli følger av lovtekstene under.</p>
<h2>Aksjonærregisteroppgaven</h2>
<p>Aksjeselskaper skal gi opplysninger om forhold som har betydning for skattleggingen av aksjonærene: aksjekapitalen og aksjene, hvem som eide dem, endringer i året, utdelt utbytte, og aksjenes formuesverdi når de ikke er børsnoterte (skatteforvaltningsloven § 7-7). Den skal leveres også når ingenting er endret.</p>
<p>Det er her fødselsnummeret ditt trengs. Det er den eneste grunnen til at det står i regnskapsmappa i det hele tatt.</p>
<h2>Skattemeldingen</h2>
<p>Selskapet skal levere skattemelding med opplysninger om formue, inntekt og fradrag (skatteforvaltningsloven § 8-2). For et aksjeselskap følger næringsspesifikasjonen med. I et stille år viser den et lite underskudd som fremføres. {c("skatt-og-underskudd", "Slik regnes den")}.</p>
<p>Skattemeldingen trenger <strong>formuesverdien av aksjene</strong> selskapet eier. Den kan ikke leses ut av banken. Den står i RF-1088 fra hvert selskap du eier i, og kommer gjerne først ut på vinteren.</p>
<h2>Generalforsamlingen</h2>
<p>Innen seks måneder etter regnskapsårets slutt skal selskapet holde ordinær generalforsamling, som godkjenner årsregnskapet og avgjør utdeling av utbytte (aksjeloven § 5-5). Regnskapsloven sier det samme fra den andre siden: årsregnskapet skal fastsettes senest seks måneder etter regnskapsårets slutt (§ 3-1). {c("protokollen", "Protokollen")}.</p>
<h2>Årsregnskapet</h2>
<p>Senest én måned etter at årsregnskapet er fastsatt, skal det sendes til Regnskapsregisteret, og det skal opplyses når det ble fastsatt (regnskapsloven § 8-2). {c("arsregnskapet", "Hva årsregnskapet inneholder")}.</p>
<h2>Hvis du er sen</h2>
<ul>
<li><strong>Årsregnskapet:</strong> er det ikke sendt før 1. august året etter regnskapsåret, skal selskapet betale forsinkelsesgebyr til det er levert, men ikke for mer enn 26 uker. Betales det ikke innen tre uker etter påkrav, svarer styremedlemmene solidarisk. Regnskapsregisteret kan ettergi gebyret når forsinkelsen skyldes forhold utenfor selskapets kontroll, eller særlige rimelighetsgrunner tilsier det (regnskapsloven § 8-3).</li>
<li><strong>Skattemeldingen og aksjonærregisteroppgaven:</strong> Skatteetaten kan ilegge en daglig løpende tvangsmulkt når opplysningene ikke gis innen fristen. Samlet kan den ikke overstige 50 ganger rettsgebyret, og den kan reduseres eller frafalles av særlige grunner (skatteforvaltningsloven § 14-1).</li>
<li><strong>Generalforsamlingen:</strong> loven vi har lest, har ikke et eget gebyr for den. Men årsregnskapet kan ikke sendes før det er fastsatt.</li>
</ul>
<p><strong>Har du fått et brev om forsinkelsesgebyr eller tvangsmulkt, lever først.</strong> Forsinkelsesgebyret løper til årsregnskapet er levert, og tvangsmulkten er der for å få opplysningene levert. Søk om ettergivelse etterpå. {a(u("deadline"), "Når du har fått et brev")}.</p>
<p>Satsene, og hvordan du søker, står hos {a("https://www.brreg.no/", "Brønnøysundregistrene på brreg.no")} og {a("https://www.skatteetaten.no/", "Skatteetaten på skatteetaten.no")}. Vi gjengir dem ikke, fordi vi ikke har kunnet kontrollere dem.</p>
<h2>Hvordan du faktisk sender</h2>
<p>{NAME} sender de tre innsendingene fra appen, når du har sett hva som sendes og bekreftet. Årsregnskapet signerer du etterpå i Altinn med BankID, og skattemeldingen sender du der med «Send inn». Første gang trenger selskapet et oppsett hos Maskinporten. {a(u("send"), "Slik sender du inn")}.</p>""",
        ["Viser de fire datoene med dager igjen, og sier fra når en frist er passert.",
         "Lager årsregnskapet (RR-0002), skattemeldingen (RF-1028) med næringsspesifikasjonen (RF-1167) og aksjonærregisteroppgaven (RF-1086) som filer, kontrollert mot myndighetenes skjemaer.",
         "Setter datoen årsregnskapet ble fastsatt, lik møtedatoen i protokollen.",
         "Sender innsendingene når du ber om det og har bekreftet (<code>ekorn send</code>, eller «Send inn» i vinduet), og sier fra når et svar ikke kom fram."],
        ["Årets nøyaktige frister når en dato faller på en helg.", "Søknad om ettergivelse av gebyr eller mulkt."],
        [("sktfvl", "7-7", "opplysninger om aksjonærer"), ("sktfvl", "8-2", "plikt til å levere skattemelding"), ("sktfvl", "14-1", "tvangsmulkt"),
         ("asl", "5-5", "ordinær generalforsamling"), ("rskl", "3-1", "årsregnskapet fastsettes innen seks måneder"), ("rskl", "8-2", "innsending til Regnskapsregisteret"), ("rskl", "8-3", "forsinkelsesgebyr")],
        pic="filings")

chapter("bokforingsmodellen", "Hva som føres, linje for linje",
        "Bokføring for holdingselskap: hva som føres, linje for linje",
        "Den låste bokføringsmodellen for et passivt holdingselskap: hver hendelse i bankfila og hvor den havner i regnskapet. Bankgebyr, renter, utbytte, lån fra eier, skatt.",
        "Et passivt holdingselskap har seksten slags hendelser. Det er hele modellen, og det er derfor en bankfil kan bli et regnskap nesten mekanisk.",
        f"""<h2>Hele modellen</h2>
{table(["Hendelse i banken", "Føres som"], MODEL)}
<p>Det finnes ingen andre kontoer, og ingen inntekter utover utbytte fra eierposter, renter fra banken og gevinst ved salg av en eierpost. Resultatet blir normalt et lite underskudd lik driftskostnadene minus bankrentene, med mindre selskapet har mottatt utbytte.</p>
<h2>Tre ting som overrasker</h2>
<h3>Penger til deg rører ikke nødvendigvis egenkapitalen</h3>
<p>Er utbyttet avsatt i fjorårets regnskap, står det som gjeld til deg. Utbetalingen gjør opp gjelden. Egenkapitalen ble redusert året utbyttet gjaldt, ikke året pengene gikk.</p>
<h3>Skatt du betaler, er ikke en kostnad</h3>
<p>Skattekostnaden føres året den gjelder, med betalbar skatt som gjeld. Når du betaler året etter, forsvinner gjelden. Fører du betalingen som kostnad også, har du ført skatten to ganger.</p>
<p>Er skatten liten, blir den kanskje aldri krevd inn: «Skatte- og avgiftskrav samt tilgodebeløp ... som alene utgjør under 100 kroner, betales eller tilbakebetales ikke» (skattebetalingsforskriften § 10-4-1). Da går gjelden ut året etter, og den skattekostnaden blir like mye lavere (§ 10-4-3). {NAME} spør hva skatteoppgjøret sa når skatten ikke er betalt fra kontoen.</p>
<h3>En regning hører til året den gjelder</h3>
<p>Kom fakturaen fra Brønnøysund i desember og ble betalt i januar, er den en kostnad i det gamle året og en gjeld 31.12. Betalingen i januar er ikke en ny kostnad.</p>
<h2>Flagg, ikke gjett</h2>
<p>Poenget med en låst modell er det den nekter. Alt som ikke entydig passer én rad, blir flagget:</p>
<ul>
<li>transaksjoner som ikke passer noen rad</li>
<li>uvanlig store poster</li>
<li>penger ut til eier uten en avsetning som dekker dem</li>
<li>penger ut til eier som kan være både utbytte og nedbetaling av lån</li>
<li>utbytte uten dekning i fri egenkapital</li>
<li>penger inn fra eier som ser ut som en kapitalforhøyelse</li>
<li>et gebyr til det offentlige, som ikke er et bankgebyr selv om teksten sier «gebyr»</li>
</ul>
<h2>Prinsippene bak</h2>
<p>Bokføringsloven § 4 lister ti grunnleggende prinsipper. Fire av dem forklarer det meste av modellen: <strong>fullstendighet</strong> (alle transaksjoner skal bokføres), <strong>realitet</strong> (det bokførte skal være resultat av faktisk inntrufne hendelser), <strong>dokumentasjon</strong> (det bokførte skal være dokumentert på en måte som viser at det er berettiget) og <strong>sporbarhet</strong> (det skal være kontrollspor begge veier mellom dokumentasjon, spesifikasjoner og rapportering).</p>
<p>Bokføringen skal være à jour innen fristene for pliktig regnskapsrapportering og ikke sjeldnere enn hver fjerde måned (§ 7). Bokføringspliktige med færre enn 600 bilag i året kan ajourføre senest innen fristene for pliktig regnskapsrapportering (bokføringsforskriften § 4-1). § 7 er vedtatt endret med virkning fra 2030.</p>
<h2>Spesifikasjonene</h2>
<p>Den bokføringspliktige skal kunne utarbeide blant annet bokføringsspesifikasjon, kontospesifikasjon, leverandørspesifikasjon og spesifikasjon av uttak til eiere (bokføringsloven § 5). For et holdingselskap er de korte, men de skal kunne lages.</p>""",
        ["Kjører hver linje i bankfila gjennom modellen, og viser hvilken regel som avgjorde den.",
         "Spør deg om resten, ett spørsmål om gangen, og forklarer hva hvert valg gjør med regnskapet.",
         "Kontrollerer hvert tall i regnskapet mot modellen før noe skrives, og skriver spesifikasjonene.",
         "Stopper på det som er utenfor. Du trenger ingen kontokoder: dem setter den."],
        ["Alt som ble flagget og som du ikke er sikker på.", "Om en betaling til det offentlige gir fradrag."],
        [("bokfl", "4", "grunnleggende bokføringsprinsipper"), ("bokfl", "5", "spesifikasjoner av pliktig regnskapsrapportering"), ("bokfl", "7", "bokføring og ajourhold"),
         ("bokff", "4-1", "ajourhold ved få transaksjoner"), ("rskl", "6-1", "oppstillingsplanen for resultatregnskapet")], pic="home")

chapter("datterselskap-eller-andre-aksjer", "Datterselskap eller andre aksjer",
        "Datterselskap eller andre aksjer? De tre grensene: 20, 50 og 90 prosent",
        "Hvordan aksjepostene i et holdingselskap føres: kostpris, kontroll over 50 prosent, utbyttelinjen ved 20 prosent, og 90-prosentgrensen som bare gjelder skatten.",
        "Aksjepostene står til kostpris. Tre prosentgrenser avgjør hvor de står, hvor utbyttet vises, og om det blir skatt.",
        f"""<h2>Kostpris</h2>
<p>En aksjepost føres som finansielt anleggsmiddel til det selskapet betalte for den. Den skrives ikke opp når selskapet du eier i, går bra. Det er ett av stedene regnskapet og «hva er selskapet verdt» skiller lag.</p>
{table(["Grense", "Avgjør", "Hvor"], [
    ("Over 50 % av stemmene", "Om posten er aksjer i datterselskap i balansen", "Regnskapsloven § 1-3, aksjeloven § 1-3"),
    ("20 % eller mer", f"Om posten er investeringer i tilknyttet selskap i balansen, og hvilken linje utbyttet vises på i resultatet: fra datterselskap og tilknyttet selskap, eller fra andre investeringer. Slik {NAME} fører det", "Regnskapsloven § 1-4, oppstillingsplanene i §§ 6-1 og 6-2"),
    ("Mer enn 90 % av aksjene og stemmene", "Om mottatt utbytte er helt skattefritt, eller om tre prosent er skattepliktig", "Skatteloven § 2-38 sjette ledd, jf. § 10-4"),
])}
<h2>Kontroll</h2>
<p>Et selskap er morselskap når det har bestemmende innflytelse over et annet. Det har det alltid når det eier så mange aksjer at de representerer flertallet av stemmene, eller har rett til å velge eller avsette flertallet av styret (aksjeloven § 1-3). Kontroll kan også følge av avtale.</p>
<p>Linjen er ikke kosmetikk: et selskap med aksjer i datterselskap oppgis som morselskap i årsregnskapet. Morselskap i små konsern kan likevel unnlate å utarbeide konsernregnskap (regnskapsloven § 3-2 tredje ledd).</p>
<h2>Betydelig innflytelse</h2>
<p>Under kontroll kan selskapet likevel ha betydelig innflytelse. Da er det et tilknyttet selskap, og posten står på sin egen linje i balansen, «Investeringer i tilknyttet selskap». Betydelig innflytelse «skal normalt anses å foreligge når den regnskapspliktige eier så mange aksjer eller andeler at de representerer minst 20 prosent av stemmene i foretaket» (regnskapsloven § 1-4). Ellers er posten andre aksjer.</p>
<p>Årsregnskapet slik det sendes med Wenche har ingen egen linje for tilknyttet selskap, så der står posten under andre aksjer. I næringsspesifikasjonen til skattemeldingen får den egen kode, 1332.</p>
<h2>90 prosent hører til skatten</h2>
<p>Grensen er <em>mer enn</em> ni tideler, og kravet må være oppfylt ved utgangen av inntektsåret (skatteloven § 10-4). Nøyaktig 90 % er altså ikke nok. {c("fritaksmetoden", "Fritaksmetoden og tre prosent")}.</p>
<h2>Kjøp og salg</h2>
<p>Ved kjøp går kostprisen inn i balansen. Ved salg går den ut, og forskjellen mot salgssummen er gevinst eller tap. Gevinsten er skattefri og tapet gir ikke fradrag under fritaksmetoden, så de står i resultatet, men holdes utenfor skatteberegningen.</p>""",
        ["Leser eierandelen fra <code>selskap.yaml</code>: over 50 % føres som datterselskap, 20 % eller mer som tilknyttet selskap, ellers som andre aksjer. Ved nøyaktig 50 %, eller uten eierandel, spør den.",
         "Flytter et tilknyttet selskap fra andre aksjer i et fjorår ført før linjen fantes, også i sammenligningstallene.",
         "Lar deg overstyre når stemmene avviker fra eierandelen, eller kontrollen følger av en avtale.",
         "Flagger når en solgt eierpost er utenlandsk.",
         "Ber om avtale eller sluttseddel som bilag for kjøp og salg."],
        ["Kontroll eller betydelig innflytelse som følger av avtale eller stemmerett som avviker fra eierandelen.", "Nedskrivning av en aksjepost som har falt varig i verdi: det fører ikke appen.", "Utenlandske aksjeposter."],
        [("asl", "1-3", "konsern og bestemmende innflytelse"), ("rskl", "1-3", "konsern etter regnskapsloven"), ("rskl", "1-4", "tilknyttet selskap"), ("rskl", "3-2", "små konsern kan unnlate konsernregnskap"),
         ("rskl", "6-1", "linjene i resultatregnskapet"), ("sktl", "10-4", "mer enn ni tideler"), ("sktl", "2-38", "fritaksmetoden")])

chapter("bilag", "Bilag og dokumentasjon",
        "Bilag for holdingselskap: hva må dokumenteres, og hvor lenge?",
        "Hva et passivt holdingselskap må ha av bilag: fakturaer, protokollen bak utbytte, årsoppgaven fra banken. Og reglene om at dokumentasjon ikke skal endres og skal oppbevares i fem år.",
        "Det som er bokført, skal være dokumentert. For et holdingselskap er lista kort, og banken har allerede laget det meste.",
        f"""<h2>Regelen</h2>
<p>Bokførte opplysninger skal være dokumentert. Dokumentasjonen skal ha korrekt og fullstendig innhold, vise at det bokførte er berettiget, og <strong>ikke endres etter at den er utstedt</strong> (bokføringsloven § 10). Ved årsslutt skal det i tillegg finnes dokumentasjon for alle balanseposter som ikke er ubetydelige (§ 11). Det er derfor årsoppgaven fra banken er et bilag: den dokumenterer bankinnskuddet.</p>
<h2>Hva et stille år trenger</h2>
{table(["Ført", "Bilag", ""], BILAG)}
<p>Bankgebyrer og bankrenter er dokumentert av bankens egne utskrifter.</p>
<h2>Det folk glemmer</h2>
<ul>
<li><strong>Årsoppgaven fra banken.</strong> Kommer i januar. Last den ned da.</li>
<li><strong>Fakturaen fra Brønnøysund</strong> eller andre offentlige gebyrer. Den er ikke et bankgebyr.</li>
<li><strong>Låneavtalen</strong> når du har satt inn penger. Skriv den samme dag.</li>
<li><strong>Protokollen</strong> bak et utbytte. Den skal være datert før pengene gikk.</li>
<li><strong>RF-1088</strong> fra selskapene du eier i, som viser formuesverdien av aksjene.</li>
</ul>
<h2>Hvor lenge</h2>
<p>Årsregnskapet, spesifikasjonene og dokumentasjonen av bokførte opplysninger og av balansen skal oppbevares i fem år etter regnskapsårets slutt. Avtaler som gjelder virksomheten, og korrespondanse med vesentlig tilleggsinformasjon, skal oppbevares i tre år og seks måneder (bokføringsloven § 13). Materialet skal være ordnet, sikret mot ødeleggelse, tap og endring, og kunne leses og skrives ut i hele perioden.</p>
<p>Protokollen fra generalforsamlingen er et unntak den andre veien: den skal oppbevares i hele selskapets levetid (aksjeloven § 5-16).</p>
<h2>Endring fra 2027</h2>
<p>Bokføringsloven § 10 er vedtatt endret fra 1. januar 2027, med krav om elektronisk faktura mellom bokføringspliktige og en overgangstid. Et holdingselskap sender ikke fakturaer, men mottar noen. Om selskapet må kunne ta imot e-faktura, er ikke noe vi kan svare på.</p>""",
        ["Utleder hvilke bilag året trenger av det som faktisk er ført, og sier hva som er påkrevd og anbefalt.",
         "Kopierer fila inn i årets mappe og fører den med sjekksum. Endres eller forsvinner den, sier kontrollen fra.",
         "Legger ikke ved en fil som inneholder fødselsnummeret ditt.",
         "Advarer om påkrevde bilag som mangler før året låses."],
        ["Om selskapet må ha mottak for elektronisk faktura fra 2027.", "Hva som er god nok dokumentasjon når originalen er borte."],
        [("bokfl", "10", "dokumentasjon av bokførte opplysninger"), ("bokfl", "11", "dokumentasjon av balansen"), ("bokfl", "13", "oppbevaring"), ("asl", "5-16", "protokollen oppbevares i selskapets levetid")],
        pic="receipts")

chapter("lan-fra-eier", "Lån fra eier",
        "Lån fra aksjonær til eget AS: slik føres det, og slik betales det tilbake",
        "Når du setter penger inn i holdingselskapet: lån fra aksjonær, låneavtale, nedbetaling, og hvorfor lån den andre veien, fra selskapet til deg, er noe helt annet.",
        "Setter du penger inn i selskapet, skylder selskapet deg dem. Det er den enkleste posten i regnskapet, så lenge den holdes fra utbyttet.",
        f"""<h2>Penger inn</h2>
<p>En innbetaling fra eier føres som <strong>lån fra aksjonær</strong>, en gjeldspost. Den er verken inntekt eller egenkapital. Skriv en kort låneavtale: beløp, dato, om det løper rente, og når det skal betales tilbake.</p>
<p>Alternativet er en kapitalforhøyelse. Den krever vedtak i generalforsamlingen og registrering i Foretaksregisteret, og endrer aksjekapitalen i stedet for gjelden. Den er utenfor det {NAME} fører.</p>
<h2>Penger ut igjen</h2>
<p>En nedbetaling reduserer gjelden. Den rører verken resultat eller egenkapital, og den er ikke inntekt for deg. Du kan ikke betale tilbake mer enn selskapet skylder.</p>
<p>Vanskeligheten oppstår når selskapet <em>også</em> har avsatt utbytte til deg. Da kan en utbetaling være to ting. Utbytte er skattepliktig for deg og går i aksjonærregisteroppgaven. Nedbetaling av lån gjør ingen av delene. Bare du vet hva utbetalingen var, og du bør bestemme deg før du overfører, ikke etter.</p>
<h2>Lån den andre veien</h2>
<p>Lån fra selskapet til deg er ikke speilbildet. Selskapet kan bare gi kreditt til en aksjeeier innenfor det det kan dele ut som utbytte, og det skal stilles betryggende sikkerhet (aksjeloven § 8-7). For en personlig aksjonær skal kreditt fra selskapet regnes som utbytte ved skattleggingen (skatteloven § 10-11 fjerde ledd). Og enhver overføring av verdier som kommer aksjeeieren til gode, regnes som utdeling (aksjeloven § 3-6).</p>
<p>Det er altså ikke en nøytral måte å «låne litt» på. {NAME} stopper på det.</p>
<h2>Avtaler mellom deg og selskapet</h2>
<p>Styret skal godkjenne avtaler mellom selskapet og en aksjeeier der selskapets ytelse har en virkelig verdi over 2,5 % av balansesummen i sist godkjente årsregnskap, og utarbeide en redegjørelse. Blant unntakene er avtaler der selskapets ytelse er under 100 000 kr, og avtaler som ledd i vanlig virksomhet på vanlige vilkår (aksjeloven § 3-8). Om låneavtalen din faller innenfor, kan vi ikke si.</p>
<h2>Renter</h2>
<p>Lånet kan være rentefritt eller ha rente. Renter til eier er utenfor modellen: {NAME} flagger dem og spør.</p>""",
        ["Fører penger inn fra eier som lån fra aksjonær, og flagger når teksten tyder på kapitalforhøyelse.",
         "Spør hva en utbetaling var når selskapet har både avsatt utbytte og lån fra deg.",
         "Sperrer en nedbetaling som er større enn lånet.",
         "Anbefaler låneavtalen som bilag.",
         "Stopper veiviseren på lån fra selskapet til deg."],
        ["Om avtalen krever styrebehandling etter aksjeloven § 3-8.", "Rente på lånet, og skatten din av den.", "Alt som ligner lån fra selskapet til deg eller dine nærstående."],
        [("asl", "8-7", "kreditt til aksjeeiere"), ("asl", "3-6", "hva som regnes som utdeling"), ("asl", "3-8", "avtaler med aksjeeiere"), ("sktl", "10-11", "kreditt til personlig aksjonær regnes som utbytte, fjerde ledd")])

chapter("utbytte-og-dekning", "Utbytte og dekning",
        "Utbytte fra holdingselskap: hvor mye kan selskapet dele ut? Aksjeloven § 8-1",
        "Hva et holdingselskap har lov til å dele ut som utbytte, hvem som vedtar det, forskjellen på avsatt utbytte og utbytte vedtatt i året, og hvorfor et vedtak aldri dateres tilbake.",
        "Utbytte er den ene posten som ikke kommer fra banken. Det er en beslutning først og en betaling etterpå.",
        f"""<h2>Hva som kan deles ut</h2>
<p>Selskapet kan bare dele ut utbytte så langt det etter utdelingen har tilbake netto eiendeler som dekker aksjekapitalen og øvrig bundet egenkapital. Beregningen skal bygge på <strong>balansen i sist godkjente årsregnskap</strong> (aksjeloven § 8-1 første ledd).</p>
<p>For et lite holdingselskap betyr det i praksis: det som står som overkurs og annen egenkapital, kan deles ut, så lenge det ikke blir negativt.</p>
<p>I tillegg kommer et krav som ikke er et regnestykke: selskapet må ha <strong>forsvarlig egenkapital og likviditet</strong> etter utdelingen (§ 8-1 fjerde ledd, jf. § 3-4). Det må styret vurdere.</p>
<h2>Hvem som vedtar</h2>
<p>Generalforsamlingen beslutter utbytte etter forslag fra styret, og kan ikke beslutte høyere utbytte enn styret har foreslått eller godtar (§ 8-2). Er du eneste aksjonær og eneste styremedlem, er det fortsatt to roller og to steg: forslaget, og vedtaket.</p>
<h2>To veier</h2>
<h3>Utbytte for regnskapsåret</h3>
<p>Styret foreslår utbyttet når regnskapet lages. Det står da som <strong>avsatt utbytte</strong>, en kortsiktig gjeld, per 31.12, og reduserer egenkapitalen i året det gjelder. Generalforsamlingen vedtar det når den godkjenner årsregnskapet, og utbetalingen etterpå gjør bare opp gjelden.</p>
<p>Det gjør protokollen til et ekte bilag: den vedtar noe som ennå ikke er utbetalt.</p>
<h3>Utbytte vedtatt i løpet av året</h3>
<p>Selskapet kan også vedta utbytte senere, på grunnlag av sist godkjente årsregnskap. Da må det ha dekning i <em>den</em> balansen. Årets resultat kan ikke dekke det. Vedtaket må være datert senest dagen pengene går.</p>
<p>Loven har også regler om styrefullmakt (§ 8-2 andre ledd) og mellombalanse. De fører ikke {NAME}.</p>
<h2>Utbetalingen</h2>
<p>Utbetalingsdagen kan ikke settes senere enn seks måneder etter beslutningen (§ 8-3).</p>
<h2>Aldri tilbakedatert</h2>
<p>Har pengene allerede gått, uten vedtak, kan du ikke reparere det med en protokoll som later som. Da er utbetalingen noe annet: en nedbetaling av lån du har gitt, et lån til deg, eller en ulovlig utdeling. Er det skjedd en utdeling i strid med loven, skal mottakeren som hovedregel tilbakeføre det som er mottatt (aksjeloven § 3-7).</p>
<h2>Din side</h2>
<p>Utbytte til en personlig aksjonær er skattepliktig inntekt for deg, etter fradrag for skjerming, og oppjusteres før det skattlegges (skatteloven § 10-11). Selskapet rapporterer utdelingen i aksjonærregisteroppgaven. Din egen skatt er utenfor denne guiden.</p>""",
        ["Regner om et foreslått utbytte har dekning, og sperrer valget med grunnen når det ikke har det.",
         "Behandler en avsetning som en utdeling etter § 8-1, på lik linje med en utbetaling.",
         "Krever dekning i sist godkjente balanse, ikke årets, for utbytte vedtatt i løpet av året.",
         "Lager aldri et vedtak i ettertid. Er utbyttet alt utbetalt, omtaler protokollen det som et faktum.",
         "Tar vare på møtedatoen, fordi aksjonærregisteroppgaven året etter trenger vedtaksdatoen."],
        ["Om egenkapitalen og likviditeten er forsvarlig etter utdelingen.", "Utbytte etter mellombalanse eller styrefullmakt.", "Hva du gjør når penger er tatt ut uten vedtak.", "Din personlige skatt."],
        [("asl", "8-1", "hva som kan deles ut"), ("asl", "8-2", "beslutning om utbytte"), ("asl", "8-3", "utbetaling innen seks måneder"), ("asl", "3-4", "forsvarlig egenkapital og likviditet"),
         ("asl", "3-7", "ulovlige utdelinger"), ("sktl", "10-11", "skatteplikt for utbytte")], pic="dividend")

chapter("fritaksmetoden", "Fritaksmetoden og tre prosent",
        "Fritaksmetoden og 3 %-regelen for holdingselskap, forklart med eksempel",
        "Hvorfor utbytte og aksjegevinster er skattefrie for et holdingselskap, når tre prosent av utbyttet likevel er skattepliktig, og unntaket ved eierandel over 90 prosent.",
        "Fritaksmetoden er grunnen til at holdingselskaper finnes: gevinst og utbytte på aksjer er i hovedsak skattefritt for et selskap. Treprosentregelen er haken.",
        f"""<h2>Hovedregelen</h2>
<p>Aksjeselskaper er fritatt for skatt på gevinst ved realisasjon av aksjer og på lovlig utdelt utbytte, og har ikke fradragsrett for tap (skatteloven § 2-38 første og andre ledd). Pengene kan altså bli stående i holdingselskapet og investeres videre uten at de skattlegges på veien.</p>
<h2>Tre prosent</h2>
<p>Tre prosent av utbytte som er fritatt etter fritaksmetoden, skal likevel anses som skattepliktig inntekt (§ 2-38 sjette ledd bokstav a). Regelen gjelder <strong>utbytte</strong>. Bokstav a nevner ikke gevinst.</p>
<h2>Unntaket: konsern over 90 %</h2>
<p>Treprosentregelen gjelder ikke for utbytte mottatt av et selskap i samme konsern som det utdelende, når vilkårene i § 10-4 første ledd er oppfylt (§ 2-38 sjette ledd bokstav c). § 10-4 krever at morselskapet eier mer enn ni tideler av aksjene og har en tilsvarende del av stemmene, og at kravene er oppfylt ved utgangen av inntektsåret.</p>
{table(["Eierandel", "Utbytte på 100 000 kr gir skattepliktig inntekt på"], [("Mer enn 90 %", "0 kr"), ("90 % eller lavere", "3 000 kr")])}
<h2>Eksempel</h2>
<p>Selskapet eier 40 % av et norsk aksjeselskap og får 100 000 kr i utbytte. Det har 1 500 kr i kostnader og 300 kr i renter fra banken.</p>
{table(["", "Beløp"], [("3 % av utbyttet", "3 000 kr"), ("Renteinntekter", "300 kr"), ("Driftskostnader", "− 1 500 kr"), ("Skattepliktig inntekt", "1 800 kr"), (f"Skatt, med 22 % som {NAME} regner med", "396 kr")])}
<p>I regnskapet viser året et overskudd på 98 404 kr: utbyttet og rentene, minus kostnadene og skatten. Forskjellen mellom regnskapsmessig resultat og skattepliktig inntekt er nettopp de 97 % som er fritatt.</p>
<h2>Hva som ikke omfattes</h2>
<ul>
<li>Inntekt på eierandeler i selskaper i lavskatteland utenfor EØS, og visse i lavskatteland innenfor EØS.</li>
<li>Utbytte og gevinst på eierandeler utenfor EØS når selskapet ikke har eid minst ti prosent av kapitalen og stemmene i to år.</li>
<li>Utbytte i den utstrekning det utdelende selskapet får fradrag for utdelingen.</li>
</ul>
<p>Alt dette står i § 2-38 tredje ledd, og er grunnen til at utenlandske aksjeposter bør til en regnskapsfører.</p>
<h2>Det som ikke er aksjeinntekt</h2>
<p>Renter fra banken er vanlig inntekt og fullt skattepliktige. Kostnadene er fradragsberettigede. Fritaksmetoden gjelder selskapet, ikke deg: tar du pengene videre ut, skattlegges det hos deg.</p>""",
        ["Regner treprosentregelen etter eierandelen du har oppgitt: mer enn 90 % gir ingen skattepliktig del, 90 % eller lavere gir tre prosent.",
         "Holder gevinst og tap ved salg av en eierpost utenfor skatteberegningen.",
         "Fører skattekostnad og betalbar skatt når skattepliktig inntekt blir positiv.",
         "Viser skatteberegningen steg for steg i gjennomgangen til regnskapsføreren."],
        ["Utenlandske aksjeposter og unntakene i tredje ledd.", "Når stemmeandelen er en annen enn eierandelen.", "Skattesatsen for året. Vi har ikke slått den opp i Stortingets skattevedtak."],
        [("sktl", "2-38", "fritaksmetoden, treprosentregelen i sjette ledd"), ("sktl", "10-4", "mer enn ni tideler av aksjene og stemmene")], pic="dividend")

chapter("skatt-og-underskudd", "Skatt og fremførbart underskudd",
        "Skattemelding for holdingselskap uten drift: skatt og fremførbart underskudd",
        "Slik regnes skatten for et passivt holdingselskap: renter pluss tre prosent av utbytte, minus kostnader og fremført underskudd. Og hvorfor et stille år gir null i skatt.",
        "I et stille år er rentene mindre enn gebyrene. Da blir skattepliktig inntekt negativ, skatten null, og underskuddet tar du med deg.",
        f"""<h2>Regnestykket</h2>
<ol>
<li>Tre prosent av mottatt utbytte, hvis eierandelen er 90 % eller lavere</li>
<li>pluss renteinntekter</li>
<li>minus driftskostnader og rentekostnader</li>
<li>minus underskudd fremført fra tidligere år</li>
<li>ganget med skattesatsen, hvis summen er positiv</li>
</ol>
<p>{NAME} regner med 22 % og runder skatten ned til hele kroner: «Ved beregning av skatte- og avgiftskrav avrundes beløpet ned til nærmeste hele krone» (skattebetalingsforskriften § 10-4-4). Satsen fastsettes av Stortinget for hvert år, og vi har ikke slått den opp.</p>
<h2>Et stille år</h2>
{table(["", "Beløp"], [("Renteinntekter", "38 kr"), ("Bankgebyrer", "− 125 kr"), ("Skattepliktig inntekt", "− 87 kr"), ("Skatt", "0 kr"), ("Underskudd til fremføring", "87 kr")])}
<h2>Fremføring</h2>
<p>Det gis fradrag for underskudd skattyteren har hatt i et tidligere år, og eldre underskudd skal være trukket fra i sin helhet før nyere (skatteloven § 14-6). Underskuddene samler seg altså opp, og brukes den dagen selskapet får en skattepliktig inntekt, for eksempel tre prosent av et utbytte.</p>
<p>Derfor må du vite hva det fremførbare underskuddet var ved inngangen til det første året du fører selv. Det står i fjorårets skattemelding.</p>
<h2>Når det blir skatt</h2>
<p>Blir skattepliktig inntekt positiv, skal skattekostnaden stå som egen linje i resultatregnskapet, etter resultat før skattekostnad og før årsresultatet (regnskapsloven § 6-1). I balansen står den som <strong>betalbar skatt</strong> 31.12. Betalingen året etter gjør opp gjelden og er ikke en ny kostnad.</p>
<h2>Regnskapsmessig og skattemessig er to ting</h2>
<p>Mottatt utbytte er hele inntekten i regnskapet, men bare tre prosent (eller null) i skattemeldingen. Gevinst ved salg av aksjer står i resultatet, men ikke i skattegrunnlaget. Skattemeldingen forklarer forskjellen.</p>
<h2>Kostnader som kanskje ikke gir fradrag</h2>
<p>{NAME} trekker fra alle driftskostnader. Betalinger til det offentlige, som forsinkelsesgebyr og tvangsmulkt, gir ikke alltid fradrag. De merkes, og er en sak for regnskapsføreren.</p>
<h2>Formue</h2>
<p>Skattemeldingen skal også ha formuesverdien av aksjene selskapet eier. Den står i RF-1088 fra hvert selskap, og kan ikke regnes ut fra banken.</p>""",
        ["Spør om fremførbart underskudd det første året, og fører det videre fra år til år.",
         "Regner skatten etter regnestykket over, og viser hvert steg i gjennomgangen.",
         "Viser beregnet skatt ved siden av ført skattekostnad når filene til skattemeldingen lages.",
         "Fører skattemeldingen i hele kroner, og avviser en balanse som ikke går opp.",
         "Merker betalinger til det offentlige som er ført som kostnad."],
        ["Skattesatsen for året.", "Om gebyrer og mulkt til det offentlige gir fradrag.", "Fremførbart underskudd når du tar over etter noen andre.", "Formuesverdien, hvis du ikke har fått RF-1088."],
        [("sktl", "14-6", "fremføring av underskudd"), ("sktl", "2-38", "tre prosent av utbytte"), ("rskl", "6-1", "skattekostnad som egen linje"), ("sktfvl", "8-2", "skattemeldingen")])

chapter("arsregnskapet", "Årsregnskapet",
        "Årsregnskap for holdingselskap: hva det inneholder, og hvem som signerer",
        "Årsregnskapet for et lite holdingselskap: resultatregnskap, balanse og noter, reglene for små foretak, signering av styret, og innsending til Regnskapsregisteret.",
        "Årsregnskapet er det offentlige dokumentet. Hvem som helst kan slå det opp i Brønnøysund, og det er det styret signerer.",
        f"""<h2>Tre deler</h2>
<p>Årsregnskapet skal inneholde resultatregnskap, balanse og noteopplysninger. Kontantstrømoppstilling kreves bare av mellomstore og store foretak (regnskapsloven § 3-2).</p>
<h2>Små foretak</h2>
<p>Et holdingselskap med noen aksjeposter er nesten alltid et lite foretak, og ofte et mikroforetak, etter tersklene i regnskapsloven § 1-5. Mikroforetak er de som ikke overskrider mer enn én av: balansesum 5 millioner kroner, salgsinntekter 10 millioner kroner, 10 årsverk. Små foretak har tersklene 84 millioner, 168 millioner og 50 årsverk. Små foretak kan følge unntaksreglene i loven (§ 3-1), og mikroforetak følger reglene for små foretak med mindre annet er fastsatt.</p>
<h2>Resultatregnskapet</h2>
<p>Oppstillingsplanen står i § 6-1. Et passivt holdingselskap bruker bare noen av linjene:</p>
{table(["Linje", "Hva som står der"], [
    ("Annen driftskostnad", "Bankgebyrer, gebyrer til Brønnøysund, regnskapsfører"),
    ("Inntekt på investering i datterselskap og tilknyttet selskap", "Utbytte fra eierposter på 20 % eller mer"),
    ("Inntekt på andre investeringer", "Utbytte fra mindre eierposter"),
    ("Annen finansinntekt", "Renter fra banken"),
    ("Annen finanskostnad", "Renter banken belaster kontoen"),
    ("Gevinst eller tap ved salg av aksjer", "En finanspost, når en eierpost er solgt"),
    ("Skattekostnad", "Når skattepliktig inntekt er positiv"),
    ("Årsresultat", "Det som legges til eller trekkes fra egenkapitalen"),
])}
<p class="fine">Hvilken linje i oppstillingsplanen gevinst og tap havner på i fila til Brønnøysund, har vi ikke kontrollert: se på det i gjennomgangen hvis du har solgt en eierpost.</p>
<h2>Balansen</h2>
<p>På den ene siden: aksjer i datterselskap, investeringer i tilknyttet selskap, andre aksjer og bankinnskudd. På den andre: aksjekapital, overkurs og annen egenkapital, og gjeld som lån fra aksjonær, avsatt utbytte, betalbar skatt og leverandørgjeld. De to sidene skal være like. Er de ikke det, er noe feil, og det skal finnes før noe sendes.</p>
<h2>Notene</h2>
<p>Notene er en del av årsregnskapet. Sender du med {NAME}, fylles det skjemaet har felt for, som antall årsverk (null). Eier selskapet «andre aksjer», skal årsregnskapet ha en note om aksjene som vedlegg. Den lager ikke {NAME} ennå, og da sendes årsregnskapet med Wenche, som lager notene og der du fyller inn det de trenger. Vi har ikke gått gjennom notekravene for små foretak paragraf for paragraf.</p>
<h2>Signering og fastsetting</h2>
<p>Årsregnskapet skal signeres av samtlige styremedlemmer, og av daglig leder hvis selskapet har en (§ 3-5). Det fastsettes av generalforsamlingen innen seks måneder etter årets slutt, og sendes til Regnskapsregisteret senest én måned etter fastsettingen (§§ 3-1 og 8-2).</p>""",
        ["Lager årsregnskapet til Brønnøysund (RR-0002) som fil, fra det kontrollerte regnskapet.",
         "Henter fastsettelsesdatoen fra møtedatoen i protokollen, og sier fra når protokollen mangler.",
         "Lager ikke filene når regnskapet ikke lenger følger av grunnlaget.",
         "Sender årsregnskapet når du ber om det (<code>ekorn send &lt;år&gt; aarsregnskap</code>). Det er levert når du har signert i Altinn med BankID.",
         "<strong>Lager ikke aksjenoten.</strong> Eier selskapet «andre aksjer», sendes ikke årsregnskapet fra {N}."],
        ["Notene, og hva et holdingselskap må opplyse om.", "Om selskapet trenger årsberetning. Vi har ikke slått opp reglene."],
        [("rskl", "1-5", "mikroforetak og små foretak"), ("rskl", "3-1", "plikt til å utarbeide årsregnskap"), ("rskl", "3-2", "årsregnskapets innhold"), ("rskl", "3-5", "signering"),
         ("rskl", "6-1", "oppstillingsplanen"), ("rskl", "8-2", "innsending")])

chapter("protokollen", "Protokollen",
        "Protokoll for generalforsamling i holdingselskap med én aksjonær",
        "Hva protokollen fra ordinær generalforsamling skal inneholde, forenklet behandling når du er eneste aksjonær, hvem som signerer, og de tre feilene folk gjør.",
        "Også et selskap med én eier holder generalforsamling. Protokollen er beviset, og den skal oppbevares så lenge selskapet finnes.",
        f"""<h2>Hva som skal skje</h2>
<p>Innen seks måneder etter utgangen av regnskapsåret skal selskapet holde ordinær generalforsamling. Den skal behandle og avgjøre godkjennelse av årsregnskapet, herunder utdeling av utbytte, og andre saker som hører under den (aksjeloven § 5-5).</p>
<h2>Forenklet behandling</h2>
<p>Dersom ingen aksjeeiere motsetter seg det, kan en sak behandles uten fysisk møte, også elektronisk (§ 5-7). Alle aksjeeiere skal få mulighet til å delta, og styremedlemmene skal få mulighet til å uttale seg. For en eneaksjonær som også er styret, er det den praktiske veien.</p>
<p>Protokollen skal da angi at saken er behandlet etter § 5-7 og tidspunktet, gjengi beslutningen, <strong>dateres og signeres av styrets leder</strong> eller den generalforsamlingen utpeker, og sendes til samtlige aksjeeiere (§ 5-7 a). I selskap med flere enn én aksjeeier skal den også angi stemmetallene.</p>
<h2>Ordinært møte</h2>
<p>Holdes generalforsamlingen som møte, skal protokollen angi tid og møteform, gjengi beslutningene med utfallet av avstemningene, og signeres av møtelederen og minst én annen person valgt blant dem som deltar (§ 5-16).</p>
<h2>Oppbevaring</h2>
<p>Protokollen skal oppbevares i hele selskapets levetid og holdes tilgjengelig for aksjeeierne (§§ 5-7 a og 5-16). Det er lenger enn resten av regnskapet.</p>
<h2>Hva den vanligvis sier</h2>
<ul>
<li>hvem som deltok, og at behandlingen var forenklet</li>
<li>at årsregnskapet for året ble godkjent</li>
<li>hvordan årsresultatet disponeres</li>
<li>om det deles ut utbytte, hvor mye, og når det betales</li>
<li>dato og signatur</li>
</ul>
<h2>Tre feil</h2>
<ul>
<li><strong>Feil dato.</strong> Skriv datoen møtet faktisk ble holdt. Den brukes som fastsettelsesdato for årsregnskapet, og som vedtaksdato for utbyttet året etter.</li>
<li><strong>Mer utbytte enn balansen tillater.</strong> {c("utbytte-og-dekning", "Utbytte og dekning")}.</li>
<li><strong>Protokoll skrevet etter at pengene gikk.</strong> Et vedtak dateres ikke tilbake.</li>
</ul>""",
        ["Spør om datoen generalforsamlingen ble holdt, og skriver protokollen fra det kontrollerte regnskapet.",
         "Daterer ikke fram i tid, og lager ikke filer til myndighetene hvis møtedatoen er før årsslutt.",
         "Skriver ikke over en protokoll du har rettet: den er din.",
         "Oppdager når protokollen er laget før regnskapet eller møtedatoen ble endret, og stopper låsen.",
         "Du må selv lese den, rette det som ikke stemmer med møtet, og signere."],
        ["Andre saker enn regnskap og utbytte: valg av styre, vedtektsendringer, fravalg av revisjon.", "Selskap med flere aksjonærer som ikke er enige."],
        [("asl", "5-5", "ordinær generalforsamling"), ("asl", "5-7", "forenklet generalforsamling"), ("asl", "5-7a", "protokoll ved forenklet behandling"), ("asl", "5-16", "protokoll")])

chapter("saf-t", "SAF-T og lovendringene",
        "SAF-T for holdingselskap: hva det er, og hva som endres fra 2027",
        "SAF-T Financial er standardformatet for å utlevere regnskapet. Hva som gjelder små aksjeselskaper i dag, hva som er vedtatt endret fra 2027 og 2030, og hva som er uavklart.",
        "SAF-T er formatet regnskapet utleveres i når noen ber om det. Ingen spør før det er kontroll, og da spør de fort.",
        f"""<h2>Hva det er</h2>
<p>SAF-T Financial er Skatteetatens standardformat for utveksling av regnskapsdata: en XML-fil med kontoplanen, saldoene og hver postering. Det er det regnskapssystemer eksporterer, og det andre systemer kan lese inn.</p>
<h2>Regelen i dag</h2>
<p>Bokførte opplysninger som i utgangspunktet er tilgjengelige elektronisk, skal være det i tre år og seks måneder etter regnskapsårets slutt (bokføringsloven § 13 b). De som skal ha opplysningene elektronisk tilgjengelig, skal kunne gjengi dem i standardisert form, altså SAF-T (bokføringsforskriften § 7-8).</p>
<p>Teksten vi leste {LOOKED_UP}, unntar bokføringspliktige med under 5 millioner kroner i omsetning fra kravet om elektronisk tilgjengelighet (forskriften § 7-7 tredje ledd). Men de som likevel har opplysningene elektronisk, omfattes av formatkravet (§ 7-8).</p>
<h2>Vedtatt endret</h2>
{table(["Fra", "Endring", "For et holdingselskap"], [
    ("1. januar 2027", "Unntaket under 5 millioner kroner faller bort. Et nytt unntak for svært lav omsetning gjelder ikke regnskapspliktige, altså ikke et AS", "Selskapet må kunne levere SAF-T på forespørsel"),
    ("1. januar 2027", "Elektronisk faktura mellom bokføringspliktige, med overgangstid ut 2029", "Selskapet sender ikke fakturaer, men mottar noen. Uavklart om det trenger mottak"),
    ("1. januar 2030", "Bokføring skal skje i et elektronisk regnskapssystem", f"Uavklart om {NAME} oppfyller definisjonen"),
])}
<p class="fine">Tabellen bygger på prosjektets egen gjennomgang av endringene i Norsk Lovtidend, ikke på tekst som har trådt i kraft. Tolkningen er vår, ikke en regnskapsførers. Få den bekreftet.</p>
<h2>Sikkerhetskopi er også et krav</h2>
<p>Det skal foreligge en sikkerhetskopi av elektronisk regnskapsmateriale. Den skal oppbevares adskilt fra originalen, og testes minst én gang i året (bokføringsforskriften § 7-2). {c("sikkerhetskopi", "Sikkerhetskopi")}.</p>
<h2>Hvorfor det er nyttig uansett</h2>
<p>SAF-T-fila er regnskapet ditt i et format som ikke tilhører noen leverandør. Bytter du verktøy, eller skal en regnskapsfører ta over, kan fila leses inn der.</p>""",
        ["Skriver hovedboken som SAF-T Financial hver gang året kontrolleres: versjon 1.30 til og med regnskapsåret 2026, 1.40 fra 2027.",
         "Tar med kontoene, eierne, leverandører når det er ført leverandørgjeld, og hvert bilag med henvisning til dokumentasjonen.",
         "Skriver aldri fødselsnummer i fila.",
         "Appen validerer ikke selv fila mot Skatteetatens skjema. Det gjør et utviklerskript, og prosjektets automatiske tester."],
        ["Hva endringene fra 2027 betyr for selskapet ditt.", "Om selskapet trenger mottak for elektronisk faktura.", f"Om {NAME} er et «elektronisk regnskapssystem» i lovens forstand fra 2030."],
        [("bokfl", "13b", "elektronisk tilgjengelighet"), ("bokff", "7-7", "elektronisk tilgjengelighet og unntaket"), ("bokff", "7-8", "gjengivelse i standardisert form"), ("bokff", "7-2", "sikkerhetskopi")])

chapter("lasing-og-oppbevaring", "Låsing og fem års oppbevaring",
        "Oppbevaring av regnskap i fem år: slik låser du et ferdig år",
        "Regnskapsmateriale skal oppbevares i fem år, sikret mot endring. Hva som må tas vare på, hvor, og hvordan et låst år med sjekksummer gjør endringer synlige.",
        "Et år som er sendt inn, skal ikke endres. Det skal kunne legges fram, slik det var, i fem år.",
        f"""<h2>Hva loven krever</h2>
<p>To av bokføringsprinsippene handler om dette: <strong>oppbevaring</strong>, i en form som opprettholder muligheten for å lese materialet, og <strong>sikring</strong> mot urettmessig endring, sletting eller tap (bokføringsloven § 4).</p>
<p>Årsregnskapet, spesifikasjonene og dokumentasjonen skal oppbevares i Norge i fem år etter regnskapsårets slutt. Materialet skal oppbevares ordnet, være betryggende sikret mot ødeleggelse, tap og endring, og kunne legges fram for kontrollmyndighetene i hele perioden i en form som muliggjør etterkontroll (§ 13).</p>
<h2>Hvor</h2>
<p>Hovedregelen er Norge. Elektronisk regnskapsmateriale kan oppbevares i et annet EØS-land, Storbritannia eller Sveits, men da skal skattekontoret informeres skriftlig om hva som oppbevares hvor, og materialet skal kunne skrives ut i Norge (bokføringsforskriften § 7-5). Legger du regnskapet i en skytjeneste, er det verdt å vite hvor den lagrer. {NAME} spør hvilket land hvert lagringssted ligger i, skriver brevet til skattekontoret når det er et annet EØS-land, Storbritannia eller Sveits, og avviser andre land.</p>
<h2>Hva som skal tas vare på</h2>
<ul>
<li>regnskapet og spesifikasjonene</li>
<li>bankfila og årsoppgaven fra banken</li>
<li>hvert bilag</li>
<li>protokollen (den i hele selskapets levetid)</li>
<li>det som ble sendt inn, og kvitteringene</li>
</ul>
<h2>Hva en lås er</h2>
<p>En lås er en liste med sjekksummen av hver fil i året, pluss utgående balanse og sjekksummen av forrige års lås. Endres en fil med så mye som et tegn, stemmer ikke sjekksummen lenger. Fordi hver lås peker på den forrige, henger årene sammen i en kjede: du kan ikke bytte ut ett år uten at det neste avslører det.</p>
<p>Låsen hindrer ingenting. Den gjør endringer <em>synlige</em>.</p>
<h2>Feil i et låst år</h2>
<p>Ikke endre det. Rett feilen med et bilag i det åpne året, med en forklaring som viser til det opprinnelige. Påvirker feilen skattemeldingen eller årsregnskapet som er sendt inn, kan det være nødvendig å sende inn på nytt. Det er en sak for regnskapsfører.</p>
<h2>Git, hvis du vil</h2>
<p>Du trenger ikke git. Men legger du mappa i et <strong>privat</strong> git-repo, får du historikk over hva regnskapet sa når. Bilagene, bankfila og filene med fødselsnummer holdes utenfor, så git er arbeidsboka, ikke arkivet.</p>""",
        ["<code>ekorn laas</code> låser året med SHA-256 av hver fil, utgående balanse og forrige års lås. Den spør først, fordi en lås ikke kan angres.",
         "Låser ikke før filene til myndighetene finnes, og advarer om påkrevde bilag som mangler.",
         "<code>ekorn kontroller</code> regner ut alt på nytt og sier fra om en fil er endret, slettet eller lagt til, eller om neste år ikke åpner med det forrige sluttet med.",
         "Skriver aldri nye filer i et låst år.",
         f"Legger krypterte kopier av det låste året på lagringsstedene dine, og kontrollerer dem hvert år. {c('sikkerhetskopi', 'Sikkerhetskopi')}.",
         "Fører en logg over alt som er gjort, med sjekksum av hver fil som ble skrevet."],
        ["En feil i et år som er sendt inn.", "Om oppbevaringen din oppfyller kravene, særlig i en utenlandsk skytjeneste."],
        [("bokfl", "4", "oppbevaring og sikring, nr. 8 og 9"), ("bokfl", "13", "oppbevaring i fem år"), ("bokff", "7-5", "oppbevaring i andre EØS-land"), ("asl", "5-16", "protokollen")], pic="lock")

chapter("sikkerhetskopi", "Sikkerhetskopi",
        "Sikkerhetskopi av regnskapet: kryptert, adskilt og testet",
        "Det skal finnes en sikkerhetskopi av elektronisk regnskapsmateriale, adskilt fra originalen og testet årlig. Slik legger {N} krypterte kopier på minst tre lagringssteder du velger, og kontrollerer dem hvert år.",
        "En maskin kan bli stjålet, og en disk kan dø. Regnskapet skal overleve begge deler i fem år.",
        f"""<h2>Kravet</h2>
<p>Det skal foreligge en sikkerhetskopi av elektronisk regnskapsmateriale. Den skal oppbevares <strong>adskilt fra originalen</strong>, og testing av kopien skal skje <strong>minimum en gang i året</strong>. Det skal også finnes en fortegnelse over hva som er kopiert, hvor ofte, og hvor original og kopi oppbevares (bokføringsforskriften § 7-2). Reglene om oppbevaringssted og sikring gjelder for kopien som for originalen.</p>
<h2>Tre spørsmål</h2>
<h3>Hva skal med?</h3>
<p>Alt i året: regnskapet, bankfila, bilagene, protokollen, SAF-T-fila og det som ble sendt inn. Bruker du git, husk at bilagene og bankfila ikke ligger der.</p>
<h3>Hvor skal den ligge?</h3>
<p>Et annet sted enn maskinen, og helst flere. {NAME} kaller dem lagringssteder, og ber om minst tre: med to kan ett forsvinne og det andre svikte før du merker det. Det kan være:</p>
<ul>
<li><strong>en mappe:</strong> en USB-disk, en NAS, eller en mappe Jottacloud eller Syncthing speiler</li>
<li><strong>S3-lagring</strong> hos en leverandør i Norge</li>
<li><strong>en venns lagringssted</strong>, med en invitasjonskode</li>
</ul>
<p>Er kopien kryptert, trenger ikke stedet være et du stoler på med innholdet. Det må fortsatt være innenfor det reglene om oppbevaringssted tillater: {NAME} avviser steder utenfor EØS, Storbritannia og Sveits.</p>
<h3>Kan den leses?</h3>
<p>En kopi som aldri er prøvd, er et håp. Åpne den minst én gang i året. Det er det årskontrollen gjør.</p>
<h2>Nøkkelen</h2>
<p>En kryptert kopi er verdiløs uten nøkkelen. Mister du både maskinen og nøkkelen, kan ingen lese kopiene, og det er i seg selv et problem for oppbevaringsplikten. Skriv ut gjenopprettingsarket, legg det et trygt sted, og legg det aldri sammen med kopiene.</p>
<h2>Regnskapsføreren</h2>
<p>Skal regnskapsføreren kunne lese kopiene, legger du til regnskapsførerens offentlige nøkkel. Da kan nye kopier leses av begge, men bare du kan endre lista over dem uten at det oppdages.</p>""",
        ["<code>ekorn ny-nokkel</code> lager krypteringsnøkkelen, én gang.",
         "<code>ekorn lager</code>, eller «Lagring» i vinduet, tar deg gjennom tre steg: velg hvor kopiene skal ligge, prøv stedet, og lag den første kopien.",
         "Lager kopiene når året er låst: hele året, også bilag og bankfil, kryptert med age. Hver kopi leses tilbake og sjekkes.",
         "Årskontrollen (<code>ekorn lager kontroller</code>, «Kontroller nå») henter, låser opp og sjekker hver kopi, og kopierer på nytt der en mangler eller er endret. Den minner deg på det når det er gått et år.",
         "Skriver fortegnelsen <code>fortegnelse.md</code>: hva som er kopiert, hvor ofte, hvor original og kopier ligger, og siste test.",
         "Lager gjenopprettingsarket (<code>ekorn lager gjenopprettingsark</code>), og gir regnskapsføreren lesetilgang (<code>ekorn lager regnskapsforer</code>).",
         "Sletter aldri en kopi før fem år etter regnskapsårets slutt."],
        ["Om en bestemt skytjeneste er et lovlig oppbevaringssted.", "Om brevet til skattekontoret er riktig utfylt, når et lagringssted ligger utenfor Norge."],
        [("bokff", "7-2", "sikkerhetskopi"), ("bokfl", "13", "oppbevaring"), ("bokff", "7-5", "oppbevaring utenfor Norge")], pic="private")

chapter("sporsmal-til-regnskapsforer", "Hva du spør regnskapsføreren om",
        "Hva bør jeg spørre regnskapsføreren om? Liste for holdingselskap",
        "Spørsmålene som gir mest for timen når en regnskapsfører ser over holdingselskapet ditt: åpningsbalanse, underskudd, utbetalinger til eier, fradrag og lovendringer.",
        "En god gjennomgang er en time med de riktige spørsmålene. Dette er dem vi ikke kan svare på for deg.",
        f"""<h2>Før møtet</h2>
<p>Send gjennomgangsfila, fjorårets fastsatte årsregnskap og fjorårets skattemelding. Si at regnskapet er ført etter en fast modell, og legg ved lenken til {a(u("accountant"), "siden for regnskapsføreren")}.</p>
<h2>Første år</h2>
<ul>
<li>Stemmer åpningsbalansen med fjorårets fastsatte regnskap?</li>
<li>Hva er fremførbart underskudd ved inngangen til året?</li>
<li>Er kostprisen på hver aksjepost riktig, også når aksjene ble skutt inn ved stiftelsen?</li>
<li>Har selskapet valgt bort revisjon, og er det registrert?</li>
<li>Er selskapet et passivt holdingselskap, eller er det noe i det som faller utenfor?</li>
</ul>
<h2>Penger mellom deg og selskapet</h2>
<ul>
<li>Er utbetalingene til meg riktig klassifisert?</li>
<li>Trenger låneavtalen styrebehandling etter aksjeloven § 3-8?</li>
<li>Er egenkapitalen og likviditeten forsvarlig etter utbyttet jeg vil ta?</li>
<li>Hvis penger er tatt ut uten vedtak: hva gjør vi nå?</li>
</ul>
<h2>Skatt</h2>
<ul>
<li>Er skatteberegningen riktig, og er satsen riktig for året?</li>
<li>Gir kostnadene som er merket, fradrag?</li>
<li>Er treprosentregelen brukt riktig for eierandelene mine?</li>
<li>Er det noe ved aksjepostene (utenlandske, nylig kjøpt, solgt) som faller utenfor fritaksmetoden?</li>
<li>Er formuesverdien av aksjene riktig?</li>
</ul>
<h2>Årsregnskapet</h2>
<ul>
<li>Hvilke noter må selskapet ha, og hva skal stå i dem?</li>
<li>Er datterselskap, tilknyttet selskap og andre aksjer riktig plassert?</li>
</ul>
<h2>Framover</h2>
<ul>
<li>Hva betyr endringene i bokføringsreglene fra 2027 for selskapet?</li>
<li>Må selskapet kunne ta imot elektronisk faktura?</li>
<li>Er måten jeg oppbevarer regnskapet på, god nok?</li>
<li>Hva gjør vi før regnskapsåret 2030, når bokføring skal skje i et elektronisk regnskapssystem?</li>
</ul>
<h2>Og ett til</h2>
<p>«Er det noe her du ville ført annerledes?» Svaret er verdt å høre, også når det er nei.</p>""",
        [f"Lager fila: <code>ekorn gjennomgang &lt;år&gt; --til &lt;fil&gt;</code>. {a(u('review'), 'Om gjennomgangen')}.",
         "Merker det den selv mener en regnskapsfører bør se på.",
         "Lar deg rette grunnlaget og kjøre veiviseren på nytt når noe blir funnet."],
        [], [], pic="accountant")

GLOSS = [
    ("Aksjonærregisteroppgaven", "Den årlige meldingen til Skatteetaten om hvem som eier aksjene i selskapet, endringer og utdelt utbytte. RF-1086."),
    ("Avsatt utbytte", "Utbytte styret har foreslått for regnskapsåret, og som står som kortsiktig gjeld 31.12 til det er vedtatt og utbetalt."),
    ("Betalbar skatt", "Skatten for året, som gjeld i balansen 31.12. Betales året etter."),
    ("Bilag", "Dokumentet som viser at en postering er berettiget: en faktura, en avtale, en protokoll, en utskrift fra banken."),
    ("Bundet egenkapital", "Aksjekapitalen og annen egenkapital som ikke kan deles ut som utbytte."),
    ("Datterselskap", "Et selskap holdingselskapet har bestemmende innflytelse over, som regel ved flertallet av stemmene."),
    ("Eierpost", "En aksjepost selskapet eier i et annet selskap."),
    ("Formuesverdi", "Den skattemessige verdien av aksjene selskapet eier. Står i RF-1088 fra hvert selskap."),
    ("Fremførbart underskudd", "Skattemessig underskudd fra tidligere år, som trekkes fra når selskapet får skattepliktig inntekt."),
    ("Fri egenkapital", "Det som kan deles ut: i et lite selskap i praksis overkurs og annen egenkapital, så lenge summen ikke blir negativ."),
    ("Fritaksmetoden", "Regelen om at et selskap er fritatt for skatt på aksjegevinster og utbytte. Skatteloven § 2-38."),
    ("Leverandørgjeld", "En regning for året som ikke var betalt 31.12."),
    ("Lån fra aksjonær", "Penger eieren har satt inn i selskapet, og som selskapet skylder tilbake."),
    ("Næringsspesifikasjonen", "Vedlegget til skattemeldingen der regnskapet settes opp slik Skatteetaten vil ha det. RF-1167."),
    ("Passivt holdingselskap", "Et selskap som eier aksjer i andre selskaper og ellers bare har bankkostnader og bankrenter."),
    ("Protokoll", "Det skriftlige referatet av generalforsamlingens beslutninger."),
    ("RF-1028", "Skattemeldingen for selskap."),
    ("RF-1088", "Skjemaet et aksjeselskap bruker for å oppgi verdien av aksjene sine, og som du som eier trenger tall fra."),
    ("RR-0002", "Skjemaet for årsregnskapet til Regnskapsregisteret."),
    ("SAF-T", "Standardformatet for å utlevere regnskapet elektronisk."),
    ("Sjablonregelen (tre prosent)", "At tre prosent av fritatt utbytte likevel er skattepliktig, unntatt i konsern med eierandel over 90 %."),
    ("Spesifikasjoner", "Oversiktene regnskapet skal kunne gi: alle posteringer i rekkefølge, per konto, per leverandør og uttak til eiere."),
    ("Åpningsbalanse", "Det som sto i balansen 31.12 året før det første året du fører selv."),
]

chapter("ordliste", "Ordliste",
        "Ordliste for holdingselskap: avsatt utbytte, fritaksmetoden, RF-1086 og resten",
        "Ordene du møter når du fører regnskap for et holdingselskap, forklart på vanlig norsk: avsatt utbytte, betalbar skatt, fritaksmetoden, RF-1086, SAF-T.",
        "Ordene du møter, i vanlig norsk. Du trenger ikke kunne dem for å bruke appen, men de står i papirene du signerer.",
        '<dl class="facts">' + "".join(f"<div><dt>{k}</dt><dd>{v}</dd></div>" for k, v in GLOSS) + "</dl>")


def nav(current):
    items = "".join(f'<li><a href="/{BASE}{ch["slug"]}/"{" aria-current=\"page\"" if ch["slug"] == current else ""}>{ch["short"]}</a></li>' for ch in CH)
    return f'<nav aria-label="Kapitler"><p class="chapters-h">{a("/" + BASE, "Regnskapsguiden")}</p><ol class="chapters">{items}</ol></nav>'


def page(i):
    ch = CH[i]
    out = f'<p class="crumbs">{a("/" + BASE, "Slik fører du regnskapet for et holdingselskap")} · kapittel {i + 1} av {len(CH)}</p>'
    out += page_head(ch["short"], ch["lede"], ch["pic"], "") if ch["pic"] else page_head(ch["short"], ch["lede"])
    body = ch["body"]
    if ch["does"]:
        body += f'<h2>Det {NAME} gjør med dette</h2>' + box("", ch["does"], "does").replace("<h3></h3>", "")
    if ch["ask"]:
        body += box("Avklar med regnskapsfører", ch["ask"], "warn")
    if ch["laws"]:
        # A chapter that says it has not looked something up does not also say it has read everything.
        unread = re.search(r"[Vv]i har ikke (slått|gått|kontrollert)|har vi ikke kontrollert", ch["body"] + " ".join(ch["ask"]))
        read = "" if unread else f"Lest i gjeldende tekst fra Lovdatas åpne data {LOOKED_UP}. "
        body += (f'<h2>Paragrafene</h2><ul class="laws">{"".join(law(*x) for x in ch["laws"])}</ul>'
                 f'<p class="fine">{read}Dette er en forklaring, ikke rådgivning, og lover endres. {a(u("limits"), "Grenser og ansvar")}.</p>')
    prev = f'<a href="/{BASE}{CH[i - 1]["slug"]}/"><span>Forrige</span>{CH[i - 1]["short"]}</a>' if i else ""
    nxt = f'<a class="next" href="/{BASE}{CH[i + 1]["slug"]}/"><span>Neste</span>{CH[i + 1]["short"]}</a>' if i + 1 < len(CH) else f'<a class="next" href="{u("check")}"><span>Videre</span>Passer selskapet ditt?</a>'
    body += f'<p class="pager">{prev}{nxt}</p>'
    return out + f'<div class="article">{nav(ch["slug"])}<article class="prose">{body}</article></div>' + closing()


def index():
    toc = "".join(f'<li><a href="/{BASE}{ch["slug"]}/"><b>{ch["short"]}</b><span>{ch["lede"]}</span></a></li>' for ch in CH)
    return page_head("Slik fører du regnskapet for et holdingselskap", f"Alt prosjektet har lært om å gjøre bøkene for et passivt holdingselskap, i {len(CH)} kapitler. Hvert kapittel sier hva du må gjøre, regelen bak, og hva {NAME} gjør med det.",
                     "guide", "Ekornet leser i en oppslått bok, med en stabel bøker, en liten ugle og fire permer på hylla") + f"""
<section class="more wide"><h2>Kapitlene</h2><ol class="toc">{toc}</ol></section>
<section class="more"><h2>Slik er guiden laget</h2><dl class="facts">
<div><dt>Paragrafene er lest</dt><dd>Hver lovhenvisning er slått opp i gjeldende tekst fra Lovdatas åpne data {LOOKED_UP}, og står nederst i kapitlet med lenke.</dd></div>
<div><dt>Det vi ikke vet, står det at vi ikke vet</dt><dd>Der teksten ikke avgjør saken, eller vi ikke har lest kilden, står det «avklar med regnskapsfører». Satser og gebyrbeløp gjengir vi ikke.</dd></div>
<div><dt>Den gjelder passive holdingselskaper</dt><dd>Selskaper som eier aksjer og har en bankkonto. Driftsselskaper har mange regler som ikke er nevnt her.</dd></div>
<div><dt>Den er ikke rådgivning</dt><dd>Guiden forklarer hvordan prosjektet har forstått reglene. Du har ansvaret for ditt eget regnskap.</dd></div>
</dl></section>
<section class="more"><h2>Før du bruker den</h2><div>{limits_line()}</div></section>""" + closing()


META[("no", "guide")] = ("Slik fører du regnskapet for et holdingselskap: guide i 16 kapitler",
                         "Regnskap for holdingselskap, gjort selv: året steg for steg, hva som føres, bilag, utbytte, lån fra eier, fritaksmetoden, skatt, frister, protokoll, SAF-T og oppbevaring.",
                         "Slik fører du regnskapet for et holdingselskap")


def build():
    out = [(BASE, "guide", index())]
    for i, ch in enumerate(CH):
        key = "guide:" + ch["slug"]
        META[("no", key)] = (ch["title"] + f" | {NAME}", ch["desc"], ch["short"])
        out.append((BASE + ch["slug"] + "/", key, page(i)))
    return out
