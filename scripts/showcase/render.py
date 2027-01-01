#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""Records plates.html into docs/images/, in light and dark, from the captures of capture.py. The
picture GitHub shows when the repository is shared, social-preview.png, is only dark.

Needs Firefox, Pillow and checkouts of https://github.com/LubrieDev/Design and
https://github.com/LubrieDev/Fluvent, by default next to this one.
Usage: python3 scripts/showcase/render.py [--design PATH] [--fonts PATH] [plate ...]"""
import argparse
import base64
import io
import re
import sys
from pathlib import Path

from PIL import Image

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
OUT = ROOT / "docs" / "images"
PAGE = HERE / "plates.html"
READY = """
return document.fonts.ready
  .then(() => Promise.all([...document.images].map((image) => image.decode().then(() => '', () => image.src))))
  .then((missing) => [...missing, ...['Serif', 'Sans Serif', 'Mono'].map((name) => `Fluvent ${name}`)
    .filter((name) => ![...document.fonts].some((font) => font.family.includes(name) && font.status === 'loaded'))]
    .filter(Boolean));
"""


def main():
    options = argparse.ArgumentParser(description=__doc__)
    options.add_argument("--design", type=Path, default=ROOT.parent / "Design")
    options.add_argument("--fonts", type=Path, default=ROOT.parent / "Fluvent" / "fonts")
    options.add_argument("plates", nargs="*")
    options = options.parse_args()
    sys.path.insert(0, str(options.design / "specimen"))
    sys.dont_write_bytecode = True
    from render import Firefox

    plates = re.findall(r'<section class="plate" data-plate="(\w+)"', PAGE.read_text())
    if unknown := set(options.plates) - set(plates):
        raise SystemExit(f"Unknown: {', '.join(unknown)}. Plates: {', '.join(plates)}")
    with Firefox() as firefox:
        for plate in options.plates or plates:
            for theme in ("dark",) if plate == "social" else ("light", "dark"):
                design = options.design.resolve().as_uri()
                fonts = (options.fonts / "variable").resolve().as_uri()
                firefox.ask("WebDriver:Navigate", url=f"{PAGE.as_uri()}?plate={plate}&theme={theme}&design={design}&fonts={fonts}")
                firefox.run("for (const name of ['Serif', 'Sans Serif', 'Mono']) document.fonts.load(`20px 'Fluvent ${name}'`)")
                if missing := firefox.run(READY):
                    raise SystemExit(f"{plate}: not loaded: {', '.join(missing)}")
                element = firefox.ask("WebDriver:FindElement", using="css selector", value=".plate.on")["value"]
                png = firefox.ask("WebDriver:TakeScreenshot", id=next(iter(element.values())), full=False)["value"]
                file = OUT / ("social-preview.png" if plate == "social" else f"{plate}-{theme}.png")
                Image.open(io.BytesIO(base64.b64decode(png))).convert("RGB").save(file, optimize=True)
                print(f"{file.relative_to(ROOT)}  {file.stat().st_size // 1024} KB", flush=True)


if __name__ == "__main__":
    main()
