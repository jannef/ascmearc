# Ascmearc design — 10. Combat, traps, doors, digging

Part of the design document; the index is [`specification.md`](../specification.md).

## The blow

- Combat follows D&D 3rd edition on 2d12, with ADOM-like hit points.
- A natural 2 always misses. A natural 22 to 24 always hits, so about one blow in 24 lands whatever the Defence.
- A critical needs a threat and then a confirmation roll. It multiplies the damage.
- Defence is 10 plus one bonus per category, and only the highest bonus in each category counts. Dodge is the exception: its bonuses add up.
- Parry counts against blows only, and against a shot from an adjacent shooter.
- Armour, Dexterity caps, and burden limit the Dexterity bonus.
- Protection soaks physical damage after the critical, so criticals punch through armour. A blow soaked to nothing still counts as a hit for training.
- Penetration ignores some Protection.
- Damage has types. A weapon with two types uses whichever is better against its target. A weapon's type has no rule beyond its damage; the elemental rules belong to spells.
- Added elemental damage is never soaked.
- Every weapon has a tier by how it handles (quick, light, standard, great) and its own attack cost within the tier's band; a weapon of a lighter material swings faster, a heavier one slower, by its weight, within a bound. Bare hands are quick, a throwing weapon thrown and a shield bash have costs of their own, and a creature type's own attack cost overrides its weapon's. Descriptions say the tier in words, never the numbers.
- Everything that makes attacks quicker (the weapon skill and the style, the talents that add to them, attack-speed affixes) adds into one percent off the attack's cost, capped at half; what slows an attack and what quickens it as a state (stance, statuses, rage, burden) multiplies outside that pool.
- A shield on the arm slows every blow and throw beside it by its size and its weight as made (so its material counts), never by more than half; Sword and Board takes up to half of that off. A shield's own bash and two shields (which have their own slowness) are not slowed so. A description says a shield slows blows only when it slows them much.
- Resistance from every source adds up; all of it counts, for the player and creatures alike. A total of 100 % or more is immunity, and vulnerability has no limit. A creature type's own immunity stands apart: nothing lowers it.
- The undead absorb necrotic harm, whatever does it: it does them none, and heals them by what it would have taken. No creature casts it at an undead foe.
- A miss says why it missed (dodged, blocked, parried, glanced off), chosen by the bonus that made it miss.
- Hit points rise linearly with Toughness, plus the race (or the creature type); a class adds none. Rising hit points never run away.
- A shield is temporary hit points, as in D&D or WoW: harm takes it first. One per actor; a larger one replaces a smaller, two never add up. Each source names its own time, and a shield ends when that time is up (Lay on hands' overheal, a minute).
- A big hit (a third of maximum hit points) or a confirmed critical opens bleeding wounds, only for slashing and piercing damage.
- The player's death ends the run, records its cause, and deletes the save.
- The player perceives their own numbers (hit points, Defence, Protection, their own attacks) and a creature's health in words. They never see a creature's numbers, a roll, or a modifier.

## Experience

- The level curve is written in kills of the player's own level. The early levels are discounted.
- The race scales how much experience a level needs, never what is earned; a class does not.
- A kill pays by the level difference: grey kills pay nothing.
- The first kill of each kind pays a bonus. Arriving on a new level pays by its danger, never its depth; a level without a danger pays nothing. Learning a spell from a book pays.
- Only the player's own kills pay: melee, shots, throws, a wound they caused, or a trap they rigged. An ally's kill pays its master at the ally share. A plain trap's kill pays no one.
- Every class ends at level 60, the top of the curve. Hit points stop growing before it; mana grows to it.
- The player sees their level, their experience, and what the next level needs, and nothing more.

## Stances

- The player chooses one of four stances (aggressive, neutral, defensive, coward). Changing stance takes no time.
- A talent may teach a martial stance besides the four: taken by name (changing to it takes no time either), it has its own trade, and stepping more aggressive or more defensive from it steps as from neutral. Without the talent it cannot be taken, nor while the blows in hand are not of the weapons its style lists (`spec/12-character.md` "Fighting styles"); held with other weapons, it trades as neutral.
- Frenzy is a fifth stance that only one's own rage brings (the Rage ability: the berserker's, or a gift's). It cannot be chosen or left while raging.
- Stances trade to-hit and damage against Defence, attack cost, and fleeing. Aggressive and frenzy make the player's weapon skill marks count for more. The numbers are never shown.
- Four martial stances, each a talent at Unarmed 20 that teaches its stance and its style: Wind (quick and evasive; bare hands or a staff), Stone (holds its ground, planted, and drives foes back; bare hands), River (parries, yields and turns; bare hands or a staff), and Serpent (precise, criticals; bare hands).
- A martial stance may plant the one in it: every turn ending where the last one did adds Protection, and once planted they stand fast, never driven from their cell.
- Creatures keep the neutral stance, except a joined escort, which is a coward.

## Free blows

- Free blows are blows beyond an attack's first, all decided in one place: cleave, great cleave, riposte, opportunist, gatekeeper, and a flurry's second blow of bare hands.
- A free blow is a real blow (it trains and kills) but costs no time. Deciding one draws nothing.
- Free blows never chain. Only a cleave may follow a cleave.
- A blow struck in another's turn is told after what it answers.

## Sneak attacks

- An attack that rolls to hit on a target unaware of its attacker, or Stunned, is a sneak attack, for everyone: any actor, any weapon, creatures too. A blow counts at any reach; a shot, a throw, or an attack spell (by exactly a shot's rules) only within a short reach.
- A sneak attack rolls its damage the attacker's sneak multiplier times (2, plus a few steps: talents, the attack's weapon skill at some values (daggers, short blades), a few creatures' own) and adds them; Protection comes off once, after. A confirmed critical stacks: crit × sneak rolls. Nothing caps either.
- A sneak attack is flat-footed: the target's Dexterity and Dodge do not count.
- Every blow of a multi-attack (both hands, a flurry, a creature's several attacks) takes the multiplier; unaware is asked once, before the first blow.
- Against a target without vitals the sneak and critical multipliers are each one less, never below ×1; a threat is still confirmed.

## Surprise

- "Unaware" has one definition and is asked of every attack.
- Then aware: the target of a sneak attack is aware of its attacker afterwards (being struck reveals the attacker); a multi-attack, after its last blow. There is no initiative check and no Surprised status, and a hidden trap surprises nobody.
- An ambushing party on the overworld acts before the player has noticed it, for turns enough (in data) that each member closes and strikes: each member's first attack is a sneak attack, with no check; its later ones are not.
- A creature is unaware of an attacker it does not see now: not noticed, or out of its sight (the dark beyond its darkvision, invisible), whatever it hunts. So an invisible player sneak-attacks a creature with every blow, and so does one in the dark beyond a creature's darkvision that had noticed them and lost sight of them.
- Noticing: every actor notices every other by one check, per pair, every look. The watcher rolls 2d12 + Willpower + Notice (Spot and talents) against a base plus the hider's passive: Dexterity, Hide (Stealth and talents), distance, the light on its cell but its own, its own light as a beacon, a busy watcher, stillness after a wait. No automatic results. A non-hostile is noticed with no check; an attacker is noticed by its target and by every hostile in sight of it. A noticed actor unseen for some turns is forgotten. A creature's Hide and Quiet come from its type's Stealth, its Notice from its Spot, and its Listen from its Listen and ears (data; most types untrained, a few lurkers and stalkers sneaky). Hiding is not for the trained only, but an untrained hider is almost never missed: the base and the Stealth curve keep a world with no training in it playing as if there were no stealth rules (the owner).
- Lurk, the thief's, is passive: no ability, no status. While the thief waits (a wait, each turn of a search or a rest) they are harder to notice, more than stillness alone, and a hostile that steps up beside them without having noticed them takes their blow at once, a sneak attack. At most one such blow a turn, whatever the thief's talents. The blow makes its target notice them and ends a search or a rest.
- How an attack found its target is told after the fact, in the attack's own words, never as a roll.
- Stalker's eye shows which creatures are unaware. That is computed only for a player who has it, so nothing leaks.

## Ranged combat

- Shots need a ready launcher and matching ammunition. Any non-launcher weapon may be thrown, with an improvised penalty unless it is a throwing weapon.
- A missile flies along the line through the target cell, attacks whoever it meets in turn, and lands where it hits or stops.
- Missiles can be picked up again, though a hit may break them.
- A shot is less sure at long range. An adjacent target keeps its Parry against a shot.
- Burning missiles start fires that light by every rule of light.
- Creatures' throws (boulders, stones) need no ammunition and leave nothing behind.
- Missiles reach presentation only for the stretch of their flight the player sees.

## Traps

- Traps are hidden until the player sets one off, sees one go off, or finds it.
- Trap kinds: shot, strike, burst, bolt, pit, alarm, polymorph. Bursts and bolts use the spells' code.
- Trap damage grows with the level's danger. At low danger a trap never kills a full-health first-level character in one go. The owner: "we can't make them too dead right away".
- A plain trap's kill is no one's: it pays no experience and counts for no quest.
- The player may try to sidestep a known trap they step onto deliberately: a check of their dodge, plus what the Dodging skill adds to it (#2829), against the trap's difficulty (#2582). A hidden trap gives no such chance. Dodging also takes a little off a fall into a pit, never below 1.
- A trap on a door or a chest goes off when it is opened or kicked, never when someone walks past. Pits never sit on doors or chests.
- Disarming needs Disable device (or Tinkerer). Failing badly sets the trap off. There is no limit on trying again and no memory of failed tries.
- Rigging needs Disable device (#3125; anyone trained in it rigs: thieves, kobolds). A rigged trap is known to the player, and its kills are the player's.
- Trap messages give no numbers.

## Doors

- A lock is hidden state on a closed door. The player learns a door is locked only by trying it.
- A matching key unlocks and opens a door in one action. A skeleton key opens any lock. A door is never locked again.
- Pick lock is a check that may be retried without limit. Lock difficulty is never shown.
- Wedging shuts a door against creatures, which must kick it in.
- Kicking breaks a door by chance against the kicker's Strength score. Kicking is loud. Kicking a creature is an unarmed attack.
- A broken door (kicked in, blown open) is gone: its cell is the ground it stood on, and the door leaves pieces of its material there, stock for crafting (its count by chance, in data). A burnt door leaves only the ground.
- Creatures open locked doors only with a key.

## Chests

- A chest is a fixture of a cell, never a carried object.
- Whether a chest is locked, and what it holds, is hidden until it is opened, unless the player has Chest-wise.
- A chest opens with a key, Pick lock, or Knock, or it can be kicked open. Smashing destroys some of what is inside, though coins and gems survive a kick.
- A blast destroys any chest it is strong enough to break. A burst trap inside a chest destroys it whatever its strength.
- Some generated chests are mimics.

## Statues

- A creature turned to stone leaves a statue holding what it carried. A statue can be dug through or kicked apart.
- Statues on generated levels may carry the names of the run's petrified dead. The names are decoration only.

## Searching

- One check finds every hidden thing: secret doors, hidden traps, breaches, mimics.
- Waiting is searching. Race and skill decide what the player notices in passing.
- There is no limit on trying again and no memory of failed checks.

## Digging

- Digging needs a digging tool and the Mining skill. It goes on turn after turn and is interrupted like a rest. Work done on a wall is kept between digs.
- Walls on a level's edge never break. No one digs up or down.
- Blasts break every wall weaker than the blast, with no roll.
- A wall dug through on a dungeon floor may give ore, stone, or gems to a trained miner. Veins always give their ore.
