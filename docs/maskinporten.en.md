# Submitting from Ekorn: Maskinporten

*The English version of [maskinporten.md](maskinporten.md). If the two ever disagree, the Norwegian page is the one that is kept up to date with the code.*

Ekorn can submit the shareholder register return, the annual accounts and the tax return itself, without Wenche. The flow is ported from [Wenche](https://github.com/olefredrik/Wenche), with the same addresses, permissions and Altinn apps, and it has been tried against recorded replies from the services, not yet against the live services or their test environment. Try it against the test environment first. Production is open, but only through the gate described below.

| Document | Command | Delivered when |
|---|---|---|
| The shareholder register return (RF-1086) | `ekorn send 2025 aksjonaerregister` | Skatteetaten has accepted the confirmation |
| The annual accounts | `ekorn send 2025 aarsregnskap` | You have signed in Altinn with BankID |
| The tax return, with the business specification (næringsspesifikasjon) | `ekorn send 2025 skattemelding` | You have pressed “Send inn” in Altinn with BankID |

In the window, the same steps are under “Submit” on the year card.

The authorities do not let a program in unless the company has given it a key. The scheme is called Maskinporten, and it is run by Digdir, the Norwegian Digitalisation Agency. You do this once.

## How long it takes

Ekorn’s part, making the key and testing the log-in, takes minutes. The rest waits on others: the company accepting Digdir’s terms of use, Skatteetaten giving the company access to the shareholder register, and a system user being approved for the company in Altinn. How long those approvals take depends on them, and Ekorn cannot promise anything about it. Start well before your first deadline. If a deadline is close and the set-up is not ready, submit another way this year: with Wenche, or whichever way you deliver today.

## What you need

1. **A client in Maskinporten.** It is made in Digdir’s self-service portal (sjolvbetjening.samarbeid.digdir.no) by someone who can log in on behalf of the company. The company must first have accepted Digdir’s terms of use. The test environment has a self-service portal of its own.
2. **Permissions (scopes) on the client:**
   - `skatteetaten:innrapporteringaksjonaerregisteroppgave` for the shareholder register return. Skatteetaten must grant the company access before this scope can be chosen.
   - `altinn:instances.read` and `altinn:instances.write` for the annual accounts.
   - `skatteetaten:formueinntekt/skattemelding`, `altinn:instances.read` and `altinn:instances.write` for the tax return (as Wenche does). Ekorn asks for one token with all three, and a system user token for the company (`authorization_details` with `urn:altinn:systemuser` and the company’s organisation number), as Wenche does. The system user must be approved for the company in Altinn, with access to the Altinn app `skd/formueinntekt-skattemelding-v2`. Ekorn does not do that set-up: Wenche has commands for it.
3. **A key.** Ekorn makes it.

## The steps

```
ekorn maskinporten nokkel
```

writes three files to `~/.config/ekorn/`:

| File | What |
|---|---|
| `maskinporten_privat.pem` | The private key. Never share it, and never put it in the folder with the books or in git |
| `maskinporten_offentlig.pem` | The one you upload to the client in the self-service portal |
| `maskinporten.yaml` | Where you write the client ID, the key ID (`kid`) you were given on upload, and the environment |

A key is never overwritten. To replace it, move the old files away first.

```
ekorn maskinporten test
```

tries the log-in and says what is wrong if it fails. It sends nothing to the authorities.

```
ekorn innsending 2025
ekorn send 2025 aksjonaerregister
```

shows what will be sent, and sends nothing until you have confirmed. Every call is shown with the recipient, the step and the reply, and every attempt goes in the log (`ekorn logg 2025`), including those that fail or are cancelled. Tokens, the contents of the files and national identity numbers are never written to the screen or the log. The receipt is saved in `2025/innsending/kvittering_<document>.json`, with the checksum of what was sent.

## The tax return

`ekorn send 2025 skattemelding` works as Wenche does:

1. Fetches the pre-filled tax return from Skatteetaten (`GET /api/skattemelding/v2/2025/<orgnr>`), for the party number and the document ID.
2. Builds the tax return and the business specification from `2025/config.yaml`, with those.
3. Validates it with Skatteetaten (`POST /api/skattemelding/v2/valider/2025/<orgnr>`). Validation stores nothing. If it is rejected, the discrepancies are shown with their code and explanation, and nothing is uploaded.
4. Creates a submission in the Altinn app `skd/formueinntekt-skattemelding-v2`, sets the income year, uploads the envelope and takes it through to confirmation.
5. You log in to Altinn with BankID and press “Send inn”. Skatteetaten requires a personal log-in for the last step. Until then, the tax return has not been delivered.

If the tax return has been assessed by discretion (skjønnsfastsatt, because it was not delivered in time), a new submission becomes an appeal. Ekorn does not send that: deliver it with Wenche or in Altinn.

## Production

Choose **Production** under "Sending to" on the Maskinporten card in Send (or write `miljo: produksjon` in `~/.config/ekorn/maskinporten.yaml`), and Ekorn submits to the authorities for real. It asks before switching. Production needs its own client from Digdir's ordinary self-service: enter its client ID and kid under "Change the client ID and kid". Ekorn then sends only when all of this holds:

- The year has no discrepancies (as `ekorn sjekk` and the status show), and is not locked.
- The minutes and every required supporting document are there (`ekorn bilag 2025`).
- `selskap.yaml` no longer has the example data.
- You have read the preview, which says plainly that this is the real submission and cannot be taken back, and typed **the company’s organisation number**. `send` is not enough.

In the test environment, you confirm with `send`.

## When something goes wrong on the way

- **One submission at a time.** While a submission is in progress, `2025/innsending/.sender` exists. A new submission for the year, from the terminal or the window, and `ekorn laas`, wait until it has gone. A `.sender` left by an interrupted attempt (older than 15 minutes) is turned into “uncertain”.
- **An error before the last step:** nothing has been delivered, and the message says what was done. A main form without a confirmation, or a submission in Altinn that was not taken through, does not count as delivered.
- **The reply to the last step went missing** (the confirmation of RF-1086, or “next” in Altinn): the document may have arrived. Ekorn marks it as uncertain (`usikker_<document>.json`) and asks you to look in the Altinn inbox. Then tell it what you found:

  ```
  ekorn send 2025 aarsregnskap --funnet       # the receipt is written
  ekorn send 2025 aarsregnskap --ikke-funnet  # may be sent again
  ```
- **A new attempt that fails** never deletes or overwrites an earlier receipt.
- **The annual accounts are not sent again** while they are uncertain or have a receipt, so you do not end up with two to sign.
- **Status:** each document is `sender` (sending), `usikker` (uncertain), `ikke_sendt` (not sent), `sendt_men_endret` (the files have been made again since they were sent) or `sendt` (sent).

## Not there yet

- **An appeal against a tax return assessed by discretion.**
- **Annual accounts when the company owns “other shares”.** These need a note on the shares as an attachment, and Ekorn does not write it yet. Submit those annual accounts with Wenche, which writes the notes.
- **Setting up the system user in Altinn** for the tax return. Wenche has commands for it.
- **Signing the annual accounts, and “Send inn” for the tax return.** You do these yourself in Altinn with BankID. A program cannot do it for you.

## Test data

Skatteetaten’s test environment uses synthetic companies and people from Tenor (testdata.skatteetaten.no), which needs a log-in with ID-porten. Never use a real national identity number in the test environment.
