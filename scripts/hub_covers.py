#!/usr/bin/env python3
"""52in1's three screenshots of Shardfall (AI Hub Catalogue v1, docs/AI_HUB.md): the finished page
in headless Chromium, outside a session, in its own language, with nothing over it that isn't the
game's, as the hub wants them: 1920 x 1440, a baseline JPEG at quality 90. (A window of that size:
the UI grows with it. Chromium's emulated device scale would draw at half the size and stretch.)

usage: python3 -P scripts/hub_covers.py PAGE.html OUT_DIR [--soft]   (-P, not -I: Playwright is a user package)

0.jpg: the title over the plaza. 1.jpg, 2.jpg: play (the swarm, the
town). It plays with keys and mouse as a player would, and leaves OUT_DIR/more/ with the other
moments it took of each, to pick a better one from. --soft draws with SwiftShader, without a GPU:
a frame takes about a second, so every wait is ten times as long.
"""
import pathlib
import shutil
import sys

from playwright.sync_api import sync_playwright

GPU = ["--enable-unsafe-webgpu", "--ignore-gpu-blocklist", "--enable-features=Vulkan", "--use-angle=vulkan"]
SOFT = ["--enable-unsafe-webgpu", "--enable-features=Vulkan", "--use-vulkan=swiftshader", "--use-angle=swiftshader"]
JPEG = {"type": "jpeg", "quality": 90, "timeout": 180000}


def play(browser, url, slow, moves, out, pick):
    """Opens the page and makes the moves: (keys held, mouse, buttons, seconds), a picture after each."""
    ctx = browser.new_context(viewport={"width": 1920, "height": 1440})
    p = ctx.new_page()
    errors = []
    p.on("pageerror", lambda e: errors.append(str(e)))
    p.on("console", lambda m: errors.append(m.text) if m.type == "error" else None)
    p.goto(url)
    p.wait_for_selector("canvas", timeout=120000)
    more = out.parent / "more"
    more.mkdir(exist_ok=True)
    for n, (keys, mouse, button, seconds) in enumerate(moves):
        if mouse:
            p.mouse.move(mouse[0] * 2, mouse[1] * 2)
        for k in keys:
            p.keyboard.down(k)
        if button:
            p.mouse.down(button=button)
        p.wait_for_timeout(seconds * 1000 * slow)
        shot = more / f"{out.stem}-{n:02}.jpg"
        p.screenshot(path=str(shot), **JPEG)
        if n == pick:
            shutil.copyfile(shot, out)
        if button:
            p.mouse.up(button=button)
        for k in keys:
            p.keyboard.up(k)
    print(f"{out.name}{' (console: ' + '; '.join(errors[:3]) + ')' if errors else ''}", flush=True)
    ctx.close()


def fight(first, keys):
    """After `first` seconds, a skill every third of a second, the mouse on the foes around."""
    at = [(600, 290), (430, 300), (520, 260), (420, 380), (580, 400), (480, 250), (640, 330), (400, 330)]
    casts = [((k,), at[n % len(at)], "left" if n % 2 else "right", 0.33) for n, k in enumerate(keys)]
    return [((), (560, 300), None, first)] + casts


KEYS = ["KeyR", "KeyQ", "KeyE", "KeyF", "KeyQ", "KeyR", "KeyE", "KeyQ"]


def main():
    args = [a for a in sys.argv[1:] if a != "--soft"]
    soft = len(args) < len(sys.argv) - 1
    if len(args) != 2:
        sys.exit(__doc__)
    page, out = pathlib.Path(args[0]).resolve(), pathlib.Path(args[1]).resolve()
    out.mkdir(parents=True, exist_ok=True)
    slow = 10 if soft else 1
    with sync_playwright() as pw:
        browser = pw.chromium.launch(args=SOFT if soft else GPU)
        play(browser, page.as_uri(), slow, [((), None, None, 5)], out / "0.jpg", 0)
        play(browser, page.as_uri() + "?scene=trial/swarm&seed=3", slow, fight(3, KEYS), out / "1.jpg", 0)
        walk = [((), None, None, 3)] + [((k,), None, None, t) for k, t in [("KeyW", 1.2), ("KeyA", 0.7), ("KeyW", 0.8), ("KeyD", 0.6)]]
        play(browser, page.as_uri() + "?scene=town&seed=5", slow, walk, out / "2.jpg", 3)
        browser.close()


if __name__ == "__main__":
    main()
