# Skattemelding for upersonlige skattepliktige

Skatteetatens skjemaer for skattemeldingen til et AS, slik Wenche 1.19.0 leverer dem
(`wenche/xsd/`, opprinnelig fra Skatteetatens skattemeldingsdokumentasjon):

- `skattemeldingUpersonlig_v5_ekstern.xsd` (RF-1028)
- `naeringsspesifikasjon_v6_ekstern.xsd` (RF-1167)
- `skattemeldingognaeringsspesifikasjonrequest_v2.xsd` (konvolutten de to sendes i)

Filene er ikke endret. Testene i `crates/core/tests/innsending_skattemelding.rs`
validerer alt Bodil skriver mot dem (med `xmllint`, når det er installert; alltid i CI).
