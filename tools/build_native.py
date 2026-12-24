#!/usr/bin/env python3
"""Builds the native Windows program and its installer, and writes the update list the program checks.

    python3 tools/build_native.py            # cross-compiles with Rust (x86_64-pc-windows-gnu) and NSIS
    python3 tools/build_native.py --no-build # only repackage the exe that is already built

Output (served by the game's own site, never from GitHub): public/downloads/native/
    Flying-Simulator-Native-Setup.exe   the installer
    latest.json                         {version, file, sha256, size, notes}: what the program looks at to update itself
"""
import hashlib, json, os, re, shutil, subprocess, sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
NATIVE = os.path.join(ROOT, "native")
OUT = os.path.join(ROOT, "public", "downloads", "native")
TARGET = "x86_64-pc-windows-gnu"
NAME = "Flying-Simulator-Native-Setup.exe"


def version():
    m = re.search(r'^version\s*=\s*"([^"]+)"', open(os.path.join(NATIVE, "Cargo.toml")).read(), re.M)
    return m.group(1)


def main():
    env = dict(os.environ, PATH=os.path.expanduser("~/.cargo/bin") + os.pathsep + os.environ["PATH"])
    if "--no-build" not in sys.argv:
        subprocess.check_call(["cargo", "build", "--release", "--target", TARGET], cwd=NATIVE, env=env)
    exe = os.path.join(NATIVE, "target", TARGET, "release", "flysim.exe")
    if not os.path.exists(exe):
        sys.exit("the exe is not built: " + exe)
    os.makedirs(OUT, exist_ok=True)
    out = os.path.join(OUT, NAME)
    v = version()
    subprocess.check_call(["makensis", "-V2", f"-DVERSION={v}", f"-DEXE={exe}", f"-DOUT={out}", os.path.join(NATIVE, "installer", "installer.nsi")], cwd=os.path.join(NATIVE, "installer"))
    h = hashlib.sha256(open(out, "rb").read()).hexdigest()
    notes = "A native Windows program: DirectX 12 / Vulkan graphics, no web engine inside."
    json.dump({"version": v, "file": NAME, "sha256": h, "size": os.path.getsize(out), "notes": notes}, open(os.path.join(OUT, "latest.json"), "w"), indent=1)
    print(f"{NAME} {os.path.getsize(out):,} bytes, version {v}, sha256 {h[:16]}…")


if __name__ == "__main__":
    main()
