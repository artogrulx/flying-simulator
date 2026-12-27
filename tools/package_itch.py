#!/usr/bin/env python3
"""Builds the itch.io version of the native game and packages it for itch.io.

    python3 tools/package_itch.py --build                     # compile the Windows and Linux programs into itch/prebuilt/
    python3 tools/package_itch.py                             # lay out itch/content/ and write the two zips in itch/output/
    python3 tools/package_itch.py --push YOURNAME/YOURGAME    # also upload with itch's `butler` (you must have logged in to butler yourself)
    python3 tools/package_itch.py --push YOURNAME/YOURGAME --dry-run   # show the butler commands without running them
    python3 tools/package_itch.py --push YOURNAME/YOURGAME --with-deb  # ... and upload the .deb package too
    python3 tools/package_itch.py --publish                   # also put the two downloads on the Render site (public/downloads/itch/)
    python3 tools/package_itch.py --handover                  # one zip with the programs, this script, the page text and the screenshots

The itch.io version is the normal native game without the built-in updater: the itch.io app brings updates by itself (butler sends only
the parts that changed), and direct downloads are updated by uploading a new build. No password or key is ever read or written by this
script: `butler login` keeps its own key.

--build needs: Rust with the x86_64-pc-windows-gnu target and mingw-w64 (Windows exe), and `pip install ziglang` +
`cargo install cargo-zigbuild` (the Linux program is built against an old glibc so it runs on older Linux systems too).
"""
import argparse, os, re, shutil, subprocess, sys, tarfile, zipfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
NATIVE = os.path.join(ROOT, "native")
ITCH = os.path.join(ROOT, "itch")
WIN_TARGET, WIN_DIR = "x86_64-pc-windows-gnu", "target-itch-win"
LIN_TARGET, LIN_DIR = "x86_64-unknown-linux-gnu", "target-itch-linux"
GLIBC = "2.31"
FEATURES = "itch"


def version():
    return re.search(r'^version\s*=\s*"([^"]+)"', open(os.path.join(NATIVE, "Cargo.toml")).read(), re.M).group(1)


def itch_toml(exe):
    """.itch.toml tells the itch.io app what to start"""
    return f'[[actions]]\nname = "Play"\npath = "{exe}"\n'


def butler_commands(target, ver, content, deb=None):
    """the butler commands for one upload of both builds (never includes a key); with `deb`, the .deb package goes up too (itch.io shows it as a Linux download)"""
    cmds = [
        ["butler", "push", os.path.join(content, "windows"), f"{target}:windows", "--userversion", ver],
        ["butler", "push", os.path.join(content, "linux"), f"{target}:linux", "--userversion", ver],
    ]
    if deb:
        cmds.append(["butler", "push", deb, f"{target}:linux-deb", "--userversion", ver])
    return cmds


def find_deb(ver):
    """the .deb that tools/package_deb.py made for this version, if there is one"""
    for folder in (os.path.join(ROOT, "deb", "output"), os.path.join(ROOT, "public", "downloads", "linux")):
        p = os.path.join(folder, f"flying-simulator_{ver}_amd64.deb")
        if os.path.isfile(p):
            return p
    return None


def valid_target(t):
    return re.fullmatch(r"[A-Za-z0-9_-]+/[A-Za-z0-9_-]+", t or "") is not None


def run(cmd, env):
    print("+", " ".join(cmd), flush=True)
    subprocess.check_call(cmd, cwd=NATIVE, env=env)


def build(env):
    run(["cargo", "build", "--release", "--target", WIN_TARGET, "--features", FEATURES, "--target-dir", WIN_DIR], env)
    run(["cargo", "zigbuild", "--release", "--target", f"{LIN_TARGET}.{GLIBC}", "--features", FEATURES, "--target-dir", LIN_DIR], env)
    pre = os.path.join(ITCH, "prebuilt")
    shutil.rmtree(pre, ignore_errors=True)
    os.makedirs(os.path.join(pre, "windows")), os.makedirs(os.path.join(pre, "linux"))
    shutil.copy(os.path.join(NATIVE, WIN_DIR, WIN_TARGET, "release", "flysim.exe"), os.path.join(pre, "windows", "FlyingSimulator.exe"))
    shutil.copy(os.path.join(NATIVE, LIN_DIR, LIN_TARGET, "release", "flysim"), os.path.join(pre, "linux", "FlyingSimulator"))
    open(os.path.join(pre, "VERSION"), "w").write(version() + "\n")


def layout():
    pre = os.path.join(ITCH, "prebuilt")
    if not os.path.isdir(pre):
        sys.exit("itch/prebuilt/ is missing: run with --build first (or unpack the handover zip)")
    v = open(os.path.join(pre, "VERSION")).read().strip()
    content = os.path.join(ITCH, "content")
    shutil.rmtree(content, ignore_errors=True)
    for osname, exe, readme in (("windows", "FlyingSimulator.exe", "README-windows.txt"), ("linux", "FlyingSimulator", "README-linux.txt")):
        dst = os.path.join(content, osname)
        shutil.copytree(os.path.join(pre, osname), dst)
        shutil.copy(os.path.join(ITCH, "credits.txt"), os.path.join(dst, "Credits.txt"))
        shutil.copy(os.path.join(ITCH, readme), os.path.join(dst, "README.txt"))
        open(os.path.join(dst, ".itch.toml"), "w", newline="\n").write(itch_toml(exe))
    os.chmod(os.path.join(content, "linux", "FlyingSimulator"), 0o755)
    return v, content


def zips(v, content):
    out = os.path.join(ITCH, "output")
    os.makedirs(out, exist_ok=True)
    win = os.path.join(out, f"Flying-Simulator-{v}-windows.zip")
    with zipfile.ZipFile(win, "w", zipfile.ZIP_DEFLATED) as z:
        for root, _, files in os.walk(os.path.join(content, "windows")):
            for f in sorted(files):
                p = os.path.join(root, f)
                z.write(p, "Flying-Simulator/" + os.path.relpath(p, os.path.join(content, "windows")).replace(os.sep, "/"))
    lin = os.path.join(out, f"Flying-Simulator-{v}-linux.tar.gz")  # a tar keeps the executable bit
    with tarfile.open(lin, "w:gz") as t:
        t.add(os.path.join(content, "linux"), arcname="Flying-Simulator")
    for p in (win, lin):
        print(f"  {os.path.relpath(p, ROOT):55} {os.path.getsize(p):>12,}")
    return win, lin


PUBLIC = os.path.join(ROOT, "public", "downloads", "itch")


def publish(win, lin):
    """copy the two downloads to public/downloads/itch/ (the Render site), so they can be fetched with one click or a link; older versions are removed"""
    os.makedirs(PUBLIC, exist_ok=True)
    for f in os.listdir(PUBLIC):
        os.remove(os.path.join(PUBLIC, f))
    for p in (win, lin):
        shutil.copy(p, os.path.join(PUBLIC, os.path.basename(p)))
        print(f"published {os.path.basename(p)} to public/downloads/itch/")


def handover():
    out = os.path.join(ITCH, "output", "Flying-Simulator-itch-package.zip")
    os.makedirs(os.path.dirname(out), exist_ok=True)
    import make_itch_helper  # the page with a Copy button for every field (made from itch/PAGE.md)
    make_itch_helper.main()
    keep = ["itch/PAGE.md", "itch/credits.txt", "itch/README-windows.txt", "itch/README-linux.txt", "tools/package_itch.py", "tools/make_itch_helper.py",
            "itch/output/itch-page-helper.html"]
    with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as z:
        for rel in keep:
            z.write(os.path.join(ROOT, rel), "flying-simulator-itch/" + ("itch-page-helper.html" if rel.endswith("itch-page-helper.html") else rel))
        deb = find_deb(open(os.path.join(ITCH, "prebuilt", "VERSION")).read().strip())
        if deb:  # the .deb goes in as deb/output/, where --with-deb looks for it
            z.write(deb, "flying-simulator-itch/deb/output/" + os.path.basename(deb))
        for sub in ("prebuilt", "store"):
            for root, _, files in os.walk(os.path.join(ITCH, sub)):
                for f in files:
                    p = os.path.join(root, f)
                    z.write(p, "flying-simulator-itch/" + os.path.relpath(p, ROOT).replace(os.sep, "/"))
    print(f"  {os.path.relpath(out, ROOT):55} {os.path.getsize(out):>12,}")


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--build", action="store_true", help="compile the programs first (needs Rust, mingw-w64, zig)")
    ap.add_argument("--push", metavar="USER/GAME", help="upload with butler to https://USER.itch.io/GAME")
    ap.add_argument("--dry-run", action="store_true", help="with --push: only print the butler commands")
    ap.add_argument("--with-deb", action="store_true", help="with --push: also upload the .deb (make it first with tools/package_deb.py)")
    ap.add_argument("--publish", action="store_true", help="copy the two downloads to public/downloads/itch/ so the Render site serves them")
    ap.add_argument("--handover", action="store_true", help="write one zip to give to someone who has no Rust installed")
    a = ap.parse_args()
    if a.push and not valid_target(a.push):
        sys.exit("--push wants USER/GAME, for example myname/flying-simulator")
    env = dict(os.environ, PATH=os.path.expanduser("~/.cargo/bin") + os.pathsep + os.environ["PATH"])
    if a.build:
        build(env)
    v, content = layout()
    print(f"itch.io version {v}")
    win, lin = zips(v, content)
    if a.publish:
        publish(win, lin)
    if a.handover:
        handover()
    if a.push:
        deb = find_deb(v) if a.with_deb else None
        if a.with_deb and not deb:
            sys.exit("no .deb for this version: run python3 tools/package_deb.py first")
        for cmd in butler_commands(a.push, v, content, deb):
            print("+", " ".join(cmd))
            if not a.dry_run:
                if shutil.which("butler") is None:
                    sys.exit("butler is not installed: https://itch.io/docs/butler/ (then run `butler login` once)")
                subprocess.check_call(cmd)
    else:
        print("To upload: python3 tools/package_itch.py --push YOURNAME/YOURGAME --with-deb   (after `butler login`), or upload the files by hand on the game's edit page: the two in itch/output/ and the .deb from deb/output/.")


if __name__ == "__main__":
    main()
