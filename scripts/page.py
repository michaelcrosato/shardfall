#!/usr/bin/env python3
"""Opens a page (scripts/build-web.sh --single-file) in headless Chromium, plays it and says what happened.

usage: python3 -P scripts/page.py PAGE.html [STEP ...] [--phone] [--size 1280x720] [--query '?seed=3']
                                  [--out DIR] [--soft]        (-P, not -I: Playwright is a user package)

It runs on the graphics card at full speed, as a player's browser does (without one, or with --soft, on
SwiftShader, coarser and slower). Steps run in order; places are in the page's pixels, the ones `read` gives:
  wait=S            seconds
  click=X,Y         the mouse            move=X,Y   only moves it
  tap=X,Y           a finger             drag=X,Y,X2,Y2[,S]   a finger slides, over S seconds (0.3)
  key=KeyD[:S]      a key by its code, held S seconds (0.1); Space, ArrowLeft, Escape...
  pad=Cross[:S]     a controller's button: Cross Circle Square Triangle L1 R1 L2 R2 Create Options
                    L3 R3 Up Down Left Right; several at once with +
  stick=X,Y[:S]     its left stick, right and down (look=X,Y[:S] the right one), held S seconds (0.5)
  say=TEXT          clicks the words TEXT on the screen (taps them, with --phone)
  bot=S             the game's own bot plays S seconds of it in a moment (a later wave, the end), then goes on
  read              the words on the screen, with their places
  shot[=NAME]       a picture (NAME.jpg: a JPEG small enough for 52in1, which wants 640x480: --size 640x480)
  fps               two seconds' frame rate
  js=CODE           anything else, in the page
With no steps: wait=3 read shot fps.

Answers one JSON object: what each step gave, pictures as paths, the first frame's time, errors and
warnings of the console, and requests to the network (a page of one file makes none). Exits 1 when the
page never drew, or an error was logged.

  python3 -P scripts/page.py out/mygame.html wait=2 key=KeyD:1 click=640,360 read shot=after fps
  python3 -P scripts/page.py out/mygame.html --phone wait=2 tap=420,200 shot
"""
import argparse
import json
import os
import pathlib
import sys
import time

try:
    from playwright.sync_api import TimeoutError as Late
    from playwright.sync_api import sync_playwright
except ModuleNotFoundError:
    # A checkout's own Python may have it (.env.sh), sourced or not, and so may the checkout this is a worktree of.
    here = pathlib.Path(__file__).resolve().parent.parent
    git = here / ".git"
    main = pathlib.Path(git.read_text().split(": ", 1)[1].strip()).parents[2] if git.is_file() else here
    own = next((p for p in (d / ".cache/setup/venv/bin/python3" for d in (here, main)) if p.exists()), None)
    if own and pathlib.Path(sys.prefix) != own.parent.parent:
        os.execv(own, [str(own), "-P", *sys.argv])
    sys.exit("page.py needs Playwright and its Chromium:\n"
             "  python3 -m pip install --user playwright && python3 -m playwright install chromium")

ANY = ["--enable-unsafe-webgpu", "--ignore-gpu-blocklist", "--autoplay-policy=no-user-gesture-required"]
CARD = [*ANY, "--enable-features=Vulkan", "--use-angle=vulkan"]
SOFT = [*ANY, "--enable-features=Vulkan", "--use-vulkan=swiftshader", "--use-webgpu-adapter=swiftshader", "--use-angle=swiftshader"]

PAD = ["Cross", "Circle", "Square", "Triangle", "L1", "R1", "L2", "R2", "Create", "Options", "L3", "R3", "Up", "Down", "Left", "Right"]

# Counts frames from the first on, and stands in for a controller once a step uses one.
WATCH = """
(() => {
  const w = window.__page = { frames: 0, first: 0, pad: null };
  if (window.GPUCanvasContext) {
    const get = GPUCanvasContext.prototype.getCurrentTexture;
    GPUCanvasContext.prototype.getCurrentTexture = function () {
      if (!w.frames++) w.first = performance.now();
      return get.call(this);
    };
  }
  w.plug = () => {
    w.pad = { buttons: new Array(17).fill(0), axes: [0, 0, 0, 0] };
    const pad = () => ({
      id: 'Wireless Controller (STANDARD GAMEPAD Vendor: 054c Product: 0ce6)', index: 0, connected: true,
      mapping: 'standard', timestamp: performance.now(), axes: [...w.pad.axes],
      buttons: w.pad.buttons.map((v) => ({ pressed: v > 0.5, touched: v > 0, value: v })),
    });
    Object.defineProperty(navigator, 'getGamepads', { configurable: true, value: () => [pad(), null, null, null] });
    const e = new Event('gamepadconnected');
    e.gamepad = pad();
    dispatchEvent(e);
  };
})();
"""


def numbers(text, least, most):
    values = [float(v) for v in text.split(",")]
    if not least <= len(values) <= most:
        sys.exit(f"page.py: {text!r} should be {least} to {most} numbers")
    return values


def held(text, usual):
    """`NAME:S` -> name, seconds."""
    name, _, seconds = text.partition(":")
    return name, float(seconds) if seconds else usual


class Page:
    def __init__(self, page, phone, out):
        self.page, self.phone, self.out, self.plugged, self.shots = page, phone, out, False, 0
        self.touch = page.context.new_cdp_session(page) if phone else None

    def finger(self, kind, points):
        self.touch.send("Input.dispatchTouchEvent", {"type": kind, "touchPoints": [{"x": x, "y": y} for x, y in points]})

    def tap(self, x, y):
        self.finger("touchStart", [(x, y)])
        time.sleep(0.06)
        self.finger("touchEnd", [])

    def press(self, x, y):
        if self.phone:
            self.tap(x, y)
        else:
            self.page.mouse.move(x, y)
            time.sleep(0.05)
            self.page.mouse.click(x, y, delay=60)

    def pad(self, set_, unset, seconds):
        if not self.plugged:
            self.page.evaluate("__page.plug()")
            self.plugged = True
            time.sleep(0.3)
        self.page.evaluate(set_)
        time.sleep(seconds)
        self.page.evaluate(unset)
        time.sleep(0.05)

    def read(self):
        return self.page.evaluate("shardfallHub.read()")

    def step(self, name, value):
        if name == "wait":
            time.sleep(float(value))
        elif name == "click":
            x, y = numbers(value, 2, 2)
            self.page.mouse.move(x, y)
            time.sleep(0.05)
            self.page.mouse.click(x, y, delay=60)
        elif name == "move":
            self.page.mouse.move(*numbers(value, 2, 2))
        elif name in ("tap", "drag") and not self.phone:
            sys.exit(f"page.py: {name}= needs --phone")
        elif name == "tap":
            self.tap(*numbers(value, 2, 2))
        elif name == "drag":
            x, y, x2, y2, *rest = numbers(value, 4, 5)
            seconds, n = (rest or [0.3])[0], 12
            self.finger("touchStart", [(x, y)])
            for k in range(1, n + 1):
                time.sleep(seconds / n)
                self.finger("touchMove", [(x + (x2 - x) * k / n, y + (y2 - y) * k / n)])
            self.finger("touchEnd", [])
        elif name == "key":
            key, seconds = held(value, 0.1)
            self.page.keyboard.press(key, delay=seconds * 1000)
        elif name == "pad":
            buttons, seconds = held(value, 0.1)
            unknown = [b for b in buttons.split("+") if b not in PAD]
            if unknown:
                sys.exit(f"page.py: no button {unknown[0]!r} (there are {', '.join(PAD)})")
            ids = [PAD.index(b) for b in buttons.split("+")]
            self.pad(f"{ids}.forEach((b) => __page.pad.buttons[b] = 1)", f"{ids}.forEach((b) => __page.pad.buttons[b] = 0)", seconds)
        elif name in ("stick", "look"):
            where, seconds = held(value, 0.5)
            x, y = numbers(where, 2, 2)
            a = 0 if name == "stick" else 2
            self.pad(f"__page.pad.axes.splice({a}, 2, {x}, {y})", f"__page.pad.axes.splice({a}, 2, 0, 0)", seconds)
        elif name == "say":
            words = self.read()
            found = [w for w in words if w["text"].strip().lower() == value.lower()] or [w for w in words if value.lower() in w["text"].lower()]
            if not found:
                return {"error": f"no words {value!r} on the screen", "words": [w["text"] for w in words]}
            x, y = found[0]["at"]
            self.press(x + 6, y + 8)
            return {"at": [x, y]}
        elif name == "bot":
            return self.page.evaluate(f"shardfallHub.play({float(value)})")
        elif name == "read":
            return [[w["text"], *map(int, w["at"])] for w in self.read()]
        elif name == "shot":
            self.shots += 1
            jpeg = str(value or "").endswith(".jpg")
            path = self.out / (value if jpeg else f"{value or self.shots}.png")
            # (Its covers are 300 KB at most.)
            for quality in (88, 75, 60, 45) if jpeg else (None,):
                self.page.screenshot(path=str(path), **({"type": "jpeg", "quality": quality} if jpeg else {}))
                if not jpeg or path.stat().st_size <= 300_000:
                    break
            return str(path)
        elif name == "fps":
            a = self.page.evaluate("[__page.frames, performance.now()]")
            time.sleep(2)
            b = self.page.evaluate("[__page.frames, performance.now()]")
            return round((b[0] - a[0]) / (b[1] - a[1]) * 1000, 1)
        elif name == "js":
            return self.page.evaluate(value)
        else:
            sys.exit(f"page.py: no step {name!r} (see --help)")
        return None


def play(a, steps, flags):
    out = {"page": str(a.page)}
    errors, asked = [], []
    w, h = map(int, (a.size or ("844x390" if a.phone else "1280x720")).split("x"))
    with sync_playwright() as pw:
        browser = pw.chromium.launch(args=flags)
        touch = {"is_mobile": True, "has_touch": True, "device_scale_factor": 1} if a.phone else {}
        page = browser.new_context(viewport={"width": w, "height": h}, **touch).new_page()
        page.on("console", lambda m: m.type in ("error", "warning") and errors.append(f"{m.type}: {m.text[:400]}"))
        page.on("pageerror", lambda e: errors.append(f"error: {str(e)[:400]}"))
        page.on("request", lambda r: r.url.startswith(("http", "ws")) and asked.append(r.url[:200]))
        page.add_init_script(WATCH)
        page.goto(a.page.resolve().as_uri() + a.query, wait_until="commit")
        try:
            page.wait_for_function("__page.frames > 0", timeout=90_000, polling=50)
        except Late:
            browser.close()
            return {**out, "error": "the page never drew a frame", "log": errors}
        out["first_frame_s"] = round(page.evaluate("__page.first") / 1000, 2)
        doing = Page(page, a.phone, a.out)
        said = []
        for step in steps:
            name, _, value = step.partition("=")
            answer = doing.step(name, value)
            if answer is not None:
                said.append({step: answer})
        out["steps"] = said
        browser.close()
    return {**out, "log": errors, "network": asked}


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("page", type=pathlib.Path)
    ap.add_argument("steps", nargs="*")
    ap.add_argument("--phone", action="store_true", help="a phone held sideways (844x390), with touch")
    ap.add_argument("--size", help="WxH")
    ap.add_argument("--query", default="", help="added to the address")
    ap.add_argument("--out", type=pathlib.Path, default=pathlib.Path("out/page"), help="where pictures go (out/page)")
    ap.add_argument("--soft", action="store_true", help="draw without a graphics card")
    a = ap.parse_args()
    if not a.page.is_file():
        sys.exit(f"page.py: no page {a.page} (scripts/build-web.sh --single-file --out {a.page})")
    a.out.mkdir(parents=True, exist_ok=True)
    steps = a.steps or ["wait=3", "read", "shot", "fps"]
    result = play(a, steps, SOFT if a.soft else CARD)
    if "error" in result and not a.soft and not any("FAIL" in e or "TOML" in e for e in result["log"]):
        # No graphics card here (or none the browser can use), rather than a game that can't start.
        result = {**play(a, steps, SOFT), "drawn": "without a graphics card: slowly"}
    print(json.dumps(result, ensure_ascii=False))
    sys.exit("error" in result or any(e.startswith("error") for e in result["log"]))


main()
