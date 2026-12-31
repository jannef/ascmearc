# Encounters on the way

The [overworld](overworld.md#travel) is not empty between the places on the map. As you travel
you may meet someone on the way: a band of footpads on the road, goblin raiders in the hills, the
dead of the barrows walking at night, a pedlar with his pack, villagers going to market, or a herd
of [deer](creatures.md#creature-deer). Who you may meet depends on where you are, the time of
day, and what has happened in your story so far. On the map the game asks you what you do. On the
[land](overworld.md#local-areas) itself they [come walking](#on-the-land).

## The chance of meeting someone

Time brings people your way. While you are out on open land or road, the chance is a rate **per
hour**, set by the land you are on, times the time you spend there, on the map or walking the land
under it. It makes no difference what
you spend it on: a step, a meal, [foraging](skill-uses.md#foraging), or work at your craft. Only
[rest](#camping-and-foraging) draws fewer. A longer step leaves you exposed for longer.
Water, bridges, fords, the pass, and every [location](overworld.md#locations) are safe: towns,
dungeon entrances, and [steadings](overworld.md#steadings) too.

Roads are the safest ground, open land less safe, and woods, hills, deep forest, and marsh the
least. In [twilight](time.md#days) the chance is half as much again, and at night double. Some
places are busier than others: while a story keeps people on the move there, a region's chance may
rise (see [The Ascmearc's encounters](#the-ascmearcs-encounters)). Travelling faster, with
[Survival](skills.md#skill-survival) and the talents that quicken your journeys, means fewer hours
on the way and so fewer encounters.

{{#include generated/encounter-rates.md}}

"A day's march" is how many encounters twelve hours of daylight on that land bring on average.
There is no limit to how many you meet; the chance is all there is.

## On the land

When you walk the [land](overworld.md#local-areas) of the map, the game does not stop to ask, and it
tells you nothing. A party sets out 30 to 50 cells from you, where you cannot see it, ahead of
you if it can. It walks to the place where you were. Walk on, and you meet about halfway. Stand
still, and they walk up to you. When they get there they stay about that place.

Those who mean you no harm, such as a pedlar, villagers, or deer, move on 10 minutes after they set
out. They go back to where they came from and stay there. Whoever you talk to stands still and stays
another 10 minutes. Those who are hostile to you do not leave.

- **Who notices whom** is settled as with any creature: by [sight](sight.md), by
  [hearing](hearing.md), and by the [noticing](skill-uses.md#being-noticed) check. Whoever has not
  noticed the other is open to a [sneak attack](sneak-attacks.md).
- **Getting away** is up to your feet: walk round them, hide, or run. You cannot
  [talk your way past](#talking-past) them here.
- **They come on foot, over dry land.** If no such way leads to you, nobody comes: on an island, or
  in a house with its doors closed.
- **While one party is about,** no second one of the same sort comes.
- **[Rest](resting.md#how-resting-works)** draws a quarter as many here too. They walk up to you as
  you sleep, and what wakes you anywhere wakes you here.
- **Safe squares** are those of every [location](overworld.md#locations), and of one still
  [hidden](overworld.md#hidden-locations). You meet nobody new underground or up in a tower either.

## Who sees whom

This and the next three sections are about meetings on the map. When you meet someone there, two checks decide who noticed whom first. Each is 2d12 plus an edge,
against the number it needs, as in [hitting](combat.md#hitting).

- **Your lookout.** Your edge is your [Willpower](stats.md#stat-willpower)
  [modifier](stats.md#modifiers), plus what [Spot](skills.md#skill-spot) and
  [Survival](skills.md#skill-survival) give the lookout, plus [Alert](talents-exploring.md#talent-alert) and
  the other talents below. You need the difficulty, plus their leader's stalk (what its
  [Stealth](skills.md#skill-stealth) gives), plus the land's cover, plus the
  [rain](weather.md#how-the-weather-changes), plus the dark at night or in twilight. The dark
  counts half as much if you have [darkvision](vision.md#the-four-types).
- **Their lookout.** Their edge is their leader's [Willpower](stats.md#stat-willpower)
  [modifier](stats.md#modifiers) plus what its [Spot](skills.md#skill-spot) gives. They need the
  difficulty, plus your stalk ([Stealth](skills.md#skill-stealth)), plus the cover, plus the rain,
  plus the dark unless the leader sees in the dark. A lit [lantern](lantern.md) at night or in
  twilight takes a good deal off what they need.
- **If you are [invisible](creature-tricks.md#when-you-are-invisible),** your lantern gives no
  light, and a leader with eyes cannot see you. They can only hear you: their edge is the
  leader's Willpower modifier plus its [Listen](hearing.md#the-hearing-check) (its ears and its
  [Listen](skills.md#skill-listen) skill), and they need
  the difficulty plus your stalk plus the rain. Cover and the dark do not hide a sound. A leader
  without eyes keeps its usual lookout.

What comes of it:

| You saw them | They saw you | What happens |
|:---:|:---:|---|
| yes | no | **You have the drop on them.** "You spot a band of footpads on the road ahead. They have not seen you." You may lie in wait, slip past, or stand and fight. |
| yes | yes | **You meet.** "You and a band of footpads see each other at the same moment." You may give them the slip, or stand and fight. |
| no | yes | **You are ambushed.** "You are set upon by a band of footpads from the roadside!" There is no choice: the fight starts on their terms. |
| no | no | **You pass each other by.** Nothing happens, and you never know they were there. |

{{#include generated/encounter-checks.md}}

How often a check succeeds, by your edge and the number it needs:

{{#include generated/encounter-odds.md}}

What the skills give, by their value:

{{#include generated/encounter-ladders.md}}

Every lookout trains [Spot](skills.md#skill-spot) and [Survival](skills.md#skill-survival). A
party that misses you trains your [Stealth](skills.md#skill-stealth).

## Deciding what to do

When you meet someone, the game asks what you do, and you must answer. Until you choose, you can
do nothing else, except pick what a new level brings or change your
[stance](stances.md#stance-neutral).

- **Lie in wait** (when you have the drop). You take cover for ten minutes and let them walk into
  you. They come on unaware of you, not having [noticed](skill-uses.md#being-noticed) you yet,
  and a step behind, so your first blows are [sneak attacks](sneak-attacks.md).
- **Slip past** (when you have the drop) or **Give them the slip** (when you met). This is a check
  of your [Dexterity](stats.md#stat-dexterity) [modifier](stats.md#modifiers) plus what
  [Survival](skills.md#skill-survival) gives slipping away, plus your stalk if they have not seen
  you, against the difficulty. It is harder when they have seen you, and when their leader is
  quicker than you. The detour takes half the time of a step there, whatever comes of it. Made, you
  are on your way ("You slip away unseen.", "You lose them in the woods."). Failed, they are onto
  you, and the fight starts close.
- <a id="talking-past"></a>**Talk your way past** (when you met, if you are trained in
  [Bluff](skills.md#skill-bluff)). Only a few parties would rather hear a story than fight: the
  footpads on the road, in the woods, and in the vale, the duergar prospectors at Ascdūn, and the
  cultists on the fen road. The tables below mark them "talked past".

  Their leader rolls 2d12 plus its [Willpower](stats.md#stat-willpower)
  [modifier](stats.md#modifiers). It must reach 10, plus your [Presence](stats.md#stat-presence)
  modifier, plus what your talents add to Presence checks, plus what your Bluff adds to talking
  past (the [benefits table](skill-benefits.md)). If it falls short, "You talk your way
  past.": they let you go, and it took as long as a word with someone. Otherwise "They are not
  fooled.", and the fight starts as if you had stood to fight. Every try trains Bluff.
  Talking your way past counts as making peace: a little good for your
  [alignment](alignment.md#what-moves-you), and it pleases or angers your god as its
  [deeds](piety.md#what-pleases-your-god) say. A failed try counts for nothing.
- **Stand and fight.** You go down onto the [land](overworld.md#local-areas) of the cell to meet them.
- **Hail them** or **Pass by** (travellers who mean you no harm). If you hail them, you meet them
  on the land, where you can [talk](npcs.md#chatting) to them as to anyone.
- **Hunt them** or **Let them be** (animals). If you hunt, you find them on the land. A deer
  is good [food](food.md#corpses).

A party you got away from stays where you left it, on the map or on the land. Meet the same sort of party on that cell again
and it is the same one, and you are told so: "You remember them: they have crossed your path
before." [Bands](#bands) are another matter: they turn up elsewhere.

## Bands

Some parties live by raiding, and you meet them again and again: the footpads on the road, the
footpads in the woods, the orc raiders in Burnadenu, and your [rivals](#rivals) for the ring. The
tables below mark each of them "a band". There is one band of each sort at a time. Wherever you
meet that sort next, on the map or on the land, it is the same band, with the same people in it.

- **It keeps up with you.** As it comes, the strongest sort in it fights at your
  [level](experience.md), and the others rise by as many levels, also when the strongest are dead.
  If you have met the band before, all of them are two levels higher. Nobody in it ever gets weaker,
  or is below the level its sort has in the [list of creatures](creatures.md). A level gives them
  what it gives [any creature that rises](experience.md#how-creatures-rise), and footpads and wargs
  learn [talents](talents.md) from their [callings](creature-bodies.md#callings) as they do.
- **What counts as meeting them.** You have met if you fought, or if you saw them while they knew
  of you: watching them unnoticed, or lying in wait while they pass, does not count. On the map,
  giving them the slip or talking your way past after you have both seen each other counts too,
  and as many of them come the next time.
- **The dead stay dead.** For each week since you last met, one new member joins, until the band is
  as large as the tables say it can be. They bring gear of the band's level. The others keep what
  they carry. One that follows you, charmed or tamed, counts as lost.
- **They stay away for a while.** For four days after you last met, you do not meet them again. By
  then their wounds have healed.
- **Wipe them out,** and nobody takes their place for four days either. Then another band comes, one
  that has never met you.

## Rivals

You are not the only one after the ring. Now and then you meet a band of three or four other
adventurers on the roads and in the open land of the vale: a
[fighter](creatures.md#creature-rival-fighter), who leads them, a
[mage](creatures.md#creature-rival-mage), a [thief](creatures.md#creature-rival-thief), and
sometimes an [archer](creatures.md#creature-rival-archer). They are the rarest of the
[bands](#bands), and follow the same rules.

- **They attack on sight.** You cannot talk your way past them, and the Friþwebbe's peace does not
  hold them.
- **One of them shouts** as you first see each other, each time they come: "The ring is mine!" Once
  they know you, they have other things to say.
- **They leave you your first days.** You meet none of them until five days have passed.
- **They are as good as you are.** The fighter is of your [level](experience.md), or two levels above
  it once you have met, but never below level 3. The others are one level below the fighter. They
  learn [talents](talents.md) from their [callings](creature-bodies.md#callings) as they rise.
- **They are dangerous.** In a plain fight to the death, a lone warrior from level 10 on wins about
  every other time, and less often once they know you. At a lower level, with the gear you began
  with, you hardly ever win: slip away from them. The mage's sparks never miss: go for the mage
  first, drink, run, or bring friends.

## Where the fight happens

A fight, a hail, or a hunt takes you down onto the land of the cell you stepped onto, on the side
of its square you came from, as `>` would. How far in you stand depends on how the encounter went:
the better it went for you, the nearer you are to the side you came from.

{{#include generated/encounter-positions.md}}

Ambushed, you lose your first turns (the table says how many): the party takes them before you
have noticed it, long enough for each of them to close in and strike. Each one's first attack on
you is a [sneak attack](sneak-attacks.md), with no roll. Once one has struck you, you know it is
there, and its later attacks are plain. To get away, get clear of them first: going back up to the map
[needs no enemy about](overworld.md#leaving-an-area).

## Camping and foraging

[Resting](resting.md#how-resting-works) on the map is not safe either. Each hour of rest has
a quarter of the chance an hour's travel on that land has. Asleep, you keep no watch but your
ears. Your check is your [Willpower](stats.md#stat-willpower) [modifier](stats.md#modifiers) plus
your [Listen](hearing.md#the-hearing-check) (your ears, the [Listen](skills.md#skill-listen) skill,
[Keen ears](talents-exploring.md#talent-keen-ears), and [Tracker](class-ranger.md#talent-tracker)) plus [Alert](talents-exploring.md#talent-alert). It needs the
difficulty plus their stalk plus the rain; neither cover nor the dark hides a sound.

Whoever comes always finds your camp. If you make the check, you wake in time to meet them ("You
wake to the sound of a band of footpads close by your camp."). If you fail, you wake with them upon
you. Travellers and animals wake you too. Either way your rest stops.

[Foraging](skill-uses.md#foraging) in the wild has the land's whole chance for the time it takes,
and you keep a traveller's lookout.

## The Ascmearc's encounters

Who you meet in the [Ascmearc](ascmearc.md), table by table. Where several tables apply, their
entries are drawn together by weight. A table "instead of" another leaves the other's entries out
while it applies. Where a row narrows its table (at night, once a place is known), you meet it only
then.

- **The roads** are the safest ground, but footpads walk them at every level, sometimes with
  a bowman among them. The pedlar knows the ways east to Cealdhlāw and the ford. He tells them, and they are
  marked on your map as [rumoured ways](overworld.md#rumoured-ways) are. Ask him for the news of
  the roads too, and for [his one offer](npcs.md#the-pedlars-offer). Villagers of the vale greet
  you on their way to market.
- **Hlāwdūn**, the barrow downs: by day the vale's raiders and the barrows' spiders; at night and
  in twilight the barrows' dead, and whatever walks out of Cealdhlāw.
- **The deep woods**, Dēopholt, Deorcholt, and Lindwudu, and the ash hills of **Ascdūn**: once you
  know where [Wulfeshol or Fyrdelf](overworld.md#hidden-locations) lies, what lives there comes out
  too.
- **Micelfenn**, the great fen: leeches and frogs, and the drowned at night. While Sister Hild's
  errand to the fen minster is under way, the cult walks the fen, and you meet more there.
- **The far south**, from the shores of Grægsæ up to Rīn's source: wargs, orcs, and ogres by day,
  and hill trolls at night and in twilight. Nothing weak walks there but the deer.
- While the [Gilde](guild.md#the-wanted) wants Black Wystan, his archers watch the roads of the
  vale and the downs.
- A month into your stay, the orcs come down into Burnadenu, a warg with them.

{{#include generated/encounter-tables-ascmearc.md}}

"Drawn from the folk" of a [dungeon](dungeons.md#who-lives-there-and-how-many) means whoever you
would meet on its floors at that danger, strays included.

See also: [Sneak attacks](sneak-attacks.md) and [Using your skills](skill-uses.md).
