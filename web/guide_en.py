"""«How to keep the books of a holding company»: the guide in English, one chapter per page.

The same chapters as guide.py, translated, in the same order.  The first argument of chapter() is
the chapter's Norwegian slug: it is the key that makes a chapter and its translation twins (the
English address comes from build.GUIDE_EN).  Link to another chapter with c("<norwegian slug>", text).
The laws are Norwegian: their names and every quotation from them («…») stay in Norwegian, with the
English around them saying what they mean.
"""
import guide
from build import LOOKED_UP_EN, META, NAME, SLUG, a, closing, e, ge, limits_line, page_head, scene, shot, table, url
from guide import box, law

CH = []


def chapter(slug, short, title, desc, lede, body, does=(), ask=(), laws=(), pic=""):
    CH.append(dict(slug=slug, short=short, title=title, desc=desc, lede=lede, body=body, does=does, ask=ask, laws=laws, pic=pic))


def c(slug, text):
    return ge(slug, text)


# The chapters go here, translated from guide.py in the same order.


def index():
    return page_head("How to keep the books of a holding company", "", "guide", "") + closing("en")


META[("en", "guide")] = ("How to keep the books of a holding company yourself: a guide in 16 chapters", "", "How to keep the books of a holding company")


def build():
    return guide.build(CH, "en", index)
