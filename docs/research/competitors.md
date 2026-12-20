# Ekorn and the alternatives: who a holding-company owner would otherwise use

Reviewed 18 December 2026. Written in English; the site copy comes later in Norwegian.

**Update, 20 December 2026.** Ekorn now submits all three filings itself (`ekorn send`), and Wenche is no longer part of the product or offered as a route. What follows about the Wenche hand-off and a `/wenche/` page records the situation on the review date; do not build on it.

**How far to trust this.** Almost every vendor site (fiken.no, tripletex.no, conta.no, dnb.no, lucaregnskap.no, folio.no, poweroffice.no, innoro.no, kontira.no, talla.no, sporo.no) and both authorities (skatteetaten.no, brreg.no) were outside this session's allowed network. Only myntos.no and github.com could be opened directly. Everything else comes from web-search summaries of those pages, from third-party price trackers and from comparison blogs, several of which contradict each other. Every price below says where it came from, and "unverified" means I could not open the vendor's own page. No number is invented; where I found none, it says so. Law paragraphs are cited only where the text was looked up with `scripts/lov.py` on 18 December 2026. Nothing in the repository was edited.

**The one thing that changes the picture.** The "do it by hand in Altinn" route is mostly gone. Per Skatteetaten (via search summaries of its end-user-system news pages), the Altinn solution for aksjonærregisteroppgaven is discontinued in June 2026, after which every AS must deliver through an end-user system; and the skattemelding for an AS must be delivered through an accounting or year-end system, not typed into skatteetaten.no. Only the årsregnskap (RR-0002) still has a form in Altinn. So every holding-company owner is now forced to pick *some* system, for a company with perhaps twenty bank lines a year. That is the opening, and it is also why several free holding-specific services appeared in 2026.

## 1. The alternatives at a glance

| Alternative | What it is | Price (source, status) | Does for a holding company | Falls short for this job |
|---|---|---|---|---|
| **Myntos** (myntos.no) | Hosted accounting system for AS, ENK, associations and holding companies; source public under Elastic License 2.0 | Core accounting and all Altinn filings free, "no paid tiers, no voucher limit"; holding: 0 kr/year. Optional AI from 49 kr/month, optional PSD2 bank link with per-payment fees (vendor page, opened 18 Dec 2026) | Securities under fritaksmetoden, dividends, RF-1086, skattemelding and RR-0002, all submitted from the product | Full double-entry system: you still need to know what to post. Data sits on the vendor's servers (database in Frankfurt). Free with no stated business model beyond add-ons. Page showed a test-company banner and a server error when fetched |
| **Kontira** (kontira.no) | Hosted, "free accounting for small AS and holding companies" | Accounting free; skattemelding 500 kr with subscription (search summary, unverified) | Not verified in detail | Could not open the site. Pay-per-filing |
| **Innoro** (innoro.no) | Hosted, "free accounting for holding companies" | Skattemelding with næringsspesifikasjon 899 kr; årsregnskap free when you file the skattemelding there (search summary, unverified) | Publishes do-it-yourself guides aimed at holding owners "without an accountant" | Could not open the site. Pay-per-filing; cloud |
| **Talla** (talla.no) | Hosted; free shareholder register, year-end for companies with and without activity | Skattemelding with næringsspesifikasjon 899 kr (search summary, unverified) | Aksjonærregisteroppgave, year-end; publishes step-by-step articles | Could not open the site |
| **Sporo** (sporo.no) | Hosted accounting with year-end filing | No price found | Files via Altinn system user; RF-1086 supported per its help page (search summary) | Could not open the site |
| **DNB Regnskap Holdingpakken** | Bank-owned accounting system, holding package | 1 990 kr/year ex. VAT including year-end on the Norwegian page; the English page says 1 790 kr; one company and one user; 25 kr per voucher after 100; a "free until 2026" promotion for new orders (search summaries of dnb.no, conflicting, unverified) | Skattemelding and årsregnskap delivered from the system | Paid yearly forever; cloud; it is an accounting system, so the owner still does the bookkeeping. Whether RF-1086 is included was not confirmed |
| **Fiken** | The default small-business accounting system | 349 kr/month for an AS "as of April 2026" per one comparison blog; another says "from 149 kr" (smartbyra.no, conflicting, unverified). No holding-specific price found | Year-end assistant for AS, delivery to Regnskapsregisteret, skattemelding "at no extra cost" (same blog) | About 4 200 kr/year if the 349 figure is right, for a company with no sales. Invoicing, VAT and payroll features the owner never uses |
| **Tripletex** | Modular accounting system | From 249 kr/month (smartbyra.no); year-end add-on listed at 990 kr/year by a price tracker in November 2026 (pricingsaas.com). Both unverified | Year-end module for AS | Modular pricing; built for operating companies and accountants |
| **Conta** | Invoicing-first system with a free tier | Free plan for invoicing; paid from 99 kr/month (smartbyra.no; another article says 149; unverified) | Built-in year-end up to the skattemelding (same source, described for ENK) | The free tier "does not cover" what an AS must file, per the same blog. Holding support not confirmed |
| **PowerOffice Go** | Accounting system sold largely through accountants | Accounting 455 kr/month after a November 2026 increase; year-end module from 1 095 kr/year (pricingsaas.com tracker; smartbyra.no says 385; unverified) | Full system | Priced and designed for operating companies |
| **Luca** | Low-price accounting system with a "Luca Holding" product | From 109 kr/month per Luca's own llms.txt (search summary); holding price not found | A holding product exists | Price and contents of the holding product unverified |
| **Visma eAccounting, Unimicro** | General accounting systems | No price found in this session | Year-end available in both (not verified) | Nothing found that is specific to holding companies. Unimicro's blog on getting a late fee waived ranks for the fee queries |
| **Folio** | Business bank account with bookkeeping help built in | Plans listed as Mini 89, Standard 159, Avansert 359 per month by a price tracker (pricingsaas.com, no currency or contents given, unverified). No holding offering or year-end price found | Bank feed with ledger categories; Ekorn already imports from Folio's API | Whether Folio files the year-end for a holding company was not confirmed. The "holding offering" named in the brief could not be found |
| **gratisregnskap.no** | Named in the brief | Nothing found | Unknown | Search returned no page from the site. Unverified that it exists as a product |
| **Wenche** (wenche.cloud, github.com/olefredrik/Wenche) | Free, open-source (MIT) submitter for holding companies and small AS | Free; no price on the repository page | Sends RF-1086, the skattemelding with næringsspesifikasjon, and the årsregnskap through Altinn; generates the four mandatory notes. Hosted version needs only BankID; self-hosted needs your own Maskinporten client | "Assumes you already have the figures. It doesn't do bookkeeping." Says of itself that it is in active development and no replacement for professional help |
| **olefredrik/Bodil** (the original) | MIT template repository: bookkeeping for passive holding companies "driven by Claude Code" | Free, but "the only cost is that Bodil runs on Claude Code and therefore requires access to Claude" (repository README; 29 stars, v1.4.1) | Bank CSV to accounts, protocol and Wenche's `config.yaml` | Needs a paid AI subscription and a terminal; a language model does the posting; no app |
| **By hand in Altinn** | The authorities' own forms | Free | Only the årsregnskap (RR-0002) can still be typed in | RF-1086 and the skattemelding now require a system (see above). You must also still keep the books somewhere |
| **An accountant** | Authorised regnskapsfører | 8 000–15 000 kr for year-end of a small AS without employees and with tidy books; 15 000–25 000 with shareholder loans or dividends (smartbyra.no, unverified; a 2023 bank-partner price list said 10 800 kr). No holding-specific figure found | Everything, with professional liability | The cost is out of proportion to twenty bank lines; you still collect and send the documents; you wait in their queue before each deadline |

## 2. What each one teaches Ekorn

**Myntos, Kontira, Innoro, Talla, Sporo (the free holding services).** These are the real competition, and they did not exist in this form a year or two ago. "Free" is no longer a differentiator on its own: Myntos is free including submission, and it submits, which Ekorn does not. Two of them publish exactly the guide content this brief asks for ("Skattemelding holdingselskap 2026: guide uten regnskapsfører", "Årsoppgjør for AS: gjør det selv, steg for steg", "Aksjonærregisteroppgaven: frist…") and rank for the queries. *Learn:* the guide library is table stakes, not a bonus; each guide must be better sourced than theirs (paragraph, date looked up, what the app does about it). Position on what they cannot say: nothing leaves your machine, no account, no vendor who can change the price or disappear, a model that refuses rather than guesses, and a document your accountant can review. Do not compete on "free".

**DNB Holdingpakken.** A bank decided that holding companies are a segment worth a separate, cheaper package with year-end included. The package limits (one company, one user, a voucher cap) describe the same customer Ekorn has. *Learn:* say "holdingselskap" in the first line, as DNB does, and state the scope limits as plainly as a price list.

**Fiken, Tripletex, Conta, PowerOffice, Luca, Visma, Unimicro.** They sell a ledger and assume the user knows which account a transfer to the owner belongs on. Their year-end assistants are good and they submit. Their weakness for this job is everything the holding owner pays for and never opens. *Learn:* Ekorn's wizard asks "what was this transfer to you?" where they ask for a debit and a credit account; show that contrast with one screenshot. Also learn their strength: bank feeds, and a single button that files. Ekorn's CSV download and separate submission step are the two places a visitor will hesitate.

**Folio.** Owners who chose Folio chose "the bank does the boring part". *Learn:* the existing Folio import is a natural entry point ("Har du Folio?"), worth its own page.

**Wenche and the original Ekorn.** Wenche is a dependency, not a competitor: without it Ekorn's files go nowhere, because the manual routes are closed. The hosted wenche.cloud needs only BankID, which is what makes the whole chain usable by a non-developer. The original Ekorn proved the model (bank export to accounts for a passive holding) but needs Claude. *Learn:* explain the two-tool chain in one sentence on the front page ("Ekorn fører, Wenche sender"), credit both projects prominently, and be explicit that this Ekorn needs no AI and no subscription. The dependency is also the largest risk: if Wenche stalls, Ekorn's output has no free route to the authorities.

**The accountant.** The accountant sells certainty and someone to blame. Ekorn should not argue against that; it already says "let an accountant review the first year". *Learn:* make the review document a headline feature and give accountants their own page (what the file contains, that it has no national identity numbers, how long a review should take). "Use Ekorn and pay for one hour of review" is a stronger offer than "skip the accountant".

**Altinn by hand.** People who did this for years are being pushed off it in 2026–2027. *Learn:* a page that says plainly what can and cannot be done by hand now, with the date and the source, will meet them at the moment they find out.

## 3. Scorecard on the jobs (see `jtbd.md`)

| Job | Ekorn | Free hosted (Myntos and similar) | Paid system (Fiken, DNB) | Accountant |
|---|---|---|---|---|
| Get the three filings in on time | Adequate: makes the files and counts the days, but a second tool submits | Strong: one product, submits | Strong | Strong |
| Not have to learn bookkeeping | Strong: plain questions, fixed model | Adequate: still a ledger | Weak to adequate | Strong |
| Be sure it is right | Adequate to strong: locked model, checks, refuses to guess, review file; no liability | Unknown | Adequate: mature, support desk | Strong: liability |
| Pay in proportion to the work | Strong: free, no subscription | Strong | Weak | Weak |
| Keep it private | Strong, best of the set: local, no account | Weak: cloud | Weak: cloud | Adequate |
| Keep the records for years | Strong: plain files, lock with checksums, encrypted copy | Depends on the vendor surviving | Depends on continued subscription (not verified per vendor) | Adequate |
| Start in ten minutes | Weak: build from source, Linux app only, edit a YAML file | Strong: sign up in a browser | Strong | Adequate |
| Handle the unusual year | Weak by design: stops and sends you to an accountant | Adequate | Strong | Strong |

## 4. Honest positioning

**Where Ekorn wins**

- **Privacy and ownership.** The only option where the books never leave the machine and no account exists. The year is a folder of readable files plus an encrypted copy.
- **It asks questions, not account codes.** For the narrow case it covers, the owner answers what only they know and the rest follows from a fixed table.
- **It refuses.** Anything outside the model stops the wizard with a reason. No hosted competitor advertises this.
- **Checkable.** Locked model, a formal specification the code is tested against, files validated against the authorities' schemas, and one review document for an accountant.
- **No price, no lock-in, MIT.** Myntos's licence forbids offering it as a service; Ekorn's does not restrict anything.

**Where Ekorn loses**

- **It does not submit.** Every competitor in the table that makes filings also sends them. Ekorn hands over to Wenche, and uploading `config.yaml` to wenche.cloud sends the national identity numbers off the machine, which weakens the privacy claim unless Wenche is self-hosted (which requires a Maskinporten client).
- **Installation.** No downloads; build with Cargo; the window is Linux-only. The typical holding owner uses a Mac or Windows and has never opened a terminal.
- **Scope.** No employees, sales, VAT, bank loans, loans to the owner, overdrafts. One unusual event and the year goes to an accountant.
- **Notes to the accounts** are made by Wenche, not Ekorn.
- **No track record and no support desk.** A hosted vendor or an accountant answers the phone.
- **Free is matched.** Myntos is free with submission.

**Who should NOT use it**

- Anyone whose company has employees, sales, VAT registration, a bank loan, an overdraft or a loan to the owner.
- Owners with foreign shareholdings, listed-share trading, funds, or anything where fritaksmetoden needs judgement (sktl. § 2-38 third ledd has carve-outs the model does not cover).
- Companies above the small-company thresholds or with an audit obligation.
- Anyone who wants someone else to be responsible. Ekorn is a tool; the board signs.
- Anyone not comfortable installing from source today, or on Mac or Windows wanting a window.
- Anyone who is late right now with a fee running: pay an accountant or use a hosted service that submits today, and come back next year.

## 5. Gaps, ranked

1. **Submission from the app.** Worth closing, large. It is already on the roadmap. Until then the site must show the Wenche hand-off as two clear steps and be honest about the identity-number upload.
2. **Downloads for Mac and Windows.** Worth closing, large. Without it the audience is Linux developers who own a holding company.
3. **Notes.** Worth closing, medium. Small-company notes are a short fixed list for this model.
4. **Guide library.** Worth closing, medium, and cheap relative to code. Competitors already rank with it (see `entry-points.md`).
5. **A page for accountants.** Worth closing, small.
6. **Bank feed.** Defer. CSV plus the Folio import is adequate at twenty lines a year.
7. **Out of scope by design, and say so:** operating companies, payroll, VAT, invoicing, cloud sync, a mobile app.

## Sources

- Free holding services: [myntos.no](https://myntos.no/) (opened), [innoro.no](https://innoro.no/), [Innoro's skattemelding guide](https://innoro.no/artikler/skattemelding-2026-for-holdingselskap-komplett-guide), [kontira.no](https://kontira.no/), [talla.no](https://talla.no/), [Talla on year-end](https://talla.no/artikler/arsoppgjor-for-as), [Talla on aksjonærregisteroppgaven](https://talla.no/artikler/aksjonarregisteroppgave), [Sporo help](https://www.sporo.no/hjelp/arsoppgjor-og-innsending) (search summaries only)
- DNB: [Holdingpakken](https://www.dnb.no/bedrift/dagligbank/regnskap/regnskapsprogram/holdingselskap), [English page](https://www.dnb.no/en/business/daily-banking/dnb-regnskap/accounting-software/holding-company), [prices](https://www.dnb.no/bedrift/dagligbank/regnskap/priser-regnskap) (search summaries only)
- Accounting systems: [smartbyra.no price overview](https://smartbyra.no/regnskap-og-okonomi/hva-koster-regnskapsprogram-i-norge), [Fiken vs Tripletex vs Conta](https://smartbyra.no/regnskap-og-okonomi/fiken-vs-tripletex-vs-conta), [year-end in Fiken or Tripletex](https://smartbyra.no/regnskap-og-okonomi/arsoppgjor-for-sma-bedrifter/kan-jeg-gjoere-aarsoppgjoeret-selv-i-fiken-eller-tripletex), [free programs for AS](https://smartbyra.no/regnskap-og-okonomi/beste-regnskapsprogram-for-sma-bedrifter/er-gratis-regnskapsprogram-et-godt-alternativ-for-aksjeselskap), [Tripletex tracker](https://pricingsaas.com/companies/tripletex/diffs/2026W47), [PowerOffice tracker](https://pricingsaas.com/companies/poweroffice), [Folio tracker](https://pricingsaas.com/companies/folio), [Luca llms.txt](https://www.lucaregnskap.no/llms.txt)
- Accountant prices: [smartbyra.no on year-end cost](https://smartbyra.no/regnskap-og-okonomi/arsoppgjor-for-sma-bedrifter/hva-koster-det-aa-faa-regnskapsfoerer-til-aa-gjoere-aarsoppgjoer)
- Open source: [olefredrik/Wenche](https://github.com/olefredrik/Wenche) (opened), [olefredrik/Bodil](https://github.com/olefredrik/Bodil) (opened), [wenche.cloud](https://wenche.cloud)
- Filing routes: [Skatteetaten: letters to AS about delivery via end-user system](https://www.skatteetaten.no/samarbeidspartnere/sluttbrukersystemer/sbs-nyheter/brevutsending-til-as-med-informasjon-om-levering-via-sluttbrukersystem/), [Skatteetaten: tax return for companies](https://www.skatteetaten.no/en/business-and-organisation/tax-for-businesses/tax-return/companies/), [Forvis Mazars on aksjonærregisteroppgaven](https://www.forvismazars.com/no/en/insights/articles/legal/aksjonaerregisteroppgave), [Sticos on aksjonærregisteroppgaven](https://www.sticos.no/fagstoff/aksjonaerregisteroppgaven), [Altinn: annual accounts](https://info.altinn.no/en/forms-overview/bronnoysund-register-centre/annual-accounts/) (search summaries only)
