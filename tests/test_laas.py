#!/usr/bin/env python3
"""Tester for låsing av regnskapsår (scripts/laas.py).

Bygger et lite repo i en midlertidig mappe, låser et år, og sjekker at hver måte
å endre et låst år på blir oppdaget.

Exit 0 = alle tester passerer. Exit 1 = minst én feilet.
"""

from __future__ import annotations

import datetime as dt
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROT))

import scripts.laas as l  # noqa: E402
from scripts.tla_sjekk import Feil  # noqa: E402

FIXTURE = ROT / "tests" / "fixtures" / "regnskap" / "regnskap.2025.md"


def _git(rot: Path, *arg: str) -> None:
    subprocess.run(["git", "-C", str(rot), "-c", "user.name=Test", "-c",
                    "user.email=test@example.invalid", "-c", "commit.gpgsign=false",
                    "-c", "tag.gpgsign=false", *arg], check=True, capture_output=True)


def _repo(tmp: str) -> Path:
    rot = Path(tmp)
    (rot / "2025" / "bilag").mkdir(parents=True)
    shutil.copy(FIXTURE, rot / "2025" / "regnskap.md")
    (rot / "2025" / "protokoll.md").write_text("# Protokoll 2025\n", encoding="utf-8")
    (rot / "2025" / "bankeksport.csv").write_text("dato,beskrivelse,belop\n", encoding="utf-8")
    (rot / "2025" / "bilag" / "faktura.pdf").write_bytes(b"%PDF-1.4 test")
    (rot / ".gitignore").write_text("*/bankeksport.csv\n*/bilag/*\n", encoding="utf-8")
    _git(rot, "init", "-q")
    _git(rot, "add", "-A")
    _git(rot, "commit", "-qm", "år 2025")
    return rot


def _laas_og_tagg(rot: Path, aar: int = 2025) -> None:
    l.laas(rot, aar, dt.date(2026, 6, 30))
    _git(rot, "add", "-A")
    _git(rot, "commit", "-qm", f"Lås {aar}")
    _git(rot, "tag", "-a", f"innsendt/{aar}", "-m", "sendt inn")


def test_laast_aar_er_uendret() -> None:
    with tempfile.TemporaryDirectory() as tmp:
        rot = _repo(tmp)
        _laas_og_tagg(rot)
        data = l.les_laas(rot, 2025)
        assert data["filer"]["regnskap.md"]["i_git"] is True
        assert data["filer"]["bankeksport.csv"]["i_git"] is False
        assert "bilag/faktura.pdf" in data["filer"]
        assert data["utgaaende_balanse"]["bankinnskudd"] == 6741300
        assert l.kontroller(rot) == ([], [])


def test_endringer_oppdages() -> None:
    with tempfile.TemporaryDirectory() as tmp:
        rot = _repo(tmp)
        _laas_og_tagg(rot)
        regnskap = rot / "2025" / "regnskap.md"
        original = regnskap.read_text(encoding="utf-8")
        regnskap.write_text(original.replace("67 413", "67 414"), encoding="utf-8")
        assert any("regnskap.md er endret" in f for f in l.kontroller(rot)[0])
        regnskap.write_text(original, encoding="utf-8")

        (rot / "2025" / "bilag" / "faktura.pdf").write_bytes(b"%PDF-1.4 byttet")
        assert any("faktura.pdf er endret" in f for f in l.kontroller(rot)[0])
        (rot / "2025" / "bilag" / "faktura.pdf").write_bytes(b"%PDF-1.4 test")

        (rot / "2025" / "ekstra.md").write_text("ny", encoding="utf-8")
        assert any("lagt til etter låsing" in f for f in l.kontroller(rot)[0])
        (rot / "2025" / "ekstra.md").unlink()

        (rot / "2025" / "protokoll.md").unlink()
        assert any("protokoll.md er slettet" in f for f in l.kontroller(rot)[0])
        (rot / "2025" / "protokoll.md").write_text("# Protokoll 2025\n", encoding="utf-8")
        assert l.kontroller(rot)[0] == []


def test_fil_utenfor_git_som_mangler() -> None:
    """Bankeksporten ligger ikke i git. I CI finnes den ikke: det er en merknad,
    ikke en feil, med mindre kontrollen kjøres strengt."""
    with tempfile.TemporaryDirectory() as tmp:
        rot = _repo(tmp)
        _laas_og_tagg(rot)
        (rot / "2025" / "bankeksport.csv").unlink()
        funn, merknader = l.kontroller(rot)
        assert funn == [] and any("bankeksport.csv" in m for m in merknader)
        assert any("bankeksport.csv er slettet" in f for f in l.kontroller(rot, streng=True)[0])


def test_laasen_selv_kan_ikke_byttes() -> None:
    """Endrer noen både fila og hashen i låsen, avslører taggen det."""
    with tempfile.TemporaryDirectory() as tmp:
        rot = _repo(tmp)
        _laas_og_tagg(rot)
        regnskap = rot / "2025" / "regnskap.md"
        regnskap.write_text(regnskap.read_text(encoding="utf-8").replace("67 413", "67 414"),
                            encoding="utf-8")
        (rot / "2025" / l.LAASFIL).unlink()
        l.laas(rot, 2025, dt.date(2026, 6, 30))
        funn, _ = l.kontroller(rot)
        assert any("ikke lik den som ble tagget" in f for f in funn), funn


def test_uten_tagg_er_laasen_bare_lokal() -> None:
    with tempfile.TemporaryDirectory() as tmp:
        rot = _repo(tmp)
        l.laas(rot, 2025, dt.date(2026, 6, 30))
        funn, merknader = l.kontroller(rot)
        assert funn == [] and any("taggen innsendt/2025 finnes ikke" in m for m in merknader)


def test_laaser_ikke_to_ganger_og_i_rekkefolge() -> None:
    with tempfile.TemporaryDirectory() as tmp:
        rot = _repo(tmp)
        (rot / "2026").mkdir()
        tekst = FIXTURE.read_text(encoding="utf-8").replace("2025", "2026")
        (rot / "2026" / "regnskap.md").write_text(tekst, encoding="utf-8")
        for aar, ventet in ((2026, "2025 er ikke låst"), ):
            try:
                l.laas(rot, aar)
                raise AssertionError("skulle ha nektet")
            except Feil as e:
                assert ventet in str(e), e
        _laas_og_tagg(rot)
        try:
            l.laas(rot, 2025)
            raise AssertionError("skulle ha nektet")
        except Feil as e:
            assert "allerede låst" in str(e), e


def test_inngaaende_balanse_maa_folge_laast_aar() -> None:
    """2026 må åpne med det 2025 ble låst med."""
    with tempfile.TemporaryDirectory() as tmp:
        rot = _repo(tmp)
        _laas_og_tagg(rot)
        (rot / "2026").mkdir()
        # Fixturet har 2025 i kolonne 1 og 2024 i kolonne 2. Brukt som «2026» er
        # fjorårskolonnen 2024-tallene, som ikke er det 2025 ble låst med.
        (rot / "2026" / "regnskap.md").write_text(FIXTURE.read_text(encoding="utf-8"),
                                                  encoding="utf-8")
        funn, _ = l.kontroller(rot)
        assert any(f.startswith("2026: inngående") and "Bankinnskudd".lower() in f.lower()
                   for f in funn), funn


def test_kjeden_mellom_aar() -> None:
    with tempfile.TemporaryDirectory() as tmp:
        rot = _repo(tmp)
        _laas_og_tagg(rot)
        (rot / "2026").mkdir()
        (rot / "2026" / "regnskap.md").write_text(FIXTURE.read_text(encoding="utf-8"),
                                                  encoding="utf-8")
        # Lås 2026 direkte (uten overgangskontrollen, som har egen test).
        data = l.les_laas(rot, 2025)
        assert data["forrige"] is None
        import json
        laas26 = {"aar": 2026, "laast": "2027-06-30",
                  "forrige": {"aar": 2025, "sha256": l.sha256(rot / "2025" / l.LAASFIL)},
                  "utgaaende_balanse": {}, "filer": {
                      "regnskap.md": {"sha256": l.sha256(rot / "2026" / "regnskap.md"),
                                      "i_git": False}}}
        (rot / "2026" / l.LAASFIL).write_text(json.dumps(laas26), encoding="utf-8")
        assert not any("er endret etter at 2026 ble låst" in f for f in l.kontroller(rot)[0])
        with (rot / "2025" / l.LAASFIL).open("a", encoding="utf-8") as f:
            f.write(" ")
        assert any("2025/laast.json er endret etter at 2026 ble låst" in f
                   for f in l.kontroller(rot)[0])


def test_sikre_og_gjenopprett() -> None:
    import os
    import scripts.sikre as s
    if not shutil.which("age"):
        print("    (hoppet over: age er ikke installert)")
        return
    with tempfile.TemporaryDirectory() as tmp, tempfile.TemporaryDirectory() as ute:
        rot = _repo(tmp)
        os.environ["BODIL_NOKKEL"] = str(Path(ute) / "nokkel.txt")
        try:
            try:
                s.sikre(rot, 2025, Path(ute) / "kopi")
                raise AssertionError("skulle ha nektet et ulåst år")
            except Feil as e:
                assert "ikke låst" in str(e)
            _laas_og_tagg(rot)
            _, offentlig = s.ny_nokkel(rot)
            assert offentlig.startswith("age1") and s.les_mottakere(rot) == [offentlig]
            k = s.sikre(rot, 2025, Path(ute) / "kopi")
            fil = Path(k["sti"])
            assert k["lest_tilbake"] and s.er_sikret(rot, 2025)
            # Kopien er kryptert: ingenting fra regnskapet står i klartekst.
            assert b"Bankinnskudd" not in fil.read_bytes() and b"%PDF" not in fil.read_bytes()
            assert s.kontroller(rot, fil) == []
            # Gjenoppretting gir alle filene, også de som ikke lå i git.
            maal = s.gjenopprett(fil, Path(ute) / "tilbake")
            assert (maal / "bilag" / "faktura.pdf").read_bytes() == b"%PDF-1.4 test"
            assert (maal / "bankeksport.csv").exists() and (maal / l.LAASFIL).exists()
            # En kopi som er rørt, kan ikke leses.
            data = bytearray(fil.read_bytes())
            data[-10] ^= 1
            fil.write_bytes(bytes(data))
            try:
                s.kontroller(rot, fil)
                raise AssertionError("skulle ha feilet")
            except Feil as e:
                assert "age feilet" in str(e)
            # Uten nøkkelen kan ingen lese den.
            Path(os.environ["BODIL_NOKKEL"]).unlink()
            try:
                s.gjenopprett(fil, Path(ute) / "tilbake2")
                raise AssertionError("skulle ha feilet")
            except Feil as e:
                assert "nøkkelen" in str(e)
        finally:
            os.environ.pop("BODIL_NOKKEL", None)


def main() -> int:
    tester = [v for k, v in sorted(globals().items()) if k.startswith("test_")]
    feil = 0
    for test in tester:
        try:
            test()
            print(f"  ok    {test.__name__}")
        except Exception as e:  # noqa: BLE001
            feil += 1
            print(f"  FEIL  {test.__name__}: {e!r}")
    print(f"\n{len(tester) - feil}/{len(tester)} tester passerte.")
    return 1 if feil else 0


if __name__ == "__main__":
    sys.exit(main())
