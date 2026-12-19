"""The English pages: the front page and how it works.  The rest of the site is
Norwegian, because the users are Norwegian company owners and the rules are
Norwegian law."""
from build import META, NAME, REPO, a, closing, facts, page_head, phase, scene, shot, table, u

META[("en", "home")] = (f"{NAME}: the books for a Norwegian holding company, on your own computer",
                        "A free, local, open-source app that takes a passive Norwegian holding company from the bank export to the accounts, the general-meeting protocol and the files for the authorities.",
                        "Your holding company must file three things a year.")


def home():
    return f"""<section class="hero">
  <div class="hero-text">
    <div class="hero-copy">
    <h1>Your holding company must file three things a&nbsp;year.</h1>
      <p class="lede">A shareholder register statement, a tax return and annual accounts, even when the bank shows a few fees and one dividend. {NAME} asks about what only you know, books the rest, and gets the files ready.</p>
      <p class="get"><a class="button get-here" href="{u("download")}">Get started</a><span class="fine">Free. Runs on your own computer. The app itself is in Norwegian.</span></p>
    </div>
    {scene("home", "A squirrel at a desk with a laptop and a checklist, three binders on the shelf and a magpie at the window", eager=True)}
  </div>
</section>

<section class="watch">
  <p class="watch-quote">“Seven lines in the bank last year. The books still have to be kept.”</p>
  <div class="stage wide-demo">{shot("veiviser", "The wizard in the app asks what a payment of 10,000 kroner to the owner was, with an explanation under each choice", "The wizard in the Linux app, with the example company that comes with the source. Each choice says what it does to the accounts.")}</div>
  <p class="more-link">{a("/en/how-it-works/", "How a year goes")}</p>
</section>

<section class="more">
  <h2>What it is</h2>
  {facts([
      ("For passive holding companies", "A Norwegian limited company (AS) that owns shares in other companies and otherwise only has bank fees and bank interest, and perhaps receives and pays dividends."),
      ("A wizard, not a ledger", "It reads the bank's CSV export and asks plain questions about what it cannot decide. Each choice explains what it does. A choice that is not lawful is blocked, with the reason."),
      ("It does not guess", "The bookkeeping model is small and locked. Anything that does not fit stops the year, and the app says an accountant must take it."),
      ("Everything stays with you", "The books are a folder on your computer. The app has no account and connects to nothing."),
  ])}
</section>

<section class="more">
  <h2>What it is not</h2>
  <div>
  <p>{NAME} is a tool, <strong>not an accountant</strong>. It <strong>does not submit</strong> to the authorities yet: it writes the files, and you submit them yourself, for now with <a href="https://github.com/olefredrik/Wenche">Wenche</a>. It covers <strong>only passive holding companies</strong>. Have an accountant review the first year.</p>
  {table(["", "Where it stands"], [
      ("Wizard, receipts, review document, protocol, files for the authorities, locking, encrypted backup", "Done, in the terminal (<code>ekorn</code>) and the Linux app (<code>ekorn-app</code>)"),
      ("Mac and Windows app", "Not built. The terminal program can be built there"),
      ("Ready-made downloads", "None yet. You build from source"),
      ("Submitting from the app", "Not built"),
  ], "status")}
  </div>
</section>

<section class="more">
  <h2>Do I need an AI?</h2>
  {facts([
      ("No", "The app asks the questions and does the arithmetic itself. No language model keeps the books."),
      ("You may use one", "An AI assistant that can run commands can walk you through the wizard, or read a finished year as a critical reader. It never answers on your behalf and changes nothing."),
  ])}
</section>

<section class="more">
  <h2>Credit</h2>
  <div><p>{NAME} is its own project. It builds on ideas and MIT-licensed code from <a href="https://github.com/olefredrik/Bodil">olefredrik/Bodil</a>, the original bookkeeping template, and <a href="https://github.com/olefredrik/Wenche">olefredrik/Wenche</a>, the submission tool whose XML generation was ported to Rust. {a(u("credits"), "Credits (Norwegian)")}.</p></div>
</section>
""" + closing("en")


META[("en", "how")] = (f"How {NAME} works: from bank export to a locked year in seven steps",
                       "Bank export, wizard, receipts, review, protocol, files for the authorities and lock. What you do and what the app does at each step, for a passive Norwegian holding company.",
                       "From bank export to a locked year, in seven steps")


def how():
    return page_head("From bank export to a locked year, in seven steps", "You do one financial year at a time, after it has ended. You do what only you can. The app does the rest, and shows what it did.", "how", "A squirrel pointing at a list of seven items on the wall, the first three ticked") + f"""
  {phase("Book", [
    ("1. Get the bank file", "Download the year's transactions as CSV from your bank. The app reads commas and semicolons, Norwegian dates and amounts, and one amount column or separate in and out columns."),
    ("2. Answer the questions", "The wizard goes through the year line by line. Bank fees, interest and dividends from companies you own it books itself. It asks about the rest: what a transfer to you was, the balance on 31 December, unpaid bills, and whether the board proposes a dividend."),
    ("It does not guess", "If the balance does not match the bank, the year stops until the error is found. Answers are saved as you go."),
  ])}
  {phase("Check", [
    ("3. Attach the receipts", "The app says exactly which documents the year needs and why, and notices if one is changed afterwards."),
    ("4. Have someone look it over", "One file with everything an accountant needs: your answers, the rules applied, the transactions, the tax calculation and the checks. Without national identity numbers."),
    ("5. The protocol", "You give the date of the general meeting. The app writes the protocol from the checked accounts. You read it, correct it and sign."),
    ("Every figure is checked", "Before anything is written, the transactions are run through the bookkeeping model and compared figure by figure. The specifications and a SAF-T file are written too."),
  ], " night")}
  {phase("File and lock", [
    ("6. The files for the authorities", "The annual accounts (RR-0002), the tax return with its business specification, and the shareholder register statement (RF-1086), as files. <strong>Nothing is sent.</strong> You submit them yourself."),
    ("7. Lock and back up", "When the filing is confirmed, you lock the year with a checksum of every file, and make an encrypted copy to keep somewhere else."),
    ("The log", "Everything done, checked and written is in a log you can read. Lines are only added."),
  ])}
<section class="more"><h2>The four dates</h2><div>{table(["When", "What", "To"], [
    ("31 January", "Shareholder register statement (RF-1086)", "The Tax Administration"),
    ("31 May", "Tax return", "The Tax Administration"),
    ("30 June", "Ordinary general meeting", "The company itself"),
    ("31 July", "Annual accounts", "The Register of Company Accounts"),
])}<p class="fine table-note">The dates as the app shows them. Check the authorities' own pages for the current year. The Norwegian guide explains each: {a(u("guide"), "Slik fører du regnskapet for et holdingselskap")}.</p></div></section>
<section class="more"><h2>Get it</h2><div><p>There are no ready-made downloads yet. You build from source with Rust; the window needs GTK 4 and libadwaita on Linux.</p>
<pre style="background:var(--paper);box-shadow:0 0 0 1px var(--line);border-radius:14px;padding:1rem 1.2rem;overflow-x:auto;font:400 .9rem/1.6 ui-monospace,Menlo,Consolas,monospace">git clone {REPO} ekorn && cd ekorn
cargo build --release</pre>
<p>{a(REPO + "#readme", "The README")} has the rest, in Norwegian.</p></div></section>""" + closing("en")


PAGES = {"home": home, "how": how}
