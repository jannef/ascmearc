//! Exploring: [`crate::action::Action::Explore`], a run (`run.rs`) to the nearest ground with
//! something unseen beside it, again and again, over the level as the player knows it (the
//! perception, never ground truth), by the way-finding of a run to a cell (`run_to.rs`). On the
//! surface it keeps to the square the player stands in (`LevelState::place_area`).
//!
//! Ground that shows nothing more to a player standing on it lies in the dark: it is not made for
//! again until they carry another light or the sun rises or sets ([`Gloom`]). With only such
//! ground left the run ends and says so; with nothing left that a safe walk reaches, it runs to
//! the stairs, and says so there. A known
//! danger or a door found locked ([`Ground::danger`]) on the only way ends it beside it.
//!
//! It stops for whatever a run stops for, and besides ([`World::explore_sees`]) for a creature
//! coming into view at any distance, one heard (`World::hear`), a thing not known of before, and
//! hit points falling under a share of all of them.
//!
//! It ends: each step is nearer the ground it makes for or shows something new, and dark ground
//! is made for once.

use super::rest::{Came, Keep};
use super::run_to::{Ground, stairs, stairs_toward, way_to};
use crate::content::{LightId, StairsDir};
use crate::geom::{Dir, Pos};
use crate::lang::{MessageId, Msg};
use crate::light::Area;
use crate::msg;
use crate::perception::PerceptionView;
use crate::world::turn::actor::ActorKind;
use crate::world::{ActorId, World};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// The ground from which the player could not see all that lies beside it, for the dark, by an
/// exploring run ([`crate::world::WorldState::gloom`]).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Gloom {
    /// The level, the light they carried, and whether the sun was up: with any other, all is
    /// tried again.
    under: (String, Option<LightId>, bool),
    cells: BTreeSet<Pos>,
}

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
    /// The dark ground found, in this run and before.
    pub gloom: Gloom,
    /// Why it has no next step.
    pub over: Option<MessageId>,
}

impl Exploring {
    /// Its next step from what the player sees and remembers.
    pub fn look(&mut self, view: &PerceptionView) -> Option<Dir> {
        if view.beside_the_unknown(view.viewer(), self.area) {
            self.gloom.cells.insert(view.viewer());
        }
        match next_step(view, self.area, &self.gloom.cells) {
            Ok(step) => Some(step),
            Err(why) => {
                self.over = Some(why);
                None
            }
        }
    }
}

/// The next step of a run exploring `area`, where `dark` ground shows nothing more, or why there
/// is none.
fn next_step(view: &PerceptionView, area: Area, dark: &BTreeSet<Pos>) -> Result<Dir, MessageId> {
    let (ground, at) = (Ground::of(view), view.viewer());
    let unseen = |p: Pos| view.beside_the_unknown(p, area);
    let to_stairs = || {
        let way = [StairsDir::Down, StairsDir::Up]
            .into_iter()
            .find_map(|way| {
                let here = stairs(view, at, way).then_some(at);
                here.or_else(|| stairs_toward(view, way).filter(|&p| area.contains(p)))
            });
        way_to(view, way?)
    };
    let to_unseen = |p: Pos| p != at && !dark.contains(&p) && unseen(p);
    let way = ground.walk(area, at, i32::MAX, to_unseen);
    if way.is_none() && (unseen(at) || dark.iter().any(|&p| unseen(p))) {
        return Err(msg::turn::TOO_DARK_TO_EXPLORE);
    }
    let way = way.or_else(to_stairs);
    let step = way.and_then(|way| way.first().copied());
    let step = step.ok_or(msg::turn::NOTHING_LEFT_TO_EXPLORE)?;
    ground.danger(at.step(step)).map_or(Ok(step), Err)
}

impl World {
    /// The first step of the player's exploring from where they stand, or why there is none.
    pub(in crate::world) fn explore_step(&self) -> Result<Dir, MessageId> {
        let view = self.perception();
        let area = view.level.place_area(view.viewer());
        next_step(&view, area, &self.gloom().cells)
    }

    /// The dark ground known of here, by the light the player has now.
    fn gloom(&self) -> Gloom {
        let view = self.perception();
        let sun = view.sun().is_some_and(|sun| sun.is_up());
        let light = self.state.carried_light(&self.content);
        let under = (view.level_id().to_owned(), light, sun);
        let known = Some(&self.state.gloom).filter(|gloom| gloom.under == under);
        known.cloned().unwrap_or(Gloom {
            under,
            cells: BTreeSet::new(),
        })
    }

    /// The player's exploring as it begins (`run.rs`, `World::begin_run`).
    pub(in crate::world) fn begin_exploring(&self) -> Exploring {
        let view = self.perception();
        Exploring {
            area: view.level.place_area(view.viewer()),
            things: view.things(),
            met: view.actors().iter().map(|a| a.id).collect(),
            hurt: self.badly_hurt(),
            gloom: self.gloom(),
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
