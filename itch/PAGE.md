# itch.io page for Flying Simulator

Everything here is text to copy into the page's edit form at https://itch.io/game/new. The upload steps are at the bottom.

## Title
Flying Simulator

## Short description (the one line under the title, 100 characters or fewer)
Fly anywhere on Earth over real satellite photos. Four aircraft, 4,000+ airports, live-made sound.

## Classification and tags
- Classification (the first drop-down): **Games**
- Genre: **Simulation**
- Tags: flight-simulator, simulation, flying, aircraft, 3d, open-world, controller-support, singleplayer, relaxing, realistic
- Release status: **In development** (a first release, with more to come)
- Kind of project (the second drop-down): **HTML**, so the game plays on the page. The downloads still show below it.
- Platforms: **Windows, Linux** for the downloads (Windows gets the installer, Linux gets a .deb and a tar.gz, see below)

## Pricing
Your choice. The game itself has no online shop, no ads and no accounts, so any of these works:
- **No payments** (free, easiest start), or
- **Pay what you want** with a minimum of $0 and a suggested price (itch.io shows a box people can type into), or
- **$X** with a demo: upload the same files as a second "demo" channel with `--push YOU/GAME` using the channel names `windows-demo` and `linux-demo`.

Whatever you choose, the world data the game loads comes from free public servers (see "Honest limits" below), so a free or pay-what-you-want game is the best fit until there is a data agreement or your own tile server.

## Description (paste this into the big description box; the copy-button helper page has a formatted copy and a Markdown copy)

**Fly anywhere on Earth.** Take off from any of more than 4,000 real airports and fly over the real world: satellite photos for the ground, real mountain heights, and real runways. Cross a mountain range, follow a coast, land in a valley. The world is loaded while you fly, so it is never the same place twice.

**Play it right here, or download it.** The version on this page runs in your browser: free flight, rings, a landing challenge, races, and 3D buildings and roads on the ground. The downloads are a separate native program (Windows installer, Linux .deb and tar.gz): no browser inside, menus that work with only a game controller, and nine achievements. It does not have rings, races or buildings yet.

**Four aircraft that feel different.** A forgiving light trainer, a quick aerobatic plane, a business jet and a big airliner. Each one has its own engine, stall, gear and flaps, and its own limits. Land them gently or break them.

**Everything you expect.**
- Real runways: start on the runway or in the air, or straight on final approach
- Pick the time of day and the wind
- Cockpit and outside views, a head-up display, and an autopilot
- Free flight and a landing challenge that scores your touchdown
- Nine achievements to earn (smooth landing, night landing, a 100 km trip, 30,000 ft and more)

**Sound made while you fly.** There are no sound files. The engine, wind, tyres, stall horn and warnings are made by the program as you fly, so they follow what the plane is doing exactly: the note of the engine rises with the propeller, wind grows with speed, the runway thumps under the wheels.

**Controls.**
- Keyboard, or a game controller (Xbox, PlayStation and Steam Deck style pads; use the menus with the D-pad)
- F11 for full screen, a size slider for the interface, and graphics settings from Low to Ultra

**What you need**
- To play on this page: a recent Chrome, Edge or Firefox on a computer with WebGL (most have it)
- For the downloads: Windows 10 or 11, or a 64-bit Linux, with a graphics card that supports DirectX 12 or Vulkan
- An internet connection while you play (for the satellite photos and heights)
- A little under 15 MB of space for the game, plus room for the picture cache (it grows as you fly, and you can delete it any time)

**A game, not a trainer.** Please do not use this to learn to fly, or to fly, a real aircraft.

## Honest limits (keep these on the page, they are true)
- The satellite photos are the free Sentinel-2 cloudless map (EOX, CC BY 4.0, shown in the credits) and the heights are the free AWS terrain tiles. If a lot of people play at once the free servers may be slow. A paid or own tile server (or an agreement with EOX) would be needed for a very big audience.
- Windows will warn "Windows protected your PC" the first time you start the installer, because the program is not signed with a paid certificate. Click More info, then Run anyway. The installer has to be run once; after that the game starts like any other program.
- The game in the browser can stutter on a weak computer: lower the graphics in its Settings, or use a download. Game controllers need a click on the game and a button press first, and I could not test controllers inside itch.io's frame. The PlayStation-controller extra mode (WebHID) probably does not work there.
- This is a first release: tested here on software graphics and in a test environment, so if it will not start on your computer, please post the file `log.txt` (Windows: `%LOCALAPPDATA%\FlyingSimulator\log.txt`, Linux: `~/.cache/FlyingSimulator/log.txt`) in the comments.

## Cover image and screenshots
- Cover (itch.io wants about 630x500, and a bigger copy for sharp screens): `itch/store/cover-630x500.png` and `itch/store/cover-1260x1000.png`
- Screenshots (1920x1080): `itch/store/screenshots/*.png`, five of them, upload in order

## Embed / download settings
- Under Uploads, add four files:
  - `Flying-Simulator-browser.zip` → tick **This file will be played in the browser**. Viewport size 1280 x 720, tick **Fullscreen button**, leave "Mobile friendly" off. This is the web version of the game (the same one as https://flying-simulator.onrender.com). itch.io only plays a browser game from a zip, so this one is a zip.
  - Then the three downloads, with the right platform ticked on each:
    - `Flying-Simulator-Native-Setup.exe` (the Windows installer, version <version>) → **Windows**, display name "Windows installer". It asks where to install, makes shortcuts and Start menu entries, and the game updates itself after that.
    - `Flying-Simulator-<version>-linux.tar.gz` → **Linux**, display name "Linux, any distribution (tar.gz)". Unpack it and run `./FlyingSimulator`. It also works on the Steam Deck.
    - `flying-simulator_<version>_amd64.deb` → **Linux**, display name "Linux .deb (Debian, Ubuntu)". It adds a menu entry and icon. Install with `sudo apt install ./flying-simulator_<version>_amd64.deb`. The itch.io app can only download it, not start it.
- Under "Community": comments on (the log file question above)
- Visibility: **Draft** first. Check the page, download your own upload, start it, then set it to Public.

## Upload with butler (optional; the web uploader on the edit page works too)
1. Install butler from https://itch.io/docs/butler/ and run `butler login` once. It opens the browser and keeps its own key on your computer. Do not paste the key anywhere else and never send it to anyone.
2. In this folder:
   ```
   python3 tools/package_itch.py --push YOURNAME/YOURGAME --with-deb --with-web --dry-run
   python3 tools/package_itch.py --push YOURNAME/YOURGAME --with-deb --with-web
   ```
   The first command only prints what it will do. `--with-deb` also uploads the .deb (it is in the handover zip under `deb/output/`; to make it yourself run `python3 tools/package_deb.py`). `--with-web` also uploads the browser game on the channel `html5`; I could not test that channel without butler, so check the page after the first push. The other channels are `windows` (the installer), `linux` and `linux-deb`. The version number is the game's version, and butler sends only the parts that changed the next time. Your itch.io name is `artogrulx`, so the target is `artogrulx/flying-simulator` if the page URL ends in `flying-simulator`.
3. The Windows installer updates itself from the game's own site after it is installed. The Linux downloads have no updater: upload a newer file here and tell people, or they install the newer `.deb`.
