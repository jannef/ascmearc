//! Marks of the run placed by content (docs/design/level-generators.md §5.5, #2693): a gate or a
//! stone of a `run` mark is a glyph with a `mark` in a vault file or a hand-made level
//! (`mark = "crown"` on the `seal_gate` or `seal_stone` terrain), never planned. A level or a
//! vault places only marks of the run; the marks of the level are the planner's
//! (`mapgen/seals.rs`). What keeps such a mark from ever locking a run is checked as the content
//! loads:
//!
//! 1. **A gate holds** ([`place`]): of the two open cells across it, exactly one side is shut in.
//!    A flood from that side, 8-way through anything walkable, a door (secret ones too), anything
//!    that breaks or burns, water, and any other seal gate, never leads out: in a vault it never
//!    reaches the vault's edge, in a level it never reaches a stair, a hidden way, the start, or
//!    the map's edge. That side is the gate's inner side; the other side must lead out. So the
//!    walls round what a gate keeps are of terrain nothing breaks, and the level round a vault
//!    may be dug as any other.
//! 2. **Every mark with a gate has a stone** ([`check`]), in a place every run of the gate's
//!    campaign has and keeps: a hand-made level of that campaign, or a vault a level of one of its
//!    bounded branches names (`vaults`; not an endless branch's, not a portal's). A stone anywhere
//!    else is refused, and a `run` gate or stone outside every campaign too: a mark of the run is
//!    a campaign's.
//! 3. **Marks are ordered** ([`check`]): a stone beside a cell behind a gate of another mark
//!    waits on that mark; a stone behind its own gate, or marks that wait on each other in a
//!    ring, are refused.
//!
//! With the generated level's check 4 (`mapgen/seals.rs`), no level needs a `run` gate open to
//! be passed: a `run` gate keeps an extra.

use super::{
    Content, ContentError, LevelTemplate, SealGate, SealScope, SealStone, Seals, TerrainId,
};
use crate::geom::{Dir, Pos};
use crate::grid::Grid;
use std::collections::{BTreeMap, BTreeSet};

/// The mark a legend entry gives the seal terrain it places (`mark = "crown"`): `None` for any
/// other terrain without one. A seal gate or seal-stone placed by hand needs its mark, a `run`
/// one; nothing else takes a mark.
pub(super) fn legend_mark(
    content: &Content,
    terrain: TerrainId,
    mark: Option<&str>,
) -> Result<Option<String>, String> {
    let rules = content.seals();
    let sealed = rules.is_some_and(|r| terrain == r.gate || terrain == r.stone);
    let Some(mark) = mark else {
        return match sealed {
            true => Err("a seal gate or seal-stone needs its `mark`, one of the run".into()),
            false => Ok(None),
        };
    };
    let rules = rules.ok_or("`mark` needs data/seals.toml")?;
    if !sealed {
        return Err(format!(
            "`mark` is a seal gate's or a seal-stone's (`{}`, `{}`)",
            super::seal::GATE,
            super::seal::STONE
        ));
    }
    match rules.mark(mark).map(|m| m.scope) {
        None => Err(format!("`mark`: no mark `{mark}` in data/seals.toml")),
        Some(SealScope::Level) => Err(format!(
            "`mark = \"{mark}\"` is a mark of the level, which the planner places (`seals` on a \
             branch's floor); a level or a vault places marks of the run"
        )),
        Some(SealScope::Run) => Ok(Some(mark.to_string())),
    }
}

/// The seals of a parsed level or vault (`vault`) from its marked cells: each stone, and each
/// gate with the inner side rule 1 finds (module docs).
pub(super) fn place(
    template: &LevelTemplate,
    content: &Content,
    vault: bool,
    marked: &[(Pos, String)],
) -> Result<Seals, String> {
    let Some(rules) = content.seals() else {
        return Ok(Seals::default());
    };
    let mut seals = Seals::default();
    for (p, mark) in marked {
        let mark = mark.clone();
        if template.terrain[*p] == rules.stone {
            let struck = false;
            seals.stones.insert(*p, SealStone { mark, struck });
            continue;
        }
        let inner = inner_side(template, content, vault, *p)?;
        seals.gates.insert(*p, SealGate { mark, inner });
    }
    Ok(seals)
}

/// Rule 1 for the gate at `gate`: the side of it shut in.
fn inner_side(
    template: &LevelTemplate,
    content: &Content,
    vault: bool,
    gate: Pos,
) -> Result<Dir, String> {
    // A cell one stands on: walkable, or a door (a secret one too).
    let open = |p: Pos| {
        template.secrets.contains_key(&p)
            || (template.terrain.get(p)).is_some_and(|t| {
                let def = content.terrain(*t);
                def.walkable || def.is_door()
            })
    };
    let pairs: Vec<[Dir; 2]> = [[Dir::N, Dir::S], [Dir::W, Dir::E]]
        .into_iter()
        .filter(|pair| pair.iter().all(|d| open(gate.step(*d))))
        .collect();
    let [[a, b]] = pairs.as_slice() else {
        return Err(format!(
            "the seal gate at {gate} stands between two open cells, north and south of it or \
             west and east, and walls on its other two sides"
        ));
    };
    let out = |d: Dir| leads_out(template, vault, &behind(template, content, gate, d));
    match (out(*a), out(*b)) {
        (true, false) => Ok(*b),
        (false, true) => Ok(*a),
        (true, true) => Err(format!(
            "the seal gate at {gate} keeps nothing: what lies on either side of it leads out \
             (shut one side in with terrain nothing breaks or burns)"
        )),
        (false, false) => Err(format!(
            "the seal gate at {gate} leads nowhere: neither side of it leads out"
        )),
    }
}

/// The cells reached from the cell on `side` of the gate at `gate`, the gate itself shut (module
/// docs, rule 1).
pub(super) fn behind(
    template: &LevelTemplate,
    content: &Content,
    gate: Pos,
    side: Dir,
) -> Grid<bool> {
    let terrain = &template.terrain;
    let mut seen = Grid::new(terrain.width(), terrain.height(), false);
    let from = gate.step(side);
    if !seen.in_bounds(from) {
        return seen;
    }
    seen[from] = true;
    let mut next = vec![from];
    while let Some(p) = next.pop() {
        for d in Dir::ALL {
            let q = p.step(d);
            if q != gate && seen.get(q) == Some(&false) && opens(template, content, q) {
                seen[q] = true;
                next.push(q);
            }
        }
    }
    seen
}

/// Whether a flood of rule 1 passes `p`: anything but a solid terrain that is no door and that
/// nothing breaks, burns, or swims through; another seal gate passes (its own side is its own
/// check).
fn opens(template: &LevelTemplate, content: &Content, p: Pos) -> bool {
    let Some(t) = template.terrain.get(p) else {
        return false;
    };
    let def = content.terrain(*t);
    let gate = content.seals().is_some_and(|r| *t == r.gate);
    gate || template.secrets.contains_key(&p)
        || def.walkable
        || def.is_door()
        || def.breaks.is_some()
        || def.burn.is_some()
        || def.swim
}

/// Whether a flood leads out: a vault's to its edge, a level's to its edge, a stair, a hidden
/// way, or its start.
fn leads_out(template: &LevelTemplate, vault: bool, flood: &Grid<bool>) -> bool {
    let (w, h) = (flood.width(), flood.height());
    let edge = |p: Pos| p.x == 0 || p.y == 0 || p.x == w - 1 || p.y == h - 1;
    let way = |p: Pos| {
        !vault
            && (template.player_start == Some(p)
                || template.stairs.iter().any(|s| s.pos == p)
                || template.hidden.contains_key(&p))
    };
    flood.iter().any(|(p, r)| *r && (edge(p) || way(p)))
}

/// A level or vault with seals of the run, as rules 2 and 3 read it.
struct Place<'a> {
    file: String,
    campaign: Option<&'a str>,
    template: &'a LevelTemplate,
    /// Every run of its campaign has it and keeps it.
    kept: bool,
}

/// Rules 2 and 3 (module docs), once the branches are loaded.
pub(super) fn check(content: &Content) -> Result<(), ContentError> {
    // The vaults bounded branches' levels name, with their campaigns.
    let mut named: BTreeSet<(Option<&str>, &str)> = BTreeSet::new();
    for def in content.dungeons() {
        if def.endless.is_some() || def.portal.is_some() {
            continue;
        }
        for depth in 1..=def.depth {
            for v in def.vaults(depth) {
                named.insert((def.campaign.as_deref(), v.as_str()));
            }
        }
    }
    let levels = (content.levels.iter()).map(|(id, template)| Place {
        file: content.level_file(id),
        campaign: content.level_campaigns.get(id).and_then(|c| c.as_deref()),
        template,
        kept: true,
    });
    let vaults = content.vaults.iter().map(|v| Place {
        file: v.file(),
        campaign: v.campaign.as_deref(),
        template: &v.template,
        kept: named.contains(&(v.campaign.as_deref(), v.id())),
    });
    let places: Vec<Place> = levels
        .chain(vaults)
        .filter(|p| !p.template.seals.is_empty())
        .collect();
    // The stones each campaign keeps, by mark.
    let mut stones: BTreeSet<(&str, &str)> = BTreeSet::new();
    for place in &places {
        let err = |m: String| ContentError::new(&place.file, m);
        let Some(campaign) = place.campaign else {
            return Err(err(
                "a mark of the run is a campaign's: no `run` gate or stone outside every campaign"
                    .into(),
            ));
        };
        for (p, stone) in &place.template.seals.stones {
            if !place.kept {
                return Err(err(format!(
                    "the stone of `{}` at {p} stands where some runs lack it or forget it: a \
                     stone of the run goes in a hand-made level or a vault a level of a bounded \
                     branch names",
                    stone.mark
                )));
            }
            stones.insert((campaign, stone.mark.as_str()));
        }
    }
    // Which marks wait on which: a stone behind a gate waits on the gate's mark.
    let mut waits: BTreeMap<(&str, &str), BTreeSet<&str>> = BTreeMap::new();
    for place in &places {
        let err = |m: String| ContentError::new(&place.file, m);
        let campaign = place.campaign.unwrap_or_default();
        let seals = &place.template.seals;
        for (g, gate) in &seals.gates {
            if !stones.contains(&(campaign, gate.mark.as_str())) {
                return Err(err(format!(
                    "the gate of `{}` at {g} has no stone of its mark in a place every run of \
                     `{campaign}` keeps (a hand-made level, or a vault a level of a bounded \
                     branch names)",
                    gate.mark
                )));
            }
            let kept = behind(place.template, content, *g, gate.inner);
            let beside = |p: Pos| Dir::ALL.iter().any(|d| kept.get(p.step(*d)) == Some(&true));
            for (s, stone) in seals.stones.iter().filter(|(s, _)| beside(**s)) {
                if stone.mark == gate.mark {
                    return Err(err(format!(
                        "the stone of `{}` at {s} stands behind its own gate at {g}",
                        gate.mark
                    )));
                }
                (waits.entry((campaign, stone.mark.as_str())).or_default())
                    .insert(gate.mark.as_str());
            }
        }
    }
    if let Some(ring) = ring(&waits) {
        return Err(ContentError::new(
            "data/seals.toml",
            format!(
                "the marks of the run {} wait on each other: each one's stone stands behind \
                 another's gate",
                ring.join(", ")
            ),
        ));
    }
    Ok(())
}

/// A ring of marks that wait on each other in `waits` (by campaign), in the order found; `None`
/// when they are ordered.
fn ring(waits: &BTreeMap<(&str, &str), BTreeSet<&str>>) -> Option<Vec<String>> {
    // 0 unseen, 1 on the path, 2 done.
    let mut state: BTreeMap<(&str, &str), u8> = BTreeMap::new();
    fn walk<'a>(
        at: (&'a str, &'a str),
        waits: &BTreeMap<(&'a str, &'a str), BTreeSet<&'a str>>,
        state: &mut BTreeMap<(&'a str, &'a str), u8>,
        path: &mut Vec<&'a str>,
    ) -> Option<Vec<String>> {
        match state.get(&at) {
            Some(2) => return None,
            Some(1) => {
                let start = path.iter().position(|m| *m == at.1).unwrap_or(0);
                return Some(path[start..].iter().map(|m| format!("`{m}`")).collect());
            }
            _ => {}
        }
        state.insert(at, 1);
        path.push(at.1);
        for next in waits.get(&at).into_iter().flatten() {
            if let Some(found) = walk((at.0, next), waits, state, path) {
                return Some(found);
            }
        }
        path.pop();
        state.insert(at, 2);
        None
    }
    for at in waits.keys() {
        if let Some(found) = walk(*at, waits, &mut state, &mut Vec::new()) {
            return Some(found);
        }
    }
    None
}
