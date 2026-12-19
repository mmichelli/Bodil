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
| 6 | 2025-12-31 | Bankeksport 2025 nr. 6 | Gebyr kontohold | 7790 Andre driftskostnader | 50 |  |
| 6 | 2025-12-31 | Bankeksport 2025 nr. 6 | Gebyr kontohold | 1920 Bankinnskudd |  | 50 |
| 7 | 2025-12-31 | Bankeksport 2025 nr. 7 | Renter | 1920 Bankinnskudd | 38 |  |
| 7 | 2025-12-31 | Bankeksport 2025 nr. 7 | Renter | 8050 Renteinntekter |  | 38 |
| 8 | 2025-12-31 | Årsoppgjør 2025 | Skattekostnad for året | 8300 Skattekostnad | 64 |  |
| 8 | 2025-12-31 | Årsoppgjør 2025 | Skattekostnad for året | 2500 Betalbar skatt |  | 64 |
| 9 | 2025-12-31 | Årsoppgjør 2025 | Overføring av årsresultat til annen egenkapital | 8960 Overført annen egenkapital | 12 349 |  |
| 9 | 2025-12-31 | Årsoppgjør 2025 | Overføring av årsresultat til annen egenkapital | 2050 Annen egenkapital |  | 12 349 |

## Kontospesifikasjon

### 1350 Andre aksjer

| Bilag | Dato | Dokumentasjon | Tekst | Debet | Kredit | Saldo |
|--:|---|---|---|--:|--:|--:|
| | 2025-01-01 | | Inngående saldo | | | 50 000 kr |
| | 2025-12-31 | | Utgående saldo | | | 50 000 kr |

### 1920 Bankinnskudd

| Bilag | Dato | Dokumentasjon | Tekst | Debet | Kredit | Saldo |
|--:|---|---|---|--:|--:|--:|
| | 2025-01-01 | | Inngående saldo | | | 45 000 kr |
| 1 | 2025-01-15 | Bankeksport 2025 nr. 1 | Gebyr kontohold |  | 50 | 44 950 kr |
| 2 | 2025-03-31 | Bankeksport 2025 nr. 2 | Utbytte fra Fjordheim Teknologi AS | 12 500 |  | 57 450 kr |
| 3 | 2025-04-02 | Bankeksport 2025 nr. 3 | Innskudd fra eier | 20 000 |  | 77 450 kr |
| 4 | 2025-06-15 | Bankeksport 2025 nr. 4 | Utbytte til aksjonaer |  | 10 000 | 67 450 kr |
| 5 | 2025-09-30 | Bankeksport 2025 nr. 5 | Gebyr betaling |  | 25 | 67 425 kr |
| 6 | 2025-12-31 | Bankeksport 2025 nr. 6 | Gebyr kontohold |  | 50 | 67 375 kr |
| 7 | 2025-12-31 | Bankeksport 2025 nr. 7 | Renter | 38 |  | 67 413 kr |
| | 2025-12-31 | | Utgående saldo | | | 67 413 kr |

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
| 9 | 2025-12-31 | Årsoppgjør 2025 | Overføring av årsresultat til annen egenkapital |  | 12 349 | -17 349 kr |
| | 2025-12-31 | | Utgående saldo | | | -17 349 kr |

### 2250 Lån fra aksjonær

| Bilag | Dato | Dokumentasjon | Tekst | Debet | Kredit | Saldo |
|--:|---|---|---|--:|--:|--:|
| | 2025-01-01 | | Inngående saldo | | | -50 000 kr |
| 3 | 2025-04-02 | Bankeksport 2025 nr. 3 | Innskudd fra eier |  | 20 000 | -70 000 kr |
| | 2025-12-31 | | Utgående saldo | | | -70 000 kr |

### 2500 Betalbar skatt

| Bilag | Dato | Dokumentasjon | Tekst | Debet | Kredit | Saldo |
|--:|---|---|---|--:|--:|--:|
| | 2025-01-01 | | Inngående saldo | | | 0 kr |
| 8 | 2025-12-31 | Årsoppgjør 2025 | Skattekostnad for året |  | 64 | -64 kr |
| | 2025-12-31 | | Utgående saldo | | | -64 kr |

### 7790 Andre driftskostnader

| Bilag | Dato | Dokumentasjon | Tekst | Debet | Kredit | Saldo |
|--:|---|---|---|--:|--:|--:|
| | 2025-01-01 | | Inngående saldo | | | 0 kr |
| 1 | 2025-01-15 | Bankeksport 2025 nr. 1 | Gebyr kontohold | 50 |  | 50 kr |
| 5 | 2025-09-30 | Bankeksport 2025 nr. 5 | Gebyr betaling | 25 |  | 75 kr |
| 6 | 2025-12-31 | Bankeksport 2025 nr. 6 | Gebyr kontohold | 50 |  | 125 kr |
| | 2025-12-31 | | Utgående saldo | | | 125 kr |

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
| 7 | 2025-12-31 | Bankeksport 2025 nr. 7 | Renter |  | 38 | -38 kr |
| | 2025-12-31 | | Utgående saldo | | | -38 kr |

### 8300 Skattekostnad

| Bilag | Dato | Dokumentasjon | Tekst | Debet | Kredit | Saldo |
|--:|---|---|---|--:|--:|--:|
| | 2025-01-01 | | Inngående saldo | | | 0 kr |
| 8 | 2025-12-31 | Årsoppgjør 2025 | Skattekostnad for året | 64 |  | 64 kr |
| | 2025-12-31 | | Utgående saldo | | | 64 kr |

### 8960 Overført annen egenkapital

| Bilag | Dato | Dokumentasjon | Tekst | Debet | Kredit | Saldo |
|--:|---|---|---|--:|--:|--:|
| | 2025-01-01 | | Inngående saldo | | | 0 kr |
| 9 | 2025-12-31 | Årsoppgjør 2025 | Overføring av årsresultat til annen egenkapital | 12 349 |  | 12 349 kr |
| | 2025-12-31 | | Utgående saldo | | | 12 349 kr |

## Transaksjoner med eier

Innskudd, nedbetaling av lån og utbytte. Selskapet har ikke uttak av eiendeler eller tjenester til eier i den låste modellen.

| Bilag | Dato | Dokumentasjon | Art | Beløp |
|--:|---|---|---|--:|
| 3 | 2025-04-02 | Bankeksport 2025 nr. 3 | Lån fra aksjonær, innskudd | 20 000 kr |
| 4 | 2025-06-15 | Bankeksport 2025 nr. 4 | Utbytte, vedtatt og utbetalt i året | 10 000 kr |
