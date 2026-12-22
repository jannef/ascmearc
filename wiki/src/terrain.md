# Terrain

Every cell of the map has a terrain. It decides whether you can walk there,
[how long a step takes](turns.md#what-actions-cost), how [loud](hearing.md#how-loud) your steps
are, whether it blocks [sight](sight.md#line-of-sight) and [sound](hearing.md), and how tall it
stands for [shadows](sun.md). The overworld has its own terrain, described on
[its page](overworld.md).

## Doors

A closed door (`+`) blocks movement, [sight](sight.md#line-of-sight), and
[light](light.md#what-light-is), and muffles [sound](hearing.md): you hear only what happens close
behind it. To open it, walk into it (which takes as long as opening it, 6 seconds) or press `o` and
a direction. An open door (`'`) lets you, your light, and sound through. Press `c` and a direction
to close it again. You cannot close a door while something stands or lies in the doorway.

Opening and closing doors makes noise (see [Hearing](hearing.md)). Some creatures open doors too,
but none closes them (see [Creatures](creatures.md)). Some doors are
[locked](doors.md#locked-doors). Every closed door can be [kicked](doors.md#kicking-a-door-open) in with `k`.
A [broken door](doors.md#a-broken-door) is gone for good, leaving an open doorway and its wood. See [Doors](doors.md).

The game remembers a door as you last saw it. One you saw open stays drawn open until you see it
closed.

## Stairs

Stairs (`>` down, `<` up) join levels. Step onto them, then press `>` or `<` to use them. Using
stairs is a normal action (6 seconds). Stepping onto stairs up tells you where they lead. A
dungeon's stairs back out to the land are its way out ("There is a way out here, to the
Ascmearc."), so you can tell them from stairs up to another floor. [Dungeon](dungeons.md) levels are made on your first visit,
and each level you visit is kept as you left it. When you return, it is exactly as it was.
On a level of rooms and corridors, the way down is in a room far from where you arrive: it is at
least two thirds as far to walk from the `<` as the farthest spot in any other room, counted in
steps round the walls. In [Bānfeld](dungeon-guide.md#the-lairs-of-the-wanted) the `<` and the `>` are
at least 30 columns apart instead.

Stairs are no free escape. A [hostile](creatures.md#factions) creature right beside you that knows
you are there comes along. It arrives beside you and goes on hunting you, with the
[wounds](combat.md) and [status effects](status-effects.md#how-they-work) it had. It pays for the
climb as you do, so at the same [pace](creature-behaviour.md#pace-and-levels) you get to act first. It does
not come if it is:

- [asleep](status-list.md#status-asleep), [held](status-list.md#status-held),
  [webbed](status-list.md#status-webbed), [pinned](status-list.md#status-pinned),
  [stunned](status-list.md#status-stunned), or
  [frightened](status-list.md#status-frightened);
- one that has not [noticed](skill-uses.md#being-noticed) you, or is otherwise unaware of you;
- a [mimic](mimics.md), a creature that [lurks](creature-behaviour.md#what-they-do) and has not been hurt,
  one rooted to its place, a [shopkeeper](shops.md), or someone you can [talk](npcs.md) to by name;
- out of room. Only the cells right beside where you arrive will do, your
  [allies](allies.md#following-you) take theirs first, and it never stands in a
  [sanctuary](special-rooms.md#room-sanctuary). If no cell is left, it stays where it was.

Only stairs between levels do this. Nothing follows you out to the [overworld](overworld.md), or
when the floor gives way under you. A creature that followed you counts for a
[kill quest](quests.md) as if it died where it came from.

## Walls

Walls block movement, [sight](sight.md#line-of-sight), [light](light.md#what-light-is), and
[sound](hearing.md). Most can be dug through, slowly, with a [pick-axe](digging.md#digging), and a
big [explosion](digging.md#explosions) blows the softer ones apart. A broken wall becomes
[rubble](#terrain-rubble). The edge of a level never breaks. See [Digging and walls](digging.md).

A [worn statue](#terrain-statue) stands in the way as a wall does, but you can see past it. Step up
beside one and you are told what it is, and what is cut into it, if anything.

## Water

Still water (ponds and pools) and running water (streams) can both be waded, but slowly. A step
into either takes twice as long as a step on dry ground, and [splashes loudly](hearing.md#how-loud).
Running water flows in a direction you can see in the ripples, and foams where it meets a bank or
rock. The current does not push you. Water glints with nearby [light](light.md#what-light-is).
[Swim](skills.md#skill-swim) spares some of the extra time of wading, here and in a marsh;
[Water walking](magic.md#spell-water-walking) spares all of it while it lasts.
[Lizardfolk](races.md#race-lizardfolk) wade still water, running water, and shallow water as
quickly as they walk, and make no more noise than on a stone floor
([Cold-blooded](temperature.md#cold-blooded)). Deep water is another matter for them as for anyone.

[Shallow water](#terrain-shallow-water), ankle-deep over a stone floor, is paler than a pool. Wading through it is slower than walking but quicker than wading a pool, and it
splashes just as loudly.

Shallow water comes in three shades. Beside dry ground it is pale. Further from the shore it is
[knee-deep water](#terrain-knee-deep-water), a little darker, and beside deep water it is
[thigh-deep water](#terrain-thigh-deep-water), darker again. All three are waded alike, as slowly
and as loudly, and [freeze](#ice) alike. Only [electricity](spell-types.md#water-carries-it) tells
them apart: the deeper the water, the shorter the way it carries.

### Deep water

[Deep water](#terrain-deep-water) is too deep to wade: you swim it, and you can drown in it.
Anyone may go in, but never while [Strained](burden.md) or worse ("You would sink.", which takes
no time). The game always asks before you step in from anything else, and no setting turns the
question off. Staying back takes no time. Water you did not know was there (in the dark) stops
you at its edge and tells you so, also taking no time, so that the next step can ask.

Going in takes twice a plain step's time and is as [loud](hearing.md#how-loud) as any water. It
puts out your ready [lantern](light.md#what-light-is), and no light can be lit while you swim.
Spells' light and everything else goes on.

You cannot drop anything while you swim. What falls from you all the same, as when your
[body changes](polymorph.md#a-change-for-good) and your mail no longer fits, does not sink: it
lands on the nearest ground you can stand on.

**Every turn you spend in deep water is a [Swim](skills.md#skill-swim) check**: the turn you dive
in, every step, and every wait, blow, shot, spell, or read. A step that starts in the water is
checked before you move, the step out onto the shore included. You roll 2d12 plus your
[Toughness](stats.md#stat-toughness) modifier, your talents' Toughness checks, and Swim's points
(the skills table's Swim check). It is much harder if you are not trained in Swim, for each level
of burden, and for the weight of everything you wear and wield, armour above all.

- **Made**, you take the step, or the turn goes on. A step's time gets wading's discounts
  (Swim and the [Swimmer](talents-exploring.md#talent-swimmer),
  [Strong swimmer](horoscope.md#talent-strong-swimmer), and [Undertow](horoscope.md#talent-undertow)
  talents).
- **Failed**, you swallow water or go under. A step makes no headway. The water takes a tenth to a
  third of your maximum hit points, more the worse you missed. No resistance helps, and it can
  kill you: you drown.

[Water walking](magic.md#spell-water-walking) bears you up: while it lasts there is no check at
all, and nothing you carry gets wet.

{{#include generated/swim-rules.md}}

The chance to make the check, at a Toughness modifier of +0 (Swim +4 and +8 are trained):

{{#include generated/swim-odds.md}}

**Paper gets wet.** After each check, every stack of [scrolls](scrolls.md), grimoires, books, or
letters you carry may lose one of its items, soaked through and ruined; far more likely when you
went under. Something a quest asks for is never ruined.

In the water you cannot drop or pick up anything ("It would sink."), rest, search, or dig. All of
that is refused and takes no time. You can still fight, shoot, cast, read, and wait.

Most creatures never go in. They walk around it, wait on the shore nearest you, shoot and cast
from there, and strike you if you swim beside them. Your allies wait ashore too, and none will swap
places with you into the water. Creatures that swim (the table above lists them) are the
exception: they chase you through the water, flee across it, and never fail their checks, and an
ally that swims follows you in. Creatures that [fly](#flying) cross it as if it were dry ground.

Deep water [freezes](temperature.md#water-freezes) too, but only in a hard frost and slowly: a lake
takes days of it before its ice bears you. Fall through that ice and you are swimming.
A creature that cannot swim and ends up in the water when the ice goes, by a fall, fire, or a
thaw, is not stuck there: it swims, slowly and without fail, until it climbs out, and then it stays out.
An ally that followed you onto a lake swims after you.

Deep water is rarer than pools of shallow water. About one cave floor in six has a pool with a
deep middle (its shore stays shallow). Lakes are deep water, and so is the middle of
their water in the wilderness areas beside them: only a strip along the shore can be waded. A
river's middle is deep too, with a strip of running water along each bank that can be waded. Ponds and streams can always be waded, and no
hand-made level, vault, or special room has deep water.

## Ice

Below [freezing](temperature.md), water grows ice: [thin ice](temperature.md#walking-on-ice), ice,
and thick ice, by how thick it is. You walk on it like dry ground, a little more carefully, but it
holds only so much weight. Thin ice gives way under a person, and ice may under a heavy pack.
[Falling through](temperature.md#falling-in) hurts a little, and climbing back out takes a few
turns. See [Temperature and ice](temperature.md).

## Webs

A [web](#terrain-web) (`"`, grey) is sticky strands strung across the floor. Spiders leave them
near where they live and [spin new ones](creature-tricks.md#spinners) beside them now and then,
and the [Web](magic.md#spell-web) spell lays the same webs where it bursts. Webs stay until fire
burns them.

**Getting caught.** Each time you step into a web, you may be caught. The same goes for anyone
standing where a web appears, and for creatures walking into one. It is a check: 2d12, rolled
like an [attack](combat.md#hitting), plus the better of your [Strength](stats.md#stat-strength)
and [Dexterity](stats.md#stat-dexterity) modifiers, plus what
[Escape artist](skills.md#skill-escape-artist) gives, plus a size modifier, against the number in
the table below. Fail it and you are [Webbed](status-list.md#status-webbed): you cannot step away
until you [break free](held.md#webs-and-pins) or it wears off. Each step you try is a struggle to
break free. You can still fight, cast, and
shoot. Spiders, and the duergar who ride them, are never caught, and neither is anything that
passes through walls. You are never caught twice at once.

{{#include generated/webs.md}}

**Burning webs.** Webs burn like tinder: any [fire](fire.md) that reaches a web sets it alight. A
[burning web](#terrain-burning-web) blazes orange and lights up the whole area around it, far
brighter than a torch. After a few seconds it sets the webs and anything else burnable touching
it alight, so fire races down a webbed passage. Soon after, it burns away, and whoever it held is
free. While it burns, it hurts anyone in it, and a creature caught in it cannot easily step out,
which is the point of setting it alight. A burning web catches no one new. Frost and wind put it
out, and it is a plain web again. How long it all takes is in the fire page's table.

## Flying

Some [creatures](creatures.md) fly, float, or drift above the ground. Nothing that needs a foot
on the ground or in the water touches them:

- [Ice](temperature.md#walking-on-ice) never breaks under them, and they never
  [fall in](temperature.md#falling-in), even when a blast shatters the ice below.
- A [trap](traps.md) on the floor never goes off under them.
- They cross [deep water](#deep-water) as if it were dry ground, and never swim. Swimming away
  does not shake them off.
- [Water](#water), marsh, rubble, and [snow](weather.md#snow-on-the-ground) never slow them. Every
  step takes the time of a step on bare floor, and sounds the same over water as over stone
  ([how loud](hearing.md#how-loud)).
- [Webs](#webs) never catch them.
- Lightning [running through water](spell-types.md#water-carries-it) never reaches them, and
  one struck over the water sends nothing into it.
- [Fire on the ground](fire.md#standing-in-fire) never burns them, so they do not go round it.
  That goes for burning grass and webs and for [Balefire](magic.md#spell-balefire) alike.
  [Slick](magic.md#spell-slick) ground never trips them, and rime on the ground never chills them.
- They leave no [tracks in the snow](weather.md#tracks-and-melted-patches).
- A blow or spell that drives one back carries it on over ice, a trap, or deep water, where it
  would stop a walker short.

The air is another matter. A foul cloud, smoke, and darkness reach them as they reach anyone, and
so does fire that is cast, thrown, or breathed at them. A trapped door or chest still goes off if
one of them opens it. Lava and open air stay closed to them.

{{#include generated/fliers.md}}

## Plants and rock outdoors

[Trees](#terrain-tree), [pines](#terrain-pine), [spruces](#terrain-spruce), [dead trees](#terrain-dead-tree),
[boulders](#terrain-boulder), crags (rock outcrops), and [standing stones](#terrain-standing-stone)
block your way, and all but dead trees block [sight](sight.md#line-of-sight) too. Leafy trees
block it only in leaf: [bare in winter](weather.md#trees-through-the-year), you see through them. You can push
through [bushes](#terrain-bush), but slowly. [Reeds](#terrain-reeds), [marsh](#terrain-marsh), and
[rubble](#terrain-rubble) slow you a little. Their heights set how long their [shadows](sun.md) are.
Grass, bushes, and trees [burn](fire.md); reeds and marsh are too wet to.

Anything you can neither walk on nor see through blocks [sound](hearing.md): walls, solid rock, and
the trees, boulders, crags, and stones above. Sound has to go around them. A
[closed door](doors.md) is the exception: it only muffles sound. A
[wall torch](#terrain-wall-sconce) is set into its wall and is part of it: it blocks sight and
sound, and its light shines out into the open cells on either side of it. A
[torch stand](#terrain-sconce) stands in the open, and sight and sound pass it.

Some ground makes your steps louder: [water](#water), [bushes](#terrain-bush),
[reeds](#terrain-reeds), [marsh](#terrain-marsh), [rubble](#terrain-rubble),
[rocky ground](#terrain-rocky-ground), dry or tall grass, and creaking boards. Some softens them:
[grass](#terrain-grass), flowers, the [forest floor](#terrain-forest-floor),
[dirt roads](#terrain-dirt-road), and [dusty floors](#terrain-dusty-floor). See
[Hearing](hearing.md).

## All terrain

Step times below are at a [normal pace](turns.md#what-actions-cost), which is yours: a normal step
takes 6 seconds (see [Turns and movement](turns.md)). "Walk on it" is yes for terrain you can
enter, and for a [closed door](doors.md), which you open by walking into it.
"[Footsteps](hearing.md#what-makes-noise)" is how loud a step onto it is: quiet, normal, loud, or
very loud.

{{#include generated/terrain-local.md}}

See also: [Digging and walls](digging.md), [Temperature and ice](temperature.md), and
[Sight and memory](sight.md).
