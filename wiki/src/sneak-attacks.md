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
that comes to ×1 there is a plain blow ("It has no vital spot."). They can still be surprised
like anyone, and still be struck flat-footed. The fleshy undead (draugr, ghouls, the drowned,
vampires, mummies) do have vitals.

{{#include generated/surprise-vitals.md}}

## Unaware

- A **creature is unaware of you** while it does not see you: its eyes do not reach you, or it
  has not [noticed](skill-uses.md#being-noticed) you yet. That holds whatever it is hunting: a
  creature that lost sight of you in the dark, or cannot see you while you are invisible, is
  unaware of you even as it searches. A sleeper is always unaware, and so is a
  [mimic](mimics.md) still in disguise.
- **You are unaware of a creature** you have not noticed, or have
  forgotten: creatures sneak up on you too. Each turn you make the noticing check for every foe
  you could see; the table above says how long you keep one in mind once it is out of sight. An
  attack on you makes you notice its attacker. So a creature you cannot see surprises you with
  its first blow only, until you have forgotten it again. A creature struck from the dark, on the other hand, stays unaware of
  whoever struck it, so each shot from the dark catches it unawares again.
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
  attack. If it had noticed you before and only lost sight of you, it makes no initiative check
  (below): the blow is flat-footed, but it is not left Surprised.

Nothing tells you which creatures have not noticed you, unless you have
[Stalker's eye](class-ranger.md#talent-stalkers-eye) (the [ranger](class-ranger.md)'s, from level 2). With it, look mode says
"unaware of you", and such creatures are drawn with a slow, faint shimmer.

After you attack, though, the attack's own message tells you how it found a target you see (see
[What the attack says](#what-the-attack-says)).

## Caught unawares

An attack that finds its target unaware **surprises** it. That covers a blow, a shot, a throw, or
a [spell](magic.md) that rolls to hit. A hidden [trap](traps.md) also surprises whoever it springs
under: you, if you had not found it, or a creature, since creatures never know where traps are. A
trap springing beside you does not.

- The attack itself is struck **flat-footed**: the target's [Dexterity](stats.md#stat-dexterity)
  and its Dodge count for nothing in its [Defence](combat.md#defence).
- Then comes the **initiative check**. The target rolls 2d12 plus its Dexterity modifier, plus
  what [Wary](talents-exploring.md#talent-wary) and the [Initiative](skills.md#skill-initiative) skill add.
  It must reach 13 plus the attacker's **craft**: 2 for the thief's
  [Sneak attack](class-thief.md#talent-sneak-attack) talent, else none. A trap has no craft. A sleeper or a mimic
  in disguise makes no check: it is always surprised.
- **Made**: "You keep your wits about you." (or "The kobold whirls to face you."). Nothing more
  happens. With [Hair trigger](talents-body.md#talent-hair-trigger), if the attacker is a hostile beside
  you, you strike it at once, before its attack is rolled.
- **Failed**: "You are taken by surprise!" (or, for your attack, "You hit the unsuspecting
  kobold."). The target is
  [Surprised](status-list.md#status-surprised) until it next acts. While Surprised:
  - it stays flat-footed, with no Dexterity and no Dodge in its Defence;
  - it makes no free blow: no riposte, no blow at a foe stepping up or away, no
    [Point-blank shot](weapon-skills.md#weapon-ability-point-blank);
  - its next action takes half as long again. The [Initiative](skills.md#skill-initiative)
    skill saves part of that extra time, and [Cool head](talents-body.md#talent-cool-head) saves all of
    it. That action ends the surprise: "You recover your wits."

{{#include generated/surprise-check.md}}

Your **edge** is your Dexterity modifier plus what Wary and Initiative add. The columns are the
attacker's craft and the difficulty it makes.

### Stunned

The ascetic's [Stunning strike](class-ascetic.md#talent-stunning-strike) leaves a foe it wounds
[Stunned](status-list.md#status-stunned) until it next acts. Stunned is flat-footed just like
Surprised: no Dexterity and no Dodge in Defence, no free blow, and every attack on it is a
[sneak attack](#what-makes-a-sneak-attack). Staggered is not. Its next action also takes half as long again, but
neither [Initiative](skills.md#skill-initiative) nor [Cool head](talents-body.md#talent-cool-head)
saves any of that time. They help against surprise, not against a blow to the head.

### What the attack says

Your own attack that rolls to hit (a blow, a shot, a throw, or a [spell](magic.md)) names its
target by how it caught it, in the attack's own line, hit or miss:

| The target was | The message |
|---|---|
| asleep | "You hit the sleeping kobold." |
| unaware of you, and failed its [initiative check](#caught-unawares) (or a mimic in disguise) | "You hit the unsuspecting kobold." |
| already [Surprised](status-list.md#status-surprised) | "You hit the surprised kobold." |
| [Stunned](status-list.md#status-stunned) | "You miss the stunned kobold." |

These are exactly the times your attack can be a [sneak attack](#what-makes-a-sneak-attack),
except one: an unaware
target that makes its check whirls to face you ("The kobold whirls to face you."), and that line
is all you are told, though the attack was still struck flat-footed. Nothing is said of a target
you do not see, and never a number. A creature's attack on you says nothing of the kind: "You
are taken by surprise!" already tells it.

## Ambushes and the thief

- Usually only the first attack of a fight finds the foe unaware. A foe that failed its
  [initiative check](#caught-unawares) is still Surprised, and so flat-footed, for your next
  blow. One that made it is not.
- The thief's [Lurk](class-thief.md#talent-lurk) waits in ambush: a hostile that steps up beside
  you takes your blow at once, caught unawares unless it was already hunting you.
- [Exploit](openings.md#exploit) is a sneak attack whatever the foe knows, but it does not
  surprise the foe.
- [Vanishing act](class-thief.md#talent-vanishing-act) leaves you light on your feet after a sneak
  attack that kills.
- Every sneak attack that hits gives the thief an [opening](resources.md#resource-openings), if
  it is on their [mark](openings.md#the-mark) or they have none.
- Two weapon abilities trigger on a sneak attack that hits, anyone's:
  [Knife in the dark](weapon-skills.md#weapon-ability-knife-in-the-dark) and
  [Hunter's shot](fighting-styles.md#style-ability-hunters-shot).

## The skills

This table shows what [Initiative](skills.md#skill-initiative) and
[Stealth](skills.md#skill-stealth)'s Hide give at each value. Warriors, rangers,
ascetics, berserkers, bards, and thieves train Initiative (see
[Which skills you start with](skills.md#which-skills-you-start-with)).

{{#include generated/surprise-ladders.md}}

## Creatures

Creatures make sneak attacks by the same rules: a barrow spider biting you before you have
noticed it does twice the harm. Some are good at surprise besides: they may have an Initiative of
their own, or a sharp eye for noticing you.

A few creatures **lurk**. One that sees you waits where it stands instead of coming at you, and
attacks once you come beside it. If it can shoot or cast, it does that from where it stands. Once
it is hurt, it hunts like any other.

The creatures with an Initiative of their own, and what it gives them:

{{#include generated/creature-initiative.md}}

The creatures with a sharp eye, those that lurk, and those whose sneak attack is more than everyone's:

{{#include generated/creature-surprise.md}}

See also: [the thief](class-thief.md), [Openings](openings.md), and [Hearing](hearing.md).
