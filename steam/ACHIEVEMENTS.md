# Achievements for Steamworks

Create these 30 in Steamworks (Edit Steamworks Settings > Stats & Achievements > Achievements). The **API name** must be exactly as written: the game unlocks them by that name. Each needs two 256x256 icons (earned, and a grey one for not yet earned). They are not hidden. Publish the changes afterwards (Steamworks > Publish).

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
| `PASSPORT` | Passport stamps | Land in 5 different countries. |
| `FULL_MARKS` | Full marks | Score 95 or more for a landing. |
| `STORM_PILOT` | Storm pilot | Land in a thunderstorm. |
| `SNOW_BOOTS` | Snow boots | Land while it is snowing. |
| `DEAD_STICK` | Dead stick | Land with no engine running. |
| `UPSIDE_DOWN` | Upside down | Fly upside down for 10 seconds. |
| `LOOPER` | Looping | Fly a full loop. |
| `BARREL` | Round and round | Roll all the way around three times in a row. |
| `TREETOPS` | Treetops | Stay below 100 feet at over 100 knots for 20 seconds. |
| `NEARLY_MACH` | Nearly supersonic | Reach Mach 0.80. |
| `BALLOONIST` | Hello up there | Fly within 120 metres of a hot-air balloon. |
| `RING_MASTER` | Ring master | Finish a rings course. |
| `RACE_WINNER` | Race winner | Win a race. |
| `TOUR_GUIDE` | Tour guide | Finish a sightseeing flight. |
| `SPECIAL_DELIVERY` | Special delivery | Drop a crate within 40 metres of its marker. |
| `GRADUATE` | Graduate | Finish every Flight school mission. |
| `FULL_LOGBOOK` | Every page filled | Finish every mission. |
| `DAILY_PILOT` | Daily pilot | Finish three daily challenges. |
| `CAPTAIN` | Four stripes | Reach the rank of Captain. |
| `PHOTOGRAPHER` | Photographer | Save a picture in photo mode. |
| `ENCORE` | Encore | Watch a replay of your flight. |

The names and texts come from `src/career.txt`, which the web game reads too; the conditions are in `native/src/career.rs` and have unit tests. The same achievements also show in the game's menu and are kept in the player's own file, so they work without Steam; this table is checked against `src/career.txt` by `tests/test_game.py`.
