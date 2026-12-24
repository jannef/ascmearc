//! Exploring: [`crate::action::Action::Explore`], a run (`run.rs`) to the nearest ground with
//! something unseen beside it, again and again, over the level as the player knows it (the
//! perception, never ground truth), by the way-finding of a run to a cell (`run_to.rs`). On the
//! surface it keeps to the square the player stands in (`LevelState::place_area`), and on the map
//! of the land it is refused.
//!
//! Ground that shows nothing more to a player standing on it lies in the dark: it is not made for
//! again until they carry another light or the sun rises or sets ([`Gloom`]). With only such
//! ground left the run ends and says so; with nothing left that a safe walk reaches, it runs to
//! the stairs, and says so there. Where someone who will not make way holds every way on, it
//! stops where it is and names them. A known danger or a door found locked ([`Ground::danger`]) on
//! the only way ends it beside it.
//!
//! It stops for whatever a run stops for, and besides ([`World::explore_sees`]) for a hostile
//! creature coming into view at any distance, a thing not known of before, and hit points falling
//! under a share of all of them.
//!
//! It ends: each step is nearer the ground it makes for or shows something new, and dark ground
//! is made for once. Someone in the way who is lost from view as it turns back would send it to
//! and fro: come to a cell a third time with nothing new seen between, it stops
//! ([`Exploring::trodden`]).

use super::rest::{Came, Keep};
use super::run::terrain_at;
use super::run_to::{Ground, stairs, way_to};
use crate::content::{LevelKind, LightId, StairsDir};
use crate::geom::{Dir, Pos};
use crate::lang::{MessageId, Msg};
use crate::light::Area;
use crate::msg;
use crate::perception::{PerceptionView, SeenActor};
use crate::world::{ActorId, World};
use serde::{Deserialize, Serialize};
use std::cell::Cell;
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
    /// Where the player knew things to lie, and whether they were hurt, as it began.
    things: BTreeSet<Pos>,
    hurt: bool,
    /// How many cells of the ground the player knows or found dark, and the cells come to since
    /// there were more.
    known: usize,
    trodden: Vec<Pos>,
    /// The dark ground found, in this run and before.
    pub gloom: Gloom,
    /// Why it has no next step.
    pub over: Option<Why>,
}

/// Why exploring has no next step.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::world) enum Why {
    Line(MessageId),
    /// This one, in view, will not make way, and there is no other way on.
    Held(ActorId),
}

impl From<MessageId> for Why {
    fn from(line: MessageId) -> Self {
        Why::Line(line)
    }
}

impl Exploring {
    /// Its next step from what the player sees and remembers.
    pub fn look(&mut self, view: &PerceptionView) -> Option<Dir> {
        if view.beside_the_unknown(view.viewer(), self.area) {
            self.gloom.cells.insert(view.viewer());
        }
        let seen = |p: &Pos| terrain_at(view, *p).is_some();
        let known = self.area.cells().filter(seen).count() + self.gloom.cells.len();
        if known != self.known {
            self.known = known;
            self.trodden.clear();
        }
        let at = view.viewer();
        if self.trodden.last() != Some(&at) {
            self.trodden.push(at);
        }
        if self.trodden.iter().filter(|&&p| p == at).count() > 2 {
            self.over = Some(msg::talk::SOMETHING_IN_THE_WAY.into());
            return None;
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
fn next_step(view: &PerceptionView, area: Area, dark: &BTreeSet<Pos>) -> Result<Dir, Why> {
    let (ground, at) = (Ground::of(view), view.viewer());
    let unseen = |p: Pos| view.beside_the_unknown(p, area);
    let open = |p: Pos| !dark.contains(&p) && unseen(p);
    // The stairs to end at, noted on the way so that one search finds both: down first, the way
    // out last, the nearest of each.
    let rank = |p: Pos| match (
        stairs(view, p, StairsDir::Down),
        stairs(view, p, StairsDir::Up),
    ) {
        (true, _) => Some(0),
        (_, true) => Some(1 + u8::from(view.way_out(p))),
        _ => None,
    };
    let end = Cell::new(rank(at).map(|rank| (rank, at)));
    let to_unseen = |p: Pos| {
        if let Some(rank) = rank(p)
            && end.get().is_none_or(|(best, _)| rank < best)
        {
            end.set(Some((rank, p)));
        }
        open(p)
    };
    let way = ground.walk(area, at, i32::MAX, to_unseen);
    if way.is_none() {
        // Who holds it: the first on a way there that would be open but for them. Sought only with
        // such a one in view: each step to the stairs comes by here.
        let holds = |a: &&SeenActor| a.pos != at && !view.makes_way(a);
        let ground = Ground::of(view).through_all();
        if view.actors().iter().any(|a| holds(&a))
            && let Some(way) = ground.walk(area, at, i32::MAX, open)
            && let Some(who) = at.walk(&way).find_map(|p| view.actor_at(p).filter(holds))
        {
            return Err(Why::Held(who.id));
        }
        if unseen(at) || dark.iter().any(|&p| unseen(p)) {
            return Err(msg::turn::TOO_DARK_TO_EXPLORE.into());
        }
    }
    let way = way.or_else(|| way_to(view, end.get()?.1));
    let step = way.and_then(|way| way.first().copied());
    let step = step.ok_or_else(|| {
        // Below ground a way they know may lead on, past the ground explored, into the unknown.
        let whole = view.level.whole();
        let on = |p: Pos| !dark.contains(&p) && view.beside_the_unknown(p, whole);
        let below = view.level.kind() != LevelKind::Outdoor;
        match below && ground.walk(view.focus(), at, i32::MAX, on).is_some() {
            true => msg::turn::A_WAY_LEADS_ON,
            false => msg::turn::NOTHING_LEFT_TO_EXPLORE,
        }
    })?;
    let danger = ground.danger(at.step(step));
    danger.map_or(Ok(step), |line| Err(line.into()))
}

impl World {
    /// The first step of the player's exploring from where they stand, or why there is none.
    pub(in crate::world) fn explore_step(&self) -> Result<Dir, Why> {
        let view = self.perception();
        // The map of the land: a step there is a journey of half an hour.
        if view.level.kind() == LevelKind::Overworld {
            return Err(msg::turn::EXPLORE_FROM_BELOW.into());
        }
        let area = view.level.place_area(view.viewer());
        next_step(&view, area, &self.gloom().cells)
    }

    /// What is said of `why` exploring goes no further.
    pub(in crate::world) fn explore_over(&self, why: Why) -> Msg {
        match why {
            Why::Line(line) => line.into(),
            Why::Held(id) => Msg::new(msg::turn::STANDS_IN_YOUR_WAY)
                .role("who", self.called_phrase(&self.state.actors[&id])),
        }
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
            hurt: self.badly_hurt(),
            known: 0,
            trodden: Vec::new(),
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
    /// module). `seen`: the hostile creatures in view before it.
    pub(super) fn explore_sees(
        &mut self,
        keep: &mut Keep,
        seen: &[ActorId],
        exploring: &Exploring,
    ) {
        if self.state.death.is_some() {
            return;
        }
        if let Some(&id) = keep.seen.iter().find(|id| !seen.contains(id)) {
            keep.came.get_or_insert(Came { id, seen: false });
            return;
        }
        let view = self.perception();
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
