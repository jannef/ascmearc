# Altars, forges, and springs

Three kinds of [special room](special-rooms.md) hold something you can use. An altar answers
prayers, for good or ill. A forge's anvil lets you temper metal arms and armour. A healing
spring can be drunk from as often as you like. The forge and the spring are used by walking
into them, or from the [abilities menu](abilities.md#the-abilities-menu) under *Here* while you
stand beside them. An altar you can stand on: pray there with
[Pray](abilities.md#ability-pray), under *Faith* (never under *Here*).

## Altars

Almost every altar belongs to one [faith](character.md#your-faith). Its glow and its kind tell
you which side that faith is on:

- a **hallowed altar** belongs to one of the goodly faiths:
  [the Mynster](character.md#faith-mynster), [the Hearth](character.md#faith-hearth), [the Spark](character.md#faith-spark),
  [the Glimmering](character.md#faith-glimmering), or [the Elder Light](character.md#faith-elder-light);
- an **unhallowed altar** belongs to one of the wicked faiths: [the Dark](character.md#faith-dark),
  [the Howl](character.md#faith-howl), [the Weaver](character.md#faith-weaver), [the Never-Full](character.md#faith-never-full),
  [the Reckoner](character.md#faith-reckoner), or [the Old Scales](character.md#faith-old-scales);
- a **crude altar** belongs to a faith of no side: [the Big Ones](character.md#faith-big-ones)
  or [the Frogs Beyond](character.md#faith-frogs). It glows a harsh, unnatural green, unlike any
  god's light;
- an **old altar** glows grey. It is worn stone, its carvings rubbed smooth, its god's name long
  lost, and it is no living faith's.

Each god's altar glows in that faith's own colour, and [looking](controls-prompts.md#look-mode)
at it tells you whose it is: the Mynster's has a lamp burning before it, the Spark's an anvil
carved into its face. The Mynster in Cēaptūn and the Glimmering in Gimmwīc keep their churches'
own altars, and more stand in chapels and crypts across the land.

An altar room's altar is drawn by chance: first its kind, then its faith among the faiths of
that kind. Anywhere else every faith is as likely as any other, and no altar room is old. A few
dungeons draw their own:

{{#include generated/altar-places.md}}

And so, faith by faith, the share of altar rooms that are that faith's. In a dungeon that draws
its own, a faith not named in its row never has an altar room there:

{{#include generated/altar-faiths.md}}

Nothing promises you an altar of your own faith in a run. A faith with few believers' altars
nearby may mean a long search, or none at all.

## Praying at an altar

Stand on an altar, or beside it, and choose [Pray](abilities.md#ability-pray) from the
[abilities menu](abilities.md#the-abilities-menu). What happens depends on whose altar it is and
your [faith](character.md#your-faith):

- at an altar of your own faith you pray to [your own god](#an-altar-of-your-own-faith);
- at an altar of the other side it is [heresy](#heresy-the-other-sides-altar): a goodly faith's
  follower at an unhallowed altar, or a wicked faith's at a hallowed one;
- at any other faith's altar nothing happens ("This is not your god's altar."). It costs
  nothing. That is another church of your own side, a crude altar if your faith has a side, or
  any altar but your own if it has none;
- an [old altar](#old-altars) is no living faith's: it is a gamble, for anyone;
- with no faith yet, praying at a living altar is how you
  [take up a faith](#taking-up-a-faith).

Beside a living altar, Pray in the menu tells you which it is: "Your god is near here." at your
own faith's, a warning at the other side's, and "This is not your god's altar." at any other.

A **spent** altar has gone cold. Pray there and nothing happens ("Whatever listened here has
stopped."). It costs nothing. A priest or a paladin can wake it for their own faith (see
[Giving an altar to your faith](#giving-an-altar-to-your-faith)).

### An altar of your own faith

At an altar of your own faith you pray to your own god, in your faith's own words, as anywhere
else (see [Prayer](prayer.md)). It takes the time of a spell, and the god answers what ails you
as it always does. But the altar brings you nearer: the prayer costs only half its
[price](prayer.md#the-price). A dwarf of the Spark kneels at the Spark's altar, a sister of the
Mynster at the Mynster's.

Your [standing](piety.md#your-standing) still counts. A god that has gone silent mends nothing
at its altars either, Shunned or Unheard alike. But there it takes your
[worship](piety.md#worship), and so does a god you have nothing to ask of: it costs nothing and
wins back a little of your god's regard, once a day.

Praying at your own altar never spends it, and never moves your
[alignment](alignment.md#what-moves-you).

The [Big Ones](character.md#faith-big-ones) hear a goblin only at their own crude altars, and
there at the full price, never half. What answers there is neither holy nor dark: the stones hum,
and the prayer is answered without a word. The [Frogs Beyond](character.md#faith-frogs) answer no one,
at their own altar too.

### Offerings

Drop things on an altar of your own faith and pray there: your god takes what it wants, and its
opinion of you rises. Every god takes coin. Each takes other things too, its own.

While something your god takes lies on the altar, Pray there is the offering, not a prayer and
not [worship](piety.md#worship). It comes first even when something ails you: pray again to ask.
Pray in the menu says "Offerings lie on the altar." It works at any
[standing](piety.md#your-standing), even when your god has gone silent.

What your god does not want stays where it lies ("Some of it lies untouched."). So does a
unique, and anything a quest asks for: no god takes those. If nothing on the altar is wanted,
the prayer or the worship goes ahead and nothing is touched.

The offering counts for what its things are worth in gold, as a shop values them before its
markup. Magic adds nothing, and nothing is identified by the taking. A corpse counts by its
creature's level. Each thing counts for a share of its worth, by what your god thinks of it:

{{#include generated/offerings.md}}

What the offering buys:

{{#include generated/offerings-rates.md}}

The piety is rounded down, and never goes past 5000. The strain eased never goes below 0. A big
enough offering is taken gladly ("Your offering is taken, gladly."). An offering takes the time
of a prayer. It costs nothing, adds no [strain](prayer.md#strain), and never brings
[divine wrath](prayer.md#divine-wrath).

> **Example: a dwarf's offering.** A dwarf of the Spark lays a long sword, 300 copper coins, and
> a ring on the Spark's altar. The Spark takes the sword, worth 80 gold, and the coins, worth 30.
> The 110 gold buys 11 piety and eases 11 strain. The ring lies untouched.

#### The living

Some dark gods take the living too (the table above names them). The creature must stand on
the altar while you pray beside it, and it must be your ally, or helpless: asleep, stunned, or
held where it stands. You slay it there by your own hand. It counts as any kill you make: you
get its experience, and your god and your [alignment](alignment.md#what-moves-you) judge it as
any kill. It leaves no corpse, and what it carried falls on the altar, outside this offering.

A summoned creature is worth nothing, and no god takes it. No god takes a unique creature, a
named one, or one you escort for a quest. A god that takes no living thing leaves a creature on
its altar alone.

> **Example: the Howl's due.** A warrior of the Howl finds a kobold asleep on the Howl's altar
> and prays beside it. A kobold is level 2, so it is worth 60 gold alive. The Howl counts the
> living at 150 %: 90 gold, which buys 9 piety.

#### Offences

Some things insult a god. If anything on the altar does, the whole offering is spoiled: the god
takes everything it wanted and everything that offends it, gives no piety for any of it, and
eases no strain. Its [strain](prayer.md#strain) rises by the gravest offence, once, and its
[divine wrath](prayer.md#divine-wrath) falls on you once, by the strain it now finds. Pray in the
menu still says "Offerings lie on the altar.": it does not warn you. What offends each god:

{{#include generated/offences.md}}

A slain spider still counts as a kill against the Weaver, as anywhere.

The Big Ones take their offerings only at their own altar. They have no side, so they take only
their own: coins and food. Nothing is taken at another faith's altar or an old one, and a dark
priest's [communion](class-priest.md#talent-communion) has no stone to lay things on.

### Heresy: the other side's altar

To pray at an altar of the other side is to betray your god: a goodly faith's follower at an
unhallowed altar, or a wicked faith's at a hallowed one. Nobody asks whether you are sure. Pray
there and it is done, whatever your [standing](piety.md#your-standing) and whether or not
anything ails you. It takes the time of a spell, and nothing is mended. Then, every time:

1. Your god's opinion of you falls by **300**, but not below 0. If it is 0 or less already, it
   stays where it is.
2. Your [strain](prayer.md#strain) rises by **200**.
3. Your [alignment](alignment.md#what-moves-you) moves: 10 toward evil at an unhallowed altar,
   5 toward good at a hallowed one.
4. Your god's [wrath](prayer.md#divine-wrath) falls on you ("Your god sees where you kneel."). It
   can kill you.
5. If you live, and your god's opinion of you is now 0 or less, the altar's church takes you in.
   Your faith is that church's from then on ("You belong to the dark now.").

Only a church's altar can take you in, and only if that church is open to you: it
must be your people's own or one of the others open to them (see
[Your faith](character.md#your-faith)), and your class must allow it. A
[paladin](class-paladin.md) serves only the Light, so no unhallowed altar ever takes one. Pray at
any other altar of the other side and you suffer all the rest, but you keep your god ("Something
here notices you.").

Your new god thinks of you whatever it thought before: nothing, if you never served it. Your old
god's opinion stays where it ended, and nothing mends it. From then on the new god judges your
deeds, and its altars are your own. Going back is the same road the other way.

The higher your god held you, the longer the road. Each heretic prayer adds 200 strain, so
prayers close together meet a fiercer wrath; strain passes at a point every 5 minutes, so 200 of
it is gone in 16 hours 40 minutes:

{{#include generated/heresy-road.md}}

Another church's altar of your own side never takes you in: praying there does nothing. There
is no moving between the churches of one side. To make such an altar yours, a priest or a
paladin takes it by the [rite](#giving-an-altar-to-your-faith).

The [Big Ones](character.md#faith-big-ones) and the [Frogs Beyond](character.md#faith-frogs)
have no side. A goblin of the Big Ones never commits heresy, and no crude altar is anyone's
heresy: away from their own altar, nothing happens.

If your faith has no god that answers at all (the Frogs Beyond), no living altar will take your
prayer.

### Taking up a faith

Every character starts with no faith. To take one up, stand on or beside a living altar of a
faith open to you and [pray](abilities.md#ability-pray). The faith of your people is always
open to you, and some peoples have others besides (see [Your faith](character.md#your-faith)).
A [paladin](class-paladin.md) may take up only a faith of the Light. A
[priest](class-priest.md) may take up any faith whose god answers, of the Light or of the dark.

Beside a living altar, Pray in the menu tells you whether its god will take you: "To pray here
is to take up this god's faith." or "This god will not take you in."

- **If it will**, the prayer takes the time of a spell, and the faith is yours from then on
  ("The Light takes you in. You are the Mynster's now."). It costs nothing else: no piety, no
  [strain](prayer.md#strain), no [divine wrath](prayer.md#divine-wrath). It mends nothing.
  Your new god's opinion of you, your [piety](piety.md#where-you-start), starts at 0.
- **If it won't**, nothing happens and it costs nothing.

Choose with care. Once you have a faith, you can change it only by
[heresy](#heresy-the-other-sides-altar), and a faith with no side, such as the Big Ones', can
never be left.

### Old altars

At an old altar Pray prays at the altar, not to your own god, and anyone may pray, with a faith
or without. Something there still listens, but no church keeps it, and it is not your god.
There is nothing to sacrifice and no one to convert to. It is a gamble.

A prayer at an old altar takes a minute. Anything that
would stop a [rest](resting.md#how-resting-works), such as a creature coming into view, a blow, or a
noise, breaks it. A broken prayer gives nothing, and the minute is still gone.

At the end of a prayer one outcome is drawn. Most prayers do little: a few
[coins](shops.md#money), a little [healing](healing.md#how-fast-you-heal), a pang of
[hunger](hunger.md#how-hungry-you-are), a brief hex, a wandering creature, or nothing at all but a
line of flavour. A few do more, for good or ill. Now and then the altar bursts apart in
[fire](damage-types.md#damage-fire) and leaves rubble. The blast hurts everyone near it, you
included, and it can kill.

The odds are the same for everyone: your alignment, your faith, and your talents change
nothing. Praying at an old altar moves neither your alignment nor any god.

After each completed prayer there is an even chance the altar is
**[spent](terrain.md#terrain-spent-altar)**. Its glow gutters and dies, it stands cold and dark,
and nothing answers there again. So an altar usually gives one or two prayers. Then seek out the
next one: about one generated floor in twenty has an altar room.

{{#include generated/altar-shares.md}}

Rarely, an altar marks you for good. The great boons:

- raise a [stat](stats.md) for good;
- give a whole [level](experience.md#levels) at once;
- grant a [talent](talents.md) for life (never one of your level's picks);
- leave a relic or an elixir (see [Potions](potions.md#elixirs)) at the altar's foot.

The great banes:

- lower a [stat](stats.md) for good;
- take a [level](experience.md#levels) away. You keep what you chose at that level, but gaining it
  again gives no new choices;
- mark you with a flaw for life;
- call a horde around the altar.

Talents an altar gave you are marked "altar" on the Talents page. No prayer grants a wish.

The outcomes, by kind and tier ("Of its kind" is its share of its kind's draws):

{{#include generated/altar-outcomes.md}}

### Giving an altar to your faith

A [priest](class-priest.md) can give an altar to their own god by a rite. A priest of a good god
uses [Consecrate](abilities.md#ability-consecrate); a priest of a dark god uses
[Defile](abilities.md#ability-defile) instead. Each priest holds only the rite of their god's
side. A [paladin](class-paladin.md) has Consecrate too. A priest of the Frogs Beyond or the Big
Ones has neither.

Stand on the altar or beside it and use the rite: a minute's work for 15
[mana](mana.md#spending-it), broken by anything that would break a
[rest](resting.md#how-resting-works). Your god must hear you: your
[standing](piety.md#your-standing) must be Heard or better. If it is not, the rite takes a
moment, costs no mana, and nothing happens. Your alignment does not matter.

Which altars a rite takes:

- **A spent altar**, whatever it was. It wakes as your god's.
- **An altar of another church of your own side.** This is how you make such an altar your
  own, since you cannot pray there. It costs nothing more, always works, and moves nothing: no
  deed, no anger. A church's home altar stays a home altar.
- **An old altar that still answers.** It always becomes your god's, but what lived in it
  answers once: one roll of [divine wrath](prayer.md#divine-wrath).
- **An altar of the other side, or a crude altar**, a church's home altar too. This is an attempt, and it may
  fail. Won, the altar is your god's and is no one's home any more; lost, it stands as it was,
  and the mana and the minute are gone. Either way its god strikes back with one roll of divine
  wrath.

Your own church's altar has nothing to take: the rite is refused there, and costs nothing.

The last two ask first ("This altar has a god, and it is not yours."), and say so when the
heavens are already stirred against you or when a town will hold it against you. Each adds to
your [strain](prayer.md#strain) before the wrath is rolled, so the wrath is the worse the more
you have prayed or worked such rites of late, and your next prayers find the strain it left:

{{#include generated/rite-price.md}}

### The town turns on you

No altar is safe because it stands in a town: what protects it is the town. Try the rite on an
altar of the other side in Cēaptūn or Gimmwīc, won or lost, and the town turns on you ("Cēaptūn
will not forgive this."). The town's folk and shopkeepers become hostile, every shop there stops
trading, and anyone of the town who comes there later is hostile too. Your own stay yours (your
allies, what you summoned, a servant of yours), and the town's dogs and cats do not care. The town never forgives: it stays hostile for the rest of the
run. [Defile](abilities.md#ability-defile) cursing the town's ground turns it
the same way (see [Defiled ground](cursed-and-hallowed.md#defiled-ground)). Taking a spent altar,
an old altar, or another church's altar of your own side turns no one.

When it is done, the altar is your church's ("The altar is the Mynster's now."). It glows in your
church's colour. From then on it is [your own altar](#an-altar-of-your-own-faith), and no one else's. It is
never a gamble again.

Waking a spent altar, taking an old one, or winning one from the other side is a deed: good by
Consecrate, evil by Defile (see
[Alignment](alignment.md#what-moves-you)). The gods of its side are pleased, and the gods of the
other side are not (see [What pleases your god](piety.md#what-pleases-your-god)).

If you stand in a [cursed, draining, or haunted](cursed-and-hallowed.md#cursed-rooms) room with
an altar in it, Consecrate lifts the room first; use it again for the altar. Defile works the
other way round: it takes an altar it can take first, and curses the ground only where there is
none (see [Defiled ground](cursed-and-hallowed.md#defiled-ground)).

## Forges

A forge is a cold smithy: soot on the walls and an **anvil**, its hammer chained beside it. One
more anvil stands in Cēaptūn, in Eadric's Smithy beside the smith's fire. It is free to use; it is
not the shop's service.

Tempering needs [Metalcraft](skills.md#skill-metalcraft). If you are not trained, walking into
the anvil only tells you so. If you are, walking into the anvil opens your
[Metalcraft…](abilities.md#ability-metalcraft) list of recipes; so does its row in the
[abilities menu](abilities.md#the-abilities-menu). Choose **Temper** (a
[recipe](skill-uses.md#professions); away from an anvil it is greyed out "no anvil beside you").
Then pick something of metal you carry: a weapon, a missile weapon, armour, or a shield whose main part is metal, as its
[description](objects.md#what-an-object-is) says. Leather, wood, and bone will not do, and neither
will rings, amulets, or [ammunition](ammunition.md#fine-marvellous-and-masterwork-ammunition),
whose make is set when it is found or fletched. A [unique item](magic-items.md#unique-items) is
never worked, at an anvil or with a knife.

An attempt is ten minutes of work. Anything that would stop a
[rest](resting.md#how-resting-works) stops it. The item is then untouched and the attempt does not
count, but the time is gone. The more [Metalcraft](skills.md#skill-metalcraft) you have, the better it
goes. Every finished attempt may train [Metalcraft](skills.md#skill-metalcraft) and
[Strength](stats.md#stat-strength), whatever came of it.

What an attempt does depends on the item:

| The item | Made | Failed |
|---|---|---|
| Not damaged | It takes one **improvement** | It is **damaged**: all its improvements are gone |
| Damaged | The damage is gone: a plain item again | It is **destroyed**, even from your hand, with its [affixes](magic-items.md) and however rare it is |
| Three improvements | It can be made no finer, and the anvil will not take it | |

**Every attempt is harder than the last, for the item's whole life**, whether it was made or
failed, and repairs count too. An item worked long enough will only ever break. Nothing tells you
how many attempts it has had.

{{#include generated/temper-odds.md}}

An improvement goes to one of the item's numbers, drawn evenly at random, and the same one may come
twice. The item's name says how far it has come, whatever you know of its magic:

{{#include generated/temper-grades.md}}

A damaged item is a point worse than a plain one until it is mended. It loses a point of
[Protection](combat.md#protection) if it gives some, else of [Defence](combat.md#defence), else of
[damage](combat.md#damage). So stopping while you are ahead is a real choice.
[Acid, rust, and heat](materials.md#item-damage) damage an item the same way (it is then called
*corroded*, *rusted*, or *scorched* instead of *damaged*), and the anvil mends it all the same.
Damaged again by anything, it is destroyed. No material withstands a failed attempt, except
[adamantium](materials.md#protected-items), which nothing damages: a failed attempt on it only
fails to improve it.

The anvil neither adds nor takes [affixes](magic-items.md); they stay through improvement, damage,
and repair. Whatever survives is [identified](magic-items.md#unidentified-items). A worked item is
like no other and never stacks; from a stack, one is worked at a time. The anvil never wears out.

### The makeshift anvil

A [craftsperson](class-craftsperson.md#field-forge) of level 32 can build an anvil anywhere with
[Field forge](class-craftsperson.md#talent-field-forge). Choose it in the
[abilities menu](abilities.md#the-abilities-menu) and pick a cell beside you. You need one
[ingot](crafting.md) of any metal. The cell must be open floor with nothing on it: no one standing
there, nothing lying there, no trap you know of, and no door, chest, stairs, grave, water, ice,
glowing fungus, or shop floor. It cannot be done on the overworld map.

The anvil also may not block the way. A cell is refused if an anvil there would cut off any part
of the level you could otherwise walk to: the mouth of a corridor one cell wide, a gap in a wall
between two rooms, or the only cell in front of a door. A cell with a way round it is fine.

The work takes 1 hour. If something interrupts you, nothing is built and you keep the ingot. When
the hour is up the ingot is used and the cell becomes a **makeshift anvil**. There is no roll: it
always works.

A makeshift anvil is an anvil in every way. You can [temper](#forges) at it, and forge, smelt, and
make every [recipe](crafting.md) that needs an anvil. Walking into it opens your Metalcraft
recipes, just as the real anvil does. It stays where you built it for good. It blocks the way like
a wall; a [pick-axe](digging.md) clears it back to floor, and [mining](mining.md) finds nothing in
it.

## Healing springs

A spring room holds a **healing spring**: clear water welling up in an old stone basin. To drink,
walk into it and say yes when asked, or stand beside it and choose
[Drink](abilities.md#ability-drink) from the [abilities menu](abilities.md#the-abilities-menu)
(listed under *Here* only while you stand next to a spring).

A drink takes ten seconds. Anything that would stop a [rest](resting.md#how-resting-works) breaks it
off, and a broken drink gives nothing. Most drinks are good, and some taste only of stone. Now and
then the water is foul and gives you [marsh ague](diseases.md#disease-marsh-ague). A prayer (a
temple's [cure](npcs.md#services)) or a remedy cures it. A spring never runs dry: drink as often as
you like, and take the risk each time.

{{#include generated/spring-outcomes.md}}

See also: [Special rooms](special-rooms.md), [Prayer](prayer.md), and
[Forging at the anvil](forging.md).
