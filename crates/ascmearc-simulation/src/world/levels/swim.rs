//! Deep water (Swim): the one step `walkable = false` lets through, for
//! the player and for a creature that `swims`, and what the water asks of the player. Everything
//! else keeps out of it because it is not walkable: paths, travel, spawning, teleports, blinks,
//! landings, and every creature without `swims`.
//!
//! **Going in** (from anything else): presentation asks first (`PerceptionView::dives_at`); the
//! rules refuse the Strained with no time ([`World::at_the_shore`]; anyone else may go in,
//! trained in Swim or not), and stop the player, with no time, at water they did not know was
//! there, so that the next step can ask. It puts out the ready light ([`World::dive_in`]).
//!
//! **The check** (`World::swim_check`; `data/rules/swim.toml`): every turn the player spends
//! in deep water, the turn of the dive too, and every step that starts there wherever it ends.
//! A step's check comes before it ([`World::swim_stroke`]): failed, the step makes no headway.
//! Any other turn's comes as the turn is run ([`World::afloat`], from `run_turn`), once: a step
//! checked already is not checked again (`World::stroked`). 2d12 + Toughness + Swim's points
//! against the difficulty, raised for the untrained, for each level of burden, and for the weight
//! of worn and wielded gear ([`difficulty`]). Failed, the water takes a part of the player's
//! maximum hit points by how far it missed (`Harm::Drowning`: not resisted, and it can kill,
//! `Cause::Drowned`). Two keyed draws (`swim/player`), and [`Use::Stroke`] whatever came of it.
//! Water walking (a status that grants `water-walker`) asks no check and keeps paper dry.
//!
//! **Paper** (`World::soak_paper`): after each check, each carried stack made mostly of paper
//! (scrolls, grimoires, letters, books), but for what [`World::item_protected`] keeps (a quest's
//! object, a unique), loses one item by the rules' chance, higher after a failed check: one keyed
//! draw (`swim/paper/player`) for all such stacks, none without one.
//!
//! **Afloat**: dropping, picking up, resting, searching, digging, and lighting a light are refused
//! with no time ([`World::not_afloat`]); the rest goes on as anywhere.
//!
//! A creature that flies goes over deep water as over ground, and never swims.
//!
//! **Creatures** without `swims` stay out and close in on the shore ([`World::route_to_shore`]);
//! allies too, and none is swapped into the water (`Refusal::Water`). A creature that `swims`
//! paths, chases, flees, and steps through deep water as over ground ([`World::open_to`]), always
//! makes its checks (it rolls none), and swims at a plain step's price (`step_price`). One
//! without `swims` that is in deep water all the same (the ice went from under it: `ice.rs`,
//! `ice_curve.rs`) swims as the untrained player does, at deep water's own price, until it is
//! out: it is never stranded there. It too rolls no check; once out, the water is closed to
//! it again.

use crate::burden::Burden;
use crate::content::{Content, SwimRules, TerrainDef, Trait};
use crate::geom::Pos;
use crate::lang::{MessageId, Msg};
use crate::msg;
use crate::object::{LightMode, Stack};
use crate::rng::draw;
use crate::skills::{Effect, Use};
use crate::stats::Stat;
use crate::world::combat::fight::Harm;
use crate::world::creatures::ai::Route;
use crate::world::{Actor, ActorId, Event, Spent, World};

/// How far from a swimmer a creature that cannot reach them looks for a place to wait.
const SHORE_REACH: i32 = 16;

/// Why the player, under `burden`, may not dive in, if they may not: the rules' words. Read by
/// presentation too, which asks no question of one the rules would refuse.
pub(crate) fn shore_refusal(burden: Burden) -> Option<MessageId> {
    (burden_above(burden) >= 2).then_some(msg::levels::WOULD_SINK)
}

/// How many levels `burden` is above Unburdened.
fn burden_above(burden: Burden) -> i32 {
    match burden {
        Burden::Unburdened => 0,
        Burden::Burdened => 1,
        Burden::Strained => 2,
        Burden::Overloaded => 3,
    }
}

/// The Swim check's difficulty for one `trained` in Swim or not, under `burden`, with `grams`
/// worn and wielded (module docs): the rules' base, more untrained, more for each level of
/// burden, and 1 more for every `worn` grams.
fn difficulty(rules: &SwimRules, trained: bool, burden: Burden, grams: u64) -> i32 {
    let worn = i32::try_from(grams / u64::from(rules.worn.max(1))).unwrap_or(i32::MAX);
    (rules.difficulty)
        .saturating_add(if trained { 0 } else { rules.untrained })
        .saturating_add(rules.per_burden.saturating_mul(burden_above(burden)))
        .saturating_add(worn)
}

/// What `me` adds to a check in the water, a stroke's and a plunge's (`ice.rs`): Toughness and
/// Swim's points.
pub(super) fn stroke(content: &Content, me: &Actor) -> i32 {
    me.check_modifier(content, Stat::Toughness) + me.skill_effect(content, Effect::Swim)
}

/// The harm of a failed check that takes `percent` of `max_hp`, rounded up, at least 1.
fn choked(max_hp: i32, percent: u32) -> i32 {
    let taken = (i64::from(max_hp) * i64::from(percent) + 99) / 100;
    i32::try_from(taken.max(1)).unwrap_or(i32::MAX)
}

/// Whether `stack` is paper, for the water: its main part's material is paper.
fn paper(content: &Content, stack: &Stack) -> bool {
    (stack.parts(content).first()).is_some_and(|p| content.material(p.material).id == "paper")
}

impl World {
    /// Whether the player is in deep water.
    pub(in crate::world) fn swimming(&self) -> bool {
        let level = self.state.current();
        (level.terrain.get(self.player_pos())).is_some_and(|t| self.content.terrain(*t).swim)
    }

    /// Whether terrain `def` is open to the steps of creature `id`: walkable, deep water for
    /// one `aquatic`, `airborne` over it, or in it ([`World::afloat_in`]), or lava
    /// for a firewalker (`firewalk.rs`). Incorporeal creatures and doors are their callers' business.
    pub(in crate::world) fn open_to(&self, id: ActorId, def: &TerrainDef) -> bool {
        def.walkable || self.opens_to(id)(def)
    }

    /// Whether actor `id` may step onto terrain `def`: open to it, or deep water for the player,
    /// who takes the risk of it (`at_the_shore`); a creature that does not swim keeps out.
    pub(in crate::world) fn may_step_on(&self, id: ActorId, def: &TerrainDef) -> bool {
        self.open_to(id, def) || def.swim && id == self.state.player
    }

    /// [`World::open_to`] for creature `id` over many cells (a path search): whether it swims
    /// or is afloat is asked once, not once per cell.
    pub(in crate::world) fn opens_to(&self, id: ActorId) -> impl Fn(&TerrainDef) -> bool + '_ {
        let me = self.state.actors.get(&id);
        let swims =
            me.is_some_and(|a| a.is(Trait::Aquatic) || a.is(Trait::Airborne)) || self.afloat_in(id);
        move |def: &TerrainDef| def.walkable || (def.swim && swims) || self.walks_on(id, def)
    }

    /// Whether actor `id` is in deep water. A creature that does not swim gets there only when
    /// the ice goes from under it (a fall through, a burst, a thaw, a square loaded in another
    /// season); there it swims as the player does, untrained, until it climbs out (module docs).
    pub(in crate::world) fn afloat_in(&self, id: ActorId) -> bool {
        let Some(me) = self.state.actors.get(&id) else {
            return false;
        };
        (self.state.levels.get(me.level.as_str()))
            .and_then(|level| level.terrain.get(me.pos))
            .is_some_and(|t| self.content.terrain(*t).swim)
    }

    /// `why` the player may not do what cannot be done in deep water, if they are in it.
    pub(in crate::world) fn not_afloat(&self, why: MessageId) -> Result<(), Msg> {
        match self.swimming() {
            true => Err(why.into()),
            false => Ok(()),
        }
    }

    /// A step from `from` onto deep water at `to`: what it comes to instead, if it does not go
    /// ahead. From in the water, nothing stops it here. From the shore: water the player did not
    /// know of is found, with no time, so they can be asked before they step in (a wall in the dark
    /// is found the same way, by walking into it); and the Strained are refused.
    pub(super) fn at_the_shore(&mut self, from: Pos, to: Pos) -> Option<Spent> {
        let level = self.state.current();
        if self.content.terrain(level.terrain[from]).swim {
            return None;
        }
        if level.terrain.remembered(to).is_none() {
            let terrain = level.terrain[to];
            self.state.current_mut().terrain.remember(to, terrain);
            self.say(msg::levels::FOOT_FINDS_NO_BOTTOM);
            return Some(Spent::NoTime);
        }
        let burden = self.load_of(self.state.player).penalty();
        let said = shore_refusal(burden)?;
        Some(self.refuse(said))
    }

    /// A step that starts where the player stands (`player_moves`, once nothing else stands in its
    /// way): in deep water it is a check (the module docs), and a failed one harms them. The
    /// price of the turn spent treading water, if it failed; `None` if the step goes ahead.
    pub(super) fn swim_stroke(&mut self, events: &mut Vec<Event>) -> Option<i64> {
        if !self.swimming() {
            return None;
        }
        self.action.stroked = true;
        if self.swim_check(true, events) {
            return None;
        }
        let content = self.content.clone();
        let here = content.terrain(self.state.current().terrain[self.player_pos()]);
        Some(self.step_price(self.state.player, here, false))
    }

    /// The player's turn is run (`run_turn`): in deep water, unless its step was checked already
    /// ([`World::swim_stroke`]), it is a check (the module docs).
    pub(in crate::world) fn afloat(&mut self, events: &mut Vec<Event>) {
        if std::mem::take(&mut self.action.stroked)
            || !self.swimming()
            || self.state.death.is_some()
        {
            return;
        }
        self.swim_check(false, events);
    }

    /// The modifier and the difficulty of the player's Swim check now (module docs).
    pub(super) fn swim_odds(&self) -> (i32, i32) {
        let (content, me) = (&self.content, self.state.player());
        let grams = (me.equipment().items())
            .filter_map(|(_, at)| me.inventory.get(at))
            .map(|stack| stack.weight(content))
            .sum();
        let trained = me.skills.trains_effect(content, Effect::Swim);
        let burden = self.load_of(self.state.player).penalty();
        (
            stroke(content, me),
            difficulty(content.swim(), trained, burden, grams),
        )
    }

    /// The player's Swim check in deep water, and what comes of it (module docs): whether it was
    /// made. `stroke`: it was a step's, which a failure stops.
    fn swim_check(&mut self, stroke: bool, events: &mut Vec<Event>) -> bool {
        let content = self.content.clone();
        let rules = content.swim();
        let player = self.state.player;
        let me = self.state.player();
        // Water walking: the water bears them up.
        if me.is(Trait::WaterWalker) {
            return true;
        }
        let (modifier, difficulty) = self.swim_odds();
        let checked = crate::check::roll(&mut draw!(self, "swim/player"), modifier, difficulty);
        if self.trains(Use::Stroke) {
            self.train(Use::Stroke);
        }
        let crate::check::Checked::Failed { by } = checked else {
            self.soak_paper(rules.paper.made);
            return true;
        };
        let percent = rules.harm.percent(by);
        let severe = percent >= (rules.harm.least + rules.harm.most) / 2;
        self.say(match (stroke, severe) {
            (true, false) => msg::levels::NO_HEADWAY,
            (true, true) => msg::levels::NO_HEADWAY_CHOKE,
            (false, false) => msg::levels::SWALLOW_WATER,
            (false, true) => msg::levels::GO_UNDER,
        });
        let taken = choked(self.state.player().max_hp(), percent);
        if self.hurt(player, taken, Harm::Drowning, events) {
            return false;
        }
        self.soak_paper(rules.paper.failed);
        false
    }

    /// After a check in deep water, each carried stack of paper but the protected loses one item
    /// by `chance` percent (module docs), said by name.
    fn soak_paper(&mut self, chance: u8) {
        if chance == 0 {
            return;
        }
        let content = self.content.clone();
        let soaked: Vec<usize> = (self.state.player().inventory.iter().enumerate())
            .filter(|(_, stack)| paper(&content, stack) && !self.item_protected(stack))
            .map(|(at, _)| at)
            .collect();
        if soaked.is_empty() {
            return;
        }
        let mut rng = draw!(self, "swim/paper/player");
        let ruined: Vec<usize> = (soaked.into_iter())
            .filter(|_| rng.chance(u32::from(chance)))
            .collect();
        // From the last, so the earlier positions hold as stacks empty.
        for &at in ruined.iter().rev() {
            let what = (self.lore())
                .title_phrase(&self.state.player().inventory[at].single())
                .owned_by(self.you());
            let content = self.content.clone();
            self.player_mut()
                .edit(&content)
                .inventory
                .spend(at, 1, &content);
            self.say(Msg::new(msg::levels::SOAKED).role("what", what));
        }
    }

    /// The player, just moved from `from` to `to`: going into deep water from anything else puts
    /// out their ready light. A dive is said; a plunge through the ice (`plunged`) says its own.
    pub(super) fn dive_in(&mut self, from: Pos, to: Pos, plunged: bool) {
        let level = self.state.current();
        let swim = |p: Pos| self.content.terrain(level.terrain[p]).swim;
        if swim(to) && !swim(from) {
            if !plunged {
                self.say(msg::levels::DIVE_IN);
            }
            self.douse_afloat();
        }
    }

    /// In deep water, the player's ready light goes out, if it is burning.
    pub(in crate::world) fn douse_afloat(&mut self) {
        if !self.swimming() {
            return;
        }
        let me = self.state.player();
        let Some(item) = me.ready_light(&self.content) else {
            return;
        };
        if me.inventory[item].light_mode() != LightMode::Unlit {
            let what = (me.inventory[item].title_phrase(&self.content)).owned_by(self.you());
            self.snuff_light();
            self.say(Msg::new(msg::levels::LIGHT_GOES_OUT).role("what", what));
        }
    }

    /// How creature `id` closes to within `reach` of `at`, as [`World::route`] does. One that
    /// cannot swim may have no ground that near: then it goes to the nearest there is, and waits
    /// on the shore. Only a target in deep water searches more than once.
    pub(in crate::world) fn route_to_shore(&self, id: ActorId, at: Pos, reach: i32) -> Route {
        let route = |r: i32| self.route(id, at, r, |q| q.chebyshev(at) <= r);
        let first = route(reach);
        let level = self.state.current();
        let afloat = (level.terrain.get(at)).is_some_and(|t| self.content.terrain(*t).swim);
        if !afloat || !matches!(first, Route::Unreachable) {
            return first;
        }
        ((reach + 1)..=SHORE_REACH)
            .map(route)
            .find(|r| !matches!(r, Route::Unreachable))
            .unwrap_or(first)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_difficulty_grows_untrained_burdened_and_by_the_weight_worn() {
        let rules = SwimRules {
            difficulty: 11,
            untrained: 3,
            per_burden: 6,
            worn: 2000,
            ..crate::test_support::CONTENT.swim().clone()
        };
        for (trained, burden, grams, against) in [
            (true, Burden::Unburdened, 0, 11),
            (false, Burden::Unburdened, 0, 11 + 3),
            (true, Burden::Burdened, 0, 11 + 6),
            (true, Burden::Overloaded, 0, 11 + 18),
            (true, Burden::Unburdened, 1999, 11),
            (true, Burden::Unburdened, 22_000, 11 + 11),
            (false, Burden::Strained, 4000, 11 + 3 + 12 + 2),
        ] {
            let row = format!("{trained}, {burden:?}, {grams} g");
            assert_eq!(difficulty(&rules, trained, burden, grams), against, "{row}");
        }
    }

    #[test]
    fn choking_takes_its_percent_rounded_up_and_never_nothing() {
        for (max_hp, percent, taken) in [(40, 10, 4), (41, 10, 5), (3, 10, 1), (0, 10, 1)] {
            assert_eq!(choked(max_hp, percent), taken, "{percent} % of {max_hp}");
        }
    }
}
