# Sneak attacks

Anyone can make a sneak attack: you, whatever your class, and every creature. Strike a foe that
has not noticed you, or one that is reeling, and the blow does far more harm. The
[thief](class-thief.md) is not the only one who can do it, only the one who finds the most
chances to.

The game never shows the multiplier, the dice, or the odds. It only tells you what came of them.
The numbers are below.

## What makes a sneak attack

An attack that rolls to hit is a **sneak attack** when its target is [unaware](#unaware) of the
attacker, or [Stunned](#stunned). It counts for:

- a blow, at any reach;
- a shot or a throw, only within a few cells (the table below;
  [Long reach](talents-fighting.md#talent-long-reach) adds to it);
- an attack [spell](magic.md) that rolls to hit, by exactly the rules of a shot.

What it does:

- **Its damage is rolled twice and added.** Everything the blow's damage is made of rolls again:
  the dice, [Strength](stats.md#stat-strength), your rank, magic, and the fire or frost a weapon
  adds. [Protection](combat.md#protection) comes off **once**, after, so a sneak attack punches
  through armour.
- **A critical stacks on it.** A confirmed [critical](combat.md#criticals) on a sneak attack
  rolls the damage the critical's multiplier times the sneak multiplier: a ×2 critical on a ×2
  sneak attack is four rolls.
- **The target is flat-footed**: its [Dexterity](stats.md#stat-dexterity) and Dodge count for
  nothing in its [Defence](combat.md#defence) against it.
- **Every blow of a multi-attack counts.** Both hands of a
  [two-weapon](fighting-styles.md#two-weapons) attack, every blow of the ascetic's
  [flurry](class-ascetic.md#talent-flurry), and a creature's several claws and bites in one go:
  if the first blow was a sneak attack, so is each of the others, each rolled and soaked on its
  own.
- **Nothing caps it.** The multiplier is the sum of what you have, and the critical's is the
  weapon's.

{{#include generated/surprise-rules.md}}

> **Example: a dagger sneak critical.** A thief's dagger blow does 1d4+2. She falls on a
> sleeping goblin that wears Protection 4, and the blow is a confirmed critical.
>
> - **The rolls:** the dagger's ×2 critical times the ×2 sneak attack: the damage is rolled four
>   times and added, 4d4+8, **12 to 24**.
> - **Protection:** the goblin's armour takes 2 to 4 off, once: **8 to 22**.
> - The same critical on a goblin that saw her coming is 2d4+4, 6 to 12, less 2 to 4: 2 to 10.

## Growing the multiplier

Everyone starts at ×2. Each of these adds more rolls, for good. A weapon skill's step counts
only for attacks made with that skill: a dagger you throw is a throw, and gets no dagger step.

{{#include generated/sneak-sources.md}}

[Ambusher](talents-exploring.md#talent-ambusher) is open to any class, once your
[Stealth](skills.md#skill-stealth) reaches 50. The thief's
[Improved sneak attack](class-thief.md#talent-improved-sneak-attack) comes at level 32.
[Master thief](class-thief.md#talent-master-thief) makes a sneak attack threaten a critical 2
sooner.

## No vitals

Some things have no vitals to find. Against them the sneak multiplier is one less, and so is the
[critical](combat.md#criticals)'s, each never below ×1. So a ×2 sneak attack and a ×2 critical do
nothing extra to a skeleton, but a ×3 critical is ×2 there. A threat on them is still confirmed.
[Vital strike](weapon-skills.md#weapon-ability-vital-strike), or a master thief's sure critical,
that comes to ×1 there is a plain blow ("It has no vital spot."). They are still struck
flat-footed like anyone. The fleshy undead (draugr, ghouls, the drowned,
vampires, mummies) do have vitals.

{{#include generated/surprise-vitals.md}}

## Unaware

- A **creature is unaware of you** while it does not see you: its eyes do not reach you, or it
  has not [noticed](skill-uses.md#being-noticed) you yet. That holds whatever it is hunting: a
  creature that lost sight of you in the dark, or cannot see you while you are invisible, is
  unaware of you even as it searches. A sleeper is always unaware, and so is a
  [mimic](mimics.md) still in disguise.
- **You are unaware of a creature** you have not noticed, or have forgotten: creatures sneak up
  on you too. Each turn you make the noticing check for every foe you could see; the table above
  says how long you keep one in mind once it is out of sight.
- **Struck, anyone is aware.** A sneak attack shows its target who made it (see
  [After a sneak attack](#after-a-sneak-attack)), and any attack on you makes you notice its
  attacker. So a creature you cannot see sneak-attacks you with its first blow only, until you
  have forgotten it again. A creature you strike notices you and hunts you from then on; but while
  it still cannot see you (you are in the dark beyond its eyes, or invisible), each blow catches
  it unawares again.
- **Invisible**: a creature's eyes do not see you while you are
  [Invisible](status-list.md#status-invisible), unless it is Seeing or has no
  [eyes](creature-bodies.md#minds-and-eyes) ([When you are invisible](creature-tricks.md#when-you-are-invisible)).
- **Noticing**: every time a creature looks around, it makes a check for each foe it could see
  but has not noticed. Your [Dexterity](stats.md#stat-dexterity) and
  [Stealth](skills.md#skill-stealth), the distance, the light on you, and your own light count
  against its [Willpower](stats.md#stat-willpower) and [Spot](skills.md#skill-spot). A creature
  busy with another foe is easier to creep past. The odds are under
  [Being noticed](skill-uses.md#being-noticed).
- **The unseen blow**: your blow at a creature that does not see you finds it unaware: a sneak
  attack, even if it had noticed you before and only lost sight of you.

Nothing tells you which creatures have not noticed you, unless you have
[Stalker's eye](class-ranger.md#talent-stalkers-eye) (the [ranger](class-ranger.md)'s, from level 2). With it, look mode says
"unaware of you", and such creatures are drawn with a slow, faint shimmer.

After you attack, though, the attack's own message tells you how it found a target you see (see
[After a sneak attack](#after-a-sneak-attack)).

## After a sneak attack

The target takes the one attack and is **aware of the attacker** afterwards: no roll, no lost
turn. Your next blow at it is a plain one, unless it is [Stunned](#stunned) or loses track of you
again. A multi-attack counts as one: the target is aware after its last blow.

A hidden [trap](traps.md) that springs under you hurts you as it always does, but it is no sneak
attack: nothing about it catches you off guard.

Your own attack that rolls to hit (a blow, a shot, a throw, or a [spell](magic.md)) names its
target by how it found it, in the attack's own line, hit or miss:

| The target was | The message |
|---|---|
| asleep | "You hit the sleeping kobold." |
| unaware of you (or a mimic in disguise) | "You hit the unsuspecting kobold." |
| [Stunned](status-list.md#status-stunned) | "You miss the stunned kobold." |

These are exactly the times your attack is a [sneak attack](#what-makes-a-sneak-attack).
Nothing is said of a target you do not see, and never a number. A creature's attack on you says
nothing of the kind.

### Stunned

The ascetic's [Stunning strike](class-ascetic.md#talent-stunning-strike) leaves a foe it wounds
[Stunned](status-list.md#status-stunned) until it next acts. Stunned is flat-footed: no
Dexterity and no Dodge in Defence, no free blow (no riposte, no blow at a foe stepping up or away,
no [Point-blank shot](weapon-skills.md#weapon-ability-point-blank)), and every attack on it is a
[sneak attack](#what-makes-a-sneak-attack). Staggered is not. Its next action also takes half as
long again.

## Ambushes and the thief

- Usually only the first attack of a fight finds the foe unaware: after it, the foe is aware
  of you.
- The thief's [Lurk](class-thief.md#talent-lurk) waits in ambush: a hostile that steps up beside
  you takes your blow at once, caught unawares unless it was already hunting you.
- [Exploit](openings.md#exploit) is a sneak attack whatever the foe knows.
- [Vanishing act](class-thief.md#talent-vanishing-act) leaves you light on your feet after a sneak
  attack that kills.
- Every sneak attack that hits gives the thief an [opening](resources.md#resource-openings), if
  it is on their [mark](openings.md#the-mark) or they have none.
- Two weapon abilities trigger on a sneak attack that hits, anyone's:
  [Knife in the dark](weapon-skills.md#weapon-ability-knife-in-the-dark) and
  [Hunter's shot](fighting-styles.md#style-ability-hunters-shot).

## The skills

This table shows what [Stealth](skills.md#skill-stealth)'s Hide gives at each value.

{{#include generated/surprise-ladders.md}}

## Creatures

Creatures make sneak attacks by the same rules: a barrow spider biting you before you have
noticed it does twice the harm. Some are sneaky, and you may not
[notice](skill-uses.md#being-noticed) them until they are beside you. Some have a sharp eye for
noticing you.

A few creatures **lurk**. One that sees you waits where it stands instead of coming at you, and
attacks once you come beside it. If it can shoot or cast, it does that from where it stands. Once
it is hurt, it hunts like any other.

The sneaky creatures, those with a sharp eye, those that lurk, and those whose sneak attack is more than everyone's:

{{#include generated/creature-surprise.md}}

See also: [the thief](class-thief.md), [Openings](openings.md), and [Hearing](hearing.md).
