# RR-0002 Årsregnskapet

Skjemaene Brønnøysundregistrenes tjeneste for årsregnskapet (`brg/aarsregnskap-vanlig-202406`)
selv oppgir for de to datamodellene, hentet 2026-12-26 fra
`https://brg.apps.altinn.no/brg/aarsregnskap-vanlig-202406/api/jsonschema/<modell>`:

- `RR0002H_M.schema.json` (`Hovedskjema`, dataFormatId 1266, versjon 51820)
- `RR0002U_M.schema.json` (`Underskjema`, dataFormatId 758, versjon 51980)

Filene er ikke endret. De er JSON Schema laget av tjenestens XSD, og har med seg det XSD-en
sier: `@xsdAttribute` for attributter, `@xsdMinOccurs` og `@xsdMaxOccurs` for hvor mange
ganger et element kan stå, og rekkefølgen på elementene. Selve XSD-en ligger ikke åpent.

Testen `crates/core/tests/innsending_aarsregnskap_skjema.rs` går gjennom alt Ekorn skriver
og krever at hvert element finnes der det står, i skjemaets rekkefølge, med skjemaets
`orid`, og at det som er påkrevd er med. Regnestykkene Brønnøysund kontrollerer ved
innsending står ikke i skjemaet, og er ikke dekket av testen.
