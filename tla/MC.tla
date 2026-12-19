--------------------------------- MODULE MC ---------------------------------
(***************************************************************************)
(* Modellsjekk av Ekorn.tla innenfor små grenser. Kjør:                    *)
(*   java -cp tla2tools.jar tlc2.TLC -config MC.cfg MC.tla                 *)
(*                                                                         *)
(* Beløpene er små og valgt slik at avrundingen i skatteberegningen, taket *)
(* på nedbetaling og dekningskravet for utbytte alle blir truffet.         *)
(* Vranglås er forventet og sjekkes ikke: et år der utdelingen mangler     *)
(* dekning kan ikke avsluttes, og det er meningen.                         *)
(***************************************************************************)
EXTENDS Ekorn

CONSTANTS MaksAar, MaksSteg

VARIABLE steg   \* hendelser hittil i inneværende år, for å begrense søket

Belop == {1, 10}

MCHendelser ==
         [type : {"innskudd_eier", "nedbetaling_laan", "utbetaling_avsetning",
                  "utbytte_vedtatt", "renteinntekt", "debetrente", "driftskostnad",
                  "skatt_betalt", "skatt_ikke_krevd", "leverandor_betalt"},
          belop : Belop]
    \cup [type : {"utbytte_mottatt"}, belop : {40}, andel : {1000, 2000, 9000, 9001}]
    \cup [type : {"kjop"}, belop : {10}, kategori : Kategorier]
    \cup [type : {"salg"}, belop : {1, 10}, kost : {10}, kategori : Kategorier]
    \cup [type : {"aarsslutt"}, ubetalt : {0, 1}, avsetning : {0, 10}]

\* Nystiftet selskap: aksjekapitalen står i banken.
MCAapning == [bank |-> 30, datter |-> 0, tilknyttet |-> 0, andre |-> 0, aksjekapital |-> 30,
              overkurs |-> 0, annenEK |-> 0, laan |-> 0, lev |-> 0, skatt |-> 0,
              avsatt |-> 0, fremfoert |-> 0]

MCInit == Init /\ steg = 0

MCNext ==
    \E h \in Hendelser :
        /\ Utfoer(h)
        /\ aarNr < MaksAar
        /\ IF h.type = "aarsslutt"
           THEN steg' = 0
           ELSE steg < MaksSteg /\ steg' = steg + 1

MCSpec == MCInit /\ [][MCNext]_<<vars, steg>>

=============================================================================
