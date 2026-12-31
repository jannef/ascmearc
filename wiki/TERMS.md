# Wiki term map

Where each mechanic and keyword of the player wiki is explained, for linking (#691). It lives
beside `wiki/src/`, not in it: it is a tool for page authors, not a page of the book.

**The rule** (CLAUDE.md, "Wiki"; the owner, #1609): new or edited wiki prose links each mechanic
or keyword to the section that explains it, with a relative link: `[Staggered](status-list.md#status-staggered)`.
Link a term once per section, at its first mention there; later mentions in the same section stay
plain text, so the links that answer the reader's next question stand out. Never link in
headings, code, or quotes of in-game text, nor a page's own subject on its own page (there, link
the first mention in a section only when the link would go elsewhere than the heading it sits
under), nor a term in a table on the term's own page.
Inflected forms link too: `[bleeds](status-effects.md#bleeding)`, `[Dwarves](races.md#race-dwarf)`.
A term with no explaining section gets a short definition where its topic is, and a line here.

`cargo xtask wiki --check-links` builds the book and fails on a link to a missing page or
anchor (CI runs it). mdBook's heading anchors are the heading in lower case, spaces as hyphens,
punctuation dropped (`## Hit points, Defence, and resistances` is
`#hit-points-defence-and-resistances`). A heading that repeats the page's title or another
heading on the page gets a numbered anchor (`#burden-1`), which breaks when a heading is added
above it: give every heading its own words (`## Burden levels` on the Burden page).

Headings are what mdBook's search finds first, so phrase a topic's heading as what a player would
look for, the question or the action: `## Levelling up`, `## Enchanting an item`, `## Curing a
disease`, not `## What a level gives` or `## Cures`. Renaming a heading changes its anchor: fix
every link to it (pages, `xtask/src/wiki/`, this file); `cargo xtask wiki --check-links` finds
the ones missed.

## Rows of the generated tables

Every row of these tables carries an anchor, made from the thing's id in the game's data
(`_` becomes `-`; an id that already starts with the prefix keeps it once:
`potion-of-healing`), so a link to it stays right when the data changes. To find one, look at the
table on its page, or grep the built page: `grep -o 'id="status-[a-z-]*"' wiki/book/status-list.html`.

| Term | Anchor | Example |
|---|---|---|
| A status effect (Staggered, Winded, Raging, Hasted, …) | `status-list.md#status-ID` | `status-list.md#status-staggered` |
| A disease | `diseases.md#disease-ID` | `diseases.md#disease-filth-fever` |
| A skill (Stealth, Open lock, Spot, …) | `skills.md#skill-ID` | `skills.md#skill-open-lock` |
| A talent | its tree group's page, `talents-GROUP.md#talent-ID` (`origins`: Heritage, Crafts, Racial; `body`: Vigour, Might, Finesse, Grit; `fighting`: Weaponcraft, Guard; `exploring`: Shadow, Wayfarer, Delver; `mind`: Scholar, Spellcraft); a birth sign's gift `horoscope.md#talent-ID`; a class ability `class-CLASS.md#talent-ID` (its first class's table, on that class's page); a profane gift `profane-gifts.md#talent-ID`; a god's gift `piety.md#talent-ID`; a template `races.md#talent-ID` | `talents-body.md#talent-hardy`, `horoscope.md#talent-fleet-footed`, `class-bard.md#talent-phantasm`, `piety.md#talent-rage` |
| An ability in the abilities menu (class abilities, sign actives, spells, skill uses) | `abilities.md#ability-ID` | `abilities.md#ability-lay-on-hands` |
| A spell | `magic.md#spell-ID` | `magic.md#spell-fireball` |
| A damage type (fire, slashing, …) | `damage-types.md#damage-ID` | `damage-types.md#damage-fire` |
| A resource (Rage, Stamina, Inspiration) | `resources.md#resource-ID`; a class's own pool has a page beside its class: `rage.md`, `inspiration.md` | `resources.md#resource-inspiration`, `inspiration.md` |
| The unholy (what holy wrath falls hardest on) | `class-paladin.md` | |
| A stance | `stances.md#stance-NAME` | `stances.md#stance-frenzy`, `stances.md#stance-wind-stance` |
| A stat | `stats.md#stat-NAME` | `stats.md#stat-toughness` |
| A race | `races.md#race-ID` | `races.md#race-half-elf` |
| A faith (the Mynster, the Howl, …) | `character.md#faith-ID` | `character.md#faith-elder-light` |
| A weapon skill | `weapon-skills.md#weapon-skill-ID` | `weapon-skills.md#weapon-skill-long-blades` |
| A school of magic (Evocation, Conjuration, …) | `schools.md#school-ID` | `schools.md#school-evocation` |
| A weapon skill's ability (Lunge, Sunder, …) | `weapon-skills.md#weapon-ability-ID` | `weapon-skills.md#weapon-ability-lunge` |
| A fighting style | `fighting-styles.md#style-ID` | `fighting-styles.md#style-sword-and-board` |
| A fighting style's ability (Riposte, False lead, …) | `fighting-styles.md#style-ability-ID` | `fighting-styles.md#style-ability-riposte` |
| A caster style (Sniper, Toucher, Battle caster) | `schools.md#style-ID` | `schools.md#style-battle-caster` |
| A caster style's ability (Spell guard) | `schools.md#style-ability-ID` | `schools.md#style-ability-spell-guard` |
| A special room | `special-rooms.md#room-ID` | `special-rooms.md#room-sanctuary` |
| A trap | `traps.md#trap-ID` | `traps.md#trap-pit` |
| A creature | `creatures.md#creature-ID` | `creatures.md#creature-kobold` |
| What a creature's body leaves (its material drops) | `creature-drops.md#drops-ID` | `creature-drops.md#drops-wolf` |
| A creature trait's material drops | `creature-drops.md#drops-tag-TAG` | `creature-drops.md#drops-tag-beast` |
| A creature trait (airborne, weightless, incorporeal, mindless, …) | `creature-traits.md#trait-ID` | `creature-traits.md#trait-weightless` |
| A kind of creature a quest counts (goblin, undead, …) | `quests.md#trait-ID` | `quests.md#trait-goblin` |
| An item class | `objects.md#class-ID` | `objects.md#class-melee-weapons` |
| A herb (glowcap, moonwort, mandrake, …) | `herbs.md#herb-ID` | `herbs.md#herb-moonwort` |
| An essence (of fire, ice, lightning, air, water, earth) | `materials.md#herbs-and-essences` | `materials.md#herbs-and-essences` |
| A potion | `potions.md#potion-ID` | `potions.md#potion-of-healing` |
| A use of the priest's prayer (disease, poison, wounds, release, mana, hunger, restoration) | `prayer.md#prayer-ID` | `prayer.md#prayer-wounds` |
| A scroll | `scrolls.md#scroll-ID` | `scrolls.md#scroll-of-identify` |
| A terrain | `terrain.md#terrain-ID` | `terrain.md#terrain-shallow-water` |
| A land of the local areas (its springs, ponds, ruins) | `overworld.md#land-ID` | `overworld.md#land-dense-forest` |

A term with a section of its own links to the section instead (Bleeding:
`status-effects.md#bleeding`; Rage: `rage.md`; a class: `class-berserker.md`).
The generators make these anchors with `text::anchored` and link rows with `text::link`
(`xtask/src/wiki/util.rs`, the one helper); a new kind of row is a new `Term` there and a line
above.

## Mechanics and keywords

| Term | Link |
|---|---|
| **Time and movement** | |
| Turn, game time, seconds | `time.md#what-takes-time` |
| Action cost, a normal pace | `turns.md#what-actions-cost` |
| Speed (fast, slow) | `turns.md#speed` |
| Weapon tier (quick, light, standard, great), how long a blow takes, light or heavy in the hand | `combat.md#damage` |
| A shield's slowness, how much a shield slows the blows beside it | `combat.md#a-shield-slows-your-blows` |
| Calendar, months, days | `time.md#the-calendar` |
| A month by name (Frostmere, Rainmoon, …) | `time.md#the-calendar` |
| Dawn, dusk, day, night | `time.md#days` |
| Resting, waiting an hour | `resting.md#how-resting-works` |
| Running | `turns.md#running` |
| Exploring | `turns.md#exploring` |
| Going to a place you know, the go menu | `turns.md#going-to-a-place`, `controls-prompts.md#the-go-menu` |
| **Light, sight, and sound** | |
| Light, lit, brightness | `light.md#what-light-is` |
| Light source, torch, lantern light | `light.md#light-sources` |
| Your lantern, its hood | `lantern.md`, `lantern.md#the-hood` |
| A halfling's pipe, smoking it, making and enchanting one | `pipe.md`, `pipe.md#smoking-it`, `pipe.md#making-one`, `pipe.md#enchanting-it` |
| Sunlight, sky light | `sun.md#sky-light` |
| Daylight indoors, light through a door or window | `sun.md#daylight-indoors` |
| Moonlight, the moon's phases | `sun.md#moonlight`, `sun.md#phases` |
| The moons (the Moon, Wrecca), their orbits, nodes | `sky-events.md#the-moons` |
| Eclipse of the sun, total, annular, partial | `sky-events.md#eclipses-of-the-sun` |
| Eclipse of a moon, the world's shadow | `sky-events.md#eclipses-of-a-moon` |
| Moons meeting, passing before | `sky-events.md#moons-meeting` |
| The great alignment | `sky-events.md#the-great-alignment` |
| Line of sight, field of view | `sight.md#line-of-sight` |
| Memory, remembered cells | `sight.md#memory` |
| Vision type (Normal, Low-light, Darkvision, UV sight), light-blind | `vision.md#the-four-types` |
| Hearing, noise, loudness | `hearing.md#what-makes-noise`, `hearing.md#how-loud` |
| The hearing check, Listen, Quiet, ears, faint, clear, loud, a guessed square | `hearing.md#the-hearing-check` |
| Footsteps | `hearing.md#what-makes-noise` |
| Throwing your voice | `hearing.md#throwing-your-voice` |
| Weather (clear, overcast, rain, heavy rain) | `weather.md#how-the-weather-changes` |
| Temperature | `temperature.md` |
| Cold-blooded (lizardfolk) | `temperature.md#cold-blooded` |
| Ice (thin ice, thick ice), falling in | `temperature.md#walking-on-ice`, `temperature.md#falling-in` |
| **The world** | |
| Overworld, travel | `overworld.md#travel` |
| Location, hidden location | `overworld.md#locations`, `overworld.md#hidden-locations` |
| Local area | `overworld.md#local-areas` |
| Stream, spring (in local areas) | `overworld.md#streams-and-springs` |
| Steading, a lone farm | `overworld.md#steadings` |
| Encounter, meeting someone on the way, its chance | `encounters.md`, `encounters.md#the-chance-of-meeting-someone` |
| A party coming on the land | `encounters.md#on-the-land` |
| Lookout, stalk, having the drop, ambushed, passing each other by | `encounters.md#who-sees-whom` |
| Lying in wait, slipping past, giving them the slip, hailing, hunting | `encounters.md#deciding-what-to-do` |
| Talking your way past a party (Bluff's overworld use) | `encounters.md#talking-past` |
| A band, met again and again, its recruits, its road at rest | `encounters.md#bands` |
| Camping (resting on the overworld), the sleeper's lookout | `encounters.md#camping-and-foraging` |
| An encounter table | `encounters.md#the-ascmearcs-encounters` (a table: `encounters.md#encounter-table-ID`) |
| The Ascmearc and its places | `ascmearc.md#the-places` |
| Līctūn, your dead's graves, the crypts | `lictun.md`, `lictun.md#the-crypts` |
| Terrain, walls, water, stairs, creatures following you on stairs | `terrain.md#walls`, `terrain.md#water`, `terrain.md#stairs` |
| Deep water, swimming | `terrain.md#deep-water` |
| Webs, getting caught | `terrain.md#webs` |
| Flying, creatures that fly over water, ice, and traps | `terrain.md#flying` |
| Breaking free of a web or a pin, the struggle | `held.md#webs-and-pins` |
| Leaves through the year, bare trees, ruska, mouse-ear | `weather.md#trees-through-the-year` |
| Fire, burning grass and trees, burning webs, what burns, catch time, fire in the rain | `fire.md`, `fire.md#how-it-spreads` |
| Spiders spinning webs | `creature-tricks.md#spinners` |
| A creature knocking your weapon away | `creature-tricks.md#disarmers` |
| Digging, wall hardness | `digging.md#digging`, `digging.md#what-breaks-and-what-does-not` |
| Explosions, blasts | `digging.md#explosions` |
| Mining, ore, smelting, veins, each dungeon's ores | `mining.md` (a find: `mining.md#mined-ID`, `mining.md#mined-iron`; a vein: `mining.md#vein-ID`, `mining.md#veins`) |
| Doors; locked, kicked, broken doors | `doors.md`, `doors.md#locked-doors`, `doors.md#kicking-a-door-open`, `doors.md#a-broken-door` |
| Creatures opening doors | `doors.md#creatures-and-doors` |
| Keys, skeleton key | `doors.md#keys` |
| Picking locks | `doors.md#picking-locks` |
| Secret door | `doors.md#secret-doors` |
| Seal gate, seal-stone, a seal's sign | `doors.md#seal-gates` |
| Teleport, landing on someone, anchored, a level where teleports fail | `magic.md#teleports` |
| Chest, locked and trapped chests | `chests.md`, `chests.md#locked-chests`, `chests.md#trapped-chests` |
| Dungeon, danger level, population | `dungeons.md`, `dungeons.md#who-lives-there-and-how-many` |
| Out of depth, strays | `dungeons.md#who-lives-there-and-how-many` |
| Dread, a dread draw | `dungeons.md#dread` |
| Lairs of the wanted | `dungeon-guide.md#the-lairs-of-the-wanted` |
| Grundlēas, floors forgotten | `dungeon-guide.md#grundlēas` |
| What a forgotten floor saves (a quest's objects, escorts, the wanted) | `dungeon-guide.md#what-a-quest-still-needs` |
| Hellegeat, a Pit | `pits.md`, `pits.md#how-a-pit-opens`, `pits.md#floors-that-forget` |
| A Pit's warden, a sealed Pit | `pits.md#the-warden` |
| Special room | `special-rooms.md` (a room: its row) |
| Altars: hallowed, unhallowed, crude, old; whose an altar is | `altars-forges-springs.md#altars` |
| Praying at an altar, a spent altar | `altars-forges-springs.md#praying-at-an-altar` |
| Your own altar, a home altar | `altars-forges-springs.md#an-altar-of-your-own-faith` |
| Heresy, apostasy, conversion: praying at the other side's altar | `altars-forges-springs.md#heresy-the-other-sides-altar` |
| Taking up a faith, the faithless at a living altar | `altars-forges-springs.md#taking-up-a-faith` |
| An old altar, the gamble | `altars-forges-springs.md#old-altars` |
| A bargain, struck at an old altar | `altars-forges-springs.md#bargains` |
| The rite at an altar (Consecrate, Defile leaving an altar old) | `altars-forges-springs.md#the-rite-at-an-altar` |
| Forge, tempering, Fine, Marvellous, Masterwork, damaged items | `altars-forges-springs.md#forges` |
| Makeshift anvil, Field forge | `altars-forges-springs.md#the-makeshift-anvil` |
| Item damage, corroded, rusted, scorched, withstanding | `materials.md#item-damage` |
| Protected items, of Proof | `materials.md#protected-items` |
| Healing spring | `altars-forges-springs.md#healing-springs` |
| Trap, hidden trap, known trap | `traps.md#finding-traps` |
| Disarming | `traps.md#disarming-traps` |
| Rig, rigging, Rig a trap, a rigged trap | `traps.md#rigging-traps` |
| Searching, noticing in passing | `searching.md#how-to-search`, `searching.md#noticing-in-passing` |
| **Objects** | |
| Object, item class | `objects.md#what-an-object-is`, `objects.md#item-classes` |
| Stack, pile | `objects.md#piles` |
| Pack, inventory | `objects.md#your-pack` |
| Material, pieces | `materials.md#materials`, `materials.md#pieces` |
| Material drops (stock a body leaves) | `creature-drops.md` |
| Gem, size and cut | `gems.md`, `gems.md#size-and-cut` |
| Scroll, reading, unknown scrolls | `scrolls.md`, `scrolls.md#unknown-scrolls` |
| Making out a scroll, the check to read one (Decipher script's use) | `scrolls.md#making-out-a-scroll` |
| Scrolls that change an item (tempering, kindling, recasting, ennobling, quickening, heightening), the pick of three results | `scrolls.md#scrolls-that-change-an-item` |
| Potion, elixir | `potions.md`, `potions.md#elixirs` |
| Flask, throwing a potion | `potions.md#flasks` |
| Equipment, slots, wielding and wearing | `equipment.md#what-fits-where` |
| The equipment screen | `equipment.md#the-equipment-screen` |
| Barred and opened slots (a gift that bars or opens an equipment slot) | `equipment.md#barred-and-opened-slots` |
| Magic item, rarity | `magic-items.md`, `magic-items.md#rarity` |
| Loot, item level, a find made higher | `magic-items.md#finding-them` |
| Looking at an item, its description | `magic-items.md#looking-at-an-item` |
| Unidentified, identify | `magic-items.md#unidentified-items` |
| Cursed item, curse, of Hunger, Leaden, Plodding | `magic-items.md#cursed-items` |
| Better-made finds, better make and gems by item level | `magic-items.md#better-made-finds` |
| Affix, prefix, suffix | `affixes.md#prefixes`, `affixes.md#suffixes` |
| Base item | `affixes.md#base-items` |
| Unique item | `magic-items.md#unique-items` |
| Ammunition, arrows, bolts | `ammunition.md` |
| Fine, Marvellous, Masterwork ammunition (arrows of a grade) | `ammunition.md#fine-marvellous-and-masterwork-ammunition` |
| Magic ammunition (arrows of orc-bane) | `ammunition.md#magic-ammunition` |
| Bane, of orc-bane (a suffix against one kind of creature) | `affixes.md#banes` |
| Burden (Unburdened, Burdened, Strained, Overloaded), carrying limit | `burden.md#burden-levels`, `burden.md#how-much-you-can-carry` |
| Hunger, nutrition (Satiated, Hungry, Weak, Fainting, Starving, Bloated) | `hunger.md#how-hungry-you-are` |
| Eating, food, rot, corpses | `food.md#eating`, `food.md#food-spoils`, `food.md#corpses` |
| Everlasting (a keeper's corpse, which never rots) | `food.md#corpses` |
| The First Law, summoning a fiend; the Second Law, eating those who think (sapient) | `allies.md#summons`, `food.md#eating-those-who-think` |
| Craving, the ratfolk's craving | `food.md#the-ratfolks-craving` |
| Oath kills, Slayer's Oath, Old grudges (the dwarves' free Sworn foe), the oath table | `races.md#the-dwarves-oaths` (the talents: `talents-origins.md#talent-slayers-oath`, `talents-origins.md#talent-old-grudges`, a band's talent: its row) |
| Surrender to hunger (the craving for the other races) | `food.md#surrender-to-hunger` (the talent: `talents-body.md#talent-surrender-to-hunger`) |
| Profane gift, profane corpse, eating a keeper's corpse | `profane-gifts.md`, `profane-gifts.md#eating-a-keepers-corpse` (a gift: its row) |
| Signature gift (a keeper's own, sure) | `profane-gifts.md#each-keepers-own-gift` |
| Shop, buying, selling, prices | `shops.md#buying`, `shops.md#selling`, `shops.md#prices` |
| Trading with a shopkeeper, the trade window | `shops.md#the-trade-window` |
| Glass case, a shop's; goods in the keeper's pack | `shops.md#where-the-goods-are` |
| Gold, money | `shops.md#money` |
| What a deal is worth to a god, to alignment, to Negotiation | `shops.md#what-a-deal-counts-for` |
| Purse, coins and gems found, finding more gems or coins | `wealth.md`, `wealth.md#every-places-purse`, `wealth.md#talents-that-find-more` |
| Loot on a dungeon floor, items a floor | `dungeons.md#loot-on-the-floor` |
| A magic item's worth, its price in shops | `shops.md#magic-items` |
| Theft from a shop | `shops.md#theft` |
| A shop's new goods (restocking), a town's trade | `shops.md#new-goods` |
| **Your character** | |
| Character, character creation | `character.md` |
| Name | `character.md#name` |
| Age, birthday, birth sign | `character.md#age-birthday-and-sign`, `horoscope.md#what-a-sign-does` |
| Race | `races.md` (a race: its row) |
| Calling (an archer, a captain of a people) | `creature-bodies.md#callings` |
| A skeleton, a zombie, or a wight of another creature | `creature-bodies.md#the-dead-of-other-creatures` |
| Template, lineage, a half-elf being a human with a template | `races.md#half-elves-and-templates` (a template: its row) |
| Peoples you can only meet (orcs and hobgoblins as a race) | `races.md#peoples-you-can-only-meet` (a people: its column) |
| Evil races | `races.md#the-evil-races` |
| Class, class levels | `classes.md`, `classes.md#levels` (a class: its page, `class-ID.md`, as `class-berserker.md`) |
| A class's role and difficulty, choosing a class, the at-a-glance table | `classes.md#at-a-glance`, `first-run.md#choosing-a-class` |
| Which classes a race may take, classes not offered | `classes.md#who-may-take-which` (a race's row: `classes.md#limits-drow`) |
| Starting kit | `starting-kit.md` |
| Background story, its chapters, how rare | `background.md`, `background.md#how-rare` |
| Story, a story's sentence (line), its kind (tier: common, uncommon, rare, fateful) | `background.md#how-rare` |
| Fateful (a story's rarest kind) | `background.md#how-rare` |
| Every story sentence, its conditions and effects; tags and word slots | `background.md#every-sentence` |
| The story screen, the Story page (page 8) | `background.md#when-it-is-told` |
| Horoscope, animal, element, lucky day | `horoscope.md`, `horoscope.md#animals`, `horoscope.md#elements`, `horoscope.md#lucky-days` |
| The great cycle | `horoscope.md#the-great-cycle` |
| An element's season | `horoscope.md#the-elements-seasons` |
| Alignment, good, evil, band | `alignment.md`, `alignment.md#what-moves-you` |
| Faith, the faith of your people, who may take which | `character.md#your-faith` |
| Talent, prerequisites | `talents.md`, `talents.md#choices-and-prerequisites` (a talent: its row) |
| Racial talents | `talents-origins.md#racial-talents` |
| Trade, Crafts, the tools of the trade (Smith, Wright, Gemcutter, Brewster, Pitman, Wortcunner, Spellwright) | `talents-origins.md#crafts-a-craftspersons-trades` (a trade: its row) |
| The craftsperson's two trades at creation | `class-craftsperson.md#trades` |
| Reading an item's make | `crafting.md#reading-an-items-make` |
| Make do and mend, mending in the field | `crafting.md#mending-in-the-field` |
| Maker's mark, a marked piece | `class-craftsperson.md#makers-mark` |
| Master's hand, grades and cuts sooner | `class-craftsperson.md#masters-hand` |
| Quick hands, every craft in half the time | `class-craftsperson.md#quick-hands` |
| Waste not, nothing lost in a craftsperson's hands | `class-craftsperson.md#waste-not` |
| A talent tree (Vigour, Shadow, Delver, …) | its heading, `talents-exploring.md#delver` |
| Class abilities | `classes.md#levels`, `abilities.md` |
| The bard, a bard's cap at 30, Jack of all trades | `class-bard.md` |
| Songs (Inspire, the Lullaby; Music's uses), singing, a song's degrees, shaking a song off, Rousing song, Virtuoso | `abilities.md#songs` |
| Pray, the prayer (Bede, Orison, Prayer, Litany, Miracle), what it answers, what each standing mends | `prayer.md`, `prayer.md#what-it-answers` (a use: its row), `prayer.md#what-it-mends` |
| The price of a prayer (piety it costs), half at an altar of your own faith, Ordained (the priest's cheaper prayer) | `prayer.md#the-price` |
| Strain, a god tired of being asked | `prayer.md#strain` |
| Divine wrath, the one table of a god's punishment | `prayer.md#divine-wrath`, a row: `prayer.md#wrath-ID` |
| Who answers a prayer: the holy and the dark powers by faith, a god that scorns you, unheard | `prayer.md#who-answers` |
| Piety, what your god thinks of you | `piety.md` |
| Standing (chosen, exalted, blessed, favoured, heard, unheard, shunned) | `piety.md#your-standing` |
| A god's gifts, talents given at a standing (the Mynster's Smite) | `piety.md#gifts` (a gift: its row) |
| What pleases a god, the deeds of each faith | `piety.md#what-pleases-your-god` |
| Where a god's opinion starts; nothing fades with time | `piety.md#where-you-start` |
| Worship: praying at your own altar with nothing to ask | `piety.md#worship` |
| Anointed (the paladin's faster piety) | `piety.md#anointed` |
| Offerings, sacrifice: things laid on your own altar | `altars-forges-springs.md#offerings` |
| Offences, an offering that insults a god | `altars-forges-springs.md#offences` |
| The living offered on an altar | `altars-forges-springs.md#the-living` |
| The dark powers' twists (Mutter, Whisper, Invocation, Rite, Pact) | `prayer.md#the-dark-powers-answers` |
| Defiled ground (Defile cursing the ground) | `cursed-and-hallowed.md#defiled-ground` |
| Stats (Strength, Dexterity, …), score | `stats.md` (a stat: its row) |
| Modifier | `stats.md#modifiers` |
| Check, difficulty, contest (no sure ends) | `stats.md#checks-and-contests` |
| Potential | `stats.md#potentials` |
| Stat training, training marks of a stat | `stats.md#raising-your-stats` |
| The daily check | `stats.md#the-checks` |
| Drained stats, stat damage | `stats.md#drained-stats`, `diseases.md#stat-damage` |
| Skills, trained and untrained | `skills.md` (a skill: its row); what each gives: `skill-benefits.md` |
| Skill rolls, skill marks | `skills.md#improving-a-skill` |
| Affinity (easy or hard to learn) | `skills.md#affinity` |
| School skills (Evocation, Necromancy, … as skills) | `schools.md#school-skills` |
| A skill's ladder (what it gives by value: Music's song degrees and difficulty, …) | `skill-benefits.md` |
| Noticing (by creatures and by you), being noticed, stillness, a busy watcher | `skill-uses.md#being-noticed` |
| Hide, Quiet, Notice, Listen (the four stealth and senses numbers) | `skill-uses.md#hide-quiet-notice-listen` |
| Beacon (the light you give off, against noticing) | `light.md#your-light-gives-you-away` |
| Stealing | `skill-uses.md#stealing` |
| Feinting (a lie in combat, Bluff's use) | `skill-uses.md#feinting` |
| Intimidating (a threat at one foe) | `skill-uses.md#intimidating` |
| Treating yourself, binding a wound | `skill-uses.md#treating-yourself` |
| Fletching, brittle arrows and bolts, a knife | `skill-uses.md#fletching` |
| Arrowhead, a batch (counted recipe), sling stones, flaming arrows (made) | `handcraft.md#batches-arrowheads-arrows-and-stones` |
| Profession, recipe | `skill-uses.md#professions` |
| Crafting, forging, a recipe, stock to forge from | `crafting.md`, `forging.md#forging-a-weapon` (a recipe: its row, `recipe-ID`) |
| Hand-made weapons, knapping flint, a bone or flint knife, a club, a staff by hand | `handcraft.md#making-a-weapon-by-hand` |
| Masterwork (crafted), a crafted item's grade, margin | `crafting.md#how-well-it-comes-out` |
| Brewing, potion recipes, Alchemy's recipes, a failed brew (murky draught, brewer's blunder) | `recipes-alchemy.md`, `recipes-alchemy.md#how-a-brew-goes` (a recipe: its row, `brew-ID`) |
| Foraging | `skill-uses.md#foraging` |
| Looking things over, Merchant's eye (Appraise's use) | `skill-uses.md#looking-things-over` |
| Crafting, a craft skill, craft points, who works which material, a material's work | `crafting.md`, `crafting.md#which-skill-makes-what` |
| Salvage, taking an item apart, a gem chipped or shattered | `salvage.md` |
| Scrap, salvaging small things in batches (coins, arrowheads) | `salvage.md#scrap`, `salvage.md#small-things-and-stacks` |
| Magic crystal, a crystal's colour, consuming a crystal | `crystals.md`, a colour `crystals.md#crystal-ID` (`crystals.md#crystal-red`), `crystals.md#consuming-a-crystal` |
| Heart-crystal, soul-fetter (rare materials) | `crystals.md#rare-materials`; what they do: `enchanting.md#the-rare-materials` |
| Seal (in enchanting) | `enchanting.md#keeping-magic-out-with-seals` |
| Enchanting, Kindle, Quicken, Unbind, an enchanting recipe | `enchanting.md`, `enchanting.md#enchanting-an-item` |
| Reach (an enchanter's item level), warped (an enchanting check failed badly) | `enchanting.md#how-strong-the-magic-is`, `enchanting.md#the-check` |
| Cut, gem cutting, a re-cut, a gem's cut grade | `gem-cutting.md`, `gem-cutting.md#how-well-it-comes-out` |
| Set, setting a gem in an item, a gem chipped in the setting | `gem-cutting.md#setting-a-gem` |
| Jewellery, making rings and amulets, a bone amulet | `jewellery.md` |
| Gather, gathering herbs, the glowing fungus | `herbs.md#gathering` |
| Herbs (in general) | `herbs.md` |
| Abilities, the abilities menu | `abilities.md#the-abilities-menu` |
| Experience, XP, levels | `experience.md`, `experience.md#levels` |
| The level curve to 100, the XP of every level | `experience.md#levels` |
| Experience for discoveries | `experience.md#experience-for-something-new` |
| A level-up, what a level gives | `experience.md#levelling-up` |
| Levelling up: every choice a level brings (the level-up screen) | `experience.md#when-you-level-up` |
| **Fighting** | |
| To hit, the 2d12 roll | `combat.md#hitting` |
| Finesse weapon | `combat.md#finesse-weapons` |
| Defence (Dodge, Parry, Armour, Shield, Natural, Deflection) | `combat.md#defence` |
| Critical, threat, confirmed critical | `combat.md#criticals` |
| Damage | `combat.md#damage` |
| Protection | `combat.md#protection` |
| Sneak attack, sneak multiplier | `sneak-attacks.md#what-makes-a-sneak-attack`, `sneak-attacks.md#growing-the-multiplier` |
| Unaware, noticed | `sneak-attacks.md#unaware` |
| After a sneak attack (aware), flat-footed | `sneak-attacks.md#after-a-sneak-attack`, `sneak-attacks.md#what-makes-a-sneak-attack` |
| No vitals | `sneak-attacks.md#no-vitals` |
| Resistance, resists, immune, vulnerable | `damage-types.md#armour-and-resistance` |
| Absorbs (necrotic harm heals the undead) | `damage-types.md#what-the-undead-absorb` |
| Big hit | `combat.md#damage` |
| Stance | `stances.md#stances` (a stance: its row) |
| Martial stance (Wind, Stone, River, Serpent stance) | `stances.md#martial-stances` (a stance: its row) |
| Free blow, cleave | `stances.md#free-blows` |
| Stamina | `stances.md#stamina` |
| Hit points, regeneration | `hit-points.md#hit-points`, `healing.md#how-fast-you-heal` |
| Shield (temporary hit points), overheal | `hit-points.md#shields` |
| Death, permadeath | `hit-points.md#death`, `saving.md` |
| Blood, stains | `hit-points.md#blood` |
| Char, scorch marks | `hit-points.md#char` |
| Ranged combat, shooting, throwing | `ranged.md#shooting-and-throwing` |
| Missile weapon, launcher, readied missiles | `ranged.md#getting-ready` |
| Shot distance, long range, a shot from beside the target | `ranged.md#distance` |
| Where a missile goes, missiles in flight | `ranged.md#where-a-missile-goes` |
| Flaming arrows | `ranged.md#flaming-arrows` |
| Weapon skill, its value, marks, their worth, a roll divided near mastery | `weapon-skills.md`, `weapon-skills.md#raising-a-weapon-skill` |
| Armour skills, Light armour, Heavy armour, wearing armour well | `weapon-skills.md#armour-skills` (each: `weapon-skills.md#weapon-skill-light-armour`) |
| Target dummy, training dummy, the Gilde's yard | `weapon-skills.md#target-dummies`, `guild.md#the-yard` |
| Fighting style | `fighting-styles.md` (a style: its row) |
| Martial style (Wind, Stone, River, Serpent style) | `fighting-styles.md#martial-styles` (a style: its row) |
| Two-weapon fighting, off hand | `fighting-styles.md#two-weapons` |
| Third hand, tail, more than two hands (Three-armed, Prehensile-tailed) | `fighting-styles.md#more-than-two-hands` |
| Damage type | `damage-types.md` (a type: its row) |
| Status effect, severity, degrees | `status-effects.md#how-they-work` (a status: its row) |
| Buffs, hexes, and cooldowns | `buffs.md` |
| A shape, a form, a beast's body, a change of race for good | `polymorph.md`, `polymorph.md#a-beasts-body`, `polymorph.md#a-change-for-good` |
| Melded gear (what a shape does to what you carry) | `polymorph.md#what-you-carry` |
| Bear shape, Resume your shape (leaving a shape at will) | `polymorph.md#bear-shape` |
| Every status effect, who causes it | `status-list.md`, `status-list.md#who-causes-it` |
| Resisting a status a creature's attack carries (the check, its stat) | `status-list.md#resisting-a-creatures-attack` |
| Disease, incubation, checks | `diseases.md#how-a-disease-goes`, `diseases.md#checks` |
| Healing, healing paces | `healing.md#how-fast-you-heal` |
| Magical healing (stops bleeding) | `healing.md#magical-healing` |
| Getting your health back, every way; curing bleeding, poison, and disease | `healing.md#getting-your-health-back`, `healing.md#curing-bleeding-poison-and-disease` |
| Mana, mana regeneration | `mana.md#how-much-mana-you-have`, `mana.md#how-fast-it-comes-back` |
| Mana on a kill | `mana.md#mana-on-a-kill` |
| Spending mana | `mana.md#spending-it` |
| Magic, spells, casting | `magic.md`, `magic.md#the-spells` |
| Who can learn (trained in Decipher script) | `learning-spells.md#who-can-learn` |
| Spell difficulty, cantrip | `magic.md#spell-difficulty` |
| Ladder, rung, base | `magic.md#the-spells`, `spellcasting.md#how-a-spell-grows` |
| What talents and items do to a spell (a rung, bigger dice, a bonus, a reroll, a rider) | `spellcasting.md#how-a-spell-grows` |
| Spell shape (bolt, burst, cone, …) | `spellcasting.md#shapes` |
| Spell components (verbal, somatic, material; words, a gesture), what stops each | `spellcasting.md#components` |
| Chanting, the noise of a spell of words | `spellcasting.md#words-are-heard` |
| Spell materials (a gem, herbs, used up as a spell is cast) | `spellcasting.md#materials` |
| Hindrance, armour that hinders casting, the armoured grip | `spellcasting.md#armour-and-gestures` |
| Free hand, a spell's gesture and what you hold, a staff to cast with | `spellcasting.md#the-free-hand` |
| Spell type, what a spell of a damage type does beyond its damage | `spell-types.md` |
| Arc, what an electricity spell does | `spell-types.md` |
| Conducting through water, how far electricity runs in water | `spell-types.md#water-carries-it` |
| Burning | `status-effects.md#burning` |
| Corroded | `status-effects.md#corroded` |
| How a spell resolves (attack, auto, area, touch) | `spellcasting.md#how-a-spell-finds-its-target` |
| Healing spells on the undead (harm instead of healing) | `spell-rules.md#healing-harms-the-undead` |
| Mishap | `learning-spells.md#learning-a-spell` |
| Miscast, the Spellcraft check on casting, the miscast table | `miscasts.md#the-check`, `miscasts.md#the-miscast-table` |
| Protected results, the protected half (a miscast that cannot kill) | `miscasts.md#the-protected-half` |
| Fizzle (a miscast that stops the spell) | `miscasts.md#fizzles` |
| Gate (a miscast's: rift, hellmouth, ... lords' gate), the loosed | `miscasts.md#gates` (a gate: `creatures.md#creature-ID`) |
| A miscast's Pit stair | `miscasts.md#pits` |
| Learning a spell from a grimoire, the study check | `learning-spells.md#learning-a-spell` |
| A spell's value, deepening a spell, rereading a grimoire | `learning-spells.md#how-well-you-know-a-spell` |
| Forgetting a spell, a forgotten spell, value lost to a miscast | `miscasts.md#forgotten-spells` |
| Wand, rod, charges | `wands-and-rods.md#wands`, `wands-and-rods.md#rods` |
| Spell glow, buff, hex (as seen on a creature) | `spell-glow.md#spell-glow` |
| Resource (Rage, Stamina, Inspiration, …) | `resources.md` (a resource: its row; Rage: `rage.md`) |
| **Creatures and people** | |
| Creature, monster | `creatures.md` (a creature: its row) |
| Faction, hostile, peaceful, the berserk, the loosed, the gates | `creatures.md#factions` |
| What creatures do, lurking | `creature-behaviour.md#what-they-do` |
| Attacking a non-hostile creature, an ally, a town's folk | `combat.md#attacking-someone-who-is-not-your-enemy` |
| Peaceful folk, the fey courts | `creatures.md#factions` |
| Incorporeal | `creature-bodies.md#incorporeal-creatures` |
| Elementals | `creature-bodies.md#elementals` |
| No mind, mindless; no eyes, eyeless | `creature-bodies.md#minds-and-eyes` |
| Grades: a greater or lesser creature (big, scrawny, ancient, withered) | `creature-grades.md` |
| A creature's gear and its condition (rusted, Fine) | `creature-gear.md` |
| A creature's numbers (stats, hit points, attacks) | `creature-numbers.md` (the tables: its family's page, `creature-numbers-FAMILY.md`) |
| A creature's craft for surprise (its spot, lurking) | `creature-numbers.md#surprise` |
| Animated object | `animated.md` |
| Mimic | `mimics.md` |
| Ally, your wolf, orders (Come to heel, Hold here, Set on) | `allies.md`, `allies.md#orders` |
| Summon, summon spell, a call (the druid's) | `allies.md#summons`, `allies.md#the-druids-calls` |
| Companion, animal companion, the nose, a companion's level (grade) | `companions.md#companions`, `companions.md#starting-companions`, `companions.md#how-a-companion-grows` |
| The collar, Give | `companions.md#the-collar` |
| Tame, taming | `companions.md#taming` |
| Familiar, a familiar's touch, what it goes for, Call familiar | `familiars.md#familiars`, `familiars.md#the-touch`, `familiars.md#what-it-goes-for`, `familiars.md#call-familiar` |
| A greater familiar's senses, a familiar's bite, the tithe | `familiars.md#a-greater-familiars-senses`, `familiars.md#the-bite`, `familiars.md#the-tithe` |
| Hunter's bond, shared sight, shared buffs | `companions.md#hunters-bond` |
| The companion's talents (Pack tactics, Hunter's bond, Sic 'em) for anyone with Handle animal | `companions.md#hunting-with-your-companion` |
| Wild kinship, an ally's kill paid in full | `allies.md#experience` (the talent: `class-druid.md#talent-wild-kinship`; a class page links its own row) |
| People, townsfolk, chatting, topics, cold greetings (by alignment; a temple by faith) | `npcs.md#chatting` |
| Services (cure, mending, identification, freedom from a curse, training) | `npcs.md#services` |
| Alberich (teaches Mining) | `npcs.md#alberich` |
| Eadric the smith (teaches Metalcraft) | `npcs.md#eadric-the-smith` |
| Ceolred, the smith's apprentice (explains the materials) | `npcs.md#ceolred-the-smiths-apprentice` |
| Goodwill (a town's, cheaper services) | `npcs.md#goodwill` |
| The aristocrat's stipend, their servant in Cēaptūn | `class-aristocrat.md#stipend` |
| Investing, a stake with Factor Wulfrun in Cēaptūn | `shops.md#investing` |
| Invest, the merchant's investing | `class-merchant.md#invest` |
| The craftsperson's patron, a commission | `patron.md`, `patron.md#what-does-the-patron-want` |
| The pedlar's offer, his wares | `npcs.md#the-pedlars-offer` |
| Quest, quest log | `quests.md`, `quests.md#the-quest-log` |
| Why you came (the errand), the ducal ring, the last duke, Heretogaburg | `ascmearc.md#leaving-the-march` |
| Ending, victory, leaving the march (Beorggeat) | `ascmearc.md#leaving-the-march` |
| Sorts of creatures (a quest's), drawn quests | `quests.md#sorts-of-creatures`, `quests.md#drawn-quests` |
| The Weyfarers' Gilde, bounties, ranks | `guild.md`, `guild.md#the-wanted`, `guild.md#ranks` |
| **The game** | |
| Getting started, a first run, the keys you need first | `first-run.md` |
| A task (how do I ...) | `how-do-i.md` |
| Controls, keys, rebinding | `controls.md`, `controls-rebinding.md` |
| Mouse, clicking, the wheel | `controls-menus.md#the-mouse`, `controls-prompts.md#the-mouse-on-the-map` |
| Look mode | `controls-prompts.md#look-mode` |
| Aiming | `controls-prompts.md#aiming` |
| Something beside you, acting at once on the one target | `controls-prompts.md#something-beside-you` |
| Message line, status bar | `the-screen.md#the-screen`, `the-screen.md#messages` |
| Character screen, info pages | `the-screen.md#character`, `the-screen.md#info-pages` |
| The skills screen | `the-screen.md#skills` |
| Main menu, pause menu | `the-screen.md#menus` |
| Settings, reduced effects, palettes | `settings.md`, `settings.md#palettes` |
| Saving, autosave | `saving.md#when-the-game-saves` |
| The saved characters, the graveyard | `saving.md#your-characters-and-the-graveyard` |
