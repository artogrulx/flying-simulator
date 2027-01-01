#!/usr/bin/env python3
"""Builds the Steam version of the native game and lays it out for SteamPipe (Steam's upload tool).

    python3 tools/package_steam.py --build                 # compile the Windows and Linux programs into steam/prebuilt/
    python3 tools/package_steam.py --app-id 1234560        # lay out steam/content/ for your App ID (no compiling needed)
    python3 tools/package_steam.py                         # same, as a test build: App ID 480 ("Spacewar", Valve's test app)
    python3 tools/package_steam.py --zip                   # also write steam/output/Flying-Simulator-Steam-package.zip

The programs do not contain the App ID: it is a small file, app_id.txt, next to each program. So the same compiled files serve any
App ID, and the zip can be handed to someone without Rust installed.

--build needs: Rust with the x86_64-pc-windows-gnu target and mingw-w64 (Windows exe), and `pip install ziglang` +
`cargo install cargo-zigbuild` (the Linux program is built against an old glibc so it runs in the Steam Linux Runtime and on the Deck).

Output, all under steam/ and never committed (it holds Valve's steam_api library, which may only be given out through Steam):
    steam/prebuilt/          the compiled programs (Windows, Linux) and Valve's libraries
    steam/content/windows/   FlyingSimulator.exe, steam_api64.dll, app_id.txt, credits
    steam/content/linux/     FlyingSimulator, libsteam_api.so, app_id.txt, credits
    steam/build/             app_build.vdf, app_build_preview.vdf (SteamPipe scripts for your App ID and depots)
    steam/output/            steamcmd writes its logs here
"""
import argparse, glob, os, re, shutil, subprocess, sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
NATIVE = os.path.join(ROOT, "native")
STEAM = os.path.join(ROOT, "steam")
WIN_TARGET, WIN_DIR = "x86_64-pc-windows-gnu", "target-steam-win"
LIN_TARGET, LIN_DIR = "x86_64-unknown-linux-gnu", "target-linux"
GLIBC = "2.31"  # the Steam Runtime ("sniper") is built on Debian 11


def version():
    return re.search(r'^version\s*=\s*"([^"]+)"', open(os.path.join(NATIVE, "Cargo.toml")).read(), re.M).group(1)


def run(cmd, env):
    print("+", " ".join(cmd), flush=True)
    subprocess.check_call(cmd, cwd=NATIVE, env=env)


def vdf_app_build(app_id, win_depot, lin_depot, desc, preview):
    return f'''"AppBuild"
{{
	"AppID" "{app_id}"
	"Desc" "{desc}"
	"Preview" "{1 if preview else 0}"
	"BuildOutput" "../output/"
	"ContentRoot" "../content/"
	"SetLive" ""
	"Depots"
	{{
		"{win_depot}"
		{{
			"FileMapping"
			{{
				"LocalPath" "windows/*"
				"DepotPath" "."
				"Recursive" "1"
			}}
		}}
		"{lin_depot}"
		{{
			"FileMapping"
			{{
				"LocalPath" "linux/*"
				"DepotPath" "."
				"Recursive" "1"
			}}
		}}
	}}
}}
'''


def find_out(target_dir, target, name):
    hits = glob.glob(os.path.join(NATIVE, target_dir, target, "release", "build", "steamworks-sys-*", "out", name))
    if not hits:
        sys.exit(f"{name} not found under {target_dir}: build first")
    return max(hits, key=os.path.getmtime)


def build(env):
    run(["cargo", "build", "--release", "--target", WIN_TARGET, "--features", "steam", "--target-dir", WIN_DIR], env)
    run(["cargo", "zigbuild", "--release", "--target", f"{LIN_TARGET}.{GLIBC}", "--features", "steam", "--target-dir", LIN_DIR], env)
    pre = os.path.join(STEAM, "prebuilt")
    shutil.rmtree(pre, ignore_errors=True)
    win, lin = os.path.join(pre, "windows"), os.path.join(pre, "linux")
    os.makedirs(win), os.makedirs(lin)
    shutil.copy(os.path.join(NATIVE, WIN_DIR, WIN_TARGET, "release", "flysim.exe"), os.path.join(win, "FlyingSimulator.exe"))
    shutil.copy(find_out(WIN_DIR, WIN_TARGET, "steam_api64.dll"), win)
    shutil.copy(os.path.join(NATIVE, LIN_DIR, LIN_TARGET, "release", "flysim"), os.path.join(lin, "FlyingSimulator"))
    shutil.copy(find_out(LIN_DIR, LIN_TARGET, "libsteam_api.so"), lin)
    open(os.path.join(pre, "VERSION"), "w").write(version() + "\n")


def layout(app_id, win_depot, lin_depot):
    pre = os.path.join(STEAM, "prebuilt")
    if not os.path.isdir(pre):
        sys.exit("steam/prebuilt/ is missing: run with --build first (or unpack the package zip)")
    v = open(os.path.join(pre, "VERSION")).read().strip()
    content = os.path.join(STEAM, "content")
    shutil.rmtree(content, ignore_errors=True)
    for osname in ("windows", "linux"):
        dst = os.path.join(content, osname)
        shutil.copytree(os.path.join(pre, osname), dst)
        open(os.path.join(dst, "Credits.txt"), "w", encoding="utf-8").write(open(os.path.join(STEAM, "credits.txt"), encoding="utf-8").read() + "\n\n" + open(os.path.join(os.path.dirname(STEAM), "native", "assets", "fonts", "OFL.txt"), encoding="utf-8").read())
        if app_id:
            open(os.path.join(dst, "app_id.txt"), "w", newline="\n").write(f"{app_id}\n")
    os.chmod(os.path.join(content, "linux", "FlyingSimulator"), 0o755)
    ident = app_id or 480
    build_dir = os.path.join(STEAM, "build")
    os.makedirs(build_dir, exist_ok=True)
    desc = f"Flying Simulator {v}"
    open(os.path.join(build_dir, "app_build.vdf"), "w", newline="\n").write(vdf_app_build(ident, win_depot or ident + 1, lin_depot or ident + 2, desc, False))
    open(os.path.join(build_dir, "app_build_preview.vdf"), "w", newline="\n").write(vdf_app_build(ident, win_depot or ident + 1, lin_depot or ident + 2, desc + " (preview)", True))
    os.makedirs(os.path.join(STEAM, "output"), exist_ok=True)
    for root, _, files in os.walk(content):
        for f in sorted(files):
            p = os.path.join(root, f)
            print(f"  {os.path.relpath(p, STEAM):45} {os.path.getsize(p):>12,}")
    print(f"\nApp {ident}{'' if app_id else ' (TEST build, not for release)'}, depots {win_depot or ident + 1} (Windows) and {lin_depot or ident + 2} (Linux), version {v}.")
    return v


def make_zip():
    import zipfile
    out = os.path.join(STEAM, "output", "Flying-Simulator-Steam-package.zip")
    os.makedirs(os.path.dirname(out), exist_ok=True)
    keep = ["steam/README.md", "steam/ACHIEVEMENTS.md", "steam/credits.txt", "native/assets/fonts/OFL.txt", "tools/package_steam.py"]
    with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as z:
        for rel in keep:
            z.write(os.path.join(ROOT, rel), "flying-simulator-steam/" + rel)
        for root, _, files in os.walk(os.path.join(STEAM, "store")):  # screenshots for the store page, if there are any
            for f in files:
                p = os.path.join(root, f)
                z.write(p, "flying-simulator-steam/" + os.path.relpath(p, ROOT).replace(os.sep, "/"))
        for root, _, files in os.walk(os.path.join(STEAM, "prebuilt")):
            for f in files:
                p = os.path.join(root, f)
                z.write(p, "flying-simulator-steam/" + os.path.relpath(p, ROOT).replace(os.sep, "/"))
    print(f"{out}  {os.path.getsize(out):,} bytes")
    return out


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--app-id", type=int, default=None, help="your App ID from Steamworks (default: 480, a test build)")
    ap.add_argument("--windows-depot", type=int, default=None, help="default: app id + 1")
    ap.add_argument("--linux-depot", type=int, default=None, help="default: app id + 2")
    ap.add_argument("--build", action="store_true", help="compile the programs first (needs Rust, mingw-w64, zig)")
    ap.add_argument("--zip", action="store_true", help="also write a zip with the programs, scripts and guide")
    a = ap.parse_args()
    env = dict(os.environ, PATH=os.path.expanduser("~/.cargo/bin") + os.pathsep + os.environ["PATH"])
    if a.build:
        build(env)
    layout(a.app_id, a.windows_depot, a.linux_depot)
    if a.zip:
        make_zip()
    if not a.app_id:
        print("No --app-id: this is a TEST build (App ID 480). It is not for release.")
    print("Next: see steam/README.md, 'Release steps'.")


if __name__ == "__main__":
    main()
