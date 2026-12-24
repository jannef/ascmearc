//! Running to a cell the player knows: [`crate::action::Action::RunTo`]. The way there
//! ([`way_to`]) is the shortest walk over the level as they know it (the perception: what they
//! see and remember, never ground truth), and one function finds it for the run and for the line
//! the client draws ([`PerceptionView::way_to`]).
//!
//! The way ends on the cell, or beside it where something stands on it: a closed door, a shut
//! chest, a creature, a feature that offers something (an anvil). It is found over the cells in
//! focus only ([`PerceptionView::focus`]): the whole of a dense level, the 3 × 3 chunks around
//! the anchor on a chunked one, so its search never holds more than focus however large the
//! level (`docs/design/continuous-world.md` §6.1).
//!
//! It goes round a creature seen in the way (swapping places with one that makes way where that
//! is shorter, [`PerceptionView::makes_way`]), through a closed door the player knows of (which
//! the run opens as a bump does and goes on; a locked one stops it, as a bump says), and over a
//! known danger or through a door found locked ([`Ground::danger`]) only when there is no other
//! way: the run never steps onto one itself, it stops beside it ("A trap lies in the way.") and
//! leaves the step to the player.
//!
//! The run ([`World::begin_run`], `run.rs`) stops for whatever a run stops for, and finds the
//! way again after each step. Equal ways never make it swing: a step along a shortest way
//! leaves less of it than any other way has, and what the player learns on the way can only make
//! another shorter still.
//!
//! **To the stairs** ([`crate::action::Action::RunToStairs`]) is the run to the nearest stairs
//! going that way ([`stairs_toward`]), without taking them. A dungeon's way out is the last
//! choice: up, the run makes for the way on where the player knows a walk to one, as on a
//! climbing castle's gate floor, and to the way out only where they know none.

use super::run::terrain_at;
use crate::content::{StairsDir, TerrainDef, TerrainId};
use crate::geom::{Dir, Pos};
use crate::ice::gives_way;
use crate::lang::{MessageId, Msg, Phrase};
use crate::light::Area;
use crate::msg;
use crate::perception::PerceptionView;
use crate::world::creatures::path::{Cost, Search};
use crate::world::levels::ice::load_on_ice;
use crate::world::{Spent, World};

/// The ground as the player knows it, for finding a way over it.
pub(crate) struct Ground<'a> {
    view: PerceptionView<'a>,
    /// What burning terrain is while it burns: a remembered cell keeps no more of its fire.
    burning: Vec<TerrainId>,
    /// What the player puts on ice ([`load_on_ice`]).
    load: u64,
    /// Every creature counts as making way, to find who holds a way.
    through: bool,
}

impl<'a> Ground<'a> {
    pub(crate) fn of(view: &PerceptionView<'a>) -> Self {
        let defs = view.content().terrain_defs().iter();
        Self {
            view: *view,
            burning: defs.filter_map(|d| Some(d.burn?.burning)).collect(),
            load: load_on_ice(view.content(), view.player, view.character),
            through: false,
        }
    }

    /// The same ground as if every creature made way.
    pub(super) fn through_all(mut self) -> Self {
        self.through = true;
        self
    }

    fn known(&self, p: Pos) -> Option<&'a TerrainDef> {
        terrain_at(&self.view, p).map(|t| self.view.content().terrain(t))
    }

    /// What is said of `p` in the way when a run never steps there: a known trap, a door that
    /// would not open, or ground that harms or holds (fire, a zone that does damage, a web) or
    /// that, by its look, may give way under them (ice).
    pub(crate) fn danger(&self, p: Pos) -> Option<MessageId> {
        if self.view.trap(p).is_some() {
            return Some(msg::turn::TRAP_IN_THE_WAY);
        }
        if self.view.found_locked(p) {
            return Some(msg::turn::LOCKED_DOOR_IN_THE_WAY);
        }
        let t = terrain_at(&self.view, p)?;
        let zone = self.view.zone_at(p).and_then(|z| z.damage_type());
        let ice = self.view.content().terrain(t).ice;
        let breaks = ice.is_some_and(|mm| gives_way(u32::from(mm) * 1000, self.load) > 0);
        (zone.is_some()
            || breaks
            || t == self.view.content().webs().web
            || self.burning.contains(&t))
        .then_some(msg::turn::DANGER_IN_THE_WAY)
    }

    /// The steps `p` takes, as the player knows the cell: one, or two for a closed door (opened,
    /// then stepped through) or a creature to swap places with; `None` when a walk cannot go there
    /// (unknown, a wall, deep water, a shut chest, any other creature seen there).
    pub(crate) fn steps(&self, p: Pos) -> Option<u32> {
        let def = self.known(p)?;
        let actor = self.view.actor_at(p);
        let holds = actor.is_some_and(|a| !self.through && !self.view.makes_way(a));
        if def.swim || def.is_shut_chest() || holds {
            return None;
        }
        match (def.walkable, def.is_closed_door()) {
            (true, _) => Some(1 + u32::from(actor.is_some())),
            (false, true) => Some(2),
            (false, false) => None,
        }
    }

    /// How near `to` a walk there ends: 0 on it, 1 beside what stands on it; `None` for the
    /// unknown and for what nobody walks up to for its own sake (a wall, deep water).
    fn reach(&self, to: Pos) -> Option<i32> {
        let def = self.known(to)?;
        let stands = def.is_closed_door()
            || def.is_shut_chest()
            || def.case
            || (to != self.view.viewer() && self.view.actor_at(to).is_some())
            || (!def.walkable && self.view.offer_at(to).is_some());
        (stands || def.walkable).then_some(i32::from(stands))
    }

    /// The cheapest walk within `area` (focus at most) from the player to a `goal`, all of which
    /// lie within `reach` of `target`.
    pub(super) fn walk(
        &self,
        area: Area,
        target: Pos,
        reach: i32,
        goal: impl Fn(Pos) -> bool,
    ) -> Option<Vec<Dir>> {
        let from = self.view.viewer();
        // More than any walk without a danger: every cell a closed door.
        let danger = 2 * area.len() as u32 + 1;
        let search = Search {
            from,
            target,
            reach,
            bound: from.chebyshev(area.min).max(from.chebyshev(area.max)),
        };
        let cost = |p: Pos| match self.steps(p).filter(|_| area.contains(p)) {
            Some(steps) => Cost::Steps(steps + self.danger(p).map_or(0, |_| danger)),
            None => Cost::Impassable,
        };
        search.path(cost, goal)
    }
}

/// The steps of the shortest way the player knows to `to` (see the module), none where they are
/// there already; `None` when they know no way. Its next step may be onto a closed door (to
/// open) or a danger (not to be taken by a run).
pub(crate) fn way_to(view: &PerceptionView, to: Pos) -> Option<Vec<Dir>> {
    let ground = Ground::of(view);
    let reach = ground.reach(to)?;
    let there = |p: Pos| p.chebyshev(to) <= reach;
    if there(view.viewer()) {
        return Some(Vec::new());
    }
    ground.walk(view.focus(), to, reach, there)
}

/// Whether the player knows `p` as stairs going `way`.
pub(super) fn stairs(view: &PerceptionView, p: Pos, way: StairsDir) -> bool {
    terrain_at(view, p).is_some_and(|t| view.content().terrain(t).stairs == Some(way))
}

/// The nearest stairs going `way` by the walk the player knows there, the way on before the way
/// out (see the module); `None` when they know no walk to any, or stand on some.
pub(crate) fn stairs_toward(view: &PerceptionView, way: StairsDir) -> Option<Pos> {
    let (ground, at) = (Ground::of(view), view.viewer());
    let nearest = |goal: &dyn Fn(Pos) -> bool| {
        if goal(at) {
            return None;
        }
        // Any stairs in focus: nothing to aim the search at.
        let walk = ground.walk(view.focus(), at, i32::MAX, goal)?;
        at.walk(&walk).last()
    };
    nearest(&|p| stairs(view, p, way) && !view.way_out(p))
        .or_else(|| nearest(&|p| stairs(view, p, way)))
}

/// What is said when the player knows of no stairs going `way` (`known` false), or of no walk
/// to any they know of.
fn none_known(way: StairsDir, known: bool) -> MessageId {
    match (way, known) {
        (StairsDir::Up, true) => msg::turn::NO_PATH_UP,
        (StairsDir::Up, false) => msg::turn::NO_WAY_UP,
        (StairsDir::Down, true) => msg::turn::NO_PATH_DOWN,
        (StairsDir::Down, false) => msg::turn::NO_WAY_DOWN,
    }
}

impl World {
    /// The player's run to `to`: refused, taking no time, with a plain message when they know no
    /// way there (the same whatever keeps them from it, known or not), when they are there, or
    /// when the way's next step is onto a known danger.
    pub(in crate::world) fn start_running_to(&self, to: Pos) -> Result<Spent, Msg> {
        let view = self.perception();
        let way = way_to(&view, to).ok_or(msg::turn::NO_WAY_THERE)?;
        let step = way.first().ok_or(msg::turn::THERE_ALREADY)?;
        match Ground::of(&view).danger(view.viewer().step(*step)) {
            Some(danger) => Err(danger.into()),
            None => Ok(Spent::RunTo(to)),
        }
    }

    /// The player's run to the nearest stairs going `way` they know of (the way on first):
    /// refused as [`World::start_running_to`] is, and when they stand on such stairs and know of
    /// no better ones to walk to.
    pub(in crate::world) fn start_running_to_stairs(&self, way: StairsDir) -> Result<Spent, Msg> {
        let view = self.perception();
        if let Some(to) = stairs_toward(&view, way) {
            return self.start_running_to(to);
        }
        let at = self.player_pos();
        if stairs(&view, at, way)
            && let Some(here) = terrain_at(&view, at)
        {
            let what = Phrase::id(format!("terrain:{}", view.content().terrain(here).id));
            return Err(Msg::new(msg::turn::ON_STAIRS_ALREADY).role("what", what));
        }
        let known = view.focus().cells().any(|p| stairs(&view, p, way));
        Err(none_known(way, known).into())
    }
}
