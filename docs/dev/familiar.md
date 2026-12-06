# The familiar

Developer notes for the familiar, a small beast of the old craft called by a familiar spell (the
designs are `docs/design/witch-familiar.md` and `docs/design/class-witch.md`). It stands on the
ally core (`docs/dev/allies.md`) and the companion (`docs/dev/companion.md`). Keep it current with
the code, as CLAUDE.md says.

## What a familiar is

An ally of the core with `source = AllySource::Familiar(CompanionData)` and `until = None`.
`AllySource::kept()` is true of a companion and a familiar; `AllySource::data()`/`Actor::kept()`
read their `CompanionData`.

| Reads `kept` (both) | Reads its own |
|---|---|
| the name in the words (`called`, `End::Named`, `pack_args`, the Heal rows), growth (`grade_above`, `growth_protection`, `grow_companion`), always along (`follow_along`), the scent's growl, the status bar, the Character screen's `With` rows, look mode, `kept_beside` | `Actor::companion()`, `World::companion()` (Pack tactics and the ranger's later abilities, Tame); `Actor::familiar()`, `World::familiar()` (the touch, the harrying, the familiar spells) |

A familiar and a companion may be had at once (the owner, §16 Q8): each is at most one of its
source. `World::familiar()` is derived from the actors, on any level or in the retinue; the only
familiar state outside them is `Character::familiar` (`RememberedFamiliar`: the creature, the
name, and the tier of the spell that called it; saved and hashed with the character, left out of
the JSON while none). `World::make_familiar` sets it whenever a familiar comes and nothing clears
it, so it outlives the beast, and while one lives it is that one: the live familiar's tier is the
remembered one's. A familiar's kill pays as any ally's (`[xp] ally_percent`, or a talent's
`ally_share`: Beast-bond's): its master is given none.

## The data

`assets/data/familiars.toml` → `content/familiar.rs::FamiliarRules` (`Content::familiars()`,
`None` without the file: no familiar can be made, and fixtures without it hash as before):
`names`, `touch` (a `kind = "hex"` spell with a status), `nose`, `rung_grade` and
`graded_rungs` ("The rung" below), `[[tier]]` (`FamiliarRules::tier`,
from 1: tier 1's `by_race`, one to three beasts a race, read by `content/race_beasts.rs::by_race`
as the companion's `[start]` lists are; tiers 2 and 3 a single `list` for every caster,
`FamiliarTier::list_of` answering it for any race; one or the other, never both; and what the tier
adds, `senses`, `bite`, `tithe`, below), `[arrives]` (a line for every beast a tier may call,
`every_kind()`). The load checks: known creatures, never the player, a hex `touch` that lays a
status, lists and names not empty (the draws index them), and every spell's `familiar` tier one
the file has; the rest is the author's (#1205: what shape a beast listed has; a kind without an
`arrives` line arrives unsaid; `world/allies/familiar_tests.rs` checks the shipped lists have
theirs). Its growth is `companions.toml`'s `[growth]`, one table. The creatures `cat`, `toad`,
`raven`, `hare` (`docs/dev/creatures/beasts.md`) are wildlife in no population: **not**
`tameable`, since a familiar is called, not tamed.

## The familiar spells

A spell of `kind = "summon"` with `effect = { familiar = { tier = N } }` (`SpellEffect::familiar`,
`content/spell_def.rs`: a summon's only, never beside `summon` or `rise`), cast through the one
cast path (`docs/dev/spells.md`): `cast.rs::perform` hands it to `World::cast_familiar`
(`world/magic/familiar_spell.rs`):

- refused, no time and no mana, without `familiars.toml` or `allies.toml` ("Nothing answers your
  call."), and while a familiar lives whose remembered tier is this one or higher ("Your familiar
  lives yet, and no other answers.");
- paid (`pay_cast`: a fizzle ends it there), said, heard; a familiar of a lower tier alive
  departs (`World::familiar_departs`: removed wherever it is, no corpse, "Tibb, your cat, goes
  back into the dark.");
- the remembered one comes back if it is of this tier (`make_familiar`'s `returning`: the kind
  and the name, at the grade the player's level gives now, "Tibb, your cat, comes back to you out
  of the dark.") and **draws nothing**; else one draw on `familiar/draw/player` from the tier's
  list for the caster's lineage race (`World::lineage_spec`, a half-elf's), "Something comes out
  of the dark and sits at your feet.", and its name on `companion/name/<id>` (the kept beasts'
  stream);
- `familiar_cell` is the player's cell on the overworld (it joins the retinue), else
  `free_cell_near`; `None` when that has only the player's own cell, or with no list for the
  race: "Nothing comes.", the mana spent;
- the last turn's perception did not know the new actor, so `make_familiar` perceives once more.

**The rung** (#3105): a familiar spell's `[spell.grows] count` ladder (each of the three, `call_familiar`'s and the higher tiers' alike,
`presence 14 1, 18 1, 22 1`: the count stays one beast) is only its rung. The load check lets a
familiar spell have it (`spell_def.rs`'s `Bases::count`) but no rank `roll` row, and
`SpellData::roll` stays `None`, so nothing shows a roll. `cast_familiar` reads the rung at the
cast (`Actor::spell_rung` with `Cast::cast_by`: a scroll's at its own rungs) and hands it to
`make_familiar`, which lifts the grade by `FamiliarRules::lift(rung)` (`familiars.toml`
`rung_grade` per rung, up to `graded_rungs`) and keeps the lift on the familiar
(`CompanionData::lift`, 0 for a companion): `grow_companion` adds it to the grade the master's
level gives, so it stays that far above as she levels. A returning familiar comes at the new
cast's rung.

**The top rung** (#3106): at a rung above `graded_rungs`, `make_familiar` gives the familiar the
template of its caster's lean (`FamiliarRules::template`, `familiars.toml`'s `[template]`: `good =
"celestial"`, `evil = "infernal"`, each checked at load to be a template): `good` for a player
who `leans` good and not evil (a score of 1 or more), `evil` for −1 or less, none at exactly 0 or
without a score (no alignment rules: `leans` is true both ways). `World::bestow` gives it, so its
`needs = ["beast"]` holds: tier 3's fiends (imp, quasit) and the `vermin` rat take none. Its
darkvision is read by `Actor::eyes` (the familiar's own sight and a greater familiar's shared
view), its resistances by `Actor::resistances`. No draw, no line; a returning familiar takes
the template of the new cast's rung and its master's lean now.

**Call familiar** (`spells/call_familiar.toml`, tier 1) is the witch's from level 1 (her table's
`call_familiar` talent, `kind = "spell"`); its scroll and grimoire teach it to anyone. **Call
greater familiar** (`call_greater_familiar.toml`, tier 2: `black_hound`, `panther`) and **Call
fiend familiar** (`call_fiend_familiar.toml`, tier 3: `imp`, `quasit`) are no class's: their
scrolls and grimoires teach them. **Old
craft** (`talents/old_craft.toml`, the witch's level 1) is a `spell_mod` whose `cost` acts `when`
the spell is a familiar spell: a `when` tag may be a spell's own id (`SpellData::tags` ends with
it; `content/spell_mod.rs::is_tag` accepts a spell id).

## The touch

`World::familiar_touch`, from `fight.rs::resolve` when a blow hit: a melee hit of a familiar's that
leaves the target alive. `spell_degrees` of `touch` on the master (the one function a cast uses:
the ladder, the school, the talents), then `afflict(target, status, degrees, Some(master))`. Before
that every other effect on the target with `by == master`, a status in `hex_statuses()`, and
`Stacking::Refresh` is afflicted again at its own severity: "hexes that stick". No draws, no mana,
no marks, no message of its own. Not an `on_hit` row: its giver would be the creature and its
severity fixed. A dev `ally:cat` is `Summoned` and hexes no one.

## The harrying

`World::quarry` stands where `ally_plan` asked `senses`, under each order's own `wanted`: a
familiar first takes the nearest it **sees** under a hex of its master's, then whatever `senses`
finds. Every other ally goes straight to `senses`.

## Two kept beasts beside

`crate::world::allies_beside` filtered by `kept` is the snapshot's `kept_beside` (ways, in
direction order). `input.rs::tend_way`: with more than one way and an ailment on one of them, Heal
enters `InputMode::Ability(Ability::Heal)` and asks "Tend to which side?"; a direction goes to
`Gameplay::tend(Some(dir))` and the wait key to `tend(None)` (the player), each its one ailment
at once or the treat dialog of several, and a bare `Action::Heal` (no ailment named) for nothing to treat, so the rules
say why. With one way the old rows hold.

The collar (C3, #918, `docs/dev/companion.md`) reads the same `kept_beside()`: Give works on a
familiar as on a companion, and with more than one beside the player its list's choice then asks
the way (`InputMode::GiveWay`). A witch trained in Handle animal has both once she tames a beast
(`collar_tests::with_two_beasts_beside_the_game_asks_which`, the screen case
`giving_with_two_kept_beasts_beside`).

## The tiers' powers

Each `[[tier]]` may add powers, and a familiar has its own tier's and every lower tier's
(`FamiliarRules::powers(tier)` → `FamiliarPowers`; a higher tier's `bite` or `tithe` over a
lower's). The tier is the remembered one's (`Character::familiar`), which is the living one's;
`world::familiar_powers(state, content)` reads it (`world/allies/familiar.rs::powers`), with
nothing for a run without a familiar. Three reads, no talent:

| Power | Tier | Read |
|---|---|---|
| `senses` | 2 | `perception/seeing.rs::bond_view`: the second viewpoint (below) |
| `bite` | 2 | `World::familiar_bite`, from `fight.rs::resolve` after `lore_blow`: a hit of the familiar's at a creature under a hex of its master's (`hex_statuses()`, `Effect::by`) does `bite` more. No draw |
| `tithe` | 3 | `World::hex_tithe` (`world/magic/malison.rs`, from `dies`): while the familiar lives, a creature dying under the player's hex pays its level / `tithe` in mana, at least 1, to `max_mana` ("The hex comes home."; `docs/dev/mana.md`) |

The witch's Malison and Familiar's senses talents are gone with them (#3104), and so are the
effect kinds `hex_tithe` and `familiar_senses`. Malison's bite on her own blows and spells went
with the talent: the bite is the greater familiar's alone.

## A greater familiar's senses (#932)

A tier with `senses` (tier 2 and up) opens Hunter's bond's second viewpoint on the familiar
(`perception/seeing.rs::bond_view`; the viewpoint's rules, `docs/dev/companion.md` "Hunter's bond", stand
unchanged: creature sight's rule by its own eyes, cells lit as the player's eyes perceive them, the
nose shows only the foe's cell, no hidden trap or secret door, a dazzled player keeps it, nothing
from the retinue). Under noticing (#2657) the eyes are an ally's: through them the player sees the
hostiles the familiar has noticed (its own set, its own checks), not more, while its nose shows
what it smells, noticed or not (`Seeing::bond_known`; the companion's eyes the same); neither
notices for the player. Each reads its own beast: a tamed companion lends a greater familiar's
master no eyes, and no ranger's bond reads a familiar. No `shared_buffs`: no buff crosses.

**The nose.** Of the beasts a familiar may be only `rat`, `polecat`, and `black_hound` have a
`nose`, and `nose` is only for a `tameable` type, which cat, toad, raven, and hare are not. Giving
them one would also set them hunting by scent and growling from level 1. So the file has one number,
`nose` (`familiars.toml`, 1 to 20; 6, a hound's): what the viewpoint uses when its kind's reaches
less or it has none (`bond_view`, `world::smelt_within`). It is read here alone: `ally_plan` and
the growl still read the type's `nose` through `smelt`, so her cat hunts by eye all its life.

## What the player sees

As the companion's (`docs/dev/companion.md`), a row or a segment per kept beast in actor id order.
No familiar is at the run's start, so the background's companion chapter is never a familiar's.
Dumps: the `familiar` layer and JSON `familiar`, one function with the companion's; the layer says `no familiar; Tibb, a cat, answers a call of tier 1` while the one remembered is dead
(`dump/kept.rs::Kept`); the `actors` layer's `(familiar; follow; named Tibb, grade 12)`.

## Determinism, saves, replays

Streams above; the touch, the harrying, and growth draw nothing; a familiar spell draws only when
no remembered familiar of its tier comes back. A run without a familiar spell cast hashes as
before. Saved: the variant inside `Actor::ally`, and `Character::familiar` with its tier; a cast
is one action, nothing in flight. Saves are pinned to the version (no aliases, no shims).

## Tests

`world/allies/familiar_tests.rs`: the arrivals and the names, the words and the dumps, none at
the start, a restored run, the touch (giver, degrees, the other hexes kept going), a summoned cat,
the harrying, growth and always along, both kept beasts at once, the save round trip.
`world/magic/familiar_spell_tests.rs`: a cast brings one, one of its tier alive refuses it, a
greater one replaces a lesser, the remembered one comes back, Old craft cuts only familiar
spells. `familiar_tests.rs`: a greater familiar's bite. `world/allies/bond_tests.rs`, a greater
familiar's senses: its eyes, the nose through a door and not a wall, its reach by the rules or
the kind, the retinue, each its own beast, no buff. `world/magic/malison_tests.rs`: the tithe
with a fiend familiar, by any cause, by its true kind, none without her hex or with a lesser or
dead familiar, to her maximum, never for her own death. `content/familiar.rs`'s load checks.
`caster_tests`'s witch table. `input.rs::tend_way`. The screen snapshots `abilities-menu-witch` (the
status bar) and `character-screen-familiar`.
