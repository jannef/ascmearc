# Using your skills

Some [skills](skills.md) do more than add to a roll: they let you do something. This page explains those
uses: staying unnoticed, stealing, feinting, threatening, treating wounds and
poison, making arrows, whittling a better bow, foraging for food, looking things over, and marking a foe. Music's songs are on
[Songs](abilities.md#songs), and taming a beast with Handle animal on [Companions](companions.md#taming). Most are used from the
[abilities menu](abilities.md) (`a`); a feint comes with your attacks. Where a section says "the benefits table", it means the table under
[What skills give](skill-benefits.md).

## Being noticed

A [creature](creatures.md) sees you only once it has **noticed** you. Every time it looks
around (each of its actions, every turn), it makes a check for each foe it could see that it has
not noticed yet. The same rule works for everyone: a creature looks for its other foes, and for
your allies, exactly as it looks for you.

The watcher rolls 2d12, adds its [Willpower](stats.md#stat-willpower) [modifier](stats.md#modifiers) and
what its [Spot](skills.md#skill-spot) gives, and notices you if the total reaches a small base number plus your
**passive**. No roll is sure either way: only the numbers decide. Your passive adds up:

- your [Dexterity](stats.md#stat-dexterity) modifier and your **Hide**: what your
  [Stealth](skills.md#skill-stealth) gives (the benefits table);
- **distance**: nothing at 3 cells, less up close, more farther off;
- **the light on your cell**, from every light but your own, as the watcher's
  [eyes](vision.md#the-four-types) take it: a little help in the dark, more and more against you the
  brighter it is;
- **your own light**: a [lantern](lantern.md), a torch, a glowing thing, a spell's glow makes you a
  **beacon**. It takes points off, and while you give off light you get neither the dark's help nor
  the distance's;
- **a busy watcher**: one that has seen another foe it noticed in the last few turns is easier to
  creep past;
- **stillness**: if your last action was a wait (`s`, and every turn of searching `S` or
  [resting](resting.md) `b`), you are harder to notice; the thief's
  [Lurk](class-thief.md#talent-lurk) adds more.

{{#include generated/noticing.md}}

Untrained, you are seen almost at once: the base is low, so it takes Stealth to hide. A creature
that fails the check does not see you this time, and looks again at its next action. Once it has
noticed you it keeps you in mind while it sees you, and forgets you some turns after it last saw
you.

It notices you with no check when you attack it, or attack anyone while it can see you. Being
hurt by anything else (a [trap](traps.md), a third foe) reveals no one. While it has not noticed
you, it is unaware of you: your blow at it is a [sneak attack](sneak-attacks.md#unaware).

Nothing tells you whether a creature has noticed you, unless you have
[Stalker's eye](class-ranger.md#talent-stalkers-eye). Each look you stay unnoticed by trains your
Stealth.

**You notice creatures the same way.** Every turn you look at each foe on a cell you see, and roll
2d12 plus your Willpower modifier and what your Spot gives against the same base number plus its
passive. Until you notice a foe it is not shown on the map at all (see
[When you see a cell](sight.md#when-you-see-a-cell)). Each creature you notice by this check trains
your Spot. The last table below shows a creature creeping up on you.

Most creatures are untrained, and you see them as soon as they are in view. A few are sneaky. Barrow
spiders creep up on you, and so do quicklings, darklings, and meenlocks. Cats and panthers are as
sneaky, but they are wild animals: they leave you alone, and you notice them at once. The
drow stalker and the drow assassin are the best at it, and the invisible stalker's steps are soft
as well. In a lit room the sneakiest reach your side unnoticed about half the time, or more. In a
dark room, a [lantern](lantern.md) of your own is your watchman: it lights them up as they come.
The two drow also have a sharp eye for anyone creeping up on them. Each creature's numbers are in
[Creature numbers](creature-numbers.md#surprise).

> **Example: a thief creeps up on a goblin.** A thief with Dexterity 12 and Stealth 17 stands
> beside a goblin in the dark. Their passive is +1 for Dexterity, +12 for Stealth, −4 for being
> beside it, and +2 for the dark: +11. The goblin, with Willpower 8 (a −1 modifier), must roll
> 4 + 11 + 1 = 16 or more on 2d12: 45 of the 144 rolls, so it notices them **31.2%** of the
> time, at each of its looks.

### Hide, Quiet, Notice, Listen

Four numbers decide the noticing and hearing checks. Each is a flat bonus to one side of one roll:

| Number | Whose side | Made of |
|---|---|---|
| **Hide** | yours, when someone tries to notice you | what [Stealth](skills.md#skill-stealth) gives, plus [Shadow-wise](talents-exploring.md#talent-shadow-wise) (+2) and [Skulk](class-thief.md#talent-skulk) (+2) |
| **Quiet** | yours, when someone tries to hear your steps or the doors you open and close | what Stealth gives, plus [Light step](talents-body.md#talent-light-step) (+2), [Skulk](class-thief.md#talent-skulk) (+2), and [Silent tread](class-thief.md#talent-silent-tread) (+4), minus [Heavy-footed](horoscope.md#talent-heavy-footed) (−2) |
| **Notice** | yours, when you try to notice someone | what [Spot](skills.md#skill-spot) gives, plus [Sharp-eyed](talents-exploring.md#talent-sharp-eyed), [Tracker](class-ranger.md#talent-tracker), and the profane gift [Many-eyed](profane-gifts.md#talent-many-eyed) (+2 each) |
| **Listen** | yours, when you try to hear a sound | what [Listen](skills.md#skill-listen) gives, your ears, plus [Keen ears](talents-exploring.md#talent-keen-ears), Tracker, and the profane gift [Predator's senses](profane-gifts.md#talent-predators-senses) (+2 each) |

A talent named for one sense moves only that sense: a sight talent changes Hide or Notice, a
hearing talent Quiet or Listen. Tracker is a hunter's whole set of senses, so it gives both.
Creatures have no talents: their numbers are their skills and their ears.
Silent tread's +4 counts only while you are burdened: unburdened, your steps make no sound at all.

## Stealing

If you are trained in **[Steal](skills.md#skill-steal)** ([thieves](class-thief.md) are), **[Steal](abilities.md#ability-steal)** is in your [abilities menu](abilities.md). Choose it, then a
direction, and you try to lift something from whoever stands there. You can steal only from someone
you see who is not hostile to you: a peaceful villager, a shopkeeper, a [creature](creatures.md) that leaves you
alone. It takes a turn whatever happens.

Whether you go unnoticed is a contest with the same dice on both sides. You roll 2d12 plus your
[Dexterity](stats.md#stat-dexterity) [modifier](stats.md#modifiers) plus what your [Steal](skills.md#skill-steal) skill gives (the benefits table). Your victim rolls 2d12 plus
their [Willpower](stats.md#stat-willpower) modifier. A tie is yours.
Only the difference between the two sides matters, your **edge**:

{{#include generated/stealing.md}}

- **Unnoticed**: you take one stack of what they carry in their pack, all of it. If they carry
  gold coins, your fingers find the purse first, every coin of it. Otherwise you take one thing at
  random: you never see what someone carries in their pack, so you do not choose. What they wear or hold in their hands stays where it is. If their pack is empty, you
  come away empty-handed ("You find nothing to take from the gardener."), and they notice nothing
  all the same.
- **Caught**: they turn on you and come after you, for good ("The kobold catches you stealing and
  turns on you!"). A shopkeeper who catches you is as outraged as a robbed one. The [shop](shops.md) trades no
  more, and whatever you had not paid for counts as stolen (see [Shops](shops.md)).

Stealing from a shopkeeper takes from their purse, never from the [shop](shops.md) floor. What lies in a [shop](shops.md) is for
sale, and taking it out without paying is theft by the shop's own rules. A shopkeeper whose purse
you lifted unnoticed still trades with you, but cannot pay for what you sell.

You may try as often as you like. Someone who caught you stays angry, and that is the price.

## Feinting

If you are trained in **[Bluff](skills.md#skill-bluff)**, you feint as you fight. Every time you
attack a foe in melee, you also make a false move at it. It costs no time and needs no key. It
comes with any blow: a weapon at any reach, bare hands, a kick, or a shield bash. Two weapons or
a flurry still feint only once an attack. Shots, throws, and spells never feint.

The feint is made after your blows, hit or miss, at the [creature](creatures.md) you attacked.
It must be hostile to you and have a [mind](creature-bodies.md#minds-and-eyes) to fool. The
mindless undead, constructs, vermin, and animated things are never fooled, and nothing is said.

You roll 2d12, plus what your Bluff adds (the benefits table), plus
[Practised feint](class-bard.md#talent-practised-feint) if you have it. You need the base
below plus the foe's [Willpower](stats.md#stat-willpower) [modifier](stats.md#modifiers).

- If you make it: "The kobold falls for it." It is [Staggered](status-list.md#status-staggered):
  its next action takes half again as long. Nothing else: it is not caught off guard, and your
  next blow is no surer.
- Otherwise nothing happens, and nothing is said.

There are no sure rolls: a foe whose Willpower puts it out of reach is never fooled. Most feints
fail. A freshly trained liar fools a weak-willed foe once in fifty attacks; a practised one with
high Bluff fools the middle of the creatures about once in seven.

{{#include generated/feinting.md}}

One feint in ten trains Bluff, whatever comes of it. The [bard](class-bard.md) gets
Practised feint at level 6, the [thief](class-thief.md) at level 12. There is no talking your way out of being
[caught stealing](#stealing). A lie is for the fight, or for getting past a party on the road
before it comes to a fight ([Talk your way past](encounters.md#talking-past)). Bluff also lets you
[throw your voice](hearing.md#throwing-your-voice) to lure creatures away.

## Intimidating

If you are trained in **[Intimidate](skills.md#skill-intimidate)**, **[Intimidate](abilities.md#ability-intimidate)** is in your [abilities menu](abilities.md). Choose it, then a place
you see (with the [aiming](controls-prompts.md#aiming) cursor), and you threaten whoever stands there. It must be a [creature](creatures.md)
hostile to you, within reach, with a heart that can quail. Creatures with no [mind](creature-bodies.md#minds-and-eyes) (the
mindless undead, constructs, vermin, and animated things) do not count. Otherwise the threat is refused and takes no time. A threat
takes a turn and is spoken aloud: those around you [hear](hearing.md) a voice.

It is the [War cry](abilities.md#ability-war-cry)'s check, at one foe. If the foe hears you and sees you, it rolls 2d12 plus its
[Willpower](stats.md#stat-willpower) [modifier](stats.md#modifiers) against the difficulty below, plus your [Strength](stats.md#stat-strength) modifier, plus what your
Intimidate adds (the benefits table). If it falls short, it is [frightened](status-list.md#status-frightened) and runs from you, a few
moments per degree. How many degrees depends on your skill: a little Intimidate frightens a foe for
a moment, a great deal frightens it as long as a war cry does. A foe that does not hear or see you
pays you no heed, and the turn is spent all the same.

{{#include generated/intimidating.md}}

You may threaten as often as you like. Every threat trains Intimidate, whatever comes of it.

## Treating yourself

If you are trained in **[Heal](skills.md#skill-heal)** ([priests](class-priest.md), [witches](class-witch.md), [druids](class-druid.md), and [paladins](class-paladin.md) are), **[Heal](abilities.md#ability-heal)** is in your
[abilities menu](abilities.md), under Skills. It treats your **[bleeding](status-effects.md#bleeding)**, your **[poison](status-effects.md#poisoned)**, and a **[disease](diseases.md#how-a-disease-goes)** that shows. A
disease you have caught but that has not shown yet is unknown to you, so you cannot treat it.

It treats an [ally](allies.md) of yours standing beside you the same way, from the start: you know your own
allies' hurts, and they are listed after yours ("Your wolf's bleeding"). With nothing to treat, it
is greyed out: "nothing to treat". With more than one thing, it asks which. "Sickness" is a
[disease](diseases.md#how-a-disease-goes) you cannot name yet.

The try uses your [Intelligence](stats.md#stat-intelligence) and your skill. The difficulty depends on the patient's ailment.
Every try takes about a quarter of a minute, whatever comes of it, and makes no noise.

A try is a check (see [Diseases](diseases.md#checks)): 2d12 plus your [Intelligence](stats.md#stat-intelligence) [modifier](stats.md#modifiers) plus what your [Heal](skills.md#skill-heal) skill
gives (the benefits table), against the difficulty below.

- **[Bleeding](status-effects.md#bleeding)**: the difficulty is 6 plus 2 for each degree of [bleeding](status-effects.md#bleeding). If you make it, you bind the
  wound and the bleeding stops ("You bind the wound."). If you fail: "The blood still runs." You
  may try again at once, as often as you like.
- **[Poison](status-effects.md#poisoned)**: the difficulty is 8 plus 1 for each degree. If you make it, you draw out some of the
  poison and it is a degree weaker ("You draw out some of the poison."). If you fail: "The poison
  will not come out." You may try again at once, as often as you like.
- **A [disease](diseases.md#how-a-disease-goes)**: the difficulty is the [disease](diseases.md#how-a-disease-goes)'s own. If you make it, you ease it ("You ease the filth
  fever somewhat."). It counts as one of the checks in a row that shake the disease off, but never
  the last one, so treating never cures it by itself. A [disease](diseases.md#how-a-disease-goes) that never goes away by itself, or
  one a single won check from going, instead takes a full interval from your try before it next
  gets worse. If you fail: "You can do no more for the filth fever." You may try again at once.

{{#include generated/heal-targets.md}}

## Professions

[Alchemy](skills.md#skill-alchemy), [Metalcraft](skills.md#skill-metalcraft), and
[Woodcraft](skills.md#skill-woodcraft) are **professions**: crafts with a list of **recipes**, the
things you can make or do with them. Each has one row in the
[abilities menu](abilities.md#the-abilities-menu), in the skill's place among the Skills:
**[Alchemy…](abilities.md#ability-alchemy)**, **[Metalcraft…](abilities.md#ability-metalcraft)**,
and **[Woodcraft…](abilities.md#ability-woodcraft)**. The row opens the profession's list.
Alchemy's recipes are potions, brewed from herbs by those trained in it (see
[Brewing potions](recipes-alchemy.md)).

You know a recipe by your skill, not by learning it. Every recipe needs its skill: if you are not
trained in it, you have no list and can make none of its recipes. Among them:

- Metalcraft: **Temper**, a metal weapon or armour made finer at an anvil (see
  [Forges](altars-forges-springs.md#forges)).
- Woodcraft: **Arrows** and **Crossbow bolts** for your bow or crossbow (see
  [Fletching](#fletching)), **Sling stones** (see
  [Making things by hand](handcraft.md#batches-arrowheads-arrows-and-stones)), and **Whittle**, a wooden weapon
  made finer with a knife (see [Whittling](#whittling)).

Those trained in Metalcraft also forge weapons at an anvil from metal stock, and those trained in
Woodcraft make knives, spears, clubs, staves, armour, and clothes by hand from wood, bone, flint,
and hides (see
[Crafting](crafting.md)).

[Jewelcraft](skills.md#skill-jewelcraft) is a profession too, but only for those trained in it:
its row, **[Jewelcraft…](abilities.md#ability-jewelcraft)**, holds **Cut**, which cuts a loose gem
(see [Gem cutting](gem-cutting.md)), **Set**, which sets a cut gem in an item (see
[Setting a gem](gem-cutting.md#setting-a-gem)), and rings and amulets (see
[Making jewellery](jewellery.md)).

Each row says what the recipe takes, such as "a metal weapon or armour, an anvil, about 10
minutes". A recipe you cannot make now is greyed out with the reason: "no anvil beside you", "no
knife", "no bow ready". Choose a recipe by its letter, or move to it and press Enter.

## Fletching

Making arrows and bolts needs [Woodcraft](skills.md#skill-woodcraft). **Arrows** and **Crossbow
bolts** are recipes on the [Woodcraft…](abilities.md#ability-woodcraft) list (see [Professions](#professions)). You need:

- a knife, in your [pack](objects.md#your-pack) or wielded. A dagger or a stiletto will do, or
  anything else of the [Daggers and knives](weapon-skills.md#weapon-skill-daggers) skill; a short
  sword will not.
- a bow [ready](ranged.md#getting-ready) for arrows, a crossbow for bolts.
- a billet of wood for the shafts, unless you are in a forest, a dense forest, or a swamp, where
  you cut them from the trees.
- a head for each arrow, if you want them to last (below).

Without them the list greys the recipe out: "no knife", "no bow ready", "no wood to hand".

You choose the head first:

- **[Arrowheads](handcraft.md#batches-arrowheads-arrows-and-stones)** a smith has forged: one for
  each arrow, and the arrow takes the arrowhead's metal.
- **A bone shard or a block of flint** (or obsidian, horn, ivory, and the like): one heads a whole
  batch, and the arrows take its material. Flint-headed arrows strike as flint does.
- **None**: a sharpened shaft. These [brittle arrows](ammunition.md) fly, but break on any hit.

Arrows of different heads and woods are different goods: they do not stack together.

A batch takes ten minutes. Something coming into view, or anything else that would wake you from
a [rest](resting.md#how-resting-works), stops the work: the time is spent, and nothing else. A
batch that runs its full time rolls a check on your [Dexterity](stats.md), helped by your
Woodcraft, and the result decides how much of the count you get and how well it is made: a good
enough check makes the whole batch Fine, Marvellous, or Masterwork (see
[Ammunition](ammunition.md#fine-marvellous-and-masterwork-ammunition)). If you are trained in
Woodcraft, it earns a training mark for every finished batch. Fletch as often as you like.

A [ranger](class-ranger.md)'s [Fletcher](class-ranger.md#talent-fletcher) makes this far quicker and
surer, and rangers start with a knife. But even a ranger's arrows need heads not to be brittle.

{{#include generated/fletching.md}}

## Whittling

With a knife carried, those trained in [Woodcraft](skills.md#skill-woodcraft) can improve a wooden
weapon the way an [anvil](altars-forges-springs.md#forges) improves a metal one.
**Whittle** is a recipe on the [Woodcraft…](abilities.md#ability-woodcraft) list, beside
the arrows (see [Professions](#professions)). It is greyed out with "no knife" if you have none.

Choose a weapon, a missile weapon, or a shield whose main part is wood: bows, crossbows, staves,
clubs. An attempt takes ten minutes. Something coming into view stops it; then the item is
untouched and the attempt does not count.

The rules are those of [tempering](altars-forges-springs.md#forges), item for item:

- A successful attempt gives one improvement (Fine, Marvellous, Masterwork) in something the item
  has.
- A failed one damages it and takes all its improvements away.
- A damaged item is mended or destroyed.
- Every attempt is harder than the last, for the item's whole life. So one item has one state,
  however it was worked.

The check is 2d12 plus your [Dexterity](stats.md) modifier, what Woodcraft gives (its
[craft points](crafting.md#which-skill-makes-what): +8 at 100 and +12 at 200), and what talents
add to Dexterity checks, against 13 plus 2 for every attempt ever made on the item, plus the
[work](crafting.md#which-skill-makes-what) of the item's wood (wood −1, hardwood 0, ironwood +3).
The odds are those of the [forge table](altars-forges-springs.md#forges), one better for plain
wood. If you are trained in Woodcraft, it earns a training mark for every finished attempt.

## Foraging

If you are trained in **[Survival](skills.md#skill-survival)** ([berserkers](class-berserker.md), [druids](class-druid.md), [rangers](class-ranger.md), and [lizardfolk](races.md#race-lizardfolk) are), **[Forage](abilities.md#ability-forage)** is in your
[abilities menu](abilities.md). Choose it, and you spend a while searching the land around you for something to
eat.

You can forage only in the wild: on the [overworld](overworld.md), on open land, in woods, on the hills, or in the
marshes, or on the [land](overworld.md#local-areas) of such a cell. On foot you forage the land
you stand on: near a border it may be the neighbouring land, and beside a road it is the land
around the road. You cannot forage on a road on the overworld, in water or on ice, in a town, or
in a [dungeon](dungeons.md). There the menu greys
Forage out ("not usable here").

A forage takes ten minutes. Something coming into view, or anything else that would wake you from
a [rest](resting.md#how-resting-works), stops it, and a forage cut short finds nothing. One that runs its full time finds food
with the land's chance below, plus what your [Survival](skills.md#skill-survival) gives (the benefits table: up to 30 more). Then
one of the land's finds is picked by the shares shown, and you gather a few of it, fresh, into your
pack ("You gather 2 handfuls of berries."). Otherwise: "You find nothing worth eating." Either way,
your [Survival](skills.md#skill-survival) may earn a training mark.

If you are also trained in **[Herbalism](skills.md#skill-herbalism)**, a forage that finds something may find a herb
besides: one of the land's herbs below, picked by the shares shown ("Your eye for herbs finds an
angelica root besides."). The chance is 25 % at 0, 60 % at 100, and 80 % at 200. Land with no herbs
gives none. A forage trains Herbalism one time in four, whatever it finds.

{{#include generated/foraging.md}}

What you find is ordinary [food](food.md) (see [Hunger](hunger.md)). Berries and mushrooms spoil within days, hazelnuts
keep for months, and an angelica root cures [diseases](diseases.md#how-a-disease-goes). Foraging
never runs out: forage as often as you like, in the same spot too.

## Looking things over

Once your **[Appraise](skills.md#skill-appraise)** is 50 or more, **[Merchant's eye](abilities.md#ability-merchants-eye)** is in your
[abilities menu](abilities.md). Items of Appraisal count toward the 50. Choose it, then
something you carry, and you look it over: it is [identified](magic-items.md#unidentified-items) just as a
[scroll of identify](scrolls.md#scroll-of-identify) would identify it. A [scroll](scrolls.md#unknown-scrolls) or a [wand](wands-and-rods.md#wands) of a kind
you did not know shows that kind by name from then on, and a wand's charges are known.

A look takes as long as reading a scroll. It costs no mana, needs no roll, and you can look as
often as you like. A thing you already know is refused, and no time passes. Each thing you learn
this way may train your [Intelligence](stats.md#stat-intelligence), as a scroll of identify does.

Few start with Appraise: [merchants](class-merchant.md) always do, and learn it a quarter faster
([Haggler](class-merchant.md#talent-haggler)); [bards](class-bard.md) sometimes do. Anyone can
train it.

## Marking a foe

Once your **[Survival](skills.md#skill-survival)** is high enough (the table below), **[Mark](abilities.md#ability-mark)** is in your
[abilities menu](abilities.md). Choose it, then a creature you see (with the [aiming](controls-prompts.md#aiming) cursor), and you
single it out for the hunt. It must be a [creature](creatures.md) hostile to you and not marked already;
otherwise the mark is refused and takes no time. Marking takes up to a turn: less as your
Survival grows. Every mark trains Survival.

A marked creature shows as *marked* in [look mode](controls-prompts.md#look-mode). Your attacks at it, blows, shots, and
throws alike, get a bonus to hit and to damage, larger as your Survival grows. Once your
**[Handle animal](skills.md#skill-handle-animal)** is high enough, every [ally](allies.md) of yours gets the same bonus against your
marks: your [companion](companions.md), summoned creatures, tamed beasts, and familiars.

You can hold only a few marks at once. Marking another when you hold all you can ends your
oldest mark. A mark also ends when its creature dies or when you leave the level.

{{#include generated/marking.md}}

**Fēolaga**, a [unique](magic-items.md#unique-items) bow, marks for you: a hostile creature its arrow
hits is marked at once, by the same rules, taking no time, even if your Survival is too low to
mark. While you wield it you can hold more marks (its row in the uniques table says how many).
Below the table's first Survival, a mark it makes gives the first row's bonus.

See also: [Abilities](abilities.md), [Skills](skills.md), and [Crafting](crafting.md).
