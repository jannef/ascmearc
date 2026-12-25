# Ascmearc design — 12. The character

Part of the design document; the index is [`specification.md`](../specification.md).

## Character creation

- A run starts as a character: a race and a class, chosen on New run or on the command line; otherwise the scenario's own character. No gender is chosen, and the game never names or uses one: a character is "they".
- A class may be closed to some races. New run offers only the open classes, and its Random draws only among them. A scenario's own character is never checked.
- No step chooses a faith: every character starts with none, the priest and the paladin too (#2810), but for a class's starting faith: the berserker starts in the Howl, at no piety, holding its first gift, Rage (#3214). Each race has a faith of its people and may have others open to it (`docs/design/religions.md` §7); a faithless character takes one up by praying at a living altar of a faith open to their race, a prayer that takes a cast's time and costs nothing else. Only a class's starting faith is decided by a class (#2927, #3214): a paladin may take up the Dark, and a goblin or lizardfolk may be a priest (entry requirements per faith are a later design, #2922). Until then a faithless character's Pray away from an altar is refused free, and no class power waits for a faith (a sided one follows the sign of the alignment). The faith moves no roll; once held it changes in play only by heresy. Who answers a prayer is the faith's; what the god thinks of you is piety's ("Piety" below).
- The character has a name of 1 to 20 characters. Left empty, a name is drawn from the race's list.
- Age is drawn within the race's range; the birthday is drawn over the year; the birth date is counted back from the run's start date.
- Starting scores are 10 plus the race's, class's, and birth sign's adjustments, kept within 1 to 40.
- Adjustments are fixed numbers or dice. Races are mostly fixed numbers (their identity); classes roll their key stats and never lower one (#1800: no negative adjustment, no dice that can roll below zero). The player sees only the final scores; the creation screens and the wiki show the adjustments as written.
- Potentials are hidden: a base plus the race's adjustment, never below the starting score. Classes and signs do not change them.
- The race sets the player's eyes, size, hit points, mana, hunger, experience pace, starting skills and weapon skill values, and any racial gifts (natural armour, resistances, disease checks, eating rotten food, noticing in passing, light-blindness).
- The class adjusts scores, trains skills, gives weapon skill values and fighting styles, gives a starting kit, adds to the starting alignment, and through a level table gives class abilities. It gives no hit points, mana, experience pace, skill rolls, or talent picks past creation: those are the race's or everyone's alike (#2807).
- Every roll of character creation draws from its own stream keyed by the choices, so one choice never moves another's rolls. The same seed, choices, name, and start date always make the same character.
- **Balance is deliberately not a goal.** Some combinations are poor (a halfling commoner). Kits are unfair on purpose: the aristocrat sets out rich, the commoner with a stick, two turnips, and bread.
- The starting kit is the class's kit, then the race's items (a lantern for races without darkvision; a race's everyday clothes where the class gave none), then a caster's few random spell scrolls.
- Everyone is dressed: every kit wears something on the body and, but for a barefoot race, on the feet.
- Nobody starts Strained. An ordinary character starts Unburdened, but for the rich classes and a small race's armoured warrior or paladin.
- Everything a run starts with is known by type (scrolls, potions, wands, rods). Starting magic items are unidentified.
- A run on the scenario's own character starts with the scenario's pack alone: no kit, no story, no creation picks.

## Species

- Every species has a racial table (#3022): a race's is its entry in `data/races.toml`; every creature type's is derived from the type when the content loads, in the same shape, deterministic and never stored. A type of a race (drow, duergar, orcs, the townsfolk) has that race's table, and its eyes and size unless it names its own. A people may be met and never offered (orcs, hobgoblins): no one starts as one, but a change of species may make one.
- A derived table: each stat adjustment is the type's score less 10, times a percent; hit points and mana are a percent of the type's own, rounded to the nearest (a half up); size, eyes, natural armour, and resistances are the type's; its talents are the kin talents of its groups (beasts, vermin), each making creatures of the group neutral until one of them is attacked. The percents and the kin table are data (`data/rules/polymorph.toml`).
- Every race is a thinking people: the player's body is `sapient`. A race adds no trait of its own; one that differs gets it through a racial talent.
- **Templates** are layers a body carries whatever its species, as a profane gift is (#3022). Any actor may be given one whose needs (traits) its bearer has; a body changed later keeps it. A template may pull the holder's alignment once as it is given, may exclude another (neither is given while the other is held), and may take away the templates it replaces. All of it is data (`data/templates/`).
- **A lineage** is offered at creation as a race but is none: its character is of the lineage's race and holds its template from birth. The half-elf is a human with the half-elf template: their age, potentials, faiths, kit, and chance of Bluff are the half-elf's; in play they are human (Versatile, the extra skill roll, human growth) with the template's elven side on top (low-light eyes, Spot, a bow's first rank, less hunger, a slower pace of experience, a little more mana each level, Dexterity and Presence). What the game keys by race (names, starting beasts, the story, the talents of a race, the faiths open at an altar, the race the character screen and the graveyard name) reads the lineage.
- Only the wiki shows the tables (Creatures in numbers).
- A **form** is a status that gives its bearer a creature type's body while it lasts: its look, speed, natural attacks, size, eyes, hide, and resistances. The form's table stands in for the bearer's own: each score is the score less its own table's adjustment plus the form's (a dice adjustment at its average, rounded half up), and only while the form lasts; what a level adds still reads the bearer's own scores and species. Hit points keep their share of the maximum as the body changes. Faction and the side of good and evil never change, so a bear-shaped character is still the kobolds' enemy, and the player is still "you". One form at a time: the one begun last wins until it ends. A beast's body (a type that is not sapient) cannot take the actions the polymorph rules list (`data/rules/polymorph.toml` `[beast]`: no reading, casting, talking, wielding, wearing, ...); every body takes the stairs. Everything the bearer carries melds into a form: worn, wielded, and the pack give nothing while it lasts, and no form picks up, drops, or drinks (`[temporary]`); all of it comes back, where it was, as the form ends, and only then does what a gift given in the form bars fall. A beast's body has no slots: a gift's slot effects (a third arm, horns) lie dormant in it, the rest (stats, venom on the bite) still count. Death in a form is death; a creature that dies in one drops what was melded, and its kill counts as its own kind's. Creatures take forms as the player does, and a creature acts by its body: a sheep casts no spells. The hostile spell Sheep (transmutation, a hex) gives its target a sheep's body for a while. A form the bearer took themselves (the druid's level-1 Bear shape, a Transmutation buff) also ends at will: *Resume your shape*, one ability in the one abilities menu, a wait's time; a form another forced on them (a hex) is waited out.
- A **change of species** is for good and never undone: to a race (the potion of polymorph and the polymorph trap draw one at random among those the character is not) or to a creature type. The new table replaces the old: each score moves by the difference of the two adjustments (dice at their average, rounded half up), hit points and mana by the difference of the tables' plus half of it for each level gained up to the levels that add them, the potentials by the difference of the two races' own, and the eyes and the height are the new race's. Every rule that asks the race asks the new one from then on, as of one born to it, and no rule of the old one holds: a half-elf turned dwarf keeps the template and is a dwarf. The old race's talents go and the new table's come; gifts, boons, and templates stay, so a three-armed dwarf turned goblin keeps three arms. What is worn where the new body has no slot drops (a beast's body has none), then the heaviest stack until the load is within the carry limit. Level, skills, talents, spells, faith, and alignment stay, and the experience keeps its share of the way to the next level at the new race's pace. One who becomes a ratfolk gets every step of the craving behind them at their next such meal, in order, and every overdue profane gift; what the craving has changed in one who stops being a ratfolk is for good. A grave or a statue names one turned into a creature type by that type: "Brakka the giant rat".

## Birth sign

- Every year has an animal (12) and an element (5); both advance on the new year, so every pair comes once in a 60-year great cycle. The sign is the birth year's; the player never chooses it.
- Each animal gives two gifts and a flaw, each element two gifts, as granted talents, given as the run starts.
- A flaw is shown dimmed, after "but", and is never a prerequisite.
- Some gifts are actives, used from the abilities menu's Birth sign group, each with a cooldown.
- Each animal and element also has one talent that is picked, not granted, offered only to those born under it.
- Lucky days: five animal–element pairs each have a day of the month. A character born in that year and on that day gets a title and one more gift. The game never mentions lucky days until a character is born on one.
- Calendar flavour: the birthday heals faster; a sign active's cooldown is shorter in the birth month; under the full moon the gifts that reach (scent, stare, night sight) reach farther; in an element's season (months by element, in data) its first gift is a little stronger, said in the gift's words only. It draws nothing and shows no numbers.

## Background story

- A chosen character is told a youth in chapters, one line each, shown as paragraphs.
- Each chapter draws its tier first, then a line of that tier whose conditions hold (race, class, sign, band, talents, skills, earlier lines, age, campaign, a starting beast), falling to the plain line.
- Lines may give stat points, gold, items, skill starts, weapon-skill marks, alignment, a talent, or a flaw. A talent already held is never given twice.
- Nothing is counted across chapters; only a line's own worth is checked against its tier.
- The story is told in words only, never a number or a stat's name. No talent changes its odds.
- A run that ends by leaving (an ending, not death) is told an epilogue the same way: chapters of lines drawn by weight, giving nothing, which may also ask the ending taken, its outcome, the uniques slain, the faith followed at the end, and whether the thirteenth profane gift's doom was on the character. The story's tags and words carry into it.

## Alignment

- Good against evil, as ADOM has law against chaos. Only the player has a score. It is hidden and seen only as one of seven bands (Saintly, Good, Kind, Neutral, Callous, Evil, Wicked).
- Creatures have a fixed alignment (good, neutral, evil), never shown.
- The starting score is the race's plus the class's, nudged by the birth animal. Paladins start Good; thieves and witches Callous; the evil races Callous or Evil.
- Deeds move the score. Moves toward the side the score already leans diminish (small deeds never make a saint); moves back count in full. Deeds draw nothing at random.
- The deeds are data: killing by alignment, attacking a keeper, theft, paying a debt, eating kin, a profane meal, the rite (Consecrate, Defile), prayer, consuming a crystal, a quest's own alignment. A new deed is a new entry plus one hook.
- Crossing into another band says so; smaller moves are silent.
- Good creatures scorn Evil or Wicked characters, and evil creatures scorn Good or Saintly ones: a cold greeting, but their quests are still offered. A temple serves one church: its people also greet coldly a character whose faith the other face answers (a temple of the Light, any of the dark faiths), whatever their band, and greet every church of their own face as their own. Its services and prices are the same for everyone. A good shopkeeper's prices move with the band.
- **Alignment bars nothing but a side**: no class, talent, or ability is refused or greyed by band, and nothing remembers a drop. A power held for a side (the paladin's holy powers for the good; the rite's spells, Consecrate for the good and Defile for the evil, cast only by their side) is held by the sign of the score alone, never the faith: good at 1 or more, evil at −1 or less, neither at exactly 0; not held, it is not listed and does nothing. The owner's exception: a quest may name the bands it is offered to.
- **The two laws** (#1764): the First Law, never call up a fiend (`fiend`) by your own act, and the Second Law, never eat the flesh of a thinking creature (one tagged `sapient`). Each is counted on the player and told once, the first time, in words from data. **The ratfolk craving** (#1804, docs/dev/character.md): a ratfolk who eats the thinking hears "The ancient craving awakens in you." in place of the law's line; each such corpse trains a random stat by a mark, and at counts set in data (10, 25, 50, 100, 200, 300, 400, and 500) a granted talent of the Craving tree changes them for good, each a step toward evil: stronger, faster, hungrier, the calmer stances lost and every stance fought one step more aggressive, hunger's harm doubled and every talent that eases hunger taken for good at 100, immune to disease at 200 and to poison at 400; from 500 a profane gift drawn, and one more every 100 after, each a heavier step toward evil, and the thirteenth gift ever received dooms them. **Surrender to hunger** (#1827): one of another race who has eaten 100 of the thinking may take this Grit talent at a level's pick and crave from then on, the count starting at the pick and every count half again as far (15, 38, 75, … 750, then every 150), their own race's hunger pace growing as a ratfolk's does.

## Piety

- Each god keeps a hidden opinion of the player: a score per faith, from −100 000 to 100 000, of which play uses −200 to 5000 (#2812): every move stops at those ends. The far ends are left for something rare later. Piety is not alignment: alignment is what the player is, piety what their god thinks.
- The player sees only a standing, one word: chosen, exalted, blessed, favoured, heard, unheard, or shunned, by bands across the play range; a score of 0 or more is heard. A prayer reads the standing: heard or better is answered, an unheard or shunned one is not heard. Never a number.
- A score starts at 0, the player's own faith's too: no class starts with a vow (#2810).
- Deeds move it by a few points each, whole: no diminishing. Each side has one base table, what pleases and offends every faith of the Light and every dark one; a faith adds its own deeds and changes the base's. Kills count by their kind and by the victim's tags, and a few by the player's state (the Howl's kills while Raging). A faith with no side notices nothing.
- Only deeds, prayer's price, heresy, worship, and offerings move it: time passing does not, and no score drifts back toward where it started (the owner, 2026-11-29). Alignment does not enter piety, except through the deeds both read.
- Worship: a prayer at a living altar of the player's own faith when nothing ails them that their standing can mend, or when their god does not hear them, is worship. It costs nothing (no regard, no strain, never wrath) and earns a little regard, once a day, up to a modest cap, from any depth below it: the road back from a god's silence. At the cap, or done for the day, a line says worship gives nothing more. The Big Ones worship only at their own crude altar, and the Frogs Beyond never answer, at theirs either. Elsewhere a prayer with nothing to mend is refused, free.
- Offerings: things laid on a living altar of the player's own faith come first: while something their god takes lies there, a prayer there is a sacrifice, at any standing, before the prayer and the worship. Every god takes coin, and each other things of its own, each at a share of its worth in gold (coins at face value, magic not counted); the offering buys regard by that worth and eases the strain as much. Corpses count by their creature's level; some dark gods take the living too: the player's ally or a helpless creature standing on the altar, slain by the player's hand as any kill, leaving no corpse (never a summoned one, a unique, a named one, or a quest's). What the god does not want, every unique, and anything a quest asks for are left lying. It costs nothing and never brings wrath, unless something on the altar offends the god (a spider before the Weaver): then the whole offering is spoiled, buys nothing, the strain rises by the gravest offence's measure, and divine wrath falls once, by the strain, never below the offence's least (a dragon's corpse before the Old Scales: moderate at least). The other side's altar and an old one touch nothing laid on them.
- Crossing into another standing says so, in the faith's own words; smaller moves are silent.
- **Bargains** (#2859): one prayer in six at an old altar strikes a bargain, a talent for life that changes a rule for good and for ill, never purely either (Blind prophet, Death's debtor, Glass saint, Hole in the world, Never hungry, Gold-touched, Inside out, Wed to the blade, Echo, The Follower). Several can be held, each once; a bargain spends the altar. A run can be won under any of them. An old altar's other answers are small.
- Gifts: a god may give talents at bands of its standing, open to every class (the Mynster: Lay on hands at favoured, Smite at blessed, Holy wrath at exalted; the Howl: Rage at heard, then a stage of rage at favoured, blessed and exalted). Taking up a faith gives the gifts of the band one stands at, and reaching a band with one's own god gives its gifts and those of the bands below not yet held, each said as a talent gained. A gift is never taken back when the regard falls, and a gift of a side lies dormant while the player does not lean to it. Design: #2796 §3.
- Two classes enhance piety, as everyone has it (#2796 §6): the priest's Ordained makes an answered prayer cost less regard, and the paladin's Anointed makes every gain of regard more (deeds, kills, worship, offerings; worship still stops at its cap). A loss is never more or less. The strain is the same for everyone.
- Piety bars nothing the victory needs, and never touches the ratfolk craving: it reads its meals as deeds and changes nothing of it.

## Stats

- Six stats: Strength, Dexterity, Toughness, Intelligence, Willpower, Presence. Scores are integers, 10 average.
- Modifiers as in D&D 3.5. They are never shown: not in the UI, messages, or player dumps.
- Each stat has a hidden potential: the score it grows towards.
- Every rule reads the effective score: the stored score plus worn items, less status penalties, hunger, and stat damage, within 1 to 40. Items never change stored scores.
- The player sees their own effective scores, never a creature's, never a potential.
- Training: using a stat earns hidden marks. At each level-up and once a day at dawn, a stat may rise by a check against a price that steepens past the potential.
- The player never picks a stat to raise (the owner, #220): a score grows by use, never by a choice at a level.
- Races grow differently, as data per race and stat: potentials multiplied at creation (humans every stat ×1.5, half-orcs the physical stats ×2.5, half-elves the mental stats ×1.5), and marks, a stat's or a skill's, counting more (humans and half-orcs ×1.25: a mark counts twice one time in four).
- Marks may go negative through a few deliberate deeds (starving, fainting, overloading, stepping on a known trap, getting caught stealing); a negative pile may drop the score. Bad luck alone takes nothing.
- A warning in words always precedes a drop.
- Nothing numeric is shown for training; the wiki states the rules exactly.
- Stat damage (from diseases) mends a point a day once no disease shows. Drain (some undead) takes points for good; the potential stays, so training wins them back. A drain never kills and never takes a score below a floor.

## Burden

- ADOM-like: a carrying limit from the Strength and Toughness scores (never modifiers) and size; D&D 3.5's thirds give Unburdened, Burdened, Strained, Overloaded.
- Burden slows every action, caps Dexterity's Defence, and makes footsteps louder.
- Overloaded cannot move at all; everything else still works. Picking up is always allowed, even into Overloaded.
- Dwarves ignore Burdened, not worse.
- Creatures follow the same rules.
- The player sees their burden in words and the weights where they change; never a modifier, never another actor's load.
- Nothing is stored: burden follows from inventory, stats, and content.

## Hunger

- An ADOM-like nutrition counter. Game time burns it at the body's resting pace, which follows its mass to the ¾ power; what the player does burns more by how hard it is (walking, fighting, digging, swimming, climbing, struggling; a slowing load harder still); creatures do not hunger.
- The body: a height rolled from the race at creation, a mass from that height by the race's build, moved by Strength and Toughness as trained (never by items or statuses). The mass is the player's weight on ice too. The player sees words for height and build, never numbers.
- States: Bloated, Satiated, Not hungry, Hungry, Weak, Fainting, Starving. Weak lowers stats, Fainting faints, Starving stops healing and mana and kills in time; Bloated slows.
- Halflings (Second breakfast, given at creation): a big appetite for a small body, Bloated never slows them, they hold twice the nutrition before overeating (the states' bands unchanged), and digesting while Bloated slowly earns training marks in every stat.
- Getting hungrier into Hungry or worse stops rests and long actions and waits at `--more--`.
- Each overworld step while Fainting or Starving asks first, judged by the state alone so it gives no number away.
- Meals take turns and can be interrupted; nothing is eaten until the last turn. Overeating may make the player vomit.
- Food rots by its age alone: fresh, old, rotten, gone. Rotten food may sicken and expose to disease.
- The player never sees food's age or stage: "eating stays a gamble" (the owner). Only a trained eye (Appraise, Survival) judges freshness in words.
- Corpses are food that rots. Eating a fresh corpse may give training marks, rarely widen a potential, or teach a skill (literate casters Decipher script, the quest wizards Spellcraft), by creature traits and type. The effects are never shown before trying; the wiki states them.
- Everlasting corpses (the unique layer bosses) never rot. Eating a profane corpse grants its signature gift and drawn profane gifts and is the gravest sin; no profane gift is ever given twice, even after it is lost; the thirteenth ever received dooms the character to die 13 days later to the hour, whatever protects them, and the run can still be won before then; nothing asks and nothing marks it.

## Skills

- ADOM-like. A skill is trained (it has a value, 0 to 255, 100 a master) or untrained (it does not exist for that actor: not shown, no marks, nothing given). Trained at 0 is not untrained.
- Items and talents add to what a skill gives, never to its trained value. Concentration gives nothing untrained, whatever raises it.
- Race and class train skills by dice at creation. Some class skills come only by chance, never re-rolled. Humans add one more class skill.
- Marks: a meaningful use of a trained skill may earn a mark, from the training stream. Marks are a silent reservoir of 0 to 255, one scale for every skill; they raise nothing by themselves: no skill rolls by itself (the owner, #3358). Full marks stay full until a roll drains them.
- Rolls: a value grows only by skill rolls. Each level gives rolls (two for everyone, more by race and Intelligence), spent on trained skills of the player's choice. Every other action is refused while rolls are unspent.
- Diminishing returns are one rule for every skill, weapon skill, style, and spell (the owner, #4018): every so many points of the value halve what its marks count for (`[rolls] halving` in `data/skills.toml`); with no marks a roll adds exactly 1. The rule never balances one skill against another; how each skill earns its marks does, and only that.
- A roll throws the die set on the ladder by what the marks count for, then spends half the marks.
- **Affinities** (#4019): the class's, the race's, the birth sign's, and a trade's for a skill add up, held within -4 to 6. Each point puts the halvings a little further apart (`[rolls] affinity`). It is the one thing that makes one character learn a skill faster than another, and does nothing for a skill not trained.
- The level-up screen shows each skill's die and where it comes from. A roll is said in words ("Your stealth improves."), never the number.
- Skills get no keys of their own. A skill with an active use is an ability in the one abilities menu. Passive skills and skills the rules read are not listed.
- Never shown: a benefit's number, a mark, a chance, an untrained skill, a creature's skills.
- **Knowledge** (the owner: know your enemy) is passive: it helps the player resist a creature's drain, disease, or hold, only by how far the skill stands above the creature's level. Above it at all, look mode names what that kind resists, in words.
- **Balance** eases rough ground, burden, and staggering. **Swim** makes wading cheaper and helps in a plunge through ice.
- Deep water: anyone may enter, never Strained (the owner: the untrained just fail far more often). A step into it always asks first, with no setting to turn it off (the owner). Every turn spent in it is a Swim check (Swim, not Athletics: the owner), and so is every step out of it; the untrained, burden, and worn gear (armour above all) make it much harder. Failed, a step makes no headway, and the water takes a tenth to a third of maximum hit points by how badly it failed, unresisted: it can drown the player. Water walking asks no check. Afloat, nothing is dropped, picked up, rested, searched, dug, or lit.
  - Paper gets wet: each turn afloat, every carried stack of paper (scrolls, grimoires, letters, books) may lose one item, far likelier after a failed check; a quest's object never. Nothing keeps paper dry yet.
  - Swimming creatures (the owner: "regular monsters that have automatic success on swimming checks") go into deep water: they chase, flee, and path through it and never fail. Otherwise they are ordinary monsters, spawning and wandering on land. Every other creature, allies too, avoids deep water and is never pushed or swapped into it.
- **Intimidate** frightens a hostile that hears and sees the player. **Bluff** feints with every melee attack: now and then the foe is Staggered; no background gives it (the owner); its use is Throw your voice (#2795 §2). Neither has a check when a thief is caught: a caught thief stays caught (the owner).
- **Appraise** tells unknown carried things now and then, by the hour, and judges food's freshness; from 50 (`rules/tuning.toml` `[merchants_eye]`) its use, Merchant's eye, identifies a carried thing on demand, for the time of a reading (#2806). The merchant starts with it and learns it easily; the bard has it by chance. **Negotiation** sets shop prices. **Alchemy** and **Enchanting** recognise potions and magic the same way.
- **Mining**: only the trained dig. **Herbalism** finds herbs while foraging and gathers more from fungus.
- **Heal**'s use treats the player's own bleeding, poison, or shown disease, or an ally's beside them, a quarter of a minute a try.
  - Each try is an Intelligence check. Bleeding stops when it succeeds; poison eases a degree; a disease gets a check counted toward recovery, never an outright cure.
  - Any try may be repeated at once.
- **Steal**'s use, in a direction, works on a creature seen there that is not hostile.
  - The contest is the player's Dexterity plus Steal against the victim's Willpower; the tie goes to the thief.
  - Unnoticed, the player takes one whole stack the victim carries but does not wear or wield: its gold if it carries any (the owner's rule, #2119), else one picked at random, because the player never sees a creature's pack. It is a theft deed.
  - Caught, the victim turns hostile; a shopkeeper is outraged as if robbed. In a shop the keeper's notice stands in for the contest ([`07-generation.md`](07-generation.md)).
  - No limit on trying again.
- **Survival**'s use is foraging, in the wild only. The owner: "survival can be used on wilderness map, some chance to gather food items".
  - A forage takes ten minutes and finds food, plus a chance of a herb for a herbalist.
  - Gathering takes herbs from the dungeon's glowing fungus, for the trained in Herbalism only. Each cell of fungus gives one gather, then is picked over for good.
  - Foraging may be tried again at once, and never runs out. Only the outcome is shown, never the chance.
- **Survival**'s second use is **Mark**, once Survival is high enough (the owner: "like hunters mark in wow"): a hostile creature the player sees is marked, and their attacks at it hit surer and harder, more as Survival grows. With enough Handle animal every ally of theirs (companions, summons, tamed beasts, familiars) gets the same against their marks.
  - A mark takes a turn at first, less with more Survival, and trains Survival. Only a few are held at once, more with more Survival; a new one past them ends the oldest. A mark lasts until its creature dies, it is replaced, or the player leaves the level. Look mode shows it.

## Professions and crafting

- A skill with recipes is a profession: Alchemy, Enchanting, Jewelcraft, Metalcraft, Woodcraft. Its row in the abilities menu opens its recipe screen.
- Recipes are known by skill value, never learned. Every recipe is its skill's (the owner): the untrained see none and may make none.
- A recipe's profession is its directory's, not its material's: a flint knife is Woodcraft's, a steel one Metalcraft's.
- A recipe that cannot be made now is greyed with the first reason, in words.
- Making something takes the recipe's time (interrupted, only the time is lost), then one check: the profession's stat, its craft points, and talents, against the difficulty plus the material's work.
- The margin grades the work (plain, Fine, Marvellous, Masterwork). Only the margin counts (no sure ends). A failure gives back part of the stock. Things without an aspect come out plain.
- The forging wizard asks each choice in turn, then the one dialog confirms.
- Fletching: arrows and bolts are Woodcraft recipes. The owner: "Do not require small blade in hand, just in inventory is fine." The count made scales with the margin.
- Temper (Metalcraft) and Whittle (Woodcraft) improve an existing weapon or armour up to three times, harder each try.
- Salvage breaks an item into its materials, anywhere, for anyone: one check per material, half the weight back. Its magic may leave crystals. The item is destroyed either way.
- One trained in the profession of an item's main material reads its make in the item's description, in words: what salvage would give, the improvements left, how hard its stuff is to work.
- Jewelcraft cuts gems (the margin sets the cut) and sets them into an item's ornament.
- Enchanting works crystals into items: Kindle, Quicken, Recast, Imbue, Ennoble, Unbind, and seals that shut a family out of the roll. A crystal may also be consumed for mana.
- Alchemy brews potions from herbs and elemental essences. The maker always knows what they made; a failure makes a murky draught.
- Never made: candles, rope, keys, household goods, cloth.

## Talents

- Talents are knacks picked as the character levels. Each talent is a typed effect read at the one place the rules already read that kind of thing, as magic items are.
- One pick every third level. **Nothing is banked**: every other action is refused until the pick is made. A pick nothing can be spent on is dropped.
- A chosen character also picks at creation (more for some races and classes); a craftsperson's first two creation picks are its trades.
- Heritage talents are offered only at creation and hand out their gift once.
- Prerequisites are checked only at the pick, never again: stored scores, skill values, weapon skill values, level, race, class, eyes, sign, other talents, or any one of several. Never an alignment band.
- Refusals are said in words ("You cannot take Dodge: you need Dexterity 13.").
- Granted talents (class abilities, sign gifts, racial grants) are never on a pick list. One already held when its level comes gives a pick in its place.
- An effect may count only while its holder suffers a named status.
- Whether a talent is worth taking is the data author's call; the load checks only that the data is well formed.
- A rule's number is never shown; the wiki states it.

## Classes and their tables

- Each class has a level table of class abilities (granted talents); its only bonus picks are at creation (the craftsperson's two trades).
- Class abilities are given as the level comes. Nothing is ever taken away.
- Everyday folk (aristocrat, commoner, craftsperson, merchant) have tables too, built around their trade: the aristocrat's Stipend (gold and finds put by each level, handed over by a butler in town), the merchant's Invest (a stake kept with a factor in Cēaptūn that grows or shrinks weekly, `02-worlds.md`; only a merchant invests), the craftsperson's Patron (who commissions graded work and pays for it) and Maker's mark.
- If the town helper dies, their service is lost for good.
- Adventurers' actives are class abilities used from the abilities menu, paid by cooldowns or by a class resource.
- Rage is flown into from the abilities menu and cannot be ended early. Whoever can rage and loses a big share of their maximum hit points (a third, in data) to one harm by another makes a Willpower check; failed, the rage begins against their will, free and taking no time; made, they are told they mastered it, never the numbers. No check while raging or Exhausted. Design: #2994.
- Rage never reads what the rager wears: no rage, stage, or rage talent asks for light armour or none (the owner, #818: "get rid of the whole unarmoured fantasy. Guts has plate armor for example").
- A rage comes in stages, summed from every source that gives one (the Rage ability, a unique that rages, up to a cap in data): each stage is the whole raise of Raging again, and what raging forbids is the same at every stage. A rage begins with the stages held then; the player is never told how many. Design: #3210.
- Blind fury, Kinbane's (the profane gift that gives a stage of the rage): while its holder rages, no action of theirs spares a friend, a neutral, or an ally. Moving into anyone attacks them, and every action that picks out foes (a rush, a sweep, a cleave, a cry, a song) takes anyone. Who follows them, who talks to them, and what others do are unchanged; a blow at a friend costs what any attack does. Design: #3210.
- The rite has two names, each the other's mirror, and each is a spell (Consecrate of Abjuration, Defile of Necromancy), learned as any spell (the priest's table gives both, the paladin's Consecrate; a scroll or its grimoire teaches anyone) and cast only by the good (Consecrate) or the evil (Defile), by the sign of the score; neither at exactly 0; refused free otherwise. Its time is the spell's casts, a minute. It serves no god: no faith, standing, strain, or wrath enters it. Beside an altar that is not already old (spent, hallowed, unhallowed, crude, a home altar, the player's own church's), either rite makes it an old altar, no god's (the owner, 2026-12-04: "just make those altars faithless"). With no altar, Consecrate lifts unholy ground and Defile curses the ground about the player (a cursed room, made in play), and inside unholy ground the whole level; Consecrate lifts that as any curse. Every use is a deed: good for Consecrate, evil for Defile. In a town an altar made old, or ground cursed, turns the town against the player for the rest of the run (its folk, the town's own faction, hostile; its shops closed), and the rite asks first. Design: the ground from #2197, the spells from #2796 §7.
- Casters' actives are spells, paid in mana, cast by the one cast path. A full caster starts with a cantrip and has about four spells by mid-levels; the bard, paladin, and ranger a cantrip or a boon.
- Everyone with a faith has one prayer, Pray, in the abilities menu's Faith group: it answers what ails them most among what they hold, in a fixed order. What they hold is the band of favour of their standing with their god, the same for every class: heard, wounds; favoured, also hunger, sickness, and poison; blessed, also hexes and holds and the cursed things worn (they fall at the player's feet, as at a temple); exalted, also what was drained, mana, and the names of everything carried, two answers a prayer; chosen, everything at once. Heard, a prayer is always answered and costs some of the god's regard (piety), the same for everyone (less for a priest: Ordained, "Piety"), half at an altar of the player's own faith (the Big Ones pay the whole at theirs); a prayer at another faith's altar of the player's side, or at a crude one, is refused; a prayer at the other side's altar is heresy, which tears away the god's regard, always brings its wrath, and once the regard is gone hands the player to the altar's church if it would have them; a hidden strain tracks asking too much, and a prayer that asks too much brings the god's wrath after its answer: one table, the one source of divine punishment, its tier by how much the god was asked. The faith's face picks who answers (holy or dark), the dark answer comes with a twist; at their own crude altar (which glows an unnatural green) the Big Ones are answered by neither but by a third, alien face, wordless and with no twist, and a god that thinks ill of the player ("Piety") does not hear them.
- The thief has no pool and no finisher: its fight is to be unseen again (stun the foe, vanish and come back, or lie in wait with Lurk), each blow from hiding a sneak attack; Skulk, from the first level, adds to its Hide and Quiet. Trained wind is off the thief's table.
- Songs are the Music skill's uses, as taming is Handle animal's: anyone trained in Music sings, from the abilities menu, each song whose Music it asks for they have; a class only enhances them (the bard starts with Music high, its Rousing song makes Inspire cheaper, Virtuoso makes every song free). Each is paid in one thing, heard by everyone in earshot; hostile hearers resist. The pool a song is paid in (Inspiration) comes with the song.
- Reprieves (Rise from the ashes, Doom of their kind, and their kin) save from death once in a life each. Starving and choking still kill.
- Every kill of the player's is tallied by creature type (kill quests read it).

## Weapon skills

- ADOM-like categories of weapons. A weapon skill has a value 0 to 255 on the regular skills' scale (100 a master), and each benefit is a curve over value, straight between its points (a benefit that rises by 1 still steps at the ten). A value comes only from the skill's own rolls, starting values, and talents: no skill raises another.
- A weapon skill or style not held does not exist for its owner (not listed, nothing given); its first mark adds it at value 1, which gives nothing yet.
- Only the player trains. Every hit on someone trains its skill; a miss teaches a weapon skill and a fighting style nothing. Marks shrink against weaker foes and as the value rises; nothing rolls for marks. Bonuses to marks (the stance) round to the nearest mark.
- Growth is the skills' rolls: a level's roll may be spent on a weapon skill or style held; nothing rolls by itself (#3358). A use's marks count onto the skills' one scale at the skill's worth, one percent at every value (a share below one mark is a chance of one), and the ladder reads them as a regular skill's, by the affinity for it.
- Values 10 to 50 grow slowly and 60 to 100 much faster in benefit (to-hit, damage, threat, Parry); speed grows evenly, every point worth the same, from nothing at 0 to the skill's or style's speed at 100; a benefit that rises by 1 a step reads its step's (37 as 30), one that jumps by more grows between, and past 100 the last. Fighting alone raises nothing: only the rolls spent on a skill raise it, bigger for the fighting done.
- Bare hands and kicks roll one die that grows with the Unarmed value, 1d3 untrained to 1d12 at 90; creatures without the skill keep 1d3. A talent's bare-hand die (Clawed) is a floor under it; a kick die (Mighty kick, Hoofed) rolls the bigger of the two, its bonus on top when the bare hands' die is at least as big (#3011).
- Target dummies train only the first values (20, shots 40), at half pace, and never die. No daily cap.
- A roll is said in words; benefits are never shown, though the character screen's attack line shows the totals.
- **Armour skills** (spell components design §7): Light armour and Heavy armour, on the same scale, marks, and rolls. Every piece of armour names one (padded and leather, buckler and small shield, cap and iron helm, gloves, boots light; mail and plate, large and tower shield, great helm, gauntlets, iron-shod boots heavy). Every attack aimed at the player marks each skill of which a piece is worn, once, a hit more, weighed by the attacker's level; every spell with a gesture cast in armour marks the skills of the pieces that hinder it, weighed by the spell's difficulty less 8. A value raises the Dexterity cap of the skill's pieces, gives Protection while the body armour is of the skill, and eases the casting hindrance of the skill's pieces (#2822; Battle caster no longer eases it). Listed in the Skills screen's Armour section. The warrior, paladin, ranger, and thief start with values in them; Stalwart asks for 20 in either.

## Fighting styles

- How weapons are held, as skills with the weapon skills' values, marks, and benefits (after AD&D 2e's *Complete Fighter's Handbook*). One grip is at most one style.
- The styles: Duelist, Twin Blades, Great Weapon, Sword and Board, Two Shields (no talent's choice until held), Marksman, Skirmisher, Staff Fighter, the four martial (stance) styles Wind, Stone, River, and Serpent (hidden; each given at value 1 by its stance's talent), and the caster styles Sniper, Toucher, and Battle caster. Bare hands outside a martial stance are no style's.
- The spell decides the caster style: in armour heavy enough to hinder casting past the armoured grip's threshold, Battle caster; otherwise a spell that rolls to hit is a Toucher's when a touch, a Sniper's else. Every other spell is in no style.
- A style's benefits add to the weapon skill's, only in the style's grip. Every hit trains both, and an attack the shield stops trains the style with a shield as a hit does.
- A stance style is fought in a martial stance instead of a grip, with the weapon skills it lists (most only Unarmed, some also Staves). A blow of one of them made in the stance is the stance style's, ahead of the grip's style (a staff in the stance is not Staff Fighter's); anywhere else it counts for nothing. The stance is taken only with those weapons in hand, and with anything else it trades as neutral.
- Two weapons: both hands strike, each at a penalty that Twin Blades eases, as one action. It takes both weapons' times added, each eased by its own weapon skill, times a share Twin Blades lowers: more than the sum untrained, half of it at mastery.
- Kicks are fought in no style.
- Never shown: a benefit, a penalty, a chance, or a creature's weapon skill values.

## Weapon abilities

- A value in a weapon skill or style teaches abilities, the same for the player and for creatures.
- They work only through what the actor fights with.
- Triggered abilities fire by themselves on one combat event each, are free, and never draw when no one qualifies.
- Actives are used from the abilities menu, paid in stamina and a share of the action's time, one per action. Creatures use them too, from their own stamina, now and then when one suits the moment.
- A knockback drives the foe it hits back up to 10 cells, one at a time. One stopped short by a wall or another creature may be slammed: damage for every cell it did not travel, doubled on a critical. One that is planted or rooted is not moved.
- Shown: the line that teaches one, and the menu row (greyed "fires by itself" for triggered ones). Never a value threshold or a chance.
