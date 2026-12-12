//! The `progress` layer (dev-only): level-up choices, rolled quests, and marks.

use super::*;

/// The player's progression (dev): the choices due, the talents they may take now with the
/// choices each may be taken for, and the creature types whose first kill has paid.
pub(super) fn progress_rows(world: &World) -> Vec<String> {
    let view = world.perception();
    let content = view.content();
    let progress = &world.state().progress;
    let mut rows: Vec<String> = (progress.due.iter())
        .map(|due| {
            let count = |n: u8, what: &str| match n {
                0 => None,
                1 => Some(format!("1 {what}")),
                n => Some(format!("{n} {what}s")),
            };
            let parts: Vec<String> = [
                count(due.rolls, "skill roll"),
                count(due.talents, "talent"),
                count(due.bonus, "bonus talent"),
                count(due.free, "free talent"),
            ]
            .into_iter()
            .flatten()
            .collect();
            format!("due level {}: {}", due.level, parts.join(", "))
        })
        .collect();
    // What the level-up screen shows of skill rolls (#543): where a level's come from, and
    // the dice a roll on each trained skill adds (`/2`: halved from 100, the `gain`'s divisor).
    let count = view.roll_count();
    if count.total() > 0 {
        rows.push(format!(
            "rolls a level {} (base {}, race {}, intelligence {}, talents {})",
            count.total(),
            count.base,
            count.race,
            count.intelligence,
            count.talents
        ));
    }
    let dice: Vec<String> = (view.own_skills().iter())
        .filter_map(|s| {
            let roll = view.skill_roll(s.skill)?;
            let id = &content.skill(s.skill).id;
            Some(match roll.divisor {
                1 => format!("{id} {}", roll.dice()),
                d => format!("{id} {}/{d}", roll.dice()),
            })
        })
        .collect();
    if !dice.is_empty() {
        rows.push(format!("roll dice {}", dice.join(", ")));
    }
    let takeable: Vec<String> = (view.talents().iter())
        .filter(|t| !t.openings.is_empty())
        .map(|t| {
            let id = &content.talents().get(t.id).id;
            let ways: Vec<&str> = t.openings.iter().flatten().map(String::as_str).collect();
            if ways.is_empty() {
                id.clone()
            } else {
                format!("{id}:{{{}}}", ways.join(","))
            }
        })
        .collect();
    if !takeable.is_empty() {
        rows.push(format!("takeable {}", takeable.join(", ")));
    }
    let kills: Vec<&str> = progress
        .discovered
        .kills
        .iter()
        .map(String::as_str)
        .collect();
    if !kills.is_empty() {
        rows.push(format!("discovered {}", kills.join(", ")));
    }
    // Beast-friend: the animal types the player attacked, theirs to fight again.
    let broken: Vec<&str> = (progress.empathy_broken.iter())
        .map(String::as_str)
        .collect();
    if !broken.is_empty() {
        rows.push(format!("empathy broken {}", broken.join(", ")));
    }
    // Rolled quests: what each drew, of how many it could draw now; the named monsters dead.
    for (id, roll, pool) in world.quest_rolls() {
        let variant = roll.variant.map_or_else(String::new, |v| format!(" ({v})"));
        rows.push(format!(
            "roll {id} {}{variant} x{} of {pool}",
            roll.target, roll.count
        ));
    }
    // What an aristocrat's family has put by, waiting with their servant (`world/classes/stipend.rs`).
    rows.extend(world.stipend_row());
    // The player's stake with the partner (`world/classes/invest.rs`).
    rows.extend(world.invest_row());
    // A craftsperson's commissions from their patron (`world/crafting/patron.rs`).
    rows.extend(world.patron_row());
    let slain: Vec<&str> = world.quests().slain().collect();
    if !slain.is_empty() {
        rows.push(format!("slain {}", slain.join(", ")));
    }
    // The dwarves' oath kills and the bands crossed (`world/character/oath.rs`), once there are
    // any: `oath kills 75, 3 bands`.
    if let Some(bands) = world
        .oath_bands_crossed()
        .filter(|_| world.oath_kills() > 0)
    {
        rows.push(format!(
            "oath kills {}, {bands} band{}",
            world.oath_kills(),
            if bands == 1 { "" } else { "s" }
        ));
    }
    // The two laws broken (`world/character/laws.rs`): fiends summoned (the First), sapient corpses eaten (the Second).
    let laws = world.laws_broken();
    if !laws.is_empty() {
        // The ratfolk craving's rows crossed and the talents it stripped.
        let stripped: Vec<&str> = world.stripped().collect();
        let stripped = match stripped.is_empty() {
            true => String::new(),
            false => format!(", stripped {}", stripped.join(", ")),
        };
        // Its profane draws made (from 500), and `dry` once the table has nothing left.
        let gifts = match (laws.craving_gifts(), world.craving_dry()) {
            (0, _) => String::new(),
            (n, dry) => format!(
                ", {n} gift{}{}",
                if n == 1 { "" } else { "s" },
                if dry { " dry" } else { "" }
            ),
        };
        // A surrendered character's base: the count at the pick, counted from.
        let from = (laws.craving_from()).map_or(String::new(), |n| format!(" from {n}"));
        let craving = (world.craving_crossed()).map_or(String::new(), |n| {
            format!(
                "; craving {n} threshold{}{from}{gifts}{stripped}",
                if n == 1 { "" } else { "s" }
            )
        });
        rows.push(format!(
            "laws broken: ate {} sapient, summoned {} fiend{craving}",
            laws.eaten(),
            laws.summoned()
        ));
    }
    // The prayer's strain (hidden in the game) and whether the god is tired of it, its face, the
    // faith professed, where its god stands toward the player, and what it answers.
    if let Some(prayer) = world.prayer_state() {
        let tired = if prayer.tired { " (tired)" } else { "" };
        let uses: Vec<&str> = prayer.uses.iter().map(|u| u.id()).collect();
        let answers = prayer.answers.map_or("all".to_string(), |n| n.to_string());
        let faith = (world.state().player().rare().faith).map_or(String::new(), |f| {
            format!(", faith {}", world.content().faith(f).id)
        });
        rows.push(format!(
            "prayer strain {}{tired}, face {}{faith}, {}, answers {answers}, uses {}",
            prayer.strain,
            prayer.face.id(),
            prayer.standing.id(),
            uses.join(", ")
        ));
    }
    // What each god thinks of the player (hidden in the game): the score and its standing.
    let piety: Vec<String> = (world.piety_rows().iter())
        .map(|r| {
            let id = &world.content().faith(r.faith).id;
            format!("{id} {} ({})", r.score, r.standing.id())
        })
        .collect();
    if !piety.is_empty() {
        rows.push(format!("piety {}", piety.join(", ")));
    }
    // Each stat's pile with the price in force: the rise's, or the drop's for a negative pile.
    let player = world.state().player();
    let rules = world.content().stat_training();
    let marked: Vec<String> = (player.rare().stat_marks.iter())
        .filter_map(|(stat, n)| {
            let stats = &player.stats;
            let price = rules.price_for(n, stats.score(stat), stats.potential(stat))?;
            Some(format!(
                "{} {n}/{price}",
                world.content().english_word(stat.abbrev(), "bare")
            ))
        })
        .collect();
    if !marked.is_empty() {
        rows.push(format!("stat marks {}", marked.join(", ")));
    }
    // The profane gifts held and each tier's pool: the gifts a draw may give now of all it holds.
    if !world.content().profane().is_empty() {
        rows.push(profane_row(world));
    }
    // The rung each known spell's roll is cast at (the spell scaling design §11): of its
    // ladder's length, with the score that reached it and the rungs from outside the stats.
    let content = world.content();
    for spell in view.own_spells() {
        let Some(def) = content.spell_of(spell) else {
            continue;
        };
        let Some(ladder) = def.grows.roll() else {
            continue;
        };
        let mods = player.spell_mods(content, def);
        let rung = player.spell_rung(content, def, crate::world::CastBy::Own, &mods);
        let score = player.effective_stats(content).score(ladder.stat);
        let mut why = vec![format!(
            "{} {score}",
            content.english_word(ladder.stat.abbrev(), "bare")
        )];
        let worn = player.worn_spell_mods(content).rungs;
        if worn > 0 {
            why.push(format!("+{worn} worn"));
        }
        rows.push(format!(
            "{} rung {rung}/{} ({})",
            def.id,
            ladder.len(),
            why.join("; ")
        ));
    }
    // What the study check adds, from the skill that lets one study.
    let trained = (player.skills.iter()).find(|&(id, _)| {
        let benefits = &world.content().skill(id).benefits;
        benefits
            .iter()
            .any(|b| b.effect == crate::skills::Effect::Study)
    });
    rows.push(match trained {
        Some((id, skill)) => format!(
            "study {:+} ({} {})",
            player.skill_effect(world.content(), crate::skills::Effect::Study),
            world.content().skill(id).name,
            skill.value
        ),
        None => "cannot learn: not trained in Decipher script".to_string(),
    });
    rows
}

/// `profane 3 held; pool lesser 9/14, greater 12/12, dire 14/14` (`progress`, dev-only;
/// docs/design/profane-gifts.md §11).
fn profane_row(world: &World) -> String {
    let content = world.content();
    let player = world.state().player();
    let held = (player.rare().talents.iter())
        .filter_map(|t| content.talents().id(&t.id))
        .filter(|&t| content.profane().gift(t).is_some())
        .count();
    let pools: Vec<String> = (GiftTier::ALL.iter())
        .map(|&tier| {
            let (open, all) = world.gift_pool(tier);
            format!("{} {open}/{all}", tier.id())
        })
        .collect();
    format!("profane {held} held; pool {}", pools.join(", "))
}
