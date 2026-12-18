#!/usr/bin/env python3
"""Frister: viser hva som skal gjøres når, og lager en kalenderfil med varsler.

    python3 scripts/frister.py              # hva som står for tur nå
    python3 scripts/frister.py --ics        # skriv frister.ics til kalenderen din

Årshjulet for et passivt holdingselskap med kalenderår som regnskapsår. Hver
frist gjelder regnskapsåret før. Fristene er de samme hvert år, så kalenderfila
bruker årlig gjentakelse og trenger bare importeres én gang.

Fristene som står her er de lovbestemte hovedfristene. Faller en frist på en
lørdag, søndag eller helligdag, og ved utsettelse, gjelder myndighetenes egne
regler: sjekk Altinn. Kun stdlib.
"""

from __future__ import annotations

import argparse
import datetime as dt
import sys
from pathlib import Path

# (måned, dag, kort navn, hva du gjør, hjemmel/mottaker)
AARSHJUL = [
    (1, 2, "Start årsoppgjøret",
     "Last ned fjorårets bankeksport til <år>/bankeksport.csv (eller /folio-import) og kjør "
     "/bokforing. Kjør deretter python3 scripts/tla_sjekk.py <år>.",
     "Anbefalt start, ingen lovfrist"),
    (1, 31, "Aksjonærregisteroppgaven (RF-1086)",
     "Kjør /wenche-config og send aksjonærregisteroppgaven i Wenche.",
     "Skatteetaten"),
    (5, 31, "Skattemeldingen for AS",
     "Send skattemelding med næringsspesifikasjon i Wenche. Regnskapet må være ført og "
     "kontrollert først.",
     "Skatteetaten"),
    (6, 30, "Ordinær generalforsamling",
     "Hold generalforsamling, godkjenn årsregnskapet og vedta eventuelt utbytte. "
     "Kjør /protokoll med den faktiske møtedatoen.",
     "Aksjeloven § 5-5: innen seks måneder etter regnskapsårets slutt"),
    (7, 31, "Årsregnskapet til Regnskapsregisteret",
     "Send årsregnskapet i Wenche. Forsinkelsesgebyr løper etter fristen.",
     "Brønnøysundregistrene, regnskapsloven § 8-2"),
]

VARSLER_DAGER = (21, 7, 1)


def kommende(i_dag: dt.date) -> list[tuple[dt.date, int, str, str, str]]:
    """De neste forekomstene av hver frist, sortert, med regnskapsåret de gjelder."""
    ut = []
    for mnd, dag, navn, hva, hvem in AARSHJUL:
        frist = dt.date(i_dag.year, mnd, dag)
        if frist < i_dag:
            frist = dt.date(i_dag.year + 1, mnd, dag)
        ut.append((frist, frist.year - 1, navn, hva, hvem))
    return sorted(ut)


def ics_tekst(s: str) -> str:
    return s.replace("\\", "\\\\").replace(";", "\\;").replace(",", "\\,").replace("\n", "\\n")


def brett(linje: str) -> str:
    """RFC 5545: linjer over 75 oktetter brettes med CRLF + mellomrom."""
    data = linje.encode("utf-8")
    deler = []
    while len(data) > 75:
        kutt = 75
        while (data[kutt] & 0xC0) == 0x80:  # ikke del midt i et UTF-8-tegn
            kutt -= 1
        deler.append(data[:kutt].decode("utf-8"))
        data = b" " + data[kutt:]
    deler.append(data.decode("utf-8"))
    return "\r\n".join(deler)


def lag_ics(start_aar: int, selskap: str) -> str:
    stempel = dt.datetime.now(dt.timezone.utc).strftime("%Y%m%dT%H%M%SZ")
    linjer = ["BEGIN:VCALENDAR", "VERSION:2.0", "PRODID:-//Bodil//Frister//NO",
              "CALSCALE:GREGORIAN", f"X-WR-CALNAME:{ics_tekst('Bodil: frister ' + selskap)}"]
    for mnd, dag, navn, hva, hvem in AARSHJUL:
        start = dt.date(start_aar, mnd, dag)
        slutt = start + dt.timedelta(days=1)
        linjer += [
            "BEGIN:VEVENT",
            f"UID:bodil-frist-{mnd:02d}{dag:02d}@bodil",
            f"DTSTAMP:{stempel}",
            f"DTSTART;VALUE=DATE:{start:%Y%m%d}",
            f"DTEND;VALUE=DATE:{slutt:%Y%m%d}",
            "RRULE:FREQ=YEARLY",
            f"SUMMARY:{ics_tekst(f'{selskap}: {navn}' if selskap else navn)}",
            f"DESCRIPTION:{ics_tekst(f'{hva} Gjelder regnskapsåret før. ({hvem})')}",
            "TRANSP:TRANSPARENT",
        ]
        for dager in VARSLER_DAGER:
            linjer += ["BEGIN:VALARM", "ACTION:DISPLAY",
                       f"DESCRIPTION:{ics_tekst(navn)}",
                       f"TRIGGER:-P{dager}D", "END:VALARM"]
        linjer.append("END:VEVENT")
    linjer.append("END:VCALENDAR")
    return "\r\n".join(brett(l) for l in linjer) + "\r\n"


def main() -> int:
    p = argparse.ArgumentParser(description="Vis årshjulet og lag kalenderfil med varsler.")
    p.add_argument("--ics", nargs="?", const="frister.ics", metavar="FIL",
                   help="Skriv en kalenderfil (standard: frister.ics)")
    p.add_argument("--selskap", default="", help="Selskapsnavn i kalenderoppføringene")
    p.add_argument("--dato", help="Regn fra denne datoen (ÅÅÅÅ-MM-DD) i stedet for i dag")
    args = p.parse_args()

    i_dag = dt.date.fromisoformat(args.dato) if args.dato else dt.date.today()
    print(f"Frister fra {i_dag:%d.%m.%Y}:\n")
    for n, (frist, aar, navn, hva, hvem) in enumerate(kommende(i_dag)):
        dager = (frist - i_dag).days
        naar = "i dag" if dager == 0 else f"om {dager} dager"
        merke = "  <- neste" if n == 0 else ""
        print(f"  {frist:%d.%m.%Y}  {navn} for {aar} ({naar}){merke}")
        print(f"              {hva.replace('<år>', str(aar))}")
        print(f"              {hvem}\n")

    if args.ics:
        Path(args.ics).write_text(lag_ics(i_dag.year, args.selskap), encoding="utf-8",
                                  newline="")
        print(f"Skrev {args.ics}. Importer den i kalenderen din én gang: hver frist gjentas "
              f"årlig, med varsel {', '.join(str(d) for d in VARSLER_DAGER)} dager før.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
