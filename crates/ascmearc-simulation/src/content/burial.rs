//! Burial grounds as level data (`docs/dev/world.md`): a hand-made
//! level's `[burial]` table puts it in a chain (`chain`, its first level's id; `depth`, 0 the
//! churchyard, 1 the first crypt below it, ...), and its legend marks what the rules fill:
//!
//! - its **places**: every cell of a terrain with `burial` (an empty plot, an empty niche, an open
//!   sarcophagus), in row order, which becomes that terrain (a gravestone, a sealed niche, a
//!   lidded sarcophagus) when one of the run's dead is laid there (`world/fixtures/graves.rs`);
//!   a place whose terrain `holds = "departed"` (an empty plinth) is instead for one who left
//!   by an ending that was a loss, and becomes their statue, cut with one of the level's
//!   `departed_epitaphs`; one whose terrain `holds = "victors"` (an empty pedestal) is for one
//!   who left by a victory, the legend's `first = true` marking the first winner's (a level's
//!   plinths hold one kind, and a victors' level has no places for the fallen);
//! - its fixed graves: a `grave` terrain cell with an `epitaph` (one of the town's own dead);
//! - its **way down**: one cell with `burial_stairs = "stairs_down"`, its own terrain until the
//!   level is full, then those stairs to the next level of the chain (as roofed and as high as
//!   its cell, so a way down indoors opens no hole in the roof);
//! - its **statue places**: cells with `statue_place = true`, kept free for statues (none placed
//!   yet).
//!
//! [`link_chains`] orders each chain by depth once every level is read and points each way down
//! at the next level; the deepest's leads nowhere and never opens.

use super::level::{LevelTemplate, StairsLink};
use super::table::Table;
use super::{Content, ContentError, StairsDir, TerrainDef, TerrainId};
use crate::geom::Pos;
use crate::grid::Grid;
use serde::Deserialize;
use std::collections::BTreeMap;

/// The roles a level's `epitaph` may name: `name` (who they were) and `death` (how they died).
pub const EPITAPH_ROLES: [&str; 2] = ["name", "death"];

/// The roles a level's `departed_epitaphs` may name: `name` (who they were) and `ending` (the
/// ending's `record`, its first letter in lower case).
pub const DEPARTED_EPITAPH_ROLES: [&str; 2] = ["name", "ending"];

/// Who a burial place (a terrain with `burial`) is for: its terrain's `holds`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Holds {
    /// The run's dead (but the petrified): a grave.
    #[default]
    Fallen,
    /// Those who left by an ending that was a loss: a statue.
    Departed,
    /// Those who left by an ending that was a victory: a statue.
    Victors,
}

/// A level file's `[burial]` table.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct BurialSpec {
    /// The chain it belongs to: the id of the chain's first level (the churchyard).
    chain: String,
    /// Its place in the chain: 0 the churchyard, 1 the first crypt, and so on.
    depth: u8,
    /// The words a place is cut with for one of the dead: `{name}` ("Brakka the dwarf
    /// warrior") and `{death}` ("killed by a kobold in Fyrdelf 3, The Ascmearc"); default
    /// the message `fixtures.epitaph`.
    epitaph: Option<String>,
    /// The words for those who left (`departed` places): `{name}` and optionally `{ending}`;
    /// the n-th of them over the chain (the oldest first) takes line n modulo their count.
    #[serde(default)]
    departed_epitaphs: Vec<String>,
}

/// What a level's legend marks for its burial ground, gathered cell by cell.
#[derive(Debug, Default)]
pub(super) struct Marks {
    /// The fixed graves' legend characters and words, by cell.
    pub epitaphs: BTreeMap<Pos, (char, String)>,
    /// The cells kept for statues.
    pub statue_places: Vec<Pos>,
    /// The way down: its cell and the stairs it becomes.
    pub stairs: Vec<(Pos, TerrainId)>,
    /// The cells marked `first`: the first winner's pedestal.
    pub first: Vec<Pos>,
}

/// A level's burial ground (module docs).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Burial {
    /// The chain: the id of its first level.
    pub chain: String,
    /// Its place in the chain, 0 the churchyard.
    pub depth: u8,
    /// The words for one of the dead (`{name}`, `{death}`), said by their key
    /// (`data_line::burial_epitaph`); `None`: the message `fixtures.epitaph`.
    pub epitaph: Option<String>,
    /// The places for the dead, in row order: the order they are filled in.
    pub places: Vec<Pos>,
    /// The places for the departed (`Holds::Departed`), in row order: the order they are
    /// filled in. They never open the way down.
    pub plinths: Vec<Pos>,
    /// The pedestals for the winners (`Holds::Victors`) but the first's, in row order: the
    /// highest score stands on the first of them.
    pub victor_plinths: Vec<Pos>,
    /// The pedestal of the first winner ever (the legend's `first = true`): only at the head of
    /// a chain.
    pub first_plinth: Option<Pos>,
    /// The words for the departed (`{name}`, `{ending}`), each said by its key
    /// (`data_line::departed_epitaph`); not empty where there are plinths.
    pub departed_epitaphs: Vec<String>,
    /// The fixed graves (the town's own dead), by cell: no place for the run's. Each is its
    /// legend character, which keys its words (`data_line::grave`), and the words.
    pub epitaphs: BTreeMap<Pos, (char, String)>,
    /// The cells kept for statues, in row order; nothing is placed there yet.
    pub statue_places: Vec<Pos>,
    /// The way down, which opens once every place is filled.
    pub stairs: Option<BurialStairs>,
}

/// A burial ground's way down: closed (its cell's own terrain) until the level is full.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BurialStairs {
    pub pos: Pos,
    /// The stairs it becomes.
    pub terrain: TerrainId,
    /// The next level of the chain; `None` on the deepest, whose way down never opens.
    pub to: Option<String>,
}

impl Burial {
    /// The stairs link of the opened way down, if it leads anywhere.
    pub fn opened(&self) -> Option<StairsLink> {
        let stairs = self.stairs.as_ref()?;
        Some(StairsLink {
            pos: stairs.pos,
            dir: StairsDir::Down,
            to: Some(stairs.to.as_deref()?.into()),
            name: None,
        })
    }
}

/// The level's burial ground from its `[burial]` table and its legend's `marks`, checked.
pub(super) fn resolve(
    spec: Option<BurialSpec>,
    marks: Marks,
    terrain: &Grid<TerrainId>,
    content: &Content,
) -> Result<Option<Burial>, String> {
    let def = |p: Pos| content.terrain(terrain[p]);
    let (mut places, mut plinths, mut victors) = (Vec::new(), Vec::new(), Vec::new());
    for y in 0..terrain.height() {
        for x in 0..terrain.width() {
            let p = Pos::new(x, y);
            if def(p).burial.is_some() {
                match def(p).holds {
                    Holds::Fallen => places.push(p),
                    Holds::Departed => plinths.push(p),
                    Holds::Victors => victors.push(p),
                }
            } else if def(p).grave && !marks.epitaphs.contains_key(&p) {
                return Err(format!(
                    "the grave at {p} has no `epitaph`: a stone for the run's dead is a place \
                     (a terrain with `burial`)"
                ));
            }
        }
    }
    let Some(spec) = spec else {
        let marked = !marks.epitaphs.is_empty()
            || !marks.statue_places.is_empty()
            || !marks.stairs.is_empty()
            || !marks.first.is_empty()
            || !places.is_empty()
            || !plinths.is_empty()
            || !victors.is_empty();
        if marked {
            return Err(
                "places, `epitaph`, `statue_place`, `burial_stairs`, and `first` need a \
                        `[burial]` table"
                    .into(),
            );
        }
        return Ok(None);
    };
    if places.is_empty() && plinths.is_empty() && victors.is_empty() {
        return Err("`[burial]`: no place for the dead (a terrain with `burial`)".into());
    }
    if !victors.is_empty() && !plinths.is_empty() {
        return Err(format!(
            "`[burial]`: a place for the departed at {} and one for the victors at {}: a level's \
             plinths hold one kind",
            plinths[0], victors[0]
        ));
    }
    if !victors.is_empty() && !places.is_empty() {
        return Err(format!(
            "`[burial]`: a grave at {} beside the victors' pedestals: a level of victors has no \
             place for the fallen",
            places[0]
        ));
    }
    if let Some(p) = (marks.first.iter()).find(|p| !victors.contains(p)) {
        return Err(format!(
            "`first` at {p} on terrain `{}`: only on a victors' pedestal (`holds = \"victors\"`)",
            def(*p).id
        ));
    }
    let first_plinth = match marks.first[..] {
        [] => None,
        [p] if spec.depth == 0 => Some(p),
        [p] => {
            return Err(format!(
                "`first` at {p} at depth {}: only at the head of a chain (depth 0)",
                spec.depth
            ));
        }
        [_, p, ..] => return Err(format!("a second `first` at {p}")),
    };
    victors.retain(|p| Some(*p) != first_plinth);
    if let Some(epitaph) = &spec.epitaph {
        check_line("epitaph", epitaph, &EPITAPH_ROLES)?;
    }
    if let Some(p) = (plinths.iter().chain(&victors).chain(&first_plinth)).next()
        && spec.departed_epitaphs.is_empty()
    {
        return Err(format!(
            "`[burial]`: a place for the departed at {p} but no `departed_epitaphs`"
        ));
    }
    for line in &spec.departed_epitaphs {
        check_line("departed_epitaphs", line, &DEPARTED_EPITAPH_ROLES)?;
    }
    if let Some(p) = (marks.epitaphs.keys()).find(|p| !def(**p).grave) {
        return Err(format!(
            "`epitaph` at {p} on terrain `{}`, which is no grave",
            def(*p).id
        ));
    }
    if let Some(p) = (marks.statue_places.iter()).find(|p| !plain(def(**p))) {
        return Err(format!(
            "`statue_place` at {p} on terrain `{}`: only on ground one walks on",
            def(*p).id
        ));
    }
    let stairs = match marks.stairs[..] {
        [] => None,
        [(pos, to)] => {
            let (closed, open) = (def(pos), content.terrain(to));
            if open.stairs != Some(StairsDir::Down) {
                return Err(format!(
                    "`burial_stairs` at {pos}: `{}` is no way down",
                    open.id
                ));
            }
            if !plain(closed) || closed.transparent != open.transparent {
                return Err(format!(
                    "`burial_stairs` at {pos} on terrain `{}`: only on ground one walks on and \
                     sees past",
                    closed.id
                ));
            }
            if closed.roofed != open.roofed || closed.height != open.height {
                return Err(format!(
                    "`burial_stairs` at {pos}: `{}` and `{}` differ in their roof or height, so \
                     the way down would open or close the sky",
                    closed.id, open.id
                ));
            }
            Some(BurialStairs {
                pos,
                terrain: to,
                to: None,
            })
        }
        [_, (pos, _), ..] => return Err(format!("a second `burial_stairs` at {pos}")),
    };
    Ok(Some(Burial {
        chain: spec.chain,
        depth: spec.depth,
        epitaph: spec.epitaph,
        places,
        plinths,
        victor_plinths: victors,
        first_plinth,
        departed_epitaphs: spec.departed_epitaphs,
        epitaphs: marks.epitaphs,
        statue_places: marks.statue_places,
        stairs,
    }))
}

/// Checks one of `[burial]`'s lines, `field`: it names someone (`{name}`), and only `roles`.
fn check_line(field: &str, text: &str, roles: &[&str]) -> Result<(), String> {
    let line = crate::lang::Line::parse(text);
    let named = line.roles();
    if !named.contains(&"name") {
        return Err(format!("`[burial]`: `{field}` names no one (`{{name}}`)"));
    }
    if let Some(role) = named.iter().find(|r| !roles.contains(r)) {
        return Err(format!(
            "`[burial]`: `{field}` names `{role}`: only {}",
            (roles.iter().map(|r| format!("`{r}`")))
                .collect::<Vec<_>>()
                .join(" and ")
        ));
    }
    Ok(())
}

/// Ground one walks on that is nothing else: no stairs, door, chest, or light.
fn plain(def: &TerrainDef) -> bool {
    def.is_plain_ground() && def.burial.is_none()
}

/// The terrain table's burial places (`burial`): each becomes a grave (`grave`) that is in
/// every rule the same as the place, so the run's dead change nothing but what is drawn and
/// read (the state hash leaves them out, `world/fixtures/graves.rs`).
pub(super) fn check_terrain(defs: &[TerrainDef]) -> Result<(), String> {
    for place in defs {
        let Some(to) = place.burial else { continue };
        let grave = &defs[usize::from(to.0)];
        let err = |why: &str| {
            Err(format!(
                "terrain `{}`: `burial` `{}` {why}",
                place.id, grave.id
            ))
        };
        if !grave.grave || place.grave || grave.burial.is_some() {
            return err("must be a grave (`grave`), and the place none");
        }
        let same = place.walkable == grave.walkable
            && place.transparent == grave.transparent
            && place.height == grave.height
            && place.roofed == grave.roofed
            && place.stone == grave.stone
            && place.muffle == grave.muffle
            && place.step_noise == grave.step_noise
            && place.move_cost == grave.move_cost
            && place.plants == grave.plants
            && place.swim == grave.swim;
        let inert = |d: &TerrainDef| {
            d.light.is_none()
                && d.stairs.is_none()
                && d.breaks.is_none()
                && d.kicked_in.is_none()
                && d.chest.is_none()
                && d.statue.is_none()
                && d.opens_to.is_none()
                && d.closes_to.is_none()
                && d.freeze.is_none()
                && d.works_as.is_none()
        };
        if !same || !inert(place) || !inert(grave) {
            return err(
                "must be the same in every rule (walkable, transparent, height, roofed, stone, \
                 muffle, noise, cost), and neither a light, stairs, door, chest, \
                 statue, station, or breakable",
            );
        }
    }
    Ok(())
}

/// Orders every burial chain by depth and points each level's way down at the next (module
/// docs): the chains, each its levels' ids from the churchyard down.
pub(super) fn link_chains(
    levels: &mut Table<LevelTemplate>,
) -> Result<BTreeMap<String, Vec<String>>, ContentError> {
    let mut chains: BTreeMap<String, BTreeMap<u8, String>> = BTreeMap::new();
    for level in levels.iter() {
        let Some(burial) = &level.burial else {
            continue;
        };
        let err =
            |m: String| ContentError::new(levels.file(levels.id(&level.id).expect("ours")), m);
        let chain = chains.entry(burial.chain.clone()).or_default();
        if let Some(other) = chain.insert(burial.depth, level.id.clone()) {
            return Err(err(format!(
                "`[burial]`: `{}` is at depth {} of `{}` too",
                other, burial.depth, burial.chain
            )));
        }
    }
    let mut ordered = BTreeMap::new();
    for (chain, by_depth) in chains {
        let ids: Vec<String> = by_depth.values().cloned().collect();
        for (i, (&depth, id)) in by_depth.iter().enumerate() {
            let path = levels.file(levels.id(id).expect("listed")).to_string();
            let err = |m: String| ContentError::new(&path, m);
            if usize::from(depth) != i {
                return Err(err(format!(
                    "`[burial]`: depth {depth} of `{chain}`, but depth {i} has no level"
                )));
            }
            if depth == 0 && *id != chain {
                return Err(err(format!(
                    "`[burial]`: the chain is named after its depth-0 level, `{id}`, not \
                     `{chain}`"
                )));
            }
            let level = levels.named_mut(id).expect("listed");
            let up = (i > 0).then(|| ids[i - 1].as_str());
            if let Some(up) = up
                && !(level.stairs.iter())
                    .any(|s| s.dir == StairsDir::Up && s.to.as_deref() == Some(up))
            {
                return Err(err(format!(
                    "`[burial]`: no stairs up (`to = \"{up}\"`) to the level above"
                )));
            }
            let next = ids.get(i + 1).cloned();
            let burial = level.burial.as_mut().expect("in a chain");
            match (&mut burial.stairs, next) {
                (Some(stairs), next) => stairs.to = next,
                (None, Some(_)) => {
                    return Err(err(
                        "`[burial]`: no way down (`burial_stairs`); only the chain's deepest \
                         level may lack one"
                            .into(),
                    ));
                }
                (None, None) => {}
            }
        }
        ordered.insert(chain, ids);
    }
    Ok(ordered)
}

impl Content {
    /// Burial chain `chain`'s levels, the churchyard first (empty for none).
    pub fn burial_chain(&self, chain: &str) -> &[String] {
        self.burial_chains.get(chain).map_or(&[], Vec::as_slice)
    }

    /// How many of the run's dead, of the departed, and of the victors (the first winner's
    /// pedestal left out) lie on the levels of level `id`'s chain above it (the places, plinths,
    /// and pedestals filled before its own), and its own burial ground; `None` for a level with
    /// none.
    pub fn burial_of(&self, id: &str) -> Option<((usize, usize, usize), &Burial)> {
        let burial = self.level(id)?.burial.as_ref()?;
        let above: Vec<&Burial> = (self.burial_chain(&burial.chain).iter())
            .take(usize::from(burial.depth))
            .filter_map(|l| self.level(l)?.burial.as_ref())
            .collect();
        let fallen = above.iter().map(|b| b.places.len()).sum();
        let departed = above.iter().map(|b| b.plinths.len()).sum();
        let victors = above.iter().map(|b| b.victor_plinths.len()).sum();
        Some(((fallen, departed, victors), burial))
    }
}
