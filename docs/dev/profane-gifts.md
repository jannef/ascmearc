# Profane gifts and templates

Developer notes for the layers a body carries whatever its species (docs/design/polymorph.md §3):
the profane gifts, the permanent changes to the body that eating a layer boss's corpse draws
(#1471), and the templates ("Templates", below). The design is `docs/design/profane-gifts.md` (approved; its §13 lays
out the phases). Keep this file current with the code, as CLAUDE.md says.

What is in so far: the everlasting corpses (P1, `docs/dev/hunger.md`), the gift machinery
(P2, #1625): the data, the tree, bestowing and rescinding, the dumps, the Talents page; and
Gnægan's meal (P3, #1626): the signatures' `only`, a profane corpse's `gives` and `profane`, the
draw, and the deed; and the other nine signatures (P4, #1627): every layer boss of Grundlēas
leaves a profane corpse; and the body (P5, #1628): the six effects of §6.4 and the ten gifts that
use them or relate to them (below); and the rest of the table (P6, #1629): all forty drawn gifts,
Twice-born's rising, and the tier coverage check. The design (#1471) is complete. The spec (§8 "Hunger") and the wiki (`wiki/src/profane-gifts.md`) say what
eating one does.

## Data: `data/profane/`

One file per gift, `[[gift]]` (`assets/data/profane/README.toml` lists the fields): `id`, `name`,
`kind` (`boon`, `mixed`, `bane`), `tier` (`lesser`, `greater`, `dire`), `weight` (1 to 100,
within its tier), `description` (the Talents page's words), `line` (said as it takes), `effects`
(talent effects, `TalentEffect`), and optionally `undone`, `instead`, `excludes`, `replaces`,
`undoes`, `not_for`, and `only` (a signature).

`content/profane.rs` (`profane::parse`, called right after the talent table) reads them into
`ProfaneTable` (`Content::profane()`): a `GiftDef` per gift (`kind`, `tier`, `weight`, the lines,
the relations as `TalentId`s, `not_for` race ids), found by its talent with
`ProfaneTable::gift(TalentId)`. Each gift is also **a talent**: `TalentBook::add` registers a
`TalentDef` of the `profane` tree (`data/talents/trees/170-profane.toml`, listed last; it has no free talent, so
nothing ever offers it) with `granted = true`, `flaw = (kind == bane)`, no needs, no systems.
So `TalentMods` reads its effects at their hooks as it reads any talent's, `may_take` refuses it
as it refuses every granted talent, and the talent ids of `data/talents/` keep their numbers (the
gifts come after them).

The loader's checks (§6.5): the id is no talent's already and unique; the weight 1 to 100; every
effect passes the talent effects' own check and is none of the forbidden ones (§6.4:
`profane::forbidden`, a hand-out that could not be taken back cleanly or a class's or a pick's
business: `max_hp_per_levels`, `weapon_ranks`, `extra_pick`, `starting_gold`, a trade,
`companion`, `xp_percent`, `immune` (no gift makes the player immune; the ratfolk craving is the
one way, docs/dev/craving.md), ...; `stat` is the one hand-out allowed); `not_for` names known races;
every relation names another gift, but `excludes`, which may name any talent; `excludes` is made symmetric between gifts (written once, on either gift:
the phases write it on the gift that lands later, so a partial table loads), and a talent that is
no gift keeps no list of its own; `undoes` asks for an
`instead` line and every gift a `replaces` or `undoes` names for an `undone` line; `replaces` and
`undoes` together are acyclic; and the whole table covers each tier (`check_coverage`): every
tier holds at least one drawn boon, mixed gift, and bane, so a fixture that replaces
`data/profane/` must bring one of each (`content/profane.rs`'s test `load` adds them). Gifts with no talent table (a fixture's content) load nothing;
gifts with a talent table that lacks the `profane` tree are an error.

The design's `thin_skinned` is `paper_skinned` (Paper-skinned) here: `thin_skinned` is the
Unicorn sign's flaw already, and a gift's id must be no talent's. The later phases'
`excludes` name `paper_skinned`.

**Signatures** (§5): a gift with `only = "<creature>"` weighs 0 (`GiftDef::drawn` is false: no
draw and no pool counts it) and is that creature's corpse's `on_eat.gives`, sure.
`profane::check_signatures` (after `load_hunger`, when creatures and their `on_eat` are in) ties
the two both ways, keeps a campaign's signature in its own campaign (`GiftDef::campaign`, from
the file's path: Rat-king's court is
`assets/campaigns/ascmearc/data/profane/rat_kings_court.toml`, since shared data names shared
creatures only), and refuses a `replaces` or `undoes` naming one.

The ten signatures live in `assets/campaigns/ascmearc/data/profane/`, one file each, beside their
bosses' `on_eat` in `data/creatures/` (rolls and tier odds per boss: design §7.1, 1/1/1/2/2/2/2/3/3/3
from Gnægan to Nīðdraca). Where a boss's old corpse gave `train` marks its signature gives `stat`
points instead; the tags' default marks (`[corpses.by_tag]`: giant, hag, caster, vermin) still
come with the corpse, as for Gnægan. Līgetdrȳ's corpse teaches Decipher script (`skills`, up to
60) beside its gift. The campaign check (`content/layer_boss.rs::pin_lairs`): every keeper of an
endless branch leaves a corpse that is `everlasting` and profane (`gives` and `profane`); a
portal branch's warden is exempt.

The signatures' resistances are written against #1620: 100 in the total is 75 effective with 25
to spare (Rime-blooded's cold under Hate-wyrm's heart's −25 is still 75), the wyrms'
vulnerabilities stay (D8), and no gift makes the player immune.

**Sign actives from a gift.** Hate-wyrm's heart carries the Wyvern pick's `fire_breath` effect,
larger (12d8 over 10 cells, the `drained` cooldown at 1 degree). A `fire_breath` effect's
`damage_type` picks the breath it is, one per type (#1828; `SignActive::breath_of`): fire
`FireBreath`, cold `FrostBreath`, acid `BileSpit`, necrotic `RotBreath`, electricity
`ThunderBreath`; the loader refuses any other type. `SignMods::breaths` keeps one breath per type,
of two the one with the larger mean damage (`Roll::mean_x2`), whichever was taken first, and one
stare, the larger `severity`. Each breath is its own ability (`use:frost_breath:X,Y`), cast by
`World::breathe` (`sign_picks.rs`, its words in `breath_words`); every breath's cooldown is
`drained`, so one breathed bars them all while it lasts. The effect's optional `name` names a
breath apart from its gift in the menu ("Frost breath", on Frost-breathed; `TalentEffect::active_name`).
The abilities menu lists such an active under `Source::Profane` ("profane")
when no non-gift talent of the player's gives it (`Ability::source_for`, `OwnAbility::source`),
else under the birth sign.

**The table** (P6, #1629; design §6.1–§6.3): forty drawn gifts, 14 lesser, 12 greater, 14 dire
(by weight 45/27/27 % boons, mixed, banes in the lesser tier, 45/28/26 in the greater, 37/25/38 in
the dire). Every effect is an existing talent effect; a gift may carry a negative `natural`
(Glass-boned), `skill` (Reeking, Stone-eyed), `checks` (Craven-hearted), or `resist`. The relations of P6, each written once: `scaled` excludes
`paper_skinned`, `glass_boned`, and `hollowed`; `glass_boned` excludes `thick_blooded`;
`wyrm_blooded` replaces `ember_veined`; `palsied` undoes `adder_quick` (its `instead`: "The palsy
takes your quick hands, and nothing more."). `hill_thewed` has no undoer. Ember-veined sheds the
`ember_glow` light (`data/lights.toml`: dim red, radius 2) through `inner_light`; a full moon
brightens it to the sign's `ember_full` as it brightens every inner light (the flavour's rule).
Wing-shouldered bars the cloak slot (its wings, "Your wings are in the way."). Stone-eyed carries the
Basilisk's `stare` with the sign's numbers (one stare with the sign's, the larger).

**Twice-born** (design §6.3, §11, D7): the Phoenix's `rise_from_ashes` with its numbers, under a
once of its own. `world/character/stars.rs::rise_from_ashes` asks `rising_sources` who gives the rising: a
talent that is no gift (the sign's) and a gift. The sign's rising takes `risen`, then
`risen_twice` with Second rising; then a gift's takes `profane_risen` (`PROFANE_RISEN`). So a
Phoenix who is Twice-born rises once by each (twice with Second rising, then once more), and
anyone else who is Twice-born once. The `talents` dump marks the gift `(profane, spent)` once its
once is gone (`OwnTalent::spent`, per talent: a gift's reads `profane_risen`, the sign's the other
two).

**The body** (P5, #1628; design §6.4). Six talent effects, any talent's to use, each read at one
hook (`docs/dev/progression.md`'s table has them all): `bars_slot` and `opens_slot` (the new
`slots` area, `talent/slots.rs`; read in `world/items/body_slots.rs`, `docs/dev/equipment.md`
"Barred and opened slots"), `unarmed_on_hit` (`offence`: bare hands' `on_hit`, `Actor::melee`),
`vision` (`senses`: `WorldState::base_vision`), `kin_to` (`beast`: Beast-friend's rule by tag,
`world/allies/beast_friend.rs::calms`), and `max_mana_percent` (`magic`: `Actor::mana_scaled`).
A gift's effect may say `needs = "slots"` (`content/profane.rs` `GiftEffectSpec`; the default for
`bars_slot` and `opens_slot`, `TalentEffect::needs_slots`): its place goes in
`TalentDef::needs_slots`, and the talents' sum leaves it out in a body without slots, one whose
type is not `sapient` (a beast's form, docs/dev/status-effects.md "Forms"); the gift stays held.
`unarmed_on_hit` rides a form's natural attacks too. The
gifts: lesser `soft_footed`, `barrow_eyed`, `horned`, `hoofed`, `mere_eyed`; greater `clawed`,
`many_fingered`, `dim_eyed`; dire `deep_eyed`, `fell_minded`; and Rat-king's court's
`kin_to { tag = "vermin" }`. Their relations are written on the later of each pair (`hoofed`
excludes `soft_footed`, `many_fingered` excludes `clawed`, `dim_eyed` excludes `barrow_eyed` and
`mere_eyed`, `deep_eyed` replaces those two and excludes `dim_eyed`). The design's `bars_slot`
shape gave a `mark` and `refused`; each gift's here: Horned's horns, Hoofed's hooves, Clawed's
claws. What falls, and its words, is the code's (`World::shed_unworn`): "Your iron helm no
longer fits, and falls to the floor." for a slot barred, "Your silver ring slips from a finger
that is no longer there." for a slot no longer the player's (only rings are gated to a class
today; an aristocrat's own extra ring stays when Many-fingered goes).

**The limbs** (#1808): two drawn gifts past the design's forty, both `opens_slot` on a grown
slot (`docs/dev/equipment.md` "Grown slots") and a mental stat's price: `extra_arm` (Three-armed,
dire, mixed, weight 6: the third hand, Presence −2) and `prehensile_tail` (Prehensile-tailed,
greater, mixed, weight 6: the tail, a light weapon only, Willpower −1; excludes `tailed`, one tail
to a body). How the limbs fight: `docs/dev/weapon-skills.md` "Extra limbs".

**Eight more** (#1828, the owner: "two more per tier, a breath weapon among them"), every effect
an existing one: lesser `quick_knit` (Quick-knit, boon, 10: healing +25 %), `owl_eyed` (Owl-eyed,
mixed, 6: `night_sight` +3, `day_sight` −1), `lead_footed` (Lead-footed, bane, 8: footsteps +50 %;
excludes `soft_footed`); greater `frost_breathed` (Frost-breathed, boon, 8: Frost
breath 3d6 over 4 cells, 2 degrees of `drained`, cold resistance 25; excludes `ember_veined`),
`bile_spitting` (Bile-spitting, mixed, 6: Bile spit 4d6 acid over 2 cells, range 4, 1 degree;
hunger +25 %); dire `rot_breathed` (Rot-breathed, mixed, 6: Rot breath 5d8 necrotic over 6 cells,
2 degrees; necrotic resistance 50, healing −25 %; excludes `quick_knit`), `many_eyed` (Many-eyed,
mixed, 6: `sees_unaware`, Notice +2, Presence −2, `distrusted`; excludes `dim_eyed`),
`thunder_throated` (Thunder-throated, boon, 6: Thunder breath 6d8 electricity over 8 cells, 2
degrees; electricity resistance 50). The breaths' looks are `data/effects.toml`'s `frost_breath`,
`bile_spit`, `rot_breath` (Fire breath's gout in their colours, dimmer) and Thunder breath's
`lightning_bolt`.

**Kinbane** (#3000, renamed from Fury-hearted, #3215; the rage design, `docs/design/rage.md`
§6, and the stages design, `docs/design/rage-degrees.md` §3.2, §4): lesser `fury_hearted` (the
id stays; mixed, 8: the `rage` effect with `stages = 1`, the Rage ability with its refusals and
its involuntary rage, or a stage more for one who has Rage already, so it excludes nothing; and
`rage_unbidden`, the fury unbidden: a smaller blow sets the rage off and it is harder to master,
`docs/dev/resources.md` "Rage"; and `blind_fury`, `while = "raging"`: no action of its holder
spares a friend, a neutral, or an ally, `docs/dev/combat.md` "Whom an action may strike"; and
`trample`, `while = "raging"`: a melee kill or a drive beside its holder may carry them into the
cell left, and a cleave goes on from there, `docs/dev/combat.md` "Trample and the chain"). A
gift's effect may say `while`, as a talent's does (`GiftEffectSpec::under`, into
`TalentDef::effects_while`; never with `needs`). Its Rage is
listed under Profane in the abilities menu (`Ability::source_for`: a class active that only a
gift gives, as a sign active). So the table holds 51 drawn gifts, 18 lesser, 15 greater, 18 dire.

## In the world: `world/character/profane.rs`

- **Never twice** (#1805): `WorldState::gifts_received` records the talent id
  of every gift ever taken (inserted by `bestow_gift`; `rescind`, a `replaces`, an `undoes` never
  take one out). `World::had_gift(talent)` is "in the record, or held". Every source obeys it:
  draws, signatures, the dev `gift:` command, and any later source that goes through
  `bestow_gift` or `may_take_gift`. A gift that undoes another and so is not taken is not
  recorded: it was never had, and may still come later.
- `World::may_take_gift(gift)`: §7.2's pool, what a draw may give: never had (`had_gift`), not
  `excludes`-related to a gift or talent held, not `not_for` the player's race. `World::gift_pool(tier)` counts it (open, all).
- `World::bestow_gift(talent)` (§7.3): a gift ever had is refused with nothing said (a second
  keeper's corpse of a signature lost gives nothing of it, and the meal goes on with its draws). An `undoes` with a gift it names
  held rescinds that gift and is **not** taken (the undone gift's `undone` line, then this one's
  `instead`); else every held gift its `replaces` names is rescinded, then it is taken: pushed
  into `Actor::boons`, the granted talents put back (`stars::grant`, as a restore does), its
  `stat` effects handed out, its `line` said, then "You are <name>.", and its id recorded. Excludes and races are the
  pool's business, not this (a signature is sure, §7.3, unless once had).
- `World::rescind(actor, talent)` (§7.4; any actor, a template too, "Templates"): out of `Actor::boons` and `Actor::talents`, each `stat` effect
  given back in the negative, the `undone` line said, then what is worn in a slot no longer the
  player's falls (`shed_unworn`: an `opens_slot` gone; a `bars_slot` gone frees its slot, nothing
  put back). The hook the deferred good use (#196) will call.
- A gift given ends the same way: what is worn in a slot it bars falls (Horned's helm).
- Stats (`shift_stats`): a rise is `Stats::gift` (score and potential, a Toughness rise bringing
  its hit points); a fall is `Stats::lessen` never below `DRAIN_FLOOR`, as the altar's wrath, stat
  damage kept within the score, hit points and mana kept within their maxima, never below 1 hit
  point. So rescinding Oak-hearted gives back exactly what it gave; Withered stops at the floor.
- `World::profane_meal(on_eat)` (§4): for an `on_eat` with `gives` and `profane`, from
  `eat.rs::eat_fresh` after the usual corpse steps and before it feeds: the signature
  (`bestow_gift`), then `profane.rolls` draws, each given before the next is drawn, then
  `player_did(Deed::EatProfane)` (`eat_profane`, −300 in `data/alignment.toml`; the band's note
  through `shift_alignment`).
- `World::draw_gift(rolls)` (§7.2), on its keyed stream `profane/gift/player`: the tier by `rolls.tiers` (one weighted draw),
  then one of the tier's drawn gifts the player `may_take_gift` by `weight` (another); an empty
  tier gives way up, then down (lesser → greater → dire; dire → greater → lesser); all empty is
  `None`, and the meal says "Nothing more of it will take in you.".
- An altar's Forsaken never draws a profane bane (`bestow_flaw` skips the gifts).
- **Taken by the Profane** (#1809; `world/character/profane_taken.rs`): the last
  step of a gift taken, `World::profane_takes`: once `gifts_received` holds `TAKEN_AT` (13) gifts,
  lost ones counting, its two lines are said and the run ends, `die_of(Cause::Profane)` ("The
  Profane takes you, and nothing of you is left...", the epitaph "Taken by the Profane"). Not a
  harm: no Rise from the ashes, no reprieve, no Twice-born. A meal stops with it: no more draws,
  no deed, no feeding; the ratfolk craving's draws (docs/dev/craving.md, from 500 sapient corpses)
  are gifts like any and stop the meal the same way (`eat.rs::finish` returns after `ate_flesh`).
  The graveyard records it as `cause = "profane"` and keeps every death's
  held gifts in `gifts` (`docs/dev/saves.md` "The graveyard").

Saves: a gift held rides in `Actor::boons`; `stars::grant` puts it back on every restore and the
state hash covers both lists. `WorldState::gifts_received` is saved and hashed (left out while
empty, so runs that never took a gift hash as before). A save naming a gift the content lacks fails to
load, as any unknown talent does.

## Templates

A template is a layer as a gift is, given to any actor (docs/design/polymorph.md §3; #3036): the
half-elf's is the first (`docs/dev/character-creation.md` "Lineages: the half-elf").

- **Data**: `data/templates/`, one `[[template]]` per file (`README.toml` lists the fields): `id`,
  `name`, `description`, `needs` (body tags, every one asked; `[]` fits any body), `effects` (any
  talent effect: a template is never taken back as a gift is, so the hand-outs a gift may not
  carry are allowed), and optionally `alignment`, `line`, `undone`, `excludes` (made symmetric),
  `replaces` (asks the replaced one's `undone` line). `content/template.rs` (`template::parse`,
  after the profane gifts) registers each as a `granted` talent of the `template` tree
  (`data/talents/trees/175-template.toml`) and keeps a `TemplateDef` in `TemplateTable`
  (`Content::templates()`); its lines are `template:<id>.line` and `.undone`.
- **A body's tags** (`World::body_has_tag`): its creature type's, and for the player their race's
  `tags` (every race is `sapient`).
- **Giving one**: `World::bestow(actor, id, choice)` (`world/fixtures/boons.rs`) gives any talent
  for life to any actor, a template among them: refused (`false`) when `World::may_bear` says no
  (a template held already, one held that excludes it, or a tag of `needs` its body lacks); the
  templates it `replaces` are taken first; then it is held, its hand-outs handed out
  (`class::hand_out`: stats, hit points and mana by level, weapon values) at the actor's level, a
  `trains` effect's skill trained at its dice unless already that high (`World::train_skills`,
  `template.rs`: the half-elf's Spot; the skill then taught, `GrowthMods::trains`, +1 on its rolls),
  and kept in `Actor::boons` (the player's talents put back in order, `stars::grant`, as a restore
  does; a creature's simply held); then `World::template_taken`: its `alignment` pulls once
  (`shift_alignment`, `Deed::TookTemplate`; only an actor with a score moves), and its `line` is
  said to the player. `needs` is asked only then: a body changed later keeps it.
- **On a creature**: its effects work as a character's do where the rules read a creature's
  talents (`Actor::talent_mods`): resistances (`Actor::resistances`), and a `vision` profile,
  which `Actor::eyes` lays over its type's where better. The familiar's top rung gives one
  (`celestial`, `infernal`; `docs/dev/familiar.md` "The rung").
- **Taking one away**: `World::rescind(actor, layer)` (`profane.rs`) takes a gift or a template
  from any actor: out of its boons and talents, its `stat` effects given back, the `undone` line
  and the fall of what no longer fits the player's.
- Saves: a template held rides in `Actor::boons`, put back by `stars::grant` on every restore; a
  save naming one the content lacks fails to load, as any unknown talent does.

## What is shown

- The Talents page (`crates/ascmearc/src/ui/talents_screen.rs`): the Profane group last among the
  player's own, each gift "(profane)", a bane "(profane, flaw)" (`OwnTalent::profane`, the kind;
  `OwnTalent::boon` stays the altar's). A screen snapshot: `talents-screen-profane`. The
  character screen's Stars line lists the sign's gifts only, never a profane gift.
- `talents` dump: `Oak-hearted (profane)`, `Withered (profane, bane)`, `Twice-born (profane,
  spent)`; JSON `talents[].profane`,
  `"boon" | "mixed" | "bane"`, left out otherwise.
- `progress` dump (dev): `profane 1 held; pool lesser 18/18, greater 14/15, dire 18/18` (each tier's
  gifts a draw may give now, of all it holds).
- Dev actions (no time; `docs/dev/cli.md`): `gift:ID` gives a gift as a draw would (refused for
  one ever had, excluded, or barred to the race), `rescind:ID` takes one away (it stays had).

## Tests

`content/profane.rs` (the tree, the symmetric excludes, the loader's refusals) and
`world/health/eat_tests.rs` (Gnægan's meal in §4's order, an interrupted meal, the fallbacks, the empty
table, the deed in full and diminished, the loader's profane-corpse and
signature refusals), `world/character/signature_tests.rs` (each of the nine corpses: its gift, its stats, its resistance totals;
Līgetdrȳ's Decipher script; the two wyrms summed and capped; one breath, the larger; the
`Fire breath (profane)` row; a signature once had and lost not given by a second corpse), `world/levels/layer_boss_tests.rs` (every keeper's profane corpse, the
campaign check), `world/items/body_slots_tests.rs` (P5: Horned's helm falls and the equip is refused
with no time; Many-fingered's ring, and its fall when the gift goes, an aristocrat's kept;
Clawed's bleeding; Rat-king's court's vermin neutral until struck; Deep-eyed's darkvision eyes
on a human, replacing Barrow-eyed; Fell-minded's quarter more mana), `content/profane.rs`'s
`the_loader_refuses_a_bad_body_effect`, the screen snapshot `equipment-horned`, `world/character/profane_tests.rs` (bestow; rescind reversing `stat` exactly; Withered at the floor;
`replaces`; `undoes` with and without the boon; a gift replaced, undone, or rescinded never drawn nor
bestowed again, the record saved; `excludes` both ways; a gift excluding a talent held (Rage)
not drawn; `not_for`; a save; the
`progress` row), `world/character/gift_table_tests.rs` (P6: the fixture run that eats all ten keepers, its
`progress` pools after each meal as the insta snapshot `profane_ten_meals`; a Phoenix who is
Twice-born rises twice, Twice-born alone once; Wyrm-blooded over Ember-veined and its glow;
Palsied undoing Adder-quick and nothing more; Scaled's excludes; Wing-shouldered's cloak), `world/character/profane_breath_tests.rs` (#1828: each gift's breath of its own type along its line, Bile spit's short reach, a sign's Fire breath beside Frost breath sharing Drained, the new gifts' excludes both ways and their effects), and
`content/profane.rs`'s `the_full_table_loads_with_every_tier_and_kind` and
`the_loader_refuses_a_tier_without_each_kind`.
