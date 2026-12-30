# Scrolls

A scroll (`?`) holds one [spell](magic.md#the-spells) or charm. Press `r` to **read** one. A list
of the scrolls you carry opens, and you choose one by its letter (or with the arrows and
`Enter`). Reading takes a [turn](time.md#what-takes-time) and uses the scroll up, as long as you
can [make it out](#making-out-a-scroll).

{{#include generated/scrolls.md}}

## Making out a scroll

Some reads are refused before anything else happens: a scroll with no target, nothing to
identify, or nothing to restore. Those take no time. Otherwise, whether you can make out the
writing depends on one of two things:

- **A spell you know.** If the scroll holds a spell you already know (including one you wrote
  yourself), you simply read it. It still counts as a use of [Decipher
  script](skills.md#skill-decipher-script) if you are trained in it.
- **Every other scroll is a check.** Roll 2d12 and add your
  [Intelligence](stats.md#stat-intelligence) [modifier](stats.md#modifiers), whatever your
  [talents](talents.md) add to its checks, and your points of [Decipher
  script](skills.md#skill-decipher-script). You need 9 + the spell's difficulty ÷ 5, rounded down
  (10 for a scroll with no spell behind it).
  Nobody is refused outright: without the skill it is your Intelligence and talents alone, and
  nothing that raises the skill helps. With enough points the check cannot fail: a starting
  wizard reads the scroll of light 134 times in 144, and a reader with Intelligence +3 and
  Decipher script 90 (+7) reads every scroll of difficulty 19 or less for certain.

If you make it, the scroll works as described below. If you fail, you are told "The writing
swims before your eyes.". The [turn](time.md#what-takes-time) is spent, you keep the scroll, a
[label](#unknown-scrolls) stays unknown, and nothing else happens. You may try again at once.

Every check, made or failed, earns those trained in Decipher script [training
marks](skills.md#improving-a-skill) in it. Every scroll
you read and use up, check or not, earns a few more. Reading a scroll trains no
[Spellcraft](skills.md#skill-spellcraft): only casting does.

{{#include generated/decipher-chances.md}}

### Deciphering a scroll unread

If you are trained in [Decipher script](skills.md#skill-decipher-script), the **Decipher**
[ability](abilities.md) lets you work out a scroll you carry without reading it, as long as you
have not [identified](#unknown-scrolls) its kind yet. It takes ten minutes. A creature coming
into view, or a blow, stops it, and then nothing comes of it.

After the ten minutes you make the same check as for reading, with the same rules: a scroll of a
spell you know is made out at once. If you make it,
you learn the kind: every scroll of that kind shows by its name from now on, and you keep this
one, unread. If you fail, the ten minutes are gone and the scroll stays a label. You may try
again. Every check earns [training marks](skills.md#improving-a-skill) in Decipher script, just as
reading does.

## When a creature reads

A creature that carries a scroll may read it at you. [Cultists](creatures.md#creature-cultist) are
the ones to watch: some carry a fireball or a frost. A [thief](creature-tricks.md#thieves) may read
a scroll it took from you. A scroll it read does not fall where it dies.

It always knows what it carries, and it reads for the same reasons a creature casts its own
[spells](creature-tricks.md#spells):

- **Below half its [hit points](hit-points.md#hit-points)**, a scroll that heals. It may heal a
  friend beside it too.
- **To make itself stronger or safer**, if it is not so already.
- **Against you**, a scroll that harms or hinders, when you are in reach. It never reads one whose
  area would catch a friend. After an area scroll it waits a while before the next.

It must [make the scroll out](#making-out-a-scroll) as you must, and it tries only one it would
make out more often than not. If it fails, it has lost its turn and still has the scroll. Beasts
never read, nor does anyone who is [Silenced](status-list.md#status-silenced). Scrolls that call
creatures, teleport, identify, or cure a disease are of no use to a creature, and so are the scroll
of restoration and [those that change an item](#scrolls-that-change-an-item).

If you see a creature read a scroll, you learn its kind: "The cultist reads a scroll labelled
ZUNBAR. It is a scroll of fireball."

## Unknown scrolls

A scroll you have never read shows a **label** instead of its name: "a scroll labelled ZUNBAR",
in the same plain colour as every other unknown scroll. Each kind of scroll has its own label.
The labels are made up anew for each character and stay the same for their whole life, so two
scrolls labelled ZUNBAR are always the same kind. The label shows everywhere: in your
[pack](objects.md#your-pack), on the floor, in a [shop](shops.md), in [look
mode](controls-prompts.md#look-mode), and in what you are told.

You learn what a kind of scroll is, for good, in any of these ways:

- **Read one.** "You read the scroll labelled ZUNBAR." "It is a scroll of fireball." From then
  on every scroll of fireball shows by its name. Reading an unknown scroll is a gamble: a spell
  scroll is aimed first, and a [fireball](magic.md#spell-fireball) aimed near you may catch you
  too.
- **Read the [scroll of identify](#the-scroll-of-identify) on it** (below). You know the scroll
  of identify itself once you have read your first one.
- **[Merchant's eye](skill-uses.md#looking-things-over)**, once your
  [Appraise](skills.md#skill-appraise) is 50, used on it from the abilities menu, tells the scroll
  for what it is, as the scroll of identify would.
- **An appraisal.** Factor Wulfrun in Cēaptūn identifies everything you carry for 100
  [gold](shops.md#money) per [unidentified](magic-items.md#unidentified-items)
  [stack](objects.md#piles) (see [Services](npcs.md#services)).
- **Your [starting kit](starting-kit.md).** You know the scrolls you start with, including a
  caster's random ones.

Knowing what a scroll is does not teach you its spell. No scroll does: the spell's
[grimoire](learning-spells.md#learning-a-spell) teaches it. A scroll that cannot be read, such as a sealed
letter, has no label and is known on sight. A [shop](shops.md#prices) charges its true price for
an unknown scroll.

## Spell scrolls

Every [spell](magic.md#the-spells) comes on a scroll of its own: a scroll of [magic
missile](magic.md#spell-magic-missile), of [haste](magic.md#spell-haste), of
[web](magic.md#spell-web). Reading one casts its spell once, as if you cast it yourself, with
its [shape](spellcasting.md#shapes), its resolution, and its [damage](combat.md#damage) as given
in the [spell's row](magic.md#the-spells).

It casts at the rung the scroll's row gives (the table's "Casts at"), which for most scrolls is
the base. Your stats do not grow a scroll's damage or healing, but its reach and how long it
lasts are yours, as for your own casts. [Scroll adept](class-wizard.md#talent-scroll-adept) takes it
a rung up.

A scroll is **free of [mana](mana.md#spending-it)**. Anyone can try one, even a
[warrior](class-warrior.md), by making [the check](#making-out-a-scroll). A spell on yourself
([Haste](magic.md#spell-haste), [Willow's sway](magic.md#spell-barkskin),
[Mage armour](magic.md#spell-mage-armour), [Blessing](magic.md#spell-blessing)) is read at once. Any other spell is aimed first, as below.
[Mend](magic.md#spell-mend) and [Cure wounds](magic.md#spell-cure-wounds) are aimed at the
creature beside you that you want to heal, or at yourself.

Scrolls of easier spells (a lower [difficulty](magic.md#spell-difficulty)) are found sooner and
more often: cantrips from the first floors, and spells of difficulty 19 and 20 from
[item level](affixes.md#base-items) 6 (see the table above). [General stores](shops.md) also lay out low levels more often than high
ones.

### Fireball, frost, and lightning

The scrolls of [fireball](magic.md#spell-fireball) (a rung up: 6d6),
[lightning](magic.md#spell-lightning-bolt) (two rungs up: 8d6), and [frost](magic.md#spell-frost)
(its base: 4d6) cast their spells as any spell scroll does. They reach as far as the spell would
when you cast it.

An aimed scroll is aimed like a [shot](ranged.md#shooting-and-throwing) (see
[Aiming](controls-prompts.md#aiming)). After you choose the scroll, a cursor appears on the map. It
starts on your last target (a creature you still see) if it is within range, otherwise on the
nearest [hostile](creatures.md#factions) [creature](creatures.md) you see within range, otherwise on you. `Tab` moves
it from creature to creature, and the movement keys move it anywhere. `Enter` (or `r` again)
reads the scroll at the cursor, and `Esc` puts it away unread. A cell out of reach is marked "Out
of range.", and the scroll is not used.

- **Fireball** and **frost** fly along the dotted line, like a
  [missile](ranged.md#where-a-missile-goes). They burst on the cell you aimed at, on the first
  creature in the way, or just short of a wall. The burst catches everyone within its radius,
  including you if you stand that close. When you aim so near that it might, a window asks
  first: `The fireball may catch you too. Read the scroll of fireball anyway?`, with **Read it**
  (`y`), **Aim again** (`n`), and **Don't read it** (`Esc`, chosen at first). With the
  [talent](talents.md) [Scroll savant](talents-mind.md#talent-scroll-savant) your own bursts never
  catch you, and nothing asks.

  A fireball blows apart the softer [walls](terrain.md#walls) it reaches and [melts
  ice](temperature.md#walking-on-ice), and whoever stands on the ice [falls
  in](temperature.md#falling-in). Frost freezes the [water](terrain.md#water) it reaches into ice
  that holds a laden person (see [Temperature and ice](temperature.md)).
- **Lightning** runs from you along the line through the cursor and on beyond it, striking
  everyone on it, until it hits a wall or the end of its reach. It never strikes you.

These three never roll [to hit](combat.md#hitting): they hurt everyone they reach. A spell
scroll of a ray, such as [ray of frost](magic.md#spell-ray-of-frost), does roll to hit as the
spell does, with your Dexterity.

Unlike a trap's spell, a spell you read is **yours**. What it kills earns you
[experience](experience.md) and counts for your [quests](quests.md), and a
[shopkeeper](shops.md#theft) it hurts turns on you. A scroll that kills you is named on the
[death](hit-points.md#death) screen ("Killed by their own scroll of fireball"). The explosion and
the thunder are heard like any noise (see [Hearing](hearing.md)). Spells cannot be read on the
[overworld](overworld.md#travel).

### Reading faster, and keeping the scroll

Reading a scroll uses it up, but scholars do better (see [Talents](talents.md)). [Scroll
savant](talents-mind.md#talent-scroll-savant) reads in half the time, and together with the
[wizard](class-wizard.md)'s Scroll adept in a quarter, but no less. With [Spell
recall](talents-mind.md#talent-spell-recall) on top, one read in four leaves the scroll as it was:
"The writing does not fade from the scroll."

## The scroll of identify

When you read the scroll of identify, a second list opens. It holds the unidentified items you
carry (see [Magic items](magic-items.md)), the scrolls you carry that show only their label, and
the wands and rods you do not know, a wand's charges included (see
[Wands](wands-and-rods.md#wands)). Choose one, and from then on you know what it is: "This is a
Sharp dagger of the Lynx!", "This is 2 scrolls of lightning!" (and every scroll of lightning
shows by its name). If nothing is unidentified, the list says so and you keep the scroll.

It is [made out](#making-out-a-scroll) like any other scroll, as a spell of difficulty 14. If the
writing swims, you keep the scroll and learn nothing about what you chose.

Reading it casts the spell **[Identify](magic.md#spell-identify)** for you, free of
[mana](mana.md#spending-it). The grimoire of identify teaches the spell for good (see
[Magic](learning-spells.md#learning-a-spell)). Cast for [mana](mana.md#how-much-mana-you-have), Identify is
dear at 60 mana, so only an experienced caster can afford it (see [Magic](magic.md#what-a-spell-costs)).

The scroll of identify is the most common scroll. It turns up more often than any other in
[loot](magic-items.md#finding-them), and every [general store](shops.md) in the
[dungeons](dungeons.md) has a [stack](objects.md#piles) of them.

## The scroll of restoration

The scroll of restoration casts no spell. Read it (it is [made out](#making-out-a-scroll) as a
spell of difficulty 8) and it works on you at once. Every point of [stat
damage](diseases.md#stat-damage) you carry mends, and every point that [drains](stats.md#drained-stats)
took comes back ("You feel your strength return.", one line for each stat). It does what Sister
Hild's mending in Cēaptūn does (see [Services](npcs.md#services)), but wherever you are.

It works even with a [disease](diseases.md) still on you, though the disease may damage the stat
again. With nothing to restore, it is not read ("There is nothing to restore."), and you keep it.
As no spell is behind it, it has no [grimoire](learning-spells.md#learning-a-spell).
It is rare, found from [item level](affixes.md#base-items) 8, and dear (see the table above).

## Scrolls that change an item

Six rare scrolls change an item you carry, worn or not. They cast no spell, so they have no
[grimoire](learning-spells.md#learning-a-spell), and nobody can [write](#writing-scrolls) one. They
are [made out](#making-out-a-scroll) as a spell of difficulty 8.

| Scroll of | Read it on | What it does |
|---|---|---|
| tempering | a weapon, armour, or shield of any material | makes one sure [improvement](altars-forges-springs.md#forges), up to Masterwork, or mends the damage if it is damaged |
| kindling | a plain item | makes it [magic](magic-items.md#rarity), with one affix |
| recasting | a magic item | rolls its affixes anew, as many and of the same kinds |
| ennobling | a magic item | makes it rare: it keeps its affixes and gains more, to 3 or 4 in all |
| quickening | a magic item with one affix, or a rare one with three | adds one affix |
| heightening | a magic or rare item | raises one of its affixes, at random, by one [tier](affixes.md#prefixes) |

Kindling, recasting, ennobling, and quickening show you three results, and you keep one. The scroll
is spent as they show, and you must pick before you do anything else. An item with little left to
roll may show fewer. They roll at the item's own [item level](affixes.md#base-items) or that of the
place you read in, whichever is higher, and never give a [curse](magic-items.md#cursed-items).

Heightening is the only way to a tier above the fourth. It works whatever the item level, up to the
affix's last tier. It never picks a curse, and the affix's value never falls. Many low tiers give
the same bonus, so you may need several scrolls to see a change.

You must know an item's magic before these scrolls work on it; only tempering does not ask, and it
[identifies](magic-items.md#unidentified-items) the item too. None of the six changes a
[quest](quests.md)'s object or a [unique item](magic-items.md#unique-items). Tempering does nothing
for ammunition or jewellery; the others work on a whole [stack](objects.md#piles) of arrows at once,
while tempering works on one of a stack.

You find them where you find any loot, and the scroll of heightening is the commonest: a whole game
holds about 18, and about a dozen of the other five together. [Shops](shops.md) hardly ever
have one, and then a single scroll. No quest asks for one.

An unknown one is not wasted: reading it tells you what it is, and you keep it. Then you may read it
again on an item of your choice.

## Writing scrolls

A **blank scroll** is paper with nothing on it. It is never labelled, it is known on sight, and
it weighs 50 g and is worth 15 gold. Read it and nothing happens ("There is nothing written on
it."), and you keep it.

Anyone who knows a spell can write a scroll of it on a blank scroll, with
**[Scribe](abilities.md#ability-scribe)** in the abilities menu. No class or talent is needed:
a spell you learned from a [grimoire](learning-spells.md#learning-a-spell) counts, and so does
one your class gave you. Choose Scribe and a list of the spells you know opens, sorted by school,
each with what writing it costs you in [mana](mana.md#spending-it) and how long it takes. Choose
one, and you write its scroll on the first blank scroll you carry. Only spells that have a
scroll can be written (every spell in the game has one).

- **The price** is three times the spell's mana. That is what casting it would cost you before
  [Frugal caster](talents-mind.md#talent-frugal-caster), with your armour, School focus, and
  Brimming counted, and then Frugal caster cuts the whole. It is spent at the end, whatever
  comes of the writing.
- **The time** is the time reading the spell's grimoire takes: 100 turns at difficulty 8 plus 20
  for each point above it, or 10 minutes plus 2 a point at a normal pace. Magic missile takes 16
  minutes and Fireball 32. [Quick study](talents-mind.md#talent-quick-study) does not shorten it.
- **If you are interrupted** (a creature coming into view, anything said, a blow), you stop
  writing. The time is lost, but you keep the blank and the mana.
- **At the end, one check** decides whether the words take. It is the same check as learning the
  spell (see [Learning a spell](learning-spells.md#learning-a-spell)): 2d12 plus your
  [Intelligence](stats.md#stat-intelligence) modifier, your
  [Decipher script](skills.md#skill-decipher-script)'s study points, the spell's
  [school skill](schools.md#school-skills), and Quick study's +2, against the spell's
  [difficulty](magic.md#spell-difficulty). A spell you could learn for certain, you write for
  certain.
- **Made**, the blank is used up and you have the scroll: "You write a scroll of fireball."
- **Failed**, the mana is spent but you keep the blank: "The words will not take to the page."
  Failed by 6 or more, the blank is spoiled too: "The ink runs and blots: the blank scroll is
  spoiled." Nothing worse ever happens: a failed writing brings no mishap, and you may try again
  at once.
- **The scroll** is the ordinary scroll of that spell, at its own [rung](#spell-scrolls), as one
  you found would be, and you know what it is. It reads and sells like any other (a shop buys it
  at its usual offer). [Scroll adept](class-wizard.md#talent-scroll-adept) adds its rung when you
  read it. Reading it asks no [check](#making-out-a-scroll): you know the spell, so you read it
  at once.
- **Scribe is refused**, with no time or mana spent, for a spell you do not know, with no blank
  scroll ("You have nothing to write on."), while raging, or with too little mana ("You lack the
  mana to write it."). Light and place do not matter.

Each writing finished, made or failed, may train your Decipher script and always trains your
Intelligence, as reading a grimoire does, besides what spending the mana trains.

## Scrolls and water

Scrolls are paper. Swimming in [deep water](terrain.md#deep-water) may ruin them, one from a stack
at a time: "Your scroll of light is soaked through and ruined." The chance is small each turn you
stay afloat, and much larger each time you go under. Nothing keeps them dry yet but staying out of
the water, or [Water walking](magic.md#spell-water-walking). Blank scrolls and grimoires soak the
same way.

## Where scrolls are

- **Loot**: scrolls lie about as [loot](magic-items.md#finding-them) on the floors of generated
  dungeon levels (see [Dungeons and danger](dungeons.md)), from the item level given in the
  table above. They are never [magic](magic-items.md), so vaults and [creatures](creatures.md)
  that leave only magic things never leave one.
- **Shops**: a general store sells and buys scrolls (see [Shops](shops.md)). One in the dungeons
  always has scrolls of identify among its goods, and so does Ælfric's in Cēaptūn.
- **Blank scrolls** turn up as loot and as general-store stock just as other scrolls do, from
  item level 1 (frequency 30).

See also: [Magic](magic.md), [Learning spells](learning-spells.md), and [Potions](potions.md).
