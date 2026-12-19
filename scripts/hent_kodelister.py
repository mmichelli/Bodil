#!/usr/bin/env python3
"""Trekker ut kodene Ekorn trenger fra Skatteetatens kodelister.

Kilden er github.com/Skatteetaten/skattemeldingen (Apache 2.0), mappa
src/resources/kodeliste/<år>/. Hver liste blir til en tekstfil i
skjema/skattemelding/kodelister/ med én kode per linje: kode, tabulator, norsk tekst.
Bare for utvikling: appen leser tekstfilene, ikke XML-en.

    python3 scripts/hent_kodelister.py <sti til skattemeldingen-repoet> 2025 2026
"""
import re
import sys
from pathlib import Path

LISTER = ["resultatregnskapOgBalanse", "permanentForskjellstype", "egenkapitalendringstype"]
UT = Path(__file__).resolve().parent.parent / "skjema" / "skattemelding" / "kodelister"


def koder(xml: str) -> list[tuple[str, str]]:
    ut = []
    for blokk in re.findall(r"<kode>(.*?)</kode>", xml, re.S):
        navn = re.search(r"<tekniskNavn>([^<]*)</tekniskNavn>", blokk).group(1).strip()
        tekst = re.search(r"<tekst>([^<]*)</tekst>", blokk)
        ut.append((navn, " ".join(tekst.group(1).split()) if tekst else ""))
    return ut


def main() -> None:
    kilde, aar = Path(sys.argv[1]), sys.argv[2:]
    for a in aar:
        for liste in LISTER:
            xml = (kilde / "src/resources/kodeliste" / a / f"{a}_{liste}.xml").read_text(encoding="utf-8")
            linjer = [f"{k}\t{t}" for k, t in koder(xml)]
            (UT / f"{a}_{liste}.txt").write_text("\n".join(linjer) + "\n", encoding="utf-8")
            print(f"{a}_{liste}: {len(linjer)} koder")


if __name__ == "__main__":
    main()
