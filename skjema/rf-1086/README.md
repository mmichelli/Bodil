# RF-1086 Aksjonærregisteroppgaven

Skatteetatens skjemaer for aksjonærregisteroppgaven, slik de ligger i
[Skatteetaten/api-dokumentasjon](https://github.com/Skatteetaten/api-dokumentasjon)
under `static/download/` (hentet 2026-12-18, commit `e8d81233`):

- `aksjonaerregisteroppgaveHovedskjema.xsd` (RF-1086)
- `aksjonaerregisteroppgaveUnderskjema.xsd` (RF-1086-U, ett per aksjonær)

Filene er ikke endret. Testene i `crates/core/tests/innsending_aksjonaerregister.rs`
validerer alt Ekorn skriver mot dem (med `xmllint`, når det er installert; alltid i CI).
