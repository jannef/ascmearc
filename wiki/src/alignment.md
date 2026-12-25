# Alignment

Every character stands somewhere between **good** and **evil**, and what you do moves you along
the way. Behind it is a score from −1000 (as evil as can be) to +1000 (as good). The game never
shows the score. The [character screen](the-screen.md#character) (`@`) and the summary at
character creation name your **band** instead, one of seven words.

{{#include generated/alignment-bands.md}}

## Where you start

Your [class](classes.md) sets where you start. [Paladins](class-paladin.md) start Good,
[thieves](class-thief.md) and [witches](class-witch.md) Callous, and everyone else Neutral.

Your [race](races.md) leans you a little. [Elves](races.md#race-elf) and
[halflings](races.md#race-halfling) lean a little toward good, and
[half-orcs](races.md#race-half-orc) a little toward evil, never far enough to change a band on
their own. The evil races, though, start on the evil side:
[goblins](races.md#race-goblin), [kobolds](races.md#race-kobold),
[lizardfolk](races.md#race-lizardfolk), and [ratfolk](races.md#race-ratfolk) Callous,
[drow](races.md#race-drow) and [duergar](races.md#race-duergar) Evil (see
[Races](races.md#the-evil-races)). So a goblin [thief](class-thief.md) starts Evil, and a drow
[paladin](class-paladin.md) Neutral.

Then the [stars](horoscope.md) nudge you. The animal of your birth year adds to the score (the
*Alignment* column on the [Horoscope](horoscope.md#what-a-sign-does) page):

| Animal | Adds |
|---|---:|
| Unicorn | +100 |
| Griffin, Phoenix, Wyvern | +50 |
| Kraken | −50 |
| Basilisk, Manticore | −100 |
| the others | 0 |

It is small, but near an edge it decides the band. An [elf](races.md#race-elf)
[wizard](class-wizard.md) born under the Unicorn starts Kind (+150). A
[paladin](class-paladin.md) starts Good under any animal unless their race is one of the evil
ones. A [half-orc](races.md#race-half-orc) paladin born under the Manticore or the Basilisk starts
at +400, just Good.

The summary shows the band you start in. The table below is before the stars.

{{#include generated/alignment-start.md}}

## What moves you

Deeds move you. The further along a way you already are, the less each deed that way moves you. A
saint's next good deed counts for little, and small kindnesses alone never make anyone a saint. A
deed the other way counts in full, so a fall is quick and a climb back is slow.

Exactly: a deed in the direction your score already leans moves it by its worth × (1000 − |score|)
/ 1000, rounded toward 0. At +500, a good deed worth +10 moves you +5; at +950, not at all. A deed
the other way, or from 0, moves it by its whole worth. The score never passes −1000 or +1000.

{{#include generated/alignment-deeds.md}}

- **Killing.** It matters whether someone meant you harm. A [creature](creatures.md) is
  [hostile](creatures.md#factions) to you if [look mode](controls-prompts.md#look-mode) says so. One that is
  not, such as the peaceful folk of the hall, means you no harm. Beasts that do not talk
  ([deer](creatures.md#creature-deer), [rats](creatures.md#creature-rat), bats) may be hunted
  without a stain, but not a [celestial](creature-bodies.md#celestial-and-infernal-beasts) one, which
  is good. Only your own kills count, and those of a wound you dealt.
  One who turned on you only because of what you did still counts as meaning you no harm: a
  villager you struck, a shopkeeper you robbed, the folk of a town you turned, or a deer you
  shot (see [Attacking someone who is not your enemy](combat.md#attacking-someone-who-is-not-your-enemy)).
  Striking first does not make a murder a fair fight.
- **[Shops](shops.md).** Attacking a shopkeeper who trades with you is evil. So is lifting
  something from anyone and getting away with it (see [Stealing](skill-uses.md#stealing)). Buying
  something from a shopkeeper for gold is a little good.
- **Corpses.** Eating a [corpse](food.md#corpses) of your own race (a kobold's, if you
  are a kobold), or of someone who talks and meant you no harm, is very evil, fresh or rotten.
- **[Quests](quests.md)** that help someone are a little good; a dark errand would be evil.
- **The rites.** Every use of [Consecrate](magic.md#spell-consecrate) is good, whether it
  lifts a curse or leaves an altar old. Every use of
  [Defile](magic.md#spell-defile) is evil, whether it curses the ground or leaves an altar
  old. They are spells the [priest](class-priest.md) and the [paladin](class-paladin.md) learn,
  and anyone can learn from a scroll; see
  [Special rooms](special-rooms.md) and
  [The rite at an altar](altars-forges-springs.md#the-rite-at-an-altar).

{{#include generated/alignment-quests.md}}

Nothing else moves you. When you cross into another band you feel it ("You feel righteous.", "You
feel your righteousness waver."). Smaller moves you do not notice.

## What it changes

**[People](npcs.md#chatting).** Good folk turn cold to an Evil or Wicked character. They answer with
a cold word instead of their greeting and their talk, though they still offer you their
[quests](quests.md). Evil folk would do the same to a Good or Saintly one. A temple also turns
cold to a faith of the dark powers, whatever your alignment. Some quests are offered only to
those of the right alignment.

**[Shops](shops.md#prices).** Every shopkeeper is good, and their prices follow your band. The
prices you see already include it:

{{#include generated/alignment-shops.md}}

**Powers of a side.** Your band bars nothing. But a few powers belong to one side, and only the
sign of your score counts: 1 or more is good, −1 or less is evil, and exactly 0 is neither. Your
faith plays no part. While you lean the other way (or sit at 0), such a power is not yours: it is
gone from the [abilities menu](abilities.md#the-abilities-menu) and your talents, and a passive
one does nothing. Lean back and it returns. The table below lists them all.

The rite's two spells work the same way at the moment you cast them: Consecrate only while you
lean good, Defile only while you lean evil. You keep both spells whatever your score, but casting
the other side's is refused, at no cost.

**Your god.** Alignment is not [piety](piety.md), what your god thinks of you. Your band never
moves your god's opinion by itself: only your deeds do (see
[What pleases your god](piety.md#what-pleases-your-god)).

{{#include generated/alignment-gifts.md}}

You cannot see whether [creatures](creatures.md) are good, neutral, or evil; you learn it from how
they behave. [Magic](magic.md) ([mana](mana.md#how-much-mana-you-have)) does not care where you stand.

See also: [Races](races.md), [Prayer](prayer.md), and [Profane gifts](profane-gifts.md).
