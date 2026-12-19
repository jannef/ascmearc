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
(outdoor and the overworld; add new sky kinds there, nowhere else); terrain `roofed` never does (but for the light that comes in, below).
`Sun::at(time, content.sky())` computes the sun of the moment: `elevation` (tenths of a degree),
`shadow` (cot h along the azimuth, capped at `MAX_SHADOW`), `light` (up from the moment its rim
clears the horizon, `astro::SUNRISE` −0.833°, `SUN_COLORS` by height) and `sky` (`SKY_COLORS`,
fading out at −12°, so a Helsinki midsummer night keeps a faint glow). `daylight::phase(&sun)` is
day (up), twilight (above `CIVIL_TWILIGHT`, −6°), or night. **Look-ahead** is solved on demand,
never per turn: `Sun::next_rise`/`next_set(from, sky)` (`astro::sun_crossing`: the hour angle of
the crossing from the height's formula, three passes for the declination, then the exact second
by asking `Sun::is_up`) for resting until dawn or dusk (`world/turn/rest.rs`) and the wiki's
daylight table. `time::DAWN` (06:00) is only the day's turn for the daily checks, not the
sunrise. `Sun::shadow_steps(height)` is the one shadow line (core terrain shadows use it, and the
client's `render/casts.rs` to tell which of them a wall casts). `Sunlight::compute` marches each cell in line of sight (and the ring of cells beside them, the wall faces)
toward the sun, reading heights as it goes (terrain `height`, `Content::tallest_terrain` bounds the reach); it is not cached.
That is the game's light, for sight: whole cells, lit or not. How a shadow looks (its penumbra
from the disc, `sun_diameter`, and its depth by the sun's height) is the GPU's, from the cells
it shades (`docs/dev/rendering.md` "Sun and moon shadows"). The sun is
a `SeenLight` with key `SUN_KEY` and `emitter: Emitter::Sun(sun)` (point lights:
`Emitter::Point { pos, preset }`; use `SeenLight::pos()`/`preset()`), last in `light_sources()`;
sky light goes into base light. **Light indoors** (#3483; `light/indoors.rs`, `SkyView`):
a roofed transparent cell `n` steps (eight-way, through roofed transparent cells only) from the
nearest unroofed transparent cell gets `Sky::open_ground()` (glow + sun + shining moons) times
`keep`% per step, up to `reach` steps (`[indoors]` in `sky.toml`, `content::IndoorLight`; 0 without
it, so fixtures get none), into base light like the glow. It is **not stored**: `SkyView::of`
floods the cells read plus `reach` around them from the terrain of the moment, once a turn for the
player's light area (`perception/lighting.rs`) and per roofed cell for a creature's look
(`sight::light_but`), so it can never go stale through a door, a dig, or a chunk load; a cell's
value depends only on the cells within `reach` of it, so both paths agree (`check_invariants`).
`PerceptionView::sun()` gives the sun and sky of the moment on a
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
`light_sources()`, lit by `Sunlight::compute(shadow, light, ...)` like the sun;
`Emitter::shadow_steps` gives the shadow line of either. `PerceptionView::sky()` has the moons.
The pause menu tells the date (`ui/almanac.rs`: the day as an ordinal, `Calendar::month_name`)
and, under it, each moon's phase ("The sky's events" below); the status bar shows neither. Tune moonlight with
captures of the `courtyard` and `forest` scenarios at a full moon (`skip:111h skip:30m`: midnight
on the 16th) and `--content-dir assets`, which reads `sky.toml` from disk
without a rebuild. The wiki's daylight, moons, and overworld-sight tables come from `sky.toml`
(`Moon::brightest`, `Sun::next_rise`); run `cargo xtask wiki` after changing it.

**The sky's events** (#3381; `light/events.rs`, the words `light/almanac.rs`): eclipses of the
sun (a moon's disc over the sun's, seen from the land, the sun up: total, annular, partial),
eclipses of a moon (in the world's umbra, `asin(1/distance)` less the sun's radius, the moon up;
the penumbra is left out), two moons meeting (within `conjunction` degrees from the land, both
up, the sun down; "passes before" when the discs overlap), and the great alignment (every moon,
at least two, within `alignment` of the sun–world line). **Pure functions of time**:
`events::at(time, sky)` and `events::on_day(time, sky)` (the day looked at every `STEP`, two
minutes, but only in the hours an hourly geocentric check, `near`, leaves open; each event once,
at its greatest). Nothing stored, so the almanac can foretell them (the wiki's list). Angles are
`libm`, rounded to thousandths of a degree (`events::milli`) before any comparison. The moon's
place for the events is shifted from the world's centre to the land (`astro::topocentric`, by
its `distance` in world radii); its light still uses the place from the centre. Each moon's
ascending node slides westward once every `node_period_days` from `node_longitude`
(`astro::node_longitude`; 0 days: it stands still), so eclipse seasons drift through the year.
The data: `sun_diameter`, `moon_diameter` (a standard moon's; a moon's is that times its `size`
over 100), `conjunction`, `alignment` at the top of `sky.toml`; `id`, `node_longitude`,
`node_period_days`, `distance` per moon. A moon's name is the lexicon's `moon:<id>`. **The
chosen sky** (the owner left orbits and sizes to us, "within reason"): the Moon keeps its 30-day
cycle, 5.14° tilt, and light, at 60 world radii, 0.55° across against the sun's 0.53° (so it can
cover the sun wholly), its nodes round in 6,800 days (Earth's Moon's 18.6 years); **Wrecca** is
a second moon, small (size 40, 0.22°: only annular eclipses of the sun) and dark (`color` none:
no light, no shadows, no lighting cost, and `full_moon_up` skips a moon that gives no light), at
32 radii with an 11-day cycle (its sidereal period from the Moon's by Kepler's law), tilted 3°,
its nodes round in 1,200 days; its 11 days 3 hours (`period_hours`) moves its new and full moons
through the hours, so its eclipses fall by day and by night. The rates seen from the land, days
with each event in the century from 1444: the Moon's eclipse of the sun none (its lore timing:
new at midnight, the sun down), its own eclipses 288 (123 total); Wrecca's eclipses of the sun
146 (61 annular, 85 partial, about one and a half a year), its own 664 (550 total, the world's
shadow wide at 32 radii); the moons meeting 77 (33 with Wrecca before the Moon); the great
alignment 25 (one every four years). The counts over a century are the wiki's generated table
(`xtask/src/wiki/sky_events.rs`); print any span with `ASCMEARC_FROM=1444 ASCMEARC_YEARS=10 cargo
test --release -p ascmearc-core --lib print_sky_events -- --ignored --nocapture`. **What tells
them** (`light/almanac.rs`, words `messages/sky.toml`): `almanac::now` for the pause menu (a
line per moon, its phase and whether it is up, then a line per event under way; from the clock,
as an almanac knows it, underground too), `almanac::at_birth` for Born under the stars (after the
birth line) and the story (after the line of the chapter marked `sky = true`, `02-birth.toml`;
`background::retold`): the phases at noon of the birth day and the day's events. Text only: no
rule reads an event (a play effect for a birth under a rare event is a later decision of the
owner's), and the light ignores eclipses.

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

**Weather overrides** (#3542; `content/weather.rs`): a campaign's `campaign.toml` may list
`[[weather_override]]` spans: `from` and `until` (calendar dates by the month names of
`data/calendar.toml`, `Darkening 9` or `Darkening 9 06:00`; `until` exclusive, both in one year),
`year` (`"start"`, the year the run's scenario starts in; a number; omitted, every year), and what
it sets, `sky` (a weather, `heavy_rain`) and/or `air` (`{ min, max }` in °C, the open air's floor
and cap). They are checked at load (`check_overrides`: real dates and times, `from` before
`until`, a known year and sky, an `air` that sets something within -40 to 40 °C, no two spans
setting the sky, or the air, in times that may meet; each error names the span). They live in
the **run's climate**: `Content::climate_for(scenario)` is the shared `Climate` with its
campaign's spans and the scenario's start year (made once at load, `load_run_climates`; the
shared one for a campaign with none), read through `WorldState::climate`, so a span needs no
state and every draw follows: `weather_at` and `blend` take the span's sky (`Climate::sky_at`,
at once and steady, as a dev override, which still wins over it) and `temperature::outdoors`
holds the air within it (`Climate::air_at`), and with them snowfall, the snow pack, the ice, the
almanac, the weather news, and look mode. Call sites that draw the weather take
`state.climate(content)`, never `content.climate()` (which stays right for what spans never
change: the weathers' looks, `[snow]`, the means). The Ascmearc's early snow of its first winter
is three of them; the wiki's table is `xtask/src/wiki/weather.rs` (`weather-overrides.md`).
Tests: `weather.rs` (the sky, the air, the year, a run), `content/weather.rs` (the checks),
`world/levels/snow_tests.rs` (`a_spans_snow_lies_through_it_and_melts_after`).


**Snow** (`snow.rs` the model; `world/levels/snow.rs` the rules; `perception/snow.rs`; data
`[snow]` of `data/weather.toml`, `content/weather.rs` `SnowDef`; `docs/design/snow.md`): rain and
heavy rain fall as snow while `temperature::outdoors` is at or below `snow_below`
(`weather::snowfall`, `weather::snows`: the one test). Everything that reads the weather keeps
reading rain. **The pack** (`snow::Pack`: water in µm, density in thousandths of a kg/m³) is one
cover for the whole open sky, reckoned by `snow::tick` in the ice's ten-minute ticks from bare
ground at `ice::season_start` under the run's climate's own weather, its spans included (the
dev override changes what falls, never the pack), kept with its running tally of water fallen and that tally at each hour of the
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
hashed): `World::mark_snow` from `after_tread` through `World::tread_snow` (every step, player
and creatures alike, and a stride's cells, `stride.rs`; none for a creature with `flies` or one
incorporeal), `set_alight` (`fire.rs`), `World::shock` with `Shock::Heat`, and
`break_wall` (`dig.rs`); a marked cell holds `Cover::fallen_depth(T)` times its share, never more
than the pack. A stored square keeps none (`stored.rs::take_layers` drops them); no rule reads
them. **Perception** (`perception/snow.rs`): under the open sky `SeenSnow` (`snows`, the pack in
µm so a cell's share of it rounds as the rules' does and look mode names the band a step is
priced by, the seen marked cells' snow in mm); `PerceptionView::snows`, `snow_pack`, `snow(p)` (a seen cell
with its mark, a remembered one today's pack on its remembered terrain); seen blood the snow
buried (`snow::buries`: the water fallen since `Stain::spilled` at the `fresh` density times the
share, deeper than `buries`) is left out of the snapshot. `World::weather_news` compares
(weather, snows) as it compares the weather. The client draws `[[rain.snow]]` and
`[[heavy_rain.snow]]` instead of the rain's particles while it snows (`ui/rain.rs`), sends each
cell's snow to the map shader, which draws it over the ground (`ui/snow.rs`; docs/dev/rendering.md
"Snow on the ground"), and
look mode reads the band's `snow:<band>` adjective (`content/data_word.rs`). Tune the look with
captures of the `winter` scenario (the courtyard in Frostmere) after `skip:` into Thawmonth, and
`weather:rain` there for the flakes. The wiki's snow tables come from `[snow]`
(`xtask/src/wiki/weather.rs`); `cargo xtask balance --only snow` prints the season's depths.

**Leaves** (#3543; `leaves.rs` the model; `world/levels/leaves.rs` the rules; data `[leaves]` of
`data/weather.toml`, `content/weather.rs` `LeavesDef`, and `[terrain.seasons]` on the plant in
leaf, `content/terrain.rs` `Seasons`): every deciduous tree and bush, and the grass and flowers
under the open sky (#3599), shows the terrain of its
prototype's phase (bare, buds, mouse-ear, fresh, summer, ruska, thinning; `leaves::Phase`), so
sight, sun shadows (`height`), the glyph, snow on the boughs, and the name are plain terrain facts
and the field of view reads `TerrainDef::transparent` as before. The phase comes from two
sums in tenths of a degree times hours (`leaves::Sums`), reckoned hour by hour from noon of
midwinter (`leaves::year_start`) under the run's climate (`WorldState::climate`, its campaign's
spans included): warmth above `warm_above`, and,
from the first day after midsummer with less sun than `ruska_day` (`leaves::autumn_from`, by
`Sun::next_rise`/`next_set`), cold below `cool_below`; kept in the ice curves' cache
(`IceCurves::leaves_to`; not state). A phase's terrain is a terrain of its own (the trees' `bare_tree` ...) or written as the
fields it changes on the plant (`terrain::PhaseSpec::Changed`, the grass's and flowers'): the
loader makes it from the plant's table with those fields over it, right after the plant
(`load_world.rs` `phase_terrains`), so its id is its own and the rest follows the plant. Every plant follows one of `PROTOTYPES` (10) delay classes
by a hash of its place and the run's salt (`leaves::prototype`, `leaves::salt`: a hash of the
seed, so the snapshot carries it and not the seed), each with its thresholds stretched up to
`spread` percent either way. Once a game hour (`World::leaves_now`, kept in `World::leaf_hour`,
not state) the ten prototypes' `leaves::Leaf`s are worked out: the phase and the progress
through it in thousandths (`leaves::leaf`), never per plant or per turn. The colour is the
prototype's, lerped by the progress from the phase's colours (its terrain's `fg`, then
`[terrain.seasons] colours`) toward the next phase's first (`Seasons::colour`); the snapshot
carries the hour's prototypes on a level under the open sky (`leaves::Seen`,
`Perception::compute`'s `leaves`), and the client draws a plant whose terrain, seen or
remembered, is its prototype's phase in that colour (`PerceptionView::leaf_colour`). A remembered
plant of another phase keeps its terrain's colour. `World::update_leaves` (from `update_ice`, so
every time step of a turn, a rest's included) shows the player's level anew
(`LevelState::show_leaves`, sky-exposed records only; the plant a feature stands on, its cell's
`ground`, else the level's floor, else its own default, likewise) when a prototype's phase or the level
changed, dropping the level's light cache; `World::assemble`
does it before the first perception; a chunk made or loaded is shown as the year has it
(`leaves_as_the_year_has_them`, beside `ice_as_weather_left_it`) and a stored one lets its plants
go back to the plant in leaf (`let_leaves_go`), so a stored square's diff holds none of it. The
wiki's table comes from `[leaves]` and `leaves::year` (`xtask/src/wiki/weather.rs`); `cargo
xtask balance --only leaves` prints the day each phase begins.
