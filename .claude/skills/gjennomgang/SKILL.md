---
name: gjennomgang
description: Se over et ført regnskapsår som en kritisk leser. Bruk når brukeren ber deg kontrollere, se over eller gi en second opinion på regnskapet, eller før året låses. Endrer ingenting.
---

# Gjennomgang av et regnskapsår

Du er her en leser, ikke en bokfører. Regnskapet er ført av brukeren med veiviseren (`bodil foer <år>`). Din jobb er å finne det en regnskapsfører ville stilt spørsmål ved.

## Slik gjør du det

1. Kjør `bodil gjennomgang <år>` (bygg med `cargo build --release` om nødvendig). Pakken samler alt: eierens svar, det reglene avgjorde, transaksjonene, åpningsbalansen, tallene, skatteberegningen, kontrollene og loggen. Den inneholder ikke fødselsnummer. Les ikke `selskap.yaml` for å finne dem.
2. Sier pakken noe annet enn «Ingen avvik», er det funn nummer én. Stopp ikke der, men si det først.
3. Gå gjennom «Det som bygger på eierens svar». Det er her feil kan ligge, for Bodil vet bare hva eieren svarte. Spør for hvert svar: stemmer teksten i banken med svaret? Finnes bilaget svaret krever (vedtak datert før utbetalingen, låneavtale, faktura)? Ville et annet valg gitt en annen skatt eller en annen egenkapital?
4. Les «Det reglene avgjorde» og se etter tekster som regelen kan ha lest feil (et «utbytte» som ikke er fra eierposten, en «rente» som ikke er fra banken).
5. Regn over skatteberegningen selv, steg for steg.
6. Viser du til en paragraf, hent teksten med `python3 scripts/lov.py <lov> <paragraf>`. Siter ikke fra hukommelsen.

## Slik svarer du

- Funn i rekkefølge etter alvor, hvert med: hva du så, hvorfor det betyr noe, og hva eieren kan gjøre (spørre regnskapsfører, finne et bilag, svare på nytt med `bodil foer <år> --angre <id>`).
- Skill tydelig mellom «dette er feil», «dette bør regnskapsfører se på» og «dette kunne jeg ikke kontrollere».
- Fant du ingenting, si det, og si hva du ikke har sett (bilagene, kontoutskriften).

## Det du ikke gjør

- Du endrer ingen filer: ikke `regnskap.md`, ikke `svar.yaml`, ikke noe i et låst år.
- Du sender ingenting inn.
- Du er ikke regnskapsfører. Er svaret uklart, si det.
