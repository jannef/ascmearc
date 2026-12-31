//! The music the player hears played in the world (docs/dev/music.md "A piece placed in
//! the world"): a performer (a creature type that `performs`,
//! [`Performs`]) plays while it stands beside its instrument, or sings where it stands, going about its
//! routine, and the player hears it as they hear any noise ([`crate::noise`]): its `loudness` at
//! the instrument, carried by [`noise::propagate`] round corners and through doors, at the stage
//! the hearing check's terms give it with the middle roll of the dice ([`noise::steady`]: a
//! steady sound, no draw). A [`Played`] is what the player perceives of it, and the client's cue:
//! which piece answers it, or none, is not known here.
//!
//! Presentation only: no rule reads it, it makes no noise anyone else hears, it wakes no one,
//! and it is no news (no message, no rest stopped). A performer who is gone (killed, or on
//! another level), who has left his routine (fighting, fleeing, looking for a noise), who cannot
//! act (asleep, flat-footed, held where he stands: [`crate::status::Effects::helpless`]),
//! who no longer stands beside the instrument it needs, or who should sing and is silenced
//! ([`crate::status::Effects::blocking`]) plays nothing.
//!
//! The piece's place in time is not here: the performance runs on its own clock, the client's
//! (`crates/ascmearc/src/audio/music.rs`).

use super::{Seeing, Sight, Viewing};
use crate::content::{ActionKind, CreatureId, Performs};
use crate::geom::{Dir, Pos};
use crate::noise::{self, Volume};
use crate::world::Actor;
use serde::Serialize;

/// A performance the player hears (the module docs).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Played {
    /// The performer's type: what the client finds the piece by, never named to the player.
    pub creature: CreatureId,
    /// The instrument's cell, or the singer's: where the music comes from.
    pub at: Pos,
    /// The stage the player hears it at ([`noise::steady`]).
    pub volume: Volume,
    /// Whether the player sees that cell.
    pub seen: bool,
}

/// Where the music of `actor` comes from, if the performer on the player's level is playing (going
/// about its routine, and able to act): the instrument beside it (its own cell, then the eight around
/// it in their order), or a singer's own cell.
fn source(v: &Viewing, actor: &Actor, performs: &Performs) -> Option<Pos> {
    if actor.hp <= 0 || !actor.mind.is_calm() || actor.effects.helpless(v.content) {
        return None;
    }
    let Some(terrain) = performs.instrument else {
        let silenced = actor.effects.blocking(v.content, ActionKind::Song);
        return silenced.is_none().then_some(actor.pos);
    };
    std::iter::once(actor.pos)
        .chain(Dir::ALL.into_iter().map(|d| actor.pos.step(d)))
        .find(|&p| v.level.terrain.get(p) == Some(&terrain.id()))
}

/// The performances the player hears this turn, the loudest first (then by the
/// cell): none for a player who hears nothing.
pub(super) fn played(v: &Viewing, seeing: &Seeing) -> Vec<Played> {
    let (state, content, viewer) = (v.state, v.content, v.viewer);
    let me = state.player();
    if me.listen(content).is_none() {
        return Vec::new();
    }
    let mut heard: Vec<(u16, Played)> = Vec::new();
    // A performer outside focus is frozen: it does not play.
    let near = state.in_focus(v.level.id());
    for actor in state.actors.of(&near) {
        let Some(performs) = content.creature(actor.creature).performs else {
            continue;
        };
        let Some(at) = source(v, actor, &performs) else {
            continue;
        };
        // Out of its reach, it is not searched at all.
        if at.chebyshev(viewer) > i32::from(performs.loudness / noise::STEP_LOSS) {
            continue;
        }
        let field = noise::propagate(v.level, content, at, performs.loudness, 1);
        let loudness = field.at(viewer);
        let Some(volume) = noise::steady(content, me, performs.loudness, loudness) else {
            continue;
        };
        heard.push((
            loudness,
            Played {
                creature: actor.creature,
                at,
                volume,
                seen: seeing.sight.get(at) == Some(&Sight::Seen),
            },
        ));
    }
    heard.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.at.cmp(&b.1.at)));
    heard.into_iter().map(|(_, played)| played).collect()
}
