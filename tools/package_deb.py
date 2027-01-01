#!/usr/bin/env python3
"""Builds the Debian/Ubuntu package (.deb) of the native game.

    python3 tools/package_deb.py --build       # compile the Linux program (an old glibc, so it runs on old systems too) into deb/prebuilt/
    python3 tools/package_deb.py               # make deb/output/flying-simulator_VERSION_amd64.deb from deb/prebuilt/
    python3 tools/package_deb.py --lint        # ... and run lintian on it (if installed)
    python3 tools/package_deb.py --publish     # ... and copy it to public/downloads/linux/ with a latest.json (served by the Render site)

What is in the package: the program in /usr/games, a menu entry (.desktop file), icons from 16 to 256 pixels, AppStream data with the long
description and the screenshots (shown by software centres), a man page, the copyright file, a changelog, the readme, and the list of
the libraries inside the program with their licences. The program has no built-in updater in this version: a newer .deb is installed
over the old one. The screenshots in the AppStream data are loaded from the Render site (public/store/), not from GitHub.

--build needs `pip install ziglang` and `cargo install cargo-zigbuild`. Making the .deb needs only dpkg-deb.
"""
import argparse, textwrap, datetime, email.utils, gzip, hashlib, io, json, os, re, shutil, subprocess, sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
NATIVE = os.path.join(ROOT, "native")
DEB = os.path.join(ROOT, "deb")
PUBLIC = os.path.join(ROOT, "public", "downloads", "linux")
PKG = "flying-simulator"
APPSTREAM_ID = "io.github.artogrulx.FlyingSimulator"
MAINTAINER = "Flying Simulator <noreply@flying-simulator.invalid>"
HOMEPAGE = "https://flying-simulator.onrender.com"
TARGET, GLIBC, TARGET_DIR = "x86_64-unknown-linux-gnu", "2.31", "target-deb-linux"
# the program needs symbols of glibc up to 2.30 (it is linked against 2.31 headers, which asks for nothing newer)
DEPENDS = "libc6 (>= 2.30), libudev1, libvulkan1, libxkbcommon0, libx11-6 | libwayland-client0"
RECOMMENDS = "mesa-vulkan-drivers | nvidia-vulkan-icd, libpulse0 | pipewire-pulse, libxcursor1, libxi6, libxkbcommon-x11-0, libegl1"
RELEASE_DATE = datetime.datetime(2027, 1, 1, 3, 0, tzinfo=datetime.timezone.utc)

SYNOPSIS = "fly anywhere on Earth over real satellite photos"
LONG_DESCRIPTION = """Flying Simulator is a 3D flight game. It starts at one of more than 4,000
real airports and draws the real world under the plane: satellite photos
for the ground and real heights for the mountains.
.
Four aircraft that feel different: a light trainer, a quick aerobatic
plane, a business jet and an airliner. A pilot career with 26 missions,
ranks and 30 achievements, a daily challenge, free flight, rings, races
and landings. Roads, buildings and forests, nine kinds of weather, a map,
a replay and a photo mode. Keyboard, mouse or game controller (the menus
work with only a controller).
.
There are no sound files: the engines, wind, tyres and warnings are made
by the program while you fly.
.
The pictures and heights are loaded from the internet while you play, so
an internet connection is needed. A graphics driver with Vulkan support
is needed too. This is a game, not a trainer."""

CHANGELOG = [
    ("0.3.0", datetime.datetime(2027, 1, 1, 3, 0, tzinfo=datetime.timezone.utc), [
        "A pilot career: 26 missions, nine ranks, 30 achievements, a daily challenge and a logbook.",
        "New ways to play: rings, and races against three computer pilots.",
        "The ground has roads, buildings, trees and forests from the real map, and the airports have taxiways, hangars, towers, signs and windsocks.",
        "Textures everywhere: ground, water, runways, buildings, 19 paint schemes and a cockpit with working instruments.",
        "Nine kinds of weather with rain, snow, fog, dust and lightning, or the real weather of today.",
        "A map, a photo mode, a replay, a radio tower, checklists, fuel and failures. The autopilot flies to your destination and lines up with the runway.",
        "New menus and a new flight display.",
        "Fixed: Medium graphics could stop the game at the start on some graphics cards, and some runways at very wide airports were hidden under the ground.",
    ]),
    ("0.2.1", datetime.datetime(2026, 12, 27, 12, 0, tzinfo=datetime.timezone.utc), [
        "First .deb package, with menu entry, icons, AppStream data and a man page.",
        "New options --version and --help.",
        "The window announces its name, so the icon matches in the task bar on Linux.",
    ]),
    ("0.2.0", datetime.datetime(2026, 12, 25, 12, 0, tzinfo=datetime.timezone.utc), [
        "Sound: engines, wind, tyres, warnings and more are made by the program while you fly; volume slider in the menu and the pause window.",
    ]),
    ("0.1.1", datetime.datetime(2026, 12, 25, 9, 0, tzinfo=datetime.timezone.utc), [
        "Menus that work with only a game controller, full screen (F11), an interface-size setting, nine achievements.",
    ]),
    ("0.1.0", datetime.datetime(2026, 12, 24, 20, 0, tzinfo=datetime.timezone.utc), [
        "First native version.",
    ]),
]

ICON_SIZES = (16, 24, 32, 48, 64, 128, 256)


def version():
    return re.search(r'^version\s*=\s*"([^"]+)"', open(os.path.join(NATIVE, "Cargo.toml")).read(), re.M).group(1)


def run(cmd, env=None):
    print("+", " ".join(cmd), flush=True)
    subprocess.check_call(cmd, cwd=NATIVE, env=env)


def licenses_text():
    """the libraries inside the program and their licences, from Cargo's own data"""
    out = subprocess.check_output(["cargo", "metadata", "--format-version", "1", "--offline", "--features", "deb",
                                   "--filter-platform", TARGET], cwd=NATIVE, text=True)
    meta = json.loads(out)
    used = {n["id"] for n in meta["resolve"]["nodes"]}
    rows = sorted({(p["name"], p["version"], p.get("license") or "see the library's own files", p.get("repository") or "")
                   for p in meta["packages"] if p["id"] in used and p["name"] != "flysim"})
    head = ("Libraries inside Flying Simulator\n\n"
            "The program is written in Rust and contains the libraries below. Each one is under the licence shown\n"
            "(a choice between licences is written with OR). All are permissive licences.\n\n")
    font = open(os.path.join(NATIVE, "assets", "fonts", "OFL.txt"), encoding="utf-8").read()
    return head + "".join(f"{n} {v}  --  {lic}  {repo}\n" for n, v, lic, repo in rows) + "\n\nThe typeface in the program\n\n" + font


def build():
    env = dict(os.environ, PATH=os.path.expanduser("~/.cargo/bin") + os.pathsep + os.environ["PATH"])
    run(["cargo", "zigbuild", "--release", "--target", f"{TARGET}.{GLIBC}", "--features", "deb", "--target-dir", TARGET_DIR], env)
    pre = os.path.join(DEB, "prebuilt")
    shutil.rmtree(pre, ignore_errors=True)
    os.makedirs(pre)
    shutil.copy(os.path.join(NATIVE, TARGET_DIR, TARGET, "release", "flysim"), os.path.join(pre, PKG))
    open(os.path.join(pre, "third-party-licenses.txt"), "w").write(licenses_text())
    open(os.path.join(pre, "VERSION"), "w").write(version() + "\n")


def changelog_text():
    out = ""
    for v, when, items in CHANGELOG:
        out += f"{PKG} ({v}) unstable; urgency=low\n\n" + "".join(textwrap.fill(i, 78, initial_indent="  * ", subsequent_indent="    ") + "\n" for i in items)
        out += f"\n -- {MAINTAINER}  {email.utils.format_datetime(when)}\n\n"
    return out


def control_text(v, installed_kib):
    desc = SYNOPSIS + "\n" + "\n".join(" " + (line if line else ".") if line != "." else " ." for line in LONG_DESCRIPTION.split("\n"))
    return (f"Package: {PKG}\nVersion: {v}\nSection: games\nPriority: optional\nArchitecture: amd64\n"
            f"Installed-Size: {installed_kib}\nMaintainer: {MAINTAINER}\nDepends: {DEPENDS}\nRecommends: {RECOMMENDS}\n"
            f"Homepage: {HOMEPAGE}\nDescription: {desc}\n")


def gz(data: bytes) -> bytes:
    buf = io.BytesIO()
    with gzip.GzipFile(fileobj=buf, mode="wb", compresslevel=9, mtime=0) as f:
        f.write(data)
    return buf.getvalue()


def put(tree, rel, data, mode=0o644):
    path = os.path.join(tree, rel)
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "wb") as f:
        f.write(data if isinstance(data, bytes) else data.encode("utf-8"))
    os.chmod(path, mode)


def stage(v):
    pre = os.path.join(DEB, "prebuilt")
    if not os.path.isfile(os.path.join(pre, PKG)):
        sys.exit("deb/prebuilt/ is missing: run with --build first")
    if open(os.path.join(pre, "VERSION")).read().strip() != v:
        sys.exit("deb/prebuilt/ is for another version than native/Cargo.toml: run with --build")
    tree = os.path.join(DEB, "build", f"{PKG}_{v}_amd64")
    shutil.rmtree(tree, ignore_errors=True)
    rd = lambda name: open(os.path.join(DEB, name), "rb").read()
    put(tree, f"usr/games/{PKG}", open(os.path.join(pre, PKG), "rb").read(), 0o755)
    put(tree, f"usr/share/applications/{PKG}.desktop", rd(f"{PKG}.desktop"))
    put(tree, f"usr/share/metainfo/{APPSTREAM_ID}.metainfo.xml", rd(f"{APPSTREAM_ID}.metainfo.xml"))
    put(tree, f"usr/share/man/man6/{PKG}.6.gz", gz(rd(f"{PKG}.6").replace(b"@VERSION@", v.encode())))
    doc = f"usr/share/doc/{PKG}"
    put(tree, f"{doc}/copyright", rd("copyright"))
    put(tree, f"{doc}/changelog.gz", gz(changelog_text().encode()))
    put(tree, f"{doc}/README.Debian", rd("README.Debian"))
    put(tree, f"{doc}/third-party-licenses.txt", open(os.path.join(pre, "third-party-licenses.txt"), "rb").read())
    from PIL import Image
    ico = Image.open(os.path.join(NATIVE, "assets", "icon.ico"))
    for s in ICON_SIZES:
        b = io.BytesIO()
        ico.ico.getimage((s, s)).convert("RGBA").save(b, "PNG", optimize=True)
        put(tree, f"usr/share/icons/hicolor/{s}x{s}/apps/{PKG}.png", b.getvalue())
    # md5sums of every file, then the control file (it needs the size of everything)
    sums, total = "", 0
    for root, _, files in os.walk(tree):
        for f in sorted(files):
            p = os.path.join(root, f)
            data = open(p, "rb").read()
            total += len(data)
            sums += f"{hashlib.md5(data).hexdigest()}  {os.path.relpath(p, tree).replace(os.sep, '/')}\n"
    sums = "".join(sorted(sums.splitlines(True), key=lambda l: l.split("  ", 1)[1]))
    put(tree, "DEBIAN/md5sums", sums)
    put(tree, "DEBIAN/control", control_text(v, (total + 1023) // 1024))
    for root, dirs, files in os.walk(tree):
        os.chmod(root, 0o755)
    epoch = int(RELEASE_DATE.timestamp())
    for root, dirs, files in os.walk(tree):
        for n in dirs + files:
            os.utime(os.path.join(root, n), (epoch, epoch), follow_symlinks=False)
    return tree


def make_deb(tree, v):
    out = os.path.join(DEB, "output")
    os.makedirs(out, exist_ok=True)
    deb = os.path.join(out, f"{PKG}_{v}_amd64.deb")
    if os.path.exists(deb):
        os.remove(deb)
    env = dict(os.environ, SOURCE_DATE_EPOCH=str(int(RELEASE_DATE.timestamp())))
    subprocess.check_call(["dpkg-deb", "--root-owner-group", "-Zxz", "-z9", "--build", tree, deb], env=env)
    return deb


def publish(deb, v):
    os.makedirs(PUBLIC, exist_ok=True)
    for f in os.listdir(PUBLIC):
        if f.endswith(".deb"):
            os.remove(os.path.join(PUBLIC, f))
    name = os.path.basename(deb)
    shutil.copy(deb, os.path.join(PUBLIC, name))
    data = open(deb, "rb").read()
    info = {"version": v, "file": name, "sha256": hashlib.sha256(data).hexdigest(), "size": len(data),
            "notes": "Debian, Ubuntu and similar (64-bit PC): sudo apt install ./" + name}
    json.dump(info, open(os.path.join(PUBLIC, "latest.json"), "w"), indent=1)
    open(os.path.join(PUBLIC, "latest.json"), "a").write("\n")
    print(f"published {name} ({len(data):,} bytes) to public/downloads/linux/")


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--build", action="store_true", help="compile the program first (needs zig and cargo-zigbuild)")
    ap.add_argument("--lint", action="store_true", help="run lintian on the result")
    ap.add_argument("--publish", action="store_true", help="copy it to public/downloads/linux/ (the Render site) and write latest.json")
    a = ap.parse_args()
    if a.build:
        build()
    v = version()
    deb = make_deb(stage(v), v)
    print(f"  {os.path.relpath(deb, ROOT)}  {os.path.getsize(deb):,} bytes")
    if a.lint:
        subprocess.call(["lintian", "--info", "--display-info", deb])
    if a.publish:
        publish(deb, v)


if __name__ == "__main__":
    main()
