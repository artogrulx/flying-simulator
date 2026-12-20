#!/usr/bin/env python3
"""Join the source files in src/ into one page.

Run from the repository root:

    python3 tools/build.py
        writes public/index.html, the site.

    python3 tools/build.py --chat https://your-chat-server.onrender.com --out PATH
        writes one standalone page for the messaging app's games/ folder: the same game plus a group chat
        for the "FLYING gamer" group on that chat server. three.js then comes from this site on Render
        (the public CDNs are a fallback), because the page runs from a saved file, not from this site.
"""
import argparse
import json
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SRC = ROOT / "src"
OUT = ROOT / "public" / "index.html"
SITE = "https://flying-simulator.onrender.com"
PARTS = [
    "01-core.js", "02-airports.js", "03-terrain.js", "03b-osm.js", "04-scene.js", "05-airports3d.js", "05b-real3d.js", "06-aircraft.js",
    "07-physics.js", "08-input.js", "09-systems.js", "10-instruments.js", "11-game.js", "12-ui.js",
]
CHAT_PARTS = ["13-chat.js"]
LOCAL_THREE = "'./vendor/three.module.min.js'"
LOCAL_TILES = "'./vendor/tiles3d-0.3.46.module.js'"
LOCAL_DRACO = "'./vendor/draco/'"


def read(name, check=True):
    text = (SRC / name).read_text(encoding="utf-8")
    if check and "</script" in text.lower():
        raise SystemExit(f"{name} contains </script, which would end the page's script early")
    return text


def swap(text, old, new, where):
    if text.count(old) != 1:
        raise SystemExit(f"{where} must contain {old} exactly once")
    return text.replace(old, new)


def chat_server(url):
    url = url.rstrip("/")
    if not re.fullmatch(r"https://[a-z0-9.-]+(:\d+)?", url) and not re.fullmatch(r"http://(localhost|127\.0\.0\.1)(:\d+)?", url):
        raise SystemExit("--chat needs the chat server's address, like https://name.onrender.com")
    if "github" in url:
        raise SystemExit("the chat server cannot be on GitHub")
    return url


def render(chat=None):
    """The finished page as text. With chat (the chat server's address), the messaging app's copy."""
    page = read("page.html", check=False)
    parts = PARTS + (CHAT_PARTS if chat else [])
    main = "\n".join(f"// ---- {name} ----\n{read(name)}" for name in parts)
    style = read("style.css")
    if chat:
        main = swap(main, LOCAL_THREE, json.dumps(SITE + "/vendor/three.module.min.js").replace('"', "'"), "01-core.js")
        main = swap(main, LOCAL_TILES, json.dumps(SITE + "/vendor/tiles3d-0.3.46.module.js").replace('"', "'"), "05b-real3d.js")
        main = swap(main, LOCAL_DRACO, json.dumps(SITE + "/vendor/draco/").replace('"', "'"), "05b-real3d.js")
        main = swap(main, "/*CHAT_SERVER*/''", json.dumps(chat), "13-chat.js")
        style += "\n" + read("chat.css")
    for key, value in (("/*STYLE*/", style), ("/*AIRPORTS*/", read("airports.txt").strip()),
                       ("/*PSHID*/", read("pshid.js")), ("/*MAIN*/", main)):
        page = swap(page, key, value, "page.html")
    return page


def build(out=OUT, chat=None):
    out = Path(out)
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(render(chat), encoding="utf-8")
    return out


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--chat", metavar="URL", help="make the messaging app's copy, with a group chat on this server")
    parser.add_argument("--out", metavar="PATH", help="where to write it (needed with --chat)")
    args = parser.parse_args()
    if args.chat and not args.out:
        parser.error("--chat needs --out, for example ../messaging-app/games/flying-simulator.html")
    out = build(args.out or OUT, chat_server(args.chat) if args.chat else None)
    print(f"wrote {out} ({out.stat().st_size // 1024} KB)")
