//! Exploring: [`crate::action::Action::Explore`], a run (`run.rs`) to the nearest ground with
//! something unseen beside it, again and again, over the level as the player knows it (the
//! perception, never ground truth), by the way-finding of a run to a cell (`run_to.rs`). On the
//! surface it keeps to the square the player stands in ([`LevelState::place_area`]).
//!
//! With nothing left that a safe walk reaches, it runs to the stairs, and says so there. A known
//! danger or a door found locked ([`Ground::danger`]) on the only way ends it beside it.
//!
//! It stops for whatever a run stops for, and besides ([`World::explore_sees`]) for a creature
//! coming into view at any distance, one heard (`World::hear`), a thing not known of before, and
//! hit points falling under a share of all of them.
//!
//! It ends: each step is nearer the ground it makes for or shows something new, and ground the
//! player has stood on in this run is not made for again (in the dark it may show nothing).

use super::rest::{Came, Keep};
use super::run_to::{Ground, stairs, stairs_toward, way_to};
use crate::content::StairsDir;
use crate::geom::{Dir, Pos};
use crate::lang::{MessageId, Msg};
use crate::light::Area;
use crate::msg;
use crate::perception::PerceptionView;
use crate::world::turn::actor::ActorKind;
use crate::world::{ActorId, World};
use std::collections::BTreeSet;

/// What an exploring run keeps from step to step.
#[derive(Clone, Debug)]
pub(in crate::world) struct Exploring {
    /// The ground it explores.
    area: Area,
    /// Where the player knew things to lie, whom they saw, and whether they were hurt, as it
    /// began.
    things: BTreeSet<Pos>,
    met: Vec<ActorId>,
    hurt: bool,
    /// Why it has no next step.
    pub over: Option<MessageId>,
}

impl Exploring {
    /// Its next step from what the player sees and remembers, having stood on `stood`.
    pub fn look(&mut self, view: &PerceptionView, stood: &BTreeSet<Pos>) -> Option<Dir> {
        match next_step(view, self.area, stood) {
            Ok(step) => Some(step),
            Err(why) => {
                self.over = Some(why);
                None
            }
        }
    }
}

/// The next step of a run exploring `area`, or why there is none.
fn next_step(view: &PerceptionView, area: Area, stood: &BTreeSet<Pos>) -> Result<Dir, MessageId> {
    let (ground, at) = (Ground::of(view), view.viewer());
    let unseen = |p: Pos| !stood.contains(&p) && view.beside_the_unknown(p, area);
    let to_stairs = || {
        let way = [StairsDir::Down, StairsDir::Up]
            .into_iter()
            .find_map(|way| {
                let here = stairs(view, at, way).then_some(at);
                here.or_else(|| stairs_toward(view, way).filter(|&p| area.contains(p)))
            });
        way_to(view, way?)
    };
    let way = (ground.walk(area, at, i32::MAX, unseen)).or_else(to_stairs);
    let step = way.and_then(|way| way.first().copied());
    let step = step.ok_or(msg::turn::NOTHING_LEFT_TO_EXPLORE)?;
    ground.danger(at.step(step)).map_or(Ok(step), Err)
}

/// The first step of the player's exploring from where they stand, or why there is none.
pub(crate) fn first_step(view: &PerceptionView) -> Result<Dir, MessageId> {
    next_step(view, view.level.place_area(view.viewer()), &BTreeSet::new())
}

impl World {
    /// The player's exploring as it begins (`run.rs`, `World::begin_run`).
    pub(in crate::world) fn begin_exploring(&self) -> Exploring {
        let view = self.perception();
        Exploring {
            area: view.level.place_area(view.viewer()),
            things: view.things(),
            met: view.actors().iter().map(|a| a.id).collect(),
            hurt: self.badly_hurt(),
            over: None,
        }
    }

    /// Whether the player's hit points are under the share that stops an exploring run.
    fn badly_hurt(&self) -> bool {
        let (player, share) = (self.state.player(), self.content.tuning().long_action.hurt);
        i64::from(player.hp) * 100 < i64::from(player.max_hp()) * i64::from(share)
    }

    /// Stops an exploring run for what its last step showed that no other run stops for (see the
    /// module).
    pub(super) fn explore_sees(&mut self, keep: &mut Keep, exploring: &Exploring) {
        let view = self.perception();
        let newcomer = (view.actors().iter())
            .find(|a| a.kind != ActorKind::Player && !a.ally && !exploring.met.contains(&a.id));
        if let Some(a) = newcomer {
            let came = Came {
                id: a.id,
                seen: false,
            };
            keep.came.get_or_insert(came);
            return;
        }
        let thing = (view.things().difference(&exploring.things))
            .min_by_key(|p| p.dist2(view.viewer()))
            .and_then(|&p| view.objects(p).first())
            .map(|stack| view.lore().phrase(stack));
        if let Some(what) = thing {
            self.say(Msg::new(msg::turn::STOP_EXPLORING_THING).role("what", what));
        }
        if self.badly_hurt() && !exploring.hurt {
            self.say(msg::turn::STOP_EXPLORING_HURT);
        }
    }
}
