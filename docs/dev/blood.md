# Blood

Developer notes for working on this part of Ascmearc (moved from CLAUDE.md, #185); the
rules it implements are in spec/11-magic.md. Keep it current with the code, as CLAUDE.md says.

Blood (M17): the pure pattern is `ascmearc-core/src/blood.rs` (`Wound`:
`volume` by kill or big hit (a `big_share`th of the maximum, or a critical), size `blood` percent,
overkill, critical, missile, then a melee blow's `rage`; `spatter`: pool, fan away from the attacker (±45° melee, ±30°
missiles), kill flecks, stopped by opaque cells, walls next to the victim stained on their face;
`Stain`: amount to `CAP` 100, colour and spill time mixed by amount, `faces` bits; `seed` hashes
turn, time, and actor ids with SplitMix: **no keyed draw**). `world/combat/bleed.rs`
(`World::bleed`, called from `fight.rs::resolve` before `hurt`) writes `LevelState::blood` via
`LevelState::stain` (terrain `stains`, data; never on the overworld). No rule reads blood;
`blood_tests.rs` checks a fight is identical with and without it. Perception: `PerceptionView::blood`
(open cells in sight; walls only from a stained face; else `blood_memory` as last seen, updated
in `Perception::remember`). Data: `data/rules/blood.toml` (`content/blood.rs`, `BloodRules`,
`Content::blood()`, carried on `Wound::amounts`: `kill`, `big_hit`, `big_share`, `rage_stage`,
range-checked at load; optional: without it nothing bleeds), creature `blood` (`"#rrggbb"` or `"none"`, default
`blood::RED`), size `blood`, terrain `stains`. App: `ui/blood.rs::stained` shifts a cell's fg/bg
toward the blood (dried by age) in `draw_map` before the shader lights it, so darkvision, memory
dimming, and palettes apply as for terrain; look mode prefixes the terrain with `Stain::word`.
The `blood` switch hides both.

**A raging striker** (#3213, the stages of rage): `World::bleed` sets `Wound::rage` to a melee
attacker's rage degree (`Actor::rage_degree`: the most severe status a resource brings, Raging,
one degree a stage of the rage; `docs/dev/resources.md` "Rage"), and `Wound::volume` adds
`rage_stage` percent a degree after every other factor, so the spray reaches farther as the
volume crosses `Wound::reach`'s steps. A blow that spills nothing still spills nothing; a missile,
a trap's or a spell's blow (`World::spill` with 0) is never scaled, and the char a blow sears
reads the calm volume. Any raging striker, player or creature. Tests: `blood_tests.rs`
(`a_raging_hit_spills_more_by_stage` and its neighbours).

**By damage type** (#1255): `data/damage_types.toml` `blood` (default true) says whether a blow of
the kind spills any; `World::spill` checks `Blow::kind` (the kind that struck, the better of a
sword's two), so one hook covers melee, missiles, spells, and traps. False: fire, cold,
electricity, poison, necrotic.

**Char** (#1255): fire's sibling of blood. The pure pattern is
`ascmearc-core/src/scorch.rs` (`area`: each open cell its jittered share, walls beside on the face
toward it at `wall` percent, half across a corner; `blow`: a struck creature's cell; `add`: amount
to the cap, faces joined, colour from the type's `char.light` to `char.heavy` by amount; `word`;
`seed` hashes turn, time, and the centre cell with a salt apart from blood's: **no keyed
draw**). It reuses `blood::Stain` for storage. `world/combat/sear.rs` applies it: `sear_burst` (from
`spell.rs::cast_burst_reaching`, every caster: spell, scroll, wand, flask, trap, place),
`sear_area` (from `cast_cone`, and `zone.rs::lay_cells` for a fire zone), `sear_blow` (from
`bleed.rs::spill`, before the blood check), `sear_burn_out` (from `world/levels/fire.rs::fire_out`,
ground fire burnt out: `scorch::burn_out`: the fire rules' `soot`, `data/rules/fire.toml`, on the open cells beside it and `wall`
percent of that on the walls' faces toward it, each cell or face only while it has none, never on
what burns or on a fire's remains, `TerrainDef::remains`; their `burnt` on its own cell when a feature
burnt away to its ground; docs/dev/fire.md); all write `LevelState::scorch` via
`LevelState::char` (terrain `stains`; never on the overworld). A damage type chars when it has a
`char = { light, heavy }` (fire). The amounts are `data/rules/char.toml` (`content/scorch.rs`,
`CharRules`, `Content::scorch()`: `area` for a burst (half at its edge) or a cone, `zone` for a
fire zone, `wall` percent on the walls, `blow` on a struck creature's cell; range-checked at load;
optional: without it nothing chars, though fire areas still ignite). The wiki's numbers are
generated from both files (`xtask/src/wiki/stains.rs`: `blood-amounts.md`, `blood-sizes.md`,
`char-amounts.md`). Perception: `PerceptionView::scorch` by blood's exact rules (one
`stained` in `perception/mod.rs` computes both lists), `scorch_memory` in `remember`; the
`scorch` dump layer. App: `ui/scorch.rs::charred` shifts fg toward the char and the ground toward
a darker shade of it (`GROUND`: never lighter than the floor) before `blood::stained`, so blood
lies over char; look mode puts `scorch::word` before the blood's word. No rule reads it;
`sear_tests.rs` checks a fight with fire zones is identical with the char washed away. Tune on
the sunlit courtyard (`zone:fire@2,13,2 wait*11` repeated) and the trap hall's scrolls of
fireball (`move:E pickup` ×4, `identify`, `read:c:45,17`).

Tune by capturing the arena at `wait*8` (first kills) and `wait*40`
(after the brawl, the `arena-blood` golden), and on walls with the walk of the former
`blood-wall` golden (#301): `move:N*3 open:N move:N*2 move:E*36 open:S move:S*3 move:SW move:W*9
move:NW use_tool kick:N*18` at `--scale 2`.
