#!/usr/bin/env python3
"""Bodil: hvor står du, og hva er neste steg?

    python3 scripts/bodil.py

Viser hvert regnskapsår i repoet med hva som er gjort, hva som er neste steg,
og de nærmeste fristene. Endrer ingenting. Kun stdlib.
"""

from __future__ import annotations

import datetime as dt
import sys
from pathlib import Path

ROT = Path(__file__).resolve().parent.parent
if str(ROT) not in sys.path:
    sys.path.insert(0, str(ROT))

from scripts import frister, laas, sikre  # noqa: E402

# (navn, fil som viser at steget er gjort, hva du gjør for å komme dit)
STEG = [
    ("Bankeksport", "bankeksport.csv",
     "Last ned årets transaksjoner fra banken til {aar}/bankeksport.csv (eller /folio-import)"),
    ("Ført", "regnskap.md", "Be Claude: «før regnskapet for {aar}» (/bokforing)"),
    ("Kontrollert", "spesifikasjoner.md", "python3 scripts/tla_sjekk.py {aar}"),
    ("Protokoll", "protokoll.md", "Be Claude: «lag protokoll for {aar}» (/protokoll)"),
    ("Klar for Wenche", "config.yaml",
     "Be Claude: «lag config for Wenche for {aar}» (/wenche-config), og send inn i Wenche"),
]


def status(rot: Path, aar: int) -> tuple[list[tuple[str, bool]], str | None]:
    mappe = rot / str(aar)
    laast = laas.er_laast(rot, aar)
    gjort = [(navn, (mappe / fil).exists() or (laast and fil == "bankeksport.csv"))
             for navn, fil, _ in STEG]
    gjort += [("Låst", laast), ("Sikret", sikre.er_sikret(rot, aar))]
    for (navn, ok), (_, _, hva) in zip(gjort, STEG):
        if not ok and not laast:
            return gjort, hva.format(aar=aar)
    if not laast:
        return gjort, (f"Når innsendingen er bekreftet: python3 scripts/laas.py {aar}")
    if not gjort[-1][1]:
        return gjort, f"python3 scripts/sikre.py {aar} --til <mappe for sikkerhetskopier>"
    return gjort, None


def oversikt(rot: Path, i_dag: dt.date) -> dict:
    """Alt statusvisningen trenger, som data (brukes av appen i app/)."""
    aar_mapper = sorted(int(m.name) for m in rot.glob("[12][0-9][0-9][0-9]") if m.is_dir())
    aar_liste = []
    for aar in aar_mapper:
        gjort, neste = status(rot, aar)
        aar_liste.append({"aar": aar, "steg": [{"navn": n, "ferdig": bool(ok)} for n, ok in gjort],
                          "neste": neste, "laast": laas.er_laast(rot, aar),
                          "sikret": sikre.er_sikret(rot, aar),
                          "ført": (rot / str(aar) / "regnskap.md").exists()})
    funn, merknader = laas.kontroller(rot)
    navn = None
    for linje in ((rot / "selskap.yaml").read_text(encoding="utf-8").splitlines()
                  if (rot / "selskap.yaml").exists() else []):
        if linje.strip().startswith("navn:") and navn is None:
            navn = linje.split(":", 1)[1].split("#")[0].strip().strip("\"'")
    return {
        "selskap": navn, "har_selskap": (rot / "selskap.yaml").exists(),
        "har_nokkel": sikre.nokkelsti().exists(), "i_dag": i_dag.isoformat(),
        "aar": aar_liste, "laas_funn": funn, "laas_merknader": merknader,
        "frister": [{"dato": d.isoformat(), "dager": (d - i_dag).days, "navn": n, "hva": hva,
                     "hjemmel": hj, "for_aar": a}
                    for d, a, n, hva, hj in frister.kommende(i_dag)],
    }


def main() -> int:
    rot = ROT
    i_dag = dt.date.today()
    if "--json" in sys.argv[1:]:
        import json
        print(json.dumps(oversikt(rot, i_dag), ensure_ascii=False))
        return 0
    aar_mapper = sorted(int(m.name) for m in rot.glob("[12][0-9][0-9][0-9]") if m.is_dir())
    if not (rot / "selskap.yaml").exists():
        print("Start her: kopier selskap.example.yaml til selskap.yaml og fyll inn selskapet.\n")
    if not aar_mapper:
        print(f"Ingen regnskapsår ennå. Lag mappa {i_dag.year - 1}/ og legg bankeksporten der.\n")
    for aar in aar_mapper:
        gjort, neste = status(rot, aar)
        linje = "  ".join(f"{'✓' if ok else '·'} {navn}" for navn, ok in gjort)
        print(f"{aar}  {linje}")
        print(f"      {'Neste: ' + neste if neste else 'Ferdig.'}\n")
    funn, _ = laas.kontroller(rot)
    if funn:
        print("ADVARSEL: et låst år er endret. Kjør python3 scripts/laas.py --kontroller\n")
    print("Frister:")
    for dato, aar, navn, _hva, _hjemmel in frister.kommende(i_dag)[:3]:
        print(f"  {dato.strftime('%d.%m.%Y')}  om {(dato - i_dag).days:>3} dager  "
              f"{navn} (for {aar})")
    return 1 if funn else 0


if __name__ == "__main__":
    sys.exit(main())
