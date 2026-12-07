# Shops

Developer notes for working on this part of Ascmearc (moved from CLAUDE.md, #185); the
rules it implements are in spec/07-generation.md. Keep it current with the code, as CLAUDE.md says.

Shops (M27, #145) are data: `data/shops.toml` (`content/shop.rs`: `Shops` with
the currency, the outraged faction, `presence`, the generation `chance`, keeper `names`, the
`[keeper]` template, and the kinds, `ShopDef`: `always` (objects a generated shop lays out
first, a stack each, before its drawn goods: the general store's scrolls of identify, #393),
`never` (objects of a stocked class a generated shop never lays out, read in `Shops::stocks`:
the general store's, the town store's, and the provisioner's elixirs, #568),
`stock`/`buys` by item class (`ItemClassId`, ids
in `data/item_classes.toml`, `docs/dev/objects.md`), `items`, `markup`, `pays`, `generated` (default true; false for a town's own kinds, read in
`ShopOdds::shared`, so the shared odds and a branch without its own `kinds` never draw them:
Cēaptūn's `smithy` and `town_store`, #1248, laid out by its level file; a branch's `kinds` may
still name one); `Shops::price`/`offer` are the one place
prices are made, from `Stack::worth` (`Stack::value` with the magic as the player knows it, below), and that from `Stack::value` (an item worked at an anvil by its `Worked::value`, and a
bill's `same_goods` and `goods` keep it apart, at its worth; docs/dev/special-rooms.md), the value
of what the stack is made of: its parts, a gem
by its size and cut, `docs/dev/objects.md`; `Shops::trades`/`buys` take the stack, so a loose gem,
whose object is worth 0, is traded by its gem; the general store buys gems and no shop stocks
them). Every object has a `value` (required; test fixtures with their own objects need
`value = 0`; fixtures that replace `factions/` but keep the built-in creatures need the
`merchants` and `outraged` factions, and fixtures that replace creatures or objects start from
`ContentFiles::default()` or drop `data/shops.toml`). A shop is a `ShopPlan` in the template
(level files: `[[shop]] kind keeper area post`, an optional `npc` the keeper is, whose
dialogue it then speaks, #1394, and an optional `creature`, the keeper's creature type in place of
the `[keeper]`'s, with its kit, Gimmwīc's deep gnomes, #1434, and an optional `faction` in place
of its type's, a town's folk's, #2197; generated: `mapgen/shop.rs`, last after special
rooms, rooms levels only, from the map stream, by the branch's `ShopOdds`: its own `shops` table
or the shared odds, docs/dev/mapgen.md; each stack after `always` drawn from what the kind
stocks by its loot `frequency`, 100 for what is never loot, `Shops::goods` and
`magic::loot::pick_weighted`, one draw, so spell scrolls come by their spell's difficulty, #397, then made by
`Shops::lay_out` at the item level "Restocking" below gives a level-1 player on the floor,
`Canvas::item_level`) whose keeper is spawned at its post; at
instantiation it becomes a `world::Shop` in `LevelState::shops` (saved, hashed; format 30): the
keeper's actor id, its `exits` (the cells around the floor that could be walked onto or were
doors when the level was made: the door), `unpaid` (what the player owes, counted by goods: an
object, its own parts, and its magic as it was known when taken, `Stack::bill_line`/`billed_as`
(`Magic::same_roll`: identified since or not, it is the same line, still priced as taken), so a gem is owed at its gem's price;
`unpaid_parts` assigns the counts to the last stacks of the same goods; only `pay`, `put_back`,
`outrage`, and `keeper_died` take anything off it, so whatever uses unpaid goods up (eating,
a quest hand-in, rotting away) leaves their price on the bill with no hook of its own; it may
hold more of an object than the pack does; its lines are counts by object, not stacks lying
anywhere, so `Shop::is_valid_for` checks them as such: any count, magic that `Magic::check`s with
nothing `carried`, no food age), and
`ShopStatus` (Open, Outraged, Abandoned), and `warned` (the keeper warned a player short of
gold; cleared with the debt). Rotten food (#195) is worth
nothing: `World::spoilt` (by `rot::stage`) makes `asking_price` and `picked_up_goods` free and
`deal` refuse it (`Deal::spoilt`: "Grimbold sniffs at ... and says: \"Not at any price.\"");
`ShopView::price`/`offer` in perception do the same for look mode, the object screens, and the
sale dialog, while the bill (`Shop::owed`, `PerceptionView::unpaid`) stays priced by object. The
rules are `world/people/shop.rs`: `turned_back` from `player_moves` (a step onto an exit owing
anything: the keeper steps into the way and the step lands one cell back into the shop, priced
as a step; walking out of the door never steals by accident: a player owing more gold than
they carry is turned back once with `people.warns_thief` and the shop `warned`, then a step (not a
run's, which is turned back again) goes through and `shop_step` makes it theft, #2669; the client's `leaving_dialog` asks the theft
question at the door once `ShopView::warned`), `shop_step` (greeting, theft: leaving owing
any other way, such as a wall dug open) from `player_moves`, `picked_up_goods` from `pick_up`,
`ate_goods` from `eat.rs::finish` (food eaten off the shop floor is owed for; unpaid food from
the pack stays owed, and the keeper says so), `trade` (drop and `Action::Sell`) from
`drop_objects`, `pay` (`Action::Pay(None)`, no time; `Action::Pay(Some(dir))`, `pay:W`, pays and
steps out at once),
`shop_provoked` from `World::provoke` (the player attacking a keeper by any means,
`docs/dev/combat.md` "Who minds a blow"; `shop_provoked`, theft in
`shop_step`, and `pay` each make one alignment deed, `docs/dev/alignment.md`), `caught_stealing`
from `world/skills/steal.rs` (a keeper that catches the player stealing, `docs/dev/stealing.md`; a theft
it does not notice takes its purse and leaves the shop open), `keeper_died` from
`creature_dies`, `may_loose` in `shoot.rs` (unpaid goods are not shot or thrown). An outraged
keeper gets the `outraged` faction as its `faction_override`, so the AI and stance need nothing
new. A whole town's shops are outraged by the rite or an attack on one of its folk, and its folk, keepers included (a town level's
`[[shop]]` takes a `faction`, the town's), turn with their faction
(`world/people/town_outrage.rs`, `docs/dev/faith.md` "The rite"). Keepers are NPCs: `budge = "off_post"` (no swapping at the post), one-liners in
`data/dialogue.toml`, and `World::called` names them by their shop ("Grimbold says: ...").
**Magic's worth** (#1709): `Stack::worth` is each one's value as made (parts, then
`Worked::made`, an anvil's grade), then `MagicWorth::add` (`content/magic_worth.rs`,
`data/rules/magic_worth.toml`, optional: without it magic adds nothing): the rarity's percent
always (the rarity shows at once), plus, once identified, each affix's `each` + `per_level` × its
tier's item level, a unique's by its own item level (`Magic::level`, its file's `level`: its
values are set by hand, so a regrade of the tiers never moves its price, #2048) (a curse the player knows of, #1754, makes the magic add nothing: docs/dev/magic-items.md
"Curses"); then `Worked::with_mark` (a maker's mark on top of it all), times the count. It
reads only what the player knows, so a price leaks nothing; `Stack::value` stays the make alone
(what a trader's offer, `wares.rs`, adds its own affix price to, and the tithe's choice).
`Shops::trades` still asks `value > 0`, so magic never makes worthless goods traded. The
craftsperson's patron pays by `worth` too. Tests: `world/people/magic_price_tests.rs`.
Keys and quest letters are worth 0. Generated shops avoid locked rooms and rooms with
something lying in them, and `hide_traps`/`place_loot` leave shop floors alone. A service's price (`world/people/service.rs`) follows `shop::haggling` (the same without a keeper's alignment) unless the
service is `temple = true` (a temple's cure and mending stay flat, Pious aside), and a service paid reports `Use::Deal`
(#1031). The player's `favour` (the modifier of their effective Presence, `Actor::effective_stats`, so what is worn and wielded, status effects, and stat damage count (#2583; a drain lowers the score itself), × `presence` + the Negotiation `Effect::Bargain` (Appraise's until #666), through `Actor::skill_effect` so of Haggling and skill talents count, + what
a good keeper makes of their alignment band, `world/character/alignment.rs::keeper_favour`, at most
`MAX_FAVOUR`) is never shown: presentation reads only prices
(`PerceptionView::shop_at`/`shop_here`, `price_tag`, `unpaid`, `owed_on_leaving`, `sale`,
`own_gold`; look mode, the object screens, and the shop's dialogs in `ui/step_dialogs.rs`).
Tests: `world/people/shop_tests.rs`, on Grimbold's store: the player is put inside by `wish:`
and `goto:` (`in_shop`, shared with `magic_price_tests.rs`), never walked there; a dead keeper
is killed by `world/people/slain.rs`, a training mark is a training stream chosen to give it
(and one chosen not to), and a generated shop is a seed rigged to make one (`rig_level`).

## Restocking

Shops restock as the player gains levels (#1735). The numbers are `data/rules/restock.toml`
(`content/restock.rs`, `RestockRules`, optional: without it nothing restocks and generated stock
is made at item level 1); the rules are `world/people/restock.rs` (its module docs say each step).
`World::restock_shops` is called from `experience.rs::rise_from` and after a level is first
made in `travel.rs` (`travel`, `visit`): every shop of every level in `WorldState::levels` (all
levels made are kept there, so none waits on a visit) catches up from `Shop::stocked` (saved,
hashed, left out while 0, so a level-1 run hashes as before) to the player's level, one
`World::restock` per level, each from its own stream `restock/<level>/<shop index>/<player
level>`. A level made later catches up as it is made, with the bonuses of that moment; a level
lost and regained restocks nothing. Only an open shop restocks (its `stocked` still moves).
The item level is `RestockRules::item_level(player level, danger, bonus)`: `danger` is
`Content::item_level` of a level in no town, 0 in one; `bonus` is `World::restock_bonus(town)`,
derived from the quest records and `WorldState::fund` (never saved): the town file's
`[town.restock]` (`content/town.rs`, `TownRestock`: `quests` in hundredths, `invest = { share,
after }`), and a town's level is `TownDef::levels` (`Content::town_at`). Every id is checked at
load; the Rust names no town or quest. Goods are drawn by `Shops::goods` at that item level: a
base item (an object with a `kind`) only once the item level reaches its own `level`, as loot's
(#2048), so a town's first goods hold no plate; any other good (a potion, a scroll, a wand, a
rod; #2089) in a band read from `data/shops.toml`: from item level + `reach` (2) down to its
class's floor, `floor` percent (50) of the lower of the item level and the highest level of that
class within reach (`Shops::class_floor`: potions top out at 10, so their floor stops at 5; a
class with no levels, food, keeps everything), with the `staples` (healing, greater healing,
antidote, cure disease, identify) drawn at any level within reach. The same holds for a
generated shop's first stock. A restock's `gone` stacks come first from what the shop has
outgrown (a good of a stocked class it no longer draws at the restock's item level), so a town
shop sheds its first goods as the player rises. The wiki's band table is
`xtask/src/wiki/objects.rs::shop_levels`. They are made by
`Shops::lay_out` (`magic::loot::make` of the goods row: magic and an ornament, never another material,
spec/06-content.md). The townsfolk's talk of it
is `[dialogue.economy]` (docs/dev/npcs.md). The wiki's table is `xtask/src/wiki/objects.rs::restock`.
Tests: `world/people/restock_tests.rs`, `content/restock.rs`.
