#!/usr/bin/env python3
"""Join the source files in src/ into one page: public/index.html.

Run from the repository root:  python3 tools/build.py
"""
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SRC = ROOT / "src"
OUT = ROOT / "public" / "index.html"
PARTS = [
    "01-core.js", "02-airports.js", "03-terrain.js", "04-scene.js", "05-airports3d.js", "06-aircraft.js",
    "07-physics.js", "08-input.js", "09-systems.js", "10-instruments.js", "11-game.js", "12-ui.js",
]


def read(name, check=True):
    text = (SRC / name).read_text(encoding="utf-8")
    if check and "</script" in text.lower():
        raise SystemExit(f"{name} contains </script, which would end the page's script early")
    return text


def render():
    """The finished page as text."""
    page = read("page.html", check=False)
    main = "\n".join(f"// ---- {name} ----\n{read(name)}" for name in PARTS)
    for key, value in (("/*STYLE*/", read("style.css")), ("/*AIRPORTS*/", read("airports.txt").strip()),
                       ("/*PSHID*/", read("pshid.js")), ("/*MAIN*/", main)):
        if page.count(key) != 1:
            raise SystemExit(f"page.html must contain {key} exactly once")
        page = page.replace(key, value)
    return page


def build():
    OUT.parent.mkdir(exist_ok=True)
    OUT.write_text(render(), encoding="utf-8")
    return OUT


if __name__ == "__main__":
    out = build()
    print(f"wrote {out.relative_to(ROOT)} ({out.stat().st_size // 1024} KB)")
