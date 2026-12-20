"""The English pages: the front page, how it works, and getting started.  The rest
of the site is Norwegian, because the users are Norwegian company owners and the
rules are Norwegian law.  The voice is docs/sprak.md, «Engelsk stemme»: British,
friendly and crisp, with the glossary's words (the guide, the minutes, supporting
documents, the shareholder register return)."""
from build import DOCS, META, NAME, NET_EN, REPO, a, closing, facts, page_head, phase, scene, shot, table, u, url

PRE = 'style="background:var(--paper);box-shadow:0 0 0 1px var(--line);border-radius:14px;padding:1rem 1.2rem;overflow-x:auto;font:400 .9rem/1.6 ui-monospace,Menlo,Consolas,monospace"'

META[("en", "home")] = (f"{NAME}: the books for a Norwegian holding company, on your own computer",
                        "A free, local, open-source app that takes a passive Norwegian holding company from the bank export to the accounts, the minutes of the general meeting, and the filings, and submits them when you say so.",
                        "Your holding company must file three things a year.")

STATUS = [
    ("The guide, supporting documents, the review, the minutes, the files for the authorities, locking", "Done, in the terminal (<code>ekorn</code>) and the Linux app (<code>ekorn-app</code>)"),
    ("Submitting from the app", "Built, and tried against recorded replies from the services. Not yet tried against the authorities’ test environment or for real, so try the test environment first. It covers the shareholder register return, the annual accounts and the tax return, from the terminal (<code>ekorn send</code>) and the window (“Submit”). The real submission opens only once you have seen exactly what will be sent and typed the organisation number. Needs a one-off set-up with Maskinporten. You finish the annual accounts and the tax return yourself in Altinn with BankID"),
    ("Storage", "Done: encrypted copies of every locked year in at least three storage places you choose (folders, S3-compatible storage in Norway, or a friend’s storage place), with a yearly check and a recovery sheet"),
    ("The note on shares in the annual accounts", "Written and sent with the annual accounts when the company owns “other shares”, as Wenche does"),
    ("Mac and Windows app", "Not built. The terminal program can be built there"),
    ("Ready-made downloads", "Coming with the next release, under Releases on GitHub: Linux with the window, and the terminal program for Mac and Windows. Until then, you build from source"),
]


def home():
    return f"""<section class="hero">
  <div class="hero-text">
    <div class="hero-copy">
    <h1>Your holding company must file three things a&nbsp;year.</h1>
      <p class="lede">The shareholder register return, the tax return and the annual accounts are all due even in a year when the bank statement holds twelve fees and a single dividend. {NAME} asks the few questions only you can answer, keeps the books from your bank’s export, and sends the three filings once you have seen them and said so.</p>
      <p class="get"><a class="button get-here" href="{url("en", "download")}">Get started</a><span class="fine">{NAME} is free and runs on your own computer, in English or Norwegian.</span></p>
    </div>
    {scene("home", "A squirrel at a desk with a laptop and a checklist, three binders on the shelf and a magpie at the window", eager=True)}
  </div>
</section>

<section class="watch">
  <p class="watch-quote">“Seven lines in the bank last year. The company still needs its books.”</p>
  <div class="stage wide-demo">{shot("veiviser", "The guide in the app asks what a payment of 10 000 kr to the owner was, with an explanation under each choice", "The guide in the Linux app, shown in Norwegian, with the example company that comes with the source. Each choice says what it does to the accounts.")}</div>
  <p class="more-link">{a(url("en", "how"), "How a year goes")}</p>
</section>

<section class="more">
  <h2>What it is</h2>
  {facts([
      ("For passive holding companies", "It is made for a Norwegian limited company (AS) that owns shares in other companies and otherwise has little beyond bank fees and bank interest, with perhaps a dividend coming in and another going out."),
      ("A guide rather than a ledger", "It reads your bank’s export and asks, in plain words, about the handful of things it cannot decide for you. Every choice says what it will do to the accounts, and a choice the law does not allow is blocked, with the reason given."),
      ("It does not guess", "The bookkeeping model is deliberately small and does not bend. When something in your year falls outside it, the app stops and tells you that this is a year for your accountant."),
      ("It submits, when you say so", f"You see exactly what will be sent, and confirm it first. {NAME} then sends the shareholder register return to Skatteetaten, and that one is done. The annual accounts and the tax return go to Altinn, where you finish them with BankID: you sign the annual accounts, and press “Send inn” for the tax return."),
      ("It keeps the year safe", "Once a year is locked, encrypted copies of it go to at least three storage places of your choosing, and the app checks every year that they can still be read."),
      ("Everything stays with you", NET_EN),
  ])}
</section>

<section class="more">
  <h2>What it is not</h2>
  <div>
  <p>{NAME} is a tool and not an accountant, so responsibility for what is filed stays with you as the board. It covers passive holding companies and nothing else. Submitting from the app is its newest part, which is why your first submission should go to the authorities’ test environment before it goes to them in earnest; <a href="https://github.com/olefredrik/Wenche">Wenche</a>, another open tool, remains an alternative for submitting. Whichever you use, have an accountant review your first year.</p>
  {table(["", "Where it stands"], STATUS, "status")}
  </div>
</section>

<section class="more">
  <h2>English or Norwegian</h2>
  {facts([
      ("The app speaks both", "You can choose English in Settings, run <code>ekorn sprak en</code>, or set <code>EKORN_SPRAK=en</code>. If you make no choice, the app follows the language of your computer."),
      ("The filings stay Norwegian", "The accounts, the minutes, the files for the authorities and the review for your accountant are always written in Norwegian, as the law and their readers both require. Laws and forms keep their Norwegian names, each with a short explanation."),
  ])}
</section>

<section class="more">
  <h2>Do I need an AI?</h2>
  {facts([
      ("No", "The app asks the questions and does the arithmetic itself, and no language model has a hand in the books."),
      ("You may use one", "If you like, an AI assistant that can run commands may walk you through the guide, or read a finished year as a critical reader would. It never answers on your behalf, and it changes nothing."),
  ])}
</section>

<section class="more">
  <h2>Credit</h2>
  <div><p>{NAME} is its own project. It builds on ideas and MIT-licensed code from <a href="https://github.com/olefredrik/Bodil">olefredrik/Bodil</a>, the original bookkeeping template, and <a href="https://github.com/olefredrik/Wenche">olefredrik/Wenche</a>, the submission tool whose filings and submission flow were ported to Rust. {a(u("credits"), "Credits (in Norwegian)")}.</p></div>
</section>
""" + closing("en")


META[("en", "how")] = (f"How {NAME} works: from bank export to a locked year in seven steps",
                       "Bank export, the guide, supporting documents, the review, the minutes, submission, and the lock. What you do and what the app does at each step, for a passive Norwegian holding company.",
                       "From bank export to a locked year, in seven steps")


def how():
    return page_head("From bank export to a locked year, in seven steps", "You do one financial year at a time, after it has ended. You do what only you can. The app does the rest, and shows you what it did.", "how", "A squirrel pointing at a list of seven items on the wall, the first three ticked") + f"""
  {phase("Do the books", [
    ("1. Get the bank file", "Download the year’s transactions from your bank, as CSV. The app reads commas and semicolons, Norwegian dates and amounts, and either one amount column or separate columns for money in and out."),
    ("2. Answer the questions", "The guide goes through the year line by line. Bank fees, interest and dividends from companies you own, it books itself. It asks about the rest: what a transfer to you was, the balance on 31.12, unpaid bills, and whether the board proposes a dividend."),
    ("It does not guess", "If the balance does not match the bank, the year stops until the error is found. Your answers are saved as you go."),
  ])}
  {phase("Check", [
    ("3. Attach the documents", "The app says exactly which supporting documents the year needs, and why, and notices if one is changed afterwards."),
    ("4. Have someone look it over", "One file with everything an accountant needs: your answers, the rules applied, the transactions, the tax calculation, and the checks. No national identity numbers."),
    ("5. The minutes", "You give the date of the general meeting. The app writes the minutes from the checked accounts. You read them, correct them, and sign."),
    ("Every figure is checked", "Before anything is written, the transactions are run through the bookkeeping model and compared figure by figure. The specifications and a SAF-T file are written too."),
  ], " night")}
  {phase("Submit and lock", [
    ("6. Submit", f"The app writes the annual accounts (RR-0002), the tax return with its business specification (næringsspesifikasjon), and the shareholder register return (RF-1086), and sends them once you have seen what will be sent and confirmed. The shareholder register return is then done. The other two wait for you in Altinn: you sign the annual accounts with BankID, and press “Send inn” for the tax return. {a(DOCS + 'maskinporten.en.md', 'The one-off set-up')}."),
    ("7. Lock and keep", "When the submission is confirmed, you lock the year with a checksum of every file. The app then puts encrypted copies in at least three storage places you choose, and checks them every year."),
    ("The log", "Everything done, checked and written is in a log you can read. Lines are only ever added."),
  ])}
<section class="more"><h2>The four dates</h2><div>{table(["When", "What", "To"], [
    ("31 January", "The shareholder register return (RF-1086)", "The Norwegian Tax Administration (Skatteetaten)"),
    ("31 May", "The tax return", "The Norwegian Tax Administration (Skatteetaten)"),
    ("30 June", "The ordinary general meeting", "The company itself"),
    ("31 July", "The annual accounts", "The Register of Company Accounts (Regnskapsregisteret)"),
])}<p class="fine table-note">A Skatteetaten deadline that falls on a Saturday, Sunday or public holiday moves to the next working day (skatteforvaltningsloven § 5-5), and the app shows the moved date. The Regnskapsregisteret deadline stays put: the late fee starts on 1 August. “Add to calendar” in the app puts ten years of deadlines in your calendar, with a reminder before each. The Norwegian guide explains each one: {a(u("guide"), "Slik fører du regnskapet for et holdingselskap (in Norwegian)")}.</p></div></section>
<section class="more"><h2>Get it</h2><div><p>Ready-made downloads are coming with the next release, under Releases on GitHub. Until then, you build it from source. {a(url("en", "download"), "Get started")} shows how.</p></div></section>""" + closing("en")


META[("en", "download")] = (f"Get started with {NAME}: build from source",
                            f"Ready-made downloads are coming with the next release. Until then, here is how to build {NAME} from source on Linux, set up the folder for the books, choose your storage places, and get ready to submit.",
                            f"Get started with {NAME}")


COMMANDS = [
    ("<code>ekorn</code>", "squirrel", "Shows where each year stands, the next step, and the deadlines"),
    ("<code>ekorn start</code>", "start", "Creates <code>selskap.yaml</code> (the company’s details) in a new folder"),
    ("<code>ekorn guide 2025</code> (<code>foer</code>)", "do the books", "The guide: books the year from the bank export, one question at a time"),
    ("<code>ekorn receipts 2025</code> (<code>bilag</code>)", "supporting documents", "Shows which documents the year needs, and attaches them"),
    ("<code>ekorn review 2025</code> (<code>gjennomgang</code>)", "review", "Everything your accountant needs to check the year, in one file"),
    ("<code>ekorn accountant 2025</code> (<code>regnskapsforer</code>)", "accountant", "A package for your accountant, and a way to read their reply"),
    ("<code>ekorn minutes 2025</code> (<code>protokoll</code>)", "minutes", "Writes the minutes of the general meeting"),
    ("<code>ekorn config 2025</code>, <code>ekorn innsending 2025</code>", "figures, submission", "Makes the figures, then the files for the authorities. Sends nothing"),
    ("<code>ekorn send 2025 …</code>", "send", "Submits one filing, after showing you what will be sent"),
    ("<code>ekorn lock 2025</code> (<code>laas</code>)", "lock", "Locks the year once everything is submitted and confirmed"),
    ("<code>ekorn lager</code>", "storage", "Your storage places, and the encrypted copies of each locked year"),
    ("<code>ekorn deadlines</code> (<code>frister</code>)", "deadlines", "The deadlines, with a calendar file if you want one"),
    ("<code>ekorn letter gebyr</code> (<code>brev</code>)", "letter", "Had a letter about a late-filing fee or a coercive fine? What it means and what to do today"),
    ("<code>ekorn sprak en</code>", "language", "Switches the app to English"),
    ("<code>selskap.yaml</code>, <code>bankeksport.csv</code>", "company, bank export", "The company’s details, and the year’s transactions from the bank"),
    ("<code>regnskap.md</code>, <code>protokoll.md</code>", "accounts, minutes", "The accounts and the minutes, always in Norwegian"),
]


def download():
    return page_head("Get started", "The app speaks English, and the main commands have English names. The file names and the field names in its files are Norwegian: the table below says what they mean. Ready-made downloads are coming with the next release. Until then, you build from source. It takes a few minutes, and you only do it once.", "download", "A squirrel at a laptop with an arrow pointing down on the screen and a box beside it") + f"""
<section class="more">
  <h2>The commands, and the Norwegian words you will see</h2>
  <div>{table(["Command or file", "In English", "What it does"], COMMANDS)}
  <p class="fine table-note"><code>ekorn help</code> lists every command, by its English name once you have chosen English. The Norwegian name in brackets works too. The field names in <code>selskap.yaml</code> are explained in English in the file itself.</p></div>
</section>
<section class="download">
  <h2>What there is now</h2>
  <ul class="platforms">
    <li class="yours"><a class="button" href="{REPO}">Linux</a><span class="fine">The app with a window (GTK 4 and libadwaita) and the terminal program. Built from source. Ubuntu 24.04 or later.</span></li>
    <li><a class="button" href="{REPO}">Mac</a><span class="fine">No app yet. The terminal program <code>ekorn</code> can be built with Rust.</span></li>
    <li><a class="button" href="{REPO}">Windows</a><span class="fine">No app yet. The terminal program <code>ekorn</code> can be built with Rust.</span></li>
  </ul>
  <p class="fine">The buttons go to the source on GitHub. Ready-made downloads are coming with the next release, under {a(REPO + "/releases", "Releases on GitHub")}, with a checksum for each file. Not sure the company suits {NAME}? {a(u("check"), "Take the check first (in Norwegian)")}.</p>
</section>
<section class="article solo"><div class="prose">
<h2>1. Build</h2>
<p>You need <a href="https://rustup.rs">Rust</a>. For the window you also need GTK 4 and libadwaita.</p>
<pre {PRE}><code>sudo apt install libgtk-4-dev libadwaita-1-dev     # only for the app with a window
git clone {REPO} ekorn && cd ekorn
cargo build --release</code></pre>
<p>You get two programs in <code>target/release/</code>: <code>ekorn-app</code> (the window) and <code>ekorn</code> (the terminal). They do the same things and read the same files. It helps to put them somewhere on your <code>PATH</code>.</p>
<h2>2. Choose English</h2>
<pre {PRE}><code>ekorn sprak en       # or Settings in the window, or EKORN_SPRAK=en</code></pre>
<p>The app then speaks English. What goes to the authorities and your accountant stays in Norwegian.</p>
<h2>3. Make the folder for the books</h2>
<pre {PRE}><code>mkdir ~/holding && cd ~/holding
ekorn start          # writes selskap.yaml (a template) and .gitignore</code></pre>
<p>In the window, you fill in the company in a form (“Fill in the company”), and Ekorn makes <code>selskap.yaml</code> from it. The form checks the organisation number, the national identity number and that the opening balance adds up before anything is saved. If the company has more than one shareholder, add the others to the file afterwards.</p>
<p>In the terminal, you fill in <code>selskap.yaml</code> yourself: the name, organisation number, share capital, shareholders, shareholdings, and the opening balance, which is the balance sheet on 31.12 of the year before the first year you do. The file explains each field. It holds national identity numbers, so never share it or put it in git.</p>
<h2>4. Do the first year</h2>
<pre {PRE}><code>ekorn-app                                   # the window
ekorn guide 2025 --bank statement.csv       # or the terminal</code></pre>
<p>Download last year’s transactions from your bank as CSV first. {a(url("en", "how"), "How the rest of the year goes")}.</p>
<h2>5. Choose your storage places</h2>
<pre {PRE}><code>ekorn ny-nokkel                                   # once: the key the copies are encrypted with
ekorn lager legg-til mappe /media/usb --land NO   # or “Storage” in the window</code></pre>
<p>Add at least three places for the copies of each locked year: folders (a USB disk, a NAS, a folder Jottacloud keeps in sync), S3-compatible storage in Norway, or a friend’s storage place with an invitation code. Places outside the EEA, the UK and Switzerland are refused (bokføringsforskriften § 7-5, the Bookkeeping Regulations). Print the recovery sheet (<code>ekorn lager gjenopprettingsark</code>) and keep it somewhere safe.</p>
<h2>6. Set up submission</h2>
<p>To submit from the app, the company needs a client with Maskinporten, the authorities’ log-in for programs. It is a one-off set-up. Making the key and testing the log-in take minutes. The rest waits on approvals from Digdir, Skatteetaten and Altinn, and how long that takes is not up to us, so start well before your first deadline. {a(DOCS + "maskinporten.en.md", "The set-up, step by step")}.</p>
<h2>More than one company</h2>
<p>Each company has its own folder, with its own <code>selskap.yaml</code>. In the terminal, work in the folder (<code>cd ~/holding</code>), or name it: <code>ekorn --mappe ~/other-holding</code>. Set <code>EKORN_MAPPE</code> to make one folder the default, in the terminal and the window alike. It wins over the folder you’re in, and if that folder holds another company, Ekorn says so. <code>--mappe</code> wins over both. Run <code>ekorn</code> in a folder without a company, and it lists the companies you’ve used. The window opens the one you used last, and “Open another company …” at the foot of the sidebar (<kbd>Ctrl</kbd>+<kbd>O</kbd>) switches. The dialog tells you which company is open now.</p>
<h2>Want to try it without your own company?</h2>
<p>The source has an example company (<code>selskap.example.en.yaml</code>) and an example bank file (<code>bankeksport.example.csv</code>) with seven lines. Copy them to an empty folder, and do a year with made-up figures.</p>
<div class="note-box warn"><p><strong>{NAME} is a tool, not an accountant.</strong> It covers passive holding companies and nothing else, and what it produces is yours to check before you submit it. Submitting from the app is its newest part, so send to the authorities’ test environment the first time, and have an accountant review your first year. {a(u("limits"), "Limits and responsibility (in Norwegian)")}.</p></div>
<p class="fine">The full user guide is in the {a(REPO + "#readme", "README (in Norwegian)")} on GitHub. To contribute or change something: {a(REPO + "/blob/main/DEVELOPERS.md", "DEVELOPERS.md (in Norwegian)")}.</p>
</div></section>""" + closing("en")


PAGES = {"home": home, "how": how, "download": download}
