---
name: folio-import
description: Henter et regnskapsårs banktransaksjoner fra banken Folio med `ekorn folio <år>` og legger dem som <år>/bankeksport.csv. Bare lesing. Bruk når selskapets bank er Folio og eieren vil slippe å laste ned fila selv.
---

# Skill: folio-import

Appen gjør jobben: `ekorn folio <år>`. Din rolle er å lede eieren gjennom det.

1. **Nøkkelen settes opp av eieren**, ikke av deg. Mangler den, sier kommandoen hva som
   trengs: en API-nøkkel med lesetilgang fra app.folio.no/til/api-tilgang, lagt som
   `FOLIO_API_NOKKEL=<nøkkelen>` i `.env` i regnskapsmappa. Be aldri eieren lime nøkkelen
   inn i samtalen, og les aldri `.env` selv.
2. Kjør først `ekorn folio <år> --vis`, og les linjene for eieren. Ingenting skrives.
3. Har selskapet flere kontoer, vis lista og la eieren velge: `--konto <nummer eller navn>`.
4. Kjør `ekorn folio <år>`. Står det `AVVIK` mot saldoen, stopp og si det: eieren må
   kontrollere mot kontoutskriften før året føres. Rett aldri fila for hånd.
5. Fortsett med `veiviser`-skillen (`ekorn foer <år>`).

Hentingen leser bare, og overskriver aldri en bankeksport som finnes. Se `docs/folio.md`.
