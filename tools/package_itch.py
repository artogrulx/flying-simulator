#!/usr/bin/env python3
"""Prepares the itch.io downloads of the native game.

The three files for the itch.io page:
  Windows: the installer, Flying-Simulator-Native-Setup.exe (tools/build_native.py makes it; it asks where to install, makes shortcuts and
           updates itself). This script does not rebuild it, it only checks that it is the current version and offers it.
  Linux:   Flying-Simulator-VERSION-linux.tar.gz (the program built for itch.io, without the Windows updater)
  Linux:   flying-simulator_VERSION_amd64.deb (tools/package_deb.py makes it)

    python3 tools/package_itch.py --build                     # compile the Linux program into itch/prebuilt/
    python3 tools/package_itch.py                             # lay out itch/content/ and write the tar.gz in itch/output/
    python3 tools/package_itch.py --publish                   # also put the tar.gz on the Render site (public/downloads/itch/)
    python3 tools/package_itch.py --push YOURNAME/YOURGAME --with-deb            # upload all three with itch's `butler` (you must have logged in to butler yourself)
    python3 tools/package_itch.py --push YOURNAME/YOURGAME --with-deb --dry-run  # show the butler commands without running them
    python3 tools/package_itch.py --handover                  # one zip with the files, this script, the page text, the copy-button page and the screenshots

No password or key is ever read or written by this script: `butler login` keeps its own key.

--build needs `pip install ziglang` + `cargo install cargo-zigbuild` (the Linux program is built against an old glibc so it runs on older
Linux systems too).
"""
import argparse, json, os, re, shutil, subprocess, sys, tarfile, zipfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
NATIVE = os.path.join(ROOT, "native")
ITCH = os.path.join(ROOT, "itch")
LIN_TARGET, LIN_DIR = "x86_64-unknown-linux-gnu", "target-itch-linux"
GLIBC = "2.31"
FEATURES = "itch"
INSTALLER = "Flying-Simulator-Native-Setup.exe"
INSTALLER_DIR = os.path.join(ROOT, "public", "downloads", "native")
PUBLIC = os.path.join(ROOT, "public", "downloads", "itch")


def version():
    return re.search(r'^version\s*=\s*"([^"]+)"', open(os.path.join(NATIVE, "Cargo.toml")).read(), re.M).group(1)


def itch_toml(exe):
    """.itch.toml tells the itch.io app what to start"""
    return f'[[actions]]\nname = "Play"\npath = "{exe}"\n'


def butler_commands(target, ver, linux_dir, installer, deb=None):
    """the butler commands for one upload (never includes a key): the Windows installer, the Linux folder and, with `deb`, the .deb package"""
    cmds = [
        ["butler", "push", installer, f"{target}:windows", "--userversion", ver],
        ["butler", "push", linux_dir, f"{target}:linux", "--userversion", ver],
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


def find_installer(ver):
    """the Windows installer, if it is the installer of this version (latest.json is written next to it by tools/build_native.py)"""
    p = os.path.join(INSTALLER_DIR, INSTALLER)
    info = os.path.join(INSTALLER_DIR, "latest.json")
    if not (os.path.isfile(p) and os.path.isfile(info)):
        return None
    return p if json.load(open(info)).get("version") == ver else None


def valid_target(t):
    return re.fullmatch(r"[A-Za-z0-9_-]+/[A-Za-z0-9_-]+", t or "") is not None


def run(cmd, env):
    print("+", " ".join(cmd), flush=True)
    subprocess.check_call(cmd, cwd=NATIVE, env=env)


def build(env):
    run(["cargo", "zigbuild", "--release", "--target", f"{LIN_TARGET}.{GLIBC}", "--features", FEATURES, "--target-dir", LIN_DIR], env)
    pre = os.path.join(ITCH, "prebuilt")
    shutil.rmtree(pre, ignore_errors=True)
    os.makedirs(os.path.join(pre, "linux"))
    shutil.copy(os.path.join(NATIVE, LIN_DIR, LIN_TARGET, "release", "flysim"), os.path.join(pre, "linux", "FlyingSimulator"))
    open(os.path.join(pre, "VERSION"), "w").write(version() + "\n")


def layout():
    pre = os.path.join(ITCH, "prebuilt")
    if not os.path.isdir(pre):
        sys.exit("itch/prebuilt/ is missing: run with --build first (or unpack the handover zip)")
    v = open(os.path.join(pre, "VERSION")).read().strip()
    content = os.path.join(ITCH, "content")
    shutil.rmtree(content, ignore_errors=True)
    dst = os.path.join(content, "linux")
    shutil.copytree(os.path.join(pre, "linux"), dst)
    shutil.copy(os.path.join(ITCH, "credits.txt"), os.path.join(dst, "Credits.txt"))
    shutil.copy(os.path.join(ITCH, "README-linux.txt"), os.path.join(dst, "README.txt"))
    open(os.path.join(dst, ".itch.toml"), "w", newline="\n").write(itch_toml("FlyingSimulator"))
    os.chmod(os.path.join(dst, "FlyingSimulator"), 0o755)
    return v, content


def tarball(v, content):
    out = os.path.join(ITCH, "output")
    os.makedirs(out, exist_ok=True)
    lin = os.path.join(out, f"Flying-Simulator-{v}-linux.tar.gz")  # a tar keeps the executable bit
    with tarfile.open(lin, "w:gz") as t:
        t.add(os.path.join(content, "linux"), arcname="Flying-Simulator")
    print(f"  {os.path.relpath(lin, ROOT):55} {os.path.getsize(lin):>12,}")
    return lin


def publish(lin):
    """copy the Linux download to public/downloads/itch/ (the Render site), so it can be fetched with one click or a link; older versions are removed"""
    os.makedirs(PUBLIC, exist_ok=True)
    for f in os.listdir(PUBLIC):
        os.remove(os.path.join(PUBLIC, f))
    shutil.copy(lin, os.path.join(PUBLIC, os.path.basename(lin)))
    print(f"published {os.path.basename(lin)} to public/downloads/itch/")


def handover(v):
    out = os.path.join(ITCH, "output", "Flying-Simulator-itch-package.zip")
    os.makedirs(os.path.dirname(out), exist_ok=True)
    import make_itch_helper  # the page with a Copy button for every field (made from itch/PAGE.md)
    make_itch_helper.main()
    keep = ["itch/PAGE.md", "itch/credits.txt", "itch/README-linux.txt", "tools/package_itch.py", "tools/make_itch_helper.py", "itch/output/itch-page-helper.html"]
    with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as z:
        for rel in keep:
            z.write(os.path.join(ROOT, rel), "flying-simulator-itch/" + ("itch-page-helper.html" if rel.endswith("itch-page-helper.html") else rel))
        deb = find_deb(v)
        if deb:  # where --with-deb looks for it
            z.write(deb, "flying-simulator-itch/deb/output/" + os.path.basename(deb))
        inst = find_installer(v)
        if inst:  # where --push looks for it
            z.write(inst, "flying-simulator-itch/public/downloads/native/" + INSTALLER)
            z.write(os.path.join(INSTALLER_DIR, "latest.json"), "flying-simulator-itch/public/downloads/native/latest.json")
        for sub in ("prebuilt", "store"):
            for root, _, files in os.walk(os.path.join(ITCH, sub)):
                for f in files:
                    p = os.path.join(root, f)
                    z.write(p, "flying-simulator-itch/" + os.path.relpath(p, ROOT).replace(os.sep, "/"))
    print(f"  {os.path.relpath(out, ROOT):55} {os.path.getsize(out):>12,}")


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--build", action="store_true", help="compile the Linux program first (needs zig and cargo-zigbuild)")
    ap.add_argument("--push", metavar="USER/GAME", help="upload with butler to https://USER.itch.io/GAME")
    ap.add_argument("--dry-run", action="store_true", help="with --push: only print the butler commands")
    ap.add_argument("--with-deb", action="store_true", help="with --push: also upload the .deb (make it first with tools/package_deb.py)")
    ap.add_argument("--publish", action="store_true", help="copy the Linux download to public/downloads/itch/ so the Render site serves it")
    ap.add_argument("--handover", action="store_true", help="write one zip to give to someone who has no Rust installed")
    a = ap.parse_args()
    if a.push and not valid_target(a.push):
        sys.exit("--push wants USER/GAME, for example myname/flying-simulator")
    env = dict(os.environ, PATH=os.path.expanduser("~/.cargo/bin") + os.pathsep + os.environ["PATH"])
    if a.build:
        build(env)
    v, content = layout()
    print(f"itch.io version {v}")
    lin = tarball(v, content)
    if a.publish:
        publish(lin)
    if a.handover:
        handover(v)
    if a.push:
        installer = find_installer(v)
        if not installer:
            sys.exit("the Windows installer is missing or is another version: run python3 tools/build_native.py first")
        deb = find_deb(v) if a.with_deb else None
        if a.with_deb and not deb:
            sys.exit("no .deb for this version: run python3 tools/package_deb.py first")
        for cmd in butler_commands(a.push, v, os.path.join(content, "linux"), installer, deb):
            print("+", " ".join(cmd))
            if not a.dry_run:
                if shutil.which("butler") is None:
                    sys.exit("butler is not installed: https://itch.io/docs/butler/ (then run `butler login` once)")
                subprocess.check_call(cmd)
    else:
        print("To upload: python3 tools/package_itch.py --push YOURNAME/YOURGAME --with-deb   (after `butler login`), or by hand on the game's edit page: the Windows installer, the tar.gz in itch/output/ and the .deb from deb/output/.")


if __name__ == "__main__":
    main()
