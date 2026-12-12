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
//! is a victory, stands on no plinth.
//!
//! The winners (those whose row is a victory) stand on the pedestals (`holds = "victors"`): the
//! first winner ever on the chain's `first` pedestal for good, the rest by their score down the
//! chain (the highest first, a winner without one below every score, ties the oldest first; past
//! the last pedestal the lowest are not shown), each keeping the line its place among the
//! winners (the oldest first) gives it. They open a victors' level's way down when they outnumber its pedestals and those above,
//! so a level below opens only when someone will stand in it. No draw: the
//! same graveyard always lays the same dead in the same places. What is cut is kept by its key,
//! a line of data (`data_line::grave`, `burial_epitaph`) or `fixtures.epitaph`, so a save's
//! graves read in any language; who the dead were and how they died are the graveyard's text.
//!
//! **Decoration**: a place and its grave are the same in every rule (checked at load), no rule
//! reads an inscription, and the state hash sees each level as it would be with no graveyard
//! ([`LevelState::unburied`]): the places empty, the way down closed. So a replay verifies under
//! any graveyard, unless it steps on or takes an opened way down. Saves keep them.

use crate::content::{Burial, Content, EndingDef, EndingOutcome, data_line};
use crate::geom::Pos;
use crate::lang::{Arg, Msg};
use crate::msg;
use crate::world::{Departed, Fallen, Graveyard, LevelState, WorldState};
use std::borrow::Cow;

/// Lays the run's dead and the departed in level `id`'s burial ground, as the module docs say; a level without
/// one is left as it is.
pub(in crate::world) fn bury(state: &mut WorldState, content: &Content, id: &str) {
    let Some(level) = state.levels.get_mut(id) else {
        return;
    };
    bury_in(level, &state.graveyard, content, (id, Pos::new(0, 0)));
}

/// [`bury`] for hand-made level `id` stamped in a square of the surface, its top-left cell at
/// `at` of `part` (the square made apart, before it is stamped: `world/levels/surface.rs`).
pub(in crate::world) fn bury_on(
    state: &WorldState,
    content: &Content,
    (id, at): (&str, Pos),
    part: &mut LevelState,
) {
    bury_in(part, &state.graveyard, content, (id, at));
}

/// [`bury`] into `level`, level `id`'s cells moved by `by` there.
fn bury_in(
    level: &mut LevelState,
    graveyard: &Graveyard,
    content: &Content,
    (id, by): (&str, Pos),
) {
    let Some(((above, departed_above, victors_above), burial)) = content.burial_of(id) else {
        return;
    };
    let by = |p: Pos| Pos::new(p.x + by.x, p.y + by.y);
    unbury(level);
    level.graves = (burial.epitaphs.iter())
        .map(|(&p, (glyph, _))| (by(p), Arg::said(data_line::grave(id, *glyph))))
        .collect();
    let dead: Vec<&Fallen> = (graveyard.fallen.iter().rev())
        .filter(|f| !f.petrified)
        .collect();
    let theirs = dead.iter().skip(above).take(burial.places.len());
    for (&p, fallen) in burial.places.iter().zip(theirs) {
        let p = by(p);
        let place = level.terrain[p];
        let Some(grave) = content.terrain(place).burial else {
            continue;
        };
        change(level, p, grave);
        level.graves.insert(p, words(content, id, burial, fallen));
    }
    let departed: Vec<(&Departed, &EndingDef)> = (graveyard.departed.iter().rev())
        .filter_map(|d| Some((d, content.ending(&d.ending)?)))
        .filter(|(_, row)| row.outcome == EndingOutcome::Loss)
        .collect();
    let theirs = (departed.iter().enumerate())
        .skip(departed_above)
        .take(burial.plinths.len());
    for (&p, (n, &(departed, row))) in burial.plinths.iter().zip(theirs) {
        let p = by(p);
        let Some(statue) = content.terrain(level.terrain[p]).burial else {
            continue;
        };
        change(level, p, statue);
        let words = departed_words(content, (id, burial), n, departed, row);
        level.graves.insert(p, words);
    }
    let winners = stand_victors(level, content, (id, burial, &by), &graveyard.departed);
    let full = if burial.victor_plinths.is_empty() && burial.first_plinth.is_none() {
        dead.len() >= above + burial.places.len()
    } else {
        // The victors open it only when someone will stand below (`>`).
        let pedestals = victors_above + burial.victor_plinths.len();
        winners > pedestals + usize::from(first_of_chain(content, burial))
    };
    if full && let Some(link) = burial.opened() {
        let stairs = burial.stairs.as_ref().expect("opened").terrain;
        let link = crate::content::StairsLink {
            pos: by(link.pos),
            ..link
        };
        change(level, link.pos, stairs);
        level.record.stairs.push(link);
    }
}

/// Stands the winners of `departed` (the graveyard's, the most recent first) on level `id`'s
/// pedestals (module docs): the first winner ever on the chain's first pedestal, the rest by
/// score; each cut with the level's `departed_epitaphs` line n, n counted from the
/// oldest winner, so a statue keeps its words as newer winners push it down the chain. Returns
/// how many winners there are.
fn stand_victors(
    level: &mut LevelState,
    content: &Content,
    (id, burial, by): (&str, &Burial, &dyn Fn(Pos) -> Pos),
    departed: &[Departed],
) -> usize {
    let Some(((_, _, above), _)) = content.burial_of(id) else {
        return 0;
    };
    // The oldest first, each with its n.
    let winners: Vec<(usize, (&Departed, &EndingDef))> = (departed.iter().rev())
        .filter_map(|d| Some((d, content.ending(&d.ending)?)))
        .filter(|(_, row)| row.outcome == EndingOutcome::Victory)
        .enumerate()
        .collect();
    let pinned = first_of_chain(content, burial);
    let (first, rest) = match winners.split_first() {
        Some((first, rest)) if pinned => (Some(first), rest),
        _ => (None, &winners[..]),
    };
    let stand = |level: &mut LevelState, p, &(n, (who, row)): &(usize, (&Departed, &EndingDef))| {
        let Some(statue) = content.terrain(level.terrain[p]).burial else {
            return;
        };
        change(level, p, statue);
        let words = departed_words(content, (id, burial), n, who, row);
        level.graves.insert(p, words);
    };
    if let (Some(p), Some(first)) = (burial.first_plinth, first) {
        stand(level, by(p), first);
    }
    let mut rest: Vec<_> = rest.iter().collect();
    // The one place the order of the pedestals is decided: the highest score first, a winner
    // without one below every score, ties the oldest first (n counts from the oldest; a stable
    // sort keeps that order).
    rest.sort_by_key(|&&(_, (who, _))| (who.score.is_none(), std::cmp::Reverse(who.score)));
    for (&p, winner) in burial
        .victor_plinths
        .iter()
        .zip(rest.into_iter().skip(above))
    {
        stand(level, by(p), winner);
    }
    winners.len()
}

/// Whether `burial`'s chain pins its first winner to a pedestal of its own (its head level's
/// `first`).
fn first_of_chain(content: &Content, burial: &Burial) -> bool {
    (content.burial_chain(&burial.chain).first())
        .and_then(|head| content.level(head)?.burial.as_ref())
        .is_some_and(|head| head.first_plinth.is_some())
}

/// Sets cell `p` of `level` to `terrain` as burial does, keeping what it was. The spawner's
/// walkable count stays the unburied level's (`LevelState::put_terrain` is not used), as the
/// state hash sees it ([`LevelState::unburied`]): the graveyard of other runs moves no hash.
fn change(level: &mut LevelState, p: crate::geom::Pos, terrain: crate::content::TerrainId) {
    let was = level.terrain[p];
    level.buried.entry(p).or_insert(was);
    level.terrain.decorate(p, terrain);
}

/// Undoes what [`bury`] did to `level`: the places empty, the way down closed (its link gone),
/// and the player's memory of them so. The inscriptions stay for [`bury`] to cut again.
fn unbury(level: &mut LevelState) {
    let buried = std::mem::take(&mut level.buried);
    for (&p, &was) in &buried {
        level.terrain.decorate(p, was);
    }
    level.record.stairs.retain(|s| !buried.contains_key(&s.pos));
    // A level stamped in a chunk of the surface keeps its way down on the chunk's record.
    for record in level.chunks.values_mut() {
        record.stairs.retain(|s| !buried.contains_key(&s.pos));
    }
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
