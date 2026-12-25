//! The bosses' music (docs/dev/music.md "The levels' music"): whose list plays over the place's,
//! of the foes that name some (`[creature.music]`), by what the player perceives of them turn by
//! turn. It says a list, and `levels.rs` plays it as it plays any.
//!
//! - **Engaged**: a foe the player has seen set on them ([`SeenActor::engaged`]) is fought until
//!   it is seen to die, or not seen for `lost` turns, on whatever level the player is meanwhile.
//!   One seen to be a foe no more (charmed, a companion) is not fought from then on.
//! - **Defeated**: one the player knew for hostile and saw die, whoever killed it. Its list plays
//!   once through; a fight that goes on, or begins, puts an end to it.
//! - Of more than one, that of the highest level.
//!
//! [`SeenActor::engaged`]: ascmearc_simulation::perception::SeenActor::engaged

use super::levels::List;
use crate::game::Game;
use ascmearc_sfx::files::music::Pieces;
use ascmearc_simulation::content::Stance;
use ascmearc_simulation::world::ActorId;
use std::collections::BTreeMap;

/// A foe that names music, as the player saw it last.
#[derive(Clone, Debug)]
pub struct Boss {
    pub level: u8,
    /// Whether it has been seen set on the player.
    pub engaged: bool,
    pub when_engaged: Option<List>,
    pub when_defeated: Option<List>,
}

/// The bosses met, and the one just defeated.
#[derive(Debug, Default)]
pub struct Bosses {
    /// Each with the turn it was last seen.
    met: BTreeMap<ActorId, (Boss, u64)>,
    /// What plays over the last to fall.
    won: Option<List>,
}

/// The creatures `game`'s last turn shows that name music; none for one that is not hostile.
pub fn seen(game: &Game, pieces: &Pieces) -> Vec<(ActorId, Option<Boss>)> {
    let view = game.world.perception();
    let content = game.world.content();
    let boss = |actor: &ascmearc_simulation::perception::SeenActor| {
        let music = content.creature(actor.creature).music.as_ref()?;
        let list = |music: &Option<_>| List::of(music.as_ref()?, pieces);
        Some((view.stance(actor) == Stance::Hostile).then(|| Boss {
            level: actor.level,
            engaged: actor.engaged,
            when_engaged: list(&music.when_engaged),
            // Once through: a silence without end after it.
            when_defeated: list(&music.when_defeated).map(|list| List {
                silence: f64::INFINITY,
                ..list
            }),
        }))
    };
    let actors = view.actors().iter();
    actors.filter_map(|a| Some((a.id, boss(a)?))).collect()
}

/// The list `cue` has of the boss of the highest level that has one; of equals the first met.
fn worst<'a>(
    bosses: impl DoubleEndedIterator<Item = &'a Boss>,
    cue: impl Fn(&'a Boss) -> Option<&'a List>,
) -> Option<&'a List> {
    let lists = bosses
        .rev()
        .filter_map(|boss| Some((boss.level, cue(boss)?)));
    lists.max_by_key(|&(level, _)| level).map(|(_, list)| list)
}

impl Bosses {
    /// Turn `turn` was shown: the bosses `seen` in it, and whoever had `fallen`; `lost` is how
    /// many turns out of sight end a fight.
    pub fn turn(
        &mut self,
        turn: u64,
        seen: Vec<(ActorId, Option<Boss>)>,
        fallen: &[ActorId],
        lost: u32,
    ) {
        let dead: Vec<Boss> = (fallen.iter())
            .filter_map(|id| self.met.remove(id))
            .map(|(boss, _)| boss)
            .collect();
        if let Some(list) = worst(dead.iter(), |boss| boss.when_defeated.as_ref()) {
            self.won = Some(list.clone());
        }
        for (id, boss) in seen {
            let was = self.met.remove(&id);
            if let Some(mut boss) = boss {
                boss.engaged |= was.is_some_and(|(was, _)| was.engaged);
                self.met.insert(id, (boss, turn));
            }
        }
        // A snapshot loaded turns the clock back: whoever was met after it is forgotten.
        (self.met).retain(|_, (_, at)| {
            turn.checked_sub(*at)
                .is_some_and(|gone| gone < u64::from(lost))
        });
        if self.fought().is_some() {
            self.won = None;
        }
    }

    /// The list of the foe fought.
    fn fought(&self) -> Option<&List> {
        worst(self.met.values().map(|(boss, _)| boss), |boss| {
            boss.when_engaged.as_ref().filter(|_| boss.engaged)
        })
    }

    /// The list that is to play over the place's.
    pub fn list(&self) -> Option<&List> {
        self.fought().or(self.won.as_ref())
    }

    /// Nothing more comes of the list ([`super::levels::Levels::over`]): a defeat's is done with.
    pub fn over(&mut self) {
        self.won = None;
    }

    /// The pieces of the bosses met, fought or not yet.
    pub fn pieces(&self) -> impl Iterator<Item = u32> + '_ {
        let bosses = self.met.values().map(|(boss, _)| boss);
        let lists = bosses.flat_map(|b| b.when_engaged.iter().chain(&b.when_defeated));
        lists.flat_map(|list| list.pieces.iter().map(|p| p.number))
    }
}
