# Customer entry points: what brings a holding-company owner to the site

Reviewed 18 December 2026. Companion to `competitors.md` and `jtbd.md`. Mirrors the idea in Elg's `site-structure.md`: the menu and front page start from the visitor's situation, and each situation has one page and one next action.

**Update, 20 December 2026.** Ekorn now submits all three filings itself (`ekorn send`), and Wenche is no longer part of the product or offered as a route. What follows about the Wenche hand-off and a `/wenche/` page records the situation on the review date; do not build on it.

**How far to trust this.** The queries are written the way people type them, based on the brief, on the titles competitors use for pages that already rank (Innoro, Talla, DNB, Sticos, Unimicro), and on the forced moments in `jtbd.md`. I had no search-volume tool, so no query is ranked by traffic; treat the order as a hypothesis. Law references are only to paragraphs looked up with `scripts/lov.py` on 18 December 2026. Fee amounts come from secondary sources and are marked where unverified.

## 1. Situations, queries, page, next action

Page names are working titles in English with a suggested Norwegian slug. "Next action" is the single thing the page asks the visitor to do.

### A. "I have a holding company and no idea what it requires"

| Query (as typed) | Page that answers | Next action |
|---|---|---|
| `holdingselskap regnskap` | Front page | Take the scope check |
| `regnskap holdingselskap selv` | Front page, then guide *The year in a holding company* (`/veiledning/aret/`) | Take the scope check |
| `holdingselskap hva må leveres` · `holdingselskap plikter` | Guide *The year in a holding company* | Read the four dates; save the calendar file |
| `nystiftet holdingselskap regnskap første år` | Guide *The first year* (`/veiledning/forste-ar/`) | Take the scope check |
| `holdingselskap uten aktivitet regnskap` · `sovende AS regnskap` | Guide *A year with nothing in it* (`/veiledning/tomt-ar/`) | See the example year |
| `gratis regnskapsprogram holdingselskap` | Front page; *Ekorn and the alternatives* (`/alternativer/`) | Take the scope check |

### B. "Do I need to pay someone?"

| Query | Page | Next action |
|---|---|---|
| `må holdingselskap ha regnskapsfører` | Guide *Do you need an accountant or an auditor?* (`/veiledning/regnskapsforer-revisor/`) | Take the scope check |
| `må holdingselskap ha revisor` · `fravalg revisjon holdingselskap` | Same guide | Same |
| `hva koster regnskapsfører holdingselskap` | *Ekorn and the alternatives* | See what the review file contains |
| `bytte fra regnskapsfører til å gjøre selv AS` | Guide *Taking over from your accountant* (`/veiledning/ta-over/`) | List what to ask the accountant for |
| `fiken holdingselskap pris` · `billigste regnskapsprogram holdingselskap` | *Ekorn and the alternatives* | Take the scope check |

### C. "A deadline is close"

| Query | Page | Next action |
|---|---|---|
| `aksjonærregisteroppgave holdingselskap` | Guide *Aksjonærregisteroppgaven* (`/veiledning/aksjonaerregisteroppgaven/`) | Download; or go to Wenche if the figures exist |
| `aksjonærregisteroppgave frist` · `aksjonærregisteroppgave uten endringer` | Same | Same |
| `levere aksjonærregisteroppgave uten regnskapssystem` · `aksjonærregisteroppgave altinn fjernet` | Guide *What you can no longer do by hand* (`/veiledning/for-hand/`) | See the Ekorn-and-Wenche route |
| `skattemelding AS uten drift` · `skattemelding holdingselskap` | Guide *Skattemeldingen for a holding company* (`/veiledning/skattemeldingen/`) | See the example year's tax calculation |
| `skattemelding AS selv uten regnskapsfører` | Same | Same |
| `formuesverdi aksjer RF-1088 hvor finner jeg` | Same, section on the share value | Continue to *The three filings* |
| `generalforsamling holdingselskap protokoll mal` · `protokoll ordinær generalforsamling eneaksjonær` | Guide *The general meeting and its protocol* (`/veiledning/generalforsamling/`) | See an example protocol |
| `frist generalforsamling AS` | Same | Same |
| `årsregnskap holdingselskap levere selv` · `årsregnskap små foretak noter` | Guide *Årsregnskapet for a small company* (`/veiledning/arsregnskapet/`) | See the example accounts |
| `frister AS 2027` | Guide *The year in a holding company* | Save the calendar file |

### D. "I am already late, or I got a letter"

| Query | Page | Next action |
|---|---|---|
| `forsinkelsesgebyr årsregnskap` · `forsinkelsesgebyr årsregnskap hvor mye` | Guide *Late fees and what to do now* (`/veiledning/gebyr/`) | File first; the page says so before anything else |
| `tvangsmulkt skattemelding AS` · `tvangsmulkt aksjonærregisteroppgave` | Same | Same |
| `søke ettergivelse forsinkelsesgebyr` | Same, section on waiver (rskl. § 8-3 third ledd) | Link to Brønnøysund's own form |
| `styremedlem ansvar forsinkelsesgebyr` | Same (rskl. § 8-3 second ledd) | Same |

This page must be honest: someone with a fee running should use a route that submits today. Ekorn's next action here is "next year", with a reminder they can save.

### E. "Something happened and I don't know how to book it"

| Query | Page | Next action |
|---|---|---|
| `fritaksmetoden 3 %` · `fritaksmetoden utbytte holdingselskap` | Guide *Fritaksmetoden and the three per cent* (`/veiledning/fritaksmetoden/`) | See the tax calculation in the example year |
| `utbytte fra datterselskap til holdingselskap skatt` | Same | Same |
| `utbytte fra holdingselskap til privat` · `hvor mye utbytte kan jeg ta ut` · `aksjeloven 8-1` | Guide *Dividend: what the company may pay out* (`/veiledning/utbytte/`) | See how the wizard blocks an unlawful dividend |
| `lån fra aksjonær til AS` · `aksjonær låner penger til eget selskap` | Guide *Money between you and the company* (`/veiledning/eier-og-selskap/`) | See the wizard's question for a transfer |
| `lån fra AS til aksjonær` · `aksjonærlån skatt` | Same; says clearly this is outside Ekorn | Take the scope check |
| `overføre penger fra holdingselskap til privat konto` | Same | See the wizard's question |
| `salg av aksjer holdingselskap skatt` | Guide *Fritaksmetoden…*, section on gains | See the scope check |
| `bokføre bankgebyr holdingselskap` · `kontoplan holdingselskap` | Guide *What gets booked, line by line* (`/veiledning/bokforing/`), built on the locked model | See the model table |

### F. "What do I have to keep?"

| Query | Page | Next action |
|---|---|---|
| `bilag holdingselskap` · `må jeg ha bilag for bankgebyr` | Guide *Vouchers and how long to keep them* (`/veiledning/bilag/`) | See the voucher list for the example year |
| `oppbevaring regnskap hvor lenge` · `bokføringsloven oppbevaring 5 år` | Same | Same |
| `SAF-T holdingselskap` · `må små AS ha SAF-T` | Guide *SAF-T: what it is and when it matters* (`/veiledning/saf-t/`) | See the SAF-T file from the example year |

### G. "I care about where my data is"

| Query | Page | Next action |
|---|---|---|
| `regnskapsprogram lokalt uten sky` · `offline regnskapsprogram AS` | Job page *Everything stays with you* (`/hos-deg/`) | Download |
| `åpen kildekode regnskap norge` · `open source regnskapsprogram` | Same; developer README on GitHub | Star or clone the repository |
| `wenche altinn` · `wenche holdingselskap` · `ekorn regnskap` · `ekorn claude` | *Ekorn and Wenche* (`/wenche/`); *About and credits* | Download |

### H. "I am the accountant"

| Query or situation | Page | Next action |
|---|---|---|
| A client sends a `gjennomgang-2026.md` file and a link | *For the accountant* (`/regnskapsforer/`) | Read the model table; reply to the client |

### I. Referral, not search

| Arrives from | Lands on | Next action |
|---|---|---|
| Wenche's README, which names Ekorn as its bookkeeping companion | *Ekorn and Wenche* | Download |
| The original olefredrik/Bodil | Front page; a short "what is different here" block (app, wizard, no AI needed) | Download |
| A developer forum or GitHub | Developer README | Build and run the example |
| The Folio integration (a Folio customer searching `folio årsoppgjør holdingselskap`) | *With Folio as your bank* (`/folio/`) | Download |

## 2. Proposed site structure

Same theme and build as Elg's site, a different mascot, and the same principle: jobs in the menu, features underneath.

```mermaid
flowchart TD
  nav["Top menu: Passer det? · Slik går et år · Veiledning · Personvern · Spørsmål · Last ned"]

  home["Front page: one job per section"]
  home --> o["Opening: headline, mascot, the wizard asking about a transfer to the owner"]
  home --> j1["Job: get the three filings done → How a year goes"]
  home --> j2["Job: twenty lines should not need a subscription → Alternatives"]
  home --> j3["Job: money between you and the company → guide page"]
  home --> j4["Job: everything stays with you → Privacy"]
  home --> not["Who it is not for + scope check"]
  home --> cta["Download"]

  scope["Passer det? Scope check: seven questions"]
  year["Slik går et år: bank file → wizard → vouchers → review → protocol → files → lock, with the example company"]
  guides["Veiledning: the guide library, ordered by the year"]
  priv["Personvern: what is where, the Wenche upload stated plainly"]
  alt["Alternativer: honest comparison"]
  acc["For regnskapsføreren"]
  wenche["Ekorn og Wenche: submitting"]
  dl["Last ned: platforms, status, build from source"]
  faq["Spørsmål"]

  subgraph Footer
    cred["Opphav: olefredrik/Bodil, Wenche"]
    resp["Ansvar"]
    src["Kildekode, utvikler-README"]
  end

  nav --> scope & year & guides & priv & faq & dl
  home --> scope & year & alt
  guides --> year
  year --> wenche
  scope --> dl & acc
```

Notes:

- **The scope check is the main call to action**, ahead of Download, until there are ready-made downloads. It ends in one of two answers and both are useful to the visitor.
- **Every guide page ends the same way:** "What Ekorn does about this" (two or three lines with a screenshot), then the scope check.
- **Every guide page carries:** the paragraphs it rests on, the date they were looked up, and the standing line that this is not advice.
- **Two READMEs:** the user README (what it is, who it is for, get started, the year, responsibility) and a developer README (crates, the model in three places, tests, TLA+, how to change a rule). The site links the first from Download and the second from the footer.

## 3. The guide library: "how to do your books"

Sixteen pages. Each brief says what the owner must do and the rule behind it. Paragraph references are to text looked up on 18 December 2026; where a brief says "not looked up", the writer must fetch the text with `scripts/lov.py` or from the authority before publishing.

1. **The year in a holding company** (`aret`). The hub page. A passive holding company is an AS, so it has regnskapsplikt (rskl. § 1-2) and therefore bokføringsplikt (bokfl. § 2), whatever its activity. The page lays the year out as four dates: aksjonærregisteroppgaven by 31 January, skattemeldingen by 31 May, the ordinary general meeting by 30 June (asl. § 5-5; rskl. § 3-1 second ledd), and the årsregnskap sent before 1 August (rskl. §§ 8-2, 8-3). For each date: what is delivered, to whom, what you need in hand, and which guide covers it. Offers a calendar file. Explains the order the work must be done in, which is not the order of the deadlines: the books come first, because all three filings are read off them.

2. **Is your company a passive holding company?** (`passer-det`). The scope check as a readable page. Owns shares in other companies; has a bank account; no employees, sales, VAT, bank loan, overdraft or loan to the owner. Explains why each "no" matters and what to do instead. Explains the two thresholds the books use: control (more than half the votes, asl. § 1-3) decides whether a holding is shown as a subsidiary, and owning more than nine tenths (sktl. § 10-4) decides whether received dividend is wholly exempt.

3. **What gets booked, line by line** (`bokforing`). The locked model in plain language: bank fees are an operating cost; bank interest is financial income and fully taxable; dividend received is financial income; money in from the owner is a loan from the shareholder; money out to the owner must be explained; tax paid reduces tax payable and is not a cost; a bill for the year unpaid on 31 December is a cost this year. Rests on the basic principles in bokfl. § 4 (completeness, reality, accuracy, documentation, traceability) and the requirement that books be up to date by the reporting deadlines (bokfl. § 7). Note for the writer: § 7 is amended with effect from 2030; check the wording when publishing.

4. **Vouchers and how long to keep them** (`bilag`). Everything booked must be documented, with documentation that shows the entry is justified and is not changed afterwards (bokfl. § 10), and every balance-sheet item must be documented at year-end (bokfl. § 11), which is why the bank's årsoppgave matters. Lists what a passive year needs: invoices, the protocol behind a dividend, the purchase agreement for shares, the tax settlement, the bank's year-end statement. Retention: accounts, specifications and vouchers five years after the end of the year; agreements and correspondence three years and six months (bokfl. § 13). Material must be kept ordered, secured against loss and change, and readable for the whole period. Note: bokfl. § 10 is amended from 1 January 2027; check the wording.

5. **Årsregnskapet for a small company** (`arsregnskapet`). What the annual accounts contain: profit and loss, balance sheet and notes (rskl. § 3-2). A holding company of this kind is a small company, and usually a micro company, under the thresholds in rskl. § 1-5, so it may use the simplified rules (rskl. § 3-1), needs no cash-flow statement, no årsberetning (rskl. § 2-1 applies to medium and large companies), and gives the shorter set of notes (rskl. § 7-1 with §§ 7-35 onward, including number of full-time equivalents in § 7-43 and loans to board members in § 7-45). All board members sign (rskl. § 3-5). Where tax becomes payable, tax cost is its own line (rskl. § 6-1). Says which notes Wenche generates and what the owner fills in.

6. **Fritaksmetoden and the three per cent** (`fritaksmetoden`). Why holding companies exist. A company's gains on shares and lawfully distributed dividends are exempt from tax, and losses are not deductible (sktl. § 2-38 first and second ledd). Three per cent of an exempt dividend is nevertheless taxable income (§ 2-38 sixth ledd a), except within a group where the parent owns more than nine tenths (§ 2-38 sixth ledd c with § 10-4). The three per cent does not apply to gains. Bank interest is ordinary income. Worked example with a dividend of 100 000 kr. A clear box on what the exemption does not cover: holdings in low-tax countries and small holdings outside the EEA (§ 2-38 third ledd), which Ekorn stops on. The tax rate itself was not looked up in the statute; Ekorn's model uses 22 %, and the writer should cite the yearly Storting resolution.

7. **Dividend: what the company may pay out** (`utbytte`). The company may only distribute what leaves net assets covering share capital and other restricted equity, calculated from the balance sheet in the last approved accounts, and only if equity and liquidity remain sound afterwards (asl. § 8-1; § 3-4). The general meeting decides, on the board's proposal and never more than the board proposes (asl. § 8-2). Payment within six months of the decision (asl. § 8-3). Any transfer of value that benefits the shareholder counts as a distribution (asl. § 3-6). Explains the difference between dividend proposed for the year (a provision in the balance sheet) and dividend decided during the year, and why a protocol is never backdated. One line on the owner's side: dividend to a person is taxable with a shielding deduction and an upward adjustment (sktl. §§ 10-11, 10-12); the owner's own tax is outside the guide.

8. **Money between you and the company** (`eier-og-selskap`). The page for the one question that needs judgement. Money in from the owner is normally a loan to the company; write a loan agreement. Money out is one of four things: repayment of that loan, dividend already decided, a loan to the owner, or repayment of capital. A loan from the company to a shareholder is only allowed within the amount available for dividend and with satisfactory security (asl. § 8-7), and for a personal shareholder it is taxed as dividend (sktl. § 10-11 fourth ledd). Larger agreements between the company and its shareholder need board approval and a statement (asl. § 3-8, threshold 2.5 % of the balance-sheet total). Says plainly that loans to the owner are outside Ekorn and belong with an accountant.

9. **The general meeting and its protocol** (`generalforsamling`). Held within six months of year-end; approves the accounts and decides dividend (asl. § 5-5). With one shareholder it can be done without a physical meeting under the simplified procedure (asl. § 5-7), with a protocol that states this, is dated and signed, and is kept for the life of the company (asl. § 5-7 a; § 5-16 for an ordinary meeting). Shows an example protocol for a sole owner and the three things people get wrong: the date, deciding more dividend than the balance sheet allows, and writing the protocol after the money has moved.

10. **Aksjonærregisteroppgaven** (`aksjonaerregisteroppgaven`). The company reports its share capital, who owned the shares at the start and end of the year, changes, dividend paid, and the shares' tax value (sktfvl. § 7-7). Due 31 January even when nothing changed. Explains the 2026 change: the Altinn form is withdrawn and delivery goes through an end-user system (per Skatteetaten's notices; not opened in this session, confirm before publishing). Explains why the national identity number is needed here and nowhere else in the books. Tvangsmulkt is in sktfvl. § 14-1; the daily rate and the practical cap must be confirmed with Skatteetaten, since secondary sources disagree.

11. **Skattemeldingen for a holding company** (`skattemeldingen`). The company must file (sktfvl. § 8-2), by 31 May, through a system, not by typing into skatteetaten.no (confirm before publishing). Walks through the calculation for a passive year: bank interest plus three per cent of dividend, minus costs, minus loss carried forward, gives taxable income; usually zero or a small loss that is carried forward. Explains the difference between the accounting result and taxable income. Explains the share value (formuesverdi): where it comes from (RF-1088 from each company owned) and why Ekorn cannot derive it from the bank file.

12. **The three filings and how to send them** (`innsending`). One page that puts the three side by side: which file, which authority, which login, what "submitted" looks like, what to save as proof. Explains the Ekorn-to-Wenche hand-off, the two ways to run Wenche, and what the hosted route means for the national identity number. Ends with locking the year.

13. **SAF-T: what it is and when it matters** (`saf-t`). SAF-T is the standard format for handing over the books on request. The duty to reproduce books in standard form follows the duty to keep them electronically available (bokff. § 7-8; bokfl. § 13 b), and companies with turnover under 5 million kr are exempt from the electronic-availability requirement (bokff. § 7-7 third ledd) but covered by the format rule if they keep the books electronically anyway. In practice: nobody asks until there is a control, and then it is asked for quickly. Ekorn writes the file every year so the question never arises.

14. **Late fees and what to do now** (`gebyr`). File first, argue afterwards. Årsregnskap: a fee runs from 1 August for up to 26 weeks; the board members are jointly liable if the company does not pay; the register can waive it for circumstances outside the company's control or special reasons of fairness (rskl. § 8-3). Amounts from Brønnøysund and Sticos (step-up of one, two, three rettsgebyr per week; maximum 69 940 kr at a rettsgebyr of 1 345 kr) to be confirmed on brreg.no before publishing. Skattemelding and aksjonærregisteroppgave: daily tvangsmulkt, capped at 50 times the rettsgebyr, which can be reduced for special reasons and does not run when compliance is impossible for reasons not attributable to the company (sktfvl. § 14-1). Daily rates to be confirmed with Skatteetaten.

15. **Do you need an accountant or an auditor?** (`regnskapsforer-revisor`). No law requires an AS to use an external accountant; the board is responsible for the company's accounts being subject to proper control (asl. § 6-12). Audit can be waived by the general meeting when the company is under thresholds for revenue, balance-sheet total and employees, with the rule that a parent company must meet them for the group as a whole (asl. § 7-6); the threshold amounts are set in regulation and were not looked up. Then the honest part: when you should use an accountant anyway (first year, anything outside the model, a sale of shares, foreign holdings), and what a one-hour review of Ekorn's file covers.

16. **The first year, and taking over from your accountant** (`forste-ar`, `ta-over`). Two short pages or one. For a new company: the opening balance from the incorporation, the first, often short, financial year, and the audit waiver decided at incorporation. For a company with history: what to ask the previous accountant for (last year's approved accounts, loss carried forward, cost price of each shareholding, the balance of any loan from the owner, the shareholder register) and where each number goes in Ekorn.

Possible later pages, when the first sixteen exist: *A year with nothing in it* (the minimal case, start to finish, as a picture story); *With Folio as your bank*; *Correcting a mistake in a year you have already filed*; *Winding the company up* (outside Ekorn; a signpost page).

## 4. What to measure once the site is live

- Which guide pages bring first visits, and what share continue to the scope check.
- Scope-check outcomes: how many end in "fits", and which question sends most people away. That question is the next feature to consider.
- Downloads per platform asked for, to size the Mac and Windows gap.
- Visits to *Late fees* by month, to confirm the forced-moment calendar.
