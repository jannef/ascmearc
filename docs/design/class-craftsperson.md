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
`needs`, with docs, wiki and tests. **Removed:** `Talents::regrant`'s branch for a granted
class-tree talent a race names (`talent.rs:203-204,215-216,220-222`), which served only the
kobolds' Trapwright (§2.3). Net, the code gets shorter.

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
choice (`13-commoner.toml:10`) and the apprentice smith (`background/04-youth.toml:110`, `2d4+2`;
the workshop at `:128` is the craftsperson's own, `:127`); Woodcraft by the ranger
(`07-ranger.toml:6`, `2d6+10`, known for), the druid's 35 % (`04-druid.toml:8`, `2d4`), the
commoner's choice and two backgrounds (`01-parents.toml:196`, `03-childhood.toml:92`, `2d4`); both
by the bard's Jack of all trades at 25 (`1d4+1` in every untrained skill,
`talents/jack_of_all_trades.toml:8`). Every regular skill is trained-only (`skills.toml:4-6`).
Starting values: the dwarf's and duergar's `1d6+4` is 5 to 10, the commoner's `2d4+4` 6 to 12, the
apprentice smith's 4 to 10, the ranger's 12 to 22; the rest start at 2 to 8.

## 2. The change

### 2.1 Five rows become pickable

Each drops `granted`; the table keeps its row. A granted talent skips `needs` (`class::grant`,
`world/classes/class.rs:64-84`), so the craftsperson still gets each at its level with no gate. A
craftsperson who picked one early gets a pick back when the row comes (`held_already`,
`class.rs:90-108`, #790). A granted talent is refused as a pick today (`talent.rs:672`,
`Refusal::Granted`).

| Talent | `tree` | `needs` | Why |
|---|---|---|---|
| Eye for the make | scholar | `either = { skills = { metalcraft = 15, woodcraft = 15 } }` | Scholar is "Items, scrolls, gems, and learning" (`trees/110-scholar.toml`), Skill focus's tree. No level: the row is level 1. The gate is the two crafts whose work it reads (Temper, Whittle, salvage of arms and armour) |
| Patron | delver | `either = { skills = { metalcraft = 15, woodcraft = 15 } }, level = 12` | Delver holds "shops, and talk" (`trees/140-delver.toml`), Patron's `systems` (`talents/patron.toml:11`), as the Merchant puts Invest. The pool is the graded one-off recipes (rings and amulets have no grade); Metalcraft and Woodcraft both have some from 0 (`recipes/metalcraft/dagger.toml`, `recipes/woodcraft/club.toml`), so it is never empty for a holder |
| Make do and mend | scholar | `either = { skills = { metalcraft = 15, woodcraft = 15 } }, level = 18` | it mends what those crafts work (`stock.toml:42-127`); untrained, the check is the stat alone, so the gate is what makes it worth a pick |
| Trapwright | delver | `either = { skills = { woodcraft = 15, disable_device = 15 } }, level = 25` | Delver holds "Traps". Woodcraft is the rigs' skill (`rigs.toml:48`); Disable device is the trapper's (the thief's `2d6+10`, `08-thief.toml:10`; the kobold's, who holds it anyway) |
| Field forge | scholar | `skills = { metalcraft = 15 }, level = 32` | the makeshift anvil serves only anvil work: Metalcraft's recipes, Smelt and Temper. Without Metalcraft it is dead, so the gate is the chain |

`either` with two skills is two alternatives (`content/talent.rs:1075,1559-1566`), as Deep well's
two stats are (`talents/deep_well.toml:6`). **One value, 15**, decided here: it is past every
starting grant but the ranger's, so it asks for a craft that has been worked, and any character
trained in the craft reaches it by spending rolls on it. A dwarf smith (5 to 10, +1 a roll for a
race skill, `skills.toml:17`) gets there in a few levels. 10 would make Eye for the make (no
level) a creation offer to every dwarf and most commoners for nothing they did; 20 would keep it
from the dwarves, the obvious smiths, until well into a run (at creation only 1 ranger in 6 and 1
thief in 6 are at 20). At 15 a ranger usually is (5 in 6, its known-for craft), which fits a real
woodworker. Levels are the table's own: 12 and 18 are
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

**What goes.** `regrant`'s `class_granted` closure and its arm (`talent.rs:215-216,220-222`) and
the doc lines that name it (`:203-204`) give "a granted talent of a class tree that `ids` names":
only Trapwright, the one class-tree talent any race, sign, altar or faith names (`races.toml:448`).
Pickable, it no longer passes; the branch serves nothing and is deleted. Retargeting the branch
instead (any non-granted talent) would need no new line but would also move the Griffin's Keen
ears to the front of its holders' lists and leave `stars.rs:39-46` to delete: no smaller. A
separate granted kobold copy with `rigs` is worse: `content.class_active`
(`content/access_character.rs:74-78`) takes the first talent with the effect, so the menu's name
would hang on file order.

**On the Talents page** a kobold's Trapwright moves from the class abilities to Delver, held,
appended after what it holds when the grant runs (`take`, `talent.rs:189-197`). It has no
"(race)" mark, now or after: that asks `granted` and the racial tree (`perception/truth.rs:1415`).
The Griffin's Keen ears shows the same way today.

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
| `docs/design/craftsperson.md:372` (§13.1, 2026-11-13) | *"**The craftsperson at level 1 only** (the proposed default, anyone at creation, was overruled)"* | the trades stay the craftsperson's (Q1 B) |
| `docs/design/craftsperson.md:101` (§4) | the reason: *"the owner's answer: the trades are the class's own; a dwarven warrior who salvages well takes Heritage's gifts, not a trade"* | the same |

Each quote is the integrator's or the design's record of the owner, not the owner's own post. The
owner's own words on the trades are not on record (not in #1415, nor #1417's body, reviews,
comments or commit).
Kobolds' Trapwright (#1874) carries no owner words.

## 4. Owner choice

**Q1. The trades.** "Anyone at creation" was proposed in 2026-11 and the owner overruled it, with
a reason (§3). The epic lets a class keep "better starting ranks", which is what the trades are;
professions already have shared routes (§1); and none of §2.1's picks needs a trade.
- **B. Keep them the craftsperson's (recommended).** No change. They are its starting ranks.
- A. Anyone at creation: drop `class = "craftsperson"` from the seven trades. This **reverses the
  owner's 2026-11-13 ruling** quoted in §3 (`craftsperson.md:101,372`). Cost: the Random draw
  (`world/character/creation.rs:297-317`) picks from a list up to seven longer, so most characters
  made without named picks draw other talents, skills and tools; `chargen-talents-screen` and
  `chargen-talents-marked` (`crates/ascmearc/src/ui/screen_snapshots/creation.rs:64-85`) gain the
  Crafts tree. If the owner wants it, it is its own issue, not part of #2805.

## 5. What each player gains

- **Anyone trained in Metalcraft or Woodcraft, once at 15** (dwarf and duergar smiths after a few
  levels, most rangers from the start, commoners and the apprentice smith, bards after Jack):
  Eye for the make, a patron from 12, Make do and mend from 18; with Metalcraft, Field forge from 33.
- **Thieves, kobolds and woodworkers**: Trapwright from 27 (kobolds still from level 1).
- **The craftsperson**: unchanged. All ten rows free at their levels, no gates, two bonus trades.

## 6. Slice (test-first)

One slice. Red today, each one thing, by `may_take` on a rigged `Candidate`, as
`world/allies/handle_animal_tests.rs:93-126` does (at the gate `Ok`, one short
`Err(Refusal::Unmet(_))`; red: `Granted`):
- `eye_for_the_make_is_a_pick_at_metalcraft_or_woodcraft_15` (`world/crafting/craftsperson_tests.rs`);
- `patron_is_a_pick_at_a_craft_15_and_level_12` (`patron_tests.rs`);
- `make_do_and_mend_is_a_pick_at_a_craft_15_and_level_18` (`make_do_tests.rs`);
- `trapwright_is_a_pick_at_woodcraft_or_disable_device_15_and_level_25` (`rig_tests.rs`);
- `field_forge_is_a_pick_at_metalcraft_15_and_level_32` (`field_forge_tests.rs`);
- `the_crafters_actives_are_listed_under_talent` (`ability.rs` tests; red: `Source::Class`), unless
  a sibling's arm test already lists them;
- `a_picked_patron_comes_to_a_made_town` (`patron_tests.rs`), only if the Merchant's slice has not
  landed (its `a_picked_invest_places_the_partner_in_a_made_town` covers the line otherwise).

The kobold line has its red test already: dropping `granted` turns `kobolds_are_trapwrights` red,
and the line turns it green. The deleted branch has no test of its own; the two kobold tests cover
what it did.

**Tests that stay green:** `a_kobold_craftsperson_never_holds_it_twice` (`racial_tests.rs:389`),
`the_patron_comes_with_level_12_of_the_players_race_and_to_no_one_else` (`patron_tests.rs:88`; its
merchant trains neither craft), `the_craftsperson_gains_it_at_level_eighteen`
(`make_do_tests.rs:68`), `the_craftsperson_gains_it_at_level_thirty_two` (`field_forge_tests.rs:112`),
`a_human_warrior_cannot_rig` and `without_the_talent_or_the_rigs_it_is_refused`
(`rig_tests.rs:195,400`), `a_race_is_never_offered_a_trade_its_people_all_have`
(`trade_tests.rs:149`).

**May move** (regenerate all and read every diff; this list is what reading found, not a promise):
- **Creation offers.** Eye for the make has no level and no `creation` bar, so anyone made at
  Metalcraft or Woodcraft 15 (most rangers) is offered it: their Random creation draws
  (`world/character/creation.rs:297-317`), and so their talents, and the chargen Talents list.
- **"Other talents"** on the Talents page skips class-tree talents today
  (`crates/ascmearc/src/ui/talents_screen.rs:124`); the five become Scholar and Delver rows with
  their needs for every character: the `talents-screen*` snapshots where those rows are in view
  and `lists_the_players_talents_then_the_others_with_their_needs` (`talents_screen.rs:299`).
- **A kobold's Talents page**: Trapwright moves from the class abilities to a Delver row, appended
  after what is held when the grant runs (§2.3).
- **`levelup:auto` runs** (first takeable talent, tree by tree, in file order,
  `world/character/talent.rs:392`) for a character at Metalcraft, Woodcraft or Disable device 15;
  Scholar is the 11th tree and Delver the 14th: the `rig-list` snapshot
  (`crates/ascmearc/src/ui/screen_snapshots/abilities.rs:116-122`) and the rangers'
  `abilities-menu-sic`.

No golden.

**Data:** `talents/{eye_for_the_make,patron,make_do_and_mend,trapwright,field_forge}.toml` (and
their header comments); comments in `classes/14-craftsperson.toml:13-15` and `races.toml:446-447`.

**Code:** `world/character/stars.rs` (the line), `talent.rs:203-204,215-216,220-222` (the branch
deleted), `ability.rs` (the arm),
`xtask/src/wiki/abilities.rs` (`class_holders`), `world/character/talent.rs` (the Merchant's line, if
first). Comments: `content/mod.rs:1206`, `stipend.rs:120-121,130-131`, and the
module headers of `world/crafting/{patron,make_do,rig,field_forge}.rs` ("the craftsperson's class
active").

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
`class-craftsperson.md#talent-{patron,trapwright,field-forge}` repoint; `races.md:89` and
`class-craftsperson.md:97-98` say the kobold's Trapwright is a Delver talent held from level 1. No
`> **Example:**` box names them. `cargo xtask wiki --check-links`.

**Docs:** `docs/dev/progression.md:443` (Eye pickable), `docs/dev/npcs.md:135,177-186` (placed on a
pick too), `docs/dev/traps.md:125-127` (the pickable race grant; `regrant`'s branch gone), `docs/dev/crafting.md:431,1036`,
`docs/dev/enchanting.md:138-139`, `docs/dev/cli.md:1172,1189,1198` ("the craftsperson's"),
`docs/dev/screens.md` (the Talent group). **Spec:** `spec/10-combat.md:89` ("Rigging (the
craftsperson)" becomes Trapwright's); `spec/12-character.md:173` stays true, add "(anyone may pick
it)".

Saves are pinned per version: no shim. A saved craftsperson keeps its talents by id.

**With the siblings.** The `Source::Talent` arm, `class_holders` and `talent.rs`'s placing line are
shared; the later slice widens them and rebases. The creation offers overlap any sibling that adds
one (#2973's Rage at Toughness 14): regenerate after whichever lands second. The Aristocrat (#2804, in design now) holds `landed_noble`, the other class lock; no shared
data.
