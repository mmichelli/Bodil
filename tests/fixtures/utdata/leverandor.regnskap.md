# Regnskap 2025, Eksempel Holding AS

Syntetisk fixture for `tests/test_tla_sjekk.py`, bygget fra `bankeksport.example.csv`
og `selskap.example.yaml`. Samme år som `tests/fixtures/config.golden.yaml`.

## Resultatregnskap
| Post | 2025 | 2024 |
|---|--:|--:|
| Salgsinntekter | 0 | 0 |
| Andre driftsinntekter | 0 | 0 |
| Lønnskostnader | 0 | 0 |
| Avskrivninger | 0 | 0 |
| Andre driftskostnader | 125 | 100 |
| Utbytte fra datterselskap | 12 500 | 0 |
| Utbytte fra andre aksjer | 0 | 0 |
| Gevinst ved realisasjon av aksjer | 0 | 0 |
| Andre finansinntekter (renteinntekter) | 38 | 0 |
| Rentekostnader | 0 | 0 |
| Tap ved realisasjon av aksjer | 0 | 0 |
| Andre finanskostnader | 0 | 0 |
| Skattekostnad | 64 | 0 |
| **Årsresultat** | 12 349 | -100 |

## Balanse per 31.12
### Eiendeler
| Post | 2025 | 2024 |
|---|--:|--:|
| Aksjer i datterselskap | 0 | 0 |
| Andre aksjer | 50 000 | 50 000 |
| Langsiktige fordringer | 0 | 0 |
| Kortsiktige fordringer | 0 | 0 |
| Bankinnskudd | 67 413 | 45 000 |
| **Sum eiendeler** | 117 413 | 95 000 |

### Egenkapital og gjeld
| Post | 2025 | 2024 |
|---|--:|--:|
| Aksjekapital | 30 000 | 30 000 |
| Overkursfond | 0 | 0 |
| Annen egenkapital | 17 349 | 15 000 |
| Lån fra aksjonær | 70 000 | 50 000 |
| Andre langsiktige lån | 0 | 0 |
| Leverandørgjeld | 0 | 0 |
| Betalbar skatt | 64 | 0 |
| Skyldige offentlige avgifter | 0 | 0 |
| Avsatt utbytte | 0 | 0 |
| Annen kortsiktig gjeld | 0 | 0 |
| **Sum egenkapital og gjeld** | 117 413 | 95 000 |

## Skattemessig
| Post | 2025 |
|---|--:|
| Fremførbart underskudd 01.01 (fjorårets «Underskudd til fremføring neste år», eller fjorårets skattemelding) | 0 |
| Mottatt utbytte (datterselskap og andre aksjer) | 12 500 |
| Skattepliktig del av utbyttet (3 %-sjablon, 0 ved eierandel over 90 %) | 375 |
| Renteinntekter (fullt skattepliktig) | 38 |
| Driftskostnader og rentekostnader (fradrag) | 125 |
| Gevinst (+) / tap (−) ved realisasjon av aksjer, holdt utenfor (fritaksmetoden) | 0 |
| Skattepliktig inntekt før fradrag | 288 |
| Anvendt fremført underskudd | 0 |
| Skattepliktig inntekt | 288 |
| Beregnet skatt (22 %) | 64 |
| **Underskudd til fremføring neste år** | 0 |

## Utbytte
| Post | 2025 |
|---|--:|
| Utestående avsatt utbytte 01.01 | 0 |
| Utbetalt i året mot den avsetningen | 0 |
| Utbytte vedtatt og utbetalt i året (uten forutgående avsetning) | 10 000 |
| Avsatt for året (styrets forslag, vedtas i protokollen) | 2 000 |
| **Utestående avsatt utbytte 31.12** | 0 |

## Ubetalte regninger per 31.12
| Leverandør | Fakturadato | Beløp |
|---|---|--:|
| Ingen | | |

| Post | 2025 |
|---|--:|
| Leverandørgjeld 01.01 | 0 |
| Betalt i året | 0 |
| Ubetalte regninger per 31.12 | 1 500 |
| **Leverandørgjeld 31.12** | 0 |

## Transaksjonslogg
| Dato | Beskrivelse | Beløp | Klassifisert som |
|---|---|--:|---|
| 2025-01-15 | Gebyr kontohold | -50 | Andre driftskostnader |
| 2025-03-31 | Utbytte fra Fjordheim Teknologi AS | 12 500 | Utbytte fra datterselskap (25 %) |
| 2025-04-02 | Innskudd fra eier | 20 000 | Lån fra aksjonær (innskudd) |
| 2025-06-15 | Utbytte til aksjonaer | -10 000 | Utbytte vedtatt i året |
| 2025-09-30 | Gebyr betaling | -25 | Andre driftskostnader |
| 2025-10-01 | Salg <aksjer> & co | 20 000 | Salg av eierpost (andre aksjer, kostpris 25 000) |
| 2025-12-31 | Gebyr kontohold | -50 | Andre driftskostnader |
| 2025-12-31 | Renter | 38 | Andre finansinntekter |

## Merknader
- Balansekontroll: sum eiendeler = sum EK og gjeld (✓)
- Utbyttet på 10 000 er vedtatt i løpet av året og har dekning i fjorårets balanse.
