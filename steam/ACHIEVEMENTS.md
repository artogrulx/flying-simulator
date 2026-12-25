# Achievements for Steamworks

Create these nine in Steamworks (Edit Steamworks Settings > Stats & Achievements > Achievements). The **API name** must be exactly as written: the game unlocks them by that name. Each needs two 256x256 icons (earned, and a grey one for not yet earned). They are not hidden. Publish the changes afterwards (Steamworks > Publish).

| API name | Display name | Description |
|---|---|---|
| `FIRST_FLIGHT` | First flight | Take off and get airborne. |
| `SMOOTH_LANDING` | Smooth landing | Touch down gently, under 150 feet per minute. |
| `GREASER` | Greaser | Touch down so softly you barely notice: under 60 feet per minute. |
| `ON_THE_LINE` | On the line | Land within 3 metres of the runway centreline, past the threshold. |
| `NIGHT_LANDING` | Night landing | Land at night. |
| `ALL_AIRCRAFT` | Hangar full | Take off in every aircraft. |
| `LONG_HAUL` | Long haul | Fly 100 kilometres in one flight. |
| `HIGH_FLYER` | High flyer | Climb above 30,000 feet. |
| `AIRPORT_HOPPER` | Airport hopper | Land at 5 different airports. |

The conditions are in `native/src/achievements.rs` and have unit tests. The same achievements also show in the game's menu and are kept in the settings file, so they work without Steam; this table is checked against the code by `tests/test_game.py`.
