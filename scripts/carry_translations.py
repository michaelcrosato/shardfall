#!/usr/bin/env python3
"""Carries a page's translations over to its next build (AI Hub Languages v1, docs/LANGUAGES.md).

usage: python3 -I scripts/carry_translations.py OLD.html NEW.html [--missing OUT.json]

Every line of OLD's game-translations block whose English is still the same in NEW's game-lines
goes into NEW, right after its game-lines block, over any translations NEW has already; what
changed or went away is left behind. Prints how many of NEW's lines each language has, and with
--missing writes the lines still to translate: {language: {id: English}}.
"""
import json
import pathlib
import re
import sys


def block(page, name):
    m = re.search(rf'<script type="application/json" id="{name}">(.*?)</script>\n?', page, re.S)
    return (json.loads(m[1]), m) if m else (None, None)


def main():
    args = sys.argv[1:]
    out = None
    if "--missing" in args:
        i = args.index("--missing")
        out = pathlib.Path(args[i + 1])
        del args[i : i + 2]
    if len(args) != 2:
        sys.exit(__doc__)
    old, new = (pathlib.Path(a).read_text(encoding="utf-8") for a in args)
    was, _ = block(old, "game-lines")
    carried, _ = block(old, "game-translations")
    book, at = block(new, "game-lines")
    here, there = block(new, "game-translations")
    if not (was and carried and book):
        sys.exit("carry_translations: OLD needs game-lines and game-translations, NEW needs game-lines")
    same = {k for k, v in book["lines"].items() if was["lines"].get(k) == v}
    wanted = [k for k in book["lines"] if not k.startswith("dev.")]
    result, missing = {}, {}
    for code, t in carried.items():
        t = dict(t, lines={k: v for k, v in t["lines"].items() if k in same})
        if here and code in here:
            t["lines"].update(here[code]["lines"])
        result[code] = t
        missing[code] = {k: book["lines"][k] for k in wanted if k not in t["lines"]}
        print(f"{code}: {len(wanted) - len(missing[code])} of {len(wanted)} lines")
    for code, t in (here or {}).items():
        result.setdefault(code, t)
    if there:
        new = new[: there.start()] + new[there.end() :]
        _, at = block(new, "game-lines")
    text = json.dumps(result, ensure_ascii=False, separators=(",", ":")).replace("<", "\\u003c")
    new = new[: at.end()] + f'<script type="application/json" id="game-translations">\n{text}\n</script>\n' + new[at.end() :]
    pathlib.Path(args[1]).write_text(new, encoding="utf-8")
    if out:
        out.write_text(json.dumps(missing, ensure_ascii=False, indent=1), encoding="utf-8")


if __name__ == "__main__":
    main()
