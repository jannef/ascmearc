# Items

Objects, equipment, materials, magic items and uniques, enchanting, crafting, shops, chests, and
purses. The rules are `spec/06-content.md`, `spec/11-magic.md`, and `spec/12-character.md`
"Professions and crafting"; the exact numbers are in `assets/data/` and the wiki's tables.

## Chokepoints

- `Mods::local` (one item and its attacks) and `Mods::worn` (all an actor wears and wields): the
  one aggregation of item effects; `Actor::effective_stats` the one source of stats raised by
  magic. A rule asks them of the actor who holds the thing, never of the stack
  (`crates/ascmearc-simulation/src/world/items/worn.rs`): to a hole in the world magic is dead.
- `Stack::known_magic`: all presentation may know of an item's affixes; names go through `Lore`,
  numbers through `magic::Numbers` figured on `Stack::as_known`, so an unidentified affix moves
  no name or number. Dev dumps alone read `describe_truth`.
- `Stack::is_unique`: the one test of a unique the rules read.
- `Magic::check`: the guard for saves and level files; `item_parts::check` for own parts.
- The others are named in their sections: loot, item damage, capacity, crafting, shops, purses.

## Stacks and identity

- A stack is an object, a count, and the rarely used fields boxed beside them. Stackable objects
  join; a stack joins another only as the same goods (`Stack::same_goods`: object, own parts, an
  anvil's work) and the same magic, known or not, so arrows of different affixes never merge.
- **Actions name stacks by position, never by letter** (#188): letters change with a screen's
  page. `position_text` is the one way a position is written; no message names a letter.
  Storage order never changes, so positions, equipment, and replays stay stable; item lists
  group by class in presentation only (`PerceptionView::by_class`).
- **Every object names its class**; each magic kind belongs to one class, so `kind` and `class`
  cannot disagree (checked on load). Shops trade by class.
- Presentation reads the player's pack and the piles seen or remembered, never what a creature
  carries beyond its seen gear. Materials and the rarity show at once; affixes once identified.
- **Labels**: every readable, drinkable, or zappable type gets a run label, drawn at once from
  the `identification` stream in a fixed order (scrolls, wands, rods, then potions). Labels are
  derived, never saved; `WorldState::known_scrolls` (saved) is what the player knows. A new
  labelled kind draws after the others, so older labels stay as they were.
- `Lore` names every stack the player is shown: messages, screens, and player-facing dumps;
  never `Stack::describe` where a name reaches the player.
- A type is learned by use, `World::identify`, brewing, or a starting kit, always through
  `World::learn_scroll`.
- No refusal may tell what an unknown item is: a potion with nothing to do is drunk all the
  same, and an object input counts only once its type is known (`craft::known_object`).

## Potions, flasks, and scrolls

- A potion is stackable and nothing else, never magic. Drinking comes through `Action::Eat`:
  `World::eat` hands a drink to `World::drink_potion` before any hunger check; to a status's
  `blocks` it is a drink. Creatures do not drink. A potion's description is words, never dice.
- A flask breaks through `World::shatter_flask`, the one path for the player's throw and a
  creature's hurl: the spell's effect at its rung with nobody's stats, where it broke.
- **Every scroll is a real spell** (#592) but the scroll of restoration; a scroll teaches
  nothing (its grimoire does). A read refused takes no time and keeps the scroll.
- `World::pay_cast` is where every cast has finished refusing: the reading check (Decipher)
  stands there, and only the player reads. A grimoire is never labelled.
- Writing scrolls (`world/magic/scribe.rs`) is open to anyone who knows the spell, with no talent
  or skill; its scroll is an ordinary scroll.

## Slots and equipment

- **Slots are data, `data/slots.toml`: a new slot is one entry there** (saves change).
- A slot with a `class` is that class's alone; a `grown` slot is nobody's until a talent opens
  it. `PerceptionView::own_slots` and `World::own_slot` are what every reader of "the player's
  slots" goes through; barring and opening are read in `world/items/body_slots.rs` alone.
- The loader refuses a bar on a grip (a hand or a ready slot) and an opening of a slot no class
  gates that is not grown. Kits and spawns (`equipment::free_slot`) never pick a class's slot.
- An actor's stacks and equipment (slot to pack position: worn stacks stay in the pack and
  weigh) live in one `Inventory`; every change goes through its methods, inside `Actor::edit`.
  The worn sum and the weight are derived, never saved, and checked in debug builds.
- A kept beast's collar (the Give ability) is the one thing handed to a creature's equipment in
  play; creatures otherwise wear what they spawn with.
- Clothing has no `kind`: never loot, never magic (a unique may name a kind on it, below).
- The quiver refills for the player alone (`World::refill_quiver`), never for a throw.
- A carried light gives light only while ready in the Tool slot; `WorldState::carried_light` is
  the one place it is read.

## Materials and parts

An object is made of parts, each of one material, by share; **the main part is what a single
material was** (`ObjectDef::material`), and every reader of "an item's material" reads it.
Presentation and shops read parts and value through the stack (`Stack::parts`, `Stack::value`).

### Materials and variants

- A stack's own parts (a variant's material, a set gem) are saved **by id**, as affixes are, so
  adding content keeps saves. `item_parts::check` guards saves, level files, and the shop bill.
- Placements name a material as `"great_sword:bronze"`; only a loose gem names its gem
  (`"gem:ruby*3"`; `dagger:ruby` is refused).
- A material's fit per use (weapon, armour, jewellery, other) keeps out the owner's wrong
  combinations (tin blades, wool rings); a worse-but-dearer material is capped very rare.
- A faction's favoured materials take their share first and never add a material to the list.
- Adamantium's three fields (`dice`, `defence`, `proof`) are read in one place each; its `proof`
  spares it all item damage, but it is not protected: salvage and Set still take it.

### Gems

A gem is a material with a `gem` table; `data/gems.toml` names the loose gem's object, the
sizes, cuts, and ornaments per class. A loose gem's object is worth nothing: it is traded by its
gem. A gem is never a material drop: gems come by the purses.

### Item damage and protection

- `World::withstand` is the one chance every source asks (acid, rust, fire, a failed work);
  `World::harm_item` damages an item once, destroys it the second time. Ruin is not item damage
  but honours the same protection.
- **Protected** (`World::item_protected`): a unique, an item of Proof (it works unidentified),
  and the run's quest objects. A quest's reward is protected only when another quest hands it
  in: there is no reward flag. Only the run's campaign's quests count, so a build with more
  campaigns plays the same.

### Stock

- **The piece is the one stock object**, by weight; a group's `unit` and form words are
  `data/stock.toml`'s. `World::profession_of` is the one read of who works a material: nothing in
  code names a group or a skill.
- **Herbs, essences, and magic crystals are objects, not materials**: a material group of herbs
  would let `made_of = ["any"]` jewellery admit a moonwort ring, and a recipe's fixed input is
  plainly an object.
- Breaking an item up (`object::break_up`) and salvage (`piece::salvage`) share the falls; no
  magic survives. Salvage never gives more pieces than the grams hold whole, the rest as scrap,
  so **what is saved never outweighs what was taken apart**.

### Material drops

`data/drops/<tag>.toml` and a creature's own `[[creature.drops]]`, resolved once per type at
load (chances per mille). `World::drops_of` rolls them as a creature dies, on its own stream
`materials/<actor id>`, so loot, gems, and every generated map stand. The loader refuses a tag
no creature carries (a typo would drop nothing) and a gem. Summoned and risen allies leave
nothing; an animated thing breaks into its own pieces.

## Magic items

### Affix rules

- **One affix per category on an item** (`AffixDef::category`): loot leaves rolled categories
  out, `Magic::check` refuses a repeat. **Damage is more than one category** (the owner, #635):
  `physical_damage`, `extra_damage`, and one per element.
- Affixes are saved by id with their tier and value, checked strictly on load; saves are pinned
  to the version (`saves.md`), so a regraded ladder needs nothing for saves.
- The tier roll is flat among every tier the item level reaches; loot, shops, gear, and
  enchanting all roll through loot's pick.
- **A new effect** is a variant of `Effect` (inserted by its group, never at the end), its
  reader in one rule, a `describe.does_*` message, and its wiki words
  (`xtask/src/wiki/magic.rs`). A shipped affix whose effect no hook reads fails the tests.
- Each worn effect joins its talent's term at the one line that reads it, through `Actor::mods`,
  so unidentified gear works, and a creature's too.
- Pooled effects name their pool and sum by (effect, pool). On-a-kill effects fire at an
  attack's kill point (`World::siphon`), never from `dies`.
- **Ammunition**: a stack shares one `Magic`; its pool holds only what betters a shot
  (`Effect::betters_a_shot`), and its capacity is one less (the owner's).
- **Banes**: one `[[suffix]]` entry makes the family, one affix per kind of
  `data/rules/foes.toml`; all one category, so one bane an item.
- A pipe rolls armour's affixes but its own Protection (`ItemKind::rolls_as_armour`).

### Loot

- Every item a source yields is one pure function of a stated parameter set, with no world
  access: `loot::find` of a `Spec` for a `Finder`. **The step list is the module docs of
  `magic/loot.rs`, its one home**; the source table is `data/loot_sources.toml`, its header the
  one home of its columns.
- **A find is always an item**: coins and loose gems are the source's purse ("Chests and
  purses").
- The finder's fields are each read at one step; no modifier of one kind (items, coins, gems)
  changes another kind, tested exactly.
- **Loot follows danger, never depth** (the owner, #2067): `Content::item_level` is a floor's
  danger, so every branch floor needs a `danger`. A drop rolls at the creature's level, at least
  the floor's.

### Curses

- A cursed affix is of an effect `Effect::may_be_cursed` names, in its good twin's category;
  `Mods` add it negated, so no reader of its own.
- **Only what is found is cursed**: floor and vault loot, drops, creature gear. Never goods,
  kits, gifts, the crafting trade, heirlooms, or enchanting; shops never stock one.
- `Stack::known_cursed` is what presentation reads; `World::bound` keeps a worn curse on, and
  every way off (remove, drop, sell, swap, a thrown weapon) asks it. A temple's Decurse frees it.

## Unique items

Data in `data/uniques/` and each campaign's, one file each. `Magic::unique` is the item's id;
**a unique's affixes are written with their values, never a tier**, so a regrade of the ladders
never moves one.

- **A unique follows no affix rule** (the owner, 2026-11-26, #2152: "absolutely none"): its
  table is taken as written, as its design wrote it; the one check left is that each affix
  exists. Any value, any dice, any number of a kind or category, on any base, and never trimmed
  to its capacity, so no make, material, or gem is added for room and no affix swapped to fit a
  rule: a unique carries one only where its story has it.
- **What only a unique sets is never rollable** (the owner, 2026-11-25, #2091; again in
  #2152): a penalty, dice no tier rolls, an affix off its bases. `Magic::check` refuses them on
  every other item, every random affix comes from `loot::pick`, and a unique's own fields and
  powers enter no pool. Never widen a rollable affix's `bases` for a unique.
- **Never harmed** (`magic::worked::protected`, chests, a missile never breaks) and **never
  crafted**: Temper, Whittle, Set, Salvage, and Enchanting refuse one first with no time, their
  lists leave it out, and no recipe spends one.
- **Placement**: `unique:ID`, once in all content (the data author's promise, not counted at
  load). A test that needs a placement defines its own unique.
- **A quest unique** (`quest = true`) is a quest object always: every such rule covers it.
- **On clothing**: a unique names the kind its affixes work as (`kind = "boots"`);
  `Content::item_kind` is what `Mods`, the check, and the description read. Everything else keeps
  the base's own: plain clothing stays unenchantable.
- **Rules beside the power** (`immune`, `douse`, `silence`, ...) are fields of the unique's
  table read where the rule is, never affixes, so no pool can roll them.
- `content/unique_values_tests.rs` writes down every unique's item level and values: a change
  there is a change to a unique.

### Powers

What a unique does at a moment of a fight is data, its `powers` (`content/power.rs`). Its `power` is
a rule only a unique carries, read in one place (`content/unique.rs` `Power`). **Adding a rule**: a
`Power` variant, its parse in `unique::power`, its one read, and its words in
`xtask/src/wiki/uniques.rs`; the item's own are its `phrase`. One that draws uses its own stream.

### The drop pool

- A unique whose data says `pool = true` may stand in for a **rare** find (opt-in, so a new
  unique joins by its own line); placed uniques never say it. The module docs of
  `magic/drop_pool.rs` give the gate and the draws.
- **None twice on a level, once a run**: `WorldState::uniques_dropped` (saved) is written only
  by `WorldState::note_dropped`, for what a level holds as it is made, and a creature's
  drop. A level the pool changes depends on what the run found before.

## Enchanting

### Affix capacity

- `capacity` (`magic/capacity.rs`, its module docs the terms): base 2 (the owner, 2026-11-13),
  more for jewellery, a better make, a binding material, a set gem, a maker's mark; ammunition
  one less. `Magic::check` never reads it: a save over capacity still loads.
- **The trim** is the very last step of making any item (`loot::finished`); creature gear's last
  steps are all in `gear::equip`. Hand-made `[[item]]`s are trimmed at load; uniques never.
- Only a damaged improved piece is over capacity; nothing strips it, and the recipes refuse to
  add to it.
- Finds of a higher item level are better made (the owner, 2026-11-13, #1436): the make, gems,
  and materials, never the capacity rule or the trim.
- Only a character trained in Appraise is told the capacity (`PerceptionView::appraisal`); the
  dumps show the truth.

### Crystals

- `data/crystals.toml`: colours, the affix families each holds, the rare materials. **Every
  affix category must be in some colour** (refused otherwise): add the category to a colour
  when adding an affix. Morwenna's lines in Gimmwīc are hand-written from the families: change
  them with the colours.
- A crystal is consumed as a potion is drunk, through `Action::Eat`.
- Salvage catches an item's magic **identified or not** (the owner, 2026-11-13: it is gone at
  once): one check per affix, `World::catch_magic`, before the material checks.
- Soulglass's kill leaves crystals in place of the corpse (`World::crystals_left`).

### Enchanting recipes

- Enchanting is a profession: one file per work under `data/recipes/enchanting/`, its numbers in
  `data/rules/enchanting.toml`. `world/crafting/enchant.rs` is the rules, one task of the work
  driver.
- Every refusal takes no time; a unique is refused first. Enchanting never rolls a curse.
- The reach (`EnchantLevel`) is the highest item level an enchanter rolls at: it bounds the
  tiers, not the tier.
- A pipe is enchanted as armour; anything with no `kind` takes no magic.
- Seals and the rare materials leave no state on the item, and are spent whatever comes of it.

## Crafting

**Every recipe is its skill's** (the owner, #1387): the untrained see none and make none.
Walking into an anvil opens Metalcraft's screen for one who has the row.

### One check

- `World::craft_check` is what every crafting check adds (stat, talents, the skill's own
  `craft` points, a lure's boon): a "+X to every crafting check" effect goes there, once.
- `Effect::Craft` is read per skill (`Actor::skill_effect_of`), never summed with another
  skill's craft.
- Every check's stat is data. Every craft reads its outcome through `check::band` with floors
  from data; checks have no sure ends.
- **Who works what is data, never code**: `data/stock.toml` rows name the skill, stat, and verb
  per material group. No code stands in for data (#2593): the loader requires the files.

### Making a recipe

A recipe is `assets/data/recipes/<skill>/<id>.toml`, one `[[recipe]]` a file: the directory is
the profession, the file name the id (unique across professions; actions name recipes by id).
`data/recipes.toml` holds what professions share: each row's line, stat and verb overrides, and
the grade bands. The fields and the loader's refusals are `content/recipe.rs`'s.

**Adding a recipe** is one file: a generic `result` with its `[recipe.parts]` (`"stock"`, a
table of sources, or a gem), `inputs`, `difficulty`, `seconds`, and `from`; a `station` or
`knife` where the work needs one. No code, unless it needs a step no recipe has.

- **The stock is priced by the result's weight** (`piece::count_for`), never written in the
  file; where the design's table disagrees, the weight wins.
- A recipe narrows, never widens: a part's list stays within its `made_of`.
- **The recipe's profession is its directory's**: the check's stat, the verb, the `craft`
  points, and the mark; a row's `stat` or `verb` overrides the stock's.
- A stock input (sinew, any metal's ingot) is spent, never a part of what is made.
- A made item is identified; an item with no aspect (a ring, a potion) is plain at any margin.

### Routes

- A base with two routes keeps the smith's at its own id (`station = "anvil"`) and the hand
  route at `<base>_by_hand` (`knife = true`, no station); both rows are named by the result.
- Hand-made hide gear, armour, and clothing are Woodcraft's, priced by weight like any stock
  (a hide is several pieces' worth). Hide parts on metal items (a sword's grip) stay free.
- Bows, crossbows, slings, the lute, and the pipe are Woodcraft's: nothing that shoots is a
  smith's. A recipe's `race` keeps it to that race (the halfling's pipe); `finer` adds to a
  made item's grade, never to whether it is made.
- Never made, so no file: what no profession works (cloth, wax, glass).

### Counted recipes

A `count` above 1, or `"fletch"`, makes a batch: no grade but for ammunition, whose whole
batch takes the grade with no draw; no maker's mark. Arrows and bolts are these recipes, with
no action of their own: an arrowhead or a stone or bone head, or none (the `brittle` object);
wood is free where `free_wood` lists the ground.

### Gems at the bench

Cut and Set are Jewelcraft's built-in recipes (`world/crafting/cut.rs`, `world/crafting/set.rs`),
run by `Action::Craft`. A cut that improves a gem keeps its size; never Fine or Masterwork of a
gem. A unique or a protected item is never set. Jewellery with a gem part needs a cut gem.

### Brewing

Alchemy's recipes take herbs or essences as object inputs and choose nothing. A failed brew
makes its `failure` object, one failed by the fumble margin its `fumble`. A brewed potion is
identified and its type learned (#1357: the recipe names it, so making it teaches it).

### The work driver

Every long craft and Decipher goes through `World::work` (`world/crafting/work.rs`): a `Task`
variant and its `Job`. **A rule for every craft goes in `work.rs` once.** A new craft starts with
`World::craft_work` and its data's seconds. The stacks are found again at the end
(`World::worked_on`), never trusted by position. A craft draws its check as the work ends, so
tests rig the natural roll at that second, never a seed searched for the outcome.

### Salvage

- `world/crafting/salvage.rs`, numbers `data/rules/salvage.toml`. Refused, no time: a unique,
  a protected item, stock, a spirit weapon, and the currency (**gold coins are never melted
  down**).
- One check per material, all drawn before anything changes; a failed gem chips or shatters.
- An item's description reads its make to one trained in its main material's profession
  (`PerceptionView::describe_item`): what salvage would give in words, never the number;
  protected only once that shows (a unique or Proof once identified), so nothing hidden leaks.

### The craftsperson

- Maker's mark: one read in `craft_make.rs`'s `make_out`, no draw; read elsewhere only through
  the item's worth and capacity.
- Make do and mend never destroys anything; Master's hand eases the grade of a made check and
  never changes whether it is made; Quick hands' share is taken by `World::craft_work`.
- Field forge never walls anyone in: a cell whose anvil would cut the level's ways is refused.

## Shops

- **`Shops::price` and `Shops::offer` are the one place prices are made**, from `Stack::worth`:
  the value as made, then `MagicWorth::add` of the magic **as the player knows it** (the rarity
  always, the affixes once identified, nothing for a known curse), then a maker's mark. A price
  leaks nothing; prices are true otherwise (a shop's price may hint at a label, as in ADOM).
- A stack for sale carries a mark (`Stack::is_for_sale`), set as a shop is stocked and by a deal, and
  taken off by a deal: what the player drops in a shop has none and stays theirs.
- `Shop::goods` is a shop's whole stock, on its floor, in its cases, and in its keeper's pack:
  whatever asks what a shop has reads it.
- `perception::Barter` is the one place that says what may change hands and `settle` for what gold:
  the window and `World::deal` both read it.
- The player's favour is never shown: presentation reads only prices.
- Generated shops' goods come from `magic::loot::make` of the goods row (magic and an ornament,
  never another material, never a curse). A kind's `always` and `never` lists are data.
- Shop tests put the player inside with `wish:` and `goto:`, never walking there.

### Restocking

`World::restock_shops` catches every open shop of every made level up to the player's level,
one restock a level, each on its own stream. A town's bonus comes from its town file; the Rust
names no town or quest.

## Chests and purses

- **Every source of loot has a purse**, rolled apart from its items, that never takes from
  them: `wealth::purse` of `data/purses.toml`, a row per source (its header the one home of its
  columns). `wealth::scale` is the one rule for a finder's coin and gem percents.
- **One fork a find**: each find draws one `u64` from its source's stream (`Rng::fork`) and keys
  its items, coins, and gems from it, so no modifier of one kind changes another. No named
  stream is added.
- A chest's band is never saved, only its level, so bands may be recut. What a shut chest holds
  is ground truth: perception never reads it until the lid opens.
- A chest's trap is sprung only through `World::spring_chest_trap`. Each draw in play is a keyed
  stream of its own; generated chests draw from `chests/<level id>` after everything but the
  gear, so a level is the same with or without them; a vault's chests from
  `vault_chests/<level id>`.

## Decisions

- **Numbers shown** (the owner, 2026-10-27): "player just needs to know how much +hit and
  damage, dv and pv equipment has": `magic::Numbers`, the one exception to hidden numbers.
- **No unique ammunition** (the owner, 2026-11-26): arrows and bolts stay a consumable.
- The owner's ±DV on a unique is Dodge: it counts against every attack and always adds up.
- **Weapons roll banes** (the owner: "weapons definitely should be able to roll banes").
- Focus and its affix, of Steadiness, are cut (#3131, the owner's choice).
- The loader checks well-formedness only (the owner, #1205), not that a unique is placed once.
- Crystal colours keep the owner's order (black, blue, white, red, green, gold).
- A pilfer takes gold first (the owner's rule).
- Chest-wise holds a chest's tricks (mimics, glue), Lockbreaker its softer kick (#775).
