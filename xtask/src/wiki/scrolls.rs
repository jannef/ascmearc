//! Scrolls.

use super::traps::sound_text;
use super::util::{Term, anchored, capital};
use ascmearc_simulation::check;
use ascmearc_simulation::content::{Content, Reading};
use ascmearc_simulation::magic::rework::{MagicWork, Rework};
use std::fmt::Write as _;

/// This topic's generated files: name and table (`super::generate`).
pub(super) const TABLES: &[(&str, super::Table)] = &[
    ("scrolls.md", scrolls),
    ("decipher-chances.md", decipher_chances),
];

/// The bonuses the check's table shows a column for: Intelligence's modifier, talents, and
/// Decipher script's points (its top value's, and more with what raises the skill, for one
/// trained in it).
const DECIPHER_BONUSES: [i32; 7] = [-2, 0, 2, 4, 8, 12, 16];

/// The spell difficulties the check's table samples, by rows of rising difficulty.
const DECIPHER_SPELLS: [u8; 8] = [8, 14, 19, 30, 43, 54, 64, 78];

/// The check of reading a scroll: its difficulty by the spell's difficulty, and the chance at
/// each bonus.
pub(super) fn decipher_chances(content: &Content) -> String {
    let rules = content.decipher();
    let mut out = String::from("| Spell's difficulty | Reading's difficulty |");
    for b in DECIPHER_BONUSES {
        let _ = write!(out, " Bonus {b:+} |");
    }
    out.push_str("\n|:---:|:---:|");
    out.push_str(&":---:|".repeat(DECIPHER_BONUSES.len()));
    out.push('\n');
    for spell in DECIPHER_SPELLS {
        let difficulty = rules.difficulty(Some(spell));
        let _ = write!(out, "| {spell} | {difficulty} |");
        for b in DECIPHER_BONUSES {
            let percent = f64::from(check::ways(b, difficulty)) * 100.0 / 144.0;
            let _ = write!(out, " {percent:.0} % |");
        }
        out.push('\n');
    }
    out
}

/// What a scroll of `work` does to an item.
fn rework_text(content: &Content, work: Rework) -> String {
    let affixes = content.affixes();
    match work {
        Rework::Temper => format!(
            "Makes one [improvement](equipment.md#improvements), {} at most on an item, or \
             mends its damage",
            content.gear_condition().most
        ),
        Rework::Magic(MagicWork::Kindle) => "Makes a plain item magic, with one affix".into(),
        Rework::Magic(MagicWork::Recast) => {
            "Rolls a magic item's affixes anew, as many and of the same kinds".into()
        }
        Rework::Magic(MagicWork::Ennoble) => {
            let counts: Vec<String> = (affixes.rare_counts.iter())
                .map(|(n, _)| n.to_string())
                .collect();
            format!(
                "Makes a magic item rare: it keeps its affixes and gains more, to {} in all",
                counts.join(" or ")
            )
        }
        Rework::Magic(MagicWork::Quicken) => format!(
            "Adds an affix to a magic item with one, or to a rare item with fewer than {}",
            2 * affixes.most_per_kind
        ),
        Rework::Heighten => "Raises one affix by one tier".into(),
    }
}

/// The scrolls: what reading each does, the roll it casts at (its rung of the spell's ladder,
/// before the reader's Scroll adept), how far it reaches, what it sounds like, from which item
/// level (depth) loot holds it, and what it is worth. By name.
pub(super) fn scrolls(content: &Content) -> String {
    let mut out = String::from(
        "| Scroll | What reading it does | Casts at | Reach | Sound | Found from | Value |\n\
         |---|---|:---:|---:|---|---|---:|\n",
    );
    let mut scrolls: Vec<_> = (content.object_defs().iter())
        .filter_map(|o| o.read.as_ref().map(|r| (o, r)))
        .collect();
    scrolls.sort_by_key(|(o, _)| o.name.to_lowercase());
    for (o, reading) in scrolls {
        let (what, roll, reach, sound) = match reading {
            Reading::Cast(scroll) => {
                let def = content.spell(scroll.spell);
                let rung = match scroll.rungs {
                    0 => "at its base".to_string(),
                    1 => "a rung up its ladder".to_string(),
                    n => format!("{n} rungs up its ladder"),
                };
                let what = format!(
                    "Casts {} {rung}, free of mana (see the spell list); its grimoire teaches \
                     it",
                    def.name
                );
                let roll = def.roll_at(usize::from(scroll.rungs)).map_or_else(
                    || "—".to_string(),
                    |roll| match def.damage_type {
                        Some(_) => super::damage::typed_dice(content, roll, def.damage_type),
                        None => format!("{roll} healed"),
                    },
                );
                let reach = match def.base_range() {
                    None if def.aims_item() => "an item you carry".to_string(),
                    None => "yourself".to_string(),
                    Some(1) => "next to you".to_string(),
                    Some(r) => format!("{r} cells"),
                };
                (what, roll, reach, sound_text(def.look.noise))
            }
            Reading::Cleanse(cleansing) => {
                let does = match (cleansing.mends, cleansing.restores) {
                    (true, true) => {
                        "Mends every point of [stat damage](diseases.md#stat-damage) and gives back every point [drains](stats.md#drained-stats) took"
                    }
                    (true, false) => "Mends every point of [stat damage](diseases.md#stat-damage)",
                    _ => "Gives back every point [drains](stats.md#drained-stats) took",
                };
                let what = format!(
                    "{does}; casts no spell, so it has no grimoire. Refused, and kept, with \
                     nothing to restore"
                );
                (
                    what,
                    "—".to_string(),
                    "yourself".to_string(),
                    sound_text(None),
                )
            }
            Reading::Rework(work) => (
                format!(
                    "{} ([how](#scrolls-that-change-an-item))",
                    rework_text(content, *work)
                ),
                "—".to_string(),
                "an item you carry".to_string(),
                sound_text(None),
            ),
        };
        let found = match o.frequency {
            0 => "not as loot".to_string(),
            f => format!("item level {}, frequency {f}", o.level),
        };
        let _ = writeln!(
            out,
            "| {} `{}` | {what} | {roll} | {reach} | {sound} | {found} | {} gold |",
            anchored(Term::Scroll, &o.id, &capital(&o.name)),
            o.glyph,
            o.value
        );
    }
    out
}
