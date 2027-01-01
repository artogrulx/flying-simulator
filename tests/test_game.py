"""Checks for the built page. Run from the repository root:  python3 -m unittest discover tests"""
import hashlib
import json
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
ALLOWED_HOSTS = {"api.met.no", "cdn.jsdelivr.net", "unpkg.com", "s3.amazonaws.com", "tiles.maps.eox.at",
                 "tiles.openfreemap.org", "maps.gstatic.com"}
MODULES = ["01-core.js", "02-airports.js", "03-terrain.js", "03b-osm.js", "04-scene.js", "05-airports3d.js", "05b-real3d.js", "06-aircraft.js", "06b-life.js",
           "07-physics.js", "08-input.js", "09-systems.js", "10-instruments.js", "11-game.js", "11b-career.js", "11c-cockpit.js", "12-ui.js", "12b-desktop.js"]


def text_files():
    for folder in ("src", "public", "tools", "tests", "itch", "steam", "deb"):
        for path in (ROOT / folder).rglob("*"):
            if path.is_file() and path.suffix in {".js", ".html", ".css", ".py", ".txt", ".md", ".yaml", ".xml", ".desktop"} and path != VENDOR:
                yield path
    for name in ("README.md", "render.yaml"):
        yield ROOT / name


class CareerData(unittest.TestCase):
    """src/career.txt: the missions, ranks and achievements that both games read."""
    KINDS = {"climb", "circuit", "land", "route", "rings", "race", "glide", "tour", "drop"}

    def setUp(self):
        self.rows = [l.split(";") for l in (ROOT / "src" / "career.txt").read_text(encoding="utf-8").splitlines() if l.strip() and l[0] != "#"]
        self.airports = {l.split(";")[0]: l for l in (ROOT / "src" / "airports.txt").read_text(encoding="utf-8").splitlines() if ";" in l}

    def test_every_mission_can_be_flown(self):
        page = (ROOT / "src" / "page.html").read_text(encoding="utf-8")
        weather = set(re.findall(r'value="(\w+)"', re.search(r'id="wxSel">(.*?)</select>', page, re.S).group(1)))
        winds = set(re.findall(r'value="(\w+)"', re.search(r'id="windSel">(.*?)</select>', page, re.S).group(1)))
        chapters = {r[1] for r in self.rows if r[0] == "chapter"}
        missions = [r for r in self.rows if r[0] == "mission"]
        self.assertEqual(len({m[1] for m in missions}), len(missions), "mission names must differ")
        for m in missions:
            self.assertEqual(len(m), 16, m[1])
            self.assertIn(m[2], chapters)
            self.assertIn(m[4], self.KINDS)
            self.assertIn(m[5], {"trainer", "aero", "bizjet", "liner"})
            self.assertIn(m[6], self.airports, m[1])
            if m[7]:
                self.assertRegex(self.airports[m[6]], rf"(?<![0-9A-Z]){m[7]}(?![0-9A-Z])", m[1] + " runway")
            if m[8]:
                self.assertIn(m[8], self.airports)
            self.assertEqual(bool(m[8]), m[4] == "route", m[1])
            self.assertTrue(0 <= float(m[9]) <= 24)
            self.assertIn(m[10], weather - {"live"})
            self.assertIn(m[11], winds)
            self.assertGreater(int(m[13]), 0)
            self.assertEqual(bool(m[14]), m[4] in ("tour", "drop"), m[1])

    def test_ranks_rise_and_awards_are_used(self):
        xp = [int(r[1]) for r in self.rows if r[0] == "rank"]
        self.assertEqual(xp, sorted(set(xp)))
        self.assertEqual(xp[0], 0)
        ids = [r[1] for r in self.rows if r[0] == "award"]
        self.assertEqual(len(ids), len(set(ids)))
        code = "".join((ROOT / "src" / n).read_text(encoding="utf-8") for n in MODULES)
        used = set(re.findall(r"unlock\('([A-Z_]+)'\)", code))
        self.assertEqual(used, set(ids), "every achievement can be earned, and every one the game gives is in the list")

    def test_daily_airports_exist(self):
        for r in self.rows:
            if r[0] == "daily":
                for ident in r[2].split(","):
                    self.assertIn(ident, self.airports)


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


class SharpPicture(unittest.TestCase):
    """The guard that draws fewer pixels on slow computers must never turn the picture into blocks."""

    SIM = """
const lim = (v, a, b) => Math.min(b, Math.max(a, v)), clamp = lim;
const settings = { quality: 'low', sharp: 'auto' }, saved = {}, store = { get: (k, f) => saved[k] ?? f, set: (k, v) => { saved[k] = v; } };
const canvas = { width: 0, height: 0 }, renderer = { setPixelRatio() {}, setSize() {} }, innerWidth = 1366, innerHeight = 768; let pixelScale = 1;
GUARD
const fly = (mode, model, secs = 90) => { settings.sharp = mode; Sharp.reset(); let T = 0, n = 0, low = 1; while (T < secs) { const d = model(Sharp.scale, T, n++); Sharp.step(d, true); T += d; low = Math.min(low, Sharp.scale); } return [low, Sharp.scale]; };
console.log(JSON.stringify({
  fast: fly('auto', () => 1 / 60), code: fly('auto', () => 0.045), chip: fly('auto', s => 0.02 + 0.12 * s * s),
  stutter: fly('auto', (s, T, n) => n % 12 ? 1 / 60 : 0.3), recovers: fly('auto', (s, T) => T < 20 ? 0.01 + 0.05 * s * s : 0.005 + 0.015 * s * s),
  full: fly('full', s => 0.02 + 0.12 * s * s), fastest: fly('fast', s => 0.02 + 0.12 * s * s),
}));
"""

    def test_it_stays_sharp_enough_and_comes_back(self):
        node = shutil.which("node")
        if not node:
            self.skipTest("node is not installed")
        src = (ROOT / "src" / "04-scene.js").read_text(encoding="utf-8")
        part = src[src.index("const Sharp = (() => {"):src.index("function applyQuality() {")]
        done = subprocess.run([node, "-e", self.SIM.replace("GUARD", part)], capture_output=True, text=True)
        self.assertEqual(done.returncode, 0, done.stderr)
        r = json.loads(done.stdout)
        self.assertEqual(r["fast"], [1, 1])
        self.assertEqual(r["stutter"], [1, 1], "loading stutters are no reason to draw fewer pixels")
        self.assertEqual(r["code"][1], 1, "fewer pixels did not help, so it goes back to the sharp picture")
        self.assertEqual(r["chip"], [0.8, 0.8], "never below 80% on Automatic")
        self.assertEqual(r["recovers"][1], 1)
        self.assertEqual(r["full"], [1, 1])
        self.assertEqual(r["fastest"], [0.5, 0.5])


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
        career = (self.NATIVE.parent / "src" / "career.txt").read_text(encoding="utf-8")
        code = re.findall(r"(?m)^award;([A-Z0-9_]+);([^;]+);([^;\n]+)", career)
        guide = (self.STEAM / "ACHIEVEMENTS.md").read_text(encoding="utf-8")
        self.assertEqual(len(code), 30)
        self.assertIn("career.txt", (self.NATIVE / "src" / "career.rs").read_text(encoding="utf-8"))
        for ident, title, text in code:
            self.assertIn(f"| `{ident}` | {title} | {text} |", guide)

    def test_steam_is_a_feature_and_not_the_default(self):
        cargo = (self.NATIVE / "Cargo.toml").read_text(encoding="utf-8")
        self.assertRegex(cargo, r"(?m)^steam = \[\"dep:steamworks\"\]")
        self.assertNotRegex(cargo, r"(?m)^default\s*=")
        self.assertRegex(cargo, r"steamworks = \{[^}]*optional = true")

    def test_steam_version_does_not_update_itself(self):
        src = (self.NATIVE / "src" / "update.rs").read_text(encoding="utf-8")
        self.assertIn('pub const STORE_BUILD: bool = cfg!(feature = "steam")', src)
        self.assertEqual(src.count("STORE_BUILD"), 3)  # the definition and the two places that switch the updater off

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
        self.assertIn("not heard on real speakers", guide)



class Sound(unittest.TestCase):
    """The sound of the native game is made by the program: no sound files, one place for it, tested, with a volume setting."""
    NATIVE = ROOT / "native"

    def test_no_sound_files_are_shipped(self):
        for path in (ROOT / "native").rglob("*"):
            if "target" in path.parts:
                continue
            self.assertNotIn(path.suffix.lower(), {".wav", ".mp3", ".ogg", ".flac"}, path)

    def test_the_sound_maker_has_its_own_tests_and_both_backends(self):
        src = (self.NATIVE / "src" / "audio.rs").read_text(encoding="utf-8")
        self.assertGreaterEqual(src.count("#[test]"), 10)
        self.assertIn("mod backend", src)
        self.assertIn("libpulse-simple", src)
        self.assertIn("default_output_device", src)

    def test_sound_libraries_are_only_dependencies_where_they_are_used(self):
        cargo = (self.NATIVE / "Cargo.toml").read_text(encoding="utf-8")
        self.assertRegex(cargo, r"(?s)\[target\.'cfg\(windows\)'\.dependencies\].*cpal = \{ version = \"0\.18\", default-features = false \}")
        self.assertRegex(cargo, r"(?s)\[target\.'cfg\(target_os = \"linux\"\)'\.dependencies\]\s*libloading")

    def test_there_is_a_volume_setting_that_the_menu_and_pause_window_show(self):
        menu = (self.NATIVE / "src" / "menu.rs").read_text(encoding="utf-8")
        self.assertIn("volume", (self.NATIVE / "src" / "settings.rs").read_text(encoding="utf-8"))
        self.assertIn('slide(ui, "Volume", &mut v', menu)
        pause = menu[menu.index("fn pause_page"):]
        self.assertIn("volume", pause[:pause.index("\n    }\n")])

    def test_sound_is_off_in_automatic_test_runs(self):
        app = (self.NATIVE / "src" / "app.rs").read_text(encoding="utf-8")
        self.assertIn('args.selftest || args.shot.is_some()', app)
        self.assertIn("FLYSIM_AUDIO", app)


class ItchVersion(unittest.TestCase):
    """The itch.io version of the native game: its script, its pages and the rules it has to follow."""
    ITCH = ROOT / "itch"

    def setUp(self):
        sys.path.insert(0, str(ROOT / "tools"))
        import package_itch
        self.pi = package_itch

    def test_itch_is_a_feature_and_switches_the_updater_off(self):
        cargo = (ROOT / "native" / "Cargo.toml").read_text(encoding="utf-8")
        self.assertRegex(cargo, r"(?m)^itch = \[\]")
        self.assertNotRegex(cargo, r"(?m)^default\s*=")
        src = (ROOT / "native" / "src" / "update.rs").read_text(encoding="utf-8")
        self.assertIn('cfg!(feature = "itch")', src)

    def test_butler_commands_name_the_channels_and_hold_no_key(self):
        cmds = self.pi.butler_commands("someone/flying-simulator", "0.2.0", "/x/content/linux", "/x/Flying-Simulator-Native-Setup.exe")
        self.assertEqual(len(cmds), 2)
        self.assertEqual([c[3] for c in cmds], ["someone/flying-simulator:windows", "someone/flying-simulator:linux"])
        self.assertEqual(cmds[0][2], "/x/Flying-Simulator-Native-Setup.exe", "Windows gets the installer, not a zip or a folder")
        for c in cmds:
            self.assertEqual(c[:2], ["butler", "push"])
            self.assertEqual(c[-2:], ["--userversion", "0.2.0"])
            self.assertNotIn("login", c)
            self.assertFalse(any("key" in part.lower() for part in c))

    def test_the_push_target_must_look_like_user_slash_game(self):
        for ok in ("a/b", "my-name/flying_simulator", "A1/B2"):
            self.assertTrue(self.pi.valid_target(ok), ok)
        for bad in ("", None, "nogame", "a/b/c", "a b/c", "a/b;rm", "https://x.itch.io/g", "../x/y"):
            self.assertFalse(self.pi.valid_target(bad), bad)

    def test_itch_manifest_starts_the_right_program(self):
        for exe in ("FlyingSimulator.exe", "FlyingSimulator"):
            m = self.pi.itch_toml(exe)
            self.assertIn("[[actions]]", m)
            self.assertIn(f'path = "{exe}"', m)

    def test_the_version_comes_from_cargo(self):
        self.assertRegex(self.pi.version(), r"^\d+\.\d+\.\d+$")

    def test_page_text_fits_itch_and_is_honest(self):
        page = (self.ITCH / "PAGE.md").read_text(encoding="utf-8")
        short = re.search(r"## Short description[^\n]*\n([^\n]+)", page).group(1)
        self.assertLessEqual(len(short), 100)
        self.assertIn("Honest limits", page)
        self.assertIn("not signed", page)
        self.assertIn("butler login", page)
        # every aircraft named on the page exists in the game
        planes = (ROOT / "native" / "src" / "planes.rs").read_text(encoding="utf-8")
        self.assertEqual(len(re.findall(r'id: "(?:trainer|aero|bizjet|liner)"', planes)), 4)
        self.assertNotIn("bush", page.lower())
        self.assertIn("Flying-Simulator-Native-Setup.exe", page)
        self.assertNotIn("windows.zip", page, "the Windows game is an installer, not a zip")

    def test_cover_images_have_the_size_itch_wants(self):
        from PIL import Image
        self.assertEqual(Image.open(self.ITCH / "store" / "cover-630x500.png").size, (630, 500))
        self.assertEqual(Image.open(self.ITCH / "store" / "cover-1260x1000.png").size, (1260, 1000))
        self.assertGreaterEqual(len(list((self.ITCH / "store" / "screenshots").glob("*.png"))), 3)

    def test_the_programs_are_built_not_committed(self):
        ignored = (ROOT / ".gitignore").read_text(encoding="utf-8")
        for folder in ("itch/prebuilt/", "itch/content/", "itch/output/"):
            self.assertIn(folder, ignored)
        tracked = subprocess.run(["git", "ls-files"], cwd=ROOT, capture_output=True, text=True).stdout.split("\n")
        for name in tracked:
            self.assertFalse(name.startswith(("itch/prebuilt/", "itch/content/", "itch/output/")), name)



class DebPackage(unittest.TestCase):
    """The Debian package: its menu entry, AppStream data (long description, screenshots), control file and the published file."""
    DEB = ROOT / "deb"
    LINUX = ROOT / "public" / "downloads" / "linux"

    def setUp(self):
        sys.path.insert(0, str(ROOT / "tools"))
        import package_deb
        self.pd = package_deb

    def test_appstream_data_has_a_long_description_and_screenshots_from_the_render_site(self):
        import xml.etree.ElementTree as ET
        root = ET.parse(self.DEB / "io.github.artogrulx.FlyingSimulator.metainfo.xml").getroot()
        self.assertEqual(root.findtext("id"), "io.github.artogrulx.FlyingSimulator")
        self.assertTrue(root.findtext("summary"))
        self.assertGreaterEqual(len(root.findall("description/p")), 3)
        self.assertGreaterEqual(len(root.findall("description/ul/li")), 5)
        shots = [i.text for i in root.findall("screenshots/screenshot/image")]
        self.assertEqual(len(shots), 5)
        for url in shots:
            self.assertTrue(url.startswith("https://flying-simulator.onrender.com/store/"), url)
            self.assertNotIn("github", url)
            self.assertTrue((ROOT / "public" / "store" / url.rsplit("/", 1)[1]).is_file(), url)
        self.assertEqual(root.find("releases/release").get("version"), self.pd.version())
        self.assertEqual(len(root.findall("screenshots/screenshot[@type='default']")), 1)

    def test_menu_entry_starts_the_installed_program_with_its_icon(self):
        text = (self.DEB / "flying-simulator.desktop").read_text(encoding="utf-8")
        self.assertIn("Exec=/usr/games/flying-simulator", text)
        self.assertIn("Icon=flying-simulator", text)
        self.assertRegex(text, r"Categories=Game;Simulation;")
        self.assertIn("StartupWMClass=flying-simulator", text)
        # the window must announce the same name, or the icon does not match in the task bar
        self.assertIn('with_app_id("flying-simulator")', (ROOT / "native" / "src" / "main.rs").read_text(encoding="utf-8"))

    def test_control_file_is_complete(self):
        c = self.pd.control_text("1.2.3", 42)
        for field in ("Package: flying-simulator", "Version: 1.2.3", "Section: games", "Architecture: amd64", "Installed-Size: 42",
                      "Maintainer: ", "Depends: libc6 (>= 2.30)", "Recommends: ", "Homepage: https://flying-simulator.onrender.com", "Description: "):
            self.assertIn(field, c)
        body = c.split("Description: ", 1)[1].split("\n")[1:]
        self.assertGreater(len(body), 8)
        self.assertTrue(all(l.startswith(" ") for l in body if l), "every line of the long description starts with a space")
        self.assertTrue(c.endswith("\n"))

    def test_changelog_lines_are_short_and_the_newest_entry_is_this_version(self):
        text = self.pd.changelog_text()
        self.assertTrue(text.startswith(f"flying-simulator ({self.pd.version()}) unstable; urgency=low"))
        self.assertLessEqual(max(len(l) for l in text.split("\n") if not l.startswith(" -- ")), 80)  # the signature line is allowed to be long

    def test_the_package_has_no_updater_and_no_steam_files(self):
        src = (ROOT / "native" / "src" / "update.rs").read_text(encoding="utf-8")
        self.assertIn('cfg!(feature = "deb")', src)
        self.assertRegex((ROOT / "native" / "Cargo.toml").read_text(encoding="utf-8"), r"(?m)^deb = \[\]")

    def test_the_published_package_matches_latest_json_and_this_version(self):
        info = json.loads((self.LINUX / "latest.json").read_text(encoding="utf-8"))
        self.assertEqual(info["version"], self.pd.version(), "run python3 tools/package_deb.py --publish")
        deb = self.LINUX / info["file"]
        data = deb.read_bytes()
        self.assertEqual(hashlib.sha256(data).hexdigest(), info["sha256"])
        self.assertEqual(len(data), info["size"])
        self.assertEqual([p.name for p in self.LINUX.glob("*.deb")], [info["file"]], "only the newest .deb is kept")
        self.assertTrue(data.startswith(b"!<arch>\n"))

    @unittest.skipUnless(shutil.which("dpkg-deb"), "dpkg-deb is not installed")
    def test_the_published_package_has_the_right_files(self):
        info = json.loads((self.LINUX / "latest.json").read_text(encoding="utf-8"))
        deb = str(self.LINUX / info["file"])
        field = lambda f: subprocess.run(["dpkg-deb", "-f", deb, f], capture_output=True, text=True).stdout.strip()
        self.assertEqual(field("Package"), "flying-simulator")
        self.assertEqual(field("Version"), self.pd.version())
        files = subprocess.run(["dpkg-deb", "-c", deb], capture_output=True, text=True).stdout
        for want in ("./usr/games/flying-simulator", "./usr/share/applications/flying-simulator.desktop",
                     "./usr/share/metainfo/io.github.artogrulx.FlyingSimulator.metainfo.xml", "./usr/share/man/man6/flying-simulator.6.gz",
                     "./usr/share/doc/flying-simulator/copyright", "./usr/share/doc/flying-simulator/changelog.gz",
                     "./usr/share/icons/hicolor/256x256/apps/flying-simulator.png", "./usr/share/icons/hicolor/16x16/apps/flying-simulator.png"):
            self.assertIn(want, files)
        self.assertRegex(files, r"-rwxr-xr-x root/root\s+\d+ [\d-]+ [\d:]+ \./usr/games/flying-simulator")
        self.assertNotIn("steam_api", files)
        self.assertNotIn("libsteam", files)

    def test_man_page_and_licence_list_exist(self):
        man = (self.DEB / "flying-simulator.6").read_text(encoding="utf-8")
        self.assertTrue(man.startswith(".TH FLYING-SIMULATOR 6"))
        for flag in ("--fullscreen", "--quality", "--airport", "--plane", "--version"):
            self.assertIn(flag.replace("-", "\\-"), man)
        self.assertIn("Format: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/", (self.DEB / "copyright").read_text(encoding="utf-8"))

    def test_built_files_are_not_committed_except_the_published_package(self):
        ignored = (ROOT / ".gitignore").read_text(encoding="utf-8")
        for folder in ("deb/prebuilt/", "deb/build/", "deb/output/"):
            self.assertIn(folder, ignored)
        tracked = subprocess.run(["git", "ls-files"], cwd=ROOT, capture_output=True, text=True).stdout.split("\n")
        for name in tracked:
            self.assertFalse(name.startswith(("deb/prebuilt/", "deb/build/", "deb/output/")), name)

    def test_the_itch_page_text_lists_the_deb_as_a_linux_upload(self):
        page = (ROOT / "itch" / "PAGE.md").read_text(encoding="utf-8")
        self.assertIn("add four files", page)
        self.assertIn("amd64.deb", page)
        self.assertIn("--with-deb", page)
        self.assertIn("linux-deb", page)
        self.assertNotIn("Optional: `flying-simulator", page)
        self.assertIn("flying-simulator-itch/deb/output/", (ROOT / "tools" / "package_itch.py").read_text(encoding="utf-8"))  # the handover zip carries the .deb

    def test_the_itch_upload_can_include_the_deb(self):
        import package_itch
        cmds = package_itch.butler_commands("a/b", "0.2.0", "/x", "/y/Setup.exe", "/y/p.deb")
        self.assertEqual(len(cmds), 3)
        self.assertEqual(cmds[2][3], "a/b:linux-deb")
        self.assertEqual(len(package_itch.butler_commands("a/b", "0.2.0", "/x", "/y/Setup.exe")), 2)
        web = package_itch.butler_commands("a/b", "0.2.0", "/x", "/y/Setup.exe", None, "/y/g.zip")
        self.assertEqual([c[3] for c in web], ["a/b:windows", "a/b:linux", "a/b:html5"])



class ItchHelperPage(unittest.TestCase):
    """The page with a Copy button for every field of the itch.io form."""

    def setUp(self):
        sys.path.insert(0, str(ROOT / "tools"))
        import make_itch_helper
        self.m = make_itch_helper
        self.page = self.m.build(images=False)
        self.md = (ROOT / "itch" / "PAGE.md").read_text(encoding="utf-8")

    def copy_values(self):
        import html as h
        return [h.unescape(v) for v in re.findall(r'data-(?:copy|plain)="([^"]*)"', self.page)]

    def test_every_field_of_the_form_has_a_copy_button_with_the_exact_text(self):
        secs = self.m.sections(self.md)
        values = self.copy_values()
        self.assertIn(self.m.section(secs, "Title").strip(), values)
        short = self.m.section(secs, "Short description").strip()
        self.assertIn(short, values)
        self.assertLessEqual(len(short), 100)
        desc = self.m.section(secs, "Description").strip("\n")
        limits = self.m.section(secs, "Honest limits").strip("\n")
        self.assertIn(desc + "\n\n**Honest limits**\n" + limits, values)
        for tag in ("flight-simulator", "controller-support", "singleplayer"):
            self.assertIn(tag, values)
        self.assertIn("flying-simulator", values)
        self.assertIn("Linux .deb (Debian, Ubuntu)", values)
        self.assertTrue(any(v.startswith("sudo apt install ./flying-simulator_") for v in values))
        self.assertGreaterEqual(self.page.count("data-copy="), 17)

    def test_the_long_description_matches_what_the_game_has(self):
        desc = self.m.section(self.m.sections(self.md), "Description")
        words = len(desc.split())
        self.assertGreaterEqual(words, 1200, "the description is meant to be long")
        self.assertGreaterEqual(desc.count("**"), 100, "and full of bold text")
        src = ROOT / "src"
        air = (src / "06-aircraft.js").read_text(encoding="utf-8")
        lv = air[air.index("const PLANE_LIVERIES = {"):]
        lv = lv[:lv.index("\n};")]
        schemes = len(re.findall(r"\bname:", lv))
        self.assertIn(f"**{schemes} paint schemes**", desc)
        page = (src / "page.html").read_text(encoding="utf-8")
        wx = re.search(r'id="wxSel">(.*?)</select>', page, re.S).group(1)
        self.assertEqual(wx.count("<option") - wx.count('value="live"'), 9)
        self.assertIn("**Nine kinds of weather:**", desc)
        career = (src / "career.txt").read_text(encoding="utf-8")
        for kind, words in (("mission", "missions"), ("award", "achievements"), ("rank", "ranks")):
            n = len(re.findall(rf"(?m)^{kind};", career))
            self.assertIn(f"**{n} {words}**", desc)
        airports = (src / "airports.txt").read_text(encoding="utf-8")
        codes = re.findall(r"\(([A-Z]{4})\)", desc)
        self.assertGreaterEqual(len(codes), 6)
        for ident in codes:
            self.assertRegex(airports, rf"(?m)^{ident};", ident + " is not in the game's airport list")
        for key, label in (("free", "Free flight"), ("rings", "Rings"), ("landing", "Landing challenge"), ("race", "Race")):
            self.assertIn(f'data-mode="{key}"', page)
            self.assertIn(f"**{label}", desc)
        for name in ("Sparrow T1", "Kestrel X", "Swift Jet", "Albatross Liner"):
            self.assertIn(f"**{name}**", desc)
        self.assertNotIn("bush", desc.lower())

    def test_the_install_instructions_match_the_real_files_and_commands(self):
        secs = self.m.sections(self.md)
        raw = self.m.section(secs, "Download and install")
        v = self.m.package_itch.version()
        text = raw.replace("<version>", v)
        self.assertIn(text, self.copy_values(), "the helper must offer the instructions with the version filled in")
        self.assertNotIn("<version>", text)
        for needle in ("Flying-Simulator-Native-Setup.exe", f"flying-simulator_{v}_amd64.deb", f"Flying-Simulator-{v}-linux.tar.gz",
                       f"sudo apt install ./flying-simulator_{v}_amd64.deb", "sudo apt remove flying-simulator", "./FlyingSimulator",
                       "More info", "Run anyway", "log.txt"):
            self.assertIn(needle, text)
        self.assertNotIn("**", text, "plain text: no Markdown marks")
        # what the installer script really does
        nsi = (ROOT / "native" / "installer" / "installer.nsi").read_text(encoding="utf-8")
        self.assertIn("RequestExecutionLevel user", nsi)       # no administrator password
        self.assertIn("Add a shortcut on the desktop", nsi)
        self.assertIn("Uninstall.exe", nsi)
        deb = (ROOT / "tools" / "package_deb.py").read_text(encoding="utf-8")
        self.assertIn('PKG = "flying-simulator"', deb)     # the package name in "sudo apt remove flying-simulator"
        self.assertIn("usr/games/{PKG}", deb)             # the command name the instructions tell people to type

    def test_the_tags_are_at_most_ten_and_not_repeated(self):
        kind = self.m.section(self.m.sections(self.md), "Classification and tags")
        tags = [x.strip() for x in re.search(r"- Tags: (.+)", kind).group(1).split(",")]
        spare = [x.strip() for x in re.search(r"- Spare tags[^:]*: (.+)", kind).group(1).split(",")]
        self.assertLessEqual(len(tags), 10)
        self.assertEqual(len(tags), len(set(tags)))
        self.assertFalse(set(tags) & set(spare))
        for x in tags + spare:
            self.assertRegex(x, r"^[a-z0-9-]+$")
        values = self.copy_values()
        for x in tags + spare:
            self.assertIn(x, values)

    def test_the_description_is_also_there_as_formatted_text(self):
        self.assertIn('id="preview"', self.page)
        self.assertIn("<strong>Fly anywhere on Earth.</strong>", self.page)
        self.assertIn("<h3>The world</h3>", self.page)
        self.assertIn("<td><strong>Sparrow T1</strong></td>", self.page)
        self.assertEqual(self.page.count("<table><thead>"), 2)  # the aircraft and the keys (the uploads table is a plain one)
        self.assertGreaterEqual(self.page.count("<h3>"), 10)
        self.assertEqual(self.page.count('class="copyhtml"'), 1)

    def test_markdown_converter(self):
        out = self.m.md_to_html("**Bold.** text with `code` and [a link](https://example.org/x)\n- one\n- two\n\nnext <b>")
        self.assertIn("<strong>Bold.</strong>", out)
        self.assertIn("<code>code</code>", out)
        self.assertIn('<a href="https://example.org/x">a link</a>', out)
        self.assertIn("<ul><li>one</li><li>two</li></ul>", out)
        self.assertIn("next &lt;b&gt;", out)
        rich = self.m.md_to_html("### Head\n- one\n\n| A | B |\n| --- | --- |\n| **x** | y |\n\ntext\n---\nmore")
        self.assertIn("<h3>Head</h3>", rich)
        self.assertIn("<table><thead><tr><th>A</th><th>B</th></tr></thead><tbody><tr><td><strong>x</strong></td><td>y</td></tr></tbody></table>", rich)
        self.assertIn("<hr>", rich)

    def test_the_page_is_one_file_that_loads_nothing_from_the_internet(self):
        self.assertNotRegex(self.page, r'(?i)<(script|link|img|iframe)[^>]+(src|href)="https?://')
        self.assertNotIn("fetch(", self.page)
        self.assertNotIn("XMLHttpRequest", self.page)
        self.assertIn("navigator.clipboard", self.page)
        self.assertIn("execCommand", self.page)  # for browsers that do not allow the clipboard from this kind of page

    def test_each_upload_file_has_a_download_button_and_a_copy_link_on_the_render_site(self):
        v = self.m.package_itch.version()
        for name, folder in (("Flying-Simulator-Native-Setup.exe", "native"), (f"Flying-Simulator-{v}-linux.tar.gz", "itch"), (f"flying-simulator_{v}_amd64.deb", "linux"), ("Flying-Simulator-browser.zip", "itch")):
            url = f"https://flying-simulator.onrender.com/downloads/{folder}/{name}"
            self.assertIn(f'href="{url}" download="{name}"', self.page)
            self.assertIn(f'data-copy="{url}"', self.page)
            self.assertTrue((ROOT / "public" / "downloads" / folder / name).is_file(), f"{name} is not in public/downloads/{folder}/")
        self.assertNotIn("windows.zip", self.page, "the Windows game is an installer, not a zip")
        self.assertNotIn("github", self.page.lower().replace("github.io", ""))

    def test_the_windows_upload_is_the_installer_of_this_version(self):
        v = self.m.package_itch.version()
        info = json.loads((ROOT / "public" / "downloads" / "native" / "latest.json").read_text(encoding="utf-8"))
        self.assertEqual(info["version"], v, "run python3 tools/build_native.py")
        self.assertEqual(self.m.package_itch.find_installer(v), str(ROOT / "public" / "downloads" / "native" / "Flying-Simulator-Native-Setup.exe"))
        self.assertIsNone(self.m.package_itch.find_installer("9.9.9"))
        data = (ROOT / "public" / "downloads" / "native" / "Flying-Simulator-Native-Setup.exe").read_bytes()
        self.assertEqual(data[:2], b"MZ")  # a Windows program, not an archive

    def test_the_published_itch_downloads_are_the_linux_tarball_and_the_browser_zip_only(self):
        import tarfile
        v = self.m.package_itch.version()
        folder = ROOT / "public" / "downloads" / "itch"
        self.assertEqual(sorted(p.name for p in folder.iterdir()), sorted([f"Flying-Simulator-{v}-linux.tar.gz", "Flying-Simulator-browser.zip"]), "no Windows zip: Windows gets the installer")
        with tarfile.open(folder / f"Flying-Simulator-{v}-linux.tar.gz") as tf:
            members = {m.name: m for m in tf.getmembers()}
        self.assertTrue(members["Flying-Simulator/FlyingSimulator"].mode & 0o111, "the Linux program must stay executable")
        self.assertIn("Flying-Simulator/.itch.toml", members)
        for n in members:
            self.assertNotIn("steam", n.lower())

    def test_the_browser_zip_is_the_current_web_game_with_index_html_at_the_top(self):
        import zipfile
        site = ROOT / "public"
        with zipfile.ZipFile(ROOT / "public" / "downloads" / "itch" / "Flying-Simulator-browser.zip") as z:
            names = z.namelist()
            self.assertIn("index.html", names, "itch.io needs index.html at the top of the zip")
            self.assertEqual(z.read("index.html"), (site / "index.html").read_bytes(), "the web game changed: run python3 tools/package_itch.py --publish")
            for n in ("vendor/three.module.min.js", "vendor/draco/draco_decoder.wasm", "vendor/tiles3d-0.3.46.module.js"):
                self.assertIn(n, names)
                self.assertEqual(z.read(n), (site / n).read_bytes())
            blob = b"".join(z.read(n) for n in names if n.endswith((".html", ".js")))
        self.assertNotIn(b"X-Chat-" + b"Client", blob)
        self.assertNotIn(("messaging" + "-app-").encode(), blob)
        self.assertFalse(any(n.startswith("downloads/") for n in names), "the downloads must not be inside the browser game")
        # the page loads three.js from its own folder, so it works from any address
        self.assertIn(b"./vendor/three.module.min.js", blob)

    def test_the_page_text_explains_the_browser_game(self):
        page = (ROOT / "itch" / "PAGE.md").read_text(encoding="utf-8")
        self.assertIn("Flying-Simulator-browser.zip", page)
        self.assertIn("played in the browser", page)
        self.assertIn("**HTML**", page)
        self.assertIn("--with-web", page)

    def test_the_handover_zip_carries_the_helper(self):
        src = (ROOT / "tools" / "package_itch.py").read_text(encoding="utf-8")
        self.assertIn("make_itch_helper", src)
        self.assertIn("itch-page-helper.html", src)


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
