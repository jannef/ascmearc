# Digging

Developer notes for working on this part of Ascmearc (moved from CLAUDE.md, #185); the
rules it implements are in spec/10-combat.md. Keep it current with the code, as CLAUDE.md says.

Digging (M19, #131) lives in `ascmearc-core/src/world/crafting/dig.rs`. Terrain that
breaks has `hardness` and `becomes` (`TerrainDef::breaks: Option<Breakable>`; the data breaks only
solid terrain, into walkable, transparent, plain ground); `void` (solid rock) has a `face`
(`wall`) it turns into when a cell next to it opens, as mapgen walls open ground. Cells on a
level's edge never break (`LevelState::on_edge`, `breaks_at`). `Action::Dig(Dir)` (`dig:DIR`,
key `u` = `KeyCommand::UseTool`, ADOM's use-tool key, a direction prompt; `a` is the
abilities menu, #156; with a carried light ready in the Tool slot, a lantern, `u` turns it
instead, `Action::UseTool`, `world/items/lamp.rs`, #643) needs `Actor::dig_tool` and the player trained
in Mining (#1391: the skill `data/mining.toml` names, no rule without that file; untrained,
`dig::UNTRAINED`, "You do not know how to mine: that takes the Mining skill."). Both are one
function, `dig::dig_refusal(actor, content)`, read by `start_dig` and by
`PerceptionView::dig_refusal`, so `u` (`input/play.rs`) asks for no direction where the rules would
refuse and sends `dig:N` for the words instead; creatures never dig, so it is the player's rule
only. Tests that dig train the player at Mining 0 (`World::learn_mining`, a `#[cfg(test)]` helper
in `dig_tests.rs`: 0 adds no speed, so the times of before hold); a teacher sells it
(`train_skill`, `docs/dev/npcs.md` "Services"). `start_dig` refuses (no time) or returns
`Spent::Dig(at)`, and `dig` runs `keep_at` with a `dig` action per turn
(priced by `price_of`, so burden slows it): `dig_turn` makes `Act::Dig` noise (`DIG_NOISE` 80,
`SoundKind::Digging`) and adds `dig_work(power, strength)` (power × (Strength score + 10), in
`WORK_SCALE` = 20ths of a hardness point; the talents' `dig_percent` (Tunneler, Breaker) plus the
worn `dig_percent` (a Delving affix) plus Mining's `dig` benefit (#1343) more) to `LevelState::dug` (saved, by position); at hardness ×
20 `break_wall` sets the `becomes` terrain through `set_terrain` (light masks), clears the
progress, bares `face`s around, and pushes `Event::WallBroken { pos, cause: Breach::Dug }`.
Explosions call `World::blast(center, radius, blast, events)` (a burst trap with a data `blast`,
after its damage: the fireball's 1000): every breakable wall in the burst
(line of sight from the center, computed before anything breaks) with hardness below the blast
breaks (`Breach::Blast`; `perceive_events` says "The wall collapses!" for those the player sees).
Perception sees and remembers the rubble like any terrain; `PerceptionView::dig_refusal` and
`is_dug` (a visible wall with progress: look mode's "partly dug") are all presentation gets. The
app bursts the new terrain's `toggle` particles (rubble's dust) on `WallBroken`, like a door's.
Creatures do not dig, and no one digs down or up: digging is sideways, into a wall, and the only
way between levels is the stairs. Times are in the wiki's generated `digging.md` tables.
A blast also blows apart a shut chest whose band's hardness is below it (`World::blast`;
`docs/dev/chests.md`); digging at a chest is refused, a chest having no `hardness` as terrain.
**A mountain on the surface** (the continuous world's `walk`, #3304; `docs/dev/overworld.md`
"Chunks") is a rock chunk: `void` behind a rim of `wall`, so its face toward the field is a wall
to dig into like any other. A cell dug there opens from the field straight into the tunnel, with
no stair, and is under the rock chunk's record (no sky or weather, the underground's
temperature) while the field beside it keeps the surface's; only the world's outer edge stays
unbreakable (`LevelState::on_edge` reads the world level's size, never a chunk's).
A statue of the stoned (`petrified`, #1126, `world/creatures/statue.rs`) is a breaking wall of hardness 1500
(a quarter hour with a pick-axe; no fireball's blast of 1000 breaks it); whatever changes its
terrain, `set_terrain` calls `World::statue_gone`, which spills what it held onto the rubble.

## Mining

`world/crafting/mine.rs` (#1389; tests `world/crafting/mine_tests.rs`), the data `data/mining.toml`
(`content/mining.rs`: `MiningRules`, `MiningBand`, `MiningFind`, `Mined`; `Content::mining()`,
loaded after the branches, so their `ores` are checked against its ore rows). `World::dig` calls
`World::mine(at, wall)` once, after its "crumbles" line, when the wall it dug at no longer stands
(the one line in `dig.rs`). `mine` gives nothing off a branch floor (`Content::branch_level`)
and open rock (a rock chunk's place, `content::ROCK`: every ore allowed, at its danger),
for a statue (`TerrainDef::statue`), or to one untrained in the file's `skill` (Mining; no draws
then). Draws, all on the strike's keyed stream `mine/player`, in this order: the band's `chance` (`MiningRules::band`: the
hardest band not harder than the wall's `hardness`), the check (`combat::roll_natural`: stat
modifier + `skill_effect_of(Mining, Effect::Craft)` (Mining's new `craft` curve, +8 at 100, +12 at
200) + `VigourMods::check(stat)` against the band's `difficulty`; `check::margin` 0 or more), the
row (`MiningRules::at(Content::floor_danger(level, player level), allow-list)`, `pick_weighted`;
a row's weight is `rarity + deeper × (danger − its danger)`, 0 below its danger), and for the gem
row `gem::uncut` (gem by rarity, size by the item level; the roughest cut). Count for ore and
stone: `1 + margin / more_every`, at most `most`. The find is laid on the rubble's pile
(`object::add_to_pile`) and said ("You break out 2 lumps of copper ore."). No mark of its own:
Mining's `dug` mark is the wall's. The ore is `objects/ore.toml` (class `materials`, made of any
metal, its main part the metal: `mine::ore`; named by the variant rule, "lump of iron ore" →
"lump of copper ore"); `recipes/metalcraft/smelt.toml` (`main = { input = "ore" }`, result the
piece) makes the ingot (`docs/dev/crafting.md`). A branch's allow-list is `DungeonDef::ores`
(metal ids; `[]` none), stone and gems kept. The wiki's `mining.md` tables (`xtask/src/wiki/mining.rs`)
give the bands, the rows with their weights by danger, and each branch's ores.

**Veins** (#1390): `[veins]` (`Veins`: `chance`, `count`, `wall`) and an ore row's `vein = { fg,
size }` (`MiningFind::vein`, `Vein`). The loader makes one terrain per vein,
`add_vein_terrain`: a clone of `wall`'s `TerrainDef` (hardness, glyph, ground, `stone`) with id
`vein_<metal>`, name "vein of <metal> ore", a description, and the row's `fg`, appended to the
terrain list after `terrain/`'s (so no hand-made level names one). `MiningRules::vein_of`
maps a terrain back to its metal, `vein_table` is `at` with only the vein rows. In `mine`, a vein
wall skips the band's `chance` draw and the table draw: the check is rolled as for any wall and
gives `count` made, 1 failed (`lay_mined` lays and says it). The trained rule, the branch-floor
rule, and blasts giving nothing are unchanged; `dig.rs` is untouched. Placement is
`mapgen/vein.rs` (`docs/dev/mapgen.md`); the wiki's `mining-veins.md` table lists them, and
`mining-walls.md` leaves veins out.

A greater treasure room (#618) is reached only by breaking a wall: its breach, a found one a
hollow wall that `set_terrain` forgets once broken (`docs/dev/special-rooms.md`).

Hidden caves (#2688, `mapgen/hidden_cave.rs`) are sealed rooms of the same kind on caves, tunnels,
and mines floors: one breach each, found and broken as a greater treasure room's, with a vein led
along the main cave's wall beside it and richer veins in their own walls (`vein.rs`). Digging in
anywhere else is fine too (sequence breaks are allowed: the owner). Nothing in the digging rules
changes for them (`docs/dev/mapgen.md` "Hidden caves", `docs/dev/special-rooms.md`).
