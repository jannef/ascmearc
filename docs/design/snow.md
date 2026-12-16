# Snow: snowfall and snow cover under the open sky

Design for #3377. Written against `origin/main` at c8af74b6a. **Approved by the owner,
2026-12-12**, with two amendments written in: marks (§2.2) and blood on snow (§5).

**Built** (#3377); this file is history. The current facts: `spec/04-perception.md` "Sky and
weather", `docs/dev/sky.md` "Snow", and the wiki's `weather.md` "Snow". The early snow of the Ascmearc's
first winter (#3542) is campaign data: `docs/dev/sky.md` "Weather overrides".

The owner (2026-12-12): "I would also like some other winter related overworld changes. We have
water, and we have freezing - but we have no snow cover. Perhaps we could also implement snowing -
mechanic could probably be pretty similar to freezing, but it also needs to be a function of how
much snow has fallen. We would then have initially some snow, and gradually more and more."

## Summary

- **Snowfall** is rain in the cold: while it rains or pours and the open air is at or below
  `snow_below` (1 °C), it snows. No new weather kinds.
- **Snow cover** is one number for the whole open sky, the **pack**: its water and its depth,
  reckoned tick by tick from the last warm spell like the ice curves (`ice_curve.rs`). It is a
  cache, not state. A cell's snow is the pack times its terrain's `snow` percent, under the open
  sky only.
- **Marks** (the owner's amendment): a sparse per-cell "snow reset here at time T", written by a
  step (footprints), fire or heat (a melted patch), or digging. A marked cell shows only the snow
  fallen since T. Kept for loaded chunks only, tossed on unload like ice (O13a); dropped once
  fresh snow has filled them. Look only: no rule reads them yet.
- **In play**: one effect, deeper snow makes steps dearer (rough ground: Balance eases it).
- **Look**: a cell's colours shift toward snow white by depth, and slow faint flakes fall instead
  of rain drops while it snows. Blood draws over the snow, red on white, until snow fallen since
  it was spilled buries it (the owner's amendment; no new state).
- **One PR.** It adds 2 terrain/weather data fields, a `[snow]` table, two particle kinds, the
  pack and its hourly tally of snow fallen in the ice curves' cache, one perception field and
  `snows`, and one saved sparse map (the marks).

## 1. Snowfall

**What exists.** The weather is clear, overcast, rain, or heavy rain (`weather.rs`,
`Weather`), a pure function of the seed and the time (`weather::weather_at`). The open air's
temperature is `temperature::outdoors(seed, time, climate, override)`, rain's `chill` included
(`docs/dev/temperature.md`).

**Recommendation: it snows when it rains in the cold.** While the weather is rain or heavy rain
and `temperature::outdoors` is at or below `[snow] snow_below` (1 °C; snow is common up to about
+1 to +2 °C), it falls as snow (light snow, heavy snow). One function,
`weather::snows(seed, time, climate, override) -> bool`, decides it for the rules, perception,
and the pack alike.

| Option | What | Cost | |
|---|---|---|---|
| **A. Rain in the cold** | Rain and heavy rain fall as snow at or below `snow_below` | 1 number, 1 function | **recommended**: every reader of the weather (fire's `catch`, `encounter.rs`'s rain checks, Cloudburst, overworld sight's `sight`) keeps working, and snow comes exactly when the cold and the clouds agree |
| B. A sleet band | A's, plus sleet between `snow_below` and a second threshold, looking like both and adding no snow | 1 number, a third look | only a look; not asked for |
| C. New weathers `snow`, `heavy_snow` | own month chances in `weather.toml` | every `Weather` match, encounter `when.weather`, fire `catch`, the wiki's tables | snow could then fall at +5 °C, or rain at −20 °C |

Everything rain does it still does as snow (dims the sky, cuts sight, slows fire catching, puts
fires out under Cloudburst). The `weather` header comment of `weather.toml` ("Snow may come
later; for now winter rains too") is replaced.

**The falling-snow visual.** Each rain weather gets a second list of placements, `[[rain.snow]]`
and `[[heavy_rain.snow]]`, drawn **instead of** its `particles` while it snows
(`ui/rain.rs` picks the list by `PerceptionView::snows`). Two kinds in
`data/particles/weather.toml`, on `where = ["sky"]` only (no splashes, no rings):

| Kind | Glyph | Fall | Look |
|---|---|---|---|
| `snow_flake` | `·` | about 1.2 cells a second, `wander` a third of a cell | white, `opacity` about 0.3, `rate` about rain's (0.3) |
| `heavy_snow_flake` | `·` and `•` | about 1.6 cells a second | `rate` about heavy rain's (0.9), a little larger |

Subtle as the owner wants: faint, slow, few; tuned by eye on captures, inside the limits file's
`margin` and `field_slots` like rain (`particles/README.toml`). Off with the `weather` switch.

## 2. Snow cover: one pack, the terrain's share

**What exists.** Ice on a square as it is made or loaded is a pure function of the weather
history: **one curve per temperature source** (`IceCurves` in `world/levels/ice_curve.rs`, keyed
by the weather's override and a room's warmth), reckoned in 10-minute ticks from open water at
`ice::season_start` (the middle of the warmest month, when every summer has melted the winter),
kept up as the clock moves, and **not state** (never saved or hashed).

**Recommendation: the pack, a world function, with no per-cell state.** The weather and the
open air's temperature are the same over every place under the open sky (one climate,
`Content::climate()`), so the snow that fell and melted is too. The pack is two numbers, its
water (µm) and its density, added to the ice curve of no override and no warmth (`Curve` gains
`snow: Pack`), ticked in the same loop as the ice. Over any rest, skip, or journey it is exact,
since the ticks fall at fixed moments; a curve made fresh after a load is the same.

A cell's snow, `World::snow_at(p)`, in cm:

| Where | Snow |
|---|---|
| Not under the open sky: a place not sky-exposed (dungeons, rock chunks, a mountain's tunnel), or terrain `roofed` | none |
| Under the open sky | the pack's depth × the terrain's `snow` percent |

New terrain field **`snow`** (percent of the open ground's depth the cell holds; default 100 for
walkable terrain, 0 for the rest). The data sets: every water terrain 0 (`110`–`132`, marsh,
running water: snow falls into it), `thin_ice` 0 (below), `forest_floor` 60 and the map's `forest`
60 and `dense_forest` 40 (the canopy catches some), trees, pines, and spruces 100 (not walkable, but their cell lies in the snow as the ground
around it; a feature holds the snow of the ground it stands on, so an altar in a roofed hall has none). Roads 100: nobody clears them.

**Choices it leaves out, on purpose:**

- **The override** (Cloudburst, the dev `weather:` action) changes what falls, not the pack: the
  pack is reckoned from the climate's weather alone, so it stays one number everywhere (an hour of
  Cloudburst adds under a centimetre). The falling flakes follow the weather as it is.
- **Rooms' warmth** is left out: the hot, cold, and hearth rooms are dungeon rooms or under a
  roof (`docs/dev/special-rooms.md`, `docs/dev/towers.md`), so no warm room is under the sky.
| Option | State | |
|---|---|---|
| **A. One pack, terrain share** | none (two numbers in a cache) | **approved**, with the marks below |
| B. A pack per square, varied by its land (hills deeper) | a curve per land kind | per-square variety nobody asked for |
| C. Depth per cell, ticked like ice | a sparse map over every snowy cell of the overworld | megabytes and an evict rule, for no visible gain |

### 2.1 Snow fallen since a moment

Both amendments ask how much snow has fallen since a moment T (a mark's, a stain's `spilled`).
The pack's curve keeps a running **tally**: the water fallen since `season_start` (melt never
takes from it), and the tally at each hour of the season, a `Vec<u32>` of at most 8,760
entries (35 KB), in the same cache (not state, rebuilt the same after a load).
`fallen_since(T)` is the tally now less the tally at T's hour (T before the season's start: all
of this season's). Snow fallen since T lies at the pack's density, so its depth is
`fallen_since(T)` / density, **never more than the pack's depth** (melt shrinks both).

### 2.2 Marks: footprints, melted patches, dug snow (the owner's amendment)

`LevelState::snow_marks: BTreeMap<Pos, GameTime>`, sparse: "the snow here was reset at T".

| Written by | Where in the code |
|---|---|
| A step of any creature, the player's too, onto a cell with snow (footprints) | the step's one landing place, beside the ice's `World::tread` |
| Fire or heat: a cell that catches fire, a `Shock::Heat` burst (a fireball, the trap, `thaw:`) | `world/levels/fire.rs`, `World::shock` |
| Digging a cell open | `docs/dev/digging.md`'s dig, as the cell's terrain changes |

- **What a marked cell holds**: the snow fallen since T (2.1) × the terrain's `snow` percent,
  never more than the unmarked cell would. Unmarked cells read the pack as above. A fresh
  footprint holds nothing; an hour of heavy snow fills it 6 mm.
- **Dropped** once fresh snow has filled it: when the snow fallen since T reaches the pack's
  (and so at once when the pack has melted), in the turn's pass that brings the ice up to the
  clock, over the level's loaded chunks.
- **Loaded chunks only**: as a square is stored, its marks are tossed with its ice
  (`World::let_ice_go`, `evict.rs`; O13a, `docs/design/continuous-world.md`). On a dense level
  (a hand-made outdoor level) they stay with the level and drop as above.
- **No rule reads them yet** (the owner: footprints are look and data only; Stealth and tracking
  later, the owner's call). The rules (§4) read the unmarked snow; marks change only what is
  drawn, what look mode names, and the dump.

## 3. Accumulation, settling, melt

In `[snow]` of `data/weather.toml`, integer per tick in code. Each 10-minute tick at its middle's
temperature (as the ice):

| Number | Value | Per tick | Why |
|---|---|---|---|
| `snow_below` | 1 °C | | rain falls as snow at or below it |
| `light` | 0.15 mm of water an hour | 25 µm | light snow (rain weather) |
| `heavy` | 0.6 mm of water an hour | 100 µm | heavy snow |
| `fresh` | 100 kg/m³ | | new snow is ten times its water: 1.5 mm and 6 mm of snow an hour |
| `settled` | 350 kg/m³ | | old seasonal snow |
| `settle` | 1 % of the gap an hour | gap / 600 | fresh snow settles halfway in about three days |
| `melt` | 3 mm of water per °C a day | 2 µm per tenth of a degree | the degree-day factor of open ground (2 to 5 in the field) |
| `buries` | 3 cm | | snow fallen since a stain was spilled that hides it (§5) |

Snow falling on the pack mixes in at `fresh`; melting takes water and keeps the density; depth
= water / density. No snow falls above `snow_below`, so warm rain only fails to add.

**The season it gives** (computed with a rough model of the climate in `weather.toml`, not the
game's own weather draws: medians and the middle 80 % over 40 random years; the build checks it
with a balance probe):

| Date | Depth on open ground |
|---|---|
| Darkening 15 | 2 cm (0 to 6) |
| Deepwinter 1 | 8 cm (3 to 15) |
| Frostmere 1 | 16 cm (10 to 25) |
| Thawmonth 15 | 38 cm (31 to 48) |
| Seedtide 1 | 42 cm (34 to 51), the deepest |
| Seedtide 15 | 22 cm (14 to 35) |
| Rainmoon 1 | 0 to 5 cm |

"Initially some snow, and gradually more and more", then a thaw in Seedtide; gone long before
`season_start` (Emberheat), so reckoning from there is exact.

**As built, on Helsinki's climate** (#3394 replaced the climate before this was built): the
balance probe (`cargo xtask balance --only snow`, the game's own weather and model, the mean over
seeds 1 to 200, noon of each date) gives a later, shallower winter with the thaw in Rainmoon;
it is gone by Greenleaf, still long before `season_start`:

| Date | Depth on open ground (mean) |
|---|---|
| Darkening 15 | 0.5 cm |
| Deepwinter 1 | 1.6 cm |
| Frostmere 1 | 7.7 cm |
| Thawmonth 15 | 20.8 cm |
| Seedtide 1 | 25.3 cm, about the deepest |
| Seedtide 15 | 24.2 cm |
| Rainmoon 1 | 12.9 cm |
| Greenleaf 1 | 0.0 cm |

## 4. What snow does in play

**One effect: steps are dearer in deeper snow.** By the cell's depth, in `[[snow.band]]`:

| Band | From | Step | Look (§5) |
|---|---|---|---|
| a dusting | 1 cm | as the terrain | 25 % toward snow |
| snow | 10 cm | +15 % | 50 % |
| deep snow | 30 cm | +40 % | 75 % |

- In `World::step_price` (`world/turn/schedule.rs`): the terrain's price times (100 + the band's
  percent) / 100, and the surcharge counts as **rough ground**: Balance's `Effect::Footing`
  spares a part of it and the step marks `Use::RoughStep` (`world/levels/footing.rs`). Wading in
  snow-free water is unchanged. Everyone who walks pays it, creatures too.
- On the map (`LevelKind::Overworld`, `travel_minutes`) the same band of the map terrain's snow
  lengthens the journey; Survival and Trailblazer shorten it as now.
- **Snow on ice**: `ice` and `thick_ice` hold snow like ground; `thin_ice` holds none, so thin ice
  stays visible and its danger readable. Snow's weight on ice and its insulation (it slows the
  ice's growth) are left out: `ice::tick` is unchanged.
- **Marks** (§2.2) change nothing here: a step's price reads the cell's unmarked snow, so a
  trodden path costs what the field does until the owner decides otherwise.

| Not built | Why |
|---|---|
| Quieter steps in snow (`step_noise` by band) | a second effect; one number per band if the owner wants it |
| Tracks a creature can follow | the footprints' marks are there for it; the rule is later, the owner's call |
| Items lost in snow | hidden-object state per cell |

## 5. How it looks

**By depth, a tint on the cell**, as blood's `ui/blood.rs::stained` does: a new `ui/snow.rs`
shifts the cell's fg and bg toward `[snow] color` (about `#e8eef4`) by the band's `cover` percent
in `draw_map`, before the shader lights it, so night, darkvision, memory dimming, and palettes
apply as for terrain. The glyph stays (a deep-snow field still shows its grass marks, faintly).
The look mode prefixes the terrain with the band's name, as stains do (`Stain::word`): "deep snow
over grass". No engine change, no shader input: an FX-team change (`crates/ascmearc/` only).
Underground nothing: no cell there is under the open sky. Off with no switch (it is gameplay
information, as ice's look is).

**Footprints and patches** need nothing of their own: a marked cell holds less snow, so its tint
is a band lighter or bare, and a trail across a snowy field shows and fills in as it snows.

**Blood on snow** (the owner's amendment): `ui/snow.rs` tints first and `ui/blood.rs::stained`
after it, so a stain is red on white. A stain is **buried** when the snow fallen since its
`spilled` (`blood.rs`, `Stain`; 2.1) is deeper than `[snow] buries` (3 cm), and the cell holds
snow (under the open sky, terrain `snow` above 0): core leaves it out of
`PerceptionView::blood` for seen cells, so it is neither drawn nor named in look mode. No new
state: the stain stays in `LevelState::blood` as it is, and fallen snow only grows, so a buried
stain stays buried this season. A remembered stain stays as remembered.

## 6. Saves, perception, text

- **Saves**: the marks only (`LevelState::snow_marks`, saved and hashed with the loaded chunks,
  as the ice is; gone with a stored square). The pack and its tally are in the ice curves' cache
  (`IceCurves`, never saved or hashed). Replays cover it: `replay --create` and `--verify` across
  a winter skip with steps in the snow.
- **Perception** gets, under the open sky only as `weather` is (`perception/mod.rs`): `snows()`,
  `snow_pack()` (the pack's depth), and `snow(p)` for a seen cell: its depth, marks counted
  (2.2), worked out in core as the snapshot is made. Seen stains are filtered for burial (§5).
  **Remembered cells** show today's pack on their remembered terrain, without marks: the
  player knows the pack where they stand, and it is the same everywhere, so nothing leaks, and
  memory stores nothing new. Underground the snapshot has no pack and remembered surface cells
  are not drawn.
- **Messages** (`World::weather_news`, `perceive.rs`): snowing is compared with the last
  snapshot's like the weather. New lines in `messages/turn.toml`, en and fi, said or noted as
  the rain's are:

  | id | en | fi |
  |---|---|---|
  | `starts_to_snow` | It starts to snow. | Alkaa sataa lunta. |
  | `snow_grows_heavy` | The snow grows heavy. | Lumisade yltyy. |
  | `snow_eases` | The snow eases. | Lumisade heikkenee. |
  | `snow_stops` | The snow stops. | Lumisade lakkaa. |
  | `snow_stops_sky_clears` | The snow stops and the sky clears. | Lumisade lakkaa ja taivas selkenee. |
  | `rain_turns_to_snow` | The rain turns to snow. | Sade muuttuu lumeksi. |
  | `snow_turns_to_rain` | The snow turns to rain. | Lumisade muuttuu vesisateeksi. |

  The almanac (`ui/almanac.rs`) says "snow at −3 °C" and "heavy snow" (`SKY_SNOW`,
  `SKY_HEAVY_SNOW`); the bands' names for look mode ("a dusting of snow", "snow", "deep snow";
  fi "ohut lumikerros", "lunta", "syvää lunta").
- **Wiki**: `wiki/src/weather.md` gets "Snow" (when it snows, how the cover grows and melts, what
  it slows) and `wiki/src/temperature.md` a line on snow on ice; a generated table of the bands
  from `[snow]` (`xtask/src/wiki/`), and one worked example (a day of heavy snow on bare ground:
  14.4 mm of water, 14.4 cm as it falls, less by the evening as it settles; the build works it out).
- **Dump**: the weather line says snow and the pack's depth (`dump/mod.rs`); the `view` layer
  shows a marked cell's depth like any seen cell's.

## 7. Build: one PR

One mechanism, one PR (the owner prefers one piece for a mechanism). It is test first:

1. `weather::snows`: rain at or below `snow_below` snows, above it rains, clear never.
2. The pack: a tick adds `light` or `heavy` at `fresh`, settles, melts by the formula; the pack
   after a skip of a month equals the pack ticked turn by turn; zero at `season_start`.
3. `World::snow_at`: roofed, a rock chunk, water, and `thin_ice` have none; forest floor 60 %.
4. `World::step_price`: a step into each band costs its percent; Balance spares part of it; a
   map step is lengthened.
5. Perception: `snows`, `snow_pack`, and `snow(p)` only under the sky; `weather_news` lines.
6. The tally: `fallen_since(T)` is the snow that fell between T and now, the same after a skip as
   ticked; zero for a T in the last hour with no snow.
7. Marks: a step, a heat burst, and a dig onto snow write one; a marked cell holds the snow
   fallen since, never more than the pack; the mark drops once filled; a stored square's marks
   are gone when it is loaded; a step's price is the same on a marked and an unmarked cell.
8. Blood: a stain on snow is seen until `buries` of snow has fallen since `spilled`, then not;
   a stain on a cell with no snow is never buried.
9. A replay across a winter skip with steps in the snow; a text snapshot of look mode on deep
   snow; captures of the courtyard after `skip:` into Thawmonth (the cover, a trail of
   footprints, blood on snow) and `weather:rain` in Frostmere (the flakes) on the PR, looked at.

Touches: `weather.rs`, `content/weather.rs`, `content/terrain.rs` (`snow`), `world/levels/ice_curve.rs`
(the pack and its tally), a new `world/levels/snow.rs` (marks, `snow_at`), `evict.rs`, the step's
landing, `world/levels/fire.rs` and `World::shock`, the dig, `world/turn/schedule.rs`,
`perception/` (and its blood filter), `world/turn/perceive.rs`; the client's
`ui/rain.rs`, `ui/almanac.rs`, look mode, a new `ui/snow.rs`; `data/weather.toml`,
`data/particles/weather.toml`, terrain files, `lang/{en,fi}`; the wiki; `docs/dev/sky.md` and
`docs/dev/temperature.md`; `spec/04-perception.md`'s weather bullet.

## Owner's choices

| Question | Recommendation | Alternatives |
|---|---|---|
| 1. Snowfall | rain and heavy rain fall as snow at or below 1 °C | a sleet band; new snow weathers |
| 2. Cover | one pack for the open sky, a cache, × the terrain's `snow` percent; sparse marks reset by steps, heat, and digging (amended) | a pack per land kind; per-cell depth |
| 3. Numbers | 0.15 / 0.6 mm water an hour, fresh 100 kg/m³ settling to 350, melt 3 mm per °C a day | |
| 4. Play | dearer steps by band (+0, +15, +40 %), as rough ground; thin ice holds no snow | also quieter steps |
| 5. Look | colour tint by band and faint flakes; blood over snow until buried (amended) | |
| 6. Memory | remembered cells show today's pack, no marks | snow as last seen, saved |
| 7. Build | one PR | |
