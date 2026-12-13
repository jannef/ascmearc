//! Spells: the shapes' and resolutions' cost multipliers, the
//! spell list by difficulty, each spell's components, what each spell's value gives, the classes'
//! guaranteed spells, the armour that makes casting dearer, and the wands.

use super::util::{Term, anchored, capital, damage_link, link};
use super::util::{ladder_scores, ladder_words};
use ascmearc_core::content::{
    BurstIce, Component, Content, CorpseUse, Resolution, RodDoes, RodShape, RuinOf, Shape,
    SpellData, SpellMaterial, SpellMods, SpellPurpose, TalentEffect, ZoneKind,
};
use ascmearc_core::talent::MagicEffect;
use std::fmt::Write as _;

/// This topic's generated files: name and table (`super::generate`).
pub(super) const TABLES: &[(&str, super::Table)] = &[
    ("spell-shapes.md", shapes),
    ("spell-resolutions.md", resolutions),
    ("spell-list.md", list),
    ("spell-components.md", components),
    ("spell-ranks.md", ranks),
    ("spell-types.md", types),
    ("spell-conducting.md", conducting),
    ("spell-ruin.md", ruin),
    ("class-spells.md", class_spells),
    ("spell-armour.md", armour),
    ("wands.md", wands),
    ("rods.md", rods),
    ("spell-glow.md", glow),
];

/// What each shape multiplies the base cost by; a burst by radius.
pub(super) fn shapes(content: &Content) -> String {
    let Some(rules) = content.spell_rules() else {
        return String::new();
    };
    let mut out = String::from("| Shape | Area | Cost |\n|---|:---:|:---:|\n");
    for &shape in Shape::ALL {
        let area = if shape.is_area() { "yes" } else { "no" };
        if shape == Shape::Burst {
            for radius in 1..=rules.max_radius() {
                let cost = rules.shape_cost(shape, radius);
                let _ = writeln!(
                    out,
                    "| burst, radius {radius} | {area} | ×{} |",
                    times(cost)
                );
            }
        } else {
            let cost = rules.shape_cost(shape, 0);
            let _ = writeln!(out, "| {} | {area} | ×{} |", shape.id(), times(cost));
        }
    }
    out
}

/// How far water carries electricity (`conducts` of a type and of the water terrains): the reach,
/// then each water's cost a cell, how many cells of it in a row it crosses, and what it leaves of
/// the harm one cell away.
pub(super) fn conducting(content: &Content) -> String {
    let Some(rules) = content.spell_rules() else {
        return String::new();
    };
    let Some(reach) = rules.types.values().find_map(|r| r.conducts) else {
        return String::new();
    };
    let reach = u32::from(reach);
    let mut waters: Vec<(u32, &str, &str)> = (content.terrain_defs().iter())
        .filter_map(|t| {
            t.conducts
                .map(|c| (u32::from(c), t.id.as_str(), t.name.as_str()))
        })
        .collect();
    waters.sort();
    let mut out = format!(
        "The current can spend **{reach}** in all. Each cell of water it enters costs it the \
         amount below, and it stops before the cost reaches {reach}. The harm falls off evenly \
         with what it spent: all of it where it struck, none at {reach}. So a creature whose way \
         through the water cost 30 takes {} % of the harm, rounded down.\n\n\
         | Water | Cost a cell | Cells in a row it crosses | Harm one cell away |\n\
         |---|:---:|:---:|:---:|\n",
        reach.saturating_sub(30) * 100 / reach
    );
    for (cost, id, name) in waters {
        let _ = writeln!(
            out,
            "| {} | {cost} | {} | {} % |",
            link(Term::Terrain, id, &capital(name)),
            (reach - 1) / cost,
            reach.saturating_sub(cost) * 100 / reach
        );
    }
    out
}

/// What every spell of a damage type does beyond its damage (`[types]` in `data/spells.toml`), by
/// the type's name.
pub(super) fn types(content: &Content) -> String {
    let Some(rules) = content.spell_rules() else {
        return String::new();
    };
    let mut rows: Vec<(String, String, String, String)> = (rules.types.iter())
        .map(|(&kind, rule)| {
            let status = |s| {
                let def = content.status(s);
                link(Term::Status, &def.id, &def.name)
            };
            let mut harmed = Vec::new();
            if let Some(rider) = rule.rider {
                let mut text = format!("{} {}", status(rider.status), rider.severity);
                if rider.chance < 100 {
                    let _ = write!(text, ", {} % of the time", rider.chance);
                }
                harmed.push(text);
            }
            harmed.extend(rule.ends.iter().map(|&s| format!("ends {}", status(s))));
            if let Some(chance) = rule.arc {
                harmed.push(format!("arcs to one beside it, {chance} % of the time"));
            }
            if rule.conducts.is_some() {
                harmed.push(
                    "strikes everyone in the water around it, less the farther it runs \
                     ([how far](#water-carries-it))"
                        .into(),
                );
            }
            if rule.corrodes {
                harmed.push(
                    "eats at the first piece you wear, body armour first \
                     ([item damage](materials.md#item-damage))"
                        .into(),
                );
            }
            if rule.shove {
                harmed.push(
                    "a [big hit](combat.md#damage) or a critical knocks it a cell away".to_string(),
                );
            }
            if let Some(bite) = rule.bite {
                harmed.push(format!(
                    "{} % of the harm against one below {} % of its hit points",
                    bite.percent, bite.below_percent
                ));
            }
            for tag in &rule.immune_tags {
                harmed.push(format!("{tag} creatures are immune"));
            }
            let mut cells = Vec::new();
            match rule.ice {
                Some(BurstIce::Melts) => cells.push("melts ice".to_string()),
                Some(BurstIce::Freezes(um)) => {
                    cells.push(format!("freezes water, {} cm thick", um / 10_000));
                }
                None => {}
            }
            if rule.douses {
                cells.push("puts out fires".into());
            }
            if rule.shatter {
                cells.push("a blast shatters ice thinner than 1 cm per 100 of the blast".into());
            }
            if rule.doors {
                cells.push("a blast breaks shut doors, locked and trapped ones too".into());
            }
            if let Some(light) = rule.flash {
                cells.push(format!(
                    "[flashes](spell-types.md#flashes-of-light): lights them and the caster's \
                     cell, {} cells about each, until you act again",
                    content.light(light).radius
                ));
            }
            let left = rule.fire.map_or_else(String::new, |(_, burns)| {
                format!("a fire on its centre, {burns} s")
            });
            (
                damage_link(content, kind),
                harmed.join("; "),
                cells.join("; "),
                left,
            )
        })
        .collect();
    rows.sort();
    let mut out = String::from(
        "| Type | On each creature harmed | On the cells it reaches | A burst leaves |\n\
         |---|---|---|---|\n",
    );
    for (name, harmed, cells, left) in rows {
        let _ = writeln!(out, "| {name} | {harmed} | {cells} | {left} |");
    }
    out
}

/// What an area spell of each damage type does to the items lying in it (`data/ruin.toml`), by
/// the type's name, its rows in the order they are tried (the first that matches decides).
pub(super) fn ruin(content: &Content) -> String {
    let rules = content.ruin();
    let mut rows: Vec<(String, usize, String, String)> = (rules.rows.iter().enumerate())
        .map(|(i, row)| {
            let what = match &row.of {
                RuinOf::Class(class) => {
                    let def = content.item_class(*class);
                    link(Term::ItemClass, &def.id, &def.name)
                }
                RuinOf::Material(m) => {
                    format!("[{}](materials.md#materials)", content.material(*m).name)
                }
                RuinOf::Group(group) => format!("anything of [{group}](materials.md#materials)"),
            };
            let chance = match row.percent {
                0 => "never".to_string(),
                p => format!("{p} %"),
            };
            (content.damage_type(row.kind).name.clone(), i, what, chance)
        })
        .collect();
    rows.sort();
    let mut out = String::from("| Type | What | Each item lost |\n|---|---|:---:|\n");
    for (_, i, what, chance) in rows {
        let kind = damage_link(content, rules.rows[i].kind);
        let _ = writeln!(out, "| {kind} | {what} | {chance} |");
    }
    out
}

/// Each resolution's roll and cost.
pub(super) fn resolutions(content: &Content) -> String {
    let Some(rules) = content.spell_rules() else {
        return String::new();
    };
    let mut out = String::from("| Resolution | Roll | Cost |\n|---|---|:---:|\n");
    for &resolution in Resolution::ALL {
        let ratio = rules.ratio(resolution);
        let cost = if resolution == Resolution::Area {
            "the shape's".to_string()
        } else {
            format!("×{}", times(ratio.cost))
        };
        let roll = match resolution {
            Resolution::Attack => {
                "2d12 plus the aim stat's modifier against Defence; may critical, the damage \
                 rolled again"
            }
            Resolution::Touch => {
                "as attack, against one creature next to you; may critical, the damage rolled \
                 again"
            }
            Resolution::Auto => "none: it always hits, never a critical",
            Resolution::Area => {
                "none: one roll for everyone in it, half beyond its radius − 1; Evasion halves it"
            }
        };
        let _ = writeln!(out, "| {} | {roll} | {cost} |", resolution.id());
    }
    out
}

/// Every spell, by difficulty and then name: its school, shape and resolution, its base reach,
/// what its base does, its ladders in words (what it grows with), its mana (no armour, no
/// talents; whoever casts it), and its time in casts.
pub(super) fn list(content: &Content) -> String {
    let Some(rules) = content.spell_rules() else {
        return String::new();
    };
    let mut spells: Vec<&SpellData> = content.spells().iter().collect();
    spells.sort_by(|a, b| a.difficulty.cmp(&b.difficulty).then(a.name.cmp(&b.name)));
    let mut out = String::from(
        "| Spell | Difficulty | School | Shape and resolution | Reach | What it does | Grows with | Mana \
         | Casts |\n|---|:---:|---|---|---|---|---|:---:|:---:|\n",
    );
    for spell in spells {
        let _ = writeln!(
            out,
            "| {} | {} | {} | {}, {} | {} | {} | {} | {} | {} |",
            anchored(Term::Spell, &spell.id, &spell.name),
            spell.difficulty,
            spell.school.id(),
            spell.shape.id(),
            spell.resolution.id(),
            reach(spell),
            does(content, spell),
            grows_with(spell),
            rules.mana(spell, 0),
            spell.casts,
        );
    }
    out
}

/// Every spell's components, by difficulty then name: what casting it needs (words, a gesture), and
/// its material (a corpse spell's corpse).
pub(super) fn components(content: &Content) -> String {
    let mut spells: Vec<&SpellData> = content.spells().iter().collect();
    spells.sort_by(|a, b| a.difficulty.cmp(&b.difficulty).then(a.name.cmp(&b.name)));
    let mut out = String::from("| Spell | Difficulty | Needs | Material |\n|---|:---:|---|---|\n");
    for spell in spells {
        let material = match (spell.effect.corpse, spell.material) {
            (Some(CorpseUse::Consumed), _) => "a corpse you see, used up".to_string(),
            (Some(CorpseUse::Kept), _) => "a corpse you see, left lying".to_string(),
            (None, Some(SpellMaterial::Gem(worth))) => {
                format!("a gem worth at least {worth} gold, used up")
            }
            (None, Some(SpellMaterial::Herbs(1))) => "a herb, used up".to_string(),
            (None, Some(SpellMaterial::Herbs(count))) => format!("{count} herbs, used up"),
            (None, None) => "none".to_string(),
        };
        let _ = writeln!(
            out,
            "| {} | {} | {} | {material} |",
            link(Term::Spell, &spell.id, &spell.name),
            spell.difficulty,
            capital(&needs(&spell.components, "and")),
        );
    }
    out
}

/// What `components` asks of a caster, in words joined by `and` ("words and a gesture"); the
/// status list says what a status denies with `or`.
pub(super) fn needs(components: &[Component], and: &str) -> String {
    let words: Vec<&str> = (components.iter())
        .map(|c| match c {
            Component::Verbal => "words",
            Component::Somatic => "a gesture",
        })
        .collect();
    words.join(&format!(" {and} "))
}

/// Every spell with a table (`[spell.ranks]`), by difficulty then name: what reaching each
/// value adds (entry N at value 10 × N), and what a cast at value 100 has in all. A spell
/// without a table is left out (its value gives nothing).
pub(super) fn ranks(content: &Content) -> String {
    let mut spells: Vec<&SpellData> = (content.spells().iter())
        .filter(|s| !s.ranks.is_empty())
        .collect();
    spells.sort_by(|a, b| a.difficulty.cmp(&b.difficulty).then(a.name.cmp(&b.name)));
    if spells.is_empty() {
        return "No spell has a table yet: every spell casts the same at every value.\n".into();
    }
    let mut out = String::from(
        "| Spell | Difficulty | Value | Adds | At 100, in all |\n|---|:---:|:---:|---|---|\n",
    );
    for spell in spells {
        let steps = spell.ranks.steps();
        let all = entry_words(&spell.ranks.at_value(100));
        for (i, (point, mods)) in steps.iter().enumerate() {
            let value = u16::from(*point) * 10;
            let (name, level, total) = if i == 0 {
                (
                    link(super::util::Term::Spell, &spell.id, &spell.name),
                    spell.difficulty.to_string(),
                    all.clone(),
                )
            } else {
                (String::new(), String::new(), String::new())
            };
            let _ = writeln!(
                out,
                "| {name} | {level} | {value} | {} | {total} |",
                entry_words(mods)
            );
        }
    }
    out
}

/// What a table entry's [`SpellMods`] add, in words (`+1 on the roll; a cell farther; 10 % less mana`).
fn entry_words(mods: &SpellMods) -> String {
    let count = |n: i32, one: &str, many: &str| {
        if n == 1 {
            one.to_string()
        } else {
            format!("{n} {many}")
        }
    };
    let mut parts = Vec::new();
    if mods.reroll > 0 {
        parts.push(format!("dice showing {} or less rolled again", mods.reroll));
    }
    if mods.sides > 0 {
        parts.push(format!("every die {} sides bigger", mods.sides));
    }
    if mods.dice > 0 {
        parts.push(count(mods.dice as i32, "a die more", "dice more"));
    }
    if mods.bonus != 0 {
        parts.push(format!("{:+} on the roll", mods.bonus));
    }
    if mods.cells != 0 {
        parts.push(count(mods.cells, "a cell farther", "cells farther"));
    }
    if mods.radius_cells != 0 {
        parts.push(count(mods.radius_cells, "a cell wider", "cells wider"));
    }
    if mods.degrees != 0 {
        parts.push(count(mods.degrees, "a degree longer", "degrees longer"));
    }
    if mods.cost != 0 {
        parts.push(format!(
            "{} % {} mana",
            mods.cost.abs(),
            if mods.cost < 0 { "less" } else { "more" }
        ));
    }
    if mods.time != 0 {
        parts.push(format!(
            "{} % {} casting time",
            mods.time.abs(),
            if mods.time < 0 { "less" } else { "more" }
        ));
    }
    if mods.to_hit != 0 {
        parts.push(format!("{:+} to hit", mods.to_hit));
    }
    if mods.threat != 0 {
        parts.push(format!("criticals from a natural {}", 22 - mods.threat));
    }
    if parts.is_empty() {
        "—".into()
    } else {
        parts.join("; ")
    }
}

/// The glowing statuses (`data/spell_glow.toml`): each buff's and hex's spell, the status it
/// marks, and its school's colour; buffs first, then hexes, each by spell name.
pub(super) fn glow(content: &Content) -> String {
    let mut rows: Vec<(bool, &SpellData, &ascmearc_core::content::GlowingStatus)> = (content
        .spells())
    .iter()
    .filter(|s| matches!(s.kind, SpellPurpose::Buff | SpellPurpose::Hex))
    .filter_map(|s| {
        let (status, _) = s.effect.status?;
        Some((
            s.kind == SpellPurpose::Hex,
            s,
            content.spell_glow().of(status)?,
        ))
    })
    .collect();
    rows.sort_by(|a, b| (a.0, &a.1.name).cmp(&(b.0, &b.1.name)));
    let mut out =
        String::from("| Spell | Kind | Status | School | Colour |\n|---|---|---|---|---|\n");
    for (hex, spell, row) in rows {
        let status = content.status(row.status);
        let _ = writeln!(
            out,
            "| {} | {} | {} | {} | `{}` |",
            link(Term::Spell, &spell.id, &spell.name),
            if hex { "hex" } else { "buff" },
            link(Term::Status, &status.id, &status.name),
            link(Term::School, row.school.id(), row.school.id()),
            content.spell_glow().color(row.school),
        );
    }
    out
}

/// Each class's guaranteed spells (its level table's spell abilities), by class name: each
/// spell with its difficulty and the level it comes at, lowest first; every other spell is learned
/// from scrolls.
pub(super) fn class_spells(content: &Content) -> String {
    let book = content.talents();
    let mut classes: Vec<_> = content.classes().iter().collect();
    classes.sort_by(|a, b| a.name.cmp(&b.name));
    let mut out =
        String::from("| Class | Guaranteed spells (difficulty, from level) |\n|---|---|\n");
    for class in classes {
        let mut given: Vec<(u8, &str, u8, String)> = Vec::new();
        for (level, talent) in &class.abilities {
            let Some(id) = book.id(talent) else {
                continue;
            };
            for effect in &book.get(id).effects {
                let TalentEffect::Magic(MagicEffect::Spell { spell }) = effect else {
                    continue;
                };
                if let Some(s) = content.spell_id(spell).map(|s| content.spell(s)) {
                    let races = super::character::race_names(content, class.races_of(talent));
                    given.push((*level, s.name.as_str(), s.difficulty, races));
                }
            }
        }
        let spells = if given.is_empty() {
            "none".to_string()
        } else {
            (given.iter())
                .map(|(from, name, d, races)| match races.is_empty() {
                    true => format!("{name} (difficulty {d}, from {from})"),
                    false => format!("{name} (difficulty {d}, from {from}; {races})"),
                })
                .collect::<Vec<_>>()
                .join(", ")
        };
        let _ = writeln!(out, "| {} | {spells} |", class.name);
    }
    out
}

/// What `spell` grows with: each of its ladders as written, in words ("Intelligence 13: 3d6,
/// 16: 4d6; range Willpower 14: 11, 18: 12"), the roll's first and unnamed, the others by their
/// dimension; "—" without any.
pub(super) fn grows_with(spell: &SpellData) -> String {
    let text: Vec<String> = (spell.grows.named().into_iter())
        .map(|(dim, ladder)| match dim {
            "damage" | "heal" => ladder_words(ladder),
            // A familiar spell's count is one beast: its ladder gives only the rung.
            "count" if spell.effect.familiar.is_some() => {
                format!("rungs {}", ladder_scores(ladder))
            }
            // Whole numbers of jumps, not a bonus's "+4".
            "jumps" => format!("jumps {}", ladder_words(ladder).replace('+', "")),
            other => format!("{other} {}", ladder_words(ladder)),
        })
        .collect();
    if text.is_empty() {
        "—".into()
    } else {
        text.join("; ")
    }
}

/// How far `spell` reaches at its base: "6", a burst's "range 10, radius 2", "next to you" for
/// a touch, "—" on oneself.
fn reach(spell: &SpellData) -> String {
    let n = |v: Option<u8>| v.map_or_else(String::new, |v| v.to_string());
    match spell.shape {
        // Rouse the dead has no range: any corpse in sight will do.
        Shape::Myself if spell.aims_corpse() => "a corpse you see".into(),
        Shape::Myself => "—".into(),
        Shape::Touch => "next to you".into(),
        Shape::Burst if spell.about_caster() => format!("about you, radius {}", n(spell.radius)),
        Shape::Burst => format!("range {}, radius {}", n(spell.range), n(spell.radius)),
        Shape::Cone | Shape::Line => n(spell.length),
        Shape::Ray | Shape::Bolt => n(spell.range),
    }
}

/// What `spell` does at its base, as its data says: its roll, the status it leaves (at its base
/// degrees), what it does to ice and walls.
pub(super) fn does(content: &Content, spell: &SpellData) -> String {
    let status = |s| content.status(s).name.clone();
    let mut text = match spell.kind {
        SpellPurpose::Damage => {
            let rolled = spell.damage.map_or_else(String::new, |r| r.to_string());
            let kind = (spell.damage_type)
                .map_or_else(String::new, |k| format!(" {}", content.damage_type(k).name));
            format!("{rolled}{kind} damage")
        }
        SpellPurpose::Heal => {
            let healed = spell
                .effect
                .heal
                .map_or_else(String::new, |r| r.to_string());
            let back = match spell.effect.mana {
                Some(mana) => format!("{healed} hit points and {mana} mana back"),
                None => format!("{healed} hit points back"),
            };
            if spell.about_caster() {
                format!("{back}, one roll, to you and each ally of yours in it")
            } else {
                back
            }
        }
        SpellPurpose::Buff | SpellPurpose::Hex => match spell.effect.status {
            Some((s, n)) => {
                let who = if spell.kind == SpellPurpose::Buff {
                    "you are"
                } else if spell.shape == Shape::Burst {
                    "everyone it reaches but you, friend or foe, suffers"
                } else {
                    "a hostile you see suffers"
                };
                format!("{who} {} ({n})", status(s))
            }
            None if spell.effect.charm.is_some() => {
                let charm = spell.effect.charm.as_ref().expect("checked");
                format!(
                    "a hostile you see is your ally for {} minutes, then hostile again where it \
                     stands; ends at once when you leave its level; never a unique or a \
                     creature with no mind",
                    charm.minutes,
                )
            }
            None => match spell.effect.push {
                Some(n) => format!(
                    "everyone on it, nearest first, is driven {n} cell{} on, unless held or \
                     blocked",
                    if n == 1 { "" } else { "s" }
                ),
                None => String::new(),
            },
        },
        SpellPurpose::Cleanse => {
            let mut ends: Vec<String> = spell.effect.cures.iter().map(|&s| status(s)).collect();
            if spell.effect.diseases {
                ends.push("every disease".into());
            }
            format!("ends {}", ends.join(" and "))
        }
        SpellPurpose::Utility => spell.description.clone(),
        SpellPurpose::Summon => match &spell.effect.summon {
            None if spell.effect.rise.is_some() => {
                let rise = spell.effect.rise.as_ref().expect("checked");
                format!(
                    "the corpse's own creature stands at {} % of its hit points to serve for {} \
                     minutes, {} at most at once; {} % rise berserk, against everyone",
                    rise.hit_points, rise.minutes, rise.most, rise.berserk
                )
            }
            Some(call) => {
                let pool: Vec<&str> = (call.pool.iter())
                    .map(|&c| content.creature(c).name.as_str())
                    .collect();
                format!(
                    "calls {} of {} to your side for {} minutes, {} at most at once",
                    call.count,
                    pool.join(" or "),
                    call.minutes,
                    call.most
                )
            }
            None => match spell.effect.familiar {
                Some(tier) => format!(
                    "calls your [familiar](familiars.md#call-familiar) of tier {tier} to your \
                     side for good, one at a time"
                ),
                None => String::new(),
            },
        },
    };
    if spell.kind == SpellPurpose::Damage && spell.aims_corpse() {
        text.push_str(", from a corpse you see, used up");
    }
    if spell.kind == SpellPurpose::Heal && spell.aims_corpse() {
        text.push_str(", from a corpse beside you, used up");
    }
    if let Some(zone) = spell.effect.zone {
        let what = match zone.kind {
            ZoneKind::Fire => "fire that burns",
            ZoneKind::Fouled => "a cloud that poisons",
            ZoneKind::Rime => "ice that chills",
            ZoneKind::Slick => "slick ground that trips",
            ZoneKind::Dark => "a darkness no light reaches into",
            ZoneKind::Smoke => "smoke no eye sees into or through",
        };
        let then = if text.is_empty() { "" } else { "; then " };
        let _ = write!(
            text,
            "{then}[{what}](spell-rules.md#zones) for {} turns ({} seconds)",
            zone.turns,
            u32::from(zone.turns) * 6
        );
    }
    if spell.effect.web {
        let then = if text.is_empty() { "" } else { "; then " };
        let _ = write!(
            text,
            "{then}[webs](terrain.md#webs) on every cell it reaches, which stay; anyone \
             there may be caught at once"
        );
    }
    if spell.kind == SpellPurpose::Damage
        && let Some((s, n)) = spell.effect.status
    {
        let _ = write!(text, "; everyone it harms suffers {} ({n})", status(s));
    }
    if let Some(d) = spell.effect.difficulty {
        let _ = write!(
            text,
            ", unless they pass a Willpower check against {d}; the mindless {}",
            if spell.effect.takes_mindless {
                "are frightened with no check"
            } else {
                "are never frightened"
            }
        );
    }
    if let Some(n) = spell.effect.arcs {
        let reach = ascmearc_core::content::ARC_REACH;
        let _ = write!(
            text,
            "; it jumps {n} times for certain, every jump reaching {reach} cells"
        );
    }
    if spell.seeking {
        text.push_str(
            "; it flies past everyone in its way and strikes only the creature you aim at (aimed \
             at an empty spot, the first creature at or past it)",
        );
    }
    if !spell.shove {
        text.push_str("; it never [knocks anyone away](spell-types.md), as force does");
    }
    // A spell's own `heat` or `frost` stands in for its type's; a burst's reaches its cells (the
    // cell struck of a ray or a bolt is in the "Spell types" table).
    let rule = content.spell_type(spell.damage_type);
    let ice = spell.look.ice.or(rule.and_then(|r| r.ice));
    if spell.shape == Shape::Burst {
        text.push_str(&super::traps::ice_text(ice));
    }
    if spell.look.blast > 0 {
        text.push_str("; it breaks walls");
    }
    if !spell.effect.only_tags.is_empty() {
        let _ = write!(
            text,
            "; it reaches only the {}, friend or foe",
            spell.effect.only_tags.join(" and the ")
        );
    }
    if spell.effect.only_terrain.is_some() {
        text.push_str("; only those on ground where things grow");
    }
    if spell.effect.only_sighted {
        text.push_str("; only those with eyes");
    }
    if let Some(percent) = spell.effect.leech {
        let _ = write!(
            text,
            "; {percent} % of the hit points it takes come back to you"
        );
    }
    if spell.effect.crystal {
        text.push_str("; what it kills leaves crystals, not a corpse");
    }
    if spell.effect.douses {
        text.push_str("; it puts out the fires on its cells");
    }
    if !spell.effect.clears.is_empty() {
        let kinds: Vec<&str> = (spell.effect.clears.iter())
            .map(|k| match k {
                ZoneKind::Fire => "fire",
                ZoneKind::Fouled => "foul cloud",
                ZoneKind::Rime => "rime",
                ZoneKind::Slick => "slick ground",
                ZoneKind::Dark => "darkness",
                ZoneKind::Smoke => "smoke",
            })
            .collect();
        let _ = write!(text, "; it clears its cells of {} zones", kinds.join(", "));
    }
    if spell.about_caster() && spell.kind == SpellPurpose::Damage {
        text.push_str("; you are in it");
    }
    if spell.open_sky {
        text.push_str("; only under the open sky");
    }
    text
}

/// Every piece of armour that hinders a spell's gestures (`[somatic]` of `data/spells.toml`):
/// its weight and its hindrance alone, before any ease; by weight, then name.
pub(super) fn armour(content: &Content) -> String {
    let Some(rules) = content.spell_rules().and_then(|r| r.somatic.as_ref()) else {
        return String::new();
    };
    let mut worn: Vec<_> = (content.object_defs().iter())
        .filter(|o| o.slot.is_some() && rules.hinders(o))
        .collect();
    worn.sort_by(|a, b| a.weight.cmp(&b.weight).then(a.name.cmp(&b.name)));
    let mut out = String::from("| Worn | Weight | Hindrance |\n|---|:---:|:---:|\n");
    for o in worn {
        let tenths = rules.share(u64::from(o.weight));
        let _ = writeln!(
            out,
            "| {} | {} kg | {} % |",
            o.name,
            decimal(u64::from(o.weight), 1000),
            decimal(tenths, 10)
        );
    }
    out
}

/// `n` ÷ `per` written with as many decimals as it needs (`250, 1000`: `0.25`).
fn decimal(n: u64, per: u64) -> String {
    let whole = n / per;
    let rest = n % per;
    if rest == 0 {
        return whole.to_string();
    }
    let width = per.to_string().len() - 1;
    let frac = format!("{rest:0width$}");
    format!("{whole}.{}", frac.trim_end_matches('0'))
}

/// The wands: each one's spell, its difficulty, charges, the
/// roll it casts at (its lowest rung, before the user's wand rungs), and where loot finds it; by
/// spell level, then name.
pub(super) fn wands(content: &Content) -> String {
    let mut wands: Vec<_> = (content.object_defs().iter())
        .filter_map(|o| Some((o, o.wand?)))
        .collect();
    wands.sort_by(|(a, x), (b, y)| {
        let level = |w: &ascmearc_core::content::Wand| content.spell(w.spell).difficulty;
        level(x).cmp(&level(y)).then(a.name.cmp(&b.name))
    });
    let mut out = String::from(
        "| Wand | Spell | Difficulty | Charges | Strength | Item level | Frequency | Value |\n\
         |---|---|:---:|:---:|:---:|:---:|:---:|:---:|\n",
    );
    for (object, wand) in wands {
        let spell = content.spell(wand.spell);
        // Its strength: the rolls at its kind's lowest and highest rung, one of which (or one
        // between) each wand draws as it is made.
        let at = |rung: u8| spell.roll_at(usize::from(rung)).map(|r| r.to_string());
        let casts = match (at(wand.min_rung), at(wand.max_rung)) {
            (Some(lo), Some(hi)) if lo != hi => format!("{lo} to {hi}"),
            (Some(lo), _) => lo,
            _ => "—".to_string(),
        };
        let _ = writeln!(
            out,
            "| {} | {} | {} | {} | {} | {} | {} | {} gold |",
            object.name,
            spell.name,
            spell.difficulty,
            wand.charges,
            casts,
            object.level,
            object.frequency,
            object.value
        );
    }
    out
}

/// The rods: each one's effect, its shape and reach (with its
/// ladder, as a spell's), what it does exactly, its mana cost, and where loot finds it; by item
/// level, then name.
pub(super) fn rods(content: &Content) -> String {
    let mut rods: Vec<_> = (content.object_defs().iter())
        .filter_map(|o| Some((o, o.rod?)))
        .collect();
    rods.sort_by(|(a, _), (b, _)| a.level.cmp(&b.level).then(a.name.cmp(&b.name)));
    let mut out = String::from(
        "| Rod | Effect | Shape | Reach | What it does | Mana | Item level | Frequency | Value |\n\
         |---|---|---|---|---|:---:|:---:|:---:|:---:|\n",
    );
    for (object, rod) in rods {
        let effect = content.rod_effect(rod.effect);
        let shape = match effect.shape {
            RodShape::Burst => format!("burst, radius {}", effect.radius),
            other => other.id().to_string(),
        };
        let reach = match &effect.grows {
            None => effect.range.to_string(),
            Some(ladder) => format!("{}; {}", effect.range, ladder_words(ladder)),
        };
        let does = match effect.does {
            RodDoes::Dig { power } => {
                format!("breaks every wall on its line of hardness below {power}")
            }
            RodDoes::Teleport => {
                "moves the first creature it hits to a random free cell of the level".to_string()
            }
            RodDoes::Status {
                status,
                severity,
                up_to_level,
                difficulty,
            } => {
                let name = &content.status(status).name;
                let check = difficulty.map_or_else(String::new, |d| {
                    format!(" who fails a Willpower check against {d}")
                });
                let takes = up_to_level.map_or_else(String::new, |l| {
                    format!(". Takes creatures to level {l}; one above it shrugs it off")
                });
                format!("{name} {severity} on everyone in it{check}{takes}")
            }
        };
        let _ = writeln!(
            out,
            "| {} | {} | {shape} | {reach} | {does} | {} | {} | {} | {} gold |",
            object.name, effect.name, rod.mana, object.level, object.frequency, object.value
        );
    }
    out
}

/// A percent as a multiplier: `160` is `1.6`, `100` is `1`.
fn times(percent: u16) -> String {
    let whole = percent / 100;
    match percent % 100 {
        0 => whole.to_string(),
        n if n % 10 == 0 => format!("{whole}.{}", n / 10),
        n => format!("{whole}.{n:02}"),
    }
}
