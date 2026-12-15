# Piety

Your god keeps an opinion of you. Deeds your [faith](character.md#your-faith) prizes raise
it, and deeds it hates lower it. Your [prayers](prayer.md#the-price) spend it, and
[heresy](altars-forges-springs.md#heresy-the-other-sides-altar) at the other side's altar tears
300 of it away at a time. [Worship](#worship) at your god's altar adds a little, and
[offerings](altars-forges-springs.md#offerings) laid on it buy some. Nothing else
moves it: time passing does not, and it never drifts back on its own. The game never shows the number: the
[character screen](character.md#seeing-who-you-are) shows a word instead, your **standing**.

The opinion is a score from −200 to 5000. No deed takes it further. (The score could hold up to
100 000 either way; that room is left empty on purpose.)

Piety is not [alignment](alignment.md). Alignment is what you are, and the world reacts to it.
Piety is what your god thinks of you, and your god reacts to it. A Saintly ratfolk can still
displease the Never-Full.

## Your standing

Your standing is one of seven words. Your [prayers](prayer.md) read it: at Heard or better your
god answers, and each answer costs some of your piety (see [The price](prayer.md#the-price)). One
that has gone silent, Unheard or Shunned, does not hear you at all. Any score below 0 is silence.

{{#include generated/piety-bands.md}}

When your standing changes, you feel it, in your faith's own words ("The Light is far from
you."). While it is not Heard, Pray in the [abilities menu](abilities.md#the-abilities-menu) ends
with the same words, so you know before you spend the turn.

The Frogs Beyond keep no opinion. The Big Ones keep one, but count no deeds: a goblin of theirs
starts Heard, and once their prayer is spent only [worship](#worship) and
[offerings](altars-forges-springs.md#offerings) bring them back.

If your god's opinion of you is gone, 0 or less, and you pray at an altar of the other side
of a church that would have you, you leave your god for that church (see
[Heresy](altars-forges-springs.md#heresy-the-other-sides-altar)). Its opinion of you is then
the one that counts.

## Gifts

Some gods give gifts. When your [standing](#your-standing) with your own god rises to a band
that holds a gift, you gain it at once ("You gain Smite."), whatever your class. Reach a band
by a leap and you gain the gifts of the bands below it too. When you take up a faith, you gain
the gifts of the band you stand at: the Howl gives [Rage](rage.md) to everyone it takes in.

A gift is yours to keep. If your god's opinion falls again, you lose nothing. A goodly gift
works only while your [alignment](alignment.md#what-it-changes) is good: it stays yours, but
it does nothing until you lean good again.

{{#include generated/piety-gifts.md}}

## What pleases your god

Every faith of the Light counts the same deeds, and every dark faith counts its own. Each faith
then adds deeds of its own, or counts a shared one differently. A deed's worth is added whole,
however high or low your score already is.

What every faith of the Light counts:

{{#include generated/piety-deeds-goodly.md}}

What every dark faith counts:

{{#include generated/piety-deeds-wicked.md}}

What each faith adds. "In place of" gives the shared worth a faith's own replaces; a worth of 0
means that faith does not count the deed at all.

{{#include generated/piety-deeds-faiths.md}}

### Kills

A kill counts first as the kind of kill it is, from the tables above. Then each kind of creature
the victim was adds its own worth, and some gods count the state you were in. All of it is added
together, once. A plain kill of a hostile creature counts for nothing with most gods.

{{#include generated/piety-kills.md}}

The Howl counts only kills made while [Raging](status-list.md#status-raging).

## Where you start

You start with no [faith](character.md#your-faith), so no god has an opinion of you yet. When
you take up a faith, your new god's opinion starts at 0, for a priest or a paladin too. A
berserker starts in the Howl's faith, and at 0:

{{#include generated/piety-start.md}}

Waiting changes nothing. A god you have angered stays angry until you do what it likes, and a
god you have pleased stays pleased until you do what it hates.

> **Example: a priest of the Mynster.** A human priest takes up the Mynster's faith and starts
> at 0, and the Light is glad of them from 250: 250 points away. Each consecration of an unholy
> place is worth 10 to the Mynster, so 25 consecrations bring them there.

> **Example: a warrior who sins.** A warrior of the Mynster starts at 0. They eat the flesh of
> a thinking creature, which the Mynster counts -12, and they are Unheard. Waiting does not help.
> Two consecrations, worth 10 each, bring them to 8, and they are Heard again.

## Worship

Pray at an [altar of your own faith](altars-forges-springs.md#an-altar-of-your-own-faith) when
nothing ails you that your god would mend, and you worship instead ("You worship."). You also
worship there when your god has gone silent, [Unheard or Shunned](#your-standing): it mends
nothing, but it takes your worship.

Worship takes the time of a prayer and costs nothing. It adds no
[strain](prayer.md#strain) and never brings [divine wrath](prayer.md#divine-wrath).

{{#include generated/piety-worship.md}}

Only the first worship of a day counts, from 06:00 one day to 06:00 the next. Worship
again the same day and you hear "Your god has had your worship today." Once your piety reaches
the cap, worship gives nothing more, and you hear "Your god has all it wants of your worship."
Above the cap only deeds raise it.

Worship works however far your god has turned from you. It is the way back from silence, a day
at a time.

A goblin of the Big Ones worships at the Big Ones' own crude altars. Anywhere else, a
prayer with nothing to answer is still refused, and a silent god still says nothing.

> **Example: a warrior who worships.** A warrior of the Mynster starts at 0. They eat the flesh
> of a thinking creature, which the Mynster counts -12, and they are Unheard. Each morning they
> worship at a hallowed altar, for 10 each time. After two days they stand at 8, and they are
> Heard again.

## Anointed

A [paladin](class-paladin.md#abilities) is Anointed: every gain in piety is 25 % more, rounded
down. A gain of 3 or less is not raised at all. It counts for every gain: [deeds](#what-pleases-your-god),
[kills](#kills), [worship](#worship), and [offerings](altars-forges-springs.md#offerings). Worship
still stops at its cap. A loss is never made bigger, and the [price](prayer.md#the-price) of a
prayer is the same.

> **Example: a paladin of the Mynster.** A paladin of the Mynster starts at 0. A consecration,
> worth 10 to the Mynster, brings them 12. Their worship brings 12 a day instead of 10. Offerings
> worth 100 gold, which buy 10 piety, bring them 12. A deed worth 3, such as making peace, still
> brings 3.

## What piety does not touch

Piety never takes anything away from you, and nothing the story needs asks for it. It bars no
quest, no shop, and no way forward.

It does not touch the [ratfolk's craving](food.md#the-ratfolks-craving) either. The Never-Full
counts the meals the craving feeds on, but her opinion comes and goes with them, while the
craving never goes back.
