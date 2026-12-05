# Prayer

Everyone with a [faith](character.md#your-faith) can pray. You start with none: take one up
at a god's altar (see [Taking up a faith](altars-forges-springs.md#taking-up-a-faith)). Until
then, Pray away from an altar is refused ("You cannot: you have no god yet.") and costs
nothing. **[Pray](abilities.md#ability-pray)**
is in the Faith group of the [abilities menu](abilities.md#the-abilities-menu). It costs no
[mana](mana.md#spending-it) and takes the [time of a spell](turns.md#what-actions-cost). It
answers what ails you most, as far as your prayers reach. If your god hears you, the prayer is
always answered: there is no luck in it. But every answer costs some of your god's regard (see
[The price](#the-price)), and a god asked too often answers with its wrath as well (see
[Strain](#strain)).

What a prayer can mend depends on one thing: your [standing](piety.md#your-standing) with your
god. The better your god thinks of you, the more it mends (see [What it mends](#what-it-mends)).
Your class and level do not matter. A [priest](class-priest.md) prays as everyone does, and pays
the same price.

You cannot pray while [raging](status-list.md#status-raging). A prayer with nothing to answer is refused ("You
have nothing to pray for.") and costs nothing: no time and no regard. At an altar of your own
kind you [worship](piety.md#worship) instead. A [disease](diseases.md)
still brewing in you does not count yet, so a prayer tells you nothing of one.

The menu names the prayer by your standing: Bede, Orison, Prayer, Litany, and Miracle, as the
[table below](#what-it-mends) gives them, and says what it can mend now. On or beside an
[altar](altars-forges-springs.md#praying-at-an-altar) you pray
there instead: at an altar of your own faith, it is the same prayer at half the
[price](#the-price); at one of the other side it is
[heresy](altars-forges-springs.md#heresy-the-other-sides-altar); at any other faith's altar
nothing happens; at an old altar it is just Pray, the old altar's gamble.

## What it answers

Each prayer answers the first thing that ails you, in this order, among the uses your standing
reaches. At Exalted it answers the first two, and at Chosen all of them at once. A use your
standing does not reach is skipped, even if it ails you. Curses and the names of things come
last, so a prayer closes your wounds before it drops a cursed blade from your hand.

{{#include generated/prayer-uses.md}}

A prayer trains nothing: no [stat](stats.md#raising-your-stats) and no [caster style](schools.md#caster-styles). It does
not move your [alignment](alignment.md#what-moves-you).

## What it mends

Your standing when you pray decides what the prayer can mend. Each standing mends what the one
below it does, and more. The prayer's name changes with it, to the dark name when the dark
powers answer you. Below Heard your god is silent (see [The price](#the-price)), and the menu
names the prayer as at Heard.

{{#include generated/prayer-favour.md}}

At Chosen, a Miracle answers everything that ails you in one prayer. It also fills every
[resource](resources.md) pool you hold ([rage](rage.md), [ki](resources.md#resource-ki),
[focus](resources.md#resource-focus), and the rest) to its most.

A [curse](#prayer-curse) is lifted as a temple lifts it: every cursed thing you wear or wield
comes off and falls at your feet, still cursed. What is in your pack is not touched.
[Naming](#prayer-identify) works as a temple's too: everything you carry is identified at once.
Temples still sell both for gold, for those their god thinks little of.

## The price

Your god keeps a hidden opinion of you, your [piety](piety.md). A prayer spends it. Your god
answers only while your piety is 0 or more ([Heard](piety.md#your-standing) or better). Each
answered prayer then takes its price, even when that takes you below 0: the prayer that empties
the purse is still answered, and the next one is not. Below 0 your god is silent ("You pray,
but the Light does not know you."): the prayer takes its time, answers nothing, and costs
nothing.

{{#include generated/prayer-price.md}}

So a character with no good [deeds](piety.md#what-pleases-your-god) to their name has one
prayer in hand, two at an altar of their own faith. After that, only deeds bring their god back:
time mends nothing.

> **Example: a new convert's first prayers.** A priest takes up the Mynster's faith at 0 piety.
> Her first prayer is answered and costs 50, so she stands at −50: Unheard. Her next prayer goes
> unheard until her deeds have raised her back to 0. Had she prayed at a hallowed altar instead,
> the first would have cost 25, leaving her at −25.

## Strain

Every answered prayer also adds a hidden **strain**, and the strain passes with time. It is how
tired your god is of being asked. Three prayers in a row are fine. The fourth is still answered,
at its usual price, but your god's [wrath](#divine-wrath) comes with it: something bad happens to
you. While your god is tired, Pray in the menu says so ("Your god has heard much from you of
late.").

{{#include generated/prayer-strain.md}}

Prayed one after another with no time between, the strain each prayer finds and the wrath it
brings:

{{#include generated/prayer-wrath.md}}

Leave your god in peace for most of a day and it forgets: after that, three quick prayers are
fine again.

Two [unique items](magic-items.md#unique-items) change this. Scrift, a mace, takes 40 points of
strain off with every blow it lands, 120 with a critical hit, and all of it with a blow that kills
one of the undead or a fiend. Swīge, an amulet, makes the strain pass twice as fast while you
wear it. Neither ever takes the strain below nothing.

## Divine wrath

When a god is angered, it rolls one table, and nothing else punishes in a god's name. Four
things anger a god today: a prayer that asked too much (see [Strain](#strain)), every prayer
at the other side's altar (see
[Heresy](altars-forges-springs.md#heresy-the-other-sides-altar)), a priest's rite on an
old altar or an altar of the other side (see
[the rite](altars-forges-springs.md#giving-an-altar-to-your-faith)), and an offering that
insults your god (see [Offences](altars-forges-springs.md#offences)). The god's words come
first ("You have asked too much.", "Your god sees where you kneel."), then one outcome falls on
you where you stand.

The strain after the prayer, the rite, or the offering picks how angry your god is: minor,
moderate, or great (the table above gives the strain for each). The gravest offences are never
less than moderate. Then one outcome of that tier is drawn, by the
chances below. Wrath always lands: there is no "nothing" outcome.

{{#include generated/divine-wrath.md}}

## Who answers

Your faith decides who answers your prayers (see [the faiths](character.md#your-faith)).
The five churches of the Light are answered by the holy powers. The Dark and the dark faiths (the
Howl, the Weaver, the Never-Full, the Reckoner, the Old Scales) are answered by the dark powers.
Each faith prays in its own words: a Mynster kneels, a Spark dwarf strikes the stone as on the
anvil, a Howl goblin howls. The prayer's name in the menu tells you which powers answer: a Bede, an
Orison, a Prayer, or a Litany for the holy; a Mutter, a Whisper, an Invocation, or a Rite for the
dark. A Miracle is a Miracle for both.

Two faiths answer no prayer away from an altar. The Frogs Beyond never answer at all, so for a
lizardfolk of that faith Pray stays greyed out ("the Frogs do not answer"), even at an altar. The
goblins' Big Ones listen only at their own crude altars ("nothing big is listening"): there a
goblin prays to them at the full [price](#the-price), never half. Neither the holy nor the dark
powers answer there, but something else: the stones hum, and the prayer is answered without a
word and with no [twist](#the-dark-powers-answers) (see
[Altars](altars-forges-springs.md#an-altar-of-your-own-faith)). The Big Ones count
no deeds, so a goblin has the one prayer they start with, and then only
[worship](piety.md#worship) at an altar wins them back.

Your god hears you by your [standing](piety.md#your-standing) with it: at Heard or better it
answers, below it is silent ("You pray, but the Light does not know you."). An unheard prayer
takes its time and answers nothing, but costs nothing and adds no strain either. At an altar
of your own faith such a prayer is [worship](piety.md#worship), which slowly wins your god back.
Your
[alignment](alignment.md) does not reach your god: only your deeds do, and time mends nothing
(see [What pleases your god](piety.md#what-pleases-your-god)).

## The dark powers' answers

The dark powers answer the same things in the same order, at the same price. But each answer
has a twist (the table above gives each):

- The diseases they take from you, the brewing ones too, are caught by the nearest
  [creature](creatures.md) you see, as if it had failed to resist them. A creature immune to disease
  catches none.
- The [poison](status-list.md#status-poisoned) they take is laid on that creature, at the same
  degrees. A creature immune or resistant to [poison](damage-types.md#damage-poison) takes less or
  none.
- A hex or hold they release is laid back on whoever laid it on you, if you see them, at the
  degrees it had. Whoever held you is caught [in a web](status-list.md#status-webbed) instead.
- They feed you to the brim, one short of [Bloated](hunger.md#how-hungry-you-are). The holy powers
  feed you to [Satiated](hunger.md#how-hungry-you-are).

A creature that dies of a sickness or poison passed on is your kill. A twist that reaches a
creature breaks the [hallowed ground](cursed-and-hallowed.md#hallowed-ground) you stand on, as a blow
struck from it would.

## Communion and Sanctuary

Besides the prayer, the priest's table has three rites of holy and unholy ground.

- [Consecrate](abilities.md#ability-consecrate), for a priest whose
  [alignment](alignment.md#what-it-changes) is good, and [Defile](abilities.md#ability-defile),
  for one whose alignment is evil, answer while their god hears them (Heard or better; see
  [Giving an altar to your faith](altars-forges-springs.md#giving-an-altar-to-your-faith)).
- Its dark twin, [Communion with the dark](class-priest.md#talent-communion), works only for a
  priest of a dark faith. In an unholy place their prayers cost half the price, as at an altar of their own faith, and
  the place's drain never touches them.
- [Sanctuary](abilities.md#ability-sanctuary) works for either. The dark powers' ground reads
  "dreaded" instead of "hallowed", and works the same (see
  [Special rooms](cursed-and-hallowed.md#hallowed-ground)).

{{#include generated/prayer-rites.md}}

See also: [the priest](class-priest.md), [Your faith](character.md#your-faith),
[Healing](healing.md), and [Abilities](abilities.md).
