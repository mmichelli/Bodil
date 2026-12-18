#!/usr/bin/env python3
"""Lov: slå opp gjeldende lovtekst fra Lovdatas åpne data.

    python3 scripts/lov.py aksjeloven 8-1          # én paragraf
    python3 scripts/lov.py bokføringsforskriften 7-8
    python3 scripts/lov.py --sok "tilleggsutbytte"  # søk i regnskapslovene
    python3 scripts/lov.py --liste                  # lovene med kortnavn her
    python3 scripts/lov.py --oppdater               # hent datasettene på nytt

Henter «Gjeldende lover» og «Gjeldende sentrale forskrifter» fra Lovdatas åpne
API (api.lovdata.no/v1/publicData) til `.lovdata/`, som er gitignored. Teksten
er ajourført med endringer per nedlastingsdato, som skrives ut ved hvert
oppslag. Kjør --oppdater før årsoppgjøret.

Dette er lov og forskrift, ikke forarbeider, rettspraksis, uttalelser fra
Skatteetaten eller regnskapsstandarder. Teksten avgjør ikke en tolkning:
er du i tvil, spør regnskapsfører. Kun stdlib.
"""

from __future__ import annotations

import argparse
import datetime as dt
import html
import re
import sys
import tarfile
import urllib.request
from html.parser import HTMLParser
from pathlib import Path

ROT = Path(__file__).resolve().parent.parent
LAGER = ROT / ".lovdata"
API = "https://api.lovdata.no/v1/publicData/get/"
DATASETT = ["gjeldende-lover", "gjeldende-sentrale-forskrifter"]

# Regelverket den låste modellen bygger på: kortnavn -> (datasett, filnavn).
LOVER = {
    "bokføringsloven": ("gjeldende-lover", "nl/nl-20041119-073.xml"),
    "bokføringsforskriften": ("gjeldende-sentrale-forskrifter", "sf/sf-20041201-1558.xml"),
    "regnskapsloven": ("gjeldende-lover", "nl/nl-19980717-056.xml"),
    "aksjeloven": ("gjeldende-lover", "nl/nl-19970613-044.xml"),
    "skatteloven": ("gjeldende-lover", "nl/nl-19990326-014.xml"),
    "skatteforvaltningsloven": ("gjeldende-lover", "nl/nl-20160527-014.xml"),
}
ALIAS = {"bokfl": "bokføringsloven", "bokff": "bokføringsforskriften", "rskl": "regnskapsloven",
         "asl": "aksjeloven", "sktl": "skatteloven", "sktfvl": "skatteforvaltningsloven"}


class Feil(Exception):
    pass


def hent(tving: bool = False) -> None:
    """Laster ned og pakker ut datasettene hvis de mangler."""
    for navn in DATASETT:
        mappe = LAGER / navn
        if mappe.exists() and not tving:
            continue
        LAGER.mkdir(exist_ok=True)
        arkiv = LAGER / f"{navn}.tar.bz2"
        print(f"Henter {navn} fra Lovdata ...", file=sys.stderr)
        try:
            with urllib.request.urlopen(API + arkiv.name, timeout=120) as svar:
                arkiv.write_bytes(svar.read())
        except OSError as e:
            raise Feil(f"Fikk ikke hentet {arkiv.name} fra api.lovdata.no: {e}") from None
        mappe.mkdir(exist_ok=True)
        with tarfile.open(arkiv) as tf:
            tf.extractall(mappe, filter="data")  # nekter stier ut av mappa og spesialfiler
        arkiv.unlink()
        (mappe / "HENTET").write_text(dt.date.today().isoformat(), encoding="utf-8")


def finn_lov(navn: str) -> tuple[str, Path]:
    n = navn.strip().lower()
    n = ALIAS.get(n, n)
    treff = [k for k in LOVER if k == n] or [k for k in LOVER if k.startswith(n)]
    if len(treff) != 1:
        raise Feil(f"Kjenner ikke «{navn}». Velg blant: {', '.join(LOVER)} "
                   f"(eller {', '.join(ALIAS)}).")
    datasett, fil = LOVER[treff[0]]
    return treff[0], LAGER / datasett / fil


class Paragrafer(HTMLParser):
    """Plukker ut teksten i hver <article class="legalArticle" data-name="§...">."""

    def __init__(self) -> None:
        super().__init__(convert_charrefs=True)
        self.ut: dict[str, list[str]] = {}
        self.naa: str | None = None
        self.dybde = 0
        self.tittel = ""
        self._i_tittel = False

    def handle_starttag(self, tag, attrs):
        a = dict(attrs)
        if tag == "title":
            self._i_tittel = True
        if tag == "article":
            if self.naa is None and "legalArticle" in (a.get("class") or ""):
                self.naa = (a.get("data-name") or "").replace(" ", "")
                self.dybde = 0
                self.ut[self.naa] = []
            elif self.naa is not None:
                self.dybde += 1
                biter = self.ut[self.naa]
                if not (biter and biter[-1].startswith("\n  ")):  # ikke rett etter et listepunkt
                    biter.append("\n\n")
        elif self.naa is not None and tag == "li":
            self.ut[self.naa].append(f"\n  {a.get('data-name') or '-'} ")
        elif self.naa is not None and tag in ("h2", "h3", "br", "tr"):
            self.ut[self.naa].append("\n")

    def handle_endtag(self, tag):
        if tag == "title":
            self._i_tittel = False
        if tag == "article" and self.naa is not None:
            if self.dybde == 0:
                self.naa = None
            else:
                self.dybde -= 1
        elif self.naa is not None and tag in ("h2", "h3"):
            self.ut[self.naa].append("\n")

    def handle_data(self, data):
        if self._i_tittel:
            self.tittel += data
        if self.naa is not None:
            self.ut[self.naa].append(data)


def les_lov(sti: Path) -> tuple[str, dict[str, str], dict[str, str]]:
    if not sti.exists():
        raise Feil(f"Fant ikke {sti.relative_to(ROT)}. Kjør med --oppdater.")
    raa = sti.read_text(encoding="utf-8")
    p = Paragrafer()
    p.feed(raa)
    tekst = {}
    for navn, biter in p.ut.items():
        t = re.sub(r"[ \t\u00a0]+", " ", "".join(biter))
        tekst[navn] = re.sub(r"\n\s*\n\s*", "\n\n", t).strip()
    meta = {k: html.unescape(re.sub(r"<[^>]+>", "", v)).strip() for k, v in re.findall(
        r'<dt class="(legacyID|lastChangeInForce|refid)">[^<]*</dt><dd[^>]*>(.*?)</dd>', raa)}
    return p.tittel.strip(), tekst, meta


def hentet_dato(sti: Path) -> str:
    merke = sti.parents[1] / "HENTET"
    return merke.read_text(encoding="utf-8").strip() if merke.exists() else "ukjent dato"


def vis(lov: str, paragraf: str) -> None:
    navn, sti = finn_lov(lov)
    tittel, tekst, meta = les_lov(sti)
    nokkel = "§" + paragraf.replace("§", "").replace(" ", "")
    if nokkel not in tekst:
        like = [k for k in tekst if k.startswith(nokkel)][:8]
        raise Feil(f"Fant ikke {nokkel} i {navn}."
                   + (f" Mente du {', '.join(like)}?" if like else ""))
    print(f"{tittel}\n{meta.get('legacyID', '')}, siste endring i kraft "
          f"{meta.get('lastChangeInForce', 'ukjent')}. Hentet fra Lovdata {hentet_dato(sti)}.")
    print(f"https://lovdata.no/{meta.get('refid', '')}/{nokkel}\n")
    print(tekst[nokkel])


def sok(ord_: str, lov: str | None) -> None:
    lover = [finn_lov(lov)[0]] if lov else list(LOVER)
    monster = re.compile(re.escape(ord_), re.IGNORECASE)
    antall = 0
    for navn in lover:
        _, tekst, _ = les_lov(finn_lov(navn)[1])
        for par, t in tekst.items():
            m = monster.search(t)
            if not m:
                continue
            antall += 1
            start = max(0, m.start() - 70)
            utdrag = " ".join(t[start:m.end() + 110].split())
            overskrift = t.splitlines()[0][:70]
            print(f"{navn} {overskrift}\n    ...{utdrag}...\n")
    print(f"{antall} paragrafer nevner «{ord_}».")


def main() -> int:
    p = argparse.ArgumentParser(description="Slå opp gjeldende lovtekst fra Lovdatas åpne data.")
    p.add_argument("lov", nargs="?", help="Kortnavn, f.eks. aksjeloven eller asl")
    p.add_argument("paragraf", nargs="?", help="Paragraf, f.eks. 8-1")
    p.add_argument("--sok", metavar="ORD", help="Søk etter et ord eller uttrykk")
    p.add_argument("--liste", action="store_true", help="List lovene med kortnavn")
    p.add_argument("--oppdater", action="store_true", help="Hent datasettene på nytt")
    args = p.parse_args()
    try:
        if args.liste:
            for navn, (_, fil) in LOVER.items():
                kort = next((a for a, n in ALIAS.items() if n == navn), "")
                print(f"  {navn:26} {kort:8} {fil}")
            return 0
        hent(tving=args.oppdater)
        if args.sok:
            sok(args.sok, args.lov)
        elif args.lov and args.paragraf:
            vis(args.lov, args.paragraf)
        elif not args.oppdater:
            p.print_help()
    except Feil as e:
        print(e, file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
