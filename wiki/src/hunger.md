# Hunger

This page has the rules of hunger: how fast it comes and what it does to you. What there is to
eat, how food spoils, and what each corpse gives are on [Food and corpses](food.md).

You have to eat. Your stomach empties as **time** passes, even while you
[rest](resting.md#how-resting-works). Hard work empties it faster: walking,
[fighting](combat.md#hitting), digging, and swimming all cost more than standing still (see
[What you do](#what-you-do)). A bigger body needs more food (see [Your body](#your-body)). The
game measures your food in points of **nutrition**. You never see the count, only how hungry
you are.

{{#include generated/hunger-facts.md}}

## How hungry you are

{{#include generated/hunger-states.md}}

- **Hungry** is a warning: eat soon. Becoming hungry stops a [rest](resting.md#how-resting-works)
  and makes you read the [message](the-screen.md#messages) before you go on (see [What you
  see](#what-you-see)).
- **Weak**: your [Strength](stats.md#stat-strength) and [Dexterity](stats.md#stat-dexterity)
  count for less, both in a fight and in what you can carry (see [Stats](stats.md) and
  [Burden](burden.md)). The [character screen](the-screen.md#character) shows the lowered
  scores. Eating gives them back.
- **Fainting**: now and then you faint from hunger ("You faint from hunger.") and lose a few
  [turns](time.md#what-takes-time) while everything around you goes on.
- **Starving**: your wounds stop [healing](healing.md#how-fast-you-heal), and you lose [hit
  points](hit-points.md#hit-points) as time passes until you eat or starve to death.
- **Satiated** does nothing. **Bloated** slows everything you do, as a
  [burden](burden.md#burden-levels) does, so wait for it to pass (a halfling it never slows: see
  [A halfling's second breakfast](#a-halflings-second-breakfast)), or, as a halfling, smoke it off
  with your [pipe](pipe.md#smoking-it). Eating more than your stomach can hold is
  **overeating**: you may vomit, which leaves you hungry and feeds you nothing.

You cannot choke to death on food.

## Your body

Every character gets a height when they are made, rolled from their [race](races.md). Your
weight follows from that height, your race's build (its *shape*), and your
[Strength](stats.md#stat-strength) and [Toughness](stats.md#stat-toughness). A heavier body
burns more food, though not in proportion: twice the weight burns about 1.7 times as much.

{{#include generated/hunger-races.md}}

The average mass is for the middle of the race's height, with its usual Strength and Toughness.
The resting pace compares that body with an average human's (70 kg, 100%). Your weight in
kilograms is shape × height² (in metres) × bulk, and your pace is (your weight ÷ 70 kg)^¾.

**Bulk** comes from Strength and Toughness together. Each point of the two above 20 adds 1.5% to
your weight, and each point below takes 1.5% off, from ×0.85 to ×1.4. Only your own scores
count: training them makes you heavier, and hungrier. A ring, a potion, or being Weak changes
nothing. The [character screen](the-screen.md#character) tells your height and build in words:

{{#include generated/body-build.md}}

Height is said against your race: under 92% of its average is very short, under 96% short, over
104% tall, and over 108% very tall.

> **Example: a tall, heavy-set human.** A human 186 cm tall with Strength 14 and Toughness 13
> has 7 points above 20, so a bulk of ×1.105. They weigh 24.2 × 1.86² × 1.105 = 92.5 kg, and burn
> food at 123% of an average human's pace.

Your weight also counts on [ice](temperature.md#walking-on-ice): a heavy body breaks thin ice where a light
one crosses.

The [Lean](talents-body.md#talent-lean) talent makes you hungry more slowly (see
[Talents](talents.md)). So does magic that sustains you: its percent comes off how fast your
stomach empties, on top of your body's pace and the talent's (see [Magic items](magic-items.md)).
However much of it you wear, you still get a little hungry.

A ratfolk who eats those who think gets hungry faster as [the
craving](food.md#the-ratfolks-craving) grows. From their hundredth such meal hunger hurts them
twice as hard, the craving takes Lean and every other talent that eases hunger from them for
good, and magic that sustains them does nothing. One of another race who [surrenders to the
hunger](food.md#surrender-to-hunger) goes the same way from their own body's pace, half again as
slowly.

## What you do

Time burns your food at your resting pace whatever you do. Hard work burns its own time once
more, by how much harder than standing still it is:

{{#include generated/hunger-activity.md}}

A [load](burden.md#burden-levels) that slows you makes hard work harder still: Burdened
multiplies its intensity by 1.25, Strained and Overloaded by 1.5. The work also takes that much
longer. Waiting or resting under a load costs nothing more. A step on the
[overworld](overworld.md#travel) is a walk across the whole square, so a day of travel burns
two and a half days' food at rest. With [Lean](talents-body.md#talent-lean), nothing counts as
harder than walking.

> **Example: a day's mixed work.** Take 20 actions of 6 seconds each: 12 steps, 5 blows, 2 waits,
> and a swimming stroke. Their intensity averages ×3.15, so an average human burns 0.315 points
> an action. A loaf of bread (800 points) feeds them for about 2,540 such actions. From the start
> of a run (3,600 points) they are hungry (below 1,440) after about 6,860.

## A halfling's second breakfast

[Halflings](races.md#race-halfling) are small but eat like a human: their talent doubles their
small body's pace. Every halfling has the talent [Second breakfast](talents-origins.md#talent-second-breakfast) from
the start:

- **A big appetite.** They get hungry twice as fast as their body alone would.
- **Bloated never slows them.** They act at their usual pace however full they are.
- **They hold twice as much.** A halfling overeats only past 13,000 points of nutrition, where
  anyone else does past 6,500. The states are the same for everyone: a halfling is Bloated from
  5,500 points too, so they can stay Bloated far longer. A food ration (1,500 points) takes a
  halfling from the edge of Bloated to the top in five meals.
- **A full belly trains them.** While a halfling is Bloated, every 10 points of nutrition they
  digest (about 9 minutes of rest for an average halfling) give each
  [stat](stats.md#raising-your-stats) a 5 % chance of a training mark. That is about 8 marks a
  stat for each day spent Bloated at rest: slow beside the price of a point, but it comes while
  resting, walking, or doing anything else, and hard work digests faster. From 13,000 points an
  average halfling at rest stays Bloated for 7,500 points, about 5 days.

Talents that change how fast you get hungry change how fast a halfling digests, and so how often
the marks come. [Gourmand](talents-body.md#talent-gourmand) still stops a halfling short of
Bloated, so a halfling who takes it gives up the marks.

## What you see

- The [status bar](the-screen.md#the-screen) shows how hungry you are unless you are not hungry
  at all: `Hungry`, `Weak`, `Fainting`, `Starving`, `Satiated`, or `Bloated`. From `Hungry` on,
  the word gets more urgent as it worsens: `Hungry` in mild yellow, `Weak` in strong orange,
  `Fainting` and `Starving` in alarming reds. On a narrow screen it is never dropped, and
  `Satiated` and `Bloated` are among the last things to go (see [The
  screen](the-screen.md#the-screen)).
- A [message](the-screen.md#messages) tells you when it changes: "You are getting hungry.",
  "You feel weak from hunger. You should eat soon.", "You feel faint from hunger. Eat now, or you
  will starve!", "You are starving! Eat, or you will die!", and when you eat, "You are no longer
  hungry.", "You feel satiated.", "You feel bloated."
- **Getting hungrier stops you.** When you become `Hungry`, `Weak`, `Fainting`, or `Starving`,
  the game waits at `--more--` until you have read it, even if the message fits on the line. A
  held key does not walk you past it.
- **A journey asks first.** A step on the [overworld](overworld.md#travel) takes much longer
  than a step anywhere else. While you are `Fainting` or `Starving`, every step there asks
  whether to go on. Staying takes no time, and `Esc` stays. The question depends on how hungry
  you are, not on whether this step would kill you. With [Long fast](talents-body.md#talent-long-fast)
  you are asked too.

To eat, see [Food and corpses](food.md).

See also: [Resting](resting.md), [Healing](healing.md), and [Burden](burden.md).
