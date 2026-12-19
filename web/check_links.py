#!/usr/bin/env python3
"""Checks that every internal link, picture and stylesheet in site/ leads somewhere.

    python3 web/check_links.py

Exits with 1 if anything is missing.  External links are listed, not fetched.
"""
import os
import re
import sys

ROOT = os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "site"))
bad, checked, external = [], 0, set()
for folder, _, files in os.walk(ROOT):
    for name in files:
        if not name.endswith((".html", ".css")):
            continue
        path = os.path.join(folder, name)
        text = open(path, encoding="utf-8").read()
        ids = set(re.findall(r'\bid="([^"]+)"', text))
        refs = re.findall(r'\b(?:href|src|srcset)="([^"]+)"', text) if name.endswith(".html") else re.findall(r"url\(([^)]+)\)", text)
        for ref in refs:
            if ref.startswith(("http://", "https://", "mailto:")):
                external.add(ref)
                continue
            if name == "404.html":
                continue
            target, _, frag = ref.partition("#")
            target = target.split("?")[0]
            checked += 1
            if not target:
                if frag and frag not in ids:
                    bad.append((path, ref, "no such id"))
                continue
            full = os.path.normpath(os.path.join(folder, target))
            if not full.startswith(ROOT):
                bad.append((path, ref, "leaves the site"))
            elif os.path.isdir(full):
                if not os.path.exists(os.path.join(full, "index.html")):
                    bad.append((path, ref, "folder without index.html"))
            elif not os.path.exists(full):
                bad.append((path, ref, "missing"))
for path, ref, why in bad:
    print(f"{os.path.relpath(path, ROOT)}: {ref} ({why})")
print(f"{checked} internal links and files checked, {len(bad)} broken, {len(external)} different external links")
if "--external" in sys.argv:
    print("\n".join(sorted(external)))
sys.exit(1 if bad else 0)
