-------------------------------- MODULE Rust --------------------------------
(***************************************************************************)
(* Holder Rust-utgaven av modellen (crates/core/src/modell.rs) lik         *)
(* Ekorn.tla. Rust kjører et hendelsesforløp og skriver ned tilstanden     *)
(* etter hvert steg, og for hver tilstand et knippe hendelser med svaret   *)
(* på om Rust ville tillatt dem. TLC kjører det samme forløpet her:        *)
(*                                                                         *)
(*   RustStemmer  tilstanden Rust kom til er den modellen kommer til       *)
(*   RustVakter   Rust tillater en hendelse hvis og bare hvis modellen     *)
(*                gjør det                                                 *)
(*                                                                         *)
(* Kjøres med scripts/rust_mot_tla.sh. Brukere av Ekorn trenger verken     *)
(* TLC eller Java: dette er en kontroll av koden, ikke av et regnskap.     *)
(***************************************************************************)
EXTENDS Spor

CONSTANTS
    Forventet,  \* Forventet[n]: Rusts tilstand før hendelse n
    Proever     \* Proever[n]: <<[h |-> hendelse, ok |-> tillatt i Rust], ...>>

RustStemmer ==
    LET f == Forventet[i]
    IN  /\ bal = f.bal
        /\ res = f.res
        /\ fremfoert = f.fremfoert
        /\ friEKSist = f.friEKSist
        /\ skattIB = f.skattIB
        /\ fjor = f.fjor
        /\ aarNr = f.aarNr
        /\ saldo = f.saldo
        /\ ub = f.ub

RustVakter ==
    \A n \in 1..Len(Proever[i]) :
        (ENABLED Utfoer(Proever[i][n].h)) = Proever[i][n].ok

=============================================================================
