# Ascmearc design — 11. Statuses, magic, and magic items

Part of the design document; the index is [`specification.md`](../specification.md).

## Status effects

- An actor has one effect of each status, with a severity in degrees. A new dose adds, keeps the highest, or refreshes, by the status's data.
- Statuses tick, ease, and end at their own moments as time passes. How time is cut up (many waits or an hour's rest) never changes the outcome. Actors on other levels are frozen.
- A status may: cost hit points or mana per tick, slow or speed actions, lower or raise stats, change combat numbers, lend eyes or resistance, block action kinds, hold its sufferer, retaliate, put to sleep, disguise, or be followed by another status as it ends.
- Only a buff on its own bearer may hasten; a hex or a damage spell's status never does.
- A blocked action is refused before it is tried and takes no time; the abilities menu greys out what a status blocks. A status that blocks casting blocks every spell and every spending of mana.
- A spell names its components: words (verbal), a gesture (somatic), or both. A status may deny components instead of blocking casting: Silenced and Engulfed deny words, Webbed a gesture. A spell needing a denied component is refused like a blocked action, the player's and a creature's alike; the rest still go (a silenced caster casts its gestured spells). Scrolls, wands, rods, prayer, and abilities have no components. The abilities menu shows a spell's components as letters after its name. A spell with a gesture also needs one free hand: a signing hand (main, off, or a grown third; not a tail) that is empty or holds a staff (`spell_hand`). Two picked talents free more: Spell in hand a weapon of its chosen weapon skill, Shield-hand signs a shield while the caster is practised enough in the shield's own armour skill (Light armour for the light shields, Heavy armour for the heavy). Without one the spell is refused (no time, no mana), the player's and a creature's alike; a buckler fills its hand, and a spoken-only spell needs none. A few strong spells also name a material their caster's own cast uses up as it goes off (a fizzle keeps it): a loose gem worth at least some gold, the least valuable such gem first, or a number of herbs, the biggest stack first. Without it the cast is refused, the player's and a creature's alike; scrolls and wands need none. A creature type that knows such a spell carries its material for certain, and leaves what it has not used where it dies.
- Worn armour hinders a spell's gestures by its weight: every piece of body armour, helmet, gloves, boots, or shield, the light ones too, hinders by its real weight (so a mithril piece two fifths as much as steel), less its own Mage-wrought ease, then less its armour skill's percent (Light armour all of it at the top, Heavy armour half; #2822). Only a spell with a gesture pays the hindrance, in mana and in miscast difficulty; a spoken-only spell costs the same in plate as in a robe. Armour heavy enough to hinder past a threshold, before any ease, puts every spell in the armoured grip (#2820).
- Holds and bonds (Held, Webbed, Pinned) are broken by struggling, a check. A hold ends when its holder dies, leaves, or stops being beside the held one.
- A death by a status tick is credited to whoever caused it.
- Fear has one rule for every source but Hound's bay, whoever it falls on, the player included: a war cry, Intimidate, a roar, a creature's blow, gaze, or aura, the Fear spell (cast, read, or a vial of nightmares thrown), Rebuke, a rod of terror, a vial of nightmares drunk, and a miscast's flinch. The mindless, those immune to it, and the warded pay it no heed; anyone else makes a Willpower check against the source's difficulty and, failing, is Frightened. The sources keep their own reach, difficulty, and degrees; a spell's, a rod's, a drink's, and a miscast's difficulty is fixed in its data, and a threat's (a war cry, Intimidate) adds the threatener's Strength modifier and Intimidate. Rebuke is the one exception: the mindless dead take its fear with no check. Hound's bay, a birth sign's gift, is outside the rule: every lesser hostile that hears it flees with no check, the mindless too, unless immune or warded.
- A status that kills at its maximum by turning to stone leaves a statue.
- Cooldowns are statuses that only time lifts: a visible limit; nothing counts uses.
- Every buff shows, whatever its source; every hex shows on creatures. The player sees statuses by name, never a severity or a timer. A mimic's disguise is not a buff and never shows.
- A buff or hex makes its bearer's glyph glow in its school's colour. The glow is only drawn: it sheds no light.

## Healing

- Hit points come back over time at a pace set by Toughness. The one rate is the slowest of the slowing effects, else the fastest of the hastening ones, times resting, special rooms, and worn regeneration.
- Bleeding stops healing; a Starving player heals nothing.

## Mana

- Mana is a second pool beside hit points, built the same way: a maximum from the race, the mental stats, items, and Concentration; it grows with levels past where hit points stop.
- Spells, rods, and a summoner's summons spend it. Blood magic refills it from hit points.
- Spending is one path: refused (nothing spent) when short. Talents and items may cut costs, never more than half together.
- It regenerates by Willpower; slowed by statuses and starving; quickened by resting, a sanctuary, talents, items, and skill. Burden, temperature, and stances never touch it.
- Taking off what raised the maximum cuts mana to the new maximum. A status penalty never takes mana away.
- The player sees their own mana and maximum, never a creature's, never the pace.
- Every new system says how it interacts with mana, if at all.

## Spells

- The schools of magic are D&D 3.5's eight: abjuration, conjuration, divination, enchantment, evocation, illusion, necromancy, transmutation. A spell is in the school its effect belongs to there: conjuration takes summoning, teleportation, creation (matter from nothing), and healing.
- A spell is data: difficulty (1 to 78), school, kind, shape, resolution, damage type, base reach, and its growth as ladders on the caster's effective stats. Talents and items act on it through a fixed set of hooks.
- The difficulty is the target number of its cast check, and its base mana (with a floor), study time, learning experience, backfire, and scroll check are each read off it by their own data. It is never shown in the game.
- There is no cap: nothing checks a spell's strength at load and nothing holds a roll at cast.
- One cast path for everyone (own mana, scroll, wand, flask, creature). Resolution: area (one roll, Evasion halves), auto (never misses), attack and touch (2d12 against Defence; only these can critical).
- Spells spare no one in their area, the caster and allies included: "No spell protects its caster or their allies from it" (the owner).
- Each damage type has an always-on rule beyond its damage: fire burns and melts ice, cold slows and douses, force shoves and shatters, electricity spreads through water and arcs, necrotic bites the weak, acid corrodes the player's armour. Weapons never read these. Poison is no such rule: every hit that does poison damage, a weapon's too, gives a degree of Poisoned (#4641).
- Lightning and fire flash: every cell such a spell reaches, and its caster's cell, is a light source until the player's next action, whoever or whatever cast it, and so do a reflected or forked flight, an arc or conduction, and the fire-type powers (Blaze, rising by fire). It is light like any other: the player sees by it for that turn and remembers what it showed, creatures see the caster by it, walls and darkness stop it, and it dazzles light-blind eyes. A flash the player sees close by (within the distance at which a creature stops a rest) stops a long action (a rest, a run, digging) on its turn. The game's lighting stays on or off by the turn; any fading of the flash is only drawn.
- Area spells may destroy items lying on the floor by type and material. Carried, worn, chest-held, unique, proof, and quest items are never touched.
- Zones (fire, fouled, rime, slick, dark, smoke) lie on the floor for some turns and never spread. Smoke blocks all sight.
- Webs are terrain: a spider's webs and the Web spell's are the same, and the spell lays webs rather than a status. A web may catch whoever walks into it or stands where it appears (a check of Strength or Dexterity, Escape artist, and size); spiders are never caught. Web spell webs stay until burned.
- Spiders spin webs: an idle spider now and then spins a web on a free cell beside it (toward a foe it has seen), on a cooldown, and never while enough webs already lie around it, so it webs its corner and does not fill a level. An ally spins none.
- Fire burns the land: any fire area, and a fire left burning on a cell, sets the burnable terrain it reaches alight (dry and tall grass, grass and flowers, the forest floor, bushes, trees, wooden doors, gates, fences, and furniture, and webs). Each burnable terrain says in its data how long it burns, how long it must stand beside fire (any of the eight cells around it, without a break) before it catches, in each weather, and what it leaves (scorched earth, a charred tree, a broken door); webs and furniture burn away to the ground they stood on. A burning cell gives a lot of light and burns whoever is in it; creatures go round fire and step out of it where they can. Stone, earth, roads, water, marsh, and reeds never burn, so wet ground stops a fire, and the overworld never burns. Rain puts no fire out, but in rain wet ground takes far longer to catch: a grass fire dies out before the grass beside it catches, while a burning tree, which burns long, still lights the grass around it; under a roof and below ground the clear-weather times apply. All of it runs in game time, so a fire burns on through a rest, and a turn costs only the fire due in it, however large the blaze. Dousing puts a fire out, and the cell is what it was.
- Healing magic sears the undead instead, however it reaches them. No player race is undead.
- Familiars are spells: each familiar spell calls a familiar of its tier, and a higher tier is harder to learn and calls a mightier beast. One familiar at a time: while one of the same or a higher tier lives, the call is refused for nothing; one of a lower tier gives way to the new one. A call brings back the familiar its caster remembers when it is of that tier, the same kind and name; else a new one comes, drawn for the caster's race at the first tier, and from one list for everyone at the higher tiers. Each tier adds to the tiers below it: a greater familiar's (tier 2) caster sees through its eyes and smells through its nose, and its blows bite harder at what its caster has hexed; while a fiend familiar (tier 3) lives, a creature dying under its caster's hex pays the caster mana. A familiar called at a higher rung stands higher above its caster's level; at the top rung a natural beast also takes a template by its caster's alignment, celestial if good, infernal if evil, none at exactly neutral (fiends never take one). The witch knows Call familiar from the first level, and her Old craft makes every familiar spell cheaper; the higher tiers are learned from their grimoires.
- A spell a player knows is a skill of its own: it has a value, 10 as it is learned or given and up to the skills' cap of 255, and training marks, and grows as any skill grows. Casting it from one's own mana marks it; a level's skill roll may be spent on it; rereading its grimoire gives it marks and a free roll at once. The spell's own table gives what its value adds, level from 100. Only an own cast of a known spell reads its value; scrolls, wands, and creatures cast at value 10. Spells are shown on the Magic page, not in the skill list (the owner: "make spells just regular skills learned from grimoires").
- Spells are learned only from grimoires, never from scrolls. A scroll casts its spell; a grimoire teaches it.
- Learning comes from Decipher script alone; the untrained cannot learn from a grimoire at all. A class's spells need no skill: "A class row is a way to meet a spell, not part of it" (the owner).
- Studying takes long game time, then one 2d12 check against the spell's difficulty: Intelligence, Decipher script, the skill of the spell's school, and talents add to it, and the spells already known never make it harder. Failure brings a mishap, worse the more the check missed. A read that teaches (a spell learned, a spell deepened) crumbles the grimoire to dust, one of a stack: one grimoire gives at most one step. A failed read crumbles it by a chance in the study data (#1742; the owner: "the grimoire is the resource, and time alone was not enough of a cost").
- Rereading a known spell's grimoire is the same check, longer and harder the higher the spell's value (level from 90). Success gives the spell a fixed share of marks, about half the cap, and one free roll; failure costs the time, no mishap, and the grimoire by that chance; one that survives may be read again at once.
- Each school of magic is also a regular skill of its name, trained only: it adds to the learn and cast checks of its own school's spells and does nothing else, and only those spells train it. The only cost of lacking a school is its missing bonus: "the pain should come from lacking the bonus" (the owner). A casting class starts with its schools by its Spellcraft dice, a step lower for the rest; classes only add. The wizard is the exception: it starts with its first spell, chosen by its race, and only two schools, that spell's and Evocation, both by its Spellcraft dice; a wizard whose spell is Evocation rolls Evocation twice, summed (the owner: "if they get evocation double, give them more starting skill points in it"). The bard is the other: it starts with one spell, chosen by its race (storytellers an Illusion spell, charmers and warrior poets an Enchantment one), and that spell's school alone, by its Spellcraft dice, with no Evocation and no healing (the owner: "we want 3.5 bard, not 5e healer bard").
- Every cast with own mana makes a Spellcraft check as it is paid. A failure rolls on one ordered miscast table, mostly harmless or boons at small misses, worse with the miss. Just above the boons are fizzles (#2819): the spell does not go off, its mana and time are spent. Any other entry follows the spell, which goes off in full. Fizzles and every entry below the safe line cannot kill. A cast can always miscast.
- A miscast may forget spells, a class's too; a forgotten spell is learned again only from its grimoire, "no guard against it" (the owner).
- The player sees learning odds in words only, never numbers.
- Every magical move is a teleport by one rule: a potion of blinking, a mishap, a warp, a rod, the Blink spell, a creature's blink, a miscast's swap. It lands on any walkable cell, traps and ice included, with no check that the lander can walk out. One that lands on a creature is set down on the nearest free cell instead, and both lose a share of their own maximum hit points. A teleport frees its subject of every hold and moves a rooted creature too; only the anchor status stops it, and a level where teleports fail anchors everyone on it (the owner).

## Resources

- Integer pools beside hit points and mana (Rage, Inspiration, Stamina; Stamina also pays for the ascetic's tricks and Smite, which spends half the mana held too and gains dice by it), held once granted (Stamina by every character from creation); any number at once. Creatures hold none.
- Mana is separate: nothing converts between them, and nothing is paid in one else the other.
- A pool regenerates or decays over time, may end at zero, and is built by named events (kills, hits, criticals, being struck).
- A resource may bring a status that lasts exactly as long as the resource.
- An ability that costs a resource is unavailable while short.
- Items raise a pool's maximum or pace but never grant a pool.
- The player sees their own pools, never a creature's, never the pace.

## Checks

- A check is 2d12 plus the stat's modifier against a difficulty; unlike an attack it has no sure ends: a natural 2 or 24 decides nothing alone (#2578). A craft's worst failure (a gem shattered, an item warped, a rig sprung, a fumble object) is failing by a margin in data. A contest pits two rolls; ties go to the side making the check.
- The player never sees a difficulty, a modifier, or a roll.
- Nothing limits retrying.

## Diseases

- Modelled on D&D 3.5: caught by a failed check on exposure (bites, wading in foul water, rotten food), incubated silently, then progressing on a schedule by checks.
- A failed progression takes stat damage (or hit points); enough wins in a row shake it off; some never go by themselves.
- A disease kills only if its data says so.
- The player sees "Diseased" and learns the disease's name after its first progression; nothing while it incubates.
- Remedies (food, potions, temples, spells, prayer) cure by named means.

## Blood and char

- Big hits and kills stain floors and the faces of nearby walls with the victim's blood; fire leaves char the same way, and a fire on the ground soots the floors and walls around it as it burns out.
- Presentation only: no rule reads blood or char. A fight goes exactly the same with or without them, and their placement never draws from a gameplay stream.
- Only damage that wounds draws blood. Bloodless creatures bleed nothing.
- A raging striker's melee blows spill more, a little more for each stage of the rage; a blow that spills nothing still spills nothing.
- Stains accumulate to a cap and mix colours; one kill is subtle, a room of a dozen deaths is soaked. Char darkens the same way.
- Spray stops at opaque cells; blood behind a wall is never seen. Nothing stains on the overworld or on terrain that takes no stain.
- The player sees stains as last seen, named in look mode in words by amount.

## Magic items

- After Path of Exile: base items (weapons, armour, jewellery, tools) roll a rarity (normal, magic, rare) and prefixes and suffixes by item level. Uniques are rares with a set name, a power, and lore.
- Every item found comes of one procedure, wherever it is found (#2161): the place gives how many and the least rarity, and its row in one table of sources (data) says the rest: whether the finder's talents count, whether a rare find may be a unique of the drop pool, whether curses may roll, how the material is drawn, and whether arms and armour get a make. What a finder's talents add to finds applies at fixed steps the same way everywhere and never touches coins or loose gems, which are wealth: coins and loose gems are a purse of the place, by their own table (#2168), rolled apart from its items, and no modifier of items, coins, or gems ever changes another of the three.
- Only base items with a magic kind are ever magic. An item never has two affixes of one category. An affix's tier is drawn evenly among those its item level reaches, up to the fourth: whatever rolls an affix gives no higher one (the owner, #4635).
- Rarity alone limits how many affixes an item holds (the owner, #4635): a magic item one prefix and one suffix at most, a rare three or four, at most two of a kind.
- A stack of ammunition is magic as a whole: every missile shares its affixes, stacks of different magic never join, and it takes only what betters a shot (to hit, damage, typed damage, criticals, banes), never a stat. A shot adds the ammunition's magic to the launcher's.
- Banes: one suffix per kind of creature (a creature trait), adding to hit and damage against that kind only, on weapons, missile weapons, and ammunition; each rare, together about as likely as one ordinary affix.
- Finds of a higher item level are better made.
- A random find (on a floor, in a vault, a chest, a hoard, or a den, a room's own loot, a creature's drop, what a feature leaves) may be made as if from a more dangerous place (#2784): by a chance in data (1 in 4) one item level higher, and from there by the same chance one more, and so on, with no cap; shops, rewards, kits, and what a creature wears never are.
- Found unidentified: rarity shows, affixes and rare names do not, but magic works all the same while worn or wielded. Wearing never identifies.
- Presentation reaches affixes only once identified; nothing can leak them.
- Effects apply only while worn or wielded, never while carried. Attack effects are local on weapons, global elsewhere.
- Magic raises an item's worth: a magic or rare item is priced above its base item, and the price follows what the magic is.
- Each unique comes at most once a run. Most are placed by content once; loot never rolls one, but a unique of the drop pool (#2103) may stand in for a rare find, very rarely, where the find's item level reaches the unique's own: by item level and so danger, never depth.
- The Cracked Resurrection Stone (#2098), a cursed unique ring: whatever dies within 10 cells of its wearer (the wearer, allies, foes) is restored to full health instead half the time, each death rolled anew, never the undead. Restored, it did not die: no experience, loot, corpse, kill count, or on-death effect.
- Unique armour that answers a hit on its wearer (an attack rolled against Defence; never a spell, breath, or blast): Hǣrsceorp (#2115) turns each damaging hit into stamina (more for a critical) and counts as no body armour; the Kettle Hat (#2127) rings at every hit, loud enough to carry 20 cells (a critical's twice as far), staggering whoever beside its wearer fails a Toughness check, never the wearer; Scarhide (#2137) keeps a scar of every critical its wearers suffer, each +1 Armour, maximum hit point, or Toughness at random, on the item, without end.
- Beornhama (#2110), a unique fur cloak: below a quarter of its wearer's hit points, not raging, they fly into a free rage even while Exhausted, at most once in 1,000 turns; a berserker's own Rage filled, anyone else lent 12 rage that only decays. While worn it adds a stage to its wearer's rage, their own or the lent one.
- Gorthak (#2136), a unique great axe: each kill with it is a roar (noise 40); every foe within 6 cells who sees the wielder checks its nerve as against Intimidate and the failed flee Frightened, once a fight; the mindless (most of the undead among them) and the fearless pay no heed.
- The Dōmgeorn (#2130), a unique gold amulet: every death its wearer sees, by any hand or harm, is credited to them as their own kill (experience, tallies, oaths, alignment), a peaceful's too.
- Three unique launchers of the drop pool: Hagolscūr, a sling whose every stone, hit or miss, brings down hail (cold) on the cell it stops at and the eight about it, sparing only the slinger, and leaves those cells iced (rime) for a few turns; Entbana, a sling whose stones have a bane against every creature larger than Small; Fēolaga, a bow whose arrow marks what it hits for its archer, for nothing, as Survival's Mark does, and lets them hold more marks.
- Uniques for the thief: the Fambles (#2119) and Snaffle (#2138) pick pockets with the blows that land (the Fambles with a knife, by the Steal contest; Snaffle by a chance, or the weapon from the hand instead): the gold first, else one thing carried at random, before a killing blow's loot falls. The Stampers (#2120) make the first blow after three steps no hostile saw count as unaware, a sneak attack whatever its target knows, and their steps silent while Unburdened.
- Unique boots and an amulet for the ascetic, the elves, and the half-elves: Lēohtfōt (#2116) builds a point of momentum with every step (to 3), lost to any other action, spent by the next bare-handed blow for +1d6 a point, and at 3 the one struck is knocked a cell back and a flurry's blow costs no stamina; Fǣgerfōt (#2128) gives +1 Dodge for every melee or missile attack that misses its wearer, without a cap, lost to a hit (a sneak attack's too), or to taking it off; the Friþwebbe (#2129) has a hostile thinking creature (not a fiend, undead, or construct) that first becomes aware of its wearer check Willpower against their Presence and Bluff, and failing stand neutral to them and their allies until their side strikes, casts at, or steals from it; making peace is a little good.
- The Fyrwit (#2135), a unique amulet, senses the objects within 12 cells its wearer does not see, through stone and dark: each pile, chest (a mimic as a chest), and magic item worn or wielded in plain view is a mark, the magic ones glinting; never a creature or what it keeps in its pack. An unidentified magic item or wand its wearer carries 200 turns is identified.
- Sindertread (#2142), unique boots: lava is floor to its wearer, fire on the ground never burns them, their kicks burn (2d6 fire) and set a kicked door alight, and every cell they step off is left a weak fire.
- The Dierne (#2143), a unique mace: its blows make no noise and spill no blood. Gorb (#2144), a unique dagger: what its wielder kills with it they eat at once, whole, with all the corpse does, never vomiting.

### Curses

- A few affixes are curses (#1754): of Hunger (hunger comes faster), Leaden (a heavier piece), Plodding (slower steps), each its good twin's effect the other way and of its category, so an item is never both. They are very rare, and only on what is found (loot, creature gear): never a shop's goods, a starting kit, an heirloom, a trader's offer, or enchanting.
- A cursed item, once worn or wielded, will not come off: it cannot be taken off, swapped out, moved, dropped, sold, given, or knocked away ("Your iron ring will not come off.", no time). Everything else about it works.
- A curse is hidden like any affix until identified; putting the item on (or trying to throw it) shows only that it is cursed, not which affix nor the rest. Known, it says "cursed" in its name and description and shows in a colour of its own; its magic adds nothing to its worth.
- A cursed weapon is never thrown: it leaps into the main hand and binds there (what held the hand goes back to the pack), for the throw's time; with a bound thing in that hand already, the throw fails for nothing.
- A temple frees what a curse holds: one price per cursed item worn or wielded (a two-hander counts once), never the pack, all at once or nothing. The items fall at the player's feet, still cursed: worn again, they bind again. A prayer of the blessed frees them the same way; no spell does.

## Scrolls

- Scrolls are read, used up, and cast their spell through the one cast path, free of mana. They never teach. A creature that carries one reads it by the same rules, and a read the player sees names the scroll.
- Unknown scroll types show a random label per run. A type is identified by reading, identify, or the starting kit. A label changes no outcome.
- "Decipher script is how non-casters use scrolls, by a check" (the owner's rule): a known spell reads at once; every other read is a check, never a refusal, and failure keeps the scroll.
- Scroll of identify, scroll of restoration (mends stat damage and drains), and blank scrolls to write on.
- Six rare scrolls change an item (#4625): tempering (one improvement, or its damage mended), kindling (plain to magic), recasting (a magic item's affixes anew), ennobling (magic to rare), quickening (one affix more, where the rarity has room), heightening (one affix up a tier, the only way past the tiers a roll gives). What rolls magic shows three results, one kept. Found by danger, hardly ever sold, never written.
- Anyone who knows a spell may write a scroll of it on a blank scroll (Scribe), if a scroll of it exists: no talent or class. It takes the spell's study time and a few casts' worth of mana, then the study check, made as a first learning's. Failure keeps the blank and spends the mana; a bad miss spoils the blank too. Never a mishap.

## Wands and rods

- A wand holds a spell and charges, sits in the missile weapon slot, and casts through the one cast path at its own rung, drawn once as it is made; never the user's stats.
- Wands are **never recharged** (the owner). There is no Use magic device skill and there are no magic staffs.
- Unknown wand types show a label; charges show once the wand itself is identified.
- A creature that carries a wand or a rod zaps it by the same rules, for a charge or its own mana, and one the player sees names the thing. It need not ready it first.
- A rod holds an effect no spell has, costs mana per use, and never runs out. Its reach grows with Willpower; nothing of the user's level is read.

## Potions and flasks

- Potions are drunk through Consume, in one turn. A creature that carries one drinks it by the same rules, and one seen to work is learned.
- Kinds: heal, cure, mana, stat boost, vision, haste, resistance, lent status, nourish, restore, blink, elixir (a permanent stat point), harm, gamble.
- Unknown types show a word and a colour. The colour follows the effect family, never the type.
- Known potions describe what they do in words, never dice or numbers. Prices are true.
- Any potion may be thrown. A flask casts its spell where it breaks, at the flask's rung and nobody's stats. A healing potion heals whoever it breaks on, foe or friend, and sears an undead (#4640). Other potions spill uselessly.
- Some creatures throw flasks endlessly; a flask in a creature's pack is never thrown or drunk.
- The potion of the unseen makes the drinker invisible: hidden from creatures' sight as the rules of sight say.
