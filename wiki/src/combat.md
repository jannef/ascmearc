# Combat

Fights are decided by dice: two twelve-sided dice for every attack. Every blow is rolled. It can
miss, it can hit hard, and it hurts. Whatever loses all its [hit points](hit-points.md#hit-points) dies. That goes for you too, and
[death](hit-points.md#death) is final. How hit points work, how they come back, and what happens when you die is on
[Hit points and death](hit-points.md), and stances, free blows, and stamina are on
[Stances, free blows, and stamina](stances.md).

You attack by moving into a hostile creature (see [Controls](controls.md)), which takes a [turn](time.md#what-takes-time).
You can also shoot or throw from afar with `t` (or `T`; see
[Ranged combat](ranged.md)).

Each attack that hits trains the [weapon skill](weapon-skills.md) it uses and the [fighting style](fighting-styles.md) you fight in. Your
[values](weapon-skills.md#raising-a-weapon-skill) in them help you hit, hurt, and defend. With a [weapon in each hand](fighting-styles.md#two-weapons), an attack up close is a
blow with each. Creatures fight each other and you by the same rules (see [Creatures](creatures.md)), and
casters cast the same [spells](magic.md#the-spells) you do (see [Spells](creature-tricks.md#spells)).

## Hitting

An attack rolls two twelve-sided dice and adds them, for 2 to 24, most often around 13. It hits
when that roll plus the attacker's bonus to hit reaches the target's **[Defence](combat.md#defence)**.

- Up close, your **[Strength](stats.md#stat-strength)** helps you hit. When shooting, your **[Dexterity](stats.md#stat-dexterity)** does. With a
  [finesse weapon](#finesse-weapons) up close, Dexterity helps you hit and Strength does not, even if your Strength is
  higher. Some weapons are easier to hit with than others, and your [value](weapon-skills.md#raising-a-weapon-skill) in the weapon's
  [skill](weapon-skills.md) helps more the more you have trained.
- **Two ones always miss, and a roll of 22 or better always hits.** 22, 23, and 24 are 6 of the
  144 ways the dice can fall, about one blow in 24. However high a Defence climbs, some blows
  still land.
- The sum of two dice gathers around the middle. So each point of bonus or Defence matters most
  when the odds are close, and little when they are long either way:

{{#include generated/hit-chances.md}}

The first column is the target's Defence minus your bonus to hit: what the dice must reach.
Against an unarmoured, ordinary target (Defence 10), an attacker with no
bonus hits three times in four.

> **Example: a dwarf warrior against a kobold.** Balgrim, a level 1
> [dwarf](races.md#race-dwarf) [warrior](class-warrior.md), has Strength 14 and 20 in
> [Long blades](weapon-skills.md#weapon-skill-long-blades), and swings a long sword (1d9, no bonus
> to hit of its own) at a [kobold](creatures.md#creature-kobold) with no armour.
>
> - **Their bonus to hit:** +2 for Strength 14 ([modifiers](stats.md#modifiers)), +1 for 20 in
>   Long blades ([what a value gives](weapon-skills.md#what-a-value-gives)): **+3**. The character
>   screen shows "+3 to hit, 1d9+3 slashing or piercing".
> - **What the dice must reach:** the kobold's Defence is 11 (10, and +1 for its Dexterity 13),
>   so the dice need 11 − 3 = **8**.
> - **Their chance to hit:** 123 of the 144 rolls make 8 or more: **85.4%**.
> - **Their damage:** 1d9, +2 for Strength, +1 for their skill: **4 to 12**. The kobold has 6
>   [hit points](hit-points.md#hit-points), so seven hits in nine kill it outright.
> - **A critical:** the long sword threatens on 20 to 24, 15 rolls in 144 (10.4%). The
>   second roll needs 8 again, so 85.4% of those threats confirm, and the damage is rolled
>   twice and added: 2d9+6, 8 to 24.

The game never shows you the rolls. But the [character screen](character.md) (`@`) shows your own
attacks beside your stats:

- the blow of your main hand (or bare hands);
- your off hand's blow, when you fight with two weapons;
- the shot or throw of your [missile weapon](ranged.md#getting-ready), with its range in steps.

Each shows its bonus to hit and its [damage](combat.md#damage) (`+4 to hit, 1d8+2 slashing`). These count
everything that goes into the attack as you stand now: your [stats](stats.md), your values in its
weapon skill and in the [fighting style](fighting-styles.md) you hold it in, [two-weapon](fighting-styles.md#two-weapons) penalties, your [stance](stances.md#stances), your
[talents](talents.md), and the magic you know about. A [magic item](magic-items.md)'s unknown powers count only once it is
[identified](magic-items.md#unidentified-items). Anything that depends on the moment, such as striking from hiding or being
dazzled, is left out.

This is exactly how an attack is rolled, and what adds up to its bonus to hit and its damage:

{{#include generated/to-hit.md}}

A creature's attacks add up the same way. Their numbers are on
[Creatures in numbers](creature-numbers.md#attacks).

## Finesse weapons

A finesse weapon's blows are guided by [Dexterity](stats.md#stat-dexterity) instead of [Strength](stats.md#stat-strength). Its bonus to [hit](#hitting) up close is
your Dexterity modifier, even when your Strength is higher. Strength still adds to its
[damage](#damage).

{{#include generated/finesse-weapons.md}}

## Defence

Your **Defence** (shown as `Dv` on the [character screen](character.md), `@`) is 10 plus what
protects you. It comes in kinds:

- **Dexterity**: quick feet, your [Dexterity](stats.md#stat-dexterity) modifier (see [Stats](stats.md#modifiers)). A clumsy
  character's Defence is below 10. Heavy armour limits how much Dexterity can add (see the table
  below), and so does a heavy load: at most +3 when you are [burdened](burden.md#burden-levels), +1 when strained,
  nothing when overloaded (see [Burden](burden.md)). The lower limit counts.
- **Armour**: what you wear on your body.
- **Shield**: a [shield](objects.md#class-shields) in your off hand. Your [value](weapon-skills.md#raising-a-weapon-skill) in [Sword and Board](fighting-styles.md#style-sword-and-board) adds more, with a weapon
  in the other hand. In [Two Shields](fighting-styles.md#style-two-shields), you hold a shield in each.
- **Parry**: a weapon that turns blows aside, such as the quarterstaff, plus your skill with the
  weapon you wield (blades, spears, and staves), plus your value in [Duelist](fighting-styles.md#style-duelist) or [Staff Fighter](fighting-styles.md#style-staff-fighter) while
  you fight that way. Parry counts against blows only. An [arrow](ammunition.md), a bolt, or a thrown thing is not
  parried, except by a duelist at 100 (Measure, see [Fighting styles](fighting-styles.md#what-a-value-teaches)), and except
  against a shot from beside you ([Distance](ranged.md#distance)).
- **Natural**: a creature's hide, shell, or scales. You have none, unless your [race](races.md) or a
  [magic item](magic-items.md) gives you some. Lizardfolk's scales soak blows but do not turn them (see
  [Races](races.md#the-evil-races)).
- **Dodge**: training and magic. The [Dodging](skill-benefits.md) skill adds to it, more the higher it is, and so do
  magic items that make you nimble.
- **Deflection**: magic that turns blows aside: magic items, and the
  [Mage armour](magic.md#spell-mage-armour) spell. All of yours add up into one bonus.
- **Wall**: the stone around an incorporeal creature standing inside a wall
  ([Creatures](creature-bodies.md#incorporeal-creatures)).

Within each kind only the best counts, so two pieces of armour do not add up. Dodge is the one kind
that does add up.

Armour also has **Protection**, which takes [damage](combat.md#damage) off the blows that get through (see
[Protection](#protection) below). Light armour is mostly Defence. Heavy armour is mostly
Protection.

{{#include generated/armour.md}}

Helms, cloaks, gloves, boots, rings, and amulets add to Defence only through their magic (see
Magic items). Magic armour or a magic shield may add more than its base. The
heavier helms, gloves, and boots, and the fur cloak, give [Protection](combat.md#protection).

### Why an attack missed

When an attack misses, the message says why, as far as you saw it:

- A roll so poor it would have missed a target standing still in no armour at all is a plain
  miss: "The kobold misses you."
- Otherwise your Defence turned it. One kind is picked, more likely the more it adds: "You
  dodge the kobold's spear." ([Dexterity](stats.md#stat-dexterity)), "The kobold's spear glances off your armour.", "You
  block the kobold's spear with your shield.", "You parry the kobold's spear.", "Your sword
  glances off the cave beetle's shell."
- A clumsy character's low Dexterity lowers their Defence, but is never given as the reason for a miss.
- If you do not see the attacker or the target, a miss is just a miss: "Something misses you."

## Criticals

A hit whose dice come up high enough **threatens a critical**. Most weapons threaten on 22 to 24.
Swords and [daggers](weapon-skills.md#weapon-skill-daggers) threaten on 20 to 24 or wider. Each weapon's range is in the [weapons table](#damage).

A second roll against the same [Defence](combat.md#defence) decides. If it would hit too, the critical is
**confirmed**: the damage is rolled again and added. That makes twice in all for most weapons, and
three times for the heavy ones, among them axes, hammers, [spears](weapon-skills.md#weapon-skill-spears), and [bows](weapon-skills.md#weapon-skill-bows) (the weapons table gives
each one's). The message says so: "The kobold hits you hard!" A confirmed critical also opens a
[bleeding](status-effects.md#bleeding) wound (see [Status effects](status-effects.md)).

A critical on a [sneak attack](sneak-attacks.md) stacks with it: the damage is rolled the
critical's multiplier times the sneak attack's, so a ×2 critical on a ×2 sneak attack rolls it
four times. Protection still comes off once.

Some things have **no vitals** to find. Against them a critical's multiplier is one less, never
below ×1: a ×2 critical is a plain hit, a ×3 one rolls the damage twice. A
sneak attack's multiplier is one less too. A threat on them is still
confirmed. A sure critical that comes to ×1 there, from
[Vital strike](weapon-skills.md#weapon-ability-vital-strike), is only a plain blow ("It has no vital
spot."). These are the [incorporeal](creature-bodies.md#incorporeal-creatures) (ghosts and wraiths),
[animated objects](animated.md), and every [creature](creatures.md) tagged elemental, skeleton,
spirit, or construct (the mud golem; [elementals](creature-bodies.md#elementals)). The fleshy undead
(draugr, ghouls, the drowned, vampires, mummies) do have vitals. The full list is under
[Sneak attacks](sneak-attacks.md#no-vitals).

{{#include generated/threats.md}}

## Damage

A hit does the weapon's damage dice, at least 1:

- **Up close**, your **[Strength](stats.md#stat-strength)** adds to the damage, with a [finesse weapon](#finesse-weapons) too. With nothing in your
  hands you hit with your [fists](weapon-skills.md#weapon-skill-unarmed).
- **Shots** do the bow's own damage. [Dexterity](stats.md#stat-dexterity) aims them but adds nothing to the damage. A bow is
  drawn by strength, though: each point of Strength you lack below what the bow needs costs you a
  point to hit and a point of damage.
- Creatures without a weapon bite, claw, or kick, each in its own way.
- Your [value](weapon-skills.md#raising-a-weapon-skill) in the weapon's [skill](weapon-skills.md) adds to the damage, and at higher values widens the
  [critical range](combat.md#criticals).
- A **[shield bash](weapon-skills.md#weapon-skill-shield-bash)** does the shield's own damage (below) plus your Strength. It takes its own
  time, given below the table. Neither a slow great weapon's time nor a quick one's (nor its magic) changes that.

Each weapon has a **tier**: how quick it is in the hand. Knives and daggers are quick, short
blades and the hand axe light, most weapons and every missile weapon standard, and the great
weapons and polearms great. The table gives how long one blow or shot takes at a normal
[pace](turns.md#what-actions-cost), before any [weapon skill](weapon-skills.md) speeds it up. In
the game a weapon's description says "Quick to strike" for the quick and light tiers and "Slow to
strike" for the great one.

A weapon made of another [material](materials.md#materials) than usual swings faster when it is
lighter and slower when it is heavier: by 30% of the change in its weight, at most 15% either
way. A mithril great sword weighs two fifths of a steel one and swings 15% faster (7.8 seconds
become 6.6); an adamantium one weighs half as much again and swings 15% slower. Its description says "Light in the hand" when it is 10% quicker or more, and "Heavy
in the hand" when it is 10% slower or more. The last column shows the quickest and slowest
material each weapon can be found in.

Everything that makes your attacks quicker adds up into one percentage, taken off the blow's
time: your [weapon skill](weapon-skills.md) and your [fighting style](fighting-styles.md), the
[Celerity](affixes.md#suffixes) on your weapon and what you wear, and the talents
[Iron grip](talents-body.md#talent-iron-grip) (with a two-handed weapon) and
[Thrower](talents-fighting.md#talent-thrower) (when you throw). Together they take off at most
50%: no attack takes less than half its weapon's time from training and gear. A dagger blow
(4.2 seconds) that your skill makes 15% quicker, your style 10% more, and Celerity 30% more
would be 55% quicker; it counts as 50%, so the blow takes 2.1 seconds. What slows you or speeds you as a state is
reckoned after that: your [stance](stances.md#stances), rage, being
[hasted](status-list.md#status-hasted) or [burdened](burden.md), and so on.

{{#include generated/weapons.md}}

How each weapon is held, its [weapon skill](weapon-skills.md), how far it can be thrown, and the
few extras: a parry bonus to your [Defence](#defence) while you hold it, and the Strength a bow
needs.

{{#include generated/weapon-handling.md}}

### A shield slows your blows

A [shield](objects.md#class-shields) on your arm makes every blow and every throw beside it
slower. How much depends on its size and its weight: a buckler 2%, a small shield 5%, a large
shield 8%, and a tower shield 10%, plus 2% for each whole kilogram it weighs. So its material
counts: a wooden or mithril shield slows you less than an iron one, a gold or adamantium one
more. A shield never slows you by more than 50%. This comes after your skill, style, and gear
have made the blow quicker, and before your [stance](stances.md#stances) and the rest.

[Sword and Board](fighting-styles.md#style-sword-and-board) eases it: at value 100 half of the
slowness is gone, at 50 a quarter. A bash with the shield itself is never slowed by it, and
[two shields](fighting-styles.md#two-shields) have a slowness of their own instead. A long sword
blow (6 seconds) beside an iron tower shield (12 kg, 10% + 24%) takes 34% longer, 8 seconds; at
Sword and Board 100, 17% longer, 7 seconds. In the game, a shield's description says "Slows the
blows and throws beside it" when it slows you by 20% or more.

{{#include generated/shield-slowness.md}}

Messages never give numbers. They say what kind of blow it was: "The kobold stabs you.", "You
slash the giant rat hard!", "The giant rat bites the kobold.", "You cleave the kobold." (see
[Damage types](damage-types.md)).

A **big hit**, one that takes at least a third of the target's [hit points](hit-points.md#hit-points) at once, makes it
[bleed](status-effects.md#bleeding). Some creatures' attacks can [poison](status-list.md#status-poisoned) (see [Status effects](status-effects.md)). Some bites carry a
[disease](diseases.md).

## Protection

[Defence](combat.md#defence) decides whether a blow lands. **Protection** (shown as `Pv` on the
[character screen](character.md), `@`, beside your Defence) takes damage off every blow that does.
Each hit loses between half your Protection (rounded up) and all of it, at random, with every
amount in between equally likely:

{{#include generated/protection.md}}

- **Every piece adds up.** Body armour, helm, gloves, boots, and cloak each add their Protection
  (see the armour table above). So does the magic of *[Hardened](affixes.md#prefixes)* armour (see [Magic items](magic-items.md)).
  Some [talents](talents.md) add to it too, in any armour: [Bulwark](class-paladin.md#talent-bulwark) 2, and [Wild guard](talents-body.md#talent-wild-guard) 2 while [raging](status-list.md#status-raging). The `Pv` on the character
  screen shows your Protection as it is now. A [shield](objects.md#class-shields) gives Defence only. Creatures have their
  own: a [cave beetle's](creatures.md#creature-beetle) shell turns aside much of what hits it.
- **[Criticals](combat.md#criticals) punch through.** A confirmed critical rolls its damage twice (or more) first, and
  the Protection comes off only once.
- **A hit can do nothing at all.** If Protection takes all of its damage, the blow glances off and
  nothing else comes of it: no [blood](hit-points.md#blood), no [bleeding](status-effects.md#bleeding), no [poison](status-list.md#status-poisoned). "Your sword glances off the
  cave beetle's shell.", "The kobold's spear glances off your chain mail shirt." It still landed,
  so it trains your [weapon skill](weapon-skills.md) as a hit does.
- **Some weapons pierce armour**, ignoring part of the Protection of whatever they hit. Their
  description says "Pierces armour", but never how much.

{{#include generated/piercing.md}}

Protection soaks the blows of weapons, claws, and bites, and a [trap's](traps.md) arrows and spears. The blast
of a [fireball](magic.md#spell-fireball), a [lightning bolt](magic.md#spell-lightning-bolt), or a fall into a [pit](traps.md#trap-pit) goes straight through. Protection soaks
**[physical](damage-types.md)** damage only, and a piece may do better or worse against one physical kind: chain
mail turns a blade well and a point badly. [Fire](damage-types.md#damage-fire), [cold](damage-types.md#damage-cold), and the rest go through any armour, and
**[resistances](damage-types.md#armour-and-resistance)** take their share after it.

In the game you never see a creature's Protection, only how its armour turns your blows. The
numbers are on [Creatures in numbers](creature-numbers.md#hit-points-defence-and-resistances).

## Attacking someone who is not your enemy

Moving into a creature that is not hostile does not attack it. But any attack that reaches one
counts, whatever you use: a kick, an arrow, a thrown dagger, a spell, a rod, a cloud you made, or a
blow in [blind fury](rage.md). A miss counts too, and so does a kill.

The game [asks first](controls-prompts.md#prompts): "Really attack the deer?" It asks when your kick, shot, throw,
spell or breath would reach someone you see who is not hostile, or an ally, an area's edge
included. If you answer no, nothing happens and no time passes. It does not ask:

- about someone you do not see;
- when the spell does them no harm, such as a healing touch on the living, or darkness;
- about what follows by chance: lightning that leaps on from its target, or someone who walks into
  your cloud later.

- **One of a town's folk:** the whole town turns on you at the first blow, and never forgives (see
  [The town turns on you](altars-forges-springs.md#the-town-turns-on-you)).
- **Your own [ally](allies.md):** it leaves your side and turns on you. One you summoned still
  fades away when its time runs out.
- **A [shopkeeper](shops.md#theft):** it turns on you, and its shop stops trading.
- **Anyone else who was not hostile** (a deer, a hermit): that one creature turns on you, for
  good. Others of its kind do not care.
- **A creature that was already hostile:** nothing changes.

A training dummy is the one exception: strike it as you like.

Turning someone against you this way does not make them your enemy when you kill them. Killing
them is judged as if they had never turned: a villager is still a peaceful kill, and a deer is
still a hunt (see [Alignment](alignment.md#what-moves-you)). A god who is pleased by the
deaths of foes, such as the Howl, does not count it as a foe's death either (see
[What pleases your god](piety.md#what-pleases-your-god)).

See also: [Stances and stamina](stances.md), [Ranged combat](ranged.md), and
[Sneak attacks](sneak-attacks.md).
