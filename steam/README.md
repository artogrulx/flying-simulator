# Flying Simulator on Steam

The native game (`native/`, Rust) has a Steam version: the same game built with `--features steam`. This page says what is done, what only you can do, and the steps.

## What the code already does

- **Steamworks**: starts the Steam client connection, runs Steam's callbacks every frame, shows the Steam overlay (Shift+Tab, when the game is started from Steam), sets "Rich Presence" ("Flying the Albatross Liner from Geneva Airport"), unlocks the 9 achievements (`ACHIEVEMENTS.md`).
- **If Steam is not running** the game still starts and works; there are just no Steam achievements that time (they are also kept in the game's own settings file and sent to Steam on the next unlock).
- **No self-update**: Steam delivers updates, so the built-in updater and the installer are not part of the Steam version.
- **The App ID is a file**, `app_id.txt`, next to the program (the packaging script writes it), so the same compiled programs work for any App ID. Without the file the game uses 480, Valve's test app.
- **Started outside Steam**: with a real App ID in `app_id.txt` the game asks Steam to start it and quits, so it always runs with the overlay and Steam Input. (Set `FLYSIM_NO_STEAM=1` to skip that while testing.)
- **Windows and Linux**: two depots. The Linux one is built against an old glibc (2.31) so it runs in the Steam Linux Runtime and natively on the Steam Deck.
- **Steam Deck**: Steam sets `SteamDeck=1`, and the game then starts full screen with the interface 20% bigger. The menus work with only the controller (D-pad up/down choose a row, left/right change it, **A** flies, **Y** starts in the air, **X** on final; in the pause and crash windows **A** goes on, **Y** starts again, **X** goes to the menu). In flight the usual controller layout applies (Steam's default "Gamepad" layout looks like an Xbox controller to the game).
- **Steam Cloud** is not used; the settings are small and local.

## What only you can do

A Steam game needs a Steamworks account in your name (identity, tax and bank details, and Valve's one-time fee for each new game, US$100 at the time of writing; check partner.steamgames.com). I cannot do that or upload for you, and nothing here holds a password or key.

## Try it before you have an App ID

```bash
python3 tools/package_steam.py
```

This lays out a **test build** (from the programs in `steam/prebuilt/`) with App ID 480, Valve's "Spacewar" test app that any Steam account can run. Copy `steam/content/windows/` to a Windows PC that has Steam running and logged in, start `FlyingSimulator.exe`, and look at `%LOCALAPPDATA%\FlyingSimulator\log.txt`: it should say `Steam is running, app 480`. Spacewar does not have our achievements, so unlocks will log "Steam would not take achievement ...", which is expected. For the overlay and controller settings add the exe to your library with "Add a Non-Steam Game" and start it from there.

## Release steps

1. **Create the app** in Steamworks. You get an App ID (a number, here `N`).
2. **Depots**: SteamPipe > Depots: add one for Windows and one for Linux (set the operating system on each). By default they are `N+1` and `N+2`; if Steamworks gives other numbers pass them with `--windows-depot` and `--linux-depot`. Put both in the package.
3. **Launch options** (Installation > General): Windows 64-bit: `FlyingSimulator.exe`; Linux: `FlyingSimulator`.
4. **Achievements**: create the nine in `ACHIEVEMENTS.md`, with icons.
5. **Store page**: the text, tags, 5 or more screenshots, capsule art, trailer (optional), system requirements, the content survey and the age rating questionnaire, price. Art sizes change from time to time; use the sizes the Steamworks page shows. At the time of writing: header capsule 460x215, small capsule 231x87, main capsule 616x353, vertical capsule 374x448, library capsule 600x900, library hero 3840x1240, library logo up to 1280x720, screenshots 1920x1080. The package zip has five real 1920x1080 gameplay screenshots in `steam/store/screenshots/` (made with the game itself, under software rendering, so they run at a low frame rate but show the real look); you still need to make the capsule art and write the text.
6. **Lay out the package** with your App ID (it is written to `app_id.txt`; no compiling is needed because the programs are already built in `steam/prebuilt/`, or in the package zip):

   ```bash
   python3 tools/package_steam.py --app-id N
   ```

   This writes `steam/content/` (one folder per depot) and the SteamPipe scripts in `steam/build/`. To compile the programs yourself first, add `--build` (needs mingw-w64, Rust with the `x86_64-pc-windows-gnu` target, `pip install ziglang` and `cargo install cargo-zigbuild`).
7. **Upload** (SteamCMD from Valve, a builder account you create in Steamworks; type the password yourself when it asks, never put it in a file):

   ```bash
   steamcmd +login YOUR_BUILDER_ACCOUNT +run_app_build "/full/path/to/steam/build/app_build_preview.vdf" +quit
   ```

   The preview script checks the files and uploads nothing. When it looks right run the same with `app_build.vdf`. Then in Steamworks > SteamPipe > Builds set the build live on a branch (try a private beta branch first).
8. **Review**: Valve reviews the store page and the build (days, not hours), then you press Release.

A note on Linux: the Linux program must have its executable bit. `package_steam.py` sets it; if a test install says "permission denied", upload from Linux (or WSL) so the bit is kept.

## Steam Deck

The Linux depot runs natively. I have **not** run it on a Deck or on Steam at all; this container has no Steam client, no Deck and no real GPU. What was tested: the Linux program starts and draws under software Vulkan; it starts fine when Steam is missing; the controller menu works by scripted button presses; the achievement rules and the Steam module have unit tests. "Deck Verified" is a status Valve gives after its own testing; you can ask for it in Steamworks once the game is out.

## Before you charge money, think about

- **Sound is new and was not heard on real speakers** (it is made by the program; it was checked as a recording and through PulseAudio on Linux, not on Windows hardware), no rings or race modes, no buildings or roads. The web version and the Electron exe have those. Steam players will notice; "Early Access" or a free release may fit better.
- **The world comes from free public servers** (EOX satellite photos, AWS heights). That is fine for a few testers. Thousands of players would be a lot of traffic for EOX's free server, and their terms apply (the 2016 layer is credited CC BY 4.0, and the credits are in `Credits.txt`). For a real release, host a copy of the tiles you pay for, or agree it with EOX. The tile addresses are in `native/src/terrain.rs`.
- The game says it is not for real flying; keep that on the store page.
