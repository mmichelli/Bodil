#!/usr/bin/env python3
"""Lås et innsendt regnskapsår, og kontroller at låste år ikke er endret.

Bokføringsloven krever at bokførte opplysninger ikke kan endres uten spor, og at
regnskapsmaterialet er sikret mot urettmessig endring. En fil på disk kan ikke
hindre en endring, men den kan gjøre enhver endring synlig:

  1. `laas.py <år>` skriver `<år>/laast.json` med SHA-256 av hver fil i årets
     mappe, utgående balanse, og hashen av forrige års lås (en kjede).
  2. Låsen committes og tagges `innsendt/<år>`. Når taggen er pushet, ligger
     hashen utenfor din egen maskin.
  3. `laas.py --kontroller` regner alt ut på nytt. Den kjøres av CI på hver
     push og av `tla_sjekk.py` før hvert årsoppgjør.

Feil i et låst år rettes med et nytt bilag i det åpne året, aldri ved å endre
det låste.

Exit 0 = i orden. Exit 1 = et låst år er endret. Exit 2 = kunne ikke kjøre.
"""

from __future__ import annotations

import argparse
import datetime as dt
import hashlib
import json
import re
import subprocess
import sys
from pathlib import Path

ROT = Path(__file__).resolve().parent.parent
if str(ROT) not in sys.path:
    sys.path.insert(0, str(ROT))

from scripts.tla_sjekk import BALANSELINJER, Feil, kr, les_regnskap, tall  # noqa: E402

LAASFIL = "laast.json"
TAGG = "innsendt/{aar}"
# Uten disse er et år ikke ferdig ført. Resten av mappa låses som den er.
PAAKREVD = ("regnskap.md",)
ANBEFALT = ("protokoll.md", "spesifikasjoner.md", "saf-t.xml", "bankeksport.csv")
UTELATT = {LAASFIL, ".gitkeep", ".DS_Store"}


def sha256(sti: Path) -> str:
    h = hashlib.sha256()
    with sti.open("rb") as f:
        for blokk in iter(lambda: f.read(1 << 20), b""):
            h.update(blokk)
    return h.hexdigest()


def git(rot: Path, *arg: str) -> str | None:
    try:
        p = subprocess.run(["git", "-C", str(rot), *arg], capture_output=True, text=True)
    except OSError:
        return None
    return p.stdout if p.returncode == 0 else None


def filer_i_aar(mappe: Path) -> list[Path]:
    return sorted(f for f in mappe.rglob("*")
                  if f.is_file() and f.name not in UTELATT and "__pycache__" not in f.parts)


def i_git(rot: Path, sti: Path) -> bool:
    ut = git(rot, "ls-files", "--error-unmatch", str(sti.relative_to(rot)))
    return ut is not None


def utgaaende_balanse(regnskap: Path) -> dict[str, int]:
    b = les_regnskap(regnskap)["balanse"]
    return {k: tall(b, 1, p) or 0 for k, p in BALANSELINJER.items()}


def inngaaende_balanse(regnskap: Path) -> dict[str, int] | None:
    b = les_regnskap(regnskap)["balanse"]
    fjor = {k: tall(b, 2, p) for k, p in BALANSELINJER.items()}
    if fjor.get("bankinnskudd") is None:
        return None
    return {k: v or 0 for k, v in fjor.items()}


def laaste_aar(rot: Path) -> list[int]:
    return sorted(int(m.parent.name) for m in rot.glob(f"[12][0-9][0-9][0-9]/{LAASFIL}"))


def les_laas(rot: Path, aar: int) -> dict:
    return json.loads((rot / str(aar) / LAASFIL).read_text(encoding="utf-8"))


# --- Låsing --------------------------------------------------------------------

def laas(rot: Path, aar: int, i_dag: dt.date | None = None) -> tuple[Path, list[str]]:
    """Skriver <år>/laast.json. Returnerer stien og eventuelle merknader."""
    mappe = rot / str(aar)
    laasfil = mappe / LAASFIL
    if laasfil.exists():
        raise Feil(f"{aar} er allerede låst ({laasfil.relative_to(rot)}). En lås skrives "
                   "ikke på nytt: rett feil med et bilag i det åpne året.")
    for navn in PAAKREVD:
        if not (mappe / navn).exists():
            raise Feil(f"Fant ikke {aar}/{navn}. Året er ikke ført ferdig.")
    forrige = None
    if (rot / str(aar - 1) / "regnskap.md").exists():
        if not (rot / str(aar - 1) / LAASFIL).exists():
            raise Feil(f"{aar - 1} er ikke låst. År låses i rekkefølge: kjør "
                       f"`python3 scripts/laas.py {aar - 1}` først.")
        forrige = {"aar": aar - 1, "sha256": sha256(rot / str(aar - 1) / LAASFIL)}
    funn, _ = kontroller(rot)
    if funn:
        raise Feil("Et tidligere låst år er endret. Rydd opp i det før et nytt år låses:\n  - "
                   + "\n  - ".join(funn))
    merknader = [f"{aar}/{navn} finnes ikke og blir ikke med i låsen."
                 for navn in ANBEFALT if not (mappe / navn).exists()]
    filer = {}
    for f in filer_i_aar(mappe):
        rel = f.relative_to(mappe).as_posix()
        filer[rel] = {"sha256": sha256(f), "i_git": i_git(rot, f)}
    utenfor = sorted(n for n, d in filer.items() if not d["i_git"])
    if utenfor:
        merknader.append("Ligger ikke i git og må sikkerhetskopieres et annet sted "
                         "(oppbevaringsplikt i fem år): " + ", ".join(utenfor))
    data = {
        "aar": aar,
        "laast": (i_dag or dt.date.today()).isoformat(),
        "forrige": forrige,
        "utgaaende_balanse": utgaaende_balanse(mappe / "regnskap.md"),
        "filer": filer,
    }
    laasfil.write_text(json.dumps(data, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    return laasfil, merknader


# --- Kontroll ------------------------------------------------------------------

def kontroller(rot: Path, streng: bool = False) -> tuple[list[str], list[str]]:
    """Regner ut alle låser på nytt. Returnerer (funn, merknader)."""
    funn: list[str] = []
    merknader: list[str] = []
    for aar in laaste_aar(rot):
        mappe = rot / str(aar)
        try:
            data = les_laas(rot, aar)
        except (ValueError, OSError) as e:
            funn.append(f"{aar}: låsen kan ikke leses ({e}).")
            continue
        naa = {f.relative_to(mappe).as_posix(): f for f in filer_i_aar(mappe)}
        for navn, d in sorted(data.get("filer", {}).items()):
            if navn not in naa:
                if d.get("i_git") or streng:
                    funn.append(f"{aar}/{navn} er slettet etter låsing.")
                else:
                    merknader.append(f"{aar}/{navn} ligger ikke i git og finnes ikke her. "
                                     "Den kan ikke kontrolleres på denne maskinen.")
            elif sha256(naa[navn]) != d["sha256"]:
                funn.append(f"{aar}/{navn} er endret etter låsing {data.get('laast')}.")
        for navn in sorted(set(naa) - set(data.get("filer", {}))):
            funn.append(f"{aar}/{navn} er lagt til etter låsing.")

        # Kjeden: forrige års lås skal være den dette året ble låst oppå.
        forrige = data.get("forrige")
        if forrige:
            f = rot / str(forrige["aar"]) / LAASFIL
            if not f.exists():
                funn.append(f"{aar}: låsen for {forrige['aar']} mangler.")
            elif sha256(f) != forrige["sha256"]:
                funn.append(f"{forrige['aar']}/{LAASFIL} er endret etter at {aar} ble låst.")

        # Taggen: låsen skal være den som ble tagget ved innsending.
        tagg = TAGG.format(aar=aar)
        tagget = git(rot, "show", f"{tagg}:{aar}/{LAASFIL}")
        if tagget is None:
            merknader.append(f"{aar} er låst, men taggen {tagg} finnes ikke her. Uten en "
                             "pushet tagg er låsen bare lokal.")
        elif tagget != (mappe / LAASFIL).read_text(encoding="utf-8"):
            funn.append(f"{aar}/{LAASFIL} er ikke lik den som ble tagget {tagg}.")

        # Overgangen: neste års inngående balanse skal være dette årets utgående.
        neste = rot / str(aar + 1) / "regnskap.md"
        if neste.exists():
            try:
                inn = inngaaende_balanse(neste)
            except Feil as e:
                funn.append(f"{aar + 1}/regnskap.md kan ikke leses: {e}")
                inn = None
            ut = data.get("utgaaende_balanse") or {}
            if inn is None:
                merknader.append(f"{aar + 1}/regnskap.md har ingen fjorårstall å sammenligne "
                                 f"med utgående balanse {aar}.")
            else:
                for post, belop in sorted(ut.items()):
                    if inn.get(post, 0) != belop:
                        funn.append(f"{aar + 1}: inngående «{BALANSELINJER[post]}» er "
                                    f"{kr(inn.get(post, 0))}, men {aar} ble låst med {kr(belop)}.")
    return funn, merknader


def er_laast(rot: Path, aar: int) -> bool:
    return (rot / str(aar) / LAASFIL).exists()


# --- Hovedflyt -----------------------------------------------------------------

def main() -> int:
    p = argparse.ArgumentParser(description="Lås et innsendt regnskapsår, eller kontroller "
                                            "at låste år er uendret.")
    p.add_argument("aar", type=int, nargs="?", help="Året som skal låses, f.eks. 2025")
    p.add_argument("--kontroller", action="store_true", help="Kontroller alle låste år")
    p.add_argument("--streng", action="store_true",
                   help="Med --kontroller: en fil som mangler er en feil, også når den ikke "
                        "ligger i git (bruk på maskinen som har alt regnskapsmaterialet)")
    p.add_argument("--rot", default=str(ROT), help=argparse.SUPPRESS)
    args = p.parse_args()
    rot = Path(args.rot).resolve()
    try:
        if args.kontroller or args.aar is None:
            funn, merknader = kontroller(rot, args.streng)
            aar = laaste_aar(rot)
            for m in merknader:
                print(f"Merk: {m}")
            if funn:
                print(f"\n{len(funn)} endring(er) i låste år:")
                for f in funn:
                    print(f"  - {f}")
                print("\nEt låst år skal ikke endres. Tilbakestill fila "
                      "(`git checkout innsendt/<år> -- <fil>`), og rett feilen med et bilag "
                      "i det åpne året.")
                return 1
            print(f"OK: {len(aar)} låst(e) år er uendret"
                  + (f" ({', '.join(map(str, aar))})." if aar else "."))
            return 0
        if not re.fullmatch(r"[12]\d{3}", str(args.aar)):
            raise Feil(f"{args.aar} er ikke et årstall.")
        sti, merknader = laas(rot, args.aar)
        for m in merknader:
            print(f"Merk: {m}")
        tagg = TAGG.format(aar=args.aar)
        print(f"Låst: {sti.relative_to(rot)}\n\nGjør låsen varig:\n"
              f"  git add {args.aar}/ && git commit -m \"Lås regnskapsåret {args.aar}\"\n"
              f"  git tag -a {tagg} -m \"Regnskapsåret {args.aar} er sendt inn\"\n"
              f"  git push origin HEAD {tagg}")
        return 0
    except Feil as e:
        print(f"Kunne ikke kjøre: {e}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
