#!/usr/bin/env python3
"""52in1's three screenshots of Shardfall (AI Hub Catalogue v1, docs/AI_HUB.md), in its own language, with
nothing over them that isn't the game's, as the hub wants them: 1920 x 1440, baseline JPEGs at quality 90.

usage: python3 -P scripts/hub_covers.py PAGE.html OUT_DIR [--pav PATH] [--soft]   (-P, not -I: Playwright is a user package)

0.jpg: the title over the plaza, from the finished page in headless Chromium (a window of that size: the
UI grows with it). 1.jpg, 2.jpg: two guardians' fights as the bot plays them, drawn by `pav ui image=true` with the
page's own renderer and UI: the same fight every time, so the moment can be picked (FIGHTS, `pick`). A change of the
game's numbers changes the fight: look at OUT_DIR/more/ (a picture every half second or so) and pick anew.
--pav: the tool (target/release/pav). --soft draws the page with SwiftShader, without a GPU.
"""
import json
import pathlib
import shutil
import subprocess
import sys

from PIL import Image
from playwright.sync_api import sync_playwright

GPU = ["--enable-unsafe-webgpu", "--ignore-gpu-blocklist", "--enable-features=Vulkan", "--use-angle=vulkan"]
SOFT = ["--enable-unsafe-webgpu", "--enable-features=Vulkan", "--use-vulkan=swiftshader", "--use-angle=swiftshader"]
ROOT = pathlib.Path(__file__).resolve().parent.parent
# What sets each fight up, seconds of play between two pictures, which of them, and how many to take.
FIGHTS = {
    "1.jpg": (
        ["load scene=town seed=2", "hero character=ysolde", "hero level=12", "go place=level depth=4",
         "goto_feature kind=exit offset=[0,0,8]", "autoplay seconds=1"],
        0.5, 12, 16,
    ),
    "2.jpg": (
        ["load scene=town seed=7", "hero character=kestrel", "hero level=16", "go place=level depth=7",
         "goto_feature kind=exit offset=[0,0,9]", "autoplay seconds=1.5"],
        0.6, 13, 17,
    ),
}


def title(page, out, soft):
    with sync_playwright() as pw:
        browser = pw.chromium.launch(args=SOFT if soft else GPU)
        p = browser.new_context(viewport={"width": 1920, "height": 1440}).new_page()
        errors = []
        p.on("pageerror", lambda e: errors.append(str(e)))
        p.on("console", lambda m: errors.append(m.text) if m.type == "error" else None)
        p.goto(page.as_uri())
        p.wait_for_selector("canvas", timeout=120000)
        p.wait_for_timeout(50000 if soft else 5000)
        p.screenshot(path=str(out), type="jpeg", quality=90, timeout=180000)
        browser.close()
    print(f"{out.name}{' (console: ' + '; '.join(errors[:3]) + ')' if errors else ''}", flush=True)


def fight(pav, out, setup, every, pick, count):
    more = out.parent / "more"
    more.mkdir(exist_ok=True)
    tool = subprocess.Popen([str(pav), "repl"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, bufsize=1, cwd=ROOT)

    def call(line):
        tool.stdin.write(line + "\n")
        reply = json.loads(tool.stdout.readline())
        if "error" in reply:
            sys.exit(f"hub_covers.py: {line}: {reply['error']}")

    for line in setup:
        call(line)
    for n in range(count):
        call(f"autoplay seconds={every}")
        shot = more / f"{out.stem}-{n:02}.png"
        call(f"ui device=mouse width=1920 height=1440 image=true out={shot}")
        with Image.open(shot) as im:
            im.convert("RGB").save(shot.with_suffix(".jpg"), quality=90, progressive=False)
        shot.unlink()
    tool.stdin.close()
    tool.wait()
    shutil.copyfile(more / f"{out.stem}-{pick:02}.jpg", out)
    print(f"{out.name} (number {pick} of {count} in more/)", flush=True)


def main():
    args, soft, pav = [], False, ROOT / "target/release/pav"
    rest = iter(sys.argv[1:])
    for a in rest:
        if a == "--soft":
            soft = True
        elif a == "--pav":
            pav = pathlib.Path(next(rest)).resolve()
        else:
            args.append(pathlib.Path(a).resolve())
    if len(args) != 2 or not pav.exists():
        sys.exit(__doc__ + ("" if pav.exists() else f"\n{pav}: build it: cargo build --release -p pav_tools --bin pav"))
    page, out = args
    out.mkdir(parents=True, exist_ok=True)
    title(page, out / "0.jpg", soft)
    for name, how in FIGHTS.items():
        fight(pav, out / name, *how)


if __name__ == "__main__":
    main()
