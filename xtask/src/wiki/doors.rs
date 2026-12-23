//! Doors: kicking them in, the keys, and picking locks.

use super::order;
use super::util::{capital, glyph, percent_of};
use ascmearc_simulation::check;
use ascmearc_simulation::content::{Content, DungeonDef};
use ascmearc_simulation::door;
use std::fmt::Write as _;

/// This topic's generated files: name and table (`super::generate`).
pub(super) const TABLES: &[(&str, super::Table)] = &[
    ("doors.md", doors),
    ("door-pieces.md", door_pieces),
    ("keys.md", keys),
    ("lock-picking.md", lock_picking),
    ("seal-marks.md", seal_marks),
];

/// The Strength scores the door table shows, and the last column's "and up".
const KICK_STRENGTHS: [u8; 8] = [3, 6, 9, 10, 12, 15, 18, 20];

/// How often a kick breaks each door that can break, and a statue, by the kicker's Strength
/// score.
pub(super) fn doors(content: &Content) -> String {
    let mut out = String::from("| Door or fixture | Sturdiness |");
    let mut rule = String::from("|---|:---:|");
    for st in KICK_STRENGTHS {
        let _ = write!(out, " Strength {st} |");
        rule.push_str(":---:|");
    }
    let _ = writeln!(out, "\n{rule}");
    for t in content.terrain_defs() {
        // A door kicked in, or a statue kicked apart.
        let Some(sturdiness) = t.kicked_in.or(t.statue) else {
            continue;
        };
        let _ = write!(out, "| {} | {sturdiness} |", capital(&t.name));
        for st in KICK_STRENGTHS {
            let _ = write!(out, " {}% |", door::break_chance(st, sturdiness));
        }
        out.push('\n');
    }
    out
}

/// What each door that breaks leaves on its cell: pieces of its material's stock, a count by
/// chance between the dice's least and most.
pub(super) fn door_pieces(content: &Content) -> String {
    let mut out = String::from("| Door | Broken, it leaves |\n|---|---|\n");
    let piece = content.object_id("piece").map(|id| content.object(id));
    for t in content
        .terrain_defs()
        .iter()
        .filter(|t| t.kicked_in.is_some())
    {
        let left = match (t.pieces, piece) {
            (Some(p), Some(piece)) => {
                let (_, many) = ascmearc_simulation::piece::names(content, piece, p.material);
                let (least, most) = (p.count.min().max(0), p.count.max());
                if least == most {
                    format!("{most} {many}")
                } else if least + 1 == most {
                    format!("{least} or {most} {many}, each as likely")
                } else {
                    format!("{least} to {most} {many}, each count as likely")
                }
            }
            _ => "nothing".into(),
        };
        let _ = writeln!(out, "| {} | {left} |", capital(&t.name));
    }
    out
}

/// What the picker adds to the check the lock-picking table shows: their Dexterity modifier plus
/// what Open lock gives.
const PICK_BONUSES: [i32; 7] = [0, 2, 4, 6, 8, 10, 12];

/// How often a try picks a lock, by its difficulty and what the picker adds: a
/// lock of the usual difficulty, then the usual lock on each floor of the branches whose locks
/// harden with the floor's danger.
pub(super) fn lock_picking(content: &Content) -> String {
    let mut out = String::from("| Lock | Difficulty |");
    let mut rule = String::from("|---|:---:|");
    for plus in PICK_BONUSES {
        let _ = write!(out, " +{plus} |");
        rule.push_str(":---:|");
    }
    let _ = writeln!(out, "\n{rule}");
    let usual = i32::from(door::LOCK_DIFFICULTY);
    let mut rows = vec![("A lock of the usual difficulty".to_string(), usual)];
    let mut branches: Vec<_> = content.dungeons().collect();
    branches.sort_by(|a, b| a.name.cmp(&b.name));
    for def in branches
        .into_iter()
        .filter(|d| d.plans().any(|p| p.locks_danger_percent > 0))
    {
        for depth in 1..=def.depth {
            let (place, danger) = (def.level_name(depth), floor_danger(content, def, depth));
            rows.push((
                format!("Usual, on {place} (danger {danger})"),
                usual + def.locks_at(depth, danger),
            ));
        }
    }
    for (lock, difficulty) in rows {
        let _ = write!(out, "| {lock} | {difficulty} |");
        for plus in PICK_BONUSES {
            let _ = write!(out, " {} |", percent_of(check::ways(plus, difficulty), 144));
        }
        out.push('\n');
    }
    out
}

/// The danger of floor `depth` of branch `def`, for a player of level 1 (what makes its locks and
/// hidden things harder).
pub(super) fn floor_danger(content: &Content, def: &DungeonDef, depth: u32) -> u32 {
    content.floor_danger(&def.level_id(depth), 1)
}

/// The keys and the locks they open.
pub(super) fn keys(content: &Content) -> String {
    let mut out = String::from("| Key | Glyph | Opens |\n|---|:---:|---|\n");
    for (_, o) in order::objects(content) {
        let opens = match &o.key {
            Some(door::Key::Skeleton) => "every lock".to_string(),
            Some(door::Key::Lock(id)) => format!("locks named `{id}`"),
            None => continue,
        };
        let _ = writeln!(
            out,
            "| {} | {} | {opens} |",
            capital(&o.name),
            glyph(o.glyph)
        );
    }
    out
}

/// The signs a seal gate and its seal-stone bear (`data/seals.toml`), in the order a floor hands
/// them out, and where each one's stone and gates are.
pub(super) fn seal_marks(content: &Content) -> String {
    use ascmearc_simulation::content::SealScope;
    let mut out = String::from("| Sign | Its stone and its gates |\n|---|---|\n");
    for mark in &content.seals().marks {
        let place = match mark.scope {
            SealScope::Level => "on the same level",
            SealScope::Run => "anywhere: a stone in one place opens gates in others",
        };
        let _ = writeln!(out, "| The {} | {place} |", mark.name);
    }
    out
}
