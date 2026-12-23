------------------------------ MODULE Innsending ------------------------------
(***************************************************************************)
(* Innsendingen fra Ekorn til myndighetene, som en tilstandsmaskin.         *)
(*                                                                         *)
(* Tre dokumenter sendes hver for seg, i hvert sitt flyt av kall:           *)
(*   aksjonaerregister: hovedskjema, underskjema, bekreft                  *)
(*                      (først bekreftelsen gjør oppgaven levert)          *)
(*   aarsregnskap:      opprett instans, last opp, neste                   *)
(*                      (da ligger den til signering, eieren signerer      *)
(*                      selv i Altinn med BankID)                          *)
(*   skattemelding:     valider, opprett instans, last opp, neste          *)
(*                      (neste leverer den)                                *)
(*                                                                         *)
(* Hvert kall kan gå bra, få et feilsvar, eller miste svaret. Et mistet     *)
(* svar betyr at kallet kanskje kom fram og kanskje ikke: myndigheten kan   *)
(* ha gjort det, uten at Ekorn får vite det.                               *)
(*                                                                         *)
(* Modellen skiller mellom det som er sant hos myndigheten (server) og det  *)
(* Ekorn har skrevet ned (kvittering, usikker). Invariantene sier at Ekorn  *)
(* aldri sier mer enn det vet, og aldri mindre enn det må:                 *)
(*   - en kvittering finnes bare for det som faktisk er levert             *)
(*   - et levert dokument uten kvittering er alltid merket usikkert        *)
(*   - en tidligere kvittering forsvinner ikke fordi et nytt forsøk feiler *)
(*   - et låst år får ingen nye filer                                      *)
(*   - produksjon krever at året er uten avvik, at påkrevde bilag er der,  *)
(*     og at eieren har skrevet org.nr.                                    *)
(*   - eieren får aldri to årsregnskap til signering for samme år          *)
(*                                                                         *)
(* Dette er en kontroll av utformingen. Brukere av Ekorn trenger den ikke.  *)
(***************************************************************************)
EXTENDS Naturals, Sequences, FiniteSets

CONSTANTS
    MaksVersjon,   \* hvor mange ganger eieren kan endre grunnlaget
    MaksForsoek    \* hvor mange forsøk per dokument, for å begrense søket

Dok == {"aksjonaerregister", "aarsregnskap", "skattemelding"}

Steg(d) ==
    CASE d = "aksjonaerregister" -> <<"hoved", "under", "bekreft">>
      [] d = "aarsregnskap"      -> <<"opprett", "last_opp", "neste">>
      [] d = "skattemelding"     -> <<"valider", "opprett", "last_opp", "neste">>

Altinn(d) == d \in {"aarsregnskap", "skattemelding"}

Utfall == {"ok", "feil", "mistet"}

VARIABLES
    miljo,       \* "test" eller "prod"
    versjon,     \* grunnlaget i årsmappa (regnskap, svar, filer) endres -> ny versjon
    avvik,       \* status har avvik
    bilagOk,     \* påkrevde bilag er lagt ved
    laast,       \* <år>/laast.json finnes
    sender,      \* dokumentet som sendes nå, eller "ingen" (én sending om gangen per år)
    steg,        \* [Dok -> 0..Len(Steg(d))]: neste kall i flyten, 0 = ikke i gang
    sendtVersjon,\* [Dok -> versjon]: versjonen forsøket som er i gang sender
    kvittering,  \* [Dok -> 0..MaksVersjon]: versjonen kvitteringen gjelder, 0 = ingen
    usikker,     \* [Dok -> BOOLEAN]: et svar ble mistet etter at noe kan ha kommet fram
    forsoek,     \* [Dok -> Nat]
    \* Hos myndigheten:
    levert,      \* [Dok -> BOOLEAN]: aksjonaerregister bekreftet / skattemelding levert
    tilSignering,\* antall årsregnskap som ligger til signering i Altinn
    signert,     \* årsregnskapet er signert av eieren
    \* Spor for invariantene:
    skrevetEtterLaas,
    sendtUtenPort

vars == <<miljo, versjon, avvik, bilagOk, laast, sender, steg, sendtVersjon,
          kvittering, usikker, forsoek, levert, tilSignering, signert,
          skrevetEtterLaas, sendtUtenPort>>

Init ==
    /\ miljo \in {"test", "prod"}
    /\ versjon = 1
    /\ avvik \in BOOLEAN
    /\ bilagOk \in BOOLEAN
    /\ laast = FALSE
    /\ sender = "ingen"
    /\ steg = [d \in Dok |-> 0]
    /\ sendtVersjon = [d \in Dok |-> 0]
    /\ kvittering = [d \in Dok |-> 0]
    /\ usikker = [d \in Dok |-> FALSE]
    /\ forsoek = [d \in Dok |-> 0]
    /\ levert = [d \in Dok |-> FALSE]
    /\ tilSignering = 0
    /\ signert = FALSE
    /\ skrevetEtterLaas = FALSE
    /\ sendtUtenPort = FALSE

(* Porten foran en sending. I produksjon skal året være uten avvik, ha     *)
(* påkrevde bilag, og eieren skal ha skrevet org.nr. (orgnr). I test       *)
(* holder det å skrive «send».                                             *)
Port(orgnr) == miljo = "test" \/ (~avvik /\ bilagOk /\ orgnr)

(* Et årsregnskap som kanskje ligger til signering, sendes ikke på nytt     *)
(* før eieren har sett etter i Altinn: ellers kan det ligge to.            *)
KanStarte(d) ==
    /\ sender = "ingen"
    /\ ~laast
    /\ forsoek[d] < MaksForsoek
    /\ ~(d = "aarsregnskap" /\ (usikker[d] \/ kvittering[d] # 0))

Start(d, orgnr) ==
    /\ KanStarte(d)
    /\ Port(orgnr)
    /\ sender' = d
    /\ steg' = [steg EXCEPT ![d] = 1]
    /\ sendtVersjon' = [sendtVersjon EXCEPT ![d] = versjon]
    /\ forsoek' = [forsoek EXCEPT ![d] = @ + 1]
    /\ sendtUtenPort' = (sendtUtenPort \/ ~(miljo = "test" \/ (~avvik /\ bilagOk /\ orgnr)))
    /\ UNCHANGED <<miljo, versjon, avvik, bilagOk, laast, kvittering, usikker,
                   levert, tilSignering, signert, skrevetEtterLaas>>

\* Det myndigheten gjør når siste kall kommer fram.
Fullfoer(d) ==
    IF d = "aarsregnskap"
    THEN /\ tilSignering' = tilSignering + 1
         /\ UNCHANGED levert
    ELSE /\ levert' = [levert EXCEPT ![d] = TRUE]
         /\ UNCHANGED tilSignering

\* Forsøket er over. Kvitteringen skrives i <år>/innsending/.
Avslutt(d) ==
    /\ sender' = "ingen"
    /\ steg' = [steg EXCEPT ![d] = 0]

Skriv == skrevetEtterLaas' = (skrevetEtterLaas \/ laast)

(* Et kall som ikke er det siste. Går det galt, er ingenting levert: et     *)
(* hovedskjema uten bekreftelse, eller en instans uten «neste», regnes      *)
(* ikke som levert. Kvitteringen fra et tidligere forsøk står.             *)
Kall(d, u) ==
    /\ sender = d
    /\ steg[d] \in 1..(Len(Steg(d)) - 1)
    /\ IF u = "ok"
       THEN /\ steg' = [steg EXCEPT ![d] = @ + 1]
            /\ UNCHANGED <<sender, skrevetEtterLaas>>
       ELSE /\ Avslutt(d) /\ Skriv
    /\ UNCHANGED <<miljo, versjon, avvik, bilagOk, laast, sendtVersjon, kvittering,
                   usikker, forsoek, levert, tilSignering, signert, sendtUtenPort>>

(* Det siste kallet: bekreft eller neste.                                  *)
SisteKall(d, u) ==
    /\ sender = d
    /\ steg[d] = Len(Steg(d))
    /\ Avslutt(d)
    /\ Skriv
    /\ CASE u = "ok" ->
              /\ Fullfoer(d)
              /\ kvittering' = [kvittering EXCEPT ![d] = sendtVersjon[d]]
              /\ usikker' = [usikker EXCEPT ![d] = FALSE]
         [] u = "feil" ->
              /\ UNCHANGED <<kvittering, usikker, levert, tilSignering>>
         [] u = "mistet" ->
              \* Kanskje kom det fram. Ekorn vet ikke, og sier det.
              /\ \/ Fullfoer(d)
                 \/ UNCHANGED <<levert, tilSignering>>
              /\ usikker' = [usikker EXCEPT ![d] = TRUE]
              /\ UNCHANGED kvittering
    /\ UNCHANGED <<miljo, versjon, avvik, bilagOk, laast, sendtVersjon, forsoek,
                   signert, sendtUtenPort>>

(* Eieren har sett etter i Altinn-innboksen og sier hva som står der. Står  *)
(* det levert, skriver Ekorn kvitteringen. Det er et svar, ikke et gjett.   *)
SettEtter(d) ==
    /\ sender = "ingen"
    /\ usikker[d]
    /\ ~laast
    /\ usikker' = [usikker EXCEPT ![d] = FALSE]
    /\ LET fant == IF d = "aarsregnskap" THEN tilSignering > 0 \/ signert ELSE levert[d]
       IN kvittering' = IF fant THEN [kvittering EXCEPT ![d] = sendtVersjon[d]] ELSE kvittering
    /\ Skriv
    /\ UNCHANGED <<miljo, versjon, avvik, bilagOk, laast, sender, steg, sendtVersjon,
                   forsoek, levert, tilSignering, signert, sendtUtenPort>>

(* Eieren signerer i Altinn med BankID. Ekorn ser det ikke.                *)
Signer ==
    /\ tilSignering > 0
    /\ ~signert
    /\ signert' = TRUE
    /\ UNCHANGED <<miljo, versjon, avvik, bilagOk, laast, sender, steg, sendtVersjon,
                   kvittering, usikker, forsoek, levert, tilSignering,
                   skrevetEtterLaas, sendtUtenPort>>

(* Eieren endrer grunnlaget (kjører veiviseren på nytt, legger ved bilag).  *)
(* Også mens noe sendes: sendingen har allerede lest filene den sender.     *)
Endre ==
    /\ ~laast
    /\ versjon < MaksVersjon
    /\ versjon' = versjon + 1
    /\ avvik' \in BOOLEAN
    /\ bilagOk' \in BOOLEAN
    /\ UNCHANGED <<miljo, laast, sender, steg, sendtVersjon, kvittering, usikker,
                   forsoek, levert, tilSignering, signert, skrevetEtterLaas, sendtUtenPort>>

(* Eieren låser året. Ikke mens noe sendes: kvitteringen skrives i årsmappa. *)
(* Er det usikkert om noe kom fram, må det avklares først: etterpå kan      *)
(* Ekorn verken skrive kvitteringen eller sende på nytt.                    *)
Laas ==
    /\ ~laast
    /\ sender = "ingen"
    /\ \A d \in Dok : ~usikker[d]
    /\ laast' = TRUE
    /\ UNCHANGED <<miljo, versjon, avvik, bilagOk, sender, steg, sendtVersjon,
                   kvittering, usikker, forsoek, levert, tilSignering, signert,
                   skrevetEtterLaas, sendtUtenPort>>

Next ==
    \/ \E d \in Dok, o \in BOOLEAN : Start(d, o)
    \/ \E d \in Dok, u \in Utfall : Kall(d, u) \/ SisteKall(d, u)
    \/ \E d \in Dok : SettEtter(d)
    \/ Signer
    \/ Endre
    \/ Laas

Spec == Init /\ [][Next]_vars

-----------------------------------------------------------------------------
(* Det Ekorn viser for et dokument. Dette er det status, vinduet og         *)
(* terminalen bygger på.                                                    *)
Vist(d) ==
    IF sender = d THEN "sender"
    ELSE IF usikker[d] THEN "usikker"
    ELSE IF kvittering[d] = 0 THEN "ikke_sendt"
    ELSE IF kvittering[d] # versjon THEN "sendt_men_endret"
    ELSE "sendt"

TypeOK ==
    /\ miljo \in {"test", "prod"}
    /\ sender \in Dok \cup {"ingen"}
    /\ \A d \in Dok : steg[d] \in 0..Len(Steg(d))
    /\ \A d \in Dok : kvittering[d] \in 0..MaksVersjon
    /\ \A d \in Dok : (steg[d] # 0) <=> (sender = d)

\* En kvittering finnes bare for det som faktisk er levert.
KvitteringErSann ==
    \A d \in Dok : kvittering[d] # 0 =>
        IF d = "aarsregnskap" THEN tilSignering > 0 ELSE levert[d]

\* Er noe levert uten at Ekorn har kvittering, sier Ekorn at det er usikkert.
IngenStilleLevering ==
    \A d \in Dok \ {"aarsregnskap"} :
        (levert[d] /\ kvittering[d] = 0 /\ sender # d) => usikker[d]

IngenStilleSignering ==
    (tilSignering > 0 /\ kvittering["aarsregnskap"] = 0 /\ sender # "aarsregnskap")
        => usikker["aarsregnskap"]

\* «Sendt» betyr at det som ligger hos myndigheten er det som står i mappa nå.
SendtErGjeldende ==
    \A d \in Dok : Vist(d) = "sendt" => kvittering[d] = versjon

\* Et låst år får ingen nye filer.
LaastErLaast == ~skrevetEtterLaas

\* Et låst år har ingenting som er usikkert.
LaastErAvklart == laast => \A d \in Dok : ~usikker[d]

\* Produksjon bare gjennom porten.
IngenSendingUtenPort == ~sendtUtenPort

\* Eieren får aldri to årsregnskap til signering.
EnTilSignering == tilSignering <= 1

\* Bare én sending om gangen.
EnOmGangen == Cardinality({d \in Dok : steg[d] # 0}) <= 1

-----------------------------------------------------------------------------
(* Motprøver: hver av disse skal TLC finne et brudd på, ellers sier         *)
(* modellsjekken ikke noe. De brukes av scripts/innsending_tla.sh.          *)
KanLevere == \A d \in Dok : ~levert[d]
KanSigneres == ~signert
KanBliUsikker == \A d \in Dok : ~usikker[d]
KanBliEndretEtterSending == \A d \in Dok : Vist(d) # "sendt_men_endret"
=============================================================================
