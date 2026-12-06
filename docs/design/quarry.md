# Quarry: anyone marks their prey, the ranger hunts it better

Design document (2026-12-06) for #3128, part of #2791. Written against `origin/main` 40d968704.
Nothing here is built yet; §6 splits it into PRs. Every number is data, never a code constant. The
game keeps the numbers hidden; the wiki states them exactly.

The Ranger's other changes are settled (`docs/design/class-ranger.md`). Its §2 sketch was not a
starting point here.

## 1. Summary

| Question | Answer |
|---|---|
| The common mechanic | **Mark quarry**, everyone's ability: spend a turn to mark one creature you see. For a few minutes it is *your quarry*, and your attacks at it are surer and deadlier. The mark is a status on the creature. Survival makes it last longer, and marking trains Survival. §3 |
| How the ranger enhances it | **Favoured prey** (level 1) adds its to-hit and damage at your quarry, and you see your quarry in the dark. **Master hunter** (60) adds its line again. **Pack tactics** lets the companion share the bonus at your quarry. §4 |
| The kill count | `Quests::prey` goes. The kill tally stays: kill quests read it. §5 |
| Sworn foe | Stays as it is. It is a sworn kind, a passive pick. Quarry is one creature, marked in the moment. They add up. §5 |
| Fēolaga and the name | The word *quarry* becomes the mechanic's. Fēolaga's power folds in: a creature its arrows hit becomes your quarry, with or without a companion. The companion part is unchanged. §5 |
| New pieces | 1 ability and action (`MarkQuarry`), 1 action price, 1 rules file, 1 status file, 1 Survival benefit and mark. The ranger's side reuses the `scent` sense and the `favoured_prey` hook. §3, §4 |

## 2. Decisions

| # | Decision | Why | Source |
|---|---|---|---|
| D1 | Everyone has Mark quarry, as everyone has Salvage and Shield bash | The owner's standard: a shared system any character uses; the class only makes it a little better. A Survival gate would leave most characters out | #2994 (Rage redo after #2973); `ability.rs:107-110` (Salvage, "Everyone has it"), `:148-151` (Shield bash) |
| D2 | The mark is a **status** on the creature (`quarry`), not run state | A status already has a duration, degrees, refreshing, a look-mode word (`seen`), saves, and a sense that finds its sufferers in the dark. No new field on the world, nothing to clean up when the creature dies or the level is left | `status/README.toml` (`seen`, `eases`, `stacking`); `perception/seeing.rs:366` (`scented`) |
| D3 | It is a skill use, not a spell | Marking is reading a creature's ways, not magic. Intimidate is the model: a seen foe, a turn, a skill trained | `world/skills/intimidate.rs`; the owner: spell-like effects are spells |
| D4 | The bonus is **yours**: to-hit and damage on your attacks at your quarry, read where Favoured prey is read now | "Your quarry" means yours. The hook already exists (`World::favoured`, `ambush.rs:234-275`) and the ranger's bonus adds there too. Owner question Q1 offers the other way | `world/combat/ambush.rs`; `fight.rs:974` |
| D5 | No "one quarry at a time" rule | It would need run state (D2). Each mark costs a turn, and it wears off. Marking a whole pack costs a turn per creature, which is its own limit | smallest machinery (#2919) |
| D6 | Survival sets how long the mark lasts, not how big the bonus is | One number that grows, as Intimidate's degrees grow with the skill. The bonus stays one flat pair in data, easy to tune | `rules/intimidate.toml` (`degrees`); `skills/survival.toml` |
| D7 | The ranger's tracking is the existing `scent` sense on the quarry status | Zero new code: Blood scent already shows the sufferers of a status in the dark, within a radius, in line of sight. "Through stone" would be a new sense (Q3) | `talents/blood_scent.toml:8`; `talent/senses.rs:72-73` |
| D8 | `Quests::prey` is removed | Its only readers are Favoured prey and Pack tactics. Saves are pinned per version: no shim | `world/people/quest.rs:120-122, 175-177, 1171-1174`; `ambush.rs:269`; `pack.rs:79` |
| D9 | Sworn foe stays unchanged | It is already the shared, pickable kind-wide bonus. Quarry adds a per-creature, in-the-moment choice, which Sworn foe is not | `talents/sworn_foe.toml` |
| D10 | Fēolaga's power marks your quarry | The issue asks for the name to be settled. Folding gives the word one meaning for the player: "your quarry" is the creature you marked, by hand or by this bow | `uniques/feolaga.toml`; `world/allies/quarry.rs`; `wiki/src/magic-items.md:405-410` |
| D11 | Creatures never mark | Nothing gives them the ability, so the status is only ever the player's mark | as Rage, `docs/design/rage.md` §7 |

## 3. The common mechanic: Mark quarry

**Who:** everyone. `Ability::MarkQuarry` ("Mark quarry") is listed in the Skill group after Salvage
while `data/rules/quarry.toml` exists, as Salvage is listed while its rules exist
(`ability.rs:533-534`). It is in the one registry and the `a` menu, with no key of its own.

**Use:** `mark_quarry:X,Y`, aimed at a cell (`Aim::Cell`, as Intimidate). It takes the `mark_quarry` action's
time (`data/actions.toml`, `mark_quarry = 1000`, a wait's price). It is silent: no noise, no check, and
the creature is not told. Marking before an ambush is fine.

**Refused, taking no time** (as Intimidate refuses, `intimidate.rs` module docs): at your own
cell, out of `range`, or at no creature you see (`World::seen_creature_at`). Any creature you see
can be marked, hostile or not.

**The mark:** the creature gets the rules' `status` (`quarry`), at `degrees` plus what your
Survival adds. Marking it again refreshes it (`stacking = "refresh"`). You are told "You mark the
{creature} as your quarry." Look mode shows it: "A kobold (hostile, your quarry)", through the
status's `seen`. The status says nothing as it fades, as every creature's status does.

**The bonus:** your attacks at a creature suffering the status get the rules' `to_hit` and
`damage`. That covers blows, shots, and throws, everything `World::resolve` profiles
(`fight.rs:974`). It is read in `World::favoured`, which today returns early for a player with no
talents (`ambush.rs:248-250`); the quarry check comes before that guard.

**Survival:** it gains a benefit, `{ effect = "quarry", curve = ... }`, the degrees it adds. It
also gains a mark, `{ on = "mark_quarry", chance = 25 }`, earned on each mark made. Untrained, the
benefit is its value at 0.

`data/rules/quarry.toml` (new):

```toml
# Marking your quarry (#3128; the Mark quarry ability, everyone's): a creature you see, within
# `range`, becomes your quarry for a while. It takes the `mark_quarry` action's time (actions.toml) and
# makes no sound. Your attacks at it get `to_hit` and `damage`.
range = 10
# The status the mark lays on it, and its degrees before Survival (each degree is the status's
# `eases`: a minute). Survival's `quarry` benefit adds degrees (skills/survival.toml).
status = "quarry"
degrees = 2
to_hit = 1
damage = 1
```

`data/status/800-quarry.toml` (new): `seen = "your quarry"`, `max = 8`, `stacking = "refresh"`,
`eases = 60`, no `combat` (the bonus is yours, D4), no `start` or `end` (no player suffers it).

Survival's line: `{ effect = "quarry", curve = [[0, 0], [100, 4], [200, 6]] }`. Untrained, a
mark lasts 2 minutes (20 base turns); at Survival 100, 6 minutes.

**Perception:** the player marked it, so the player knows. The look word comes from the status's
`seen` on a creature the snapshot already shows. Nothing about an unseen creature is shown. The
bonus is a hidden number, as every to-hit is; the wiki states it.

## 4. How the ranger enhances it

| Talent | Today | After |
|---|---|---|
| Favoured prey (level 1, granted) | +1 to hit, +2 damage at the kind you killed most (`talents/favoured_prey.toml`) | The same `favoured_prey` effect, now **at your quarry**, on top of the mark's own bonus. It also gains `{ kind = "scent", status = "quarry", radius = 12 }`: you see your quarry in the dark, within 12 cells, in line of sight. Description reworded (en + fi) |
| Master hunter (level 60, granted) | Its second `favoured_prey` line and bow and crossbow threat | Unchanged in data. Its line now adds at your quarry. Description reworded |
| Pack tactics (Wayfarer pick, ranger's at 18) | `shares_favoured_prey`: the companion's attacks at your favoured prey carry your bonus | The same effect, at **your quarry**. `World::is_prey` (`pack.rs:77-83`) becomes "suffers the quarry status". Description reworded |
| Sworn foe (Weaponcraft pick) | A sworn tag | Unchanged (D9) |

The ranger is better at Quarry in three small ways: a bigger bonus, seeing the mark in the dark,
and a companion that shares it. The ranger also starts with Survival 2d6+10
(`classes/07-ranger.toml:6`), so its marks last longer and keep growing. No talent is added and
no class gate: the effect kinds stay open to any talent that names them.

Code names stay: the effect kinds `favoured_prey` and `shares_favoured_prey`, and the talent ids.
Only what they are measured against changes.

## 5. What is removed or folded

| Thing | Where | After |
|---|---|---|
| The favoured prey kill count | `Quests::prey` and its field (`quest.rs:120-122`, `175-177`), its update in `tally_kill` (`:1171-1174`), its place in `is_empty` (`:137`) and `unknown_to` (`:209`) | **Removed.** The kill tally (`kills`) stays: kill quests read it |
| Favoured prey's reader | `ambush.rs:265-273` | Reads the quarry status on the target (`content.quarry().status`) |
| Pack tactics' reader | `pack.rs:77-83` | The same |
| Fēolaga's Quarry power | `world/allies/quarry.rs`, `quarry_struck` | **Folded.** A hostile creature its arrow hits is marked as your quarry for free and with no time, at your mark's degrees, whether a companion is there or not. Then, as today, the companion goes for it, with the Savage and the bite's resource. Its `phrase` is reworded (en + fi): "Whatever its arrows strike becomes your quarry, and your companion runs it down at once, ..." |
| The word "quarry" | `wiki/src/magic-items.md:405-410` is its only player-facing use | It means the marked creature. In code, `CompanionData::quarry` (the creature the beast was set on, by Sic 'em or Fēolaga) and `Power::Quarry` keep their names; `docs/dev/companion.md` says which is which |
| Sworn foe | `talents/sworn_foe.toml` | Kept (D9) |

The doc and spec lines that say "the kind killed most" change with slice 2: `spec/12-character.md:195`,
`docs/dev/quests.md:29`, `docs/dev/progression.md:35, 217`, `docs/dev/allies.md:251`,
`docs/dev/animated.md:118`, `docs/dev/companion.md`, and the comments at `ambush.rs:14-15, 234-237`,
`pack.rs:9-11`, `ally.rs:37` and `quest.rs:1159-1161`.

## 6. Slices (test-first, one behaviour per test)

Each slice is one PR. It writes its tests first and sees them fail. Tests reach their state by
direct setup (`summon:`, `skill:`, `afflict:quarry`, a world built in Rust). They compare against
the rules file's values read from content, never a number copied from data.

| # | Slice | Red tests (core unless named) | Snapshots | Docs, spec, wiki | en + fi lines |
|---|---|---|---|---|---|
| 1 | **Mark quarry, everyone's.** `data/rules/quarry.toml` and its loader; `status/800-quarry.toml`; `mark_quarry = 1000`; `Ability::MarkQuarry`, `Action::MarkQuarry` (`mark_quarry:X,Y`), `world/skills/mark_quarry.rs`; Survival's benefit and mark; the bonus in `World::favoured` | `world/skills/mark_quarry_tests.rs` (new): `a_commoner_has_mark_quarry` (no Survival); `marking_a_seen_creature_lays_the_status` (and spends the `mark_quarry` time); `marking_nobody_takes_no_time`; `marking_out_of_range_takes_no_time`; `survival_adds_degrees` (degrees = rules' `degrees` + the benefit at the player's value); `marking_earns_a_survival_mark` (`rig` for the one draw); `a_blow_at_your_quarry_carries_the_bonus` (the profile against the same unmarked creature differs by the rules' `to_hit` and `damage`, for a player with no talents); a content test: an unknown `status` in the rules is refused; one `replay --create`/`--verify` | `crates/ascmearc/src/ui/screen_snapshots.rs`: the abilities menu with Mark quarry; look mode at a marked creature | `spec/12-character.md` (a Quarry bullet), `spec/10-combat.md` (the bonus); `docs/dev/cli.md` (`mark_quarry:`); `docs/dev/screens.md` if the menu case needs it; wiki `skill-uses.md` "Marking your quarry" with a tested `> **Example:**` box, `skills.md` (Survival), `abilities.md` (generated), `status-list.md` (generated), `TERMS.md` | ability name and description; "You mark the {creature} as your quarry."; the refusals (Intimidate's `OUT_OF_RANGE` is shared); status name and `seen` (fi "saaliisi") |
| 2 | **The ranger's enhancement; the kill count removed.** Favoured prey and Pack tactics read the status; Favoured prey gains the `scent` line; `Quests::prey` goes | `world/classes/class_rogue_tests.rs` (rewritten): `favoured_prey_adds_at_your_quarry` (red: today the marked creature is not the most killed kind); `favoured_prey_adds_nothing_to_the_most_killed_kind_unmarked` (red: today it does); `world/allies/pack_tests.rs`: `the_companion_shares_the_bonus_at_your_quarry` (red, the same way). `every_kill_is_tallied_and_the_most_killed_type_is_the_prey` keeps its tally half and drops its prey half | none | `docs/dev/progression.md`, `quests.md`, `companion.md`, `allies.md`, `animated.md`; `spec/12-character.md:195`; wiki `class-ranger.md` (the favoured prey paragraph), `companions.md:106`; talents tables (generated) | Favoured prey, Master hunter, and Pack tactics descriptions (en in data; fi `data/talent.toml`) |
| 3 | **Fēolaga marks.** `quarry_struck` lays the mark before its companion checks | `world/allies/quarry_tests.rs`: `feolaga_marks_your_quarry_without_a_companion` (red: today nothing happens without one); `feolaga_marks_nothing_on_a_miss` | none | `docs/dev/magic-items.md`, `docs/dev/companion.md` (Fēolaga); wiki `magic-items.md:405-410` | Fēolaga's `phrase` (fi `data/unique.toml`) |

Order: 1, then 2 and 3 in either order. Slice 3 should come after the Ranger's slice 2 (Focus
into stamina) if that is still open, so that the `phrase` is reworded once. No golden: everything
here is a rule, a menu, or a look line. Run `cargo xtask lang --check --strict fi` and `cargo
xtask wiki --check-links` on each.

## 7. The owner's questions

1. **Whose bonus is it?** (a) *Yours* (D4): your attacks at your quarry get +1 to hit and +1
   damage, and Pack tactics shares the ranger's bonus with the companion. (b) *Everyone's*: the
   status gives the quarry Dodge −2 (`combat = { dodge = -2 }`), so you, your companion, and your
   allies all hit it more easily. That needs no code for the bonus at all, but it gives no damage
   and makes Pack tactics' share mostly redundant. **Recommendation: (a).**
2. **How long does marking take?** A wait's time (1000), so that it is a choice worth making
   against a strong foe and not a reflex before every fight. A half turn (500) would make it a
   habit even against weak foes. **Recommendation: a wait's time.**
3. **How does the ranger track its quarry?** (a) The existing `scent` sense: in the dark, within
   12 cells, in line of sight (D7, no code). (b) Through walls, as the sketch in
   `class-ranger.md` §2 had it: a new perception sense. **Recommendation: (a).**
