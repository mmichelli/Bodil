#!/usr/bin/env python3
"""Draws the mark, the backgrounds and the flags as SVG, into site/img/.

    python3 design/draw.py
    python3 design/draw.py --stand-ins    # also hand-drawn scenes and cut-outs, in place of generate.py's

Everything is flat shapes in the palette of site/style.css: no outlines, dot
eyes, a nearly empty room, no text in any picture.  Each scene is written
twice, -day and -evening; at night only the room changes colour.
Standard library only.  See design/README.md for the brief each picture follows.
"""
import os
import sys

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "site", "img")
W, H = 1200, 896

# The squirrel, the same everywhere: the russet coat of the Norwegian red squirrel.
FUR, FUR_DARK, FUR_DEEP, FUR_LIGHT, TUMMY, MUZZLE, NOSE = "#B5552E", "#9C4526", "#7A3420", "#C4673A", "#F3E2C4", "#E9B48C", "#2E2019"
NAVY, TICK, PAPER, RED = "#1D3159", "#2F63B0", "#FBF8F1", "#C2453B"
WOOD, WOOD_DARK = "#B9895B", "#96693F"

ROOM = {
    "day": dict(wall="#EBD9B4", board="#E0C99B", floor="#F4E8D0", plank="#E6D5B5", frame="#D2B282", sky="#DDE7EE",
                snow="#FFFFFF", spruce="#5E8F78", trunk="#8A5A3C", shade="#00000022", grey="#C9CDD3", line="#B8BEC8"),
    "evening": dict(wall="#3C4863", board="#465372", floor="#2B354D", plank="#34405C", frame="#5A6787", sky="#1A3256",
                    snow="#C9D6EA", spruce="#2F5A62", trunk="#4B3A33", shade="#00000040", grey="#8E98AD", line="#77829A"),
}


def el(tag, **a):
    return "<" + tag + "".join(f' {k.replace("_", "-")}="{v}"' for k, v in a.items()) + "/>"


def g(inner, x=0, y=0, s=1, r=0, flip=False):
    sx = -s if flip else s
    return f'<g transform="translate({x} {y}) rotate({r}) scale({sx} {s})">{inner}</g>'


def tick(x, y, s=1, colour=TICK):
    return f'<path d="M{x} {y + 9 * s}l{7 * s} {8 * s}l{14 * s} -{18 * s}" fill="none" stroke="{colour}" stroke-width="{5 * s}" stroke-linecap="round" stroke-linejoin="round"/>'


TAILS = {  # the middle line of the plume; drawn as a fat round stroke
    "side": "M70 -55C262 -40 262 -190 232 -264C212 -318 244 -356 286 -330",   # stays under the shelf
    "up": "M40 -150C250 -150 262 -330 214 -420C186 -474 226 -520 272 -492",    # the mark: curls over the head
}


def squirrel(arms="desk", pencil=True, smile=True, tail="side"):
    """Drawn around (0, 0) = the middle of where it sits.  About 460 wide with the tail, 530 tall."""
    o = []
    # tail: a bushy plume behind, to the right, the tip curling outward
    o.append(f'<path d="{TAILS[tail]}" fill="none" stroke="{FUR_DARK}" stroke-width="122" stroke-linecap="round"/>')
    o.append(f'<path d="{TAILS[tail]}" fill="none" stroke="{FUR_LIGHT}" stroke-width="56" stroke-linecap="round"/>')
    o.append(el("ellipse", cx=-66, cy=-10, rx=48, ry=21, fill=FUR_DEEP))
    o.append(el("ellipse", cx=56, cy=-10, rx=48, ry=21, fill=FUR_DEEP))
    o.append(el("ellipse", cx=-4, cy=-146, rx=122, ry=154, fill=FUR))
    o.append(el("ellipse", cx=-8, cy=-120, rx=76, ry=106, fill=TUMMY))
    # ears: narrow and pointed, with a dark tuft at the tip
    for x, d in ((-80, -1), (68, 1)):
        o.append(f'<path d="M{x + 2 * d} -480Q{x + 8 * d} -520 {x + 24 * d} -548Q{x + 34 * d} -510 {x + 36 * d} -470z" fill="{FUR_DEEP}"/>')
        o.append(f'<path d="M{x - 30 * d} -404Q{x - 6 * d} -470 {x + 17 * d} -506Q{x + 40 * d} -460 {x + 44 * d} -392z" fill="{FUR_DARK}"/>')
        o.append(f'<path d="M{x - 8 * d} -410Q{x + 6 * d} -446 {x + 18 * d} -468Q{x + 30 * d} -440 {x + 32 * d} -398z" fill="{MUZZLE}"/>')
    # head, cheeks, muzzle
    o.append(el("ellipse", cx=-6, cy=-344, rx=116, ry=100, fill=FUR))
    o.append(el("ellipse", cx=-6, cy=-314, rx=128, ry=74, fill=FUR))
    o.append(el("ellipse", cx=-6, cy=-292, rx=84, ry=50, fill=TUMMY))
    o.append(el("rect", x=-17, y=-292, width=11, height=17, rx=3, fill="#FFFFFF") + el("rect", x=-5, y=-292, width=11, height=17, rx=3, fill="#FFFFFF"))
    if smile:
        o.append(f'<path d="M-40 -296q17 14 34 0q17 14 34 0" fill="none" stroke="{FUR_DEEP}" stroke-width="6" stroke-linecap="round" stroke-linejoin="round"/>')
    o.append(el("ellipse", cx=-6, cy=-316, rx=17, ry=12, fill=NOSE))
    for x in (-60, 48):
        o.append(el("circle", cx=x, cy=-360, r=15, fill=NOSE))
        o.append(el("circle", cx=x - 5, cy=-366, r=5, fill="#FFFFFF"))
    if pencil:  # behind the right ear, the way a carpenter keeps it
        o.append(g(el("rect", x=-40, y=-7, width=66, height=14, rx=3, fill=TICK) + '<path d="M26 -7l20 7l-20 7z" fill="#EBD3A8"/><path d="M38 -3l8 3l-8 3z" fill="#2E2019"/>'
                   + el("rect", x=-48, y=-7, width=10, height=14, rx=3, fill=RED), 104, -400, 1, -28))
    if arms == "desk":      # both paws resting forward on the desk
        o.append(f'<path d="M-100 -238q-44 44 -50 96" fill="none" stroke="{FUR_DARK}" stroke-width="42" stroke-linecap="round"/>')
        o.append(f'<path d="M92 -238q42 46 48 96" fill="none" stroke="{FUR_DARK}" stroke-width="42" stroke-linecap="round"/>')
        o.append(paws(-150, 140))
    elif arms == "point":   # left paw up, pointing at the wall
        o.append(f'<path d="M-100 -240q-90 -40 -132 -120" fill="none" stroke="{FUR_DARK}" stroke-width="42" stroke-linecap="round"/>')
        o.append(el("circle", cx=-236, cy=-366, r=23, fill=FUR_DEEP))
        o.append(f'<path d="M92 -238q42 46 48 96" fill="none" stroke="{FUR_DARK}" stroke-width="42" stroke-linecap="round"/>')
        o.append(paws(140))
    elif arms == "hold":    # both paws together in front, holding something
        o.append(f'<path d="M-100 -238q-36 70 34 96" fill="none" stroke="{FUR_DARK}" stroke-width="42" stroke-linecap="round"/>')
        o.append(f'<path d="M92 -238q36 70 -44 96" fill="none" stroke="{FUR_DARK}" stroke-width="42" stroke-linecap="round"/>')
        o.append(el("circle", cx=-66, cy=-140, r=23, fill=FUR_DEEP) + el("circle", cx=48, cy=-140, r=23, fill=FUR_DEEP))
    return "".join(o)


def paws(*xs):
    """The paws that rest on the desk; drawn again in front of the desk's edge."""
    return "".join(el("circle", cx=x, cy=-138, r=23, fill=FUR_DEEP) for x in xs)


def owl(c):
    """The accountant: an owl with round glasses.  Around (0, 0) = its feet."""
    o = [el("ellipse", cx=0, cy=-92, rx=70, ry=92, fill="#8C7B6A"), el("ellipse", cx=0, cy=-70, rx=44, ry=62, fill="#E9DDC8")]
    o += [f'<path d="M-58 -160l8 -42l34 28z" fill="#8C7B6A"/><path d="M58 -160l-8 -42l-34 28z" fill="#8C7B6A"/>']
    o += [f'<path d="M{x} {y}q10 10 20 0" fill="none" stroke="#C9B79C" stroke-width="5" stroke-linecap="round"/>' for x, y in ((-26, -84), (6, -84), (-10, -62), (-26, -40), (6, -40))]
    for x in (-27, 27):
        o.append(el("circle", cx=x, cy=-128, r=25, fill="#FBF8F1"))
        o.append(el("circle", cx=x, cy=-128, r=9, fill=NOSE))
        o.append(el("circle", cx=x - 3, cy=-131, r=3, fill="#FFFFFF"))
        o.append(el("circle", cx=x, cy=-128, r=26, fill="none", stroke=NAVY, stroke_width=6))
    o.append(f'<path d="M-3 -128h6" stroke="{NAVY}" stroke-width="6"/><path d="M-9 -112h18l-9 16z" fill="#E0A23C"/>')
    o.append(el("ellipse", cx=-22, cy=0, rx=16, ry=7, fill="#E0A23C") + el("ellipse", cx=22, cy=0, rx=16, ry=7, fill="#E0A23C"))
    return "".join(o)


# ---- The room and what stands in it. ---------------------------------------

def room(c, window=True, blind=False):
    o = [el("rect", width=W, height=H, fill=c["wall"])]
    o += [el("rect", x=250, y=y, width=950, height=3, fill=c["board"]) for y in (98, 232, 376, 530)]
    o.append(el("rect", y=712, width=W, height=H - 712, fill=c["floor"]))
    o += [f'<path d="M{x} 712L{x2} 896" stroke="{c["plank"]}" stroke-width="3"/>' for x, x2 in ((150, 60), (420, 380), (700, 720), (980, 1070))]
    o.append(el("rect", y=800, width=W, height=3, fill=c["plank"]))
    if window:
        o.append(el("rect", x=0, y=46, width=212, height=440, fill=c["frame"]))
        o.append(el("rect", x=10, y=70, width=174, height=386, fill=c["sky"]))
        if blind:
            o.append(el("rect", x=10, y=70, width=174, height=300, fill=c["board"]))
            o += [el("rect", x=10, y=y, width=174, height=3, fill=c["frame"]) for y in range(100, 370, 30)]
            o.append(el("rect", x=92, y=370, width=4, height=40, fill=c["frame"]) + el("circle", cx=94, cy=414, r=8, fill=c["frame"]))
        else:
            o.append(el("rect", x=84, y=380, width=22, height=76, fill=c["trunk"]))
            for i, (y, w) in enumerate(((150, 60), (230, 86), (316, 112))):
                o.append(f'<path d="M95 {y - 76}L{95 + w} {y + 70}H{95 - w}z" fill="{c["spruce"]}"/>')
                o.append(f'<path d="M95 {y - 76}L{95 + w * .5} {y - 6}q-{w * .25} 16 -{w * .5} 0q-{w * .25} 16 -{w * .5} 0z" fill="{c["snow"]}"/>')
            o.append(el("rect", x=10, y=436, width=174, height=20, fill=c["snow"]))
            o += [el("circle", cx=x, cy=y, r=3.5, fill=c["snow"]) for x, y in ((30, 110), (150, 130), (50, 200), (165, 250), (28, 300), (140, 90), (160, 360))]
        o.append(el("rect", x=10, y=252, width=174, height=14, fill=c["frame"]))
    return "".join(o)


def desk(c, x=200, w=800, y=596):
    return (el("ellipse", cx=x + w / 2, cy=820, rx=w * .56, ry=40, fill=c["shade"])
            + el("rect", x=x + 34, y=y + 30, width=30, height=200, fill=WOOD_DARK) + el("rect", x=x + w - 64, y=y + 30, width=30, height=200, fill=WOOD_DARK)
            + el("rect", x=x, y=y, width=w, height=36, rx=10, fill=WOOD))


def laptop(c, x, y, screen="rows"):
    """Seen from the front: the screen shows rows with ticks, never words."""
    o = [el("rect", x=x, y=y - 168, width=250, height=168, rx=12, fill="#3A4660"), el("rect", x=x + 12, y=y - 156, width=226, height=140, rx=4, fill="#F2F5FA")]
    if screen == "rows":
        for i in range(4):
            o.append(el("rect", x=x + 60, y=y - 140 + i * 30, width=(140, 110, 150, 96)[i], height=10, rx=5, fill="#B9C6DE"))
            o.append(el("rect", x=x + 26, y=y - 146 + i * 30, width=22, height=22, rx=5, fill=TICK if i < 3 else "#DCE1E6"))
            if i < 3:
                o.append(tick(x + 29, y - 143 + i * 30, .55, "#FFFFFF"))
    elif screen == "shield":
        o.append(f'<path d="M{x + 125} {y - 140}l46 16v36q0 40 -46 58q-46 -18 -46 -58v-36z" fill="{TICK}"/>' + tick(x + 100, y - 108, 1.7, "#FFFFFF"))
    elif screen == "down":
        o.append(el("rect", x=x + 113, y=y - 138, width=24, height=56, rx=6, fill=TICK) + f'<path d="M{x + 85} {y - 90}h80l-40 44z" fill="{TICK}"/>'
                 + el("rect", x=x + 75, y=y - 36, width=100, height=10, rx=5, fill="#B9C6DE"))
    o.append(el("rect", x=x - 22, y=y - 4, width=294, height=14, rx=7, fill="#55627F"))
    return "".join(o)


def sheet(x, y, r=0, ticks=2, rows=3, w=170, h=220):
    o = [el("rect", x=0, y=0, width=w, height=h, rx=6, fill=PAPER)]
    for i in range(rows):
        yy = 28 + i * (h - 50) / rows
        o.append(el("rect", x=20, y=yy, width=30, height=30, rx=6, fill="none", stroke=TICK, stroke_width=5))
        if i < ticks:
            o.append(tick(22, yy - 2, 1.15))
        o.append(el("rect", x=64, y=yy + 4, width=w - 90, height=9, rx=4.5, fill="#B8BEC8") + el("rect", x=64, y=yy + 20, width=w - 120, height=9, rx=4.5, fill="#D5D9DF"))
    return g("".join(o), x, y, 1, r)


def papers(x, y, n=5, w=150):
    """A neat stack, seen from the side."""
    return "".join(el("rect", x=x + (i % 2) * 4, y=y - 10 - i * 10, width=w, height=10, rx=2, fill=PAPER if i % 2 == 0 else "#E6E0D2") for i in range(n))


def binders(x, y, colours=(NAVY, TICK, "#C99A6E"), h=150):
    o = []
    for i, col in enumerate(colours):
        o.append(el("rect", x=x + i * 50, y=y - h, width=44, height=h, rx=5, fill=col))
        o.append(el("rect", x=x + i * 50 + 10, y=y - h + 22, width=24, height=34, rx=4, fill=PAPER))
        o.append(el("circle", cx=x + i * 50 + 22, cy=y - 26, r=8, fill="none", stroke=PAPER, stroke_width=4))
    return "".join(o)


def shelf(c, x, y, w=260):
    return el("rect", x=x, y=y, width=w, height=14, rx=4, fill=WOOD_DARK)


def acorn(x, y, r=0):
    """Around (x, y) = where it rests."""
    return g(el("ellipse", cx=0, cy=-17, rx=13, ry=17, fill="#C8964F") + '<path d="M-15 -22a15 13 0 0 1 30 0z" fill="#7A5230"/>'
             + el("rect", x=-2, y=-41, width=4, height=8, rx=2, fill="#7A5230"), x, y, 1, r)


def cup(x, y):
    """The small joke: beside the pencil cup, three acorns put away in a neat row."""
    o = [el("rect", x=x + 14, y=y - 108, width=10, height=70, rx=3, fill=TICK, transform=f"rotate(-8 {x + 19} {y - 40})"),
         el("rect", x=x + 34, y=y - 112, width=10, height=70, rx=3, fill=RED, transform=f"rotate(7 {x + 39} {y - 40})"),
         el("rect", x=x, y=y - 62, width=62, height=62, rx=8, fill=WOOD_DARK), el("ellipse", cx=x + 31, cy=y - 60, rx=31, ry=9, fill="#E6C99A")]
    o += [acorn(x + 84 + i * 31, y) for i in range(3)]
    return "".join(o)


def calendar(c, x, y, mark=(4, 3)):
    o = [el("rect", x=x, y=y, width=280, height=250, rx=10, fill=PAPER), el("rect", x=x, y=y, width=280, height=54, rx=10, fill=RED), el("rect", x=x, y=y + 34, width=280, height=20, fill=RED)]
    o += [el("circle", cx=x + cx, cy=y + 4, r=9, fill=c["grey"]) for cx in (70, 210)]
    for row in range(4):
        for col in range(6):
            cx, cy = x + 40 + col * 40, y + 86 + row * 40
            o.append(el("rect", x=cx - 12, y=cy - 12, width=24, height=24, rx=5, fill="#E3E6EA"))
            if (col, row) < (mark[0], mark[1]) and row <= mark[1] and (row < mark[1] or col < mark[0]):
                o.append(f'<path d="M{cx - 8} {cy - 8}l16 16M{cx + 8} {cy - 8}l-16 16" stroke="#9AA3B2" stroke-width="4" stroke-linecap="round"/>')
    cx, cy = x + 40 + mark[0] * 40, y + 86 + mark[1] * 40
    o.append(el("circle", cx=cx, cy=cy, r=22, fill="none", stroke=RED, stroke_width=6))
    return "".join(o)


def hourglass(x, y):
    return (el("rect", x=x, y=y - 120, width=80, height=12, rx=4, fill=WOOD_DARK) + el("rect", x=x, y=y - 12, width=80, height=12, rx=4, fill=WOOD_DARK)
            + f'<path d="M{x + 10} {y - 108}h60q0 34 -24 48q24 14 24 48h-60q0 -34 24 -48q-24 -14 -24 -48z" fill="#DCE6EE"/>'
            + f'<path d="M{x + 22} {y - 80}h36q-6 14 -18 20q-12 -6 -18 -20z" fill="#E0A23C"/><path d="M{x + 14} {y - 12}q4 -30 26 -34q22 4 26 34z" fill="#E0A23C"/>')


def box(x, y, w=230, h=150, lock=False, colour="#C99A6E"):
    o = [el("rect", x=x, y=y - h, width=w, height=h, rx=8, fill=colour), el("rect", x=x - 8, y=y - h - 8, width=w + 16, height=40, rx=8, fill="#B5855A"),
         el("rect", x=x + w / 2 - 36, y=y - h + 54, width=72, height=38, rx=6, fill=PAPER)]
    if lock:
        lx, ly = x + w / 2, y - h + 24
        o.append(f'<path d="M{lx - 16} {ly - 6}v-16a16 16 0 0 1 32 0v16" fill="none" stroke="#8E98AD" stroke-width="8"/>' + el("rect", x=lx - 26, y=ly - 8, width=52, height=42, rx=8, fill=NAVY) + el("circle", cx=lx, cy=ly + 12, r=6, fill="#F2F5FA"))
    return "".join(o)


def receipt(x, y, r=0, w=74, h=120):
    zig = "".join(f"l{w / 8} {8 if i % 2 == 0 else -8}" for i in range(8))
    return g(f'<path d="M0 0h{w}v{h - 8}' + "".join(f"l-{w / 8} {8 if i % 2 == 0 else -8}" for i in range(8)) + f'z" fill="{PAPER}"/>'
             + "".join(el("rect", x=10, y=16 + i * 20, width=(w - 20, w - 34, w - 26, w - 40)[i], height=7, rx=3.5, fill="#B8BEC8") for i in range(4)), x, y, 1, r)


def coins(x, y, n=4, colour="#E0A23C"):
    return "".join(el("ellipse", cx=x, cy=y - i * 14, rx=36, ry=12, fill="#B97F22") + el("ellipse", cx=x, cy=y - i * 14 - 6, rx=36, ry=12, fill=colour) for i in range(n))


def envelope(x, y, r=0, sent=True):
    return g(el("rect", x=0, y=0, width=120, height=80, rx=8, fill=PAPER) + '<path d="M6 8l54 40l54 -40" fill="none" stroke="#C9CDD3" stroke-width="5" stroke-linecap="round" stroke-linejoin="round"/>'
             + (el("circle", cx=104, cy=66, r=20, fill=TICK) + tick(92, 54, .85, "#FFFFFF") if sent else ""), x, y, 1, r)


def chart(c, x, y, done=3, n=7):
    """The year on the wall: seven boxes, ticked from the top."""
    o = [el("rect", x=x, y=y, width=250, height=44 * n + 36, rx=10, fill=PAPER)]
    for i in range(n):
        yy = y + 22 + i * 44
        o.append(el("rect", x=x + 20, y=yy, width=28, height=28, rx=6, fill=TICK if i < done else "none", stroke=TICK, stroke_width=5))
        if i < done:
            o.append(tick(x + 23, yy + 1, .9, "#FFFFFF"))
        o.append(el("rect", x=x + 64, y=yy + 9, width=(150, 120, 160, 110, 140, 126, 100)[i], height=10, rx=5, fill="#B8BEC8"))
    return "".join(o)


def book(x, y, w=190, h=34, colour=NAVY):
    return el("rect", x=x, y=y - h, width=w, height=h, rx=6, fill=colour) + el("rect", x=x + 8, y=y - h + 7, width=w - 16, height=h - 14, rx=3, fill=PAPER) + el("rect", x=x, y=y - h, width=22, height=h, rx=6, fill=colour)


def open_book(x, y):
    return (f'<path d="M{x} {y}q-70 -26 -150 -8v-96q80 -18 150 8z" fill="{PAPER}"/><path d="M{x} {y}q70 -26 150 -8v-96q-80 -18 -150 8z" fill="#F1ECE0"/>'
            + "".join(el("rect", x=x - 128, y=y - 84 + i * 20, width=100, height=7, rx=3.5, fill="#B8BEC8", transform=f"rotate(-6 {x - 78} {y - 80 + i * 20})") for i in range(3))
            + "".join(el("rect", x=x + 28, y=y - 84 + i * 20, width=100, height=7, rx=3.5, fill="#B8BEC8", transform=f"rotate(6 {x + 78} {y - 80 + i * 20})") for i in range(3)))


def key(x, y, r=0):
    return g(el("circle", cx=0, cy=0, r=20, fill="none", stroke="#E0A23C", stroke_width=10) + el("rect", x=18, y=-5, width=70, height=10, rx=3, fill="#E0A23C")
             + el("rect", x=66, y=3, width=9, height=16, fill="#E0A23C") + el("rect", x=80, y=3, width=9, height=12, fill="#E0A23C"), x, y, 1, r)


def magpie(c, x, y):
    """Peeking in at the window."""
    return (el("ellipse", cx=x, cy=y, rx=34, ry=26, fill="#20242C") + el("ellipse", cx=x + 6, cy=y + 8, rx=20, ry=13, fill="#F2F5FA")
            + el("circle", cx=x + 30, cy=y - 22, r=18, fill="#20242C") + f'<path d="M{x + 44} {y - 26}l22 6l-22 6z" fill="#3A3F4A"/>' + el("circle", cx=x + 34, cy=y - 26, r=4, fill="#FFFFFF")
            + f'<path d="M{x - 30} {y - 6}l-50 -16l44 34z" fill="{TICK}"/>')


# ---- The scenes. -----------------------------------------------------------

BX, BY = 650, 716  # where the squirrel sits, behind the desk


def scene(c, name):
    behind, front, arms, win = "", "", "desk", {}
    if name == "home":       # the whole job: bank file in, three things out
        behind = shelf(c, 870, 290) + binders(900, 290)
        front = laptop(c, 222, 596) + sheet(826, 462, 8, ticks=2) + cup(560, 596)
    elif name == "how":      # the year in seven steps, ticked from the top
        behind = chart(c, 215, 120, done=3)
        arms = "point"
        front = papers(830, 596, 4, 140) + cup(560, 596)
    elif name == "guide":    # everything we know, in books
        behind = shelf(c, 850, 290) + binders(880, 290, (TICK, NAVY, "#C99A6E", RED))
        front = book(225, 596, 200, 36, NAVY) + book(239, 560, 180, 32, "#C99A6E") + book(231, 528, 190, 32, TICK) + g(owl(c), 327, 496, .62) + open_book(645, 600)
    elif name == "deadline":  # the date is circled, the sand is running
        behind = calendar(c, 215, 130)
        arms = "point"
        front = hourglass(860, 596) + papers(240, 596, 3, 130)
    elif name == "receipts":  # every receipt in its box
        front = (receipt(262, 400, -8) + receipt(350, 412, 6) + box(225, 596, 220, 130) + receipt(842, 486, 12) + receipt(908, 470, -10) + papers(835, 596, 2, 130))
        behind = shelf(c, 880, 290, 220) + box(900, 290, 90, 70) + box(1000, 290, 90, 70)
    elif name == "lock":     # a finished year, locked and put away
        behind = shelf(c, 860, 290, 300) + box(880, 290, 110, 84, True) + box(1010, 290, 110, 84, True)
        front = box(225, 596, 230, 150, True) + key(850, 572, -20)
    elif name == "accountant":  # the owl reads it through
        front = g(owl(c), 356, 596, 1.0) + sheet(196, 446, -8, ticks=3, w=118, h=150) + papers(835, 596, 4, 140)
        behind = shelf(c, 880, 290, 220) + binders(910, 290, (NAVY, "#C99A6E"))
    elif name == "dividend":  # what may be paid out, counted first
        front = coins(262, 590, 5) + coins(346, 590, 3) + coins(430, 590, 1) + sheet(826, 470, 8, ticks=1, rows=2, h=170)
        behind = shelf(c, 880, 290, 220) + binders(910, 290, (TICK, NAVY))
    elif name == "private":  # nothing leaves the room
        win = dict(blind=True)
        front = laptop(c, 222, 596, "shield") + key(850, 572, -20)
        behind = shelf(c, 880, 290, 220) + box(900, 290, 110, 84, True)
    elif name == "download":
        front = laptop(c, 222, 596, "down") + box(832, 596, 150, 100)
    elif name == "filings":  # three envelopes, sent one by one
        front = envelope(214, 506, -8) + envelope(344, 512, 4) + envelope(842, 512, 8, sent=False) + cup(560, 596)
        behind = calendar(c, 890, 50, (2, 1))
    joke = "" if win.get("blind") else magpie(c, 60, 428) if name in ("home", "lock", "accountant") else ""
    return (room(c, **win) + joke + behind + g(squirrel(arms), BX, BY) + desk(c) + front
            + g(paws(-150, 140) if arms == "desk" else paws(140) if arms == "point" else "", BX, BY))


SCENES = ["home", "how", "guide", "deadline", "receipts", "lock", "accountant", "dividend", "private", "download", "filings"]


def svg(inner, w=W, h=H, title=""):
    return f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" width="{w}" height="{h}">{inner}</svg>\n'


# ---- The cut-outs that lead a section, and the mark. -----------------------

def pose(name):
    if name == "papers":
        inner = g(squirrel("hold"), 250, 500) + sheet(160, 268, -6, ticks=2, w=150, h=170)
    elif name == "lock":
        inner = g(squirrel("hold"), 250, 500) + box(150, 440, 190, 120, True)
    else:  # calendar: a small one under the arm
        inner = g(squirrel("hold"), 250, 500) + g(calendar(ROOM["day"], 0, 0, (3, 2)), 150, 290, .62)
    return svg(g(inner, -4, 48, .93), 580, 520)  # a little smaller, so the ear tufts and the tail fit the frame


def mark(big=False):
    """The face in a circle of snow on navy, the ears and the curl of the tail breaking out over the circle.
    At 40 pixels and below (the favicon) the squirrel is drawn larger in the frame."""
    r, cy, s = (430, 560, 1.86) if big else (372, 545, 1.6)
    clip = f'<clipPath id="c"><path d="M0 0H1024V{cy}H{512 + r}A{r} {r} 0 0 1 {512 - r} {cy}H0z"/></clipPath>'
    inner = (el("rect", width=1024, height=1024, rx=200 if big else 230, fill=NAVY) + el("circle", cx=512, cy=cy, r=r, fill="#F5F6F3")
             + clip + '<g clip-path="url(#c)">' + g(squirrel(arms="none", tail="up"), 512 - 62 * s, cy + 318 * s, s) + "</g>")
    return svg(inner, 1024, 1024)


# ---- Backgrounds: plain sky, scenery in the bottom fifth. ------------------

def background(name):
    w, h = 1584, 672
    if name == "night":      # spruces against a navy sky
        sky, far, near = "#1A3256", "#22406A", "#13264A"
        o = [el("rect", width=w, height=h, fill=sky)]
        o += [el("circle", cx=x, cy=y, r=r, fill="#B9C6DE") for x, y, r in ((200, 380, 2.5), (520, 300, 2), (900, 420, 2.5), (1240, 340, 2), (1420, 440, 2.5), (700, 470, 2))]
        o.append(f'<path d="M0 600q200 -60 420 -30t420 -20t420 10t324 -30v142H0z" fill="{far}"/>')
        for i, x in enumerate(range(-20, w, 74)):
            hh = (120, 84, 150, 100, 132, 90)[i % 6]
            o.append(f'<path d="M{x} 672l34 -{hh}l34 {hh}z" fill="{near}"/>')
        return svg("".join(o), w, h)
    if name in ("birch", "birch-dusk"):  # birch trunks on a warm ground
        sky, ground, trunk, mark_, leaf = ("#EBD4AC", "#DDBF8C", "#FBF4E4", "#6B5A48", "#D9A85A") if name == "birch" else ("#271D15", "#1F1711", "#B9AC98", "#3A2E24", "#5A4326")
        o = [el("rect", width=w, height=h, fill=sky), f'<path d="M0 620q400 -40 800 -10t784 -20v82H0z" fill="{ground}"/>']
        for i, x in enumerate((60, 190, 280, 470, 1050, 1190, 1330, 1420, 1520)):
            tw, top = (26, 20, 30, 22)[i % 4], (470, 500, 450, 520)[i % 4]
            o.append(el("ellipse", cx=x + tw / 2, cy=top, rx=70, ry=44, fill=leaf))
            o.append(el("rect", x=x, y=top, width=tw, height=672 - top, fill=trunk))
            o += [el("rect", x=x + (0 if j % 2 else tw - 12), y=top + 30 + j * 38, width=12, height=5, rx=2, fill=mark_) for j in range(4)]
        return svg("".join(o), w, h)
    # the closing band: a fjord at dusk, with a jetty and an islet of spruces
    sky = "#163460"
    o = [el("rect", width=w, height=h, fill=sky),
         '<defs><linearGradient id="d" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#163460"/><stop offset=".55" stop-color="#3C5A8C"/><stop offset=".86" stop-color="#E9A988"/></linearGradient></defs>',
         el("rect", y=300, width=w, height=290, fill="url(#d)"),
         '<path d="M0 470q160 -70 330 -20t300 50t250 70H0z" fill="#7C93B8"/><path d="M1584 450q-180 -60 -340 0t-300 70t-200 50h840z" fill="#5C769F"/>',
         '<path d="M0 520q200 -70 420 -10t340 60H0z" fill="#16284C"/><path d="M1584 500q-220 -60 -420 10t-300 60h720z" fill="#16284C"/>',
         el("rect", y=568, width=w, height=104, fill="#2C4470"),
         '<path d="M700 568h190l60 104H640z" fill="#E9A988" opacity=".35"/>',
         # the islet: a low mound with three spruces, and the jetty running off to the right
         '<path d="M1000 572q30 -30 106 -30t106 30z" fill="#16284C"/>',
         "".join(f'<path d="M{x} 552l{hw} -{hh}l{hw} {hh}z" fill="#16284C"/>' for x, hw, hh in ((1034, 24, 78), (1078, 30, 112), (1136, 22, 66))),
         el("rect", x=1196, y=560, width=388, height=10, rx=4, fill="#16284C"),
         "".join(el("rect", x=x, y=560, width=8, height=30, fill="#16284C") for x in (1250, 1340, 1430, 1520)),
         el("rect", x=1010, y=600, width=180, height=4, rx=2, fill="#3C5A8C") + el("rect", x=420, y=620, width=220, height=4, rx=2, fill="#3C5A8C") + el("rect", x=1250, y=640, width=160, height=4, rx=2, fill="#3C5A8C")]
    return svg("".join(o), w, h)


def flag(which):
    if which == "no":
        return ('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 22 16"><rect width="22" height="16" fill="#BA0C2F"/><path d="M0 8h22M8 0v16" stroke="#fff" stroke-width="4"/>'
                '<path d="M0 8h22M8 0v16" stroke="#00205B" stroke-width="2"/></svg>\n')
    return ('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 22 16"><rect width="22" height="16" fill="#012169"/><path d="M0 0l22 16M22 0L0 16" stroke="#fff" stroke-width="3"/>'
            '<path d="M0 0l22 16M22 0L0 16" stroke="#C8102E" stroke-width="1.2"/><path d="M11 0v16M0 8h22" stroke="#fff" stroke-width="5"/><path d="M11 0v16M0 8h22" stroke="#C8102E" stroke-width="3"/></svg>\n')


def write(name, text):
    with open(os.path.join(OUT, name), "w") as f:
        f.write(text)
    print("drew", name)


if __name__ == "__main__":
    os.makedirs(OUT, exist_ok=True)
    if "--stand-ins" in sys.argv:  # the scenes and cut-outs on the site come from generate.py; these would replace them
        for name in SCENES:
            for when in ("day", "evening"):
                write(f"scene-{name}-{when}.svg", svg(scene(ROOM[when], name)))
        for name in ("papers", "lock", "calendar"):
            write(f"pose-{name}.svg", pose(name))
    write("mark.svg", mark())
    write("favicon.svg", mark(big=True))
    for name in ("night", "birch", "birch-dusk", "fjord"):
        write(f"bg-{name}.svg", background(name))
    write("flag-no.svg", flag("no"))
    write("flag-gb.svg", flag("gb"))
