//! The run's dead laid to rest (#1682; `docs/dev/graves.md`): a burial
//! ground's places (`content/burial.rs`) are filled from the run's graveyard
//! (`world/fixtures/graveyard.rs`) as the level is made ([`bury`], from `travel.rs::instantiate_level`,
//! and again for the levels made already when the run is given its graveyard,
//! `World::set_graveyard`).
//!
//! Every one of the dead but the petrified (statues, `graveyard.rs`) has a grave of their own,
//! the oldest death first: the churchyard's places in row order, then the first crypt's, the
//! second's, and so on down the chain. A place filled becomes its grave terrain, cut with the
//! level's `epitaph`; a level whose places are all filled opens its way down to the next. The
//! fixed graves (the legend's `epitaph`) are cut whatever the graveyard holds.
//!
//! The departed (those who left by an ending that was a loss, `graveyard.rs`) stand on the
//! plinths (the places whose terrain `holds = "departed"`) as the dead lie in the graves: the
//! oldest first, in row order, down the chain; those past the last plinth are not shown. A
//! plinth filled becomes its statue terrain, cut with one of the level's `departed_epitaphs`
//! (the n-th over the chain, the oldest first, takes line n modulo their count). A plinth never
//! opens the way down: only the dead do. A departed whose row this content lacks, or whose row
//! is a victory, stands nowhere. No draw: the
//! same graveyard always lays the same dead in the same places. What is cut is kept by its key,
//! a line of data (`data_line::grave`, `burial_epitaph`) or `fixtures.epitaph`, so a save's
//! graves read in any language; who the dead were and how they died are the graveyard's text.
//!
//! **Decoration**: a place and its grave are the same in every rule (checked at load), no rule
//! reads an inscription, and the state hash sees each level as it would be with no graveyard
//! ([`LevelState::unburied`]): the places empty, the way down closed. So a replay verifies under
//! any graveyard, unless it steps on or takes an opened way down. Saves keep them.

use crate::content::{Burial, Content, EndingDef, EndingOutcome, data_line};
use crate::lang::{Arg, Msg};
use crate::msg;
use crate::world::{Departed, Fallen, LevelState, WorldState};
use std::borrow::Cow;

/// Lays the run's dead and the departed in level `id`'s burial ground, as the module docs say; a level without
/// one is left as it is.
pub(in crate::world) fn bury(state: &mut WorldState, content: &Content, id: &str) {
    let Some(((above, departed_above), burial)) = content.burial_of(id) else {
        return;
    };
    let Some(level) = state.levels.get_mut(id) else {
        return;
    };
    unbury(level);
    level.graves = (burial.epitaphs.iter())
        .map(|(&p, (glyph, _))| (p, Arg::said(data_line::grave(id, *glyph))))
        .collect();
    let dead: Vec<&Fallen> = (state.graveyard.fallen.iter().rev())
        .filter(|f| !f.petrified)
        .collect();
    let theirs = dead.iter().skip(above).take(burial.places.len());
    for (&p, fallen) in burial.places.iter().zip(theirs) {
        let place = level.terrain[p];
        let Some(grave) = content.terrain(place).burial else {
            continue;
        };
        change(level, p, grave);
        level.graves.insert(p, words(content, id, burial, fallen));
    }
    let departed: Vec<(&Departed, &EndingDef)> = (state.graveyard.departed.iter().rev())
        .filter_map(|d| Some((d, content.ending(&d.ending)?)))
        .filter(|(_, row)| row.outcome == EndingOutcome::Loss)
        .collect();
    let theirs = (departed.iter().enumerate())
        .skip(departed_above)
        .take(burial.plinths.len());
    for (&p, (n, &(departed, row))) in burial.plinths.iter().zip(theirs) {
        let Some(statue) = content.terrain(level.terrain[p]).burial else {
            continue;
        };
        change(level, p, statue);
        let words = departed_words(content, (id, burial), n, departed, row);
        level.graves.insert(p, words);
    }
    if dead.len() >= above + burial.places.len()
        && let Some(link) = burial.opened()
    {
        let stairs = burial.stairs.as_ref().expect("opened").terrain;
        change(level, link.pos, stairs);
        level.record.stairs.push(link);
    }
}

/// Sets cell `p` of `level` to `terrain` as burial does, keeping what it was. The spawner's
/// walkable count stays the unburied level's (`LevelState::put_terrain` is not used), as the
/// state hash sees it ([`LevelState::unburied`]): the graveyard of other runs moves no hash.
fn change(level: &mut LevelState, p: crate::geom::Pos, terrain: crate::content::TerrainId) {
    let was = level.terrain[p];
    level.buried.entry(p).or_insert(was);
    level.terrain.set(p, terrain);
    if level.memory[p].is_some() {
        level.memory.set(p, Some(terrain));
    }
}

/// Undoes what [`bury`] did to `level`: the places empty, the way down closed (its link gone),
/// and the player's memory of them so. The inscriptions stay for [`bury`] to cut again.
fn unbury(level: &mut LevelState) {
    let buried = std::mem::take(&mut level.buried);
    for (&p, &was) in &buried {
        level.terrain.set(p, was);
        if level.memory[p].is_some() {
            level.memory.set(p, Some(was));
        }
    }
    level.record.stairs.retain(|s| !buried.contains_key(&s.pos));
}

impl LevelState {
    /// The level as the state hash sees it: as it would be with no graveyard (module docs).
    pub(crate) fn unburied(&self) -> Cow<'_, Self> {
        if self.buried.is_empty() {
            return Cow::Borrowed(self);
        }
        let mut level = self.clone();
        unbury(&mut level);
        Cow::Owned(level)
    }
}

/// The `n`-th of the departed over the chain (the oldest first) in the words of level `id`'s
/// `burial`: "Here stands Brakka the dwarf warrior, who left the showcase by the cart road,
/// empty-handed."
fn departed_words(
    content: &Content,
    (id, burial): (&str, &Burial),
    n: usize,
    departed: &Departed,
    row: &EndingDef,
) -> Arg {
    let line = n % burial.departed_epitaphs.len().max(1);
    let mut chars = departed.record.chars();
    let ending: Arg = match chars.next() {
        // lang: record the ending's record as the app rendered it in the language shown
        // (`GraveyardStore::departed`), its first letter lower-cased for the middle of a sentence
        Some(first) => Arg::text(first.to_lowercase().chain(chars).collect::<String>()),
        None => Arg::said(row.line("record")),
    };
    Arg::said(data_line::departed_epitaph(id, line))
        .with("name", departed.grave_name(content))
        .with("ending", ending)
}

/// One of the run's dead in the words of level `id`'s `burial`: "Here lies Brakka the dwarf
/// warrior, killed by a kobold in Fyrdelf 3, The Ascmearc."
fn words(content: &Content, id: &str, burial: &Burial, fallen: &Fallen) -> Arg {
    let mut chars = fallen.death.chars();
    let death: Arg = match chars.next() {
        // lang: record the death as the app rendered it in the language shown
        // (`GraveyardStore::dead`), its first letter lower-cased for the middle of a sentence
        Some(first) => Arg::text(first.to_lowercase().chain(chars).collect::<String>()),
        None => msg::fixtures::UNTOLD_DEATH.into(),
    };
    let name = fallen.grave_name(content);
    match &burial.epitaph {
        Some(_) => (Arg::said(data_line::burial_epitaph(id)).with("name", name.clone()))
            .with("death", death),
        None => (Msg::new(msg::fixtures::EPITAPH).role("name", name))
            .role("death", death)
            .into(),
    }
}
