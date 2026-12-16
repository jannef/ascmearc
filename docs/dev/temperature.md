# Temperature and ice

Developer notes for working on this part of Ascmearc (moved from CLAUDE.md, #185); the
rules it implements are in spec/04-perception.md. Keep it current with the code, as CLAUDE.md says.

**Temperature** (`temperature.rs`; M26): `Temperature` is tenths of a
degree Celsius (`celsius()`/`fahrenheit()` round to whole degrees for display). Underground it is
fixed per level (`ChunkRecord::temperature`, from the level file's `temperature`, else the
branch plan's in `data/dungeons.toml`, else `UNDERGROUND` 10 °C, as a rock chunk's on the
surface is, a mountain's, `mapgen/fill.rs`; refused on sky-exposed levels); under the open sky `temperature::outdoors(seed, time, climate, override)` is stateless
like the weather: the month means (`temperature` per `[[month]]` in `data/weather.toml`,
interpolated between mid-months) plus a cosine day swing (coldest 04:00; `swing` at the top of the
file, times each weather's `swing` percent) less the weather's `chill`, blended across weather
changes by `weather::blend` (the one place the clouds' and the temperature's hour-long
transition is decided), held within a campaign span's `air` (`Climate::air_at`; the run's
climate, docs/dev/sky.md "Weather overrides"). `WorldState::temperature_of(record, ..)` is the one place a place's
temperature is decided (a level's record, or on a chunked level a chunk's,
`docs/dev/overworld.md` "Chunks"), and `WorldState::temperature_at(level, .., pos)` a cell's (its
place's, `LevelState::record_at`, plus a hot or a cold special room's, `docs/dev/special-rooms.md`, or a wizard's hearth, placed by
hand, `docs/dev/towers.md` "Polish"); `World::temperature()` (ground
truth, at the player's cell), `World::temperature_at`, and `PerceptionView::temperature()` (the
player feels it where they stand) read it. The pause menu's line on the world tells it (`ui/almanac.rs`, after the weather: `rain at
4 °C`, out of the weather `the air at 10 °C`), in the settings' unit.
Only the cold-blooded feel it (below).

**Cold blood** (`world/character/cold_blood.rs`; the lizardfolk's Cold-blooded,
`data/talents/cold_blooded.toml`, granted by `races.toml` `talents`): a talent effect
`temperature_speed { bands }` (`talent::WarmthBand`, checked by `WarmthBand::check`: ascending
`below` °C, the last band open) puts the holder in the band of `WorldState::temperature_at` its
cell. `World::warmed` scales every price by 100 / (100 + the band's percent) in
`World::burdened`, the one place prices are finished (so steps, attacks, spells, waits, and
overworld journeys alike; `price_until`, a rest's last turn, escapes it as it escapes the burden):
deterministic, read from the clock and the cell, never from frames. `World::blood_turn` runs as
`run_turn` ends: the player's band is kept in `WorldState::blood_band` (saved, hashed; `None`
without the effect, so other runs hash as before), the first one unsaid, and coming into another
band `say`s its `slower` line (from a quicker band) or `faster` line (from a slower one), which
stops a rest. The bands (−25 % below 0 °C, −10 % below 10, plain below 25, +10 % below 35, +20 %
above) and lines are data; the wiki states them (`wiki/src/temperature.md` "Cold-blooded", and the
generated racial talents table). The same talent wades still, running, and shallow water (all three depths) as a
stone floor, price and noise (`terrain_as` with `noise`), but not deep water: that stays a Swim
check (docs/dev/progression.md). Tests: `world/character/cold_blood_tests.rs`.

**Ice** (`ice.rs` the model, `world/levels/ice.rs` the rules; M26): water terrain with a
`freeze` table grows ice; terrain with `ice = MM` is what ice of at least that thickness looks
like (`Content::ice_terrain`, `ice_look`). Deep water freezes too (#3375; `below` −3 °C at
rate 20: a lake's ice holds a person after about three days at −10 °C, none after a mild night):
the load check lets water that freezes be deep (`swim`) instead of walkable, its ice is walked on
like any, and a fall through it leaves one swimming (the light goes out, by `World::dive_in` on a
step without the dive's line and by `World::fall_in` when a burst melts the ice under one; the Swim check follows as in any deep water); a creature that cannot swim, left in deep water when the ice goes (a fall, a burst, a thaw, a square loaded in another season), swims out as the untrained player does (`World::open_to`, `swim.rs`; #3406), so nothing is stranded on a lake; a stroke trains no wading
(`train_wade`), and deep water carries electricity at its own dearer cost a cell (its
`conducts`, `World::water_reach`; #3387); its ice, like any, carries none. Tests: `world/levels/ice_deep_tests.rs`. Ice is kept per level, sparsely, in µm
(`LevelState::ice`: `Ice { water, um }`), and the terrain grid shows its look (the water when
too thin), so sight, memory, look mode, and noise just follow; ice and freezing water are
transparent and lightless (validated), so light masks never need invalidating. **Never tick
ice per cell per second**: `LevelState::advance_ice` brings a level (on a chunked level, each
chunk under its own record) up to a time in fixed 10-minute ticks of the clock. The numbers are physical: growth follows Stefan's law (the square of
the thickness grows by 400 000 µm² per tick per tenth of a degree below the water's freezing
point, times the terrain's rate: 2.4 cm per √(°C·day), about 5 cm in a day at −5 °C and 13 cm
in three days at −10 °C, quickly at first and ever more slowly; above 0 °C it melts 5 µm a tick
per tenth of a degree, 7.2 mm a day per degree; at most `ice::MAX_MM` 1 m), and what ice holds is
Gold's formula with `A` = 3.5 kg/cm², 35 g per mm² of thickness squared (5 cm holds 87.5 kg, a
person with a pack; 15 cm 787.5 kg), an actor's weight being its creature's base weight plus
everything it carries (`ice::gives_way`, below). The ticks (`ice::ticks`, each at its middle's temperature plus a special
room's warmth at the cell; `ice_until` the last tick done) group cells by (water, thickness,
warmth), so it is exact however time passed (rests,
skips, journeys) and a year away is cheap. It runs on the current level as the clock moves
(`run_turn`) and as perception begins, and for a new sky-exposed level over `ice::PRE_ROLL` (30
days) on instantiation (and for a new level with a hot or a cold room). **A square of the world
keeps no ice while it is stored** (#3269; `world/levels/ice_curve.rs`): as a square is stored
(`World::let_ice_go`, from `evict.rs`) its ice is dropped and its cells show their water again,
so what the player or a spell did to it is gone; as it is made or loaded
(`World::ice_as_weather_left_it`, from `surface.rs::make_square` and `evict.rs`) each cell of its
open water that freezes gets the ice the weather alone gives it then, a pure function of the
seed and the time, so a square's ice never depends on when it was first visited, made, or
stored, or what was loaded before it; a square works out each water's ice once per warmth in it,
not per cell, and asks no cell's warmth on a level with no special room (#3416). **One curve per
temperature source**, not per cell
(`IceCurves`, `World`'s, not state): under the open sky, each water's ice at each warmth a room
adds (with the weather's override), ticked as `advance_ice` ticks from open water at
`ice::season_start`, the middle of the climate's warmest month (July, 22 °C) at or before the
moment: the last warm spell, when every summer has melted the winter's ice (computed for the
built-in climate: ticked without a break over five years for 40 seeds, every water's ice was
gone by the end of March and none was left at mid-July), so the reckoning starts where the
water would be anyway, at most a year of ticks, worked out once and
kept up as the clock moves; where the record's temperature is fixed there is no warm spell, and
`ice::settled` gives what that temperature held forever leaves (1 m colder than the water
freezes at, none otherwise), with no ticks. What stood or lay in the water stands or lies on
the ice: positions are cells and whether a cell is water is its terrain, so nothing is moved
(creatures, items, corpses alike). A loaded square keeps its ice, changed or not, in the save,
so saving changes nothing. Stepping onto ice goes through `World::tread` (player and creatures
alike, and one who makes way for the player onto their old cell, `talk.rs::swap_places`; weight
from `Actor::weight`, `ice::gives_way`: no draw up to what it holds, a keyed draw up to twice
that), then `tread_price` (the `climb` action from water onto ice) and `after_tread` (the plunge:
`freeze.plunge` dice through `hurt` with `Harm::Spared`, never the last hit point,
`Event::FellThroughIce`). `World::fall_in` is the one place of a plunge, walked or by a burst: a
player trained in Swim then makes a check (`World::keeps_afloat`, two keyed draws after the
plunge's dice: Toughness's modifier, `Effect::Swim`, and the talents' Toughness checks against
`[plunge] difficulty` of `data/rules/tuning.toml`, 11), which halves the dice's hit points, rounded down, before resistance, and
marks `Use::Swim` whatever came of it; no check and no draw for one untrained or with the talents' `plunge_proof`. A status's
`ice_holds` (Water walking's `water_borne`, `Actor::ice_holds`) keeps the ice whole under its
bearer: `World::tread` holds them with no draw, however thin, and `World::shock` leaves the cell
they stand on. Bursts: `World::frost` (instant freeze; the frost trap, a burst with
`frost`; dev `freeze:x,y,r`, which also shows the `frost_burst` effect of `data/effects.toml`
through `World::frost_look`) and `World::shock` (`Shock::Heat` melts: the fireball trap, a burst
with `heat`; `Shock::Blast(um)` shatters thinner ice: a spell type with `shatter`, force, with a `blast`,
`spell_type.rs::SHATTERS_UM` a point; dev
`thaw:x,y,r`) are the hooks traps (`world/fixtures/trap.rs`, `docs/dev/traps.md`) and spell types (`docs/dev/spells.md`, a single cell at radius 0) call. Saved and hashed. **Electricity in water**: `World::water_reach(cell, reach)` (`world/magic/spell_arc.rs`) is the water a cell's terrain `conducts` through, over 8 neighbours, each cell at the cheapest cost there, bounded by the spell type's reach, walked when electricity harms a creature standing in it (`docs/dev/spells.md`): ice is its own terrain with no `conducts`, so it parts a pond; nothing is stored. Tests: `ice.rs`, `temperature.rs`,
`world/levels/ice_tests.rs` (growth/melt over rests, weight, falling in, climbing out, sinking objects,
creatures, bursts, saves, replays, a year's catch-up), `world/levels/ice_load_tests.rs` (a
square's ice stored and loaded: a melt gone, the same ice whatever the history, what was in the
water on the ice, a replay and a save across it). Tune the look with captures of the Frost
Grotto (hub stairs nook, the `>` below the first) and the courtyard in winter (`skip:` into
Deepwinter) with `--content-dir assets`. Terrain `variants` (presentation-only:
`TerrainDef::glyph_at`, a glyph per cell by position) draw thin ice's hairline cracks. Snow lies on
ice and thick ice as on ground and never on thin ice (terrain `snow`; `docs/dev/sky.md` "Snow");
it does not change how ice grows (`ice::tick` reads no snow).
