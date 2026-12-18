#!/usr/bin/env python3
"""Sikre et låst regnskapsår: én kryptert fil, lagret der du vil.

    python3 scripts/sikre.py --ny-nokkel             # én gang
    python3 scripts/sikre.py 2025 --til ~/Dropbox/regnskap
    python3 scripts/sikre.py --kontroller ~/Dropbox/regnskap/2025.tar.gz.age
    python3 scripts/sikre.py --gjenopprett <fil> --til <mappe>

Bankeksport, bilag og SAF-T-fila ligger ikke i git, men skal oppbevares i fem
år (bokføringsloven § 13). Dette pakker hele årets mappe, krypterer den med
`age`, og legger fila i en mappe du velger: en skymappe, en ekstern disk eller
en bøtte montert som mappe. Den som har fila, men ikke nøkkelen, kan ikke lese
noe. Kvitteringen i `sikring/<år>.json` committes.

Krever `age` (https://age-encryption.org): `brew install age`,
`apt install age` eller `winget install FiloSottile.age`.

Exit 0 = i orden. Exit 1 = kopien stemmer ikke med låsen. Exit 2 = kunne ikke kjøre.
"""

from __future__ import annotations

import argparse
import datetime as dt
import io
import json
import os
import shutil
import subprocess
import sys
import tarfile
import tempfile
from pathlib import Path

ROT = Path(__file__).resolve().parent.parent
if str(ROT) not in sys.path:
    sys.path.insert(0, str(ROT))

from scripts.laas import LAASFIL, er_laast, filer_i_aar, sha256  # noqa: E402
from scripts.tla_sjekk import Feil  # noqa: E402

MOTTAKERE = "mottakere.txt"
KVITTERINGER = "sikring"


def nokkelsti() -> Path:
    return Path(os.environ.get("BODIL_NOKKEL") or Path.home() / ".config" / "bodil" / "nokkel.txt")


def trenger_age() -> None:
    if not shutil.which("age") or not shutil.which("age-keygen"):
        raise Feil("Fant ikke `age`. Installer det først: `brew install age`, "
                   "`apt install age` eller `winget install FiloSottile.age`.")


def kjor(kommando: list[str], inn: bytes | None = None) -> bytes:
    p = subprocess.run(kommando, input=inn, capture_output=True)
    if p.returncode != 0:
        raise Feil(f"{kommando[0]} feilet: {p.stderr.decode(errors='replace').strip()}")
    return p.stdout


def les_mottakere(rot: Path) -> list[str]:
    f = rot / MOTTAKERE
    if not f.exists():
        return []
    return [l.split("#")[0].strip() for l in f.read_text(encoding="utf-8").splitlines()
            if l.split("#")[0].strip()]


# --- Nøkkel --------------------------------------------------------------------

def ny_nokkel(rot: Path, navn: str = "eier") -> tuple[Path, str]:
    trenger_age()
    sti = nokkelsti()
    if sti.exists():
        raise Feil(f"{sti} finnes allerede. En nøkkel overskrives aldri: mister du den "
                   "gamle, kan ingen tidligere kopier leses.")
    sti.parent.mkdir(parents=True, exist_ok=True)
    kjor(["age-keygen", "-o", str(sti)])
    sti.chmod(0o600)
    offentlig = kjor(["age-keygen", "-y", str(sti)]).decode().strip()
    with (rot / MOTTAKERE).open("a", encoding="utf-8") as f:
        f.write(f"{offentlig}  # {navn}, {dt.date.today().isoformat()}\n")
    return sti, offentlig


# --- Sikring -------------------------------------------------------------------

def pakk(mappe: Path) -> bytes:
    """Årets mappe som tar.gz, i fast rekkefølge."""
    buf = io.BytesIO()
    with tarfile.open(fileobj=buf, mode="w:gz") as tar:
        for f in [mappe / LAASFIL] + filer_i_aar(mappe):
            tar.add(f, arcname=f"{mappe.name}/{f.relative_to(mappe).as_posix()}")
    return buf.getvalue()


def sikre(rot: Path, aar: int, maal: Path) -> dict:
    trenger_age()
    if not er_laast(rot, aar):
        raise Feil(f"{aar} er ikke låst. Lås året først: `python3 scripts/laas.py {aar}`.")
    mottakere = les_mottakere(rot)
    if not mottakere:
        raise Feil(f"Ingen mottakere i {MOTTAKERE}. Lag en nøkkel først: "
                   "`python3 scripts/sikre.py --ny-nokkel`.")
    mappe = rot / str(aar)
    laas = json.loads((mappe / LAASFIL).read_text(encoding="utf-8"))
    mangler = [n for n in laas["filer"] if not (mappe / n).exists()]
    if mangler:
        raise Feil(f"Disse filene står i låsen, men finnes ikke her: {', '.join(mangler)}. "
                   "Sikre året fra maskinen som har alt.")
    kommando = ["age", "--encrypt"]
    for m in mottakere:
        kommando += ["-r", m]
    kryptert = kjor(kommando, pakk(mappe))
    maal.mkdir(parents=True, exist_ok=True)
    ut = maal / f"{aar}.tar.gz.age"
    if ut.exists():
        raise Feil(f"{ut} finnes allerede. En sikret kopi overskrives ikke.")
    ut.write_bytes(kryptert)
    kvittering = {
        "aar": aar,
        "sikret": dt.date.today().isoformat(),
        "fil": ut.name,
        "sha256": sha256(ut),
        "laas_sha256": sha256(mappe / LAASFIL),
        "antall_filer": len(laas["filer"]),
        "mottakere": mottakere,
    }
    (rot / KVITTERINGER).mkdir(exist_ok=True)
    (rot / KVITTERINGER / f"{aar}.json").write_text(
        json.dumps(kvittering, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    # Les kopien tilbake med en gang: en sikkerhetskopi som ikke er prøvd, er ikke en kopi.
    if nokkelsti().exists():
        funn = kontroller(rot, ut)
        if funn:
            raise Feil("Kopien ble skrevet, men kan ikke leses tilbake riktig:\n  - "
                       + "\n  - ".join(funn))
        kvittering["lest_tilbake"] = True
    return kvittering | {"sti": str(ut)}


def pakk_ut(fil: Path, til: Path) -> Path:
    trenger_age()
    if not nokkelsti().exists():
        raise Feil(f"Fant ikke nøkkelen {nokkelsti()}. Uten den kan kopien ikke leses.")
    data = kjor(["age", "--decrypt", "-i", str(nokkelsti()), str(fil)])
    with tarfile.open(fileobj=io.BytesIO(data), mode="r:gz") as tar:
        tar.extractall(til, filter="data")
    mapper = [m for m in til.iterdir() if m.is_dir()]
    if len(mapper) != 1 or not (mapper[0] / LAASFIL).exists():
        raise Feil(f"{fil} ser ikke ut som et sikret regnskapsår.")
    return mapper[0]


def kontroller(rot: Path, fil: Path) -> list[str]:
    """Dekrypterer kopien og sjekker hver fil mot låsen den selv inneholder, og mot
    låsen og kvitteringen i repoet."""
    funn: list[str] = []
    with tempfile.TemporaryDirectory(prefix="bodil-sikre-") as tmp:
        mappe = pakk_ut(fil, Path(tmp))
        laas = json.loads((mappe / LAASFIL).read_text(encoding="utf-8"))
        aar = laas["aar"]
        for navn, d in sorted(laas["filer"].items()):
            f = mappe / navn
            if not f.exists():
                funn.append(f"{navn} mangler i kopien.")
            elif sha256(f) != d["sha256"]:
                funn.append(f"{navn} i kopien stemmer ikke med låsen.")
        lokal = rot / str(aar) / LAASFIL
        if lokal.exists() and sha256(lokal) != sha256(mappe / LAASFIL):
            funn.append(f"Låsen i kopien er ikke den samme som {aar}/{LAASFIL}.")
        kvittering = rot / KVITTERINGER / f"{aar}.json"
        if kvittering.exists():
            k = json.loads(kvittering.read_text(encoding="utf-8"))
            if k.get("fil") == fil.name and k.get("sha256") != sha256(fil):
                funn.append("Fila er ikke den som ble kvittert da året ble sikret.")
    return funn


def gjenopprett(fil: Path, til: Path) -> Path:
    til.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="bodil-sikre-") as tmp:
        mappe = pakk_ut(fil, Path(tmp))
        maal = til / mappe.name
        if maal.exists():
            raise Feil(f"{maal} finnes allerede. Gjenoppretter ikke oppå en eksisterende mappe.")
        shutil.copytree(mappe, maal)
    return maal


def er_sikret(rot: Path, aar: int) -> bool:
    return (rot / KVITTERINGER / f"{aar}.json").exists()


# --- Hovedflyt -----------------------------------------------------------------

def main() -> int:
    p = argparse.ArgumentParser(description="Krypter et låst regnskapsår til én fil og "
                                            "legg den der du vil oppbevare den.")
    p.add_argument("aar", type=int, nargs="?", help="Året som skal sikres")
    p.add_argument("--til", help="Mappa kopien skal ligge i (eller gjenopprettes til)")
    p.add_argument("--ny-nokkel", action="store_true", help="Lag nøkkelen (én gang)")
    p.add_argument("--kontroller", metavar="FIL", help="Les en sikret kopi og sjekk den mot låsen")
    p.add_argument("--gjenopprett", metavar="FIL", help="Pakk ut en sikret kopi til --til")
    p.add_argument("--rot", default=str(ROT), help=argparse.SUPPRESS)
    args = p.parse_args()
    rot = Path(args.rot).resolve()
    try:
        if args.ny_nokkel:
            sti, offentlig = ny_nokkel(rot)
            print(f"Nøkkel laget: {sti}\nOffentlig del lagt i {MOTTAKERE}: {offentlig}\n\n"
                  "VIKTIG: Mister du nøkkelfila, kan ingen sikrede år leses igjen.\n"
                  f"  1. Skriv ut {sti} og legg arket et trygt sted.\n"
                  "  2. Lagre innholdet i en passordbehandler.\n"
                  "  3. Legg den ALDRI i git eller i samme mappe som kopiene.\n"
                  f"Commit {MOTTAKERE} (den offentlige delen er ikke hemmelig).")
            return 0
        if args.kontroller:
            funn = kontroller(rot, Path(args.kontroller).expanduser())
            if funn:
                print(f"{len(funn)} avvik i kopien:")
                for f in funn:
                    print(f"  - {f}")
                return 1
            print("OK: kopien kan leses, og hver fil stemmer med låsen.")
            return 0
        if args.gjenopprett:
            if not args.til:
                raise Feil("Oppgi --til <mappe>.")
            maal = gjenopprett(Path(args.gjenopprett).expanduser(), Path(args.til).expanduser())
            print(f"Gjenopprettet til {maal}.")
            return 0
        if args.aar is None or not args.til:
            p.print_help()
            return 2
        k = sikre(rot, args.aar, Path(args.til).expanduser())
        print(f"Sikret: {k['sti']} ({k['antall_filer']} filer, kryptert til "
              f"{len(k['mottakere'])} mottaker(e))."
              + (" Lest tilbake og kontrollert mot låsen." if k.get("lest_tilbake") else
                 " Ikke lest tilbake: nøkkelen finnes ikke på denne maskinen."))
        print(f"Kvittering: {KVITTERINGER}/{args.aar}.json. Commit den.")
        return 0
    except Feil as e:
        print(f"Kunne ikke kjøre: {e}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
