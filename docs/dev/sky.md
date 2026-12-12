# Sunlight, moonlight, and weather

Developer notes for working on this part of Ascmearc (moved from CLAUDE.md, #185); the
rules it implements are in spec/04-perception.md. Keep it current with the code, as CLAUDE.md says.

**The sky's frame** (`data/sky.toml`, `content/sky.rs`, `SkyDef`, `Content::sky()`): the
land's `latitude` (Helsinki's 60.17° N), the world's `tilt` (Earth's 23.44°), the day of
`midsummer` (Highsun 21: the game's months map onto Earth's, Frostmere on January, as the
climate does), and the moons. The solar year is the game's 360-day calendar year, not Earth's.
Without the file: the equator of an untilted world (sunrise about 05:56 every day, noon overhead)
and no moons, which is what test fixtures without the file get. Where the sun and a moon stand is
`light/astro.rs`: `sin δ = sin ε sin λ` with the sun's ecliptic longitude `λ` running evenly
through the year, the hour angle from the clock (noon at 12:00), and `sin h = sin φ sin δ + cos
φ cos δ cos H`, plus the azimuth (`Place`: east, north, up). **Floating point with `libm` only**
(never `f64::sin` and kin, whose last bits are the platform's; libm's pure-Rust routines are the
same bits everywhere, `ascmearc-synth`'s "Bit-exact everywhere"); results are rounded to tenths of a
degree and 1/256 cells before any rule reads them, and tests pin a few values' exact bits. No table
and no stored day length: day, twilight, and night are the height alone.

**Sunlight** (`light/sun.rs`): a level gets the sun and sky iff `LevelKind::is_sky_exposed()`
(outdoor and the overworld; add new sky kinds there, nowhere else); terrain `roofed` never does.
`Sun::at(time, content.sky())` computes the sun of the moment: `elevation` (tenths of a degree),
`shadow` (cot h along the azimuth, capped at `MAX_SHADOW`), `light` (up from the moment its rim
clears the horizon, `astro::SUNRISE` −0.833°, `SUN_COLORS` by height) and `sky` (`SKY_COLORS`,
fading out at −12°, so a Helsinki midsummer night keeps a faint glow). `daylight::phase(&sun)` is
day (up), twilight (above `CIVIL_TWILIGHT`, −6°), or night. **Look-ahead** is solved on demand,
never per turn: `Sun::next_rise`/`next_set(from, sky)` (`astro::sun_crossing`: the hour angle of
the crossing from the height's formula, three passes for the declination, then the exact second
by asking `Sun::is_up`) for resting until dawn or dusk (`world/turn/rest.rs`) and the wiki's
daylight table. `time::DAWN` (06:00) is only the day's turn for the daily checks, not the
sunrise. `Sun::shadow_steps(height)` is the one shadow line (core terrain shadows and renderer
creature shadows both use it). The shade is marched cell by cell toward the sun (`March` in
`light/sun.rs`: terrain `height`, `Content::tallest_terrain` bounds the reach) and **stored on the
current level** (`light/shade.rs`, #3398): a bit per body per cell, on a dense level all of it and
on a world its focus, kept by the terrain's writers (`world/turn/terrain.rs`: a changed cell's
shadow, a chunk loaded or put away) and by `WorldState::reshade` as the player perceives, where the
clock moves outside a long action (`World::working`: a rest's turns pass without perception, so
the many march changes of a low sun during one are not marched), the level changes, or the anchor
moves, which marches a body again only when its `March` (the rounded line of
cells, not the exact shadow) changed. Never saved or hashed; a level left drops it.
`Sunlight::of` reads it (a debug assertion checks each read against a fresh march) and marches
afresh where it holds nothing for the shadow of the moment (a long action's turns, a clock a test
moved). The sun is
a `SeenLight` with key `SUN_KEY` and `emitter: Emitter::Sun(sun)` (point lights:
`Emitter::Point { pos, preset }`; use `SeenLight::pos()`/`preset()`), last in `light_sources()`;
sky light goes into base light. `PerceptionView::sun()` gives the sun and sky of the moment on a
sky-exposed level (`is_up`, `is_night`, `elevation`), e.g. for day/night rules. The showcase
courtyard (`levels/courtyard.toml`, scenario `courtyard`) is up the hub stairs nook's `<`.

**Moonlight** (`light/moon.rs`): the moons are `data/sky.toml`'s `[[moon]]`
(`MoonDef`, `Content::moons()`). `MoonDef::phase_at(time)` is its age over its period (16-bit
fraction, 0 new, half full), and its elongation from the sun (`astro::elongation`): it stands on
the ecliptic its phase ahead of the sun, lifted by its `inclination` (default 5.14°, Earth's
Moon's; node fixed at the spring point), so a full moon stands high in winter and low in summer.
`Moon::at(time, &sun, sky, def, index)` rounds its place like the sun's; its `color` and `sky`
scale by lit fraction (`LIT_ONE`), elevation (`RISE`), daylight (none while the sun is up, all
from `DUSK_DEPTH` 6° below), and size²; a test pins a hash of a whole cycle — update it after a
deliberate change. **`Sky::at(time, content.sky(), conditions)` is the one place sky light is
assembled** (`Sky::clear` then `Sky::under(conditions)`; `Sky::glow` for base light,
`Sky::moonlight` for overworld sight): anything that dims the whole sky (weather's clouds) applies
there. **`WorldState::heavens`** keeps the clear sky and the climate's weather of the moment
(derived, `#[serde(skip)]`, equal to any other so it never makes states differ): refreshed by
`WorldState::refresh_heavens` where the clock moves (the scheduler's step, `Spent::Skip`) and in
`World::assemble`; `WorldState::sky` reads it (a debug assertion checks it against a fresh
computation) and computes afresh when the clock was moved another way (tests). A moon that
`shines()` is a `SeenLight` with key `moon_key(index)` and `Emitter::Moon(moon)` after the sun in
`light_sources()`, lit by `Sunlight::of` like the sun (its bit the moon's index plus one);
`Emitter::shadow_steps` gives the shadow line of either. `PerceptionView::sky()` has the moons.
The pause menu tells the phase in words and the date (`ui/almanac.rs`: `MoonPhase`, the
day as an ordinal, `Calendar::month_name`); the status bar shows neither. Tune moonlight with
captures of the `courtyard` and `forest` scenarios at a full moon (`skip:111h skip:30m`: midnight
on the 16th) and `--content-dir assets`, which reads `sky.toml` from disk
without a rebuild. The wiki's daylight, moons, and overworld-sight tables come from `sky.toml`
(`Moon::brightest`, `Sun::next_rise`); run `cargo xtask wiki` after changing it.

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
`forest` scenarios (they start at 08:30 on the 11th of Darkening) after `skip:210m weather:rain`
(noon) and `skip:111h skip:30m weather:heavy` (full-moon midnight) with `--content-dir assets`; the wiki's weather tables come from the file.
The climate is Helsinki's (FMI 1991–2020 normals, cited in the file), the months mapped one to one;
each `[[month]]` may give its own clear-day `swing` (`Climate::swing(month)`, interpolated
between the months' middles like the mean).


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
