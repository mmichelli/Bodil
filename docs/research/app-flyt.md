# The app: jobs, entry points, workflows and a cognitive review

Reviewed 20 December 2026. Companion to `jtbd.md` (the jobs), `entry-points.md` (how people
reach the site) and `competitors.md`. This note is about the app itself: the moments the
owner opens it, what they are trying to get done, how other products present the same job,
and where Ekorn's screens made that harder than it should be.

**How far to trust this.** The competitor section rests on help-centre pages and reviews
read through search summaries: most hosts could not be opened directly from where this was
written, and nothing behind a login was seen. Step names and quotes should be checked
against the live pages before anyone cites them. The review of Ekorn's own screens is
first-hand, from screenshots of every screen with an example company.

## 1. Entry points into the app

`entry-points.md` covers search. These are the moments the owner opens the app, and what
they need to see in the first five seconds.

| The moment | What they are thinking | What the first screen must answer |
|---|---|---|
| First time, empty folder | "Where do I start?" | One action: fill in the company |
| January, the bank's year statement has arrived | "Time to do last year" | The year, and "do the books" as the next step |
| Two weeks before a filing date | "What is due, and am I ready?" | The date, and what stands between me and it |
| After a break, mid-year | "Where was I?" | What is done, what is next, what is left |
| A letter about a late fee | "What do I do now?" | Which filing, and the button that files it |
| The accountant has answered | "What did they find?" | Their remarks, as the next step |
| A file arrives (invoice, protocol) | "Where does this go?" | The documents list, or "find documents in a folder" |
| Year filed | "Am I done? Is it safe?" | Locked, and whether a copy exists elsewhere |
| A friend asks for storage | "How do I let them in?" | Storage, "run a storage place for friends" |

Every one of these lands on the overview. So the overview has one job: show the year as a
short list of steps, with exactly one of them marked as next.

## 2. The owner's workflows

1. **Set up once.** Company, owner, opening balance.
2. **Do the books.** Bank file in, answer the questions, read the figures, write the accounts.
3. **Document.** Attach what the year needs: invoices, the dividend protocol, the bank's year statement.
4. **Let someone look.** Review file to the accountant, remarks back. Optional, wise in year one.
5. **Hold the general meeting.** Protocol with the real meeting date.
6. **Get ready to file.** Figures (the one number Ekorn cannot know is the tax value of the shares), then the files.
7. **File.** Shareholder register return, tax return, annual accounts. Sign the accounts in Altinn.
8. **Lock and keep.** Lock the year, encrypted copies in three places, yearly check.

Side workflows: adding the deadlines to a calendar, opening another company, the log
("what happened?"), settings, storage for friends.

## 3. How others present the same job

What the products that could be read have in common:

- **An overview or status screen first**, then steps. Tripletex opens the year-end on a
  dashboard with a deadline on each tile; Conta starts from a status page; DNB Regnskap and
  Luca use numbered main steps with sub-steps; Fiken stops you at each checkpoint and lets
  you close the year when all are green.
- **Books are locked before tax**, and reopening has an order.
- **A checklist before submission.** Luca's holding-company flow says the checklist is all
  most holding companies need.
- **Signing is its own step.** Conta's help says plainly that submitted is not signed.

None of the flows seen covers the general-meeting protocol, a review file for an accountant
or the five-year backup. Those are Ekorn's own steps, and they need to sit in the same list
as the rest so they do not feel like extras.

What users complain about, in the reviews found: being sent to an accountant with no
hand-over when the question turns to tax, help text that does not match the product, a
status that says done when it is not, and many extra clicks.

## 4. The rules the screens are tested against

From GOV.UK's task-list, one-thing-per-page and check-answers patterns, Nielsen Norman
Group on wizards, progressive disclosure and status, the GNOME guidelines, Designsystemet's
error pattern, WCAG 1.4.8 and Språkrådet's rules for numbers and dates:

1. The first screen is the year as a task list.
2. Every screen shows what is done, what is next and what is left.
3. Three states, the same everywhere: done, next, not yet. A step that cannot be done yet has no button.
4. One question or decision per screen.
5. One primary action per screen, named by what it does.
6. Never ask for what the app can work out.
7. A check before every submission.
8. Sent, signed and accepted are different states.
9. Anything that cannot be undone says what it locks.
10. Errors say where, what and how to fix it.
11. Waiting on someone else is explained.
12. A term is explained once, in place, in the owner's words. No file names or commands where a plain word does.
13. When the answer is the accountant's, say so and hand over the review file.
14. Lines of at most about 80 characters, real line spacing near 1.5, few sizes and weights.
15. Amounts as "4 500 800 kr", dates day first.

## 5. What the review found, and what was changed

| Screen | Friction | Rule | Change |
|---|---|---|---|
| Overview | The year's progress was shown three times: seven chips, a "next step" box, a second "next step" button in the bottom bar, and then a row of eight more buttons | 1, 3, 5 | The year card is one list: a row per step with its state and its own button. The next step is the one highlighted row. Later steps have no button until they can be done |
| Overview | Three lines of disclaimer between the company name and the year | 2 | One line under the name. The standing notice moved to the foot of the page |
| Overview | "selskap.yaml still has the template's example data" | 12 | "This is the example company. Fill in your own" |
| Every screen | Lines were set at 1.5 but drew at about 1.8, so every paragraph sprawled and little fitted on a screen | 14 | The setting now means what it says |
| Every screen | Text ran visibly under the floating buttons | 14 | The page fades out under the bar |
| Task screens | The deadline sidebar stayed open beside the wizard, the documents and the send page | 4 | The sidebar belongs to the overview. A task screen opens without it, and it returns with the overview |
| Sidebar | A large bare number per deadline, with the unit only in a caption that repeated it | 12 | "days" under the number; the caption is the date and the year it is for |
| Sidebar | "Reminder, not a deadline: start the year-end" read as a warning | 12 | "Start the year-end (a reminder, not a deadline)" |
| Wizard, last step | The notes were whole paragraphs in amber | 14 | Normal text with an amber mark |
| Wizard, documents, send, log | File names and commands in the owner's text: `2025/regnskap.md`, `2025/bilag/`, git, `config.yaml`, "(ekorn config 2025)" | 12 | Plain words. The files are still named in the log's file lines and in the docs |
| Documents | Six blue "attach" buttons, one per card | 5 | None is highlighted: they are equals |
| Send | "Client …, towards production" directly above "Sends to: Production" | 6 | Said once |
| Log | Headings were command names ("foer 2025: OK") with UTC time in ISO format | 12, 15 | "Books done 2025", local time as "20.12.2026 kl. 08.21". The outcome is only named when it is not OK |

## 6. Still open

- Done since: the send page opens with one card showing the three documents, who each goes
  to and where each stands; the year card's "Send inn" row carries the same states (sent,
  uploaded and awaiting signature, tried against test, changed since, not sent).
- The review file and the accounts are shown with ISO dates. They are documents for an
  accountant, so they were left alone; worth asking one.
- English amounts still use the Norwegian format ("6 250,00 kr").
- These findings are one reviewer's reading plus desk research. They should go through the
  same small-model user tests as earlier rounds, with the nine entry moments above as tasks.

## 7. User-test round, 20 December 2026

Three small-model testers each read screenshots of one new screen with a job to do.

| Screen | What they tripped on | Change |
|---|---|---|
| Company search | "Showing 10 of 51246": a name search matched any word | The name is searched as written first, loosely only when that finds nothing; large counts are grouped |
| Company search | English mixed "Enhetsregisteret" and "Brønnøysund Register Centre" | The English error names the Brønnøysund register |
| Storage | "You need at least 3" with no hint what the other two could be | One line under the list gives an example of three |
| Storage | "Add and try" did not say what happens next | The card says a test file is tried now and the copy is made when a year is locked |
| Send | Could not tell test from production; send buttons were below the Maskinporten card | The recipient is stated once in the top card; documents come right under it; Maskinporten moves last once set up |

Not changed: jargon in the S3 row (it is for people who know S3, and now says so), and the
folder path in the sidebar (a test artefact of the screenshot folder).

## 8. Microcopy review, 20 December 2026

Seven reviewers each took one catalogue (window, core, storage, guide, filing and form,
terminal, accountant and import) and read every string against the jobs and entry moments
above. 328 of about 2,400 strings changed. What they kept finding:

| Pattern | Times named | Example |
|---|---|---|
| One thing, several names | 62 | "bankeksporten", "bankeksport.csv" and "fila fra banken" for the same file; now "bankfila" |
| English that read as translated | 52 | "Give the reference" became "Quote the reference" |
| A problem with no next step | 26 | Texts that said what was wrong now end with what to do |
| Terminal commands in window text | 25 | Bracketed so the window strips them; the window has buttons |
| File names instead of the thing | 14 | "2025/regnskap.md" became "the accounts for 2025" |

One gap was code, not copy: with a company but no years, the overview said "choose the bank
file" and offered no button. It now has «Begynn på {år}».

Left as they were: the shareholder-register validation messages, which must match Wenche
word for word. The status "sendt" no longer covers annual accounts that are only uploaded:
the assistant, the accountant's review and the late-fee guidance now say "uploaded, awaiting
signature in Altinn", as the year card in the window already did.
The six multi-line texts the applying script skipped were rewritten by hand afterwards: the
open-notes message now says to read and respond, and what "status: ok" means for carrying on;
the refusal to send to production starts with "Nothing was sent".
