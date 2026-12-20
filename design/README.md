# The pictures

The website uses the theme of its sister project (a meeting-notes app with a
moose for a mascot): the same stylesheet, fonts, layout and page parts. Only
the mascot is different. Here it is a **squirrel**: tidy, puts things
away carefully, keeps its store in order.

This file says how the sister project makes its pictures, which of those steps
were followed here, and which were not.

## The honest summary

Every picture except the two flags is **drawn by an image generator** the way
the sister project's are, by `design/generate.py`: one of the sister project's
scenes is the reference for the style, and the front page's picture is the
reference for the squirrel. They are stored as raster pictures (`.webp`, and
`.png` for the two icons), as the sister project's are.

`design/draw.py` holds the hand-written vector drawings the site used before a
generator was available. It still draws the two flags, and `generate.py` shows
its drawing of each background to the generator, for the composition.

## The sister project's process, step by step

| # | Step there | Here | Status |
|---|---|---|---|
| 1 | A written brief: flat shapes, no outlines, dot eyes, a nearly empty room (cream wall, pale floor, one window, three props), no humans, one small joke, no text or logos, night is only a colour | The same brief, given to the generator by `generate.py` | Followed |
| 2 | Each scene drawn by an image generator from the front page's picture of the mascot, so it is always the same character | Same: every scene is drawn with the front page's picture as the reference | Followed |
| 3 | Every scene exists twice, `-day` and `-evening`; the page shows the one that fits the reader's colour scheme | Same: `scene-<name>-day.webp` and `-evening.webp`, same `<picture>` markup | Followed |
| 4 | Scenes saved as `.webp`, 1200 × 896 | Same: `.webp`, 1200 × 896 | Followed |
| 5 | Three small cut-outs of the mascot lead sections on the front page, with clean edges | `pose-papers.webp`, `pose-lock.webp`, `pose-calendar.webp`: generated on plain white, which is cut away | Followed |
| 6 | The mark is a vector: the face in a circle, breaking out over it; a larger-drawn version for 40 px and below | `mark.webp`, generated: the squirrel in a circle of snow on navy, with a larger-drawn one for the small icon | Different format |
| 7 | PNG icons made from the mark | `favicon.png` and `apple-touch-icon.png`, made by `generate.py` | Followed |
| 8 | Three band backgrounds (night, birch, birch at dusk) and the fjord that closes a page: flat sky in the band colour, scenery in the bottom fifth | `bg-night.webp`, `bg-birch.webp`, `bg-birch-dusk.webp`, `bg-fjord.webp`, same brief, with the top faded into the band's colour | Followed |
| 9 | A share picture per page (1200 × 630), made by a script with an imaging library | `site/img/share/<page>.jpg`, made by `design/render.js` in a headless browser | Followed, with a different tool |
| 10 | A few scenes move a little (`animate.py` puts frames together); people who ask for less motion get the still | Nothing moves | **Not done** |
| 11 | Screenshots of the app in the guide, taken from the app's own design files | `site/img/guide/*.webp`, converted from the real screenshots in `docs/*.png` | Followed, from real screenshots |
| 12 | Every picture has one plain sentence describing it, shown in its place if the picture cannot be fetched | Same: the `alt` texts in `web/pages.py`, `web/guide.py`, `web/en.py` | Followed |
| 13 | Every scene checked side by side before it goes out | Contact sheets of all scenes, poses, the mark and the backgrounds were looked at once | Followed once |

Not used on purpose: the design tool connected to the session can generate
images, but doing so creates files in the owner's account. That was not asked
for, so it was left alone.

## Making the pictures

```bash
GEMINI_API_KEY=... python3 design/generate.py   # the scenes, the cut-outs, the mark and the backgrounds
python3 design/generate.py --put                # only fit what is already generated to the pages again
python3 design/draw.py                          # the two flags
python3 web/build.py                            # the pages (render.js reads them)
node design/render.js                           # the share pictures
```

`draw.py` is standard-library Python. `generate.py` needs a key for the Gemini
API (it asks the model in `GEMINI_IMAGE_MODEL`, by default `gemini-3-pro-image`),
and ImageMagick. It can be given names to make only those: `generate.py home pose-lock mark bg-night`. Every picture is drawn from a description: the home
scene first, with no reference, then the other scenes, the cut-outs and the four band
backgrounds with the home scene as the reference for the character and the style. A scene
is made as the day picture first and the evening picture from it; the generated pictures are kept at full size in
`design/raster/`, which is not in git, and `site/img/` gets each one cut to its place.
`generate.py --edit "<one change>" home mark` changes one thing in pictures
that are already made and keeps the rest of each drawing. It is good for a small change
of colour or an object on the desk, and poor at changing the character itself: then
change the description and draw the picture again.
No two runs give the same picture: look at each one before it goes out, and
write its `alt` text from what is actually in it. `render.js` needs Playwright
with Chromium.

## The character

- **The squirrel** (a Norwegian red squirrel; it has no name of its own, the
  texts say "ekornet"): round russet body, cream tummy, cream muzzle with a
  dark nose and two small front teeth, pointed ears with a dark tuft, dot eyes
  with one white light at the upper left, and a big bushy tail to one side,
  the tip curling outward. The tail is what makes it a squirrel: keep it in
  every picture. Its one accessory is a **blue pencil**, held in a paw
  or lying on the desk, never on the head: a pencil behind the ear came out
  looking like an earring or a pin through the ear (the sister project's moose
  has headphones).
- **The accountant** is an **owl** with round glasses. A **magpie** peeks in
  at the window in some scenes.
- **The small joke**: beside the pencil cup, three acorns put away in a neat row.
- Nobody looks at the viewer. No humans. No text, on screens too: a screen
  shows rows with ticks.

Colours come from `site/style.css`: navy `#1B2A4A`, tick blue, cream, and
russet and wood browns.

## The scenes, and a brief for each

The brief and the scene lines are in `generate.py`, which is the place to
change them. This is what they say:

**Style brief (same for all):** *Flat vector-style illustration, solid areas of
colour meeting each other with no outlines, no gradients, no texture. A nearly
empty room: plain cream wall, pale floor, one window at the left with a snowy
spruce outside, a simple wooden desk. A friendly red squirrel with a cream
tummy, dot eyes, tufted ears, a big curled bushy tail and a blue pencil in one
paw sits behind the desk, facing forward but not looking at the viewer. No humans, no text, no
letters, no logos anywhere. 4:3, 1200 × 896. Evening version: identical, but
the wall is blue-grey and the window navy; characters exactly as bright as by
day, no lamplight, no glow.*

| File | Used on | Scene line |
|---|---|---|
| `scene-home` | Front page, hvorfor, loans between owner and company, the model chapter, English front page | A laptop with ticked rows on the left, a ticked sheet of paper on the right, a pencil cup with three acorns in a row beside it, binders on a shelf, a magpie at the window |
| `scene-how` | Slik går et år, first year, the year step by step, English how-it-works | The squirrel points at a wall chart of seven boxes, the top three ticked; a neat stack of paper on the desk |
| `scene-guide` | The guide's front page, alternativer | A stack of three books with a small owl in glasses sitting on it, an open book in front of the squirrel, binders on a shelf |
| `scene-deadline` | Fristen nærmer seg | The squirrel points at a wall calendar with one day circled; an hourglass on the desk |
| `scene-receipts` | Receipts chapter | Receipts dropping into an open cardboard box on the desk, two closed boxes on a shelf |
| `scene-lock` | Locking and keeping chapter | A cardboard box with a padlock on the desk, a key beside it, two locked boxes on a shelf, a magpie at the window |
| `scene-accountant` | Questions, passer det, the accountant pages | An owl with round glasses stands on the desk reading a ticked sheet; the squirrel waits; a magpie at the window |
| `scene-dividend` | Dividend pages and chapters, fritaksmetoden | Three stacks of coins, tallest to shortest, and a sheet with one tick |
| `scene-private` | Privacy, backup chapter | The window blind is down; a laptop showing a shield; a key on the desk; one locked box on the shelf |
| `scene-download` | Kom i gang, veiledning | A laptop showing a downward arrow, an open box beside it |
| `scene-filings` | Sende inn, situasjoner, the three filings chapter | Three envelopes on the desk, two ticked and one not; a small calendar on the wall |

**Cut-outs** (transparent background, 580 × 520, the squirrel standing, holding
the thing): `pose-papers` a ticked sheet; `pose-lock` a box with a padlock;
`pose-calendar` a small calendar.

**Backgrounds** (1584 × 672, flat sky in the band colour, scenery only in the
bottom fifth): `bg-night` spruce silhouettes on navy; `bg-birch` birch trunks
on sand; `bg-birch-dusk` the same at dusk; `bg-fjord` a fjord at dusk with a
jetty and an islet of spruces on the water.

**Moving scenes** (not made): the sister project animates four or five scenes
with one small movement and long rests. Good candidates here: a box ticking on
the wall chart (`how`), the magpie peeking (`home`), sand in the hourglass
(`deadline`).

## Where the name is

The project's name may change. It is deliberately kept out of every picture,
file name and folder name on the site.

| Where | What to change |
|---|---|
| `web/build.py`: `NAME`, `MASCOT` | The name on every page (texts use a placeholder), the header, titles, the share pictures' brand line |
| `web/build.py`: `REPO`, `SITE` | The repository and the site's address |
| `node design/render.js` | Run again: the share pictures have the name written on them |
| Alt texts | Say "Ekornet": the mascot is the animal the project is named after. Rewrite them if the name stops being an animal |
| Commands in the texts (`ekorn`, `ekorn-app`), the status panel on the front page | Follow the program. Change when the binaries are renamed (search `web/*.py` for `ekorn`) |
| `site/img/guide/*.webp` | Real screenshots of the app; its window title shows the name. Take new ones after a rename |
| `README.md`, `DEVELOPERS.md`, `docs/` | Plain text |
| Credits | `olefredrik/Bodil` is the name of the original project and stays |

Pages without a scene of their own (limits, credits, terms, most guide chapters) show no picture at the top; their share picture uses the front page's scene.
