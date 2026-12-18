# Skattemelding for upersonlige skattepliktige

Skatteetatens skjemaer og kodelister for skattemeldingen til et AS, fra
[Skatteetaten/skattemeldingen](https://github.com/Skatteetaten/skattemeldingen)
(Apache 2.0, se `LISENSER/`), hentet 2026-12-18 fra commit `b8f62bd`.

| Inntektsår | Skattemelding (RF-1028) | Næringsspesifikasjon (RF-1167) |
|---|---|---|
| til og med 2025 | `skattemeldingUpersonlig_v5_ekstern.xsd` | `naeringsspesifikasjon_v6_ekstern.xsd` |
| 2026 | `skattemeldingUpersonlig_v6_ekstern.xsd` | `naeringsspesifikasjon_v7_ekstern.xsd` |

`skattemeldingognaeringsspesifikasjonrequest_v2.xsd` er konvolutten de to sendes i, lik for
begge år. Skjemafilene er ikke endret.

`kodelister/` har kodene Bodil bruker, trukket ut av Skatteetatens kodelister med
`scripts/hent_kodelister.py`: én kode per linje, med norsk tekst. Appen bruker dem til å
avvise en kode som ikke finnes, før noe sendes.

Skatteetaten legger ut nye versjoner hvert år. Bodil stopper for et inntektsår den ikke har
skjemaene for, i stedet for å gjette. Testene i
`crates/core/tests/innsending_skattemelding.rs` validerer alt Bodil skriver mot skjemaene
(med `xmllint`, når det er installert; alltid i CI).

## Det skjemaet ikke kan si

Skjemaet kontrollerer form, ikke regning. Testen
`kanttilfeller_er_enten_avvist_eller_gyldige_etter_skjemaet` bygger 400 configer med
kantverdier (null, øre som runder hver vei, negative tall, beløp over 32 bit) og krever at
alt Bodil går med på å bygge er gyldig etter skjemaet for begge år, bare bruker koder som
finnes, og går opp i regnestykkene Skatteetaten kontrollerer: eiendeler = egenkapital og
gjeld, hver sum = postene den består av, egenkapitalavstemmingen, og årsresultat + tillegg
- fradrag = skattemessig resultat.

Letingen fant to ting som er rettet: beløp med øre ga summer som avvek med en krone fra
postene (hver post rundes nå til hele kroner før noe summeres), og en balanse som ikke går
opp ble bygget likevel (den avvises nå). Wenche 1.19.0 har begge. Fasiten i testene er
derfor Wenche matet med de avrundede tallene.
