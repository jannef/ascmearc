//! Unique items: each with its base, item level, affixes
//! exactly, power exactly, and lore.

use super::order;
use super::util::capital;
use ascmearc_core::content::{
    Affliction, Content, DialogueId, ItemKind, Power, UniqueDef, ZoneKind, Trait,
};
use ascmearc_core::magic::describe;
use std::fmt::Write as _;

/// This topic's generated files: name and table (`super::generate`).
pub(super) const TABLES: &[(&str, super::Table)] = &[("uniques.md", uniques)];

/// Every unique item of the campaigns the wiki describes, by name.
pub(super) fn uniques(content: &Content) -> String {
    let mut all: Vec<&UniqueDef> = (content.uniques())
        .filter(|u| order::described(content, u.campaign.as_deref()))
        .collect();
    all.sort_by_cached_key(|u| u.listed_name().to_lowercase());
    let mut out = String::from(
        "| Item | Base | Item level | Affixes (tier: what it does) | Power | Carried by | Lore |\n\
         |---|---|:---:|---|---|---|---|\n",
    );
    for u in all {
        let def = content.object(u.object);
        let magic = u.magic();
        let kind = def.kind.or(u.kind).unwrap_or(ItemKind::Ring);
        let affixes: Vec<String> = (magic.rolled(content).iter())
            .map(|r| {
                let does = describe::phrase(r, kind, content);
                let does = ascmearc_core::messages::english_msg(content, &does);
                // One its table sets by hand ("mystic=30") is beyond the tiers or the bases, or
                // rolls dice or gives a light its tier does not.
                let set = !(r.def.tier(r.tier)).is_some_and(|t| (t.min..=t.max).contains(&r.value))
                    || !r.def.bases.contains(&kind)
                    || u.dice(&r.def.id).is_some()
                    || u.light(&r.def.id).is_some();
                let tier = if set {
                    "set".to_string()
                } else {
                    r.tier.to_string()
                };
                format!("{} ({tier}: {does}, value {})", r.def.name, r.value)
            })
            .collect();
        let _ = writeln!(
            out,
            "| {} | {} | {} | {} | {} | {} | {} |",
            u.listed_name(),
            capital(&def.name),
            magic.level,
            affixes.join("; "),
            power_text(content, u),
            carried_by(content, u),
            u.lore.as_deref().unwrap_or("-"),
        );
    }
    out
}

/// The creature types whose gear always or sometimes gives them unique `u` ("Black Wystan"), the
/// traders who may offer it, the quests that pay it, and the drop pool, or "-" when it lies
/// elsewhere (a level's pile or legend).
fn carried_by(content: &Content, u: &UniqueDef) -> String {
    let who: Vec<String> = (content.creature_defs().iter())
        .filter(|c| order::described(content, c.campaign.as_deref()))
        .filter(|c| {
            (c.gear.lines.iter())
                .flat_map(|line| line.one_of.iter())
                .flat_map(|(stacks, _)| stacks.iter())
                .any(|s| *s == u.stack)
        })
        .map(|c| c.name.to_string())
        .chain(offered_by(content, u))
        .chain(rewarded_by(content, u))
        .chain(pooled(content, u))
        .collect();
    if who.is_empty() {
        "-".into()
    } else {
        who.join(", ")
    }
}

/// The traders whose offer may be unique `u` (#808), with the chance: "the pedlar's offer (2%
/// of his offers, shared among 3; once a run)".
fn offered_by(content: &Content, u: &UniqueDef) -> Vec<String> {
    (content.dialogues().iter().enumerate())
        .filter(|(_, d)| order::described(content, d.campaign.as_deref()))
        .filter_map(|(i, d)| {
            let offer = d.offer.as_ref().filter(|o| o.uniques.contains(&u.id))?;
            let who = content.speaker_called(DialogueId(i as u16));
            let percent = f64::from(offer.unique_chance) / 100.0;
            Some(format!(
                "{}'s offer ({percent}% of offers, shared among {}; once a run)",
                capital(&who),
                offer.uniques.len()
            ))
        })
        .collect()
}

/// The drop pool's line for unique `u` (#2103), if it is of the pool: "a rare find of item level
/// 40 or more (1 in 50; once a run)".
fn pooled(content: &Content, u: &UniqueDef) -> Option<String> {
    let chance = content.affixes().unique_pool;
    (u.pool && chance > 0).then(|| {
        format!(
            "a rare find of item level {} or more ({}; once a run)",
            u.magic().level,
            one_in(chance)
        )
    })
}

/// A chance in 10,000 in words: "1 in 50", else "2.5%".
fn one_in(chance: u32) -> String {
    match 10_000 % chance {
        0 => format!("1 in {}", 10_000 / chance),
        _ => format!("{}%", f64::from(chance) / 100.0),
    }
}

/// The quests whose reward is unique `u`, or a taker's reward (#1787): "Master Sigeric's pay in
/// The wizards' quarrel".
fn rewarded_by(content: &Content, u: &UniqueDef) -> Vec<String> {
    (content.quests().iter())
        .filter(|q| order::described(content, q.campaign.as_deref()))
        .flat_map(|q| {
            let own =
                (q.reward.items.contains(&u.stack)).then(|| format!("the reward of {}", q.name));
            let takers = (q.quarrel.takers.iter())
                .filter(|t| t.reward.items.contains(&u.stack))
                .map(|t| format!("{}'s pay in {}", content.speaker_called(t.speaker), q.name));
            own.into_iter().chain(takers).collect::<Vec<_>>()
        })
        .collect()
}

/// What a unique's power does, exactly, and what more it gives besides its affixes (an
/// immunity, a resistance, a bash's damage, invisibility, a douse, a silence, a strain's pace;
/// #2095, #2097, #2112).
fn power_text(content: &Content, u: &UniqueDef) -> String {
    let mut all: Vec<String> = (u.power.as_ref())
        .map(|_| own_power(content, u))
        .into_iter()
        .collect();
    let kind = |k| content.damage_type(k).name.clone();
    all.extend(
        u.immune
            .iter()
            .map(|&k| format!("its bearer is immune to {}", kind(k))),
    );
    all.extend(u.resist.iter().map(|&(k, percent)| match percent {
        p if p < 0 => format!("its bearer takes {}% more {} damage", -p, kind(k)),
        p => format!("its bearer resists {p}% of {} damage", kind(k)),
    }));
    if u.bash != 0 {
        all.push(format!("its bashes deal {:+} damage", u.bash));
    }
    if u.grants.has(Trait::Invisible) {
        all.push("its wearer is invisible, as the Invisible status makes one".into());
    }
    if let Some((resource, on, amount)) = u.resource_build {
        all.push(format!(
            "while it is wielded, {} builds {amount} more {}",
            on.words(),
            content.resource(resource).name.to_lowercase()
        ));
    }
    if u.douse > 0 {
        all.push(format!(
            "every light source within {} cells of its wearer gives no light (lamps, torches, \
             fires, and lights carried, the wearer's own too; nothing is used up)",
            u.douse
        ));
    }
    if u.silence > 0 {
        let side = 2 * u.silence + 1;
        all.push(format!(
            "nobody within {} cells of its wearer ({side} by {side} cells, the wearer and their \
             allies too) can cast a spell or read a scroll; prayer, wands, rods, and abilities \
             that are no spells still work, and a spell already cast goes on",
            u.silence
        ));
    }
    if u.strain_decay != 100 {
        all.push(format!(
            "its wearer's prayer strain passes {}",
            match u.strain_decay {
                200 => "twice as fast".to_string(),
                p => format!("at {p}% of the usual pace"),
            }
        ));
    }
    if u.unarmoured {
        all.push("its wearer counts as wearing no body armour (for Step of the wind)".into());
    }
    if all.is_empty() {
        "-".into()
    } else {
        all.join("; ")
    }
}

/// What a unique's own `power` does, exactly.
fn own_power(content: &Content, u: &UniqueDef) -> String {
    match &u.power {
        None => "-".into(),
        Some(Power::Burst(burst)) => {
            let def = content.spell(burst.spell);
            let kind = (def.damage_type).map_or(String::new(), |k| {
                format!(" {}", content.damage_type(k).name)
            });
            let cells = match burst.radius {
                0 => "the cell".to_string(),
                1 => "the cell and the 8 around it".to_string(),
                r => format!("every cell within {r} of it"),
            };
            let mut text = format!(
                "every shot it looses, hit or miss, bursts on {cells} where the missile stops: \
                 {}{kind} damage to everyone there, allies too (the one struck takes it on top of \
                 the shot), as a {} spell does, its rule and all; its shooter is spared",
                burst.damage, def.name
            );
            if burst.ice > 0 {
                let _ = write!(
                    text,
                    "; those cells are iced for {} turns ({} seconds): whoever starts a turn \
                     there suffers the cold's rule, its shooter too",
                    burst.ice,
                    u32::from(burst.ice) * 6
                );
            }
            text
        }
        Some(Power::Mark { extra }) => format!(
            "a creature hostile to you that its arrow hits is marked for you at once, for nothing, \
             by the rules of [Mark](skill-uses.md#marking-a-foe) (your oldest mark ends past your count); \
             you may hold {extra} marks more"
        ),
        Some(Power::Feller { larger_than, bonus }) => format!(
            "its shots have {bonus:+} to hit and {bonus:+} damage against every creature larger \
             than {}, and nothing more against the rest",
            content.size(*larger_than).name
        ),
        Some(Power::Inflict { hit, added }) => {
            let Affliction::Status {
                status, severity, ..
            } = hit.what
            else {
                return "-".into();
            };
            let name = &content.status(status).name;
            let degrees = if severity == 1 { "degree" } else { "degrees" };
            let when = if hit.chance >= 100 {
                "every hit that leaves".to_string()
            } else {
                format!("{}% of the hits that leave", hit.chance)
            };
            let resisted = (content.status(status).damage_type).map_or(String::new(), |k| {
                let kind = &content.damage_type(k).name;
                format!(" (less for what resists {kind}, none for what is immune)")
            });
            let status =
                format!("{when} its target alive: {severity} {degrees} of {name}{resisted}");
            match added {
                // Added damage lands with every hit, before the status.
                Some(rider) => format!(
                    "every hit adds {} {} damage; {status}",
                    rider.dice,
                    content.damage_type(rider.kind).name
                ),
                None => status,
            }
        }
        Some(Power::Vision(index)) => {
            let eye = &content.vision_profiles()[*index];
            format!(
                "its wearer sees with {} where it is better than their own eyes (each part \
                 counts: the dimmer light seen, the farther darkvision, ultraviolet)",
                eye.name
            )
        }
        Some(Power::Ward { status, .. }) => {
            format!("its wearer is never {}", content.status(*status).name)
        }
        Some(Power::Negate { chance, .. }) => format!(
            "{chance}% of the hits that beat its wearer's Defence (a blow, a shot, a throw, a \
             trap's strike) come to nothing: no damage, no status, nothing the hit would bring; \
             spells, breath, and blasts are not stopped"
        ),
        Some(Power::Light(id)) => {
            let radius = content.light(*id).radius;
            format!(
                "worn or wielded, it sheds a steady light reaching {radius} cells about its \
                 bearer (with a glowing item's light, only the farther-reaching counts; a \
                 lantern adds its own)"
            )
        }
        Some(Power::Range(times)) => {
            let word = match times {
                2 => "twice".to_string(),
                n => format!("{n} times"),
            };
            format!("it shoots {word} as far: its range, and what its affixes add, times {times}")
        }
        Some(Power::Restore { chance, radius }) => format!(
            "whatever dies within {radius} cells of its wearer (the wearer, their allies, and \
             their foes; no line of sight needed) comes back to full hit points instead, \
             {chance}% of the time, rolled anew at every death; never the undead. A creature \
             brought back did not die: no experience, no loot, no corpse, no kill counted"
        ),
        Some(Power::Root { cells, renew }) => format!(
            "a creature its wielder called with a spell, whose time runs out within {cells} cells \
             of them, stays {renew} seconds more, and again each time its time runs out that \
             near (shown as rooted); farther off, it leaves as ever"
        ),
        Some(Power::Shrive(s)) => format!(
            "every blow it lands takes {} points of its wielder's prayer strain off ({} for a \
             critical hit); a blow that kills one of the undead or a fiend takes it all; never \
             below 0, and nothing for one who does not pray",
            s.per_hit, s.per_crit
        ),
        Some(Power::Tally { cap_per_level }) => format!(
            "while its wielder is Raging, every hit point a creature's attack takes from them is \
             owed to it, up to {cap_per_level} × their level ({} at level 30); the next blow \
             struck with it that lands (a hit, soaked or resisted too) adds the whole debt to \
             its damage once (after a critical multiplies the rest; soaked by armour as its own \
             damage is), and the debt is paid. A miss keeps it; the rage's end forgives it. \
             Its description says how much it is owed while you rage: a little (a third of the \
             most or less), much (two thirds or less), a fortune (more)",
            u32::from(*cap_per_level) * 30
        ),
        Some(Power::Grudge { per_hit }) => format!(
            "every attack of a creature's that costs one who carries it (wielded or in the pack) \
             hit points is a grudge against that one creature, not its kind: its blows deal \
             +{per_hit} damage to that creature for each grudge (a critical multiplies it with the \
             rest), without a cap, for as long as both live (across levels too). Its description \
             counts the grudges"
        ),
        Some(Power::Oath {
            resource,
            hp_per_point,
        }) => {
            let name = content.resource(*resource).name.to_lowercase();
            format!(
                "while it is wielded, a class ability paid in {name} may be used with too \
                 little: what you hold is spent, and each point short costs you {hp_per_point} \
                 hit points once the ability is done. Nothing protects you: it may kill you"
            )
        }
        Some(Power::Cast(cast)) => {
            let def = content.spell(cast.spell);
            let kind = (def.damage_type).map_or(String::new(), |k| {
                format!(" {}", content.damage_type(k).name)
            });
            let what = format!(
                "a free {} ({} cells long, {}{kind} damage, whatever the bearer's own magic)",
                def.name, cast.length, cast.damage
            );
            let mut when = Vec::new();
            if cast.on_block > 0 {
                when.push(format!(
                    "{}% of the melee blows it blocks from beside its bearer cast {what} at the \
                     attacker (a missile, or a blow from farther off, never)",
                    cast.on_block
                ));
            }
            if cast.on_bash > 0 {
                when.push(format!(
                    "{}% of its bashes, hit or miss, cast it at the one bashed",
                    cast.on_bash
                ));
            }
            when.join("; ")
        }
        Some(Power::Wakes {
            below,
            every,
            resource,
            stages,
        }) => {
            let def = content.resource(*resource);
            let rage = def
                .status
                .map_or("-".to_string(), |s| content.status(s).name.clone());
            let stages = match *stages {
                1 => "a stage".to_string(),
                n => format!("{n} stages"),
            };
            format!(
                "when a harm leaves its wearer alive below {below}% of their hit points and they \
                 are not {rage}, they become {rage} at once, free, even while Exhausted (which \
                 ends): one with the {} ability gets their {} filled to its maximum; anyone else \
                 a pool of {} that only decays (nothing builds it, no frenzy). The rage ends as \
                 any does, in Exhausted. It then sleeps for {every} turns. While worn it adds \
                 {stages} of [rage](rage.md#stages), to its wearer's own or alone",
                def.name, def.name, def.start
            )
        }
        Some(Power::Roar(roar)) => {
            let status = &content.status(roar.status);
            format!(
                "each kill with a blow of it is a roar (noise {}): every foe within {} cells that \
                 sees the wielder rolls 2d12 + its Willpower modifier against {} + the wielder's \
                 Strength modifier + what their Intimidate adds (the Intimidate skill's check); \
                 on a fail it is {} for {} turns (at most {}) and flees, and it is not checked \
                 again until the fight is over for it. The undead, those without vitals, and \
                 those that never suffer {} pay no heed",
                roar.noise,
                roar.radius,
                content.intimidate().map_or(0, |r| r.difficulty),
                status.name,
                roar.turns,
                status.max,
                status.name
            )
        }
        Some(Power::Credit) => "whatever dies where its wearer sees it, by anyone's hand or of \
             anything (a monster's blow, an ally's, a trap, bleeding, a fall, fire), counts as \
             their own kill: the full experience and the first-kill bonus, quest and bounty \
             counts, oaths, and the alignment change of the kill (a peaceful creature's death \
             too). An ally's kill so counted pays the full experience, not the ally's share"
            .into(),
        Some(Power::Onset { knockback, noise }) => {
            let cells = match knockback {
                1 => "a cell".to_string(),
                n => format!("{n} cells"),
            };
            format!(
                "its wearer's Charge costs no stamina at all, so it reaches any foe they see on an \
                 open way; a charge's blow that hits drives the foe back {cells} along the line, \
                 and one a wall or another creature stops is Staggered; the charge's steps make \
                 {noise}% of a step's noise"
            )
        }
        Some(Power::Thrust(percent)) => format!(
            "a melee blow with it that hits also strikes whoever stands right behind the one \
             struck (friend or foe, the next cell along the line from the wielder), rolled to \
             hit on its own, for {percent}% of the damage (at least 1); thrown, it does not"
        ),
        Some(Power::Grows(growth)) => {
            let every = growth.every;
            let mut rungs = Vec::new();
            for (i, dice) in growth.steps.iter().enumerate() {
                let from = u32::try_from(i).unwrap_or(u32::MAX) * u32::from(every);
                rungs.push(match i {
                    0 => format!("{dice} below level {every}"),
                    _ => format!("{dice} from {from}"),
                });
            }
            format!(
                "its damage dice come from its wielder's character level (a creature's, its \
                 own), a step every {every} levels: {}; and +1 to hit every {} levels",
                rungs.join(", "),
                growth.to_hit_every
            )
        }
        Some(Power::FirstBlood) => "every hit with it on a foe at full hit points is a sure \
             critical, with no roll to confirm it (its own multiplier as ever); a hurt foe takes \
             an ordinary blow"
            .into(),
        Some(Power::Plant { per_turn }) => format!(
            "every turn its bearer ends in the cell they began it in adds {per_turn} Protection, \
             with no cap; a step (or anything that moves them) takes it all away. While it adds \
             any, its bearer is never driven from their cell (knockback, a shove, a spell's \
             push) nor caught flat-footed by an attacker they did not see"
        ),
        Some(Power::Fork { cells, percent }) => format!(
            "every damage spell its wielder casts at one target (a ray, a bolt, a touch; never a \
             cone, a burst, a line, or a hex), hit or miss, also strikes the hostile creature \
             nearest the first within {cells} cells of it, in a clear line, for {percent}% of the \
             damage it rolls, with its own roll to hit where the spell rolls one; never the caster \
             or an ally, and none with no foe there"
        ),
        Some(Power::Spread(cells)) => format!(
            "every hit with it on a creature it leaves alive spreads each hex its wielder laid on \
             that creature to every creature within {cells} cells of it (no line of sight needed), \
             friend or foe but never the wielder, at the same degrees; one that has that hex \
             already keeps the longer. A hit of its wielder's familiar counts while the familiar \
             stands beside them"
        ),
        Some(Power::Nightside {
            dark_below,
            lit_from,
            to_hit,
        }) => format!(
            "its wearer is never dazzled by strong light and never stunned by a Flare's flash. \
             While the light on their own cell is below {dark_below}, every attack they make that \
             rolls to hit (a blow, a shot, a throw, a spell) on a creature whose cell's light is \
             {lit_from} or more gets {to_hit:+} to hit and counts as unaware: no Dexterity or \
             Dodge counts, and it is a sneak attack"
        ),
        Some(Power::Barefoot(bare)) => {
            let slot = content.slot(bare.slot).name.to_lowercase();
            let mut gives = Vec::new();
            match bare.noise {
                0 => gives.push("their steps make no sound at all, on any ground".to_string()),
                100 => {}
                n => gives.push(format!("their steps are {n}% as loud")),
            }
            if bare.dodge != 0 {
                gives.push(format!("{:+} Dodge", bare.dodge));
            }
            if bare.feel_traps {
                gives.push(
                    "every hidden trap on the floor beside and under them is found as they pass \
                     (no roll), and no trap springs when they step on it (it stays armed)"
                        .into(),
                );
            }
            format!(
                "while nothing is worn in its wearer's {slot} slot: {}",
                gives.join("; ")
            )
        }
        Some(Power::Trapwise(radius)) => format!(
            "no trap springs when its wearer steps on it, hidden or known (it stays armed for \
             whoever follows); every hidden trap within {radius} cells of them is found (no roll, \
             no line of sight needed; not secret doors)"
        ),
        Some(Power::Zone {
            kind,
            radius,
            turns,
        }) => {
            let reach = match radius {
                0 => "on the cell".to_string(),
                1 => "within 1 cell".to_string(),
                r => format!("within {r} cells"),
            };
            format!(
                "every shot it looses, hit or miss, leaves {} {reach} of where the missile \
                 stops, for {turns} turns",
                zone_words(*kind)
            )
        }
        Some(Power::Pain {
            resource,
            gain,
            critical,
        }) => {
            let def = content.resource(*resource);
            let pool = &def.name;
            // Everyone holds an `everyone` pool (stamina), so nobody is without it.
            let without = if def.everyone {
                String::new()
            } else {
                format!("; one without {pool} gains nothing")
            };
            format!(
                "every hit on its wearer that does damage (a blow, a shot, a throw) gives them \
                 {gain} {pool}, a critical hit {critical}, up to their most{without}"
            )
        }
        Some(Power::Ring {
            cells,
            stagger,
            difficulty,
        }) => {
            let (status, loudest) = ("Staggered", ascmearc_core::noise::MAX_REACH);
            let degrees = if *stagger == 1 { "degree" } else { "degrees" };
            format!(
                "every hit on its wearer (a blow, a shot, a throw), even one its armour soaks \
                 whole, rings it: a clang heard up to {cells} cells away (a critical hit's \
                 twice as far, at most {loudest}), and every creature beside the wearer, \
                 friend or foe, that fails a Toughness check against {difficulty} is \
                 {status}, {stagger} {degrees} (a critical hit's twice as many, as far as the \
                 status holds); never the wearer"
            )
        }
        Some(Power::Scars) => "every critical hit its wearer suffers (a blow, a shot, a throw) \
             scars it: +1 Armour, +1 maximum hit point, or +1 Toughness, each a third of the \
             time, kept on it for whoever wears it, without end"
            .into(),
        Some(Power::Sense { radius, identify }) => format!(
            "its wearer senses every object within {radius} cells that they do not see, through \
             walls, doors, and dark: each pile, each chest (a mimic shows as a chest), and each \
             magic item a creature wears or wields is a mark on the map, a magic one glinting; \
             never a creature itself or what it keeps in its pack; and an unidentified magic \
             item or wand its wearer carries {identify} turns is identified"
        ),
        Some(Power::Silent { blood }) => {
            let blood = if *blood {
                ""
            } else {
                ", and they spill no blood (no stain, no spatter)"
            };
            format!(
                "its blows make no noise at all: nothing hears the fight, so nothing wakes or \
                 comes{blood}"
            )
        }
        Some(Power::Devour) => "a creature its wielder kills with a blow of it is eaten at once, \
             whole, with everything eating its corpse does (its gifts, its harm, the craving, \
             a rotten one's sickness), but it never makes them vomit or choke: what does not fit \
             is lost; a creature that leaves no corpse leaves nothing to eat"
            .into(),
        Some(Power::Firewalk(walk)) => {
            let ground = (walk.terrains.iter())
                .map(|&t| content.terrain(t).name.clone())
                .collect::<Vec<_>>()
                .join(", ");
            let kick = &walk.kick;
            let kind = &content.damage_type(kick.kind).id;
            format!(
                "its wearer walks on {ground} as on floor, unharmed, and fire on the ground \
                 (burning terrain, a fire zone) never burns them; their every kick adds {} \
                 {kind} damage, and a door they kick catches fire; every cell they step off is \
                 left burning, a fire zone of {} harm for {} turns that burns anyone else in it \
                 and lights what burns there",
                kick.dice, walk.trail, walk.turns
            )
        }
        Some(Power::Momentum { max, die }) => format!(
            "every step its wearer takes (not a blink) builds a point of momentum, up to {max}; \
             any other action loses it all. Their next bare-handed blow (a punch or a kick, with \
             nothing wielded) spends it, hit or miss: a hit does 1d{die} more damage a point. \
             At {max} points the one hit is knocked a cell back once the attack is over, and a \
             Flurry's second blow in that attack costs no stamina"
        ),
        Some(Power::Gather) => "every melee or missile attack that misses its wearer gives \
             them +1 Dodge, with no cap, until one hits (even one their armour soaks whole): \
             then it is all lost. Spells, breath, blasts, and traps neither add nor break it. It \
             lasts between fights; a sneak attack that lands, or taking them off, loses it all"
            .into(),
        Some(Power::Parley(parley)) => {
            let unless = parley.unless.join(", ");
            format!(
                "a hostile {} creature (never one tagged {unless}) that first notices its \
                 wearer makes a Willpower check against {} + the wearer's {} modifier + what \
                 their Bluff adds to talking past a party. Failing, it holds back: it is \
                 neutral to the wearer and their allies until one of them attacks it, casts at \
                 it, or tries \
                 to steal from it, and then never checks again. Making peace this way moves \
                 alignment toward good. Creatures already hunting the wearer when it is put \
                 on never check",
                parley.tag,
                parley.difficulty,
                super::util::stat_name(parley.stat)
            )
        }
        Some(Power::Pilfer(p)) => {
            let blows = match p.skill {
                Some(skill) => {
                    let name = &content.weapon_skills().skill(skill).name;
                    format!("every melee blow its wearer lands with a weapon of {name}")
                }
                None => "every melee blow it lands".to_string(),
            };
            let take = if p.contest {
                "makes the Steal contest (Dexterity and Steal against the Willpower of the one \
                 struck; a blow that kills needs none): won, one thing it carries comes away \
                 into its wearer's pack"
                    .to_string()
            } else {
                format!(
                    "takes one thing the one struck carries into its wielder's pack {}% of the \
                     time, no roll against it",
                    p.chance
                )
            };
            let mut all = vec![format!(
                "{blows} {take}: its gold coins if it has any, else one thing it neither wears \
                 nor wields at random, taken before a killing blow's loot falls"
            )];
            if p.disarm > 0 {
                all.push(format!(
                    "{}% of the time the weapon in its hand falls at its feet instead, and it \
                     fights on without it",
                    p.disarm
                ));
            }
            all.push("never from an animated thing or a mimic".into());
            all.join("; ")
        }
        Some(Power::Approach(steps)) => format!(
            "after {steps} steps in a row that no hostile creature sees (one asleep, or whose \
             eyes do not reach you, sees nothing), its wearer's next attack, if a melee blow, \
             counts as unaware, a sneak attack whatever the target knows; any attack spends \
             the steps; and its wearer's steps make no \
             sound while Unburdened"
        ),
    }
}

/// A zone a Zone power leaves, in words.
fn zone_words(kind: ZoneKind) -> &'static str {
    match kind {
        ZoneKind::Smoke => {
            "the Fume spell's smoke (no eye sees into it or through it, the shooter's own neither)"
        }
        ZoneKind::Fire => "fire",
        ZoneKind::Fouled => "a poison cloud",
        ZoneKind::Rime => "rime (ice that chills whoever starts a turn on it)",
        ZoneKind::Slick => "a slick",
        ZoneKind::Dark => "darkness",
    }
}
