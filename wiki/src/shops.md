# Shops

Some rooms are shops: a room full of goods, with a shopkeeper standing by the door. A **general
store** sells a bit of everything, and a **specialty shop** sells one kind of thing. Every
shopkeeper has a name, and every shop has a sign: "Ælfric's General Store".

Cēaptūn, the market town of the [Ascmearc](ascmearc.md#the-places), has two shops on its
square:

- Ælfric's General Store sells everything but arms and armour: food for the road, angelica root,
  candles, rope, a pick-axe, potions, scrolls, and cloaks.
- Eadric's Smithy sells weapons, bows and slings, arrows and bolts, armour, helms, shields,
  gloves, and boots. The smith's [anvil](altars-forges-springs.md#forges) stands in its corner.

These two kinds of shop are found only in the town. The table below lists them as the town store
and the smithy.

[Dungeons](dungeons.md) have a shop now and then. About one level in six has one, in a room with
a single door. It is never in the caverns and never in the room you arrive in. Each dungeon has
its own odds, kinds of shop, and keepers (see the table under [Special
rooms](special-rooms.md#by-dungeon)).

## Money

[Gold](objects.md#class-coins) coins (`$`) are the money. Every [object](objects.md#what-an-object-is)
is worth some gold, given in the "Worth" column of the [objects table](objects.md#the-objects).
A gem, or an item set with one, is also worth what the gem is worth (see [Gems](gems.md)). Junk
such as rocks is worth nothing, and nobody buys or sells it. A shop asks at least 1 gold for
each thing it sells, even a piece of wood, which is worth nothing when you sell it. A [magic
item](magic-items.md) is worth more than a plain one (see [Magic items](#magic-items) below).
Prices are the only numbers a shop tells you.

## Buying

Step into a shop and its keeper greets you:

```
Welcome to Ælfric's General Store!
```

Everything in a shop is for sale while its keeper trades with you. [Look
mode](controls-prompts.md#look-mode), and the message when you step onto something, give the price: "a
dagger (for sale, 45 gold)". The better goods are not on the floor: see [Where the goods
are](#where-the-goods-are).

Nothing changes hands until you and the keeper make a deal. To open the trade window, do any of
these:

- walk into the shopkeeper;
- [chat](npcs.md#chatting) with them, and pick **Trade** if they have other things to talk about;
- [pick up](objects.md#picking-up) something for sale. It stays where it lies, and the window opens
  with it marked;
- walk into a glass case. The window opens with what it holds marked.

Opening the window takes no time, and you can close it with `Esc` as often as you like.

## The trade window

Your things are on the left, the shop's goods on the right, each with its price. Above them is the
gold each of you has. Mark what you want to give and what you want to take:

- `←` and `→` go from one side to the other.
- A letter marks a whole stack, or takes the mark off. `Space` does the same for the one with the `>`.
- `+` and `-` mark one more or one less of a stack.
- `Enter` makes the trade.

Gold makes up the difference by itself. The bottom line tells what the marks come to: "You pay 32
gold. Ælfric agrees." If you are short of gold, it says by how much, and there is no deal.

You can trade goods for goods. That is the way to get the worth of something dearer than the
keeper's purse: take goods for it. The keeper also agrees to a deal that is bad for you, and the
bottom line says how much you give away. It does not ask again.

A deal is one step: everything changes hands at once. It takes the time of
[dropping](objects.md#dropping) if you give anything, and of picking up if you take anything. What
you give is for sale from then on. It lies at the keeper's feet, unless it is dear enough for a case
or the keeper's pack.

You cannot [eat](food.md#eating) or drink the shop's goods off its floor: buy them first. What you
drop in a shop is still yours, and you can pick it up again.

## Where the goods are

The dearer a thing is beside the shop's other goods, the safer it is kept:

- The dearest **10 %** are in the keeper's pack. You see them only in the trade window. A shop with
  five goods or fewer keeps none there.
- The next **25 %** lie in locked glass cases (`⊓`), one thing or stack in each. Look mode tells
  what is in a case and for how much. When no case is empty, the thing
  lies on the floor.
- The rest lie on the floor.

The trade window lists them all together. Whatever you buy is handed to you.

In dungeons a shop has one case for every 12 cells of its floor, at most four, so the smallest have
none.

A [kick](doors.md#kicking-a-door-open) always breaks a case. So does digging through it, or an
explosion. If you did it, you have robbed the shop: the keeper shouts "You will pay for that!" and
turns on you, and the town with them (see [Theft](#theft)). What was in the case is then free to take.

## Selling

A shop pays only part of what a thing is worth, and always less than it asks for it. It pays from
the keeper's purse. Some things never show in the window: what a
[quest](quests.md#nothing-takes-a-quests-item) asks for, a [cursed](magic-items.md) thing you
wear, and what is worth nothing.

Each shop [buys certain kinds of things](#prices). Its keeper takes other things too, for less.
Those have a `*` after the price, and a line under the lists says so. How much less depends on the
keeper's mood:

- Usually they pay **50 % less** than a shop of theirs would for its own kind of goods.
- If you talk them round, they pay only **33 % less**.

You try to talk them round once, by yourself, when you first open the window. It is a
[check](diseases.md#checks): 2d12 + your [Presence](stats.md#stat-presence) modifier + 1 for
every 5 points of your [Negotiation](skills.md#skill-negotiation) skill up to 100 (and 1 for every 10
beyond), against 24. You are told how it went:
"Ælfric is in a mood to deal." or "Ælfric drives a hard bargain today." That holds until the shop
gets [new goods](#new-goods), when you gain a level. Opening the window again does not roll again.

An item worked at an [anvil](altars-forges-springs.md#forges) is worth more for each
improvement, and half as much while it is damaged. So is
[Fine or better ammunition](ammunition.md#fine-marvellous-and-masterwork-ammunition), each arrow.

Rotten food is worth nothing (see [Food](food.md#food-spoils)). A keeper sniffs at it and will
not buy it at any price. Food that rots on a shop's floor is no longer for sale.

### What a keeper can pay

A keeper buys with the gold in their own purse. How much that is depends on the trade: a smith or
a gem dealer has more than a provisioner. Each time you gain a [level](experience.md#when-you-level-up),
every purse is filled up to the amount for your new level. A purse that already holds more, from
what you have spent there, keeps it. A purse you have emptied, by selling or by
[stealing](skill-uses.md#stealing), holds only what you spend there until your next level.

The table gives the gold in a full purse at some of your levels. It grows by the same amount at
every level.

{{#include generated/shop-purses.md}}

### What a deal counts for

Buying for gold is a deed that moves your [alignment](alignment.md#what-moves-you) and that some
[gods](piety.md#what-pleases-your-god) notice, and dealing trains [Negotiation](skills.md#skill-negotiation).
Both go by the worth of what you get in the deal, goods at the keeper's price and gold together:

- **100 gold or more** counts whole: a purchase is worth what the tables of deeds say, and the deal
  trains you once.
- **Less** counts for its share. A purchase of 50 gold is worth half.

What falls short of a whole point is kept for your next purchase in the same shop, and what falls
short of 100 gold for the training for your next deal there. Buying arrows one at a time comes to
the same as buying them for the same gold at once.

## Prices

Each kind of shop asks a share above an object's worth, and pays a share of the worth for what
it buys. Several things move prices:

- Your [Presence](stats.md#stat-presence) moves prices in your favour, or against you if it is
  low. It counts as it is right now: what you wear or wield raises it, and so does feeling
  [Imposing](status-list.md#status-imposing); [stat damage](diseases.md#stat-damage) and being
  [Ashen](status-list.md#status-ashen) lower it.
- The [Negotiation](skills.md#skill-negotiation) skill, if you are trained in it, makes you pay
  less and get offered more.
- Shopkeepers are good folk, so your [alignment](alignment.md) moves their prices too. A saint
  pays a little less, an evil character more.
- A [merchant](class-merchant.md)'s [Haggler](class-merchant.md#talent-haggler) is the one [class
  ability](classes.md#levels) that changes prices.

None of this is ever shown as a number. You see only the prices. Shops sell and buy by [item
class](objects.md#item-classes):

{{#include generated/shops.md}}

## New goods

Every time you gain a [level](experience.md#when-you-level-up), every shop gets some new goods.
A few things leave its floor and new ones are laid out in their place. A shop keeps its kind: a
smithy still sells arms and armour. The general store's scrolls of identify never leave, and
come back if you have bought them all.

The new goods are a little better each time, on average. Their magic is made like
[loot](magic-items.md#finding-them)'s, at an item level that climbs slowly with your level, so
stronger [magic items](magic-items.md) turn up more often. Shop goods are always of their usual
material. A shop on a dangerous floor of a [dungeon](dungeons.md) has better goods from the
start, and its new goods are better too.

A shop sells a kind of weapon, armour, or jewellery only once its goods' item level reaches that
item's own level, the same as loot: an armourer has no plate armour (item level 7) until then,
and no full plate (item level 20).

[Potions](potions.md), [scrolls](scrolls.md), [wands, and rods](wands-and-rods.md) follow the
item level too, in a band. A shop sells one from two item levels below its own level, a little
earlier than you find it as loot. As the item level climbs, the weakest leave the shelves. A
thing is no longer laid out once its level is below half the item level. The strongest potion is
level 10, though, so for potions the line stops at half of 10, level 5, and the same goes for
each kind of good with its own strongest. Food, candles, and rope are always sold. Potions of
healing, the cures, and scrolls of identify are sold at every item level, so you can always buy
them.

The table gives the levels of the goods a general store lays out, by its item level. Each
thing's level is in its own table ("Found from" for potions and scrolls, "Item level" for wands and
rods).

{{#include generated/shop-levels.md}}

When a shop gets new goods, the things it no longer lays out are the first to leave.

It does not matter where you are when you gain the level. A shop in a town you are far from gets
its new goods at once, the same as if you were standing in it. A level you lose and gain again
brings nothing new. A shop whose keeper is angry or dead gets nothing.

Some towns' shops get better goods as their trade picks up:

- In Cēaptūn, once the fire drake is dead and the mines are open again
  ([Fire in the deep](quests.md#who-gives-quests)).
- In Cēaptūn and in [Gimmwīc](ascmearc.md#gimmwīc), once Factor Wulfrun's letter has reached the
  deep gnomes (A letter for the deep).
- In Cēaptūn, the more gold a merchant has [invested](#investing) with Factor Wulfrun. Once the letter
  has reached the deep gnomes, half of that counts in Gimmwīc too.

The game never shows these numbers. Listen to the townsfolk instead: they grumble about hard
times, and talk of better times once trade picks up, and sometimes say why.

{{#include generated/restock.md}}

## Investing

Factor Wulfrun, in her office in Cēaptūn, puts a [merchant](class-merchant.md#invest)'s gold to
work. She deals with no one else. It works like a fund.
[Talk](npcs.md#chatting) to her and she tells you what your stake is worth, to the coin. Then
pick a topic:

- **Invest 100 gold**, **Invest 1000 gold**, or **Invest all your gold**: she keeps 2 % as a fee
  (rounded up to a whole coin), and the rest goes into your stake.
- **Withdraw 100 gold**, **Withdraw 1000 gold**, or **Withdraw everything**: she keeps 2 % of
  what you take out, and you get the rest. Gold that would leave you
  [overloaded](burden.md) is set down at your feet.

Each takes as long as a chat. Every game week (seven days, counted from the start of the
calendar), wherever you are, the stake goes up or down by a random return: 0.10 % plus a roll of
4d201−404 hundredths of a percent, so anything from −3.9 % to +4.1 %, mostly within about 1.2 %
either way. Weeks spent resting or travelling count just the same. Over a 360-day year that comes
to **about 5 % a year on average**, but about three years in ten lose money.

The more Cēaptūn owes you, the better your stake does. Every [quest](quests.md) you have
completed for one of Cēaptūn's people adds 0.01 % to every week's return (each quest once).
Completing Wulfrun's Fire in the deep, which slays the fire drake and lets the town dig in its
mines again, adds 0.06 % more. With all of Cēaptūn's fourteen quests done the stake grows by
about 16 % a year, and only about one year in thirty loses.

If Wulfrun dies, your stake dies with her.

## Theft

If you are trained in [Steal](skills.md#skill-steal), choose **[Steal](abilities.md#ability-steal)** in
your [abilities menu](abilities.md) and a direction. In a shop you can take, from the easiest to the
hardest:

- **a thing on the floor** beside you. You take the top thing there, the whole stack.
- **a thing in a [glass case](#where-the-goods-are)** beside you. You must also pick its lock, so you
  need [Open lock](skills.md#skill-open-lock) too. Picking the lock with
  [Pick lock](abilities.md#ability-pick-lock) does the same. The case stays whole.
- **what the shopkeeper carries.** Their purse goes first. After that you get a thing at random,
  perhaps one of the shop's dearest goods. Without a purse they cannot pay for what you sell.

A shopkeeper who does not see you notices nothing. One who sees you may notice, just as anyone may
[notice someone hiding](skill-uses.md#being-noticed). They roll 2d12 plus their
[Willpower](stats.md#stat-willpower) [modifier](stats.md#modifiers) and their Notice. Your
[Dexterity](stats.md#stat-dexterity), your [Stealth](skills.md#skill-stealth), the distance, and the
light all make you harder or easier to notice, and so does what you steal.

{{#include generated/shop-theft.md}}

**You still have to get out.** Stolen goods are marked in your pack: "a dagger (stolen from
Orvald)". While you carry them in that shop, every step is another chance to be caught. The nearer
the shopkeeper, the greater the chance. If you leave unseen the goods are yours, but the shopkeeper
remembers them: come back with them and every step is a risk again. Offer them to that shopkeeper
in a [trade](#the-trade-window) and you are caught at once. Other shopkeepers buy them like anything
else.

**If you are caught**, the shopkeeper shouts "Stop, thief!", turns
[hostile](creatures.md#factions), and comes after you, and the whole town turns on you for good. In a
dungeon, other shopkeepers who see you turn too. The same happens if you break a glass case ("You
will pay for that!"). Attacking a shopkeeper turns them, and their town, too. An angry shopkeeper trades no
more, and is far too strong for you (see [Fighting a shopkeeper](#fighting-a-shopkeeper)).

## Fighting a shopkeeper

Do not. A [shopkeeper](creatures.md#creature-shopkeeper) is stronger than anything else you should
meet at your level. Only a very strong character who comes well prepared has a chance.

- **They keep up with you.** Their level is twice the highest you have reached (at least 18), at
  once and wherever they are. A keeper you met long ago is as strong as one you meet today. Losing a
  level does not weaken them. A level gives them what it gives
  [any creature that rises](experience.md#how-creatures-rise), and they have a
  [calling](creature-bodies.md#callings) of their own, the shopkeeper's: they grow better with spear
  and shield, and learn new [talents](talents.md).
- **Their arms get better.** Trade is good, and they spend it on steel, then
  [mithril](materials.md), then adamantium.
- **They are quick.** They act [faster](turns.md#speed) than you and [heal](healing.md) fast.
  Running in the open does not save you.
- **They hurl daggers** up to 20 cells, so you gain nothing by shooting from afar or from across
  water.
- **Nothing holds or turns them.** They never sleep, panic, or turn to stone, are never slowed,
  stunned, webbed, or held, and never take another shape. You cannot charm them, push them, or [teleport](magic.md#teleports) them away.
- **They always know where you are** on their level, unseen or not, and open the doors in their way.

They stay in their own town or on their own level: they never follow you on stairs, nor past the
town's edge. That is how you get away. They do not forget.

This is the human shopkeeper's strength with those arms. The other shopkeepers come close to it.

{{#include generated/keeper-growth.md}}

Every shopkeeper carries the same arms:

{{#include generated/keeper-arms.md}}

## A dead shopkeeper

When a shopkeeper dies, the shop is abandoned. What lies on its floor is free for the taking. The
keeper drops their purse and the goods they kept in their pack, and the arms they
wore: steel ones from your level 12, mithril from 25, and adamantium from 40 (the table above). The glass cases stay locked: pick
their locks or break them for what they hold.

## Magic items

Magic makes an item worth more, so shops ask more for it and pay more for it. A keeper knows
only what you know:

- An item's [rarity](magic-items.md#rarity) shows at once, so a magic or rare item is worth a
  share more than the plain item, identified or not.
- Each affix adds gold once the item is [identified](magic-items.md#unidentified-items). The
  higher the item level its tier is found from, the more it adds. A
  [unique item](magic-items.md#unique-items)'s affixes are priced by the unique's own item level
  instead, whatever their tiers.

Identifying an item before you sell it gets you a better offer.

The share is added first, then the affixes' gold, then a [maker's mark](class-craftsperson.md#makers-mark)'s half again on top. A dagger is worth 30 gold. As a magic item it is
worth 45 unidentified, and 45 + 60 = 105 once you know it is Sharp with its first tier.

The first table gives the share by rarity. The second gives the gold each identified affix adds,
by the item level its tier is found from ([Prefixes and suffixes](affixes.md) lists each
affix's tiers), or by a unique's own item level. Not every level has a row: each level adds the
same gold, so a level between two rows is worth in between.

{{#include generated/magic-worth.md}}

See also: [People and talk](npcs.md), [Objects and your pack](objects.md), and
[the merchant](class-merchant.md).
