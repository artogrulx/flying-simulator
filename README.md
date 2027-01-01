# Flying Simulator

A flight simulator that runs in the browser, on the real Earth. You can take off from any of about 4,500 real airports and fly over real mountains, coasts and cities. The ground is built from real elevation data and covered with cloud-free satellite photos.

It is one web page with nothing to install. It runs on a school Chromebook, on a computer, and on phones and tablets.

## What you can do

- **Free flight:** start on the runway, on final approach or in the air. You can pick a destination, then fly there yourself or let the autopilot's NAV mode follow the route.
- **Rings:** fly through a course of rings laid out over the real terrain, against the clock. The game keeps your best time for each airport and plane.
- **Landing challenge:** start on final approach and land. You get a score out of 100 for softness, centre line, touchdown point and keeping the wings level.
- **Race:** race three computer pilots through ten gates after a 3‑2‑1 countdown.

There are four planes: a trainer, an aerobatic plane, a business jet and an airliner. Each has its own flight model, instruments, flaps and speeds. The two jets add retractable gear, spoilers and reverse thrust.

**The planes look real.** Each one is built from smooth, curved shapes rather than boxes:

- The fuselage is shaped from many cross-sections, and the wings and tails use real airfoil shapes, with winglets on the jets.
- The ailerons, elevator, rudder, flaps and spoilers move as you fly. The gear folds away, the wheels turn on the ground, the propeller blurs into a disc at speed, and jet fans spin.
- The paint is glossy and reflects the sky. Each plane has its own livery, with windows, doors, panel lines, a registration and (on the airliner) its name.
- The plane casts a shadow on the ground in sunshine.
- From the cockpit you see the window frames, the nose and the wings.
- The tyres smoke when you touch down, and the jets leave contrails above about 7,600 m.
- Press **O** (or the SMOKE button) for airshow smoke.
- **Paint schemes:** pick one for each plane in the setup screen (four or five each, like *Solara*, *Black and gold* or *Race checks*). A live 3D preview turns slowly, and you can drag it round to look at the plane from every side. All names and designs are made up.
- **More effects:** thin vapour trails stream off the wingtips in a hard turn, a belly or tail scrape throws sparks, and wheels kick up dust on grass and spray on water.

**The sky:** at sunset a warm glow spreads along the horizon, with a pink belt opposite the sun. Looking towards the sun gives a bright glare with a chain of lens rings. At night there is a Moon with a halo, coloured stars and a faint Milky Way.

**Menus:** a livelier main menu over the moving scenery, a sleeker look for the buttons and panels, and a result screen with a grade, stars and a green or red glow.

## The Windows program

Get **Flying-Simulator-Setup.exe** from `https://flying-simulator.onrender.com/downloads/Flying-Simulator-Setup.exe`. It is a normal installer: it asks where to put the game, makes a desktop icon and a Start menu entry, and starts the game when it finishes. No browser, no Python and no command line.

- **It updates itself, like Chrome.** A few seconds after the game starts, and every few hours, it looks for news on this site. New game files (the page, `public/content.json` lists them) are downloaded as small files and used from the next start. A new program version (`public/downloads/latest.yml`) downloads quietly and installs when you close the game. Settings, Graphics shows the state, with a button to restart and update at once.
- **It uses your computer.** It asks Windows for the strongest graphics card (also on laptops with two), starts at High graphics with up to 4K of pixels, lets the game use up to half of your memory, gives its processes a higher priority than ordinary programs, and keeps the screen awake. F11 or Alt+Enter is full screen. PlayStation controllers connect without a prompt.
- **What it is inside.** The window and graphics run on Chromium (through DirectX on Windows) with the game's JavaScript and WebGL on top; the program around it is Electron. It is not a native C++ or Rust engine.

To make a new installer (works on Linux, macOS and Windows; needs Node.js and Python):

```
cd desktop
npm install
npm run dist
```

That rebuilds `public/index.html`, packs the game into the program, writes `public/downloads/` (installer, block map and `latest.yml`), and commit those files. Raise `version` in `desktop/package.json` for every new installer, or installed copies will not update. A change to the game alone needs no new installer: run `python3 tools/build.py` and push, and installed copies fetch the changed files by themselves.

The installer is not signed with a code-signing certificate, so Windows SmartScreen shows "Windows protected your PC" the first time: choose More info, then Run anyway. A certificate (bought from a certificate authority) removes that.

**How the planes fly.** The flight model has real lift, drag, stalls, ground effect, and propeller and jet engines that lose power with height. A few things are tuned so it feels right with a keyboard or controller:

- **The stick is limited at speed**, as in a real plane. Full back stick at cruise gives about the plane's g limit, and full sideways stick rolls at a believable rate (about 45°/s in the trainer, 20°/s in the airliner, 360°/s in the aerobatic plane). Slowly, near the ground, you get the whole stick.
- **Stalls build up.** The stall horn sounds first, then the plane shakes (the view too), then the nose drops and one wing may go. Release the back stick and the plane flies again.
- **Propeller planes** pull a little left at full power and low speed, so the take-off needs a touch of right rudder (or the auto-rudder in Settings does it).
- **The autopilot looks after the speed:** it will not climb into a stall or dive past the speed limit.

**The ground** is the real Earth: satellite photos on real heights. Near the plane the terrain gets finer (down to about 20 m between height points), and a fine grain keeps it from looking flat up close.

**The ground matches the map**, like a globe app. The OpenStreetMap data is laid onto the 3D world:

- Roads are drawn sharp onto the photos in map colours: motorways orange, main roads yellow, smaller roads white. Railways, airport taxiways (with their yellow centre lines) and aprons are drawn too.
- Country borders are yellow and state borders lilac.
- Place names float over the ground: countries and states from high up, cities and towns far out, villages and districts close by.
- Real 3D buildings stand where the map has them, at their mapped heights. Their roofs take their colour from the photo.
- Trees grow in the map's forests, kept off roads, water and buildings.

Where the map has no buildings or forests, the game falls back to guessing them from the photo colours.

**Settings → Graphics** sets how far the detail reaches: *Low* is the fastest (made for Chromebooks), *High* the most detailed. **3D buildings and trees** and **Roads and place names** can each be turned off.

**Realistic buildings.** Map buildings get windows (with lights at night), and houses get pitched roofs in tile or slate colours. Towers, blocks of flats, houses and sheds each have their own wall colours and window spacing.

### Real 3D cities with Google (optional, your own key)

**Settings → Real 3D cities** can show [Google Photorealistic 3D Tiles](https://developers.google.com/maps/documentation/tile/3d-tiles) instead of the game's own ground: the real world as 3D photo models, cities and all. It is off unless you turn it on, because it needs **your own Google Maps API key**:

1. In the Google Cloud console, make a project, set up a billing account for it, and turn on the **Map Tiles API**.
2. Make an API key. Restrict it to the Map Tiles API, and if you can, to the website you play on.
3. In the game, open **Settings**, choose **Real 3D cities → On**, and paste the key into **Google Maps API key**.

Google bills per 3D Tiles session (each start of the 3D view). Its [usage and billing page](https://developers.google.com/maps/documentation/tile/usage-and-billing) lists the price and the free monthly allowance; check it there, as it changes. The key is kept only in your browser's local storage and is only sent to Google. If Google refuses the key, the settings say why, and the game keeps its own ground.

While Google's 3D is shown, the game hides its own photos, roads, buildings and place names (Google's terms ask that its 3D is not mixed with other maps) and shows Google's logo and data credits at the bottom left. The ground is lined up with the game's own: the tiles are fitted from Google's ellipsoid onto the game's round Earth around the plane, then raised or lowered until Google's runways (or the ground nearby) meet the game's, so wheels touch Google's runway.

You can set the time of day (the sun is placed for the real place and date), the weather (clear, clouds, overcast, rain, thunderstorm, fog) and the wind. You can also change these during a flight from the pause menu.

## The native Windows program (early version)

A second Windows program, written from scratch in Rust with no web engine inside: `native/`. It draws with DirectX 12 (Vulkan if that is all the computer has) through wgpu and uses egui for the menu and the instruments. It is small (an installer of about 5 MB) and starts in a moment.

- Installer: https://flying-simulator.onrender.com/downloads/native/Flying-Simulator-Native-Setup.exe. It asks where to put the game, makes shortcuts, and can be removed from Windows Settings.
- Updates: the program asks `https://flying-simulator.onrender.com/downloads/native/latest.json` for a newer version, downloads it, checks its SHA-256 and installs it when the game is closed (or right away with the "Restart and update" button). It never fetches anything from GitHub.
- GPU: the installer sets the Windows graphics preference to "High performance", and the program asks for the fastest graphics card it can find. All CPU cores load map tiles in parallel and the tiles are cached on disk, so a second start is quick.
- What it has: everything the web version plays. The four planes with the same flight model (same numbers, same tests), 19 paint schemes, free flight, rings, races, the landing challenge, and the same career: 26 missions, nine ranks, 30 achievements and a daily challenge, all read from the one shared file `src/career.txt`.
- The world: real satellite photos and heights, 4,483 airports with their real runways, taxiways, signs, windsocks, hangars and towers, roads, buildings, trees and forests from OpenStreetMap, nine kinds of weather (or today's real weather from MET Norway), fog that lies on the ground as a layer, balloons, birds and other planes.
- In the air: six views, a cockpit with working instruments, a flight display, a map, an autopilot that flies to your destination, lines up with the runway and gives you the plane for the landing, radio, checklists, fuel, failures, time up to 8x, replay and photo mode. Keyboard, mouse or game controller.
- Full screen (F11), an interface-size setting, and menus that work with only a controller (D-pad and A).
- Steam: the same game builds as a Steam version (`--features steam`, Windows and Linux/Steam Deck) with Steamworks, achievements on Steam, the overlay and no self-updater. How to package and upload it, and what is and is not tested, is in [`steam/README.md`](steam/README.md) (`python3 tools/package_steam.py`).
- Sound: there are no sound files, the program makes every sound itself while you fly: the engine note follows the propeller (a four-cylinder and a six-cylinder trainer sound different), jet roar and whine follow the engine, wind grows with speed, tyres and runway joints, brakes, stall horn, overspeed clacker, gear and flap motors, touchdown thump, scrape, crash, achievement chime. Outside views get distance and a Doppler shift as a plane flies past; the cockpit is a little muffled. There is a volume slider in the menu and the pause window. Windows uses the system sound output (WASAPI, through the `cpal` library); Linux and the Steam Deck use PulseAudio or PipeWire, loaded when the game starts (if there is none the game is simply silent). `flysim --sound-wav demo.wav` writes a 50 second demo flight's sound to a file so you can listen without playing it.
- itch.io: the game plays on the page (the web version, as `Flying-Simulator-browser.zip`: itch.io only plays a browser game from a zip) and there are three downloads. Windows is the installer above (`Flying-Simulator-Native-Setup.exe`, no zip). Linux is a `.deb` and a tar.gz built with `--features itch` (no updater). `tools/package_itch.py` makes the tar.gz, checks the installer is the current version, and can upload all three with butler. The page text and the steps are in [`itch/PAGE.md`](itch/PAGE.md).
- itch.io page helper: `python3 tools/make_itch_helper.py` makes one web page (`itch/output/itch-page-helper.html`) with a Copy button next to every field of the itch.io form, made from `itch/PAGE.md`; it holds the cover and screenshots with Download buttons and works without internet.
- Linux package (.deb): the same game as a Debian/Ubuntu package with a menu entry, icons, AppStream data (long description and screenshots for software centres), a man page and a licence list. Download: https://flying-simulator.onrender.com/downloads/linux/flying-simulator_0.3.0_amd64.deb and install with `sudo apt install ./flying-simulator_0.3.0_amd64.deb`. It is built by `tools/package_deb.py` (`--build`, `--lint`, `--publish`), checked with lintian, desktop-file-validate and appstreamcli, and was installed and started in a clean Linux container. It has no built-in updater: install a newer .deb over the old one.
- What only the web version has: Google 3D cities, touch and phone-tilt steering, metric units, the painted ground, and crashes that bounce.

How much of it is verified: the flight code has unit tests (`cd native && cargo test --release`; the sound maker is tested by measuring what it produces: engine note against engine speed, loudness, Doppler, warnings), and the whole program was run on Linux with software Vulkan, with screenshots checked by eye, including scripted flights: take-off, autopilot to another airport, and a landing. The Windows exe is cross-compiled from Linux (`python3 tools/build_native.py`); it has **not** been run on Windows or on a real graphics card, and the installer has not been run either. The installer is not signed with a certificate, so Windows SmartScreen warns on the first run ("More info", then "Run anyway"). If something goes wrong the program shows a message and writes `%LOCALAPPDATA%\FlyingSimulator\log.txt`.

Sound was checked as a rendered wav file (a spectrogram of it was looked at, and its parts were measured) and through a real PulseAudio server on Linux, where the recorded output matched the rendered one. It has not been heard on a Windows sound card or with real speakers, so the loudness balance is a first guess: use the volume slider.

Command-line options for testing: `--shot out.png --after 120 --airport LSZH --plane 2 --hour 9 --view 1 --start air|final --quality 0-3 --weather fog --mission alpine-rings --dest LSGG --menu --script takeoff|nav --selftest` (`--help` lists them all).

## Controls

The keys follow the usual desktop flight-sim layout:

| Key | Action |
| --- | --- |
| ↑ ↓ / W S | Pitch (like a yoke: ↓ pulls the nose up; can be inverted in Settings) |
| ← → / A D | Roll |
| Q E | Rudder, and nose-wheel steering on the ground |
| F1 F2 F3 F4, or − and = | Throttle: idle, less, more, full. Hold − at idle for reverse thrust (jets) |
| F5 F6 F7 F8, or [ and ] | Flaps |
| G | Landing gear |
| B or . | Brakes (hold). Shift+B or Ctrl+. for the parking brake |
| / | Spoilers |
| T Y | Elevator trim |
| Z | Autopilot (H heading, U altitude, N route to the destination) |
| L · O | Lights · airshow smoke |
| C or 1–4 | Views: cockpit, chase, orbit, tower / fly-by |
| M · I · P or Esc | Map · instruments · pause |

- **Controllers:** PS5, PS4, Xbox and most other controllers work after you press a button (Gamepad API). **R2 / L2 (RT / LT) move the throttle up / down** (press harder to move it faster; keep L2 held at idle for reverse thrust), L1 / R1 are the rudder, and the left stick flies. Settings → Controller layout can swap the triggers and bumpers. In Chrome you can also press **Connect controller** in Settings. That uses WebHID permission to read a PlayStation controller directly, and adds the light bar and rumble.
- **Touch:** an on-screen stick, a throttle lever, a flaps lever, and buttons for gear, brakes, trim, rudder and more. **TILT** lets you steer by tilting the phone.
- **Map (M):** satellite photos with place names, roads and borders, a street map, or photos only (the 🗺 button). It zooms to street level and shows runways, airport names, a scale, your flight trail, your track for the next two minutes, the destination route, and the rings or race planes.
- **Mouse yoke:** turn it on in Settings, then click the view and move the mouse.

The in-game **Controls** screen has the full list.

## Put it online with Render

The site is static: everything it serves is in `public/`.

1. In Render, choose **New → Blueprint** and connect this repository. Render reads `render.yaml` and creates a static site called `flying-simulator`.
2. Or choose **New → Static Site** yourself: pick this repository, leave the build command empty (or `echo ok`), and set the publish directory to `public`.

Every push to `main` then redeploys the site.

## Working on it

The page is built from the files in `src/`:

- `page.html`: the page and its menus
- `style.css`: the look
- `01-core.js` … `12-ui.js`: the code, in order: maths and settings, airports, terrain streaming, the map on the ground (`03b-osm.js`), sky and weather, airport scenery, plane models, flight physics, input, autopilot/cameras/sound, instruments, game modes, menus and the main loop
- `13-chat.js` and `chat.css`: the group chat, only in the messaging-app copy (see below)
- `pshid.js`: the WebHID controller driver
- `airports.txt`: the airport and runway data

After changing anything in `src/`, rebuild and run the checks:

```bash
python3 tools/build.py
```

```bash
python3 -m unittest discover tests
```

Open `public/index.html` through any local web server (for example `python3 -m http.server -d public`) to try it. Add `?debug` to the address to get `window.FS` in the console. For a quick start, add for example `?mode=landing&ap=LOWI&plane=liner&auto=1`.

### A copy for a messaging app

`tools/build.py --chat` makes one standalone page for a messaging app's `games/` folder: the same game plus a
group chat for its **FLYING gamer** group (sign in from the menu, then Enter or the CHAT button in flight; results
can be shared to the group). Give it the chat server's address and where to write the page:

```bash
python3 tools/build.py --chat https://your-chat-server.onrender.com --out ../messaging-app/games/flying-simulator.html
```

That page runs from a saved file, so it loads three.js from this site on Render (`render.yaml` allows that with a
CORS header on `/vendor/`), with the public CDNs as a fallback. It never sends the website's `X-Chat-Client` marker,
so the server treats it as the game, which may write in the group. The password goes only to the chat server and is
never saved; the game keeps a sign-in token only if the player ticks "Keep me signed in".

To refresh the airport data, download `airports.csv` and `runways.csv` from the OurAirports data page, then run `python3 tools/build_airports.py` (see the top of that file).

## Where the data comes from

The player's browser loads map data straight from these public services while flying:

- **Satellite photos:** [Sentinel‑2 cloudless](https://s2maps.eu) by EOX IT Services GmbH. Contains modified Copernicus Sentinel data 2016. Licence: CC BY 4.0.
- **Map labels and street map** (the in-game map): OpenStreetMap data © OpenStreetMap contributors (ODbL), rendered by EOX IT Services.
- **Roads, borders, 3D buildings, forests and place names on the ground:** OpenStreetMap data © OpenStreetMap contributors (ODbL), as vector tiles from [OpenFreeMap](https://openfreemap.org) in the [OpenMapTiles](https://openmaptiles.org) layout. The game asks `tiles.openfreemap.org/planet` for the current tile address each time it starts.
- **Elevation:** AWS Terrain Tiles (Mapzen terrarium format), from public sources including SRTM, GMTED, ETOPO1, USGS NED and others. See the [attribution list](https://github.com/tilezen/joerd/blob/master/docs/attribution.md).
- **Airports and runways:** [OurAirports](https://ourairports.com/data/), public domain. The data is built into the page.
- **3D engine:** [three.js](https://threejs.org) r160 (MIT licence). It is served from this site (`public/vendor/`), with public CDNs only as a fallback.
- **Real 3D cities (only when you turn them on with your own key):** Google Photorealistic 3D Tiles, through the Map Tiles API, with Google's logo and the data credits Google sends. They are drawn with the [3D Tiles renderer](https://www.npmjs.com/package/3d-tiles-renderer) 0.3.46 (Apache 2.0) and Google's Draco mesh decoder (Apache 2.0), both served from this site (`public/vendor/`).

If those map services can't be reached, the game falls back to made-up hills and a painted look, so you can still fly.

## Privacy

There are no accounts, no ads and no tracking. Settings, your last setup and your best times are kept in the browser's local storage on your device. That includes a Google Maps API key if you add one: it is sent only to Google, when Real 3D cities is on.
