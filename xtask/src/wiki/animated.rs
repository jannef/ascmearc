//! Animated objects: the tiers, the numbers by level, the household
//! bodies, and what a body's material gives, stated exactly from `data/animated.toml` and
//! `data/animated/`, read through the generated creature types themselves.

use super::creatures::on_hit;
use super::util::stat_abbrev;
use super::util::{capital, damage_link, glyph, signed};
use ascmearc_simulation::content::{Content, CreatureDef, Numbers};
use ascmearc_simulation::item_parts::ItemPart;
use ascmearc_simulation::object::{Stack, break_up};
use ascmearc_simulation::stats::Stat;
use std::fmt::Write as _;

/// This topic's generated files: name and table (`super::generate`).
pub(super) const TABLES: &[(&str, super::Table)] = &[
    ("animated-tiers.md", animated_tiers),
    ("animated-numbers.md", animated_numbers),
    ("animated-bodies.md", animated_bodies),
    ("animated-families.md", animated_families),
    ("animated-groups.md", animated_groups),
    ("animated-loot.md", animated_loot),
    ("animated-parts.md", animated_parts),
];

/// The tiers: their levels, what they add to the base stats, their hit point factor and dice
/// steps, size and footsteps; then what every animated type is, and the drop rule.
pub(super) fn animated_tiers(content: &Content) -> String {
    let animated = content.animated();
    let mut out = String::from(
        "| Tier | Levels | Stats | Hit points (× 2.5 × level) | Dice steps | Size | Footsteps | \
         Death line |\n|---|---|---|---|---|---|---|---|\n",
    );
    for tier in &animated.tiers {
        let stats: Vec<String> = (Stat::ALL.iter())
            .filter_map(|s| {
                tier.stats
                    .get(s)
                    .map(|v| format!("{} {}", stat_abbrev(s), signed(*v)))
            })
            .collect();
        let _ = writeln!(
            out,
            "| {} | {} to {} | {} | {} | {} | {} | {} | \"{}\" |",
            tier.name,
            tier.levels[0],
            tier.levels[1],
            if stats.is_empty() {
                "-".into()
            } else {
                stats.join(", ")
            },
            tier.hp_factor,
            signed(tier.dice_steps),
            capital(&content.size(tier.size.id()).id),
            tier.footsteps,
            tier.dies
        );
    }
    let common = &animated.creature;
    let immune: Vec<String> = (common.immune.iter())
        .map(|id| (content.status_id(id)).map_or(id.clone(), |s| content.status(s).name.clone()))
        .collect();
    let _ = write!(
        out,
        "\nEvery animated type: faction **{}**, tags {}, {} eyes (sight {} cells), ears {}, \
         immune to {}; no corpse and no blood. What it is made of falls whole with **{} %**, \
         else it breaks into its parts: gems loose, **{} %** of each other part's weight in \
         pieces of its material (one at least), nothing of paper or wax.\n",
        (common.faction).map_or("none".into(), |f| capital(
            &content.factions().def(f.id()).name
        )),
        common
            .traits
            .iter()
            .map(|t| format!("`{t}`"))
            .collect::<Vec<_>>()
            .join(", "),
        content.vision_profiles()[common.vision].name.to_lowercase(),
        common.sight,
        super::util::signed_or_zero(common.ears),
        immune.join(", ").to_lowercase(),
        animated.drops.intact,
        animated.drops.pieces,
    );
    out
}

/// The numbers of every tier at each of its levels: stats, hit points beyond Toughness and in
/// all, damage dice (a family that wields: none of its own), a family's speed and natural
/// Defence (a household thing's speed is its body's), and experience.
pub(super) fn animated_numbers(content: &Content) -> String {
    let mut out = super::util::stat_key();
    out.push_str(
        "| Tier | Level | St | Dx | To | In | Wi | Pr | Hit points | Max | Dice | Speed | Defence \
         | XP |\n|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|---:|---:|---:|\n",
    );
    let guideline = content.experience().guideline();
    for tier in &content.animated().tiers {
        for level in tier.levels[0]..=tier.levels[1] {
            let n = Numbers::at(level, tier);
            let score = |s: Stat| n.stats.get(&s).copied().unwrap_or(0);
            let toughness = u16::from(score(Stat::Toughness));
            let member = (tier.is_family())
                .then(|| content.creature_id(&format!("{}_{level}", tier.family)))
                .flatten()
                .map(|c| content.creature(c));
            let dice = match member {
                Some(def) if def.attack.is_none() => "wields".to_string(),
                _ => n.dice.to_string(),
            };
            let speed = member.map_or("body's".to_string(), |d| d.speed.to_string());
            let defence = member
                .and_then(|d| d.natural.as_ref())
                .map_or("-".to_string(), |h| h.defence.to_string());
            let _ = writeln!(
                out,
                "| {} | {level} | {} | {} | {} | {} | {} | {} | {} | {} | {dice} | {speed} | \
                 {defence} | {} |",
                tier.name,
                score(Stat::Strength),
                score(Stat::Dexterity),
                score(Stat::Toughness),
                score(Stat::Intelligence),
                score(Stat::Willpower),
                score(Stat::Presence),
                n.base_hp,
                toughness + n.base_hp,
                guideline.xp(level)
            );
        }
    }
    out
}

/// The families (blades, hollow armour, panoplies): what each is made of, slot by slot, how it
/// shows and strikes, what it resists, and by level the chances that a piece is magic or rare and
/// its values in its weapon's skill and in the style of weapon and shield.
pub(super) fn animated_families(content: &Content) -> String {
    let mut out = String::from(
        "| Family | Levels | Rarity | Made of | Shows as | Blow | Resists | Footsteps | Doors | \
         Dies |\n|---|---|---|---|---|---|---|---:|---|---|\n",
    );
    let animated = content.animated();
    let families: Vec<(usize, &ascmearc_simulation::content::animated::Tier)> =
        (animated.tiers.iter())
            .enumerate()
            .filter(|(_, t)| t.is_family())
            .collect();
    for &(t, tier) in &families {
        let made: Vec<String> = (animated.lines[t].iter())
            .map(|line| {
                let classes: Vec<String> = (line.classes.iter())
                    .map(|&c| content.item_class(c).name.to_lowercase())
                    .collect();
                let times = if line.count > 1 {
                    format!(", tried {} times", line.count)
                } else {
                    String::new()
                };
                let from = if line.from > tier.levels[0] {
                    format!(", from level {}", line.from)
                } else {
                    String::new()
                };
                format!(
                    "{}: {} ({} %{times}{from})",
                    content.slot(line.slot).name,
                    classes.join(" or "),
                    line.chance
                )
            })
            .collect();
        let shown = tier.shown_by.map(|s| &content.slot(s.id()).id);
        let shows = match (shown, tier.item_glyph) {
            (Some(slot), true) => {
                format!("its {} piece's glyph and colour", slot.replace('_', " "))
            }
            (Some(slot), false) => format!(
                "{} in its {} piece's colour",
                glyph(tier.glyph.unwrap_or('?')),
                slot.replace('_', " ")
            ),
            (None, _) => glyph(tier.glyph.unwrap_or('?')),
        };
        let mut resists: Vec<String> = (tier.resist.iter())
            .map(|&(k, v)| format!("{} {}", content.damage_type(k).id, signed(v)))
            .collect();
        resists.sort();
        let rarity = (tier.rarity).map_or("common", |r| &content.creature_rarity(r.id()).id);
        let blow = (tier.attack.as_ref()).map_or("wields its weapon".to_string(), |a| {
            format!(
                "its {}: {} ({}, the dice by level)",
                a.name,
                a.verb,
                content.damage_type(a.damage_type.id()).id
            )
        });
        let _ = writeln!(
            out,
            "| {} | {} to {} | {} | {} | {shows} | {blow} | {} | {} | {} | \"{}\" |",
            capital(tier.creature.as_deref().unwrap_or_default()),
            tier.levels[0],
            tier.levels[1],
            capital(&rarity.replace('_', " ")),
            made.join("; "),
            if resists.is_empty() {
                "-".into()
            } else {
                resists.join(", ")
            },
            tier.footsteps,
            if tier.traits.iter().any(|t| t == "opens-doors") {
                "opens"
            } else {
                "-"
            },
            tier.dies
        );
    }
    out.push_str(
        "\n| Family | Level | At least magic | Rare | Value in its weapon's skill | Sword and \
         board beside a shield |\n|---|---:|---:|---:|---:|---:|\n",
    );
    for (_, tier) in families {
        let at = |ramp: Option<ascmearc_simulation::content::Ramp>, level| {
            ramp.map_or(0, |r| r.at(level))
        };
        for level in tier.levels[0]..=tier.levels[1] {
            let _ = writeln!(
                out,
                "| {} | {level} | {} % | {} % | {} | {} |",
                capital(tier.creature.as_deref().unwrap_or_default()),
                at(tier.magic, level).max(at(tier.rare, level)),
                at(tier.rare, level),
                at(tier.weapon_value, level),
                at(tier.shield_value, level)
            );
        }
    }
    out
}

/// What a family's creature is made of, expected, at its first level, every tenth, and its last:
/// the pieces (each line's chance by its tries, the off hand's shield only beside a one-handed
/// weapon, by the weapons' frequencies), those that fall whole by the drop rule, and the chances
/// that each is magic and rare.
pub(super) fn animated_loot(content: &Content) -> String {
    let mut out = String::from(
        "| Family | Level | Pieces (expected) | Falling whole | At least magic | Rare |\n\
         |---|---:|---:|---:|---:|---:|\n",
    );
    let animated = content.animated();
    let intact = f64::from(animated.drops.intact) / 100.0;
    let _ = writeln!(
        out,
        "| A household thing | its own | 1 | {intact:.1} | 0 % | 0 % |"
    );
    for (t, tier) in animated.tiers.iter().enumerate() {
        if !tier.is_family() {
            continue;
        }
        let [from, to] = tier.levels;
        let levels = std::iter::once(from)
            .chain((from + 1..to).filter(|l| l % 10 == 0))
            .chain(std::iter::once(to));
        for level in levels {
            let mut pieces = 0.0;
            let mut one_handed = 1.0;
            for line in &animated.lines[t] {
                if level < line.from {
                    continue;
                }
                let slot = content.slot(line.slot);
                let mut odds = f64::from(line.chance) / 100.0 * f64::from(line.count);
                if slot.id == "main_hand" {
                    one_handed = 1.0 - two_handed_share(content, &line.classes, level);
                } else if slot.hand {
                    odds *= one_handed;
                }
                pieces += odds;
            }
            let at =
                |ramp: Option<ascmearc_simulation::content::Ramp>| ramp.map_or(0, |r| r.at(level));
            let _ = writeln!(
                out,
                "| {} | {level} | {pieces:.1} | {:.1} | {} % | {} % |",
                capital(tier.creature.as_deref().unwrap_or_default()),
                pieces * intact,
                at(tier.magic).max(at(tier.rare)),
                at(tier.rare),
            );
        }
    }
    out
}

/// The share, by frequency, of the base items of `classes` found at item level `level` that are
/// two-handed (as `loot::base` draws them).
fn two_handed_share(
    content: &Content,
    classes: &[ascmearc_simulation::content::ItemClassId],
    level: u8,
) -> f64 {
    let (mut two, mut all) = (0u64, 0u64);
    for o in content.object_defs() {
        if o.frequency > 0 && o.level <= level.max(1) && classes.contains(&o.class) {
            all += u64::from(o.frequency);
            if o.two_handed {
                two += u64::from(o.frequency);
            }
        }
    }
    if all == 0 {
        0.0
    } else {
        two as f64 / all as f64
    }
}

/// The household bodies, by level then name: what each is made of, how it moves and strikes,
/// and what its base material gives it.
pub(super) fn animated_bodies(content: &Content) -> String {
    let mut out = String::from(
        "| Creature | Glyph | Level | Rarity | Made of | Speed | Attack | Protection | \
         Resists | Dies |\n|---|:---:|---:|---|---|---:|---|---:|---|---|\n",
    );
    let mut bodies: Vec<(&CreatureDef, &ascmearc_simulation::content::Body)> = (content
        .creature_defs())
    .iter()
    .filter_map(|d| {
        content
            .animated()
            .body_of(d.animated.as_ref())
            .map(|b| (d, b))
    })
    .collect();
    bodies.sort_by(|a, b| (a.0.level, &a.0.name).cmp(&(b.0.level, &b.0.name)));
    for (def, body) in bodies {
        let object = content.object(body.object);
        let materials: Vec<String> = (object.made_of(0).iter())
            .map(|&m| content.material(m).name.clone())
            .collect();
        let mut made = materials.join(", ");
        if body.count.1 > 1 {
            let _ = write!(made, " ({} to {} pieces)", body.count.0, body.count.1);
        }
        let attack = def.attack.as_ref().map_or("-".to_string(), |a| {
            let kinds: Vec<String> = (a.attack.kinds.iter())
                .map(|k| content.damage_type(k).name.clone())
                .collect();
            let mut text = format!("{} {}, \"{}\"", a.attack.damage, kinds.join(" or "), a.verb);
            for hit in on_hit(content, a) {
                let _ = write!(text, "; {hit}");
            }
            text
        });
        let resists: Vec<String> = (def.resist.iter())
            .map(|&(k, v)| format!("{} {}", damage_link(content, k), signed(v)))
            .collect();
        let protection = def.natural.as_ref().map_or(0, |h| h.protection);
        let _ = writeln!(
            out,
            "| {} | {} | {} | {} | {} | {} | {attack} | {protection} | {} | \"{}\" |",
            capital(&def.name),
            glyph(def.glyph),
            def.level,
            content.creature_rarity(def.rarity).name,
            made,
            def.speed,
            if resists.is_empty() {
                "-".into()
            } else {
                resists.join(", ")
            },
            def.death_verb()
        );
    }
    out
}

/// What each household body breaks into when it does not fall whole, for each material it may
/// be made of (by level then name, as the bodies table): `object::break_up` at the drop rule's
/// `pieces` percent.
pub(super) fn animated_parts(content: &Content) -> String {
    let mut out = String::from("| Creature | Made of | Breaks into |\n|---|---|---|\n");
    let percent = content.animated().drops.pieces;
    let mut bodies: Vec<(&CreatureDef, &ascmearc_simulation::content::Body)> = (content
        .creature_defs())
    .iter()
    .filter_map(|d| {
        content
            .animated()
            .body_of(d.animated.as_ref())
            .map(|b| (d, b))
    })
    .collect();
    bodies.sort_by(|a, b| (a.0.level, &a.0.name).cmp(&(b.0.level, &b.0.name)));
    for (def, body) in bodies {
        let object = content.object(body.object);
        for &material in object.made_of(0) {
            let mut stack = Stack::one(body.object);
            if material != object.material() {
                stack = stack.with_parts(vec![ItemPart::material(content, None, material)]);
            }
            let fell: Vec<String> = (break_up(&stack, content, percent).iter())
                .map(|s| s.describe(content))
                .collect();
            let _ = writeln!(
                out,
                "| {} | {} | {} |",
                capital(&def.name),
                content.material(material).name,
                if fell.is_empty() {
                    "nothing".into()
                } else {
                    fell.join(", ")
                },
            );
        }
    }
    out
}

/// What a household body's base material gives its type, by the material's group.
pub(super) fn animated_groups(content: &Content) -> String {
    let mut out =
        String::from("| Material group | Resists | Protection | Dies |\n|---|---|---:|---|\n");
    let mut groups: Vec<_> = content.animated().groups.iter().collect();
    groups.sort_by(|a, b| a.id.cmp(&b.id));
    for group in groups {
        let mut resists: Vec<String> = (group.resist.iter())
            .map(|&(k, v)| format!("{} {}", content.damage_type(k).id, signed(v)))
            .collect();
        resists.sort();
        let _ = writeln!(
            out,
            "| {} | {} | {} | \"{}\" |",
            capital(&group.id),
            if resists.is_empty() {
                "-".into()
            } else {
                resists.join(", ")
            },
            group.protection,
            group.dies
        );
    }
    out
}
