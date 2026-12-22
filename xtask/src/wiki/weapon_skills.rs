//! The weapon skills tables, from `data/weapon_skills.toml`: the
//! skills and what trains them, the marks at which each rolls by itself and what a roll adds, and
//! what each value gives;
//! the armour skills: the pieces that name each, and what each value gives;
//! the fighting styles: their configurations and what each value gives (two-weapon penalties
//! included); and the starting values of races and classes, as data writes them.

use super::order;
use super::util::{Term, anchored, capital, link};
use ascmearc_core::content::{
    Benefit, ClassDef, Content, Grip, MOST_PERCENT, Role, STEP, TwoShields, TwoWeapons,
    WeaponSkillDef, WeaponSkillId, WeaponSkillTable,
};
use ascmearc_core::dice::Dice;
use std::fmt::Write as _;

/// This topic's generated files: name and table (`super::generate`).
pub(super) const TABLES: &[(&str, super::Table)] = &[
    ("weapon-skills.md", skills),
    ("weapon-marks.md", marks),
    ("target-dummies.md", dummies),
    ("weapon-benefits.md", benefits),
    ("armour-skills.md", armour),
    ("styles.md", styles),
    ("style-benefits.md", style_benefits),
];

/// What trains a skill of `role`, in words.
fn trained_by(role: Role) -> &'static str {
    match role {
        Role::Melee => "blows with its weapons",
        Role::Launcher => "shots with its weapons",
        Role::Thrown => "every throw",
        Role::Unarmed => "blows with bare hands",
        Role::ShieldBash => "bashing with a shield",
        Role::Style => "every attack in its configuration",
        Role::Armour => "every attack aimed at you, and every spell with a gesture you cast",
    }
}

/// The weapon skills, in file order, without the fighting styles and the armour skills.
fn weapons(table: &WeaponSkillTable) -> impl Iterator<Item = (WeaponSkillId, &WeaponSkillDef)> {
    table.ids().filter(|(_, s)| s.role.attacks())
}

/// The objects that draw on skill `id`: the weapons that name it, or for shield bashing the
/// shields.
fn weapons_of(content: &Content, id: WeaponSkillId, role: Role) -> String {
    let names: Vec<String> = (order::objects(content).into_iter())
        .map(|(_, o)| o)
        .filter(|o| match role {
            Role::ShieldBash => o.bash.is_some(),
            Role::Armour => o.armour_skill == Some(id),
            _ => o.skill == Some(id),
        })
        .map(|o| capital(&o.name))
        .collect();
    let mut text = names.join(", ");
    let more = match role {
        Role::Thrown => Some("anything thrown"),
        Role::Unarmed => Some("fists, and creatures' natural attacks"),
        _ => None,
    };
    if let Some(more) = more {
        text = if text.is_empty() {
            capital(more)
        } else {
            format!("{text}; {more}")
        };
    }
    if text.is_empty() { "-".into() } else { text }
}

/// The time skill or style `id` takes off an attack at values 0, 50, and 100:
/// `0 / 7 / 15%`, or `-` for none.
fn speed_steps(table: &WeaponSkillTable, id: WeaponSkillId) -> String {
    let [none, half, most] = [0, 50, 100].map(|v| table.benefit(id, v).speed);
    if most == 0 {
        return "-".into();
    }
    format!("{none} / {half} / {most}%")
}

/// The skills in file order: what trains each, the weapons that draw on it, the curve it trains
/// along, and the time it takes off an attack at 0, 50, and 100.
pub fn skills(content: &Content) -> String {
    let table = content.weapon_skills();
    let mut out = String::from(
        "| Skill | Trained by | Weapons | Marks | Time off at 0 / 50 / 100 |\n|---|---|---|---|:---:|\n",
    );
    for (id, s) in weapons(table) {
        let _ = writeln!(
            out,
            "| {} | {} | {} | {} | {} |",
            anchored(Term::WeaponSkill, &s.id, &s.name),
            trained_by(s.role),
            weapons_of(content, id, s.role),
            s.curve,
            speed_steps(table, id)
        );
    }
    out
}

/// How marks are earned: what an attempt and a hit earn, how the opponent's level scales it,
/// and, by value, what they are worth for a skill of each curve and what a roll adds
/// (`[worth]`, `[rolls] gain`).
pub fn marks(content: &Content) -> String {
    let table = content.weapon_skills();
    let Some(rules) = table.marks() else {
        return String::new();
    };
    let mut out = format!(
        "A hit earns **{}** marks, and so does an attack your shield stops, for a style with a \
         shield. A miss teaches a weapon skill or a fighting style nothing. An [armour \
         skill](weapon-skills.md#armour-skills) earns **{}** from an attack that misses you, and \
         a [caster style](schools.md#caster-styles) as much from a spell that does not land. \
         Your skill weighs against the \
         opponent's level as one level for every **{}** of its value (rounded down: 57 is 5). \
         Against an opponent below that you earn **{}%** less for each level between you, down \
         to nothing; against one at it or above, the full marks (**{}%**, never more):\n\n",
        rules.attempt + rules.hit,
        rules.attempt,
        rules.level_value,
        rules.per_level,
        MOST_PERCENT
    );
    let differences: Vec<i32> = (-5..=5).collect();
    out.push_str("| The opponent's level against your value's |");
    for d in &differences {
        let cell = match d {
            0 => "the same".to_string(),
            d if *d > 0 => format!("{d} above"),
            d => format!("{} below", -d),
        };
        let _ = write!(out, " {cell} |");
    }
    out.push_str("\n|---|");
    out.push_str(&":---:|".repeat(differences.len()));
    out.push('\n');
    // A value in the middle of the ladder, so the opponent's level can be anything around it.
    let value = 5 * rules.level_value;
    let level = |d: i32| (i32::from(value / rules.level_value) + d) as u32;
    for (label, row) in [
        ("Marks", None),
        ("A hit or a block earns", Some(true)),
        ("A miss earns (armour skills, caster styles)", Some(false)),
    ] {
        let _ = write!(out, "| {label} |");
        for d in &differences {
            let cell = match row {
                None => format!("{}%", rules.percent(level(*d), value)),
                Some(hit) => rules.earned(hit, level(*d), value).to_string(),
            };
            let _ = write!(out, " {cell} |");
        }
        out.push('\n');
    }
    let curves = table.worth_curves();
    let gain = table.gain();
    out.push_str(
        "\nWhat you earn then counts toward the skill's training marks at the share below for \
         its value (straight between the rows, the same as 100 above it): at 40%, a hit worth 3 \
         is 1 mark and a 20% chance of a second. A level-up roll spent on the skill adds what \
         its dice show, divided as the last column says (rounded up, at least 1):\n\n| Value |",
    );
    for name in curves.keys() {
        let _ = write!(out, " {} |", capital(name));
    }
    out.push_str(" A roll adds |\n|:---:|");
    out.push_str(&":---:|".repeat(curves.len()));
    out.push_str(":---:|\n");
    for value in (0..=100).step_by(usize::from(STEP)) {
        let _ = write!(out, "| {value} |");
        for curve in curves.values() {
            let _ = write!(out, " {}% |", curve.at(value));
        }
        let adds = match gain.divisor(value) {
            1 => "all of it".to_string(),
            2 => "half".to_string(),
            d => format!("a {}", ordinal_part(d)),
        };
        let _ = writeln!(out, " {adds} |");
    }
    out
}

/// A divisor as a part: 4 "quarter", 5 "fifth", 10 "tenth".
fn ordinal_part(d: u16) -> String {
    match d {
        3 => "third".into(),
        4 => "quarter".into(),
        5 => "fifth".into(),
        10 => "tenth".into(),
        d => format!("{d}th"),
    }
}

/// The target dummies: every creature type with a
/// `training` table, by name, with what it teaches and what becomes of missiles at it.
pub fn dummies(content: &Content) -> String {
    let mut rows: Vec<_> = (content.creature_defs().iter())
        .filter_map(|c| c.training.map(|t| (c, t)))
        .collect();
    rows.sort_by(|a, b| a.0.name.cmp(&b.0.name));
    let mut out = String::from(
        "| Dummy | Level | Marks | Blows, bashes, kicks, and throws up to | Shots up to \
         | Missiles ruined |\n|---|:---:|:---:|:---:|:---:|:---:|\n",
    );
    for (c, t) in rows {
        let _ = writeln!(
            out,
            "| [{}](creatures.md#creature-{}) | {} | {}% | {} | {} | {}% |",
            c.name,
            c.id.replace('_', "-"),
            c.level,
            t.percent,
            t.melee,
            t.ranged,
            t.breaks
        );
    }
    out
}

/// The benefits a table shows, with their headings, and how each value reads.
type Column = (&'static str, fn(&Benefit) -> i32, fn(i32) -> String);

fn plus(v: i32) -> String {
    format!("+{v}")
}

fn wider(v: i32) -> String {
    format!("{v} wider")
}

fn faster(v: i32) -> String {
    format!("{v}% less")
}

fn rolls(v: i32) -> String {
    format!("+{v} {}", if v == 1 { "roll" } else { "rolls" })
}

fn percent(v: i32) -> String {
    super::util::percent(f64::from(v))
}

fn eased(v: i32) -> String {
    format!("{v}% less")
}

fn cells(v: i32) -> String {
    format!("+{v} {}", if v == 1 { "cell" } else { "cells" })
}

fn die(v: i32) -> String {
    format!("1d{v}")
}

const COLUMNS: [Column; 19] = [
    ("To hit", |b| b.to_hit, plus),
    ("Damage", |b| b.damage, plus),
    // The skill of bare hands': the die bare hands and kicks roll.
    ("Bare-hand die", |b| i32::from(b.die), die),
    ("Critical range", |b| i32::from(b.threat), wider),
    ("Critical damage", |b| i32::from(b.crit), rolls),
    ("Time", |b| i32::from(b.speed), faster),
    ("Parry", |b| b.parry, plus),
    ("Shield", |b| b.shield, plus),
    ("Reload time", |b| i32::from(b.reload), faster),
    ("Shield bash after a hit", |b| i32::from(b.bash), percent),
    // Sword and Board's: its percent off a shield's slowness.
    ("Shield's slowness", |b| i32::from(b.ease_shield), eased),
    // Steps of the sneak multiplier (daggers, short blades; `surprise::sneak_sources`).
    ("Sneak attack", |b| i32::from(b.sneak), plus),
    ("To hit far away", |b| b.far_to_hit, plus),
    (
        "Critical range far away",
        |b| i32::from(b.far_threat),
        wider,
    ),
    // A caster style's, on the spells cast in it.
    ("Every roll", |b| b.bonus, plus),
    ("Reach", |b| b.cells, cells),
    // An armour skill's, on its pieces and its body armour.
    (
        "Dexterity cap of its pieces",
        |b| i32::from(b.max_dex),
        plus,
    ),
    ("Protection in its body armour", |b| b.protection, plus),
    (
        "Casting hindrance of its pieces",
        |b| i32::from(b.hinder),
        faster,
    ),
];

/// A two-weapon penalty as it reads: `−4`, or `none`.
fn penalty(p: i32) -> String {
    if p == 0 {
        "none".into()
    } else {
        format!("\u{2212}{}", -p)
    }
}

/// The values a benefit table of skill `id` has a row for: 10, 20, ..., 100 (each step of
/// [`STEP`]), and any other value one of its curves has a point at (a pair off the tens).
fn values(table: &WeaponSkillTable, id: WeaponSkillId) -> Vec<u16> {
    let mut values: Vec<u16> = (1..=10).map(|step| step * STEP).collect();
    values.extend(table.skill(id).points().into_iter().filter(|&v| v > 0));
    values.sort_unstable();
    values.dedup();
    values
}

/// A table of values 10 to 100 of skill `id` ([`values`]): the [`COLUMNS`] it has, and for a
/// style that eases the two-weapon penalties the penalty of each hand at each value.
pub(super) fn rank_table(table: &WeaponSkillTable, id: WeaponSkillId) -> String {
    let values = values(table, id);
    let ranks: Vec<Benefit> = values.iter().map(|&v| table.benefit(id, v)).collect();
    let mut columns: Vec<(&str, Vec<String>)> = (COLUMNS.iter())
        .filter(|(_, get, _)| ranks.iter().any(|b| get(b) != 0))
        .map(|(name, get, show)| {
            let cells = (ranks.iter())
                .map(|b| match get(b) {
                    0 => "-".to_string(),
                    v => show(v),
                })
                .collect();
            (*name, cells)
        })
        .collect();
    let two = table.two_weapons();
    #[allow(clippy::type_complexity)]
    let hands: [(&str, i32, fn(&Benefit) -> u8); 2] = [
        ("Main hand", two.main, |b| b.ease_main),
        ("Off hand", two.off, |b| b.ease_off),
    ];
    for (name, base, ease) in hands {
        if ranks.iter().any(|b| ease(b) != 0) {
            let cells = (ranks.iter())
                .map(|b| penalty(TwoWeapons::eased(base, ease(b))))
                .collect();
            columns.push((name, cells));
        }
    }
    // Two shields' banes at each value.
    let shields = table.two_shields();
    if ranks.iter().any(|b| b.ease_bash != 0) {
        let cells = (ranks.iter())
            .map(|b| penalty((shields.to_hit + i32::from(b.ease_bash)).min(0)))
            .collect();
        columns.push(("Bash penalty", cells));
    }
    if ranks.iter().any(|b| b.ease_slow != 0) {
        let cells = (ranks.iter())
            .map(
                |b| match TwoShields::eased(shields.slow, u32::from(b.ease_slow)) {
                    0 => "none".to_string(),
                    v => format!("{v}%"),
                },
            )
            .collect();
        columns.push(("Slower attacks", cells));
    }
    let mut out = String::from("| Value |");
    for (name, _) in &columns {
        let _ = write!(out, " {name} |");
    }
    out.push_str("\n|:---:|");
    out.push_str(&":---:|".repeat(columns.len()));
    out.push('\n');
    for (r, value) in values.iter().enumerate() {
        let _ = write!(out, "| {value} |");
        for (_, cells) in &columns {
            let _ = write!(out, " {} |", cells[r]);
        }
        out.push('\n');
    }
    out
}

/// What each value of each weapon skill gives: a table per skill, values 10 to 100, with the
/// benefits it has.
pub fn benefits(content: &Content) -> String {
    let table = content.weapon_skills();
    let mut out = String::new();
    for (id, s) in weapons(table) {
        let _ = writeln!(out, "**{}**\n", s.name);
        out.push_str(&rank_table(table, id));
        out.push('\n');
    }
    out
}

/// The armour skills: the pieces of armour that name each and what trains it, then what each
/// value gives, a table per skill.
pub fn armour(content: &Content) -> String {
    let table = content.weapon_skills();
    let skills: Vec<_> = table.ids().filter(|(_, s)| s.is_armour()).collect();
    let mut out = String::from("| Skill | Pieces | Marks |\n|---|---|---|\n");
    for &(id, s) in &skills {
        let _ = writeln!(
            out,
            "| {} | {} | {} |",
            anchored(Term::WeaponSkill, &s.id, &s.name),
            weapons_of(content, id, s.role),
            s.curve
        );
    }
    for (id, s) in skills {
        let _ = writeln!(out, "\n**{}**\n", s.name);
        out.push_str(&rank_table(table, id));
    }
    out
}

/// A grip in words: `a one-handed weapon and a shield`.
pub(super) fn grip_text(grip: Grip) -> &'static str {
    match grip {
        Grip::OneWeapon => "a one-handed weapon, the other hand empty",
        Grip::TwoWeapons => "a weapon in each hand",
        Grip::TwoHanded => "a two-handed weapon",
        Grip::WeaponAndShield => "a one-handed weapon and a shield",
        Grip::TwoShields => "a shield in each hand",
        Grip::Unarmed => "nothing in your hands",
        Grip::Launcher => "shooting a missile weapon",
        Grip::Thrown => "throwing",
        Grip::RangedSpell => "a ray or a bolt that rolls to hit, out of hindering armour",
        Grip::TouchSpell => "a touch that rolls to hit, out of hindering armour",
        Grip::ArmouredSpell => "any spell cast in armour that hinders casting",
    }
}

/// The fighting styles in file order but the caster styles (the schools page's,
/// `schools::caster_style_benefits`): the configuration each is fought in, the weapon skills it
/// is fought with, the curve it trains along, and the time it takes off an attack at 0, 50, and
/// 100.
pub fn styles(content: &Content) -> String {
    let table = content.weapon_skills();
    let mut out = String::from(
        "| Style | Fought with | Weapons | Marks | Time off at 0 / 50 / 100 |\n|---|---|---|---|:---:|\n",
    );
    for (id, s, style) in table.styles().filter(|(_, _, s)| !s.casts()) {
        let names = |ids: &[WeaponSkillId]| -> Vec<String> {
            ids.iter().map(|&w| table.skill(w).name.clone()).collect()
        };
        // A stance style is fought in its martial stance with the weapons it names.
        let Some(grip) = style.grip else {
            let stance = (style.stance.as_deref())
                .and_then(|id| content.stances().find(id))
                .map(|s| content.stance_def(s).name.to_lowercase());
            let _ = writeln!(
                out,
                "| {} | In the {} | {} | {} | {} |",
                anchored(Term::Style, &s.id, &s.name),
                stance.unwrap_or_default(),
                names(&style.weapons).join(", "),
                s.curve,
                speed_steps(table, id)
            );
            continue;
        };
        let others: Vec<String> = (table.styles())
            .filter(|(_, _, o)| o.grip == Some(grip) && !o.weapons.is_empty())
            .flat_map(|(_, _, o)| names(&o.weapons))
            .collect();
        let weapons = match (grip, style.weapons.is_empty(), others.is_empty()) {
            (Grip::Unarmed, ..) => "fists".to_string(),
            (Grip::TwoShields, ..) => "shields".to_string(),
            (_, false, _) => names(&style.weapons).join(", "),
            (_, true, true) => "any".to_string(),
            (_, true, false) => format!("any but {}", others.join(", ").to_lowercase()),
        };
        let _ = writeln!(
            out,
            "| {} | {} | {weapons} | {} | {} |",
            anchored(Term::Style, &s.id, &s.name),
            capital(grip_text(grip)),
            s.curve,
            speed_steps(table, id)
        );
    }
    out
}

/// What each value of each fighting style but the caster styles gives, a table per style; Twin
/// Blades' shows the two-weapon penalty of each hand at each value.
pub fn style_benefits(content: &Content) -> String {
    let table = content.weapon_skills();
    let two = table.two_weapons();
    let shields = table.two_shields();
    let mut out = format!(
        "With a weapon in each hand and no value in Twin Blades, the main hand strikes at **{}** \
         to hit and the off hand at **{}**. With a shield in each hand and no value in Two \
         Shields, every bash is at **{}** to hit and every attack takes **{}%** longer. Two \
         shields leave no [free hand](spellcasting.md#the-free-hand): a spell with a gesture \
         can't be cast, a spoken one can.\n\n",
        penalty(two.main),
        penalty(two.off),
        penalty(shields.to_hit),
        shields.slow,
    );
    // What one attack with two weapons takes, by the two-weapon style's `pair`.
    let pairs = table
        .styles()
        .filter(|(_, _, s)| s.grip == Some(Grip::TwoWeapons));
    for (_, def, style) in pairs.filter(|(_, _, s)| s.pair.is_some()) {
        let _ = writeln!(
            out,
            "One attack with two weapons, both blows, takes the times of the two weapons added \
             (each made quicker by its own [weapon skill](weapon-skills.md) and your gear), times \
             **{}%** at {} 0, **{}%** at 50, and **{}%** at 100 and above, evenly between.\n",
            style.pair_percent(0),
            def.name,
            style.pair_percent(50),
            style.pair_percent(100),
        );
    }
    for (id, s, _) in table.styles().filter(|(_, _, s)| !s.casts()) {
        let _ = writeln!(out, "**{}**\n", s.name);
        out.push_str(&rank_table(table, id));
        out.push('\n');
    }
    out
}

/// Whether style `id` is a caster style (where a spell is cast from: the schools page's).
pub(super) fn is_caster_style(table: &WeaponSkillTable, id: WeaponSkillId) -> bool {
    (table.styles()).any(|(s, _, style)| s == id && style.casts())
}

/// Starting values as data gives them: `Long blades 10, Daggers 1d11+9`; `-` for none.
pub fn ranks_text(content: &Content, ranks: &[(WeaponSkillId, Dice)]) -> String {
    let table = content.weapon_skills();
    let parts: Vec<String> = (ranks.iter())
        .map(|&(id, dice)| {
            let rank = if dice.is_fixed() {
                dice.max().to_string()
            } else {
                super::character::adjustment(dice)
            };
            let skill = table.skill(id);
            let term = match skill.role {
                Role::Style if is_caster_style(table, id) => Term::CasterStyle,
                Role::Style => Term::Style,
                _ => Term::WeaponSkill,
            };
            format!("{} {rank}", link(term, &skill.id, &skill.name))
        })
        .collect();
    if parts.is_empty() {
        "-".into()
    } else {
        parts.join(", ")
    }
}

/// A class's starting values in weapon skills: its own, then its choice (`Axes 20 or Great
/// blades 20`).
pub fn class_ranks(content: &Content, class: &ClassDef) -> String {
    own_or_chosen(content, &class.weapon_skills, &class.weapon_skill_choice)
}

/// A class's starting values in fighting styles: its own, then its choice (`Twin Blades 10 or
/// Duelist 10`).
pub fn class_styles(content: &Content, class: &ClassDef) -> String {
    own_or_chosen(content, &class.styles, &class.style_choice)
}

/// Values `own`, then one of `choice`.
fn own_or_chosen(
    content: &Content,
    own: &[(WeaponSkillId, Dice)],
    choice: &[Vec<(WeaponSkillId, Dice)>],
) -> String {
    let own = ranks_text(content, own);
    let choice: Vec<String> = (choice.iter())
        .map(|set| ranks_text(content, set))
        .collect();
    match (own.as_str(), choice.is_empty()) {
        (_, true) => own,
        ("-", false) => choice.join(" or "),
        (_, false) => format!("{own}; {}", choice.join(" or ")),
    }
}
