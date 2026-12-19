# Spesifikasjoner 2025, Eksempel Holding AS

Laget av Ekorn fra hovedboken bokføringsmodellen førte. Ikke rediger for hånd: rett `regnskap.md` og kjør sjekken på nytt.

## Bokføringsspesifikasjon

| Bilag | Dato | Dokumentasjon | Tekst | Konto | Debet | Kredit |
|--:|---|---|---|---|--:|--:|
| 1 | 2025-01-15 | Bankeksport 2025 nr. 1 | Gebyr kontohold | 7790 Andre driftskostnader | 50 |  |
| 1 | 2025-01-15 | Bankeksport 2025 nr. 1 | Gebyr kontohold | 1920 Bankinnskudd |  | 50 |
| 2 | 2025-03-31 | Bankeksport 2025 nr. 2 | Utbytte fra Fjordheim Teknologi AS | 1920 Bankinnskudd | 12 500 |  |
| 2 | 2025-03-31 | Bankeksport 2025 nr. 2 | Utbytte fra Fjordheim Teknologi AS | 8000 Utbytte fra datterselskap og tilknyttet selskap |  | 12 500 |
| 3 | 2025-04-02 | Bankeksport 2025 nr. 3 | Innskudd fra eier | 1920 Bankinnskudd | 20 000 |  |
| 3 | 2025-04-02 | Bankeksport 2025 nr. 3 | Innskudd fra eier | 2250 Lån fra aksjonær |  | 20 000 |
| 4 | 2025-06-15 | Bankeksport 2025 nr. 4 | Utbytte til aksjonaer | 2050 Annen egenkapital | 10 000 |  |
| 4 | 2025-06-15 | Bankeksport 2025 nr. 4 | Utbytte til aksjonaer | 1920 Bankinnskudd |  | 10 000 |
| 5 | 2025-09-30 | Bankeksport 2025 nr. 5 | Gebyr betaling | 7790 Andre driftskostnader | 25 |  |
| 5 | 2025-09-30 | Bankeksport 2025 nr. 5 | Gebyr betaling | 1920 Bankinnskudd |  | 25 |
| 6 | 2025-10-01 | Bankeksport 2025 nr. 6 | Salg <aksjer> & co | 1920 Bankinnskudd | 20 000 |  |
| 6 | 2025-10-01 | Bankeksport 2025 nr. 6 | Salg <aksjer> & co | 8178 Tap ved realisasjon av aksjer | 5 000 |  |
| 6 | 2025-10-01 | Bankeksport 2025 nr. 6 | Salg <aksjer> & co | 1350 Andre aksjer |  | 25 000 |
| 7 | 2025-12-31 | Bankeksport 2025 nr. 7 | Gebyr kontohold | 7790 Andre driftskostnader | 50 |  |
| 7 | 2025-12-31 | Bankeksport 2025 nr. 7 | Gebyr kontohold | 1920 Bankinnskudd |  | 50 |
| 8 | 2025-12-31 | Bankeksport 2025 nr. 8 | Renter | 1920 Bankinnskudd | 38 |  |
| 8 | 2025-12-31 | Bankeksport 2025 nr. 8 | Renter | 8050 Renteinntekter |  | 38 |
| 9 | 2025-12-31 | Årsoppgjør 2025 | Ubetalte regninger per 31.12 | 7790 Andre driftskostnader | 1 500 |  |
| 9 | 2025-12-31 | Årsoppgjør 2025 | Ubetalte regninger per 31.12 | 2400 Leverandørgjeld |  | 1 500 |
| 10 | 2025-12-31 | Årsoppgjør 2025 | Avsetning av utbytte for året | 8920 Avsatt utbytte (disponering) | 2 000 |  |
| 10 | 2025-12-31 | Årsoppgjør 2025 | Avsetning av utbytte for året | 2800 Avsatt utbytte |  | 2 000 |
| 11 | 2025-12-31 | Årsoppgjør 2025 | Overføring av årsresultat til annen egenkapital | 8960 Overført annen egenkapital | 3 913 |  |
| 11 | 2025-12-31 | Årsoppgjør 2025 | Overføring av årsresultat til annen egenkapital | 2050 Annen egenkapital |  | 3 913 |

## Kontospesifikasjon

### 1350 Andre aksjer

| Bilag | Dato | Dokumentasjon | Tekst | Debet | Kredit | Saldo |
|--:|---|---|---|--:|--:|--:|
| | 2025-01-01 | | Inngående saldo | | | 50 000 kr |
| 6 | 2025-10-01 | Bankeksport 2025 nr. 6 | Salg <aksjer> & co |  | 25 000 | 25 000 kr |
| | 2025-12-31 | | Utgående saldo | | | 25 000 kr |

### 1920 Bankinnskudd

| Bilag | Dato | Dokumentasjon | Tekst | Debet | Kredit | Saldo |
|--:|---|---|---|--:|--:|--:|
| | 2025-01-01 | | Inngående saldo | | | 45 000 kr |
| 1 | 2025-01-15 | Bankeksport 2025 nr. 1 | Gebyr kontohold |  | 50 | 44 950 kr |
| 2 | 2025-03-31 | Bankeksport 2025 nr. 2 | Utbytte fra Fjordheim Teknologi AS | 12 500 |  | 57 450 kr |
| 3 | 2025-04-02 | Bankeksport 2025 nr. 3 | Innskudd fra eier | 20 000 |  | 77 450 kr |
| 4 | 2025-06-15 | Bankeksport 2025 nr. 4 | Utbytte til aksjonaer |  | 10 000 | 67 450 kr |
| 5 | 2025-09-30 | Bankeksport 2025 nr. 5 | Gebyr betaling |  | 25 | 67 425 kr |
| 6 | 2025-10-01 | Bankeksport 2025 nr. 6 | Salg <aksjer> & co | 20 000 |  | 87 425 kr |
| 7 | 2025-12-31 | Bankeksport 2025 nr. 7 | Gebyr kontohold |  | 50 | 87 375 kr |
| 8 | 2025-12-31 | Bankeksport 2025 nr. 8 | Renter | 38 |  | 87 413 kr |
| | 2025-12-31 | | Utgående saldo | | | 87 413 kr |

### 2000 Aksjekapital

| Bilag | Dato | Dokumentasjon | Tekst | Debet | Kredit | Saldo |
|--:|---|---|---|--:|--:|--:|
| | 2025-01-01 | | Inngående saldo | | | -30 000 kr |
| | 2025-12-31 | | Utgående saldo | | | -30 000 kr |

### 2050 Annen egenkapital

| Bilag | Dato | Dokumentasjon | Tekst | Debet | Kredit | Saldo |
|--:|---|---|---|--:|--:|--:|
| | 2025-01-01 | | Inngående saldo | | | -15 000 kr |
| 4 | 2025-06-15 | Bankeksport 2025 nr. 4 | Utbytte til aksjonaer | 10 000 |  | -5 000 kr |
| 11 | 2025-12-31 | Årsoppgjør 2025 | Overføring av årsresultat til annen egenkapital |  | 3 913 | -8 913 kr |
| | 2025-12-31 | | Utgående saldo | | | -8 913 kr |

### 2250 Lån fra aksjonær

| Bilag | Dato | Dokumentasjon | Tekst | Debet | Kredit | Saldo |
|--:|---|---|---|--:|--:|--:|
| | 2025-01-01 | | Inngående saldo | | | -50 000 kr |
| 3 | 2025-04-02 | Bankeksport 2025 nr. 3 | Innskudd fra eier |  | 20 000 | -70 000 kr |
| | 2025-12-31 | | Utgående saldo | | | -70 000 kr |

### 2400 Leverandørgjeld

| Bilag | Dato | Dokumentasjon | Tekst | Debet | Kredit | Saldo |
|--:|---|---|---|--:|--:|--:|
| | 2025-01-01 | | Inngående saldo | | | 0 kr |
| 9 | 2025-12-31 | Årsoppgjør 2025 | Ubetalte regninger per 31.12 |  | 1 500 | -1 500 kr |
| | 2025-12-31 | | Utgående saldo | | | -1 500 kr |

### 2800 Avsatt utbytte

| Bilag | Dato | Dokumentasjon | Tekst | Debet | Kredit | Saldo |
|--:|---|---|---|--:|--:|--:|
| | 2025-01-01 | | Inngående saldo | | | 0 kr |
| 10 | 2025-12-31 | Årsoppgjør 2025 | Avsetning av utbytte for året |  | 2 000 | -2 000 kr |
| | 2025-12-31 | | Utgående saldo | | | -2 000 kr |

### 7790 Andre driftskostnader

| Bilag | Dato | Dokumentasjon | Tekst | Debet | Kredit | Saldo |
|--:|---|---|---|--:|--:|--:|
| | 2025-01-01 | | Inngående saldo | | | 0 kr |
| 1 | 2025-01-15 | Bankeksport 2025 nr. 1 | Gebyr kontohold | 50 |  | 50 kr |
| 5 | 2025-09-30 | Bankeksport 2025 nr. 5 | Gebyr betaling | 25 |  | 75 kr |
| 7 | 2025-12-31 | Bankeksport 2025 nr. 7 | Gebyr kontohold | 50 |  | 125 kr |
| 9 | 2025-12-31 | Årsoppgjør 2025 | Ubetalte regninger per 31.12 | 1 500 |  | 1 625 kr |
| | 2025-12-31 | | Utgående saldo | | | 1 625 kr |

### 8000 Utbytte fra datterselskap og tilknyttet selskap

| Bilag | Dato | Dokumentasjon | Tekst | Debet | Kredit | Saldo |
|--:|---|---|---|--:|--:|--:|
| | 2025-01-01 | | Inngående saldo | | | 0 kr |
| 2 | 2025-03-31 | Bankeksport 2025 nr. 2 | Utbytte fra Fjordheim Teknologi AS |  | 12 500 | -12 500 kr |
| | 2025-12-31 | | Utgående saldo | | | -12 500 kr |

### 8050 Renteinntekter

| Bilag | Dato | Dokumentasjon | Tekst | Debet | Kredit | Saldo |
|--:|---|---|---|--:|--:|--:|
| | 2025-01-01 | | Inngående saldo | | | 0 kr |
| 8 | 2025-12-31 | Bankeksport 2025 nr. 8 | Renter |  | 38 | -38 kr |
| | 2025-12-31 | | Utgående saldo | | | -38 kr |

### 8178 Tap ved realisasjon av aksjer

| Bilag | Dato | Dokumentasjon | Tekst | Debet | Kredit | Saldo |
|--:|---|---|---|--:|--:|--:|
| | 2025-01-01 | | Inngående saldo | | | 0 kr |
| 6 | 2025-10-01 | Bankeksport 2025 nr. 6 | Salg <aksjer> & co | 5 000 |  | 5 000 kr |
| | 2025-12-31 | | Utgående saldo | | | 5 000 kr |

### 8920 Avsatt utbytte (disponering)

| Bilag | Dato | Dokumentasjon | Tekst | Debet | Kredit | Saldo |
|--:|---|---|---|--:|--:|--:|
| | 2025-01-01 | | Inngående saldo | | | 0 kr |
| 10 | 2025-12-31 | Årsoppgjør 2025 | Avsetning av utbytte for året | 2 000 |  | 2 000 kr |
| | 2025-12-31 | | Utgående saldo | | | 2 000 kr |

### 8960 Overført annen egenkapital

| Bilag | Dato | Dokumentasjon | Tekst | Debet | Kredit | Saldo |
|--:|---|---|---|--:|--:|--:|
| | 2025-01-01 | | Inngående saldo | | | 0 kr |
| 11 | 2025-12-31 | Årsoppgjør 2025 | Overføring av årsresultat til annen egenkapital | 3 913 |  | 3 913 kr |
| | 2025-12-31 | | Utgående saldo | | | 3 913 kr |

## Transaksjoner med eier

Innskudd, nedbetaling av lån og utbytte. Selskapet har ikke uttak av eiendeler eller tjenester til eier i den låste modellen.

| Bilag | Dato | Dokumentasjon | Art | Beløp |
|--:|---|---|---|--:|
| 3 | 2025-04-02 | Bankeksport 2025 nr. 3 | Lån fra aksjonær, innskudd | 20 000 kr |
| 4 | 2025-06-15 | Bankeksport 2025 nr. 4 | Utbytte, vedtatt og utbetalt i året | 10 000 kr |
