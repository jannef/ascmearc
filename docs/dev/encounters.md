# Overworld encounters

Developer notes for working on this part of Ascmearc; the design is
`docs/design/overworld-encounters.md` (its §15, the owner's decisions, overrides the rest), the
slices #803 (E0, the edge rule, gone with the walk, #3427), #804 (E1, the
rules, this file), #805 (E2, the dialog), #806 (E3, the Ascmearc's tables, `draw`, `npc`, and
`quest_variant`, the pedlar, the wiki page, the spec section), #807 (E4, resting and foraging roll too: "Camping and foraging" below), #808 (E5, the
pedlar's offer: "The pedlar's offer" below). Keep it current with the code, as CLAUDE.md says.

## Modules and data

- `assets/data/encounters.toml`, `content/encounter.rs`: `EncounterRules` (`meetings:
  Option<Meetings>`), `Content::encounters()`, `Content::meetings()`. `Meetings`:
  `[rate]` (basis points an hour by landscape, every land landscape and the road named),
  `[phase]` (percent by day, twilight, night), `[checks]` (`difficulty`, `cover` by landscape,
  `night`, `twilight`, `rain`, `heavy_rain`, `light`), `[positions]` (`player = { ambush, fight,
  close, ambushed }` in percent of the way from the arrival edge to the area's middle; `fight`,
  `ambush`, `ambushed`, `close` in cells from the player), `[evade]` (`difficulty`,
  `detour_percent`, `aware`, `pursuit_per`), `[ambush]` (`wait_seconds`; `owed_turns`, 2: the turns an ambushed player owes, #2650), `[rest] rate_percent` (25: a
  quarter of the rate an hour of rest). The seven tables are all given or none (none: nobody meets anybody).
- `campaigns/<id>/data/encounters/*.toml`: `[[table]]` (`id`, `when`, `rate_percent`,
  `replaces`, `[[table.entry]]`: `id`, `name`, `weight`, `when`, `group = [{ creature, count }]`,
  `lead`, `stance = hostile|peaceful|wildlife`, `draw = { pool, danger, count }` instead of a
  `group`, `npc`, `talk_past`), read by `content/encounter.rs::parse` from
  `ContentFiles::table("encounters")` less the rules file, after the quests, sorted by campaign
  and id. A table outside every campaign is refused. `when`: `regions`, `landscapes`,
  `terrains`, `phase`, `weather` (`clear`, `overcast`, `rain`, `heavy_rain`), `level = { max }`
  (no minimum: the owner, Q5), `quest_active`, `quest_done`, `quest_not`, `quest_variant = {
  quest, variant }` (the rolled quest's record drew that variant, `QuestRecord::roll`, any stage:
  pair it with `quest_active`; #806, the owner's Q6), `revealed`, `hidden`, `after_days`,
  `before_days`. Load checks (`content/encounter_tests.rs`; only what resolves and
  what the code needs, #1205): regions of the
  campaign's overworld, landscapes, terrain ids, quests of the campaign, a variant of that quest,
  hidden locations of its overworld, creature types of
  the campaign or shared, a `group` or a `draw` (one of them), the first row's dice at least 1
  (its first member leads), `lead` one of the group, `replaces` another table, entry ids
  unique in the campaign (`meet:ENTRY`) and without `:` or whitespace; a `draw` only on a
  hostile entry, without a `lead`, its pool a branch of the campaign with a population, a count
  of at least 1; an `npc` only on a peaceful entry, a dialogue `npc = ID` of the campaign's;
  `talk_past` only on a hostile entry. The rules file: every landscape rated and covered, the
  seven tables all given or none, `pursuit_per` at least 1 (a divisor).
- **`draw`** (`EncounterDraw`; `World::draw_members`): the count's dice, then `danger::draw` per
  member on the `encounters` stream, from the branch's `population` and `generic` lists
  (`Content::candidates`, the uniques met left out) with its odds, uniques and types not hostile
  to the player left out (as a hoard's guardians); a draw that finds nobody meets nobody. The
  first member drawn leads (`EncounterEntry::lead` is `None`; `World::lead_of`: the entry's lead,
  else the first member rolled, else a known party's first actor).
- **`npc`**: `encounter_area.rs` gives it (`CreatureSpawn::npc`) to every member of the lead's
  type as the party is made, so `Content::dialogue_of` prefers that dialogue (the villagers on the
  road speak `road_folk`'s lines, not the town's). The dialogue has no `name`: they stay
  "villager".
- The Ascmearc (#806): `campaigns/ascmearc/data/encounters/`, a file per table (`roads`, `vale`,
  `downs` with `downs_night`, `woods`, `deep_woods`, `ascdun`, `fen` with `fen_cult`,
  `wanted_wystan`, `orcs_come_down`); the pedlar (`data/creatures/pedlar.toml`, faction
  `merchants`) and the road's dialogues (`data/dialogue/road.toml`: the pedlar's lines, mutter,
  `rumours` with a `route` from Cealdhlāw to the ford, and `news`; `road_folk` for the
  villagers). Every land cell with a local area but Grægweall's matches a table by day (a test).
  Adapted from the design's §7.4: the boggle (of the fey courts, not hostile to everyone) is a
  bog body; `giant rats` are the `rat` type; the footpads' night bowmen and the orcs' night wargs
  are separate night rows (a group row has no conditions); the vale and the woods also cover the
  open ground and the copses of the regions the design left without a table.
- `assets/data/skills/`: Spot's and Survival's `lookout` (and `Use::Lookout` marks on both),
  Stealth's `stalk`, Survival's `evade` (`skills::Effect::{Lookout, Stalk, Evade}`, read only in
  `world/levels/encounter.rs`). Alert (`talents/alert.toml`) is read once more there (its `notice`) and
  its `systems` gain `awareness`.
- `world/levels/encounter.rs`: the rules (below), `Pending`, `Party`, `Choice`, `Outcome`, `Forced`,
  `EncounterView`; `world/levels/encounter_area.rs`: opening the area and the positions.

## The flow

1. `player_moves` (`travel.rs`) records an overworld step's price (`World::encounter_step`).
2. `World::apply` calls `encounter_tick` after the action's turn has run: the step's time has
   passed on the overworld. `encounter_roll`: nothing without the meetings, while one is
   pending, off a cell with a local area (`Content::local_area`), on a location's cell (its
   terrain has `stairs`, `World::location`: a steading has a local area but rolls nothing, as a
   town has none, #3274), or in a campaign without tables. The matching tables (`when` holds; less those a kept one `replaces`), the chance
   `rate × seconds × phase% × Π rate_percent / (3600 × 100)` basis points, one `below(10_000)`
   of the `encounters` stream (`WorldState::encounters`, made on the first draw; none drawn when
   the chance is 0), then the merged entries whose own `when` holds by weight (one `below`), then
   `meet`.
3. `meet`: parties whose members are all gone are forgotten; a party of the entry still in the
   cell's area makes this a **known** encounter (no dice; the same actors are placed again;
   `KNOWN_LINE`, the owner's Q10); else each group row's dice (the `encounters` stream), the lead
   first. Peaceful and wildlife entries pend at once. A hostile one: the lookouts (or the dev
   `meet`'s forced outcome): the drop and met pend (`WorldState::encounter`); ambushed opens the
   area at once (no question); pass by does nothing and says nothing.
4. While pending, `refuse_pending` (after `refuse_due` in `player_acts`) refuses everything but
   `encounter:CHOICE`, the level's picks, the stance, and the dev switches that take no time
   ("You must decide what to do about them."). The dialog cannot be closed (the owner, Q9; E2).
5. `answer_encounter` (refused, no time, for a choice `talk_past::offered` does not list): `pass`
   (no time); `bluff` ("Talking past" below); `evade` (half the step's price again whatever comes of
   it; a check; failed, the area opens `Close`); `ambush` (`wait_seconds` of waits); `fight`,
   `hail`, `hunt` (the `stairs` action, as `>`). The area opens after that turn, in
   `encounter_tick`, so no wait is ever spent in the area.

## Talking past (#1017)

Bluff's overworld use (`docs/design/skill-uses.md` §6.2 B3; `world/levels/talk_past.rs`). The owner:
no talking out of being caught anywhere (B2), and "be careful what to flag".

- **Offered** (`talk_past::offered`, which the view, the dumps' `choices`, the dialog, and
  `answer_encounter` all read; `Outcome::choices` stays the constant list for anyone):
  `Choice::Bluff`, id `bluff`, "Talk your way past", between Evade and Fight, only for an entry
  with `talk_past = true`, only in `Outcome::Met` (face to face: never the drop, a known party
  met is as any party of the entry), and only to a player trained in a skill with the `talk_past`
  benefit (Bluff) while `data/rules/feint.toml` loads.
- **The check** (a keyed stream of its own, two draws): the lead type's (`World::lead_of`) Willpower
  modifier against `rules/feint.toml`'s `talk_past_difficulty` + the player's Presence modifier + their
  talents' Presence checks + Bluff's `talk_past` points (`Effect::TalkPast`). The lead
  failed: "You talk your way past.", the party lets the player go as `pass` does (nothing made),
  and the try takes a `chat` action's price. Made: "They are not fooled.", the fight opens as
  `fight` opens it (`How::Fight`, the `stairs` price, the same positions).
- **Marks**: `Use::Bluffed` (`talk_past`), 100 % per try on Bluff, whatever comes of it.
- **Peace made**: a party talked past is `player_did(Deed::MadePeace)` once (alignment's
  `make_peace`, each faith's worth; `docs/dev/piety.md`, #2813); a party not fooled, nothing.
- **Flagged** (the Ascmearc, `ascmearc_encounter_tests.rs` checks exactly these):
  `road_footpads`, `road_footpads_night`, `woods_footpads`, `vale_footpad`, `ascdun_duergar`,
  `fen_cultists`. Not Wystan's archers, kobolds, goblins, orcs, beasts, the dead, the fen's
  things, the troll, or any `draw`.

## Camping and foraging (#807)

The design's §14 Q3 default, which the owner widened to foraging (§15 Q3).

- **The roll**: each turn of a rest (`rest.rs::rest_until`) and of a forage (`forage.rs::forage`)
  calls `World::watch_roll(Watch, price)` from its `keep_at` turn, before the turn runs, for the
  turn's time (`price` / the player's speed). Where it rolls and what it draws is the step's roll
  (`World::odds`: the rules, the overworld, a cell with a local area and no location, a campaign with tables,
  nothing pending; and nothing while an area is to open), but drawn exactly: one
  `below(10_000 × 3600 × 100)` of the `encounters` stream against rate (bp an hour) × seconds ×
  the percent (phase × tables) × the share, so turns of a few seconds add up to the rate an hour.
  The share is `[rest] rate_percent` (25) for a rest, 100 for a forage (a forager is a
  traveller). A chance of 0 draws nothing. Then `draw_entry` (the step's: the entries by weight,
  `meet`), the detour's `step` the price of a plain step onto the cell's terrain (as the dev
  `meet`'s), the side the opposite of the last overworld step, as ever.
- **The sleeper's lookout** (`World::sleepers_lookout`, a hostile entry met during a rest): one
  check, Willpower modifier + talents' Willpower checks + the player's Listen (`Actor::listen`:
  their ears, Listen's `listen`, and Keen ears' and Tracker's `listen`, at most `MAX_ENCOUNTER_BONUS`; 0 for a
  deaf player) + Alert's
  `notice`, against `difficulty` + the lead's `stalk` + the rain (no cover, no dark: those hide
  from eyes). The party always finds the camp: made, **met** (woken in time); failed,
  **ambushed**. Never the drop, never pass by. Marks `Use::Hear` (Listen), not `Use::Lookout`.
  A forager's lookouts are the traveller's two.
- **What is said**: `Pending::woken` (saved) words the dialog for a rest:
  "You wake to the sound of NAME close by your camp." (met), "You wake to find NAME at your
  camp." (peaceful), "... near your camp." (wildlife); ambushed: "You wake with NAME upon you!".
  The line is a `say`, so `keep_at` stops: "You stop resting after 2 hours." / "You stop
  foraging." (a forage cut short finds nothing). An ambushed sleeper's area opens in
  `encounter_tick` after the rest's action, as a step's does.
- Off the overworld (in the cell's local area too) a rest and a forage roll nothing; so does a
  campaign without tables (no replay moves).

## The pedlar's offer (#808)

The owner's Q7 (§15): one item at a fixed price, take it or leave it, a favoured roll, and three
uniques very rarely. No shop and no floor: a dialogue's `[dialogue.offer]` (`content/offer.rs`,
`TradeOffer`; `Dialogue::offer`) asked for like a topic, done in `world/people/wares.rs`. The details
(data, draws, price, saved state, the UI) are in `docs/dev/npcs.md` "A trader's offer"; the
pedlar's numbers are in `campaigns/ascmearc/data/dialogue/road.toml` and the three uniques in
`campaigns/ascmearc/data/uniques/` (`brosinga_mene`, `eorcanstan`, `grendles_grape`;
`docs/dev/magic-items.md` "Unique items"). Hailing him opens the area as before; the offer is
made on the first chat (or ask), on its own stream, so the encounter rolls are unchanged.

## The checks (each a keyed stream of its own, two draws)

- The player's lookout: Willpower modifier + talents' Willpower checks + `lookout` + Alert's
  `notice`, against `difficulty` + the lead type's `stalk` + cover + the dark (night or twilight,
  halved for a player with darkvision) + rain. Willpower, not the design's Intelligence: the
  passive notice (`search.rs::notice_hidden`) and the noticing check are Willpower in the code,
  and Alert needs Willpower 12.
- The party's: the lead type's Willpower modifier + its `lookout` (Spot's), against
  `difficulty` + the player's `stalk` + cover + the dark only for a lead without darkvision +
  rain − `light` while the player carries a lit light (`WorldState::carried_light`) at night or
  twilight. An invisible player (`Actor::invisible`) sheds no light, so no `light`
  (`docs/design/stealth.md` §7.1), and a lead type with eyes (`Content::has_eyes`) misses them:
  the party's check is then by ear alone, the resting player's sides swapped (the lead's
  Willpower modifier + its Listen (its `ears` and Listen's `listen`), capped, none if deaf, against `difficulty` + the
  player's `stalk` + rain; `World::their_lookout`, #2729).
- Evade: Dexterity modifier + talents' Dexterity checks + `evade` (+ `stalk` from the drop)
  against `[evade] difficulty` + pursuit (`(lead speed − 1000) / pursuit_per`) + `aware` when met.
- Marks (training stream): `Use::Lookout` on every lookout; `Use::Sneak` when the party missed
  the player; an evade made marks `Use::Travel` (and `Use::Sneak` from the drop).

## Where everyone stands (`encounter_area.rs`)

The cell's square of the walk is come down onto as `>` comes down (`walk_map.rs`, an arrival: the
surface anchored there, its focus made or thawed); **A** is `mapgen::local::arrival` on the
square's cells for `Pending::side` (the step's opposite; the dev `meet` without a step: the south),
as `World::walk_landing` finds it. The way is the straight line from A to the square's middle. The player stands `player.<outcome>` percent along it: lying in wait 10 (the
nearest cell within two beside opaque terrain, cover, if any), a fight 40, a failed evade 70,
ambushed 100 (the middle). The party, from the player: a fight `fight` cells further in, spread
across the way; lying in wait `ambush` further in with a looping route back past the player;
ambushed `ambushed` around them, the lead toward the edge; a failed evade `close` back toward the
edge. Every cell is the nearest free one to its mark among those reachable on foot from A
(walkable, not water). The party is made by `make_creature` (`rolls_gear`: `gear/<actor id>`)
and recorded as a `Party` (`WorldState::parties`: its entry, the square met in by its local area's
id, `area`, and its members, who stay on the walk: met again there, the living ones are placed
again, a frozen one moved on by its own gap). Awareness: a fight, a failed evade, ambushed:
`Mind::last_seen` the player's cell and `Actor::noticed` the player; lying in wait: nothing
noticed (unaware until a look of theirs notices the player, `notice.rs`) and one normal
action of energy debt; every member's `Mind::noticed` the turn, so the player is never caught
unawares by one of them later. Ambushed: no member is `noticed` and nothing is perceived until
`[ambush] owed_turns` `run_turn`s of one normal action each (the party's head start, long enough
for a member `ambushed` cells off to close and strike) are done, so each member's first attack
finds the player unaware, a sneak attack with no check, and makes the player aware of that member
(`caught_by`), so its later attacks are plain (#2650); then every member is `noticed` and the
player perceives.

## Saved state and hashes

`WorldState::encounters` (`Option<Rng>`), `encounter` (`Option<Pending>`), `parties`
(`Vec<Party>`). A campaign
without tables (the showcase) draws nothing: no replay moves. A run of the Ascmearc draws the
rate roll on every overworld step onto a local area's cell from `encounters` alone, so its
draws and hash change only from a step that meets someone. Tests that walk the
Ascmearc's overworld for something else (the ways into its dungeons, the lairs) load without
the tables (`ContentFiles::remove_encounter_tables`, test-only), and so do fixtures that make
peace with every faction (`fixture_factions::make_peace`: a hostile entry's types must be
hostile). The
`Underway` field on `World` (the step's price and the area to open) is resolved within the
action and never saved.

## What is shown

`PerceptionView::encounter()` (`EncounterView`: `name`, the entry's `name` as a line of data,
`encounter:<campaign>.<entry>.name`; `outcome`; `text`, the told message with the known line
nested in it; the `Choice`s) and
`encounter_pending()`; the dump header `encounter pending: a band of kobolds
(ambush, evade, fight)`; JSON `encounter` (`entry`, `name`, `outcome`, `text`, `choices` by id)
or null, and with `--state` the dev `encounter_tables` (the ids matching the player's
cell); the `truth` layer's `encounter rate here N bp/h, tables: ...` on the overworld of a
campaign with tables; the `actors` layer's `of encounter ID`.

The app (`crates/ascmearc/src/ui/encounter.rs`, #805): `on_encounter` opens the one dialog
(`Dialog`, `docs/dev/screens.md`) from the view whenever the run changed with an encounter
pending and no such dialog open: after the step that met them and on load. Its title is the
party's name, its text the view's (the known line included), both rendered in the language
shown, a plain row per choice sending
`Action::Encounter`, labelled by the outcome (`assets/lang/en/ui/encounter.toml`);
`Dialog::required`: Esc does nothing and no info page opens over it (the owner, Q9; the
design's §5.3 Esc and info screens first are overridden). It runs before `on_level_up`, so a
level's picks, which `refuse_due` asks first, show over it. The messages are the core's `say`s
(the dialog's text is also the message line's). No new `KeyCommand`.

## Tests

`content/encounter_tests.rs` (the shipped file, the all-or-none tables, ranges, a fixture table,
each refusal; #1017: `talk_past_is_only_for_a_hostile_group`); `world/levels/encounter_tests.rs` (no draws without tables or while pending, a certain
roll, the choices by outcome, pass by makes nothing, the positions and awareness by outcome and
their order from the edge, the ambushing party unaware and in debt, the ambushed player
struck with no check, evade both ways (its check rigged), the known party, a save mid-question,
replays through every outcome, the dumps; #807: no draws resting without tables, a share, or the
overworld, a rest stopped, and a sleeper met or set upon, never the drop (a camp of kobolds alone
whose rest rolls on its first turn, the sleeper's waking rigged), a forage cut short, camping
replays; #1017: talking past offered only when flagged, met, and trained, made and failed (the
lead's check rigged), the natural the lead needs and what Presence and Bluff do to it, time, peace
made, marks, a replay);
`world/campaigns/ascmearc_encounter_tests.rs` (#806: the regions and no level gates, every land cell
covered, the road's rate, a replay through a forced encounter of each outcome and kind, the
pedlar's topics and his way marked, the villagers' npc, a `draw`'s members, the variant, quest,
and days conditions; #1017: exactly the six entries flagged, a bard's replay on the road); `content/encounter_tests.rs::draws_npcs_and_quest_variants_are_checked`;
the wiki's `xtask/src/wiki/encounters.rs` (`wiki/src/encounters.md`: rates, checks, odds,
ladders, positions, the Ascmearc's tables); `magic/tests.rs::skill_reader` names `encounter.rs` for the three benefits. The app:
`ui/screen_snapshots/play.rs::encounters_as_text` (`encounter-drop`, with Esc and `1` pressed over it,
`encounter-met`, `encounter-peaceful`, `encounter-wildlife`, `encounter-talk-past` (a bard), on a fixture table, the dialog as a
load opens it) and `an_encounter_row_answers_it`; `dialog_screen.rs`'s required dialog.
