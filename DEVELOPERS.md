# For utviklere

Denne fila er for den som vil endre koden eller nettstedet. Skal du bare føre regnskapet ditt, les [README.md](README.md).

Reglene under er de samme som i [CLAUDE.md](CLAUDE.md), som er driftsreglene for en AI-assistent i repoet. Står det noe annet der, gjelder CLAUDE.md.

## Slik er repoet lagt opp

| Sti | Hva |
|---|---|
| `crates/core` | Alt appen kan: bokføringsmodellen (`modell.rs`), veiviseren, regnskapet, bilag, protokoll, gjennomgang, SAF-T, filene til myndighetene (`innsending/`), sending (`sending/`), lås, kryptert kopi, logg og lovoppslag. Ingen brukerflate |
| `crates/cli` | Terminalprogrammet `ekorn`. Et tynt lag over `core` |
| `crates/gtk` | Vinduet `ekorn-app` (GTK 4 / libadwaita). Et tynt lag over `core` |
| `tla/` | Bokføringsmodellen som formell spesifikasjon (TLA+) |
| `scripts/`, `tests/` | Eldre Python-verktøy og testene deres, og `scripts/rust_mot_tla.sh` |
| `.claude/skills/` | Skillene en AI-assistent bruker: `veiviser`, `gjennomgang`, `bokforing`, `protokoll`, `wenche-config`, `release` |
| `docs/` | Dokumentasjon i markdown. `docs/research/` er grunnlaget for nettstedet: konkurrenter, jobbene folk kommer med, og inngangene |
| `web/`, `design/`, `site/` | Nettstedet: generator, tegninger og det ferdige resultatet |

Regelen for lagene: det som kan testes uten et vindu, ligger i `core`. Terminalen og vinduet skal vise det samme, fordi de spør den samme koden.

## Bygge og teste

```bash
sudo apt install libgtk-4-dev libadwaita-1-dev    # bare for crates/gtk
cargo build --release
EKORN_XSD=1 cargo test --workspace --release
```

`EKORN_XSD=1` slår på valideringen av filene til myndighetene mot skjemaene (XSD). Uten den hoppes de testene over. `cargo test` og appen skal aldri trenge Java, TLA+ eller Python.

## Testen først

Skriv testen før koden, se den feile, og få den så til å gå. Det gjelder også feilrettinger: en feil er først rettet når det finnes en test som ville fanget den.

## Bokføringsmodellen finnes tre steder

1. **Forklaringen:** tabellen i [CLAUDE.md](CLAUDE.md) og `bokforing`-skillen.
2. **Den formelle utgaven:** `tla/Ekorn.tla`.
3. **Utgaven appen kjører:** `crates/core/src/modell.rs`.

Endrer du en regel, endrer du alle tre i samme pull request: testen først, så modellsjekken og `scripts/rust_mot_tla.sh`, som kontrollerer Rust-koden mot spesifikasjonen. Framgangsmåten står i [docs/tla.md](docs/tla.md). TLA+ og Java er bare for utvikling.

Nettstedets guide forklarer den samme modellen (`web/guide.py`, kapittelet «Hva som føres, linje for linje»). Endres en regel, må den teksten også leses over.

## Lov slås opp, ikke huskes

Når en tekst viser til en paragraf, i appen, i dokumentasjonen eller på nettstedet, hentes gjeldende tekst først med `ekorn lov <lov> <paragraf>` (for eksempel `ekorn lov asl 8-1`). Det som ikke er lest, påstås ikke: da står det «avklar med regnskapsfører». Nettstedet oppgir datoen paragrafene ble lest (`LOOKED_UP` i `web/build.py`).

## Brukertester

Appen prøves i runder med ulike typer brukere, som bare får det en ekte bruker ville hatt: en mappe, en bankfil og appen. Det de setter seg fast på, misforstår eller får til å gå galt, skrives ned som funn.

Hvert funn blir en test før det rettes (`crates/core/tests/brukertest2.rs`, `brukertest3.rs`), og runden står i [CHANGELOG.md](CHANGELOG.md). Et funn som ikke rettes, skal stå som en kjent begrensning der brukeren ser det.

## Versjoner og endringslogg

- Hver pull request som endrer oppførsel, navngir versjonen den utgir: oppføringen skrives under en `## [X.Y.Z]`-overskrift i `CHANGELOG.md`, etter SemVer-reglene øverst i den fila. Ren dokumentasjon trenger ingen oppføring.
- Er du først ute for versjonen, oppretter du overskriften, «Testet mot Wenche ≥ …»-linja og sammenligningslenka nederst, og oppdaterer release-merket i README.
- Wenche-versjonen står ett sted: `WENCHE_PINNET` i `.github/workflows/wenche-kompatibilitet.yml` og «Testet mot»-linja endres i samme pull request. CI feiler hvis de ikke stemmer overens.
- En utgivelse er derfor bare en tagg (`release`-skillen): den kontrollerer at `main` er ren og grønn, og lager taggen og utgivelsen fra den navngitte seksjonen.

## Det som aldri skal i git

Fødselsnummer, nøkler, bankeksport og bilag. `.gitignore` holder dem ute. Testene bruker `selskap.example.yaml` og `bankeksport.example.csv`, som har et syntetisk fødselsnummer.

## Nettstedet

`site/` er det ferdige nettstedet og ligger i git. GitHub Pages publiserer mappa som den er (`.github/workflows/site.yml`): ingenting bygges der. Du bygger på din egen maskin og sjekker inn resultatet.

```bash
python3 design/draw.py        # merket, bakgrunnene og flaggene -> site/img/*.svg
python3 design/generate.py    # scenene og utklippene: bildegenerator, så sporet til .svg (trenger GEMINI_API_KEY)
python3 web/build.py          # sidene -> site/
node design/render.js         # ikoner og delebilder (trenger Playwright med Chromium)
python3 web/check_links.py    # hver intern lenke og fil. Skal gi 0 brutte
python3 -m http.server -d site 8000
```

| Fil | Hva |
|---|---|
| `web/build.py` | Skallet, delene sidene er satt sammen av, adressene (`SLUG`) og menyen |
| `web/pages.py` | De norske sidene og inngangssidene |
| `web/guide.py` | Regnskapsguiden, kapittel for kapittel |
| `web/en.py` | De engelske sidene |
| `design/draw.py`, `design/generate.py`, `design/render.js` | Tegningene. Se [design/README.md](design/README.md) |
| `site/style.css`, `site/fonts/` | Utseendet. Rediger `style.css` direkte: generatoren rører den ikke |

Generatoren er Python uten avhengigheter, og brukes bare av den som endrer nettstedet. Lenkene skrives relative, så nettstedet virker både på en prosjektadresse og på et eget domene. `SITE_URL=https://… python3 web/build.py` setter adressen som brukes i sitemap og delebilder.

Navnet står ett sted: `NAME` og `MASCOT` øverst i `web/build.py`. Det er ikke i noen bildefil eller mappe. Kommandonavnene `ekorn` og `ekorn-app` i tekstene er en annen sak: de følger programmet.

Reglene for tekstene: ingen priser, tall om brukere eller sitater som ikke finnes. Ærlig om grensene på hver side der det betyr noe. Ingen påstand om loven som ikke er slått opp.

## Opphav

Prosjektet bygger på ideer og MIT-lisensiert kode fra [olefredrik/Bodil](https://github.com/olefredrik/Bodil) (regnskapsmalen: modellen, arbeidsflyten, skillene) og [olefredrik/Wenche](https://github.com/olefredrik/Wenche) (innsending: måten filene til myndighetene bygges på i `crates/core/src/innsending/` er oversatt derfra). Behold henvisningene i kildefilene og opphavsretten i [LICENSE](LICENSE).
