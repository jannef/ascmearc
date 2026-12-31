# Altars and springs

Two kinds of [special room](special-rooms.md) hold something you can use. An altar answers
prayers, for good or ill. You can stand on it: pray there with [Pray](abilities.md#ability-pray).
A healing spring can be drunk from until it runs dry. Walk into it, or choose Drink in the
[abilities menu](abilities.md#the-abilities-menu) while you stand beside it.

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
stopped."). It costs nothing. A priest's or a paladin's rite makes it an old altar again (see
[The rite at an altar](#the-rite-at-an-altar)).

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
their own: coins and food. Nothing is taken at another faith's altar or an old one.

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
[Your faith](character.md#your-faith)). Your class plays no part. Pray at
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
is no moving between the churches of one side.

The [Big Ones](character.md#faith-big-ones) and the [Frogs Beyond](character.md#faith-frogs)
have no side. A goblin of the Big Ones never commits heresy, and no crude altar is anyone's
heresy: away from their own altar, nothing happens.

If your faith has no god that answers at all (the Frogs Beyond), no living altar will take your
prayer.

### Taking up a faith

Every character starts with no faith. To take one up, stand on or beside a living altar of a
faith open to you and [pray](abilities.md#ability-pray). The faith of your people is always
open to you, and some peoples have others besides (see [Your faith](character.md#your-faith)).
Your class plays no part. A [berserker](class-berserker.md) starts in the Howl's faith already.

Beside a living altar, Pray in the menu tells you whether its god will take you: "To pray here
is to take up this god's faith." or "This god will not take you in."

- **If it will**, the prayer takes the time of a spell, and the faith is yours from then on
  ("The Light takes you in. You are the Mynster's now."). It costs nothing else: no piety, no
  [strain](prayer.md#strain), no [divine wrath](prayer.md#divine-wrath). It mends nothing.
  Your new god's opinion of you, your [piety](piety.md#where-you-start), starts at 0, and you
  gain its [gifts](piety.md#gifts) for that standing (the Howl's Rage).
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
[coins](shops.md#money), a little [healing](healing.md#how-fast-you-heal), a burn, a wandering
creature, or silence. Now and then the altar bursts apart in
[fire](damage-types.md#damage-fire) and leaves rubble. The blast hurts everyone near it, you
included, and it can kill.

One prayer in six strikes a [bargain](#bargains), and that changes the rules for the rest of
your life.

The odds are the same for everyone: your alignment, your faith, and your talents change
nothing. Praying at an old altar moves neither your alignment nor any god.

After each completed prayer there is an even chance the altar is
**[spent](terrain.md#terrain-spent-altar)**; a bargain always spends it. Its glow gutters and
dies, it stands cold and dark, and nothing answers there again. So an altar usually gives one or
two prayers. Then seek out the next one: about one generated floor in twenty has an altar room.

{{#include generated/altar-shares.md}}

The outcomes, by kind and tier ("Of its kind" is its share of its kind's draws):

{{#include generated/altar-outcomes.md}}

### Bargains

A bargain is struck at an [old altar](#old-altars) and lasts for life. None is purely good or
purely bad, and nothing takes one away. Each is as likely as any other.

You can have several, but never the same one twice: one you hold is not drawn again. If you hold
them all, a prayer brings one of the other outcomes. Your bargains are on the Talents page,
marked "altar", and cost none of your picks.

{{#include generated/altar-bargains.md}}

- A Glass saint caught in their own fireball takes four times the damage: they deal it doubled,
  and they take it doubled.
- Death's debtor does not save you from the doom that comes with too many
  [profane gifts](profane-gifts.md).
- A Blind prophet feels the eight cells beside them and remembers what they felt, lit or dark. The
  undead, constructs, and everything else with no heartbeat ([the
  Follower](creature-behaviour.md#the-follower) too) are hidden from them even there: one shows on
  the turn it strikes them or they strike it. Of a creature farther off they know what it is and how
  hurt, not what it wears or what lies under it. They search only the cells beside them. On the
  overworld they sense nothing beyond the cells beside them.
- No gaze meets a Blind prophet's eyes and no flash dazzles them. If they share the senses of an
  animal companion or a familiar, they see what it sees.
- To a Hole in the world, scrolls, grimoires, wands, and rods are dead. A weapon, a piece of armour,
  or a [unique item](magic-items.md#unique-items) keeps its material and its
  [improvements or damage](equipment.md#improvements), and loses its [affixes](affixes.md) and power. The few
  [objects with powers of their own](objects.md#objects-with-powers-of-their-own) lose them too. An
  affix that changes only the thing itself (its weight, how easily it breaks) still works, and a
  curse still holds it on you.
- The spells, hexes, and potions already on you end as you become a Hole in the world. The creatures
  you called stay for their time.
- No spell, breath, thrown flask, or trap's blast harms a Hole in the world, no fire or ice laid by
  a spell does either, and nothing teleports or polymorphs them. The healing of an altar or a spring
  does not reach them. The answer of a god does, and so do webs, songs, a creature's touch and gaze,
  and a blow with a magic weapon.
- Under Gold-touched a creature turns to gold by your own hand only: your blows, shots, and
  spells, and the bleeding and poison you cause. What it stole from you is gold too.
- Inside out makes a [healing potion](potions.md) a wound. A
  [prayer for wounds](prayer.md#prayer-wounds) then only stops the bleeding.
- Wed to the blade is only offered with a weapon in your main hand, and never with one a quest
  wants. Your other hand stays free for a shield or a second weapon.
- Echo is only offered to someone who knows a [spell](magic.md) and can cast it. An echo asks for no
  [Spellcraft](miscasts.md) check and teaches nothing. It can kill you.
- [The Follower](creature-behaviour.md#the-follower) gives you an hour. It comes up where you stood
  when you prayed, so be far away by then. Only a Blind prophet has it beside them unseen, until it
  strikes: listen for its steps. A Glass saint takes its blows doubled, and the second one kills.
- The game can be won with any of them.

### The rite at an altar

The rite is two spells: [Consecrate](magic.md#spell-consecrate) and
[Defile](magic.md#spell-defile). A [priest](class-priest.md) learns both, and a
[paladin](class-paladin.md) learns Consecrate; anyone can learn either from its scroll or
grimoire. Which you can cast depends on your [alignment](alignment.md#what-it-changes), not on
your god: Consecrate while your score is 1 or more, Defile while it is −1 or less, and neither
at exactly 0. Casting the other is refused and costs nothing. You need no faith to use them.

Stand on an altar or beside it and cast the rite: a minute's work for 15
[mana](mana.md#spending-it). When it is done, the altar is an
[old altar](#old-altars), and no god holds it ("The altar's light changes. No god holds it
now."). Both rites do the same here.

Every living altar but an old one works this way: a hallowed, unhallowed, or crude one, a
church's home altar, and your own god's too. An old altar and a spent one have nothing for the
rite: it is refused there, and costs nothing.

Every use of a rite is a deed: good for Consecrate, evil for Defile (see
[What moves you](alignment.md#what-moves-you)). Some gods are pleased by it and some are not
(see [What pleases your god](piety.md#what-pleases-your-god)).

If you stand in a [cursed room](cursed-and-hallowed.md#cursed-rooms) with
an altar in it, Consecrate lifts the room first; use it again for the altar. Defile works the
other way round: it takes an altar first, and curses the ground only where there is none (see
[Defiled ground](cursed-and-hallowed.md#defiled-ground)).

### The town turns on you

No altar is safe because it stands in a town: what protects it is the town. Use the rite on an
altar in Cēaptūn or Gimmwīc, and the town turns on you ("Cēaptūn will not forgive this."). The
rite asks you first ("The town will not forgive it."). The town's folk and shopkeepers become
hostile, every shop there stops trading, and anyone of the town who comes there later is
hostile too. Your own stay yours (your allies, what you summoned, a servant of yours), and the
town's dogs and cats do not care. The town never forgives: it stays hostile for the rest of the
run. Defile cursing the town's ground turns it the same way (see
[Defiled ground](cursed-and-hallowed.md#defiled-ground)). So does any attack of yours on one of
the town's folk, a miss or a kill too (see
[Attacking someone who is not your enemy](combat.md#attacking-someone-who-is-not-your-enemy)).
Consecrate lifting a curse there turns no one.

## Healing springs

A spring room holds a **healing spring**: clear water welling up in an old stone basin. To drink,
walk into it and say yes when asked, or stand beside it and choose
[Drink](abilities.md#ability-drink) from the [abilities menu](abilities.md#the-abilities-menu)
(listed only while you stand next to a spring).

A drink takes ten seconds. Anything that would stop a [rest](resting.md#how-resting-works) breaks it
off, and a broken drink gives nothing. Most drinks are good, and some taste only of stone. Now and
then the water is foul and gives you [marsh ague](diseases.md#disease-marsh-ague). A prayer (a
temple's [cure](npcs.md#services)) or a remedy cures it. Very rarely the water lights you up
from within ("Cold light runs through you with the water."): one of your
[stats](stats.md), drawn at random, rises by a point for good.

A spring does not last. After each drink you finish, there is a 35% chance that it runs dry ("The
water sinks into the stone, and the basin runs dry."), so it gives a few drinks on average. A dry
spring gives nothing more.

{{#include generated/spring-outcomes.md}}

See also: [Special rooms](special-rooms.md), [Prayer](prayer.md), and
[Healing](healing.md).
