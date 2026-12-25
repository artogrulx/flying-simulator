"""Checks for the built page. Run from the repository root:  python3 -m unittest discover tests"""
import hashlib
import re
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools"))
import build  # noqa: E402

PAGE = ROOT / "public" / "index.html"
VENDOR = ROOT / "public" / "vendor" / "three.module.min.js"
# sha256 of build/three.module.min.js from the npm package three@0.160.1
THREE_SHA256 = "3e690ac7d180b0aadf0891bea39eec643e29e2d3e75c99b18689518665f69ba6"
ALLOWED_HOSTS = {"cdn.jsdelivr.net", "unpkg.com", "s3.amazonaws.com", "tiles.maps.eox.at",
                 "tiles.openfreemap.org", "maps.gstatic.com"}
MODULES = ["01-core.js", "02-airports.js", "03-terrain.js", "03b-osm.js", "04-scene.js", "05-airports3d.js", "05b-real3d.js", "06-aircraft.js",
           "07-physics.js", "08-input.js", "09-systems.js", "10-instruments.js", "11-game.js", "12-ui.js", "12b-desktop.js"]


def text_files():
    for folder in ("src", "public", "tools", "tests"):
        for path in (ROOT / folder).rglob("*"):
            if path.is_file() and path.suffix in {".js", ".html", ".css", ".py", ".txt", ".md", ".yaml"} and path != VENDOR:
                yield path
    for name in ("README.md", "render.yaml"):
        yield ROOT / name


class BuiltPage(unittest.TestCase):
    def setUp(self):
        self.page = PAGE.read_text(encoding="utf-8")

    def test_built_page_is_up_to_date(self):
        self.assertEqual(build.render(), self.page, "public/index.html is stale: run python3 tools/build.py")

    def test_every_plane_has_a_roll_rate_and_a_g_limit(self):
        # the stick is limited by these (see Aircraft.stick), so a plane without them would fly wildly
        src = (ROOT / "src" / "06-aircraft.js").read_text(encoding="utf-8")
        for plane in ("trainer", "aero", "bizjet", "liner"):
            block = src.split(f"id: '{plane}'", 1)[1].split("model:", 1)[0]
            self.assertRegex(block, r"rollRate: \d+", plane)
            self.assertRegex(block, r"gLimit: [\d.]+", plane)

    def test_content_list_for_the_windows_program_is_up_to_date(self):
        self.assertEqual(build.content_manifest(), (ROOT / "public" / "content.json").read_text(encoding="utf-8"),
                         "public/content.json is stale: run python3 tools/build.py")

    def test_windows_installer_matches_its_update_list(self):
        # installed copies read latest.yml to see if there is a newer version, and check the download against its sha512
        import base64, hashlib, json
        down = ROOT / "public" / "downloads"
        info = (down / "latest.yml").read_text(encoding="utf-8")
        version = json.loads((ROOT / "desktop" / "package.json").read_text(encoding="utf-8"))["version"]
        self.assertIn(f"version: {version}\n", info, "latest.yml is for another version than desktop/package.json: run npm run dist in desktop/")
        digest = base64.b64encode(hashlib.sha512((down / "Flying-Simulator-Setup.exe").read_bytes()).digest()).decode()
        self.assertIn(f"sha512: {digest}", info, "the installer changed without latest.yml: run npm run dist in desktop/")

    def test_every_module_is_in_the_page(self):
        self.assertEqual(build.PARTS, MODULES)
        for name in MODULES:
            self.assertIn(f"// ---- {name} ----", self.page)

    def test_three_comes_from_this_site_first(self):
        self.assertEqual(hashlib.sha256(VENDOR.read_bytes()).hexdigest(), THREE_SHA256)
        first = self.page.find("./vendor/three.module.min.js")
        self.assertGreater(first, 0)
        for cdn in ("cdn.jsdelivr.net/npm/three@0.160.1/", "unpkg.com/three@0.160.1/"):
            self.assertGreater(self.page.find(cdn), first, cdn + " must only be a fallback")

    def test_only_known_hosts(self):
        hosts = set(re.findall(r"https?://([a-zA-Z0-9.-]+)", self.page))
        self.assertTrue(hosts <= ALLOWED_HOSTS, hosts - ALLOWED_HOSTS)

    def test_never_fetches_from_github(self):
        for path in [PAGE]:
            low = path.read_text(encoding="utf-8").lower()
            for bad in ("github.com", "githubusercontent", "github.io", "jsdelivr.net/gh/"):
                self.assertNotIn(bad, low, f"{path.name} mentions {bad}")

    def test_javascript_parses(self):
        node = shutil.which("node")
        if not node:
            self.skipTest("node is not installed")
        scripts = {
            "main.mjs": re.search(r'<script type="module">(.*?)</script>', self.page, re.S).group(1),
            "pshid.js": re.search(r"<script>(.*?)</script>", self.page, re.S).group(1),
        }
        with tempfile.TemporaryDirectory() as tmp:
            for name, code in scripts.items():
                path = Path(tmp) / name
                path.write_text(code, encoding="utf-8")
                done = subprocess.run([node, "--check", str(path)], capture_output=True, text=True)
                self.assertEqual(done.returncode, 0, done.stderr)

    def test_page_has_every_screen(self):
        for element in ("view", "ov", "hud", "loading", "menu", "setup", "pause", "settings", "help", "mapview", "result", "bigmsg", "airportData"):
            self.assertIn(f'id="{element}"', self.page)
        for mode in ("free", "rings", "landing", "race"):
            self.assertIn(f'data-mode="{mode}"', self.page)


class AirportData(unittest.TestCase):
    def test_airports_parse(self):
        lines = (ROOT / "src" / "airports.txt").read_text(encoding="utf-8").strip().split("\n")
        self.assertGreater(len(lines), 4000)
        idents, runways = set(), 0
        for line in lines:
            f = line.split(";")
            self.assertEqual(len(f), 9, line[:60])
            lat, lon = float(f[4]), float(f[5])
            self.assertTrue(-90 <= lat <= 90 and -180 <= lon <= 180, f[0])
            self.assertIn(f[7], ("L", "M"))
            for rw in f[8].split("|"):
                g = rw.split(",")
                self.assertEqual(len(g), 10, f[0])
                runways += 1
            idents.add(f[0])
        self.assertGreater(runways, 6000)
        for ident in ("KSFO", "EGLL", "LOWI", "NZQN", "VQPR", "RJTT"):
            self.assertIn(ident, idents)


class ChatCopy(unittest.TestCase):
    """The standalone copy for a messaging app's games/ folder (tools/build.py --chat)."""
    SERVER = "https://chat-test.onrender.com"

    def setUp(self):
        self.page = build.render(build.chat_server(self.SERVER + "/"))

    def test_has_the_chat_and_its_server(self):
        self.assertIn("// ---- 13-chat.js ----", self.page)
        self.assertIn(f"const SERVER = \"{self.SERVER}\", GROUP = 'FLYING gamer';", self.page)
        for route in ("/api/login", "/api/sync", "/api/history", "/api/send", "/api/read", "/api/logout", "/healthz"):
            self.assertIn(route, self.page)
        site = PAGE.read_text(encoding="utf-8")
        self.assertNotIn("13-chat.js", site)  # the public site has no chat
        self.assertNotIn("FLYING gamer", site)

    def test_writes_as_a_game_not_as_the_website(self):
        self.assertNotIn("X-Chat-Client", self.page)
        self.assertIn("credentials: 'omit'", self.page)

    def test_three_comes_from_the_render_site_first(self):
        self.assertNotIn("./vendor/", self.page)  # a saved file has no folder next to it
        first = self.page.find(build.SITE + "/vendor/three.module.min.js")
        self.assertGreater(first, 0)
        for cdn in ("cdn.jsdelivr.net/npm/three@0.160.1/", "unpkg.com/three@0.160.1/"):
            self.assertGreater(self.page.find(cdn), first, cdn + " must only be a fallback")
        yaml = (ROOT / "render.yaml").read_text(encoding="utf-8")
        self.assertRegex(yaml, r"path: /vendor/\*\s+name: Access-Control-Allow-Origin\s+value: \"\*\"")

    def test_only_known_hosts_and_never_github(self):
        hosts = set(re.findall(r"https?://([a-zA-Z0-9.-]+)", self.page))
        allowed = ALLOWED_HOSTS | {"flying-simulator.onrender.com", "chat-test.onrender.com"}
        self.assertTrue(hosts <= allowed, hosts - allowed)
        for bad in ("github.com", "githubusercontent", "github.io", "jsdelivr.net/gh/"):
            self.assertNotIn(bad, self.page.lower())

    def test_javascript_parses(self):
        node = shutil.which("node")
        if not node:
            self.skipTest("node is not installed")
        code = re.search(r'<script type="module">(.*?)</script>', self.page, re.S).group(1)
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "chat.mjs"
            path.write_text(code, encoding="utf-8")
            done = subprocess.run([node, "--check", str(path)], capture_output=True, text=True)
            self.assertEqual(done.returncode, 0, done.stderr)

    def test_refuses_odd_servers(self):
        for bad in ("http://chat.example.com", "https://github.com", "https://x.github.io", "ftp://a.b", "https://a.b/path", ""):
            with self.assertRaises(SystemExit, msg=bad):
                build.chat_server(bad)
        self.assertEqual(build.chat_server("http://localhost:8080/"), "http://localhost:8080")


class NativeProgram(unittest.TestCase):
    """The native Windows program (Rust): the pieces around the code. The code's own tests run with `cargo test` in native/."""
    NATIVE = ROOT / "native"

    def test_update_list_matches_the_installer(self):
        import hashlib, json
        down = ROOT / "public" / "downloads" / "native"
        info = json.loads((down / "latest.json").read_text(encoding="utf-8"))
        version = re.search(r'^version\s*=\s*"([^"]+)"', (self.NATIVE / "Cargo.toml").read_text(encoding="utf-8"), re.M).group(1)
        self.assertEqual(info["version"], version, "latest.json is for another version than native/Cargo.toml: run python3 tools/build_native.py")
        data = (down / info["file"]).read_bytes()
        self.assertEqual(hashlib.sha256(data).hexdigest(), info["sha256"], "the installer changed without latest.json: run python3 tools/build_native.py")
        self.assertEqual(len(data), info["size"])
        self.assertLess(len(data), 95_000_000, "GitHub refuses files over 100 MB")
        self.assertEqual(data[:2], b"MZ")

    def test_installer_asks_where_to_install_and_can_uninstall(self):
        nsi = (self.NATIVE / "installer" / "installer.nsi").read_text(encoding="utf-8")
        for needle in ("MUI_PAGE_DIRECTORY", "WriteUninstaller", "GpuPreference=2", "/UPDATE", "RequestExecutionLevel user", "QuietUninstallString"):
            self.assertIn(needle, nsi)

    def test_no_secrets_and_no_chat_server_in_the_native_code(self):
        bad = re.compile("|".join(["X-Chat" + "-Client", "messaging" + "-app", "AI" + r"za[0-9A-Za-z_-]{20}", "@" + "gmail"]), re.I)
        for path in list((self.NATIVE / "src").glob("*")) + [self.NATIVE / "Cargo.toml", self.NATIVE / "build.rs"]:
            self.assertIsNone(bad.search(path.read_text(encoding="utf-8", errors="ignore")), f"{path}")

    def test_the_lock_file_is_kept_so_builds_repeat(self):
        self.assertTrue((self.NATIVE / "Cargo.lock").exists())

    def test_updates_only_come_from_the_games_own_site(self):
        src = (self.NATIVE / "src" / "update.rs").read_text(encoding="utf-8")
        self.assertIn("https://flying-simulator.onrender.com/downloads/native", src)
        self.assertNotIn("github", src.lower())

    def test_every_plane_has_the_same_numbers_as_the_web_version(self):
        # the numbers that make the planes fly must be the same in both versions
        js = (ROOT / "src" / "06-aircraft.js").read_text(encoding="utf-8")
        rs = (self.NATIVE / "src" / "planes.rs").read_text(encoding="utf-8")
        f = lambda x: x if "." in x else x + ".0"
        for m in re.finditer(r"mass: ([\d.e]+), S: ([\d.]+), b: ([\d.]+), c: ([\d.]+)", js):
            mass, area, span, chord = m.groups()
            self.assertIn(f"mass: {f(mass)}, s: {f(area)}, b: {f(span)}, c: {f(chord)}", rs)
        for rr in ("45.0", "360.0", "42.0", "20.0"):
            self.assertIn(f"roll_rate: {rr}", rs)


class SteamVersion(unittest.TestCase):
    """The Steam version of the native game: its scripts, its achievements and the rules it has to follow."""
    STEAM = ROOT / "steam"
    NATIVE = ROOT / "native"

    def test_achievements_in_the_guide_match_the_code(self):
        code = re.findall(r'Def \{ id: "([A-Z_]+)", title: "([^"]+)", text: "([^"]+)" \}', (self.NATIVE / "src" / "achievements.rs").read_text(encoding="utf-8"))
        guide = (self.STEAM / "ACHIEVEMENTS.md").read_text(encoding="utf-8")
        self.assertEqual(len(code), 9)
        for ident, title, text in code:
            self.assertIn(f"| `{ident}` | {title} | {text} |", guide)

    def test_steam_is_a_feature_and_not_the_default(self):
        cargo = (self.NATIVE / "Cargo.toml").read_text(encoding="utf-8")
        self.assertRegex(cargo, r"(?m)^steam = \[\"dep:steamworks\"\]")
        self.assertNotRegex(cargo, r"(?m)^default\s*=")
        self.assertRegex(cargo, r"steamworks = \{[^}]*optional = true")

    def test_steam_version_does_not_update_itself(self):
        src = (self.NATIVE / "src" / "update.rs").read_text(encoding="utf-8")
        self.assertIn("crate::steam::ENABLED", src)

    def test_the_program_is_started_through_steam_only_with_a_real_app_id(self):
        src = (self.NATIVE / "src" / "steam.rs").read_text(encoding="utf-8")
        self.assertIn("app_id.txt", src)
        self.assertIn("TEST_APP_ID: u32 = 480", src)

    def test_steam_scripts_name_both_depots_and_never_set_live(self):
        sys.path.insert(0, str(ROOT / "tools"))
        import package_steam
        for preview in (True, False):
            vdf = package_steam.vdf_app_build(1234560, 1234561, 1234562, "x", preview)
            self.assertIn('"AppID" "1234560"', vdf)
            self.assertIn('"1234561"', vdf)
            self.assertIn('"1234562"', vdf)
            self.assertIn('"windows/*"', vdf)
            self.assertIn('"linux/*"', vdf)
            self.assertIn('"SetLive" ""', vdf)
            self.assertIn(f'"Preview" "{1 if preview else 0}"', vdf)
            self.assertEqual(vdf.count("{"), vdf.count("}"))

    def test_valves_library_is_never_committed(self):
        ignored = (ROOT / ".gitignore").read_text(encoding="utf-8")
        self.assertIn("steam/content/", ignored)
        self.assertIn("steam/prebuilt/", ignored)
        tracked = subprocess.run(["git", "ls-files"], cwd=ROOT, capture_output=True, text=True).stdout.split("\n")
        for name in tracked:
            self.assertFalse(name.endswith(("steam_api64.dll", "libsteam_api.so", "steam_appid.txt")), name)
            self.assertFalse(name.startswith("steam/content/"), name)

    def test_the_guide_is_honest_about_what_was_not_tested(self):
        guide = (self.STEAM / "README.md").read_text(encoding="utf-8")
        self.assertIn("I have **not** run it on a Deck", guide)
        self.assertIn("No sound yet", guide)



class NoPrivateData(unittest.TestCase):
    def test_no_emails_or_secrets(self):
        email = re.compile(r"[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.(com|net|org|io|dev|edu|co)\b")
        secret = re.compile(r"(api[_-]?key|secret[_-]?key|password|passwd|access[_-]?token)\s*[:=]\s*['\"][^'\"]{6,}", re.I)
        for path in text_files():
            if not path.exists():
                continue
            text = path.read_text(encoding="utf-8", errors="ignore")
            if path.name != "test_game.py":
                self.assertIsNone(email.search(text), f"email address in {path}")
            self.assertIsNone(secret.search(text), f"possible secret in {path}")


if __name__ == "__main__":
    unittest.main()
