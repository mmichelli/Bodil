#!/usr/bin/env python3
"""Makes the scenes and the cut-outs with an image generator, then traces them to SVG.

    GEMINI_API_KEY=... python3 design/generate.py              # everything
    GEMINI_API_KEY=... python3 design/generate.py home lock    # two scenes, day and evening
    python3 design/generate.py --trace                         # trace the pictures already made
    GEMINI_API_KEY=... python3 design/generate.py --evening lock   # keep the day picture, make the evening one again

The way the sister project makes its pictures: every scene is drawn to the same
brief, with one of its scenes as the reference for the style and the front
page's picture as the reference for the character, so it is the same squirrel
everywhere.  The evening picture is made from the day
picture, so only the room changes.  The generated pictures are kept in
design/raster/ (not in git); what the site uses is the tracing in site/img/.

Needs: magick on the path, and `pip install vtracer`.
"""
import base64
import json
import os
import re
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
    "done with a second flat tone. Crisp clean edges, so the picture can be traced to vector shapes. "
    "Limited warm palette: russet red-brown fur, cream, sand, wood brown, navy #1D3159 and one clear blue #2F63B0. "
    "No humans. No text, letters, digits or logos anywhere: paper, screens and calendars show only plain rows, "
    "boxes and blue ticks."
)
ROOM = (
    "A calm, nearly empty room: plain cream wall with a few faint horizontal boards, pale floor, one window at "
    "the far left with a snowy spruce outside, a simple wooden desk across the middle."
)
SQUIRREL = (
    "The character is a friendly Norwegian red squirrel: round russet body, cream tummy, cream muzzle with a dark "
    "nose and two small front teeth, pointed ears with dark tufts, small dot eyes with one white light, a big bushy "
    "tail to one side with the tip curling outward, and a blue pencil behind one ear. It does not look at the viewer."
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


def make_scene(name, character):
    day = os.path.join(RASTER, f"scene-{name}-day.png")
    prompt = (f"{STYLE}\n\n{ROOM}\n\n{SQUIRREL} It is busy with what is on the desk, in a lively, natural pose, "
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
    window = ("the blind stays pulled all the way down over the whole window, a shade darker" if name == "private" else
              "behind the same window frame the sky is navy #1A3256, with the same spruce in dark teal and pale blue snow")
    save(os.path.join(RASTER, f"scene-{name}-evening.png"), ask(EVENING.format(window=window), [day], "4:3"))


def make_pose(name, character):
    prompt = (f"{STYLE}\n\n{SQUIRREL} It stands upright, whole body in view, {POSES[name]}.\n\n"
              "A cut-out: nothing but the squirrel and what it holds, centred, with clear space around it, on a perfectly "
              "flat pure white #FFFFFF background. No room, no floor, no ground, no shadow, no window, no bird, nothing else. "
              "The reference picture shows the squirrel as it must look: the same character, drawn the same way; take "
              "only the squirrel from it.")
    save(os.path.join(RASTER, f"pose-{name}.png"), ask(prompt, [character], "1:1"))


def trace(name, w, h, cutout=False):
    """design/raster/<name>.png -> site/img/<name>.svg, w × h."""
    import vtracer
    src, flat, out = os.path.join(RASTER, name + ".png"), os.path.join(RASTER, name + ".flat.png"), os.path.join(draw.OUT, name + ".svg")
    # No grain or stray pixels before tracing (the median): fewer and cleaner shapes after.
    if cutout:  # the white around the squirrel, reached from the corners, becomes nothing
        fill = [a for x, y in ((0, 0), (2047, 0), (0, 2047), (2047, 2047)) for a in ("-draw", f"alpha {x},{y} floodfill")]
        shape = ["-resize", "2048x2048!", "-statistic", "median", "5x5", "-alpha", "set", "-fuzz", "4%", "-fill", "none", *fill,
                 "-trim", "+repage", f"PNG32:{flat}"]
    else:
        shape = ["-resize", f"{2 * w}x{2 * h}^", "-gravity", "center", "-extent", f"{2 * w}x{2 * h}", "-statistic", "median", "5x5",
                 f"PNG24:{flat}"]
    subprocess.run(["magick", src, *shape], check=True)
    vtracer.convert_file(flat, out, vtracer.Config(filter_speckle=10, color_precision=6, layer_difference=16, corner_threshold=70,
                                                   length_threshold=5.0, path_precision=0))
    with open(out) as f:
        text = f.read()
    pw, ph = (int(v) for v in re.search(r'<svg[^>]*width="(\d+)" height="(\d+)"', text).groups())
    paths = re.findall(r"<path[^>]*/>", text)
    if not cutout:
        pw, ph = 2 * w, 2 * h
    with open(out, "w") as f:
        f.write(f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {pw} {ph}" width="{w}" height="{round(w * ph / pw)}">'
                + "".join(paths) + "</svg>\n")
    os.remove(flat)
    print("traced", name + ".svg", os.path.getsize(out) // 1024, "kB")


if __name__ == "__main__":
    args = [a for a in sys.argv[1:] if not a.startswith("--")]
    scenes = [n for n in SCENES if not args or n in args]
    poses = [n for n in POSES if not args or "pose-" + n in args]
    os.makedirs(RASTER, exist_ok=True)
    if "--trace" not in sys.argv:
        character = os.path.join(RASTER, "scene-home-day.png")
        for name in scenes:  # home first: it is the character the others are drawn from
            make_scene(name, None if name == "home" else character)
        for name in poses:
            make_pose(name, character)
    for name in scenes:
        for when in ("day", "evening"):
            if os.path.exists(os.path.join(RASTER, f"scene-{name}-{when}.png")):
                trace(f"scene-{name}-{when}", draw.W, draw.H)
    for name in poses:
        if os.path.exists(os.path.join(RASTER, f"pose-{name}.png")):
            trace(f"pose-{name}", 580, 520, cutout=True)
