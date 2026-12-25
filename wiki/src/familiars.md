# Familiars

A **familiar** is a beast of the old craft that comes when you cast a familiar spell. There are
three, each harder to learn and calling a mightier beast:

- [Call familiar](magic.md#spell-call-familiar) calls a small beast: a cat (*catt*), a toad
  (*tādige*), a raven (*hræfn*), a hare (*hara*), a bat (*hrēremūs*), or another from your race's
  list.
- [Call greater familiar](magic.md#spell-call-greater-familiar) calls a black hound or a panther.
  You share [its senses](#a-greater-familiars-senses), and [its bite](#the-bite) savages what you
  have hexed.
- [Call fiend familiar](magic.md#spell-call-fiend-familiar) calls an imp or a quasit. It does all a
  greater familiar does, and pays you [the tithe](#the-tithe).

The [witch](class-witch.md) knows Call familiar from level 1. Anyone can learn any of them from
its [grimoire](magic.md). You have one familiar at a time. You may also keep a [companion](companions.md#companions) beside
it; they are different things.

A familiar is a **kept** beast, under the same rules as a companion:

- It wears a [collar](companions.md#the-collar).
- It has a name, drawn from those the English witch trials recorded ("Tibb, your cat, winds about
  your ankles.").
- It stays until it is slain, and its level is yours ([growth](companions.md#how-a-companion-grows)).
- It [always comes along](companions.md#companions).
- It dies as a companion does, leaving a corpse.

It obeys the [orders](allies.md#orders), and its kills pay as any [ally](allies.md)'s do. A small
familiar is not a fighter. Its blow is a scratch; what the blow carries is the hex.

## The touch

When a familiar's melee blow hits a creature and leaves it alive, the creature is
[hexed](status-list.md#status-ill-wished) as if you had cast
[Evil eye](magic.md#spell-evil-eye) on it. The hex has the degrees you would cast it at now, even
if you do not know the spell, and costs no [mana](mana.md) and none of your turns.

**You are the hex's giver**, so anything that works on a hex of yours works on this one. A witch's
[cackle](abilities.md#ability-cackle) keeps it on, a greater familiar's [bite](#the-bite) savages
what is under it, and a fiend familiar's [tithe](#the-tithe) pays for what dies under it. The same touch also starts every other [hex](status-effects.md) of yours on that
creature afresh at its own degree: while the familiar scratches, your hexes stick. No other ally's
blow does this, a cat's included. The touch is a familiar's alone.

## What it goes for

A familiar **goes for what you have hexed**. The nearest creature it sees under a hex of yours,
within its [order](allies.md#orders)'s reach, comes before any other, however much nearer the
others stand. With nothing hexed in sight it fights as any ally does, and its first hit hexes what
it bit.

## Call familiar

The familiar spells are [conjuration](magic.md) spells, paid in [mana](mana.md). The witch's
[Old craft](class-witch.md#talent-old-craft) makes all three cheaper for her. Cast one, and a
familiar comes to your heel. It stays until it is slain.

A call is refused, for no mana and no time, while your familiar of the same tier or a higher one
lives, wherever it is: "Your familiar lives yet, and no other answers." A familiar of a **lower**
tier gives way: it goes back into the dark, leaving nothing behind, and the new one comes.

The first time you cast a tier, the beast is drawn by chance from that tier's list (the tables
below) and given a name. "Something comes out of the dark and sits at your feet."

After that, **the familiar you lost comes back** when you cast its tier again: the same kind of
beast with the same name, grown to your level now. "Tibb, your cat, comes back to you out of the
dark." Casting a different tier calls a new beast.

With nowhere near you for it to stand, nothing comes, and the mana is spent. On the overworld it
joins you at once and steps out at the next place.

### A stronger call

The higher your [Presence](stats.md#what-they-do), the higher the [rung](spellcasting.md#how-a-spell-grows) you cast a familiar spell at,
and each of the first rungs lifts your familiar's level above yours. It keeps that lead as you
level. The exact steps are in the familiar's rules below. A familiar that comes back comes at the
rung of the call that brought it.

At the top rung your familiar also takes on a little of your soul's side. If your
[alignment](alignment.md) is good, it comes [celestial](races.md#talent-celestial); if evil,
[infernal](races.md#talent-infernal); right in the middle, neither. Either way it keeps its own
[eyes](vision.md#the-four-types) and sees 5 cells farther in the dark, and it shrugs off some harm
of a few kinds, as such [beasts in the wild](creature-bodies.md#celestial-and-infernal-beasts) do.
Only a natural beast takes one: a fiend familiar, or a
rat, never does.

## A greater familiar's senses

A greater or fiend familiar shares what it has with you. It works while the familiar stands on the
same level, not while it rides with you across the overworld.

This is the [shared sight](companions.md#hunters-bond) of Hunter's bond, by the same rules. You
see every cell it sees, by its own eyes. You also see the cell of every foe its nose finds,
through the dark and even a **closed door**, but never a wall. For you, a familiar's nose reaches
at least as far as the rules below say, even for a kind with no nose of its own; it still hunts
by eye. No [buff](buffs.md) is shared, and a companion you keep lends you nothing.

## The bite

A greater or fiend familiar's hit does more [damage](combat.md) to a creature under one of your
[hexes](status-effects.md). Your own blows and spells get nothing from it. How much is in the
rules below.

## The tithe

While your fiend familiar lives, a creature that dies under a hex you laid pays you
[mana](mana.md): its level divided by the number in the rules below (rounded down, at least 1),
never above your maximum. "The hex comes home." It does not matter how the creature died, who
killed it, or how far away it was. If the fiend is dead, nothing is paid.

## Which beast comes

Each tier calls from its own list. Call familiar draws by chance from your race's list; the
higher tiers have one list for everyone.

{{#include generated/familiar-tiers.md}}

[Creatures in numbers](creature-numbers.md#pace-senses-and-size) has their speed, eyes, and feet.
The small beasts differ in those, never in the hex.

{{#include generated/familiar-beasts.md}}

## A familiar's rules

{{#include generated/familiar-rules.md}}

These beasts can only be familiars. Here they are at her level, by the same
[growth](companions.md#how-a-companion-grows) rules as a companion's (the rest are in that table):

{{#include generated/familiar-growth.md}}

## Two kept beasts beside you

If a companion and a familiar are both beside you, and one of them has something to treat, the
[Heal](skills.md#skill-heal) ability first asks **which way**: a direction, or the wait key for
yourself. With only one beside you it asks nothing.

See also: [Allies](allies.md), [the witch](class-witch.md), and [Companions](companions.md).
