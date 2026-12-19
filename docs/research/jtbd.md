# Jobs to be done: the owner of a passive holding company

Reviewed 18 December 2026. Companion to `competitors.md` and `entry-points.md`.

**How far to trust this.** I found no forum threads, reviews or surveys of holding-company owners that I could open; the search returned vendor pages and authority pages. The jobs below are therefore inferred from three things: what the law forces the owner to do (looked up with `scripts/lov.py` on 18 December 2026), how the competing products pitch themselves (see `competitors.md`), and what Ekorn's own documentation says its user tests showed. The quotes are written in the customer's voice as hypotheses, not recorded statements. Test them in interviews before building copy on them. Amounts marked unverified come from secondary sources.

## 1. Who this is

One person, usually the sole shareholder, sole board member and "daglig leder" in practice. They set up the holding company on someone's advice, often when they started or bought into an operating company, because gains and dividends received by a company are largely tax-free under fritaksmetoden (sktl. § 2-38). The company owns shares in one to three companies and has a bank account. In a normal year the bank statement has a handful of lines: a fee each month, a little interest, perhaps a dividend in, perhaps a transfer to or from the owner.

They are competent, often technical, and not an accountant. The company is not their job. They think about it four times a year, each time because a deadline is close.

## 2. The jobs

Each is phrased as the owner would say it, then as a job statement.

### Functional

1. **"I just need to get this delivered before the deadline."**
   When a filing date is two weeks away, I want to turn what I have (the bank statement) into what the authority wants, so I do not get a fee.

2. **"There are twelve bank fees and one dividend. Why does this need an accounting system?"**
   When my company has almost no transactions, I want the effort and cost to match, so I am not paying a monthly subscription or an accountant's minimum fee for twenty lines.

3. **"I moved money between myself and the company. What was that, actually?"**
   When I transferred money to or from the company, I want to be told what my choices are (loan repaid, dividend, loan to me) and what each one means, so I do not do something illegal or taxable by accident. This is the one question that needs judgement in a passive year, and it is where asl. §§ 8-1 and 8-7 and sktl. § 10-11 fourth ledd bite.

4. **"Can I take out dividend this year, and how much?"**
   When I want money out, I want to know whether the last approved balance sheet allows it, so the decision is lawful (asl. §§ 8-1, 8-2).

5. **"What am I supposed to keep, and for how long?"**
   When the year is done, I want one place with the accounts, the vouchers and the protocol, so I can produce them if anyone asks. Bokføringsloven § 13 requires five years for the accounts and the vouchers; aksjeloven § 5-16 requires the protocol to be kept for the life of the company.

6. **"I need a protocol. What does it even say?"**
   When I am the only shareholder, I want the general-meeting protocol written from the numbers, so I sign a correct document and do not make one up (asl. §§ 5-5, 5-7, 5-7 a, 5-16).

7. **"Tell me what is due next."**
   When I open the thing in January, I want to see which of the four dates is next and what is missing for it, so I do not have to remember the yearly cycle.

8. **"I want someone who knows this to look at it once."**
   When I have done the first year myself, I want to hand an accountant one file they can check quickly, so I pay for an hour and not for a year.

### Emotional

9. **"I don't want a letter from Skatteetaten."**
   I want to stop carrying a low, constant worry that I have missed something or filed something wrong.

10. **"I want to understand what I signed."**
    As the board, I sign the accounts (rskl. § 3-5). I want to know why each number is what it is, so I am not signing on faith.

11. **"I don't want my finances in yet another cloud account."**
    My holding company is my private wealth. I want the books, and my national identity number, to stay with me.

12. **"I don't want to feel stupid."**
    I want questions in plain Norwegian, not "debet 1920, kredit 2910", and I want the tool to say so when something is beyond it instead of letting me guess.

### Social

13. **"My accountant, my co-founders and the bank should see a tidy company."**
    The årsregnskap is public at Brønnøysund. I want it to look as if a professional made it, and I want it there on time, because a late or missing account is visible to anyone who looks the company up.

14. **"I want to be able to say I do it myself, and that it is done properly."**
    Among founders and developers, running your own holding company without an accountant is a small point of competence. The claim only works if the result holds up to review.

15. **"I don't want to be the board member who is personally liable."**
    If a late fee is not paid, the board members are jointly liable for it (rskl. § 8-3 second ledd).

## 3. The year: forced moments

The owner does not choose when to think about this. Four dates do. Dates are the statutory ones; when a date falls on a weekend the practical deadline can move (for income year 2026, sources give Monday 1 February 2027 for aksjonærregisteroppgaven).

| When | What is due | To whom | Basis (looked up) | If late |
|---|---|---|---|---|
| **31 January** | Aksjonærregisteroppgaven (RF-1086) for the year just ended | Skatteetaten | sktfvl. § 7-7 (duty to report shareholders, dividends, share value). Deadline itself is from regulation, not looked up | Daily tvangsmulkt (sktfvl. § 14-1). Secondary sources say half a rettsgebyr per day; they disagree on the cap: one says up to 20 days, about 13 450 kr at a rettsgebyr of 1 345 kr; the law's general cap is 50 times the rettsgebyr. Unverified against Skatteetaten |
| **31 May** | Skattemelding for the company, with næringsspesifikasjon | Skatteetaten | sktfvl. § 8-2 (duty to file). Deadline from regulation, not looked up | Daily tvangsmulkt, stops when you file. Law cap: 50 times the rettsgebyr (sktfvl. § 14-1 second ledd). Daily rate for 2026 not verified |
| **30 June** | Ordinary general meeting: approve the accounts, decide dividend | The company itself | asl. § 5-5 (within six months); rskl. § 3-1 (accounts adopted within six months) | No fee as such, but the accounts cannot be filed without it, and a dividend decided without it is unlawful |
| **31 July** | Årsregnskap | Regnskapsregisteret, Brønnøysund | rskl. § 8-2 (one month after adoption); § 8-3 (fee if not sent before 1 August) | Forsinkelsesgebyr for up to 26 weeks (rskl. § 8-3). Secondary source (Sticos): one rettsgebyr per week for 8 weeks, two for the next 10, three for the last 8; maximum 69 940 kr, a figure Brønnøysundregistrene also states. Board members jointly liable if unpaid |

Smaller forced moments inside the year:

- **Mid-January:** the bank's årsoppgave arrives; the year's bank export can be downloaded. First realistic day to start.
- **January–March:** the companies the holding owns shares in send RF-1088 with the tax value of the shares. The skattemelding needs it, so it cannot be finished before this arrives.
- **Whenever money moves between owner and company.** The only moment during the year when a decision is made that the books must later explain.
- **When a dividend is received.** Affects tax (3 % of an exempt dividend is taxable unless the group exception applies, sktl. § 2-38 sixth ledd) and makes a dividend onward to the owner possible the year after.
- **The letter.** A warning of tvangsmulkt or a fee from Brønnøysund. The strongest trigger there is.
- **2026–2027 specifically:** the letter from Skatteetaten saying the Altinn form for aksjonærregisteroppgaven is gone and an end-user system is required.

The emotional curve: nothing from August to December, a small spike in late January ("oh, that one"), a larger one in May, and the real dread in late July when the last date coincides with the summer holiday.

## 4. What the owner uses today, and why they would fire it

| Current solution | Hired because | Fired when |
|---|---|---|
| The accountant | "Someone else is responsible"; came with the operating company | The invoice arrives and is larger than the company's whole cost base; the accountant is slow before a deadline; the owner realises they still had to explain every transfer themselves |
| A general accounting system (Fiken and similar) | Already used it for the operating company; it files | The yearly renewal for a company with no activity; a price increase; a year-end assistant that asks questions the owner cannot answer |
| Altinn by hand plus a spreadsheet | Free; "it's only a few numbers" | The manual forms are withdrawn (2026); a number does not reconcile; the owner cannot remember how they did it last year |
| The original Ekorn with Claude | Free tool, the AI does the posting | Does not want to pay for or depend on an AI subscription; uneasy that a language model produced the numbers |
| Nothing, until the letter | The company is "sleeping" | The first fee |

## 5. Hiring triggers for Ekorn

- The accountant's yearly invoice, or a notice that the price is going up.
- Setting up the holding company for the first time and searching for what it requires.
- The first January after the Altinn form for aksjonærregisteroppgaven disappeared.
- A late fee last year and the resolve not to repeat it.
- A general distrust of putting personal finances in a hosted service.
- Reading about the project from a developer community (the original Ekorn and Wenche have that audience).
- The operating company was sold or wound down, and the holding company is all that is left; the accounting system subscription is now pure overhead.

## 6. What blocks switching

**Anxieties about the new thing**

- "What if it gets something wrong and I am the one who signed?" The honest answer is the review file and the first-year accountant check, not a promise.
- "It doesn't submit. So I need two tools?" A second, unfamiliar tool at the moment of highest stress.
- "I have to build it from source?" For most owners this ends the visit.
- "It is one person's project. Will it exist in three years, and will it follow rule changes?"
- "What if this year isn't a normal year?" The fear of getting halfway and being told to go to an accountant. The answer is to let people check scope before they start.
- "Where did last year's numbers come from?" Opening balances and loss carried forward must be typed in the first year, from a source the owner may not understand.

**Habits that hold the old thing in place**

- The accountant "has always done it" and holds the history.
- The accounting system already holds prior years; leaving feels like losing them.
- Once-a-year tasks are never practised, so every year is a first time. People repeat last year's method because they cannot evaluate a new one in the two weeks they have.
- Procrastination to the deadline, which rules out trying anything new.
- "It's deductible anyway" as a reason not to care about the accountant's fee.

**What reduces the anxiety (and should be on the site)**

- A scope check before anything is installed: seven yes/no questions, ending in "Ekorn fits" or "use an accountant this year".
- A complete example year for a made-up company: the bank file, every question, every output file.
- The list of what Ekorn refuses to do, stated as a feature.
- The review document shown in full.
- A plain page on what happens if the project stops: the year is a folder of readable files, and the SAF-T file can be read by other systems.
- Starting in the quiet months. A guide that says "do this in February, not in July".

## 7. What this means for the site

1. Lead with jobs 1, 2 and 9: the deadline, the disproportion and the worry. Not with "open source" or "Rust".
2. Organise the guides by the four forced moments, since that is how people arrive.
3. Give job 3 (money between owner and company) its own page and its own picture of the wizard. It is the one place where the tool visibly knows more than the owner.
4. Treat the accountant as an ally (job 8), with a page written for them.
5. Say who it is not for on the front page, above the download.
