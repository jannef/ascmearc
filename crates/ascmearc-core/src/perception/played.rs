//! The music the player hears played in the world (#2457; docs/dev/music.md "A piece placed in
//! the world"): a performer (a creature type a cue of `music/cues.toml` names) plays its piece
//! while it stands beside its instrument going about its routine, and the player hears it as
//! they hear any noise ([`crate::noise`]): the cue's `loudness` at the instrument, carried by
//! [`noise::propagate`] round corners and through doors, at the stage the hearing check's terms
//! give it with the middle roll of the dice ([`noise::steady`]: a steady sound, no draw). A
//! [`Played`] is what the player perceives of it: which
//! piece, the instrument's cell, how loud, and whether they see the instrument.
//!
//! Presentation only: no rule reads it, it makes no noise anyone else hears, it wakes no one,
//! and it is no news (no message, no rest stopped). A performer who is gone (killed, or on
//! another level), who has left his routine (fighting, fleeing, looking for a noise), who cannot
//! act (asleep, flat-footed, held where he stands: [`crate::status::Effects::helpless`], #2489),
//! or who no longer stands beside an instrument plays nothing.
//!
//! The piece's place in time is not here: the performance runs on its own clock, the client's
//! (`crates/ascmearc/src/audio/music.rs`).

use super::{Seeing, Sight, Viewing};
use crate::geom::{Dir, Pos};
use crate::noise::{self, Volume};
use crate::world::Actor;
use serde::Serialize;

/// A performance the player hears (the module docs).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Played {
    /// The piece, by its index among the content's (`content::music::Pieces::all`).
    pub piece: usize,
    /// The instrument's cell: where the music comes from.
    pub at: Pos,
    /// The stage the player hears it at ([`noise::steady`]).
    pub volume: Volume,
    /// Whether the player sees the instrument's cell.
    pub seen: bool,
}

/// The instrument beside `actor` (its own cell, then the eight around it in their order), if
/// the performer on the player's level is playing: going about its routine, and able to act.
fn instrument(v: &Viewing, actor: &Actor, terrain: crate::content::TerrainId) -> Option<Pos> {
    if actor.hp <= 0 || !actor.rare().mind.is_calm() || actor.effects.helpless(v.content) {
        return None;
    }
    std::iter::once(actor.pos)
        .chain(Dir::ALL.into_iter().map(|d| actor.pos.step(d)))
        .find(|&p| v.level.terrain.get(p) == Some(&terrain))
}

/// The performances the player hears this turn, the loudest first (then by the instrument's
/// cell): none for a player who hears nothing.
pub(super) fn played(v: &Viewing, seeing: &Seeing) -> Vec<Played> {
    let (state, content, viewer) = (v.state, v.content, v.viewer);
    let music = content.music();
    if music.performers().is_empty() {
        return Vec::new();
    }
    let me = state.player();
    if me.listen(content).is_none() {
        return Vec::new();
    }
    let mut heard: Vec<(u16, Played)> = Vec::new();
    // A performer outside focus is frozen: it does not play.
    let near = state.in_focus(&v.level.record.id);
    for actor in state.actors.of(&near) {
        let Some((performer, piece)) = music.performed_by(actor.creature) else {
            continue;
        };
        let Some((_, terrain)) = performer.ids else {
            continue;
        };
        let Some(at) = instrument(v, actor, terrain) else {
            continue;
        };
        // Out of its reach, it is not searched at all.
        if at.chebyshev(viewer) > i32::from(performer.loudness / noise::STEP_LOSS) {
            continue;
        }
        let field = noise::propagate(v.level, content, at, performer.loudness, 1);
        let loudness = field.at(viewer);
        let Some(volume) = noise::steady(content, me, performer.loudness, loudness) else {
            continue;
        };
        heard.push((
            loudness,
            Played {
                piece,
                at,
                volume,
                seen: seeing.sight.get(at) == Some(&Sight::Seen),
            },
        ));
    }
    heard.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.at.cmp(&b.1.at)));
    heard.into_iter().map(|(_, played)| played).collect()
}
