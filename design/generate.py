#!/usr/bin/env python3
"""Makes the scenes, the cut-outs, the mark and the backgrounds with an image generator.

    GEMINI_API_KEY=... python3 design/generate.py              # everything
    GEMINI_API_KEY=... python3 design/generate.py home lock    # two scenes, day and evening
    python3 design/generate.py --put                           # only fit the pictures already made to the pages again
    GEMINI_API_KEY=... python3 design/generate.py --edit "Make the cup blue." filings   # change one thing in pictures already made
    GEMINI_API_KEY=... python3 design/generate.py --evening lock   # keep the day picture, make the evening one again

The way the sister project makes its pictures: every scene is drawn to the same
brief, with one of its scenes as the reference for the style and the front
page's picture as the reference for the character, so it is the same squirrel
everywhere.  The evening picture is made from the day
picture, so only the room changes.  The generated pictures are kept at full
size in design/raster/ (not in git); site/img/ gets each one cut to its place.

Needs: magick and rsvg-convert on the path.
"""
import base64
import json
import os
import subprocess
import sys
import urllib.request

import draw

HERE = os.path.dirname(os.path.abspath(__file__))
RASTER = os.path.join(HERE, "raster")
MODEL = os.environ.get("GEMINI_IMAGE_MODEL", "gemini-3-pro-image")
STYLE_REF = os.path.join(HERE, "style-reference.webp")  # a scene from the sister project

STYLE = (
    "Flat vector illustration for a website, in the style of a modern editorial picture book: solid areas "
    "of colour meeting each other, no outlines, no gradients, no texture, no grain, no soft shadows; shading is "
    "done with a second flat tone. Crisp clean edges. "
    "Limited warm palette: russet red-brown fur, cream, sand, wood brown, navy #1D3159 and one clear blue #2F63B0. "
    "No humans. No text, letters, digits or logos anywhere."
)
PLAIN = " Paper, screens and calendars show only plain rows, boxes and blue ticks."
ROOM = (
    "A calm, nearly empty room: plain cream wall with a few faint horizontal boards, pale floor, one window at "
    "the far left with a snowy spruce outside, a simple wooden desk across the middle."
)
SQUIRREL = (
    "The character is a friendly Norwegian red squirrel: round russet body, cream tummy, cream muzzle with a dark "
    "nose and two small front teeth, pointed ears with dark tufts, small dot eyes with one white light, a big bushy "
    "tail to one side with the tip curling outward, and its blue pencil held in one paw "
    "when that paw is free, or lying on the desk beside it. Nothing at all on its head or ears: no pencil, no hat, no "
    "earring, no accessory. It does not look at the viewer."
)
EVENING = (
    "Make the evening version of this exact picture. Change nothing about the composition, the characters or the "
    "things on the desk: every shape stays where it is and the squirrel is exactly as bright as by day. Only the "
    "room changes colour: the wall becomes blue-grey #3C4863, the floor dark slate #2B354D, and {window}. No lamp, no lamplight, no glow, no stars "
    "inside the room. Same flat style: solid colours, no outlines, no gradients, no text."
)

SCENES = {
    "home": "On the desk: an open laptop at the left whose screen shows rows with blue ticks, a sheet of paper with two ticked boxes at the right, and a pencil cup with three acorns in a neat row beside it. Three binders stand on a small wall shelf. A magpie peeks in at the window.",
    "how": "The squirrel points with one arm at a wall chart of seven boxes in a column, the top three ticked in blue, the rest empty. On the desk: a neat stack of paper and a pencil cup with three acorns in a row.",
    "guide": "The squirrel reads an open book on the desk. At the left of the desk is a stack of three closed books with a small owl in round glasses sitting on top. Four binders stand on a small wall shelf.",
    "deadline": "The squirrel points with one arm at a wall calendar with a red top band and a grid of crossed-off days, one day circled in red. On the desk: an hourglass with sand running and a small stack of paper.",
    "receipts": "Small paper receipts drop into an open cardboard box at the left of the desk; a couple more receipts and a small stack of paper lie at the right. Two closed cardboard boxes stand on a small wall shelf.",
    "lock": "A cardboard box closed with a padlock stands at the left of the desk, a key lies at the right. Two more padlocked boxes stand on a small wall shelf. A magpie peeks in at the window.",
    "accountant": "A small owl with round glasses, much smaller than the squirrel, stands on the left of the desk reading a sheet of paper with three ticked boxes; the squirrel stands on the floor at the desk, as large as in the reference, and waits. A small stack of paper at the right, two binders on a small wall shelf. A magpie peeks in at the window.",
    "dividend": "On the left of the desk: three stacks of gold coins, from tallest to shortest. At the right: a sheet of paper with one ticked box. Two binders stand on a small wall shelf.",
    "private": "The window blind is pulled all the way down and covers the whole window, so nothing is seen outside. On the desk: exactly one open laptop, whose screen shows a plain blue shield, and a key beside it. One padlocked cardboard box stands on a small wall shelf.",
    "download": "On the desk: an open laptop at the left whose screen shows one big blue arrow pointing down, and an open, empty cardboard box at the right.",
    "filings": "On the desk: three envelopes, two of them marked with a blue tick and one not, and a pencil cup with three acorns in a row. A small calendar hangs on the wall at the right.",
}
POSES = {
    "papers": "holding a sheet of paper with two ticked boxes and one empty box in front of its tummy",
    "lock": "holding a small cardboard box closed with a padlock",
    "calendar": "holding a small wall calendar with a red top band, one day circled in red",
}
MARKS = {
    "mark": "The squirrel's head and shoulders fill the circle, with the ear tufts and the curl of the tail breaking out over its edge.",
    "favicon": "For very small sizes: the squirrel's face is drawn larger, filling almost the whole square, with fewer details; the ear tufts and the curl of the tail still break out over the circle.",
}
BACKGROUNDS = {  # the band's own sky colour, and what stands along the bottom edge
    "night": ("#1A3256", "a winter night: a low line of dark spruce silhouettes in two navy tones along the bottom edge, standing on snow in a pale blue-grey, with a few small pale stars just above them; only blues, no brown"),
    "birch": ("#EBD4AC", "an autumn birch wood: white birch trunks with dark marks and small ochre crowns along the bottom edge, standing on warm sand-coloured ground, with an open gap in the middle"),
    "birch-dusk": ("#271D15", "a birch wood at dusk: pale grey-beige birch trunks with dark marks and dim brown crowns along the bottom edge, on dark brown ground, with an open gap in the middle"),
    "fjord": ("#163460", "a Norwegian fjord at dusk: low navy mountains on both sides, calm slate-blue water with a faint warm peach glow at the horizon, a small islet with three spruces, and a wooden jetty running in from the right"),
}


def as_png(path):
    return subprocess.run(["magick", path, "png:-"], check=True, capture_output=True).stdout


def ask(prompt, images, aspect):
    """One picture from the generator: the prompt, the reference pictures, and the shape."""
    parts = [{"text": prompt}]
    for path in images:
        parts.append({"inlineData": {"mimeType": "image/png", "data": base64.b64encode(as_png(path)).decode()}})
    body = {"contents": [{"parts": parts}],
            "generationConfig": {"responseModalities": ["IMAGE"], "imageConfig": {"aspectRatio": aspect, "imageSize": "2K"}}}
    req = urllib.request.Request(
        f"https://generativelanguage.googleapis.com/v1beta/models/{MODEL}:generateContent",
        data=json.dumps(body).encode(),
        headers={"Content-Type": "application/json", "x-goog-api-key": os.environ["GEMINI_API_KEY"]})
    with urllib.request.urlopen(req, timeout=300) as r:
        answer = json.load(r)
    for part in answer["candidates"][0]["content"]["parts"]:
        if "inlineData" in part:
            return base64.b64decode(part["inlineData"]["data"])
    raise SystemExit(f"no picture in the answer: {json.dumps(answer)[:600]}")


def save(path, data):
    with open(path, "wb") as f:
        f.write(data)
    subprocess.run(["magick", path, f"PNG24:{path}"], check=True)  # the generator may answer with a JPEG
    print("made", os.path.relpath(path, HERE))


def make_evening(name):
    """The evening picture is the day picture with the light changed, so the two show the same drawing."""
    day = os.path.join(RASTER, f"scene-{name}-day.png")
    window = ("the blind stays pulled all the way down over the whole window, a shade darker" if name == "private" else
              "behind the same window frame the sky is navy #1A3256, with the same spruce in dark teal and pale blue snow")
    save(os.path.join(RASTER, f"scene-{name}-evening.png"), ask(EVENING.format(window=window), [day], "4:3"))


def make_scene(name, character):
    day = os.path.join(RASTER, f"scene-{name}-day.png")
    prompt = (f"{STYLE}{PLAIN}\n\n{ROOM}\n\n{SQUIRREL} It is busy with what is on the desk, in a lively, natural pose, "
              f"seen slightly from the side.\n\nThis scene: {SCENES[name]}\n\n"
              "The first reference picture is from the sister project and shows the style to match exactly: the same "
              "room, the same soft, organic way of drawing animals and things, the same amount of detail and charm. "
              "Do not draw its moose or hedgehog. Keep it uncluttered: add nothing that is not named.")
    refs = [STYLE_REF]
    if character:
        prompt += " The second reference picture shows the squirrel as it must look: the same character, drawn the same way."
        refs.append(character)
    if "--evening" not in sys.argv:  # --evening: keep the day picture, make only the evening one again
        save(day, ask(prompt, refs, "4:3"))
    make_evening(name)


def make_pose(name, character):
    prompt = (f"{STYLE}{PLAIN}\n\n{SQUIRREL} It stands upright, whole body in view, {POSES[name]}.\n\n"
              "A cut-out: nothing but the squirrel and what it holds, centred, with clear space around it, on a perfectly "
              "flat pure white #FFFFFF background. No room, no floor, no ground, no shadow, no window, no bird, nothing else. "
              "The reference picture shows the squirrel as it must look: the same character, drawn the same way; take "
              "only the squirrel from it.")
    save(os.path.join(RASTER, f"pose-{name}.png"), ask(prompt, [character], "1:1"))


def make_mark(name, character):
    prompt = (f"{STYLE}\n\n{SQUIRREL}\n\nAn app icon. A navy #1D3159 square with generously rounded corners, standing on a "
              "perfectly flat pure white #FFFFFF background with clear space around it. In the square is a snow-white circle, "
              f"and in the circle the squirrel, calm and friendly. {MARKS[name]} Nothing else: no text, no shadow, no border.\n\n"
              "The squirrel is seen from the front, slightly turned, with its tail curling up at the right. The reference "
              "picture shows the squirrel as it must look: draw its face, cheeks, ears and tail in exactly that soft way, "
              "and take only the squirrel from it.")
    save(os.path.join(RASTER, f"{name}.png"), ask(prompt, [character], "1:1"))


def make_app_icon(character):
    """The icon in the app menu, the dock and the taskbar, laid out like the sister app Elg's icon.

    Two references: Elg's icon (design/raster/ref-elg-icon.png, from that project's packaging/icons/elg-1024.png) for
    the layout, and the squirrel's head with its pencil (design/raster/app-icon-head.png) for the character."""
    prompt = (f"{STYLE}\n\nAn app icon laid out exactly like the first reference picture, a moose's head in a circle: "
              "a snow-white #F7F7F5 circle with a thick navy #1D3159 ring around it, standing alone on a perfectly flat "
              "pure white #FFFFFF background with wide clear space all round. In place of the moose, the squirrel from "
              "the second reference picture, its head and neck: the neck is cut off by the bottom of the circle, and the "
              "tall ears with their dark tufts break out over the top of the ring, the way the moose's antlers do. The "
              "long blue pencil rests behind its ear exactly as in the second picture, with the sharpened point and the "
              "pink eraser both showing. Take nothing else from the moose: no headphones, no antlers. Large simple "
              "shapes and strong flat colours that still read at 32 pixels. No text, no shadow, nothing outside the "
              "circle except the ears and the ends of the pencil.")
    refs = [os.path.join(RASTER, "ref-elg-icon.png"), os.path.join(RASTER, "app-icon-head.png")]
    save(os.path.join(RASTER, "app-icon.png"), ask(prompt, refs, "1:1"))


def app_icon(size, out):
    """The drawn icon cut out of its white background, as a square picture."""
    put("app-icon", size, size, "cutout", out=out)
    subprocess.run(["magick", out, "-background", "none", "-gravity", "center", "-extent", f"{size}x{size}", out], check=True)


def make_background(name):
    sky, scenery = BACKGROUNDS[name]
    prompt = (f"{STYLE}\n\nA very wide background band for a web page: {scenery}. The scenery stands only in the bottom fifth of "
              f"the picture. Everything above it, four fifths of the picture, is one perfectly flat, empty sky in exactly {sky}: "
              "no clouds, no moon, no gradient, no texture. No animals, no people, no buildings, no text.\n\n"
              "Draw the scenery the way the spruce outside the window is drawn in the reference picture: soft, rounded, "
              "organic shapes in a few flat tones, with the same charm and the same small amount of detail. Not a row of "
              "identical triangles or a repeated pattern: every tree and hill a little different, in two or three depths. "
              "The room, the desk and the animals in the reference are not part of this picture.")
    save(os.path.join(RASTER, f"bg-{name}.png"), ask(prompt, [os.path.join(RASTER, "scene-home-day.png")], "21:9"))


def edit(name, change, aspect):
    """Makes a picture that is already made again, with one thing changed and everything else kept."""
    path = os.path.join(RASTER, name + ".png")
    save(path, ask(f"Change one thing in this picture and nothing else: {change} Keep the composition, every other shape, "
                   "the colours, the flat style and the plain background exactly as they are.", [path], aspect))


def put(name, w, h, kind="scene", sky=None, out=None):
    """design/raster/<name>.png -> site/img/<name>.webp (or out), w × h, ready for the page.

    scene: cut to the shape.  cutout: the white around the figure, reached from the corners, becomes nothing, and h
    follows from the figure.  band: the top is faded into the band's own sky colour, so the picture meets the band
    above it without a seam however tall the band grows.
    """
    src, out = os.path.join(RASTER, name + ".png"), os.path.join(draw.OUT, out or name + ".webp")
    cover = ["-resize", f"{w}x{h}^", "-gravity", "center", "-extent", f"{w}x{h}"]
    if kind == "cutout":
        corners = [a for x, y in ((0, 0), (2047, 0), (0, 2047), (2047, 2047)) for a in ("-draw", f"alpha {x},{y} floodfill")]
        # one pixel is taken off the edge before the picture is made smaller, so no white is left around the figure
        shape = ["-resize", "2048x2048!", "-alpha", "set", "-fuzz", "4%", "-fill", "none", *corners,
                 "-channel", "A", "-morphology", "Erode", "Disk:1.5", "+channel", "-trim", "+repage", "-resize", f"{w}x{h}"]
    elif kind == "band":
        size = ["-size", f"{w}x{h}"]  # the sky colour, then the picture over it where the mask is white: from halfway down
        subprocess.run(["magick", *size, f"xc:{sky}", "(", src, *cover, ")", "(", *size, "gradient:black-white", "-level", "45%,68%", ")",
                        "-composite", "-quality", "86", out], check=True)
        shape = None
    else:
        shape = cover
    if shape:
        subprocess.run(["magick", src, *shape, "-quality", "86", out], check=True)
    print("put", os.path.basename(out), os.path.getsize(out) // 1024, "kB")


if __name__ == "__main__":
    change = sys.argv[sys.argv.index("--edit") + 1] if "--edit" in sys.argv else None
    args = [a for a in sys.argv[1:] if not a.startswith("--") and a != change]
    scenes = [n for n in SCENES if not args or n in args]
    poses = [n for n in POSES if not args or "pose-" + n in args]
    marks = [n for n in MARKS if not args or n in args]
    backgrounds = [n for n in BACKGROUNDS if not args or "bg-" + n in args]
    want_icon = not args or "app-icon" in args
    os.makedirs(RASTER, exist_ok=True)
    if change:  # the evening pictures are made again from the changed day ones; backgrounds have no squirrel
        backgrounds = []
        for name in scenes:
            edit(f"scene-{name}-day", change, "4:3")
            make_evening(name)
        for name in poses:
            edit("pose-" + name, change, "1:1")
        for name in marks:
            edit(name, change, "1:1")
        if want_icon:
            edit("app-icon", change, "1:1")
    elif "--put" not in sys.argv:
        character = os.path.join(RASTER, "scene-home-day.png")
        for name in scenes:  # home first: it is the character the others are drawn from
            make_scene(name, None if name == "home" else character)
        for name in poses:
            make_pose(name, character)
        for name in marks:
            make_mark(name, character)
        for name in backgrounds:
            make_background(name)
        if want_icon:
            make_app_icon(character)
    made = lambda name: os.path.exists(os.path.join(RASTER, name + ".png"))
    for name in scenes:
        for when in ("day", "evening"):
            if made(f"scene-{name}-{when}"):
                put(f"scene-{name}-{when}", draw.W, draw.H)
    for name in poses:
        if made("pose-" + name):
            put("pose-" + name, 720, 720, "cutout")
    if "mark" in marks and made("mark"):
        put("mark", 256, 256, "cutout")
        put("mark", 180, 180, "cutout", out="apple-touch-icon.png")
    if "favicon" in marks and made("favicon"):
        put("favicon", 64, 64, "cutout", out="favicon.png")
    for name in backgrounds:
        if made("bg-" + name):
            put("bg-" + name, 1584, 672, "band", BACKGROUNDS[name][0])
    if want_icon and made("app-icon"):  # the apps' icons: packaging/icons, read by the Linux, Mac and Windows packages
        icons = os.path.join(draw.OUT, "..", "..", "packaging", "icons")
        for size in (1024, 256):
            app_icon(size, os.path.join(icons, f"ekorn-{size}.png"))
        subprocess.run(["magick", os.path.join(icons, "ekorn-1024.png"), "-define", "icon:auto-resize=256,64,48,32,16",
                        os.path.join(icons, "ekorn.ico")], check=True)
