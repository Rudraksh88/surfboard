#!/usr/bin/env python3
"""The README's section banners for Surfboard: dark strips with blurred glows
in the app icon's colours (blue, teal, green), rendered from HTML by headless
Chrome so the blur and the installed Mattone and Inter fonts come out exactly.
Needs google-chrome-stable, ImageMagick and the Mattone and Inter fonts. (The
header, docs/media/banners/header.png, is drawn by hand.)

Usage: scripts/readme-banners.py [OUTPUT_DIR]   (default: docs/media/banners)"""
import html
import pathlib
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
OUT = pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else ROOT / "docs/media/banners").resolve()
WORK = ROOT / "build/readme-banners"
WORK.mkdir(parents=True, exist_ok=True)
OUT.mkdir(parents=True, exist_ok=True)
CHROME = "google-chrome-stable"
SCALE = 2  # device pixels per CSS pixel: 1600 CSS px wide -> 3200 px

# The icon's glass, darkest to lightest.
BLUE, TEAL, GREEN, LIME = "18,96,196", "18,160,152", "62,176,64", "170,228,120"

BASE_CSS = """
@font-face { font-family: Wordmark; src: local("Mattone"); }
* { margin: 0; box-sizing: border-box; }
html, body { background: transparent; width: %(w)dpx; height: %(h)dpx; overflow: hidden; }
.banner { position: relative; width: %(w)dpx; height: %(h)dpx; border-radius: %(r)dpx;
  overflow: hidden; background: #030507; }
.glow { position: absolute; border-radius: 50%%; filter: blur(%(blur)dpx); }
.edge { position: absolute; inset: 0; border-radius: %(r)dpx;
  box-shadow: inset 0 0 0 1px rgba(255,255,255,0.07); }
.wordmark { font-family: Mattone, Wordmark; color: transparent;
  background: linear-gradient(180deg, #fff 0%%, rgba(255,255,255,0.35) 100%%);
  -webkit-background-clip: text; background-clip: text; white-space: nowrap; }
.thin { font-family: Inter; font-weight: 300; color: rgba(255,255,255,0.78); white-space: nowrap; }
.caps { font-family: Inter; font-weight: 700; letter-spacing: 0.16em; text-transform: uppercase;
  white-space: nowrap; }
"""


def glow(x, y, w, h, rgb, alpha):
    return (f'<div class="glow" style="left:{x}px;top:{y}px;width:{w}px;height:{h}px;'
            f'background:rgba({rgb},{alpha})"></div>')


def render(name, w, h, r, blur, body):
    page = WORK / f"{name}.html"
    css = BASE_CSS % {"w": w, "h": h, "r": r, "blur": blur}
    page.write_text(f"<!doctype html><meta charset=utf-8><style>{css}</style>"
                    f'<div class="banner">{body}<div class="edge"></div></div>')
    png = WORK / f"{name}.png"
    subprocess.run([CHROME, "--headless=new", "--disable-gpu", "--hide-scrollbars",
                    f"--window-size={w},{h}", f"--force-device-scale-factor={SCALE}",
                    "--default-background-color=00000000", f"--screenshot={png}",
                    page.as_uri()], check=True, capture_output=True)
    out = OUT / f"{name}.webp"
    subprocess.run(["magick", png, "-quality", "88", "-define", "webp:alpha-quality=100",
                    "-define", "webp:method=6", out], check=True)
    return out


SECTIONS = [
    # file name, title, caption, glow colour
    ("what-it-does", "What it does", "the quiver", BLUE),
    ("under-the-hood", "Under the hood", "light as foam", GREEN),
    ("requirements", "Requirements", "check the swell", TEAL),
    ("installing", "Installing", "paddle out", GREEN),
    ("using-it", "Using it", "drop in", BLUE),
    ("updating", "Updating", "the next set", TEAL),
    ("uninstalling", "Uninstalling", "back to the beach", GREEN),
    ("troubleshooting", "When something goes wrong", "wipeout", BLUE),
    ("limitations", "Limitations", "flat days", TEAL),
    ("roadmap", "Roadmap", "on the horizon", BLUE),
    ("contributing", "Contributing", "share the wave", GREEN),
    ("support", "Support", "wax money", TEAL),
    ("license", "License", "beach rules", BLUE),
]


def section(name, title, caption, rgb):
    w, h = 1600, 96
    glows = (glow(-120, 10, 560, 150, rgb, 0.5) + glow(980, -40, 520, 150, rgb, 0.22)
             + glow(1260, 40, 420, 130, LIME if rgb != GREEN else TEAL, 0.12))
    # The caption is lowercase: its line box centres on the banner, but its
    # body (the x-height) sat 2 px below the middle, so it is lifted to where
    # the title's capitals are centred.
    body = glows + f"""
<div class="wordmark" style="position:absolute;left:40px;top:50%;transform:translateY(-46%);font-size:38px;line-height:1">{html.escape(title.upper())}</div>
<div class="thin" style="position:absolute;right:42px;top:50%;transform:translateY(calc(-50% - 2px));font-size:24px;font-style:italic">{html.escape(caption)}</div>
"""
    return render(f"section-{name}", w, h, 20, 34, body)


if __name__ == "__main__":
    for entry in SECTIONS:
        print(section(*entry))
