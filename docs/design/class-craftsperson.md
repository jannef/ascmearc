# The Craftsperson enhances shared systems (#2805)

Part of #2791. The thief is the model (`docs/design/thief.md`). The method is the one the
Berserker (#2973), Warrior (#2974), Ascetic (#2977), Witch (#2979), Wizard (#2980), Ranger (#2983),
Bard (#2984), Merchant (#2988) and Druid (#2989) designs use: a class thing that the code already
keys to a talent, not to the class, becomes a pickable talent in data, gated at the table's own
level on skills others really have, and the class table still grants it. Written against
`origin/main` at 49a3aaf04. Nothing here is built. Paths are under `assets/data/` and
`crates/ascmearc-core/src/` unless given in full.

**Machinery added: 1 line** of its own, a race's pickable talent given as a sign's pickable gift
is (§2.3). Shared with siblings, landed by whichever slice comes first: **3 variants** in the one
`Source::Talent` menu arm, the `class_holders` wiki line (§2.4), and the Merchant's `place_given`
line for a picked town helper (§2.2). The rest is five talent files' `tree`, `granted` and
`needs`, with docs, wiki and tests; seven more files' `needs` if the owner takes Q1 A.
**Removed:** nothing.

## 1. What the craftsperson has today

The table is `classes/14-craftsperson.toml:16-27`: ten rows, all `tree = "class"`, `granted`. With
it, `creation_bonus = { count = 2, trees = ["crafts"] }` (`:12`). **None of it checks the class.**
`git grep '"craftsperson"' crates/*/src xtask` finds a comment (`world/crafting/trade.rs:4`) and
the wiki's class guide (`xtask/src/wiki/class_guide.rs:132`); the rest is tests. Each rule reads
the talent's effect (`talent_mods`), and the actives are listed for any holder (`Ability::had_by`,
`ability.rs:694-697`; `content.class_active` finds the talent by its effect,
`content/access_character.rs:74-78`).

| Row (level) | Effect, read at | Verdict |
|---|---|---|
| **Trades** (creation) | seven `crafts` talents, `needs = { creation = true, class = "craftsperson", race_lacks = ... }` (`talents/smith.toml:9` and the six beside it): train a profession at `3d6`, hand down tools, a step up on its rolls (`world/crafting/trade.rs:30-69`) | **Q1** |
| **Time served** (1) | `trade_bonus` 6, read once as a trade is handed down (`trade.rs:43`) | stays the craftsperson's: an enhancer (better starting ranks) |
| **Eye for the make** (1) | `eye_for_make`, read in `perception/truth.rs:580,608`: what salvage would give, the improvements left, how hard the material works, the capacity | **becomes a Scholar pick** (§2.1) |
| **Waste not** (6) | `waste_not`, `temper_safe` (`talents/waste_not.toml:10`): salvage 75 %, failed work keeps its stock, a failed temper spoils nothing | stays: a cheaper version of shared salvage, recipes and Temper |
| **Patron** (12) | a town helper keyed by the talent id (`campaigns/ascmearc/data/towns/ceaptun.toml:47`), placed for a holder (`world/classes/stipend.rs:150`); the pool is the graded recipes of whatever professions the player is trained in (`world/crafting/patron.rs:86-99`) | **becomes a Delver pick** (§2.1, §2.2) |
| **Make do and mend** (18) | `ClassActive::MakeDo`, `world/crafting/make_do.rs`: the check is the material's profession's (`:122`) | **becomes a Scholar pick** (§2.1) |
| **Trapwright** (25) | `ClassActive::Rig`, `world/crafting/rig.rs`; the check adds Woodcraft (`rigs.toml:48`); every kobold holds it (`races.toml:448`) | **becomes a Delver pick** (§2.1, §2.3) |
| **Field forge** (32) | `ClassActive::FieldForge`, `world/crafting/field_forge.rs`: an ingot makes a `makeshift_anvil` that serves as an anvil | **becomes a Scholar pick** (§2.1) |
| **Quick hands** (40), **Master's hand** (50), **Maker's mark** (60) | `craft_time_percent`, `grade_ease`, `makers_mark` | stay: the speed and quality enhancers, as #2805 asks |

Professions are reachable without the class: Metalcraft by the dwarf and duergar
(`races.toml:232,503`), the warrior's 15 % chance (`classes/11-warrior.toml:8`), the commoner's
choice (`13-commoner.toml:10`) and two youths (`background/04-youth.toml:110,128`); Woodcraft by the
ranger (`07-ranger.toml:6`, known for), the druid's 35 % (`04-druid.toml:8`), the commoner's
choice and two backgrounds (`01-parents.toml:196`, `03-childhood.toml:92`). Every regular skill is
trained-only (`skills.toml:4-6`), so these are the people the gates below reach.

## 2. The change

### 2.1 Five rows become pickable

Each drops `granted`; the table keeps its row. A granted talent skips `needs` (`class::grant`,
`world/classes/class.rs:64-84`), so the craftsperson still gets each at its level with no gate. A
craftsperson who picked one early gets a pick back when the row comes (`held_already`,
`class.rs:90-108`, #790). A granted talent is refused as a pick today (`talent.rs:672`,
`Refusal::Granted`).

| Talent | `tree` | `needs` | Why |
|---|---|---|---|
| Eye for the make | scholar | `either = { skills = { metalcraft = 20, woodcraft = 20 } }` | Scholar is "Items, scrolls, gems, and learning" (`trees/110-scholar.toml`), Skill focus's tree. No level: the row is level 1. The gate is the two crafts whose work it reads (Temper, Whittle, salvage of arms and armour) |
| Patron | delver | `either = { skills = { metalcraft = 20, woodcraft = 20 } }, level = 12` | Delver holds "shops, and talk" (`trees/140-delver.toml`), Patron's `systems` (`talents/patron.toml:11`), as the Merchant puts Invest. The pool is the graded one-off recipes (rings and amulets have no grade); Metalcraft and Woodcraft both have some from 0 (`recipes/metalcraft/dagger.toml`, `recipes/woodcraft/club.toml`), so it is never empty for a holder |
| Make do and mend | scholar | `either = { skills = { metalcraft = 20, woodcraft = 20 } }, level = 18` | it mends what those crafts work (`stock.toml:42-127`); untrained, the check is the stat alone, so the gate is what makes it worth a pick |
| Trapwright | delver | `either = { skills = { woodcraft = 20, disable_device = 20 } }, level = 25` | Delver holds "Traps". Woodcraft is the rigs' skill (`rigs.toml:48`); Disable device is the trapper's (the thief's `2d6+10`, `08-thief.toml:10`; the kobold's, who holds it anyway) |
| Field forge | scholar | `skills = { metalcraft = 20 }, level = 32` | the makeshift anvil serves only anvil work: Metalcraft's recipes, Smelt and Temper. Without Metalcraft it is dead, so the gate is the chain |

`either` with two skills is two alternatives (`content/talent.rs:1075,1559-1566`), as Deep well's
two stats are (`talents/deep_well.toml:6`). One value, 20, as Treasure hunter's Appraise
(`treasure_hunter.toml:6`) and the Merchant's Invest. Levels are the table's own: 12 and 18 are
pick levels, 25 and 32 are not (`experience.toml:74`, `talent_every = 3`), so the first chance is
27 and 33. No chain between them: none needs another to work.

### 2.2 A picked Patron places its patron (the Merchant's line)

A town helper is placed when its level is made (`stipend.rs:123`) or, for a talent the class just
granted, at once if the town is made already (`place_given`, `stipend.rs:132`, called only from
`class.rs:118`). A pick goes through `World::learn` (`world/character/talent.rs:324`), which never
calls it. The Merchant design (#2988 §2.2) adds the one call after `class::hand_out`
(`world/character/talent.rs:375`) and widens `place_given` to `pub(in crate::world)`; it names Patron as its second user. If the
Merchant's slice has not landed, this slice adds that line; nothing more.

### 2.3 Kobolds keep Trapwright once it is pickable (the one line)

A race's talents are given by `Talents::regrant` (`talent.rs:205-231`, in the crate root, through
`world/character/stars.rs:33-38`), which gives only `granted` ones. Trapwright without `granted`
would vanish from every kobold, and `kobolds_are_trapwrights` (`world/character/racial_tests.rs:376`)
turns red. A sign's gift of a pickable tree already has the rule: held as a pick, once
(`stars.rs:39-46`, the Griffin's Keen ears). The line runs that loop over the race's grants too:
`for id in super::racial::grants(content, character).into_iter().chain(sign)...`. `take` never
doubles (`talent.rs:189-197`), so a restore and a kobold craftsperson stay at one
(`a_kobold_craftsperson_never_holds_it_twice`, `racial_tests.rs:389`).

### 2.4 The menu group and the wiki line

The three actives are `Ability::Class`, so the menu files them under **Class** for anyone
(`ability.rs:945`). They join the one shared arm, ending as
`Ability::Class(ClassActive::Rage | Charge | Cackle | Knock | Scribe | Volley | MakeDo | FieldForge | Rig) => Source::Talent`.
`class_holders` (`xtask/src/wiki/abilities.rs:346-375`) reads only race and class tables; it gains
"anyone who takes it", as #2979's review asked. Whichever sibling slice lands first adds both; the
others widen them.

### 2.5 Not taken

- **Field forge, Make do and mend and Trapwright as uses of Metalcraft and Woodcraft at a value**
  (#2805's idea): three new `Ability` skill variants with their availability by value, and the
  craftsperson's three rows would go empty. A pick is data.
- **Waste not as a pick**: it makes shared salvage, recipes and Temper cheaper and opens nothing
  no one else can do: the epic's "a cheaper version". It stays with Time served, Quick hands,
  Master's hand and Maker's mark, as the thief keeps Improved sneak attack and Master thief
  (`classes/08-thief.toml:40,43`).

## 3. Owner rulings

| Source | Words, as recorded | Here |
|---|---|---|
| #2791, the integrator's record of the owner (2026-12-04) | *"go the thief's way (docs/design/thief.md): shared core systems anyone can reach (skills, talents, gods, items); a class only enhances them a little (better starting ranks, a cheaper or stronger version, a talent that adds a step)"* | the method |
| `docs/design/craftsperson.md` §13.10 (#1415) | the owner: *"the level table is approved as written"* | kept: no row moves or goes |
| #1421 and §13.11 | the owner: *"just do something as first version"* (Patron) | Patron's rules unchanged; only who may hold it |
| §13.13; #2671 (2026-12-03) | the makeshift anvil stays for good; the owner: *"this must be fixed"*, then the narrow fix kept | Field forge's rules unchanged |
| §13.1 (#1415, 2026-11-13) | the record: *"The craftsperson at level 1 only (the proposed default, anyone at creation, was overruled)"*. The owner's own words are not on record: not in #1415, #1417's body, reviews or comments, or its commit ("the owner's answers (trades are the craftsperson's at level 1 only; approved)") | **Q1** would reverse it |

Each quote is the integrator's or the design's record of the owner, not the owner's own post.
Kobolds' Trapwright (#1874) carries no owner words.

## 4. Owner choice

**Q1. The trades.** Skills are trained-only, so a character whose class, race and background
train no profession never crafts. The trades are the one way in a player chooses, and only the
craftsperson has it.
After the siblings land, they are the last class-locked talents but the Aristocrat's `landed_noble`
(#2804) (`grep -l 'class = "' talents/*.toml`: the seven trades, `landed_noble`, and four the
siblings open).
- **A. Anyone at creation (recommended).** Drop `class = "craftsperson"` from the seven trades
  (`creation = true` and `race_lacks` stay). Any new character may spend a creation pick on a
  trade. The craftsperson keeps its two bonus trades and Time served's +6 (`3d6+6` against `3d6`).
  This **reverses the 2026-11-13 ruling above** ("the craftsperson at level 1 only"). Cost: the
  Random draw (`world/character/creation.rs:297-317`) picks from a list up to seven longer, so every
  character made without named picks may draw other talents, a trade's skill and tools: many
  snapshots and dumps move. Why A: the epic is the newer ruling, the change is data, and without
  it the five picks of §2.1 stay out of reach for most characters; the cost is regeneration only.
- B. Keep them the craftsperson's. They are its starting ranks, which the epic lets a class keep.
  Crafting stays closed to most characters. No change, no churn.

## 5. What each player gains

- **Anyone with Metalcraft or Woodcraft 20** (dwarf and duergar smiths, rangers, commoners, four
  background lines): Eye for the make at once, a patron from 12, Make do and mend
  from 18; with Metalcraft, Field forge from 33.
- **Thieves, kobolds and woodworkers**: Trapwright from 27 (kobolds still from level 1).
- **Under Q1 A, any new character**: a trade for one creation pick, and with it a road to the
  five picks above.
- **The craftsperson**: unchanged. All ten rows free at their levels, no gates, two bonus trades.

## 6. Slice (test-first)

One slice. Red today, each one thing, by `may_take` on a rigged `Candidate`, as
`world/allies/handle_animal_tests.rs:93-126` does (at the gate `Ok`, one short
`Err(Refusal::Unmet(_))`; red: `Granted`):
- `eye_for_the_make_is_a_pick_at_metalcraft_or_woodcraft_20` (`world/crafting/craftsperson_tests.rs`);
- `patron_is_a_pick_at_a_craft_20_and_level_12` (`patron_tests.rs`);
- `make_do_and_mend_is_a_pick_at_a_craft_20_and_level_18` (`make_do_tests.rs`);
- `trapwright_is_a_pick_at_woodcraft_or_disable_device_20_and_level_25` (`rig_tests.rs`);
- `field_forge_is_a_pick_at_metalcraft_20_and_level_32` (`field_forge_tests.rs`);
- `the_crafters_actives_are_listed_under_talent` (`ability.rs` tests; red: `Source::Class`), unless
  a sibling's arm test already lists them;
- `a_picked_patron_comes_to_a_made_town` (`patron_tests.rs`), only if the Merchant's slice has not
  landed (its `a_picked_invest_places_the_partner_in_a_made_town` covers the line otherwise).

The kobold line has its red test already: dropping `granted` turns `kobolds_are_trapwrights` red,
and the line turns it green.

Under Q1 A, also: `a_warrior_may_take_a_trade_at_creation` (`trade_tests.rs`; red: "to be a
craftsperson"). `a_trade_is_a_craftspersons_creation_pick_alone` (`trade_tests.rs:218-257`) loses
its warrior half and splits into `a_trade_is_never_a_levels_pick` and
`a_third_trade_is_an_ordinary_pick`.

**Tests that stay green:** `a_kobold_craftsperson_never_holds_it_twice` (`racial_tests.rs:389`),
`the_patron_comes_with_level_12_of_the_players_race_and_to_no_one_else` (`patron_tests.rs:88`; its
merchant trains neither craft), `the_craftsperson_gains_it_at_level_eighteen`
(`make_do_tests.rs:68`), `the_craftsperson_gains_it_at_level_thirty_two` (`field_forge_tests.rs:112`),
`a_human_warrior_cannot_rig` and `without_the_talent_or_the_rigs_it_is_refused`
(`rig_tests.rs:195,400`), `a_race_is_never_offered_a_trade_its_people_all_have`
(`trade_tests.rs:149`).

**May move:** runs that spend picks with `levelup:auto` (first takeable talent, tree by tree, in
file order, `world/character/talent.rs:392`) for a character at Metalcraft, Woodcraft or Disable
device 20; Scholar is the 11th tree and Delver the 14th, so only after earlier trees refuse: the
`rig-list` screen snapshot (`crates/ascmearc/src/ui/screen_snapshots/abilities.rs:116-122`) and
the rangers' `abilities-menu-sic`. A kobold's talents list Trapwright after its sign's gifts, not
before. Under Q1 A, the Random creation picks of most characters (above). Regenerate and read
every diff. No golden.

**Data:** `talents/{eye_for_the_make,patron,make_do_and_mend,trapwright,field_forge}.toml` (and
their header comments); comments in `classes/14-craftsperson.toml:13-15` and `races.toml:446-447`.
Under Q1 A: the seven trades' `needs` and headers, and `talents/trees/030-crafts.toml:1-3,7` (the
description, which nothing in the game reads and no fi file translates).

**Code:** `world/character/stars.rs` (the line), `ability.rs` (the arm),
`xtask/src/wiki/abilities.rs` (`class_holders`), `world/character/talent.rs` (the Merchant's line, if
first). Comments: `talent.rs:199-204` (the crate root's), `content/mod.rs:1206`, `stipend.rs:120-121,130-131`, and the
module headers of `world/crafting/{patron,make_do,rig,field_forge}.rs` ("the craftsperson's class
active"); under Q1 A, `trade.rs:4`.

**Language:** no en or fi line moves: no description names the class
(`assets/lang/fi/data/talent.toml:383-384,425-426,691-692,844-845,1240-1241` keep their hashes).
`cargo xtask lang --check --strict fi`.

**Wiki:** generated: the five move to `talents-mind.md` (Scholar) and `talents-exploring.md`
(Delver) (`xtask/src/wiki/talents.rs:53-59`); the craftsperson's level table keeps their rows as
links (`talents.rs:398-405`), so the `talent-*` anchors move; the abilities table names the pick.
By hand: `class-craftsperson.md:20-22,35-46,62-67,69-74,92-103` (anyone with the talent; the
craftsperson's from its level), `patron.md:3-4,9` ("Only a craftsperson's run has one"),
`traps.md:167-169`, `races.md:89`, `altars-forges-springs.md:361-362`, `crafting.md:93-97`,
`materials.md:73-74`, `magic-items.md:116-117`, and `wiki/TERMS.md:165`; the links to
`class-craftsperson.md#talent-{patron,trapwright,field-forge}` repoint. Under Q1 A:
`talents-origins.md:4,35-42` (the heading's anchor `crafts-a-craftspersons-trades` changes, so
`class-craftsperson.md:27` and `skills.md:155` repoint), `class-craftsperson.md:26-33`,
`talents.md:34`, and the "a craftsperson may take" lines of `enchanting.md:12`, `forging.md:9`,
`gem-cutting.md:12`, `handcraft.md:9`, `jewellery.md:9`, `recipes-alchemy.md:11`. No
`> **Example:**` box names them. `cargo xtask wiki --check-links`.

**Docs:** `docs/dev/progression.md:443` (Eye pickable), `docs/dev/npcs.md:135,177-186` (placed on a
pick too), `docs/dev/traps.md:125-127` (the pickable race grant), `docs/dev/crafting.md:431,1036`,
`docs/dev/enchanting.md:138-139`, `docs/dev/cli.md:1172,1189,1198` ("the craftsperson's"),
`docs/dev/screens.md` (the Talent group). Under Q1 A: `docs/dev/progression.md:410-417`,
`docs/dev/character-creation.md:67-72`. **Spec:** `spec/10-combat.md:89` ("Rigging (the
craftsperson)" becomes Trapwright's); `spec/12-character.md:173` stays true, add "(anyone may pick
it)"; under Q1 A, `:160` stays true.

Saves are pinned per version: no shim. A saved craftsperson keeps its talents by id.

**With the siblings.** The `Source::Talent` arm, `class_holders` and `talent.rs`'s placing line are
shared; the later slice widens them and rebases. Under Q1 A the creation churn overlaps any sibling
that changes creation offers (#2973's Rage at Toughness 14): regenerate after whichever lands
second. The Aristocrat (#2804, in design now) holds `landed_noble`, the other class lock; no shared
data.
