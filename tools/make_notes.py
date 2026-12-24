#!/usr/bin/env python3
"""PATCH_NOTES.md as launcher/notes.json, for the launcher and the patch notes page.

    python3 tools/make_notes.py
"""
import json
import pathlib
import re

ROOT = pathlib.Path(__file__).resolve().parent.parent
text = (ROOT / "PATCH_NOTES.md").read_text(encoding="utf-8")
notes = []
for part in re.split(r"^### ", text, flags=re.M)[1:]:
    head, _, body = part.partition("\n")
    # "24 Dec: a country to drive across, demo build 30"
    when, _, title = head.strip().partition(": ")
    build = re.search(r",? *demo build ([\d.]+)", title)
    name = title.replace(build.group(0), "") if build else title
    sections = []
    for line in body.splitlines():
        line = line.strip()
        if re.fullmatch(r"\*\*[^*]+\*\*", line):
            sections.append({"name": line.strip("*"), "items": []})
        elif line and line != "---" and not line.startswith("Screenshots:"):
            if not sections:
                sections.append({"name": "", "items": []})
            sections[-1]["items"].append(line.removeprefix("- "))
    notes.append({"build": build.group(1) if build else "", "date": when, "title": name[:1].upper() + name[1:], "sections": [x for x in sections if x["items"]]})
out = ROOT / "launcher" / "notes.json"
out.write_text(json.dumps(notes, ensure_ascii=False, separators=(",", ":")), encoding="utf-8")
print(f"{len(notes)} builds, {out.stat().st_size // 1024} KB")
