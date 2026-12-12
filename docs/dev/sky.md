# Sunlight, moonlight, and weather

Developer notes for working on this part of Ascmearc (moved from CLAUDE.md, #185); the
rules it implements are in spec/04-perception.md. Keep it current with the code, as CLAUDE.md says.

**Sunlight** (`light/sun.rs`): a level gets the sun and sky iff
`LevelKind::is_sky_exposed()` (outdoor and the overworld; add new sky kinds there, nowhere
else); terrain `roofed` never does. `Sun::at(time)` reads a per-minute table (`SUN_PATH`) built by
`const fn`s with integer math only (fixed-point sine), so no runtime trig; a test pins a hash of
the whole table — after a deliberate change to the sun's path or colors, update the hash.
`Sun::shadow_steps(height)` is the one shadow line (core terrain shadows and renderer creature
shadows both use it). `Sunlight::compute` marches each cell of the bounce area toward the sun
(terrain `height`, `Content::tallest_terrain` bounds the reach); it is not cached. The sun is a
`SeenLight` with key `SUN_KEY` and `emitter: Emitter::Sun(sun)` (point lights:
`Emitter::Point { pos, preset }`; use `SeenLight::pos()`/`preset()`), last in `light_sources()`;
sky light goes into base light. `PerceptionView::sun()` gives the sun and sky of the moment on a
sky-exposed level (`is_up`, `is_night`, `elevation`), e.g. for day/night rules. The showcase
courtyard (`levels/courtyard.toml`, scenario `courtyard`) is up the hub stairs nook's `<`.

**Moonlight** (`light/moon.rs`): the moons are `data/sky.toml`
(`content/sky.rs`, `MoonDef`, `Content::moons()`; optional, none without the file, so test
fixtures have dark nights unless they add one). `MoonDef::phase_at(time)` is its age over its
period (16-bit fraction, 0 new, half full). `Moon::at` walks the sun's path (`Sun::at_minute`)
trailing the sun by its phase of a day, so a moon's elevation and shadow line are the sun's at that
minute; its `color` and `sky` scale by lit fraction, elevation (`RISE`), daylight (none while the
sun is up, all from `DUSK_DEPTH` 6° below), and size², integer math only; a test pins a hash of a
whole cycle — update it after a deliberate change. **`Sky::at(time, content.moons())` is the one
place sky light is assembled** (sun, moons, `Sky::glow` for base light, `Sky::moonlight` for
overworld sight): anything that dims the whole sky (weather's clouds) applies there. A moon that
`shines()` is a `SeenLight` with key `moon_key(index)` and `Emitter::Moon(moon)` after the sun in
`light_sources()`, lit by `Sunlight::compute(shadow, light, ...)` like the sun;
`Emitter::shadow_steps` gives the shadow line of either. `PerceptionView::sky()` has the moons.
The pause menu tells the phase in words and the date (`ui/almanac.rs`: `MoonPhase`, the
day as an ordinal, `Calendar::month_name`); the status bar shows neither. Tune moonlight with captures of the `courtyard` and `forest` scenarios after
`skip:353h skip:30m` (full moon at midnight) and `--content-dir assets`, which reads `sky.toml`
from disk without a rebuild. The wiki's moons and overworld-sight tables come from `sky.toml`
(`Moon::brightest`); run `cargo xtask wiki` after changing it.

**Weather** (`weather.rs`; data `data/weather.toml`, `content/weather.rs`,
`Climate`, `WeatherDef`, `Content::climate()`; optional, always clear without the file, so test
fixtures without it have clear skies — `ContentFiles::remove("data/weather.toml")` gives built-in
content a clear sky, as the overworld tests do): stateless, `weather::conditions(seed, time,
climate, override)` (weather and `Clouds`) and `weather_at` (just the weather, cheap). Blocks of
~3 h with a hashed start shift; a block's weather is the Irwin–Hall-spread sum of `WINDOW` block
draws against the month's chances; clouds ramp over `CHANGE` around a change. Never keep weather
state: only the override (`WorldState::weather_override`, `weather::Override { weather, since,
until }`) lives in the world state: the dev action's (`Action::SetWeather`, `weather:rain`, 3 hours,
`Override::new`) or a spell's (Cloudburst, `[spell.effect] weather`, an hour,
`Override::lasting`; docs/dev/spells.md "Small rules"), each holding from `since` to `until`. The clouds apply in `Sky::at(time, moons, conditions)`, and
nowhere else (rounded up, so `is_up`/`shines` never change); `Sky::clear` is the sky without them;
`WorldState::sky` is the sky of the moment for perception and creature sight alike, over the
place the player is in (`WorldState::here`: the level's record, or on a chunked level the
player's chunk's; `docs/dev/overworld.md` "Chunks").
Perception knows the weather only on sky-exposed levels (`Sky::conditions`,
`PerceptionView::weather`); `World::perceive` compares it with the previous snapshot's and says the
change (`weather_news`: rain starting or growing heavier `say`s, which stops a rest; the rest
`note`s, which does not). Overworld sight loses the weather's `sight` (`daylight::overworld_sight`).
Look at the weather of a seed: `ASCMEARC_SEED=1 ASCMEARC_FROM=4,1 ASCMEARC_DAYS=10 cargo test -p
ascmearc-core --lib print_weather -- --ignored --nocapture` (a line per day, `.` clear, `o`
overcast, `r` rain, `R` heavy). Tune the clouds and the rain with captures of the `courtyard` and
`forest` scenarios after `skip:330m weather:rain` (noon) and `skip:353h skip:30m weather:heavy`
(full-moon midnight) with `--content-dir assets`; the wiki's weather tables come from the file.

**Snow** (`snow.rs` the model; `world/levels/snow.rs` the rules; `perception/snow.rs`; data
`[snow]` of `data/weather.toml`, `content/weather.rs` `SnowDef`; `docs/design/snow.md`): rain and
heavy rain fall as snow while `temperature::outdoors` is at or below `snow_below`
(`weather::snowfall`, `weather::snows`: the one test). Everything that reads the weather keeps
reading rain. **The pack** (`snow::Pack`: water in µm, density in thousandths of a kg/m³) is one
cover for the whole open sky, reckoned by `snow::tick` in the ice's ten-minute ticks from bare
ground at `ice::season_start` under the climate's own weather (the override changes what falls,
never the pack), kept with its running tally of water fallen and that tally at each hour of the
season in the ice curves' cache (`IceCurves::snow_to`, `snow::Cover`; not state, never saved or
hashed). `World::update_snow` (from `World::update_ice`) brings it to the clock while the player
is on a sky-exposed level, and drops the marks fresh snow has filled
(`LevelState::drop_filled_marks`); `World::assemble` brings it before the first perception, so a
world new, cloned, or loaded reads the same snow. **A cell's snow** (`snow::on_cell`): the pack's
depth times the terrain's `snow` percent (`snow::share`: default 100 walkable, 0 else; none where
the place is not sky-exposed or the terrain `roofed`). The rules read it unmarked
(`World::snow_at`): `World::step_price_at` (`world/turn/schedule.rs`; every step onto a cell of
the level goes through it, `World::step_price` stays the snow-free price of a terrain) makes a
step dearer by the depth band's `step` percent (`World::snow_step`, `SnowDef::band`), rough
ground off the overworld (Balance's `Effect::Footing` spares part of it, `train_rough_step` marks
`Use::RoughStep`), a longer journey on the map. **Marks** (`LevelState::snow_marks`, saved and
hashed): `World::mark_snow` from `after_tread` (every step, player and creatures alike, and a
stride's cells, `stride.rs`), `set_alight` (`fire.rs`), `World::shock` with `Shock::Heat`, and
`break_wall` (`dig.rs`); a marked cell holds `Cover::fallen_depth(T)` times its share, never more
than the pack. A stored square keeps none (`stored.rs::take_layers` drops them); no rule reads
them. **Perception** (`perception/snow.rs`): under the open sky `SeenSnow` (`snows`, the pack in
mm, the seen marked cells' snow); `PerceptionView::snows`, `snow_pack`, `snow(p)` (a seen cell
with its mark, a remembered one today's pack on its remembered terrain); seen blood the snow
buried (`snow::buries`: the water fallen since `Stain::spilled` at the `fresh` density times the
share, deeper than `buries`) is left out of the snapshot. `World::weather_news` compares
(weather, snows) as it compares the weather. The client draws `[[rain.snow]]` and
`[[heavy_rain.snow]]` instead of the rain's particles while it snows (`ui/rain.rs`), tints a cell
toward `[snow] color` by its band's `cover` before the char and the blood (`ui/snow.rs`), and
look mode reads the band's `snow:<band>` adjective (`content/data_word.rs`). Tune the look with
captures of the `winter` scenario (the courtyard in Frostmere) after `skip:` into Thawmonth, and
`weather:rain` there for the flakes. The wiki's snow tables come from `[snow]`
(`xtask/src/wiki/weather.rs`); `cargo xtask balance --only snow` prints the season's depths.
