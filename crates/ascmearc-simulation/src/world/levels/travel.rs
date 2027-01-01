//! Movement and travel: the player's step ([`crate::action::Action::Move`]),
//! stairs and the ways between levels ([`crate::action::Action::Descend`], `Ascend`), the edge
//! of a local area, arriving on a level (generated on the first visit) and spawning what lives
//! there, special rooms entered, and terrain changing under the light. `world/mod.rs` has only
//! the dispatch lines.

use super::commit::Unmade;
use super::wriggle::Wriggled;
use crate::action::Event;
use crate::burden;
use crate::content::{
    ActionKind, Activity, CombatStance, Content, CreatureId, CreatureSpawn, LevelKind,
    LevelTemplate, LightId, Placement, SURFACE, StairsDir, TerrainId, Trait, local_area_id,
    place_word, world_depth,
};
use crate::equipment::Equipment;
use crate::geom::{Dir, Pos};
use crate::grid::Window;
use crate::ident::Ident;
use crate::lang::{Arg, Msg, Phrase};
use crate::light::LightCache;
use crate::mapgen::Shape;
use crate::msg;
use crate::object::Stack;
use crate::weapon_skills::WeaponSkills;
use crate::world::creatures::spawn::Spawner;
use crate::world::fixtures::graves::bury;
use crate::world::fixtures::graveyard::name_statues;
use crate::world::magic::spell_value;
use crate::world::people::talk::Refusal;
use crate::world::turn::plan::Plan;
use crate::world::{
    Actor, ActorId, ActorKind, LevelState, Patrol, Shop, Spent, World, WorldError, WorldState,
};
use std::borrow::Cow;

impl World {
    /// Says so if the player's load keeps them from moving. Whether it does.
    pub(in crate::world) fn refused_overloaded(&mut self) -> bool {
        let stuck = !self.load_of(self.state.player).penalty().can_move();
        if stuck {
            self.say(burden::MOVE_REFUSED);
        }
        stuck
    }

    /// Changes the terrain at `p` on the current level ([`World::set_terrain_on`]). A frozen
    /// chunk of a world is not changed (`docs/design/continuous-world.md` §5.4,
    /// `world/turn/freeze.rs`): a burst, a blast, a douse, a web, or a creature at the line
    /// leaves the frozen side as it was.
    pub(in crate::world) fn set_terrain(&mut self, p: Pos, terrain: TerrainId) {
        if self.state.current().in_focus(p) {
            let id = self.state.current_level.clone();
            self.set_terrain_on(&id, [(p, terrain)]);
        }
    }

    /// Changes the terrain of `cells` on level `id`, whichever it is, with all its upkeep
    /// ([`LevelState::set_terrain`]).
    pub(in crate::world) fn set_terrain_on(
        &mut self,
        id: &str,
        cells: impl IntoIterator<Item = (Pos, TerrainId)>,
    ) {
        if let Some(level) = self.state.levels.get_mut(id)
            && level.set_terrain((&self.content, &mut self.lights), cells)
        {
            self.counts.reshaped += 1;
        }
    }

    /// Changes the light placed at `p` on the current level, `None` for none: the one write of
    /// it on a level made, as the light cached there follows.
    pub(in crate::world) fn set_light(&mut self, p: Pos, light: Option<LightId>) {
        let level = self.state.current_mut();
        match light {
            Some(id) => level.lights.insert(p, id),
            None => level.lights.remove(&p),
        };
        self.lights.terrain_changed(level, &self.content, p);
    }

    /// The player strikes at `target` in melee, moving against it.
    fn strike_at(&mut self, target: ActorId, events: &mut Vec<Event>) -> Spent {
        self.strike_at_unseen(target);
        // Exerted after the blows and their price: that may leave the player hungrier.
        let price = self.carry_out(self.state.player, Plan::Strike(target), events);
        self.exert(Activity::Fight);
        Spent::Turn(price)
    }

    /// The player's key for a step in `dir`: what it comes to (a blow, a door, a barter, a refusal
    /// in words), or a step, asked and answered, which is carried out as anyone's is
    /// ([`World::step`]).
    pub(in crate::world) fn player_moves(&mut self, dir: Dir, events: &mut Vec<Event>) -> Spent {
        let from = self.player_pos();
        let to = from.step(dir);
        // A seal gate or seal-stone (`seal.rs`).
        if let Some(spent) = self.bump_seal((from, to), events) {
            return spent;
        }
        let level = self.state.current();
        let Some(&terrain) = level.terrain.get(to) else {
            return self.refuse(msg::levels::CANNOT_GO_THAT_WAY);
        };
        let def = self.content.terrain(terrain);
        // A hostile incorporeal creature the player sees inside solid terrain there
        // (`incorporeal.rs`): they strike at it. Unseen, the terrain is in the way as ever.
        if !def.walkable
            && let Some(other) = self.state.actor_at(level.id(), to)
            && self.perception.sees_actors_at(to)
            && self.may_strike(self.state.player, other.id)
        {
            return self.strike_at(other.id, events);
        }
        if def.is_closed_door() || def.is_shut_chest() {
            return self.open_door(to, events);
        }
        // What a shop's glass case holds is asked about (`goods.rs`).
        if def.case
            && (level.objects_at(to).first()).is_some_and(|s| self.asking_price(to, s).is_some())
        {
            return self.barter(Some(to), events);
        }
        if !self.may_step_on(self.state.player, def) {
            let what = Phrase::id(format!("terrain:{}", def.id));
            return self.refuse(Msg::new(msg::levels::WAY_BLOCKED).role("what", what));
        }
        // Deep water, from the shore: seen first, and only for a swimmer (`swim.rs`).
        if def.swim
            && let Some(spent) = self.at_the_shore(from, to)
        {
            return spent;
        }
        // Someone there: the player attacks them if they are hostile (by their stance toward the
        // player, which the player knows from what they are), else swaps places with them
        // unless they will not make way. Only what the player sees of them is said.
        // What they take for a chest is a mimic (`mimic.rs`): their hand on it finds it out.
        if let Some(spent) = self.touch_chest(to, events) {
            return spent;
        }
        let level = self.state.current();
        if let Some(other) = self.state.actor_at(level.id(), to) {
            let target = other.id;
            let seen = self.perception.sees_actors_at(to);
            let player = self.state.player;
            // A target dummy is struck too (`dummy.rs`).
            if self.may_strike(player, target) || self.dummy(target).is_some() {
                return self.strike_at(target, events);
            }
            // One that swims may take the swimmer's place in the water (`swim.rs`).
            let water = self.swimming() && !self.has_trait(target, Trait::Aquatic);
            // Walking into a keeper who trades with them opens the barter (`barter.rs`).
            if seen && self.trades_with(target) {
                return self.barter(None, events);
            }
            let refusal = (self.refusal(target)).or(water.then_some(Refusal::Water));
            if let Some(why) = refusal {
                match self.wriggle(target, why, to) {
                    Wriggled::No => {
                        return self.refuse(self.in_the_way(target, why, seen));
                    }
                    Wriggled::Stuck(spent) => return spent,
                    Wriggled::Past => {}
                }
            }
        }
        if self.refused_overloaded() {
            return Spent::Nothing;
        }
        // A step is a walk, a stroke in deep water a swim, climbing out onto ice a climb
        // (`ice.rs::after_tread`): the hardest counts (`hunger.rs`).
        let activity = if self.swimming() {
            Activity::Swim
        } else {
            Activity::Walk
        };
        self.exert(activity);
        // A step that starts in deep water is a stroke, and may make no headway (`swim.rs`).
        if let Some(price) = self.swim_stroke(events) {
            return Spent::Turn(price);
        }
        let price = self.carry_out(self.state.player, Plan::Step(dir), events);
        self.state.last_step = Some(dir);
        // On the map, they go on from the surface held below (`walk_map.rs`), and what walks after
        // them walks too.
        if self.state.current().kind() == LevelKind::Overworld {
            self.let_walk_go();
            self.pursuers_journey(to, price);
        }
        Spent::Turn(price)
    }

    /// What a level is called in messages; a dungeon branch goes by the branch's name (lexicon
    /// words, `place_word::dungeon`, `level_name`).
    pub(super) fn place_name(&self, id: &str) -> Arg {
        if let Some((branch, _)) = self.content.branch_level(id) {
            return place_word::dungeon(&branch.id).into();
        }
        self.level_name(id)
    }

    /// What level `id` is called, as its name is said (`Content::level_name_arg`); a level made
    /// with no name in the data (a local area) by its own, else its id.
    pub(super) fn level_name(&self, id: &str) -> Arg {
        if let Some(name) = self.content.level_name_arg(id) {
            return name;
        }
        match self.state.levels.get(id) {
            Some(level) => level.name().clone(),
            None => Phrase::literal(id).into(),
        }
    }

    /// Goes up from the surface to cell `pos` of the campaign's map `to`, the quick leave
    /// (`quick_leave.rs`): like taking stairs.
    pub(super) fn leave_to_map(
        &mut self,
        (to, pos): (String, Pos),
        events: &mut Vec<Event>,
    ) -> Spent {
        let from = self.state.current_level.clone();
        if let Err(err) = self.travel(&to, Some(pos)) {
            return self.refuse(Msg::new(msg::levels::CANNOT_LEAVE).role("error", Arg::text(err.to_string())) /* lang: error */);
        }
        events.push(Event::LevelChanged { from, to });
        let place = self.level_name(&self.state.current_level);
        self.say(Msg::new(msg::levels::RETURN_TO).role("place", place));
        self.took(true, ActionKind::Stairs)
    }

    /// `>` on an overworld cell that is not a location: comes down onto the walk in its square
    /// (`walk_map.rs`), arriving on the side the player walked onto the cell from (stepping east,
    /// on its west side), or nearest its middle if they did not walk there.
    pub(super) fn enter_local_area(&mut self, events: &mut Vec<Event>) -> bool {
        let at = self.player_pos();
        if !self.walks(at) {
            self.say(msg::levels::NOTHING_TO_EXPLORE);
            return false;
        }
        let Some(&terrain) = self.state.current().terrain.get(at) else {
            return false;
        };
        if self.refused_overloaded() {
            return false;
        }
        let what = Phrase::id(format!("terrain:{}", self.content.terrain(terrain).id));
        let what = Msg::new(msg::levels::EXPLORE).role("what", what);
        self.descend_onto_walk((at, false), what, events)
    }

    /// Whether the player stands on a portal.
    pub(super) fn on_portal(&self) -> bool {
        let terrain = self.state.current().terrain[self.player_pos()];
        self.content.terrain(terrain).portal
    }

    pub(in crate::world) fn take_stairs(
        &mut self,
        dir: StairsDir,
        events: &mut Vec<Event>,
    ) -> bool {
        let here = self.player_pos();
        let link = self
            .state
            .current()
            .stairs_at(here)
            .filter(|s| s.dir == dir)
            .cloned();
        let kind = self.state.current().kind();
        let Some(link) = link else {
            if kind == LevelKind::Overworld && dir == StairsDir::Down {
                return self.enter_local_area(events);
            }
            if dir == StairsDir::Up
                && let Some(done) = self.quick_leave(events)
            {
                return done;
            }
            self.say(match dir {
                StairsDir::Down => msg::levels::NO_WAY_DOWN,
                StairsDir::Up => msg::levels::NO_WAY_UP,
            });
            return false;
        };
        let Some(to) = link.to.map(String::from) else {
            self.say(msg::levels::STAIRS_LEAD_NOWHERE);
            return false;
        };
        if self.refused_overloaded() {
            return false;
        }
        // A hand-made level placed on the surface is its square there (`walk_map.rs`), as a
        // steading is: `>` on its map cell comes down onto the walk; a way up from below comes out
        // on its stairs.
        let place = (link.name.clone()).unwrap_or_else(|| self.level_name(&to));
        let square = match kind {
            LevelKind::Overworld if to == local_area_id(here) => Some(here),
            LevelKind::Overworld => (self.placed_in_world(&to))
                .filter(|(on, _)| on == SURFACE)
                .map(|(_, lies)| Pos::new(lies.chunk().x, lies.chunk().y)),
            _ => None,
        };
        if let Some(at) = square {
            let what = Msg::new(msg::levels::ENTER_PLACE).role("place", place);
            return self.descend_onto_walk((at, true), what, events);
        }
        let portal = self.on_portal();
        let from = self.state.current_level.clone();
        let left = self.place_at(here).to_owned();
        // Those beside the player and after them come too (`stair_followers.rs`).
        let followers = self.stair_followers();
        // Before the travel, which arrives by the place this reveals.
        let found = self.reveal_way_out(&left, &to);
        // Out from under the map, right above; elsewhere the travel's own rule.
        let (to, above) = match self.out_of_the_deep(&to) {
            true => (SURFACE.to_owned(), Some(here)),
            false => (to, None),
        };
        if let Err(err) = self.travel(&to, above) {
            self.say(Msg::new(msg::levels::STAIRS_BLOCKED).role("error", Arg::text(err.to_string())) /* lang: error */);
            return false;
        }
        events.push(Event::LevelChanged {
            from,
            to: self.state.current_level.clone(),
        });
        let arrived = self.state.current().kind();
        let id = match (kind, arrived, dir) {
            (LevelKind::Overworld, _, _) => msg::levels::ENTER_PLACE,
            (_, LevelKind::Overworld, _) => msg::levels::CLIMB_OUT_TO,
            _ if portal => msg::levels::STEP_THROUGH_TO,
            (_, _, StairsDir::Down) => msg::levels::DESCEND_TO,
            (_, _, StairsDir::Up) => msg::levels::CLIMB_TO,
        };
        self.say(Msg::new(id).role("place", place));
        if let Some(place) = found {
            self.say(Msg::new(msg::levels::MARK_FOUND).role("place", place));
        }
        self.followers_arrive(&followers, &left, (!portal).then_some(dir));
        // A lure quest's creature that followed the player home is bound (`lure.rs`).
        self.lure_home(events);
        // A quarrel's wizard met for the first time offers their side (`quarrel.rs`).
        self.quarrel_arrives(events);
        true
    }

    /// Floor `id`, just left, is forgotten, map and all, by a player whose talents have them forget
    /// (`SensesMods::forgets_floors`; Forgetful draught). Floors only, under the ground or roofed
    /// over: never the land.
    fn floor_slips(&mut self, id: &str) {
        let player = self.state.player();
        let forgets = player.talent_mods(&self.content).senses.forgets_floors;
        if let Some(level) = self.state.levels.get_mut(id)
            && forgets
            && id != SURFACE
            && level.kind() == LevelKind::Dungeon
        {
            level.forget_all();
        }
    }

    /// Moves the player to place `to` (generating it on the first visit; one stamped in a world is
    /// where it lies there), arriving at `at` if given, else on the stairs that lead back, else at
    /// its start, else on its first staircase (never a world-sized level's), and does everything
    /// an arrival brings: the level left freezes and is stored, allies come along, quests,
    /// spawner, gates, and lures take note, and its lines are said.
    pub(in crate::world) fn travel(&mut self, to: &str, at: Option<Pos>) -> Result<(), WorldError> {
        let from = self.state.current_level.clone();
        let old = self.player_pos();
        // The place the player leaves: on a world the stairs back lead to it, not to the level.
        let back = self.place_at(old).to_owned();
        let placed = self.placed_in_world(to);
        let mut thawed = Vec::new();
        if let Some((on, lies)) = &placed {
            // In a floor of several chunks, the one the stairs stand in.
            let over = world_depth(&from).is_some() && lies.cells.contains(old);
            let first = if over { old } else { lies.chunk().origin() };
            thawed = self.anchor_arrival(on, first);
        }
        let (to, at) = match &placed {
            Some((on, lies)) => (
                on.as_str(),
                at.or_else(|| self.placed_arrival(to, (&back, old), (on, lies))),
            ),
            None => (to, at),
        };
        // A level not yet made is made only once it is sure to have somewhere to arrive (a
        // staircase, maybe a revealed hidden location's, or a start): a failed travel is a
        // pure refusal, nothing made and nothing drawn.
        let content = self.content.clone();
        if let Some(unmade) = self.unmade(&content, to, Some(&from))? {
            // Its terrain decides (`commit.rs`): the contents are drawn only once it is committed.
            let template = unmade.template();
            let revealed = |id: &String| self.state.revealed.contains(id);
            let somewhere = at.is_some()
                || template.player_start.is_some()
                || !template.stairs.is_empty()
                || template.hidden.values().any(|h| revealed(&h.id));
            if !somewhere {
                return Err(WorldError::NoPlayerStart(to.to_string()));
            }
            self.commit(unmade);
        }
        let target = &self.state.levels[to];
        let arrival = at
            .or_else(|| {
                (target.stairs())
                    .find(|s| s.to.as_deref() == Some(back.as_str()))
                    .map(|s| s.pos)
            })
            .or(target.start)
            .or_else(|| {
                // A world's first would be whichever is made: no place to arrive.
                target.terrain.dense()?;
                target.stairs().next().map(|s| s.pos)
            })
            .ok_or_else(|| WorldError::NoPlayerStart(to.to_string()))?;
        // What walks after the player leaves this level by the way they do (`pursuer.rs`).
        self.pursuers_cross(old, arrival);
        // On a world-sized level the arrival anchors it, its focus thawed and its 5 × 5 made
        // (`anchor.rs`, `world/turn/freeze.rs`).
        thawed.extend(self.anchor_arrival(to, arrival));
        let arrival = self.free_cell_near(to, arrival);
        // The player's marks end as they leave (`mark.rs`).
        self.marks_left();
        let player = self.state.player;
        self.state.actors.set_level(player, to);
        self.state.actors.set_pos(player, arrival);
        self.state.current_level = to.to_string();
        // Its ice, snow, and leaves are of the moment before anyone steps there.
        self.update_ice();
        self.shop_step(None, arrival);
        // Fire across the lines of the chunks that thawed, now the level is the player's.
        self.fire_across(&thawed);
        self.state.last_step = None;
        // The gates of the marks of the run struck elsewhere open (`seal.rs`).
        self.open_struck_gates();
        self.let_go(player, None);
        // The place the player arrives in: the level's, or on a chunked one the arrival's
        // chunk's (`place.rs`).
        let place = self.place_at(arrival).to_owned();
        let before = self.before_entrance(&place);
        if !before {
            self.reach(&place);
        }
        // Floors the player was not on stay frozen: what comes, comes from now on.
        self.arrive_spawner(to, arrival);
        // The player's allies beside them come along, and the retinue steps out (`ally.rs`).
        self.follow_along(&from, to, old, arrival);
        // A world-sized level left freezes where it was in focus (`world/turn/freeze.rs`), and
        // is stored whole (`evict.rs`, §5.2's z rule); the surface left for the map, or for a
        // storey above it, is held, loaded, until the player goes on from there (`walk_map.rs`).
        let above = world_depth(to).is_some_and(|z| z < 0);
        if from != to {
            self.freeze_focus(&from);
            let map = self.state.current().kind() == LevelKind::Overworld;
            if from == SURFACE && (above || map) {
                self.state.walk_left = Some(old);
            } else {
                self.store_left(&from);
            }
            self.floor_slips(&from);
        }
        if above {
            self.hold_land(arrival);
        } else if to == SURFACE {
            self.state.walk_left = None;
        } else if from != SURFACE {
            self.let_walk_go();
        }
        // An escort brought home completes its quest (`escort.rs`).
        self.escorts_home();
        // A lure quest's creature waits on its level, formed anew if it was killed (`lure.rs`).
        self.lure_places(&place);
        // A quarrel's wizards fight for their feud while hostile, on a level just made too.
        self.sync_wizards();
        // Those whose season it is, and nobody else, are there (`season.rs`).
        self.keep_seasons(None);
        // Sounds remembered on the level left say nothing about this one.
        self.state.recent_sounds.clear();
        if !before {
            self.arrival_lines(&place, true);
        }
        // An entrance is found by the sight of it ([`World::find_mouths`]).
        if world_depth(to).is_some() && !self.content.is_entrance(&place) {
            self.mark_way_into(&place);
        }
        Ok(())
    }

    /// Moves the player to level `to` as [`World::travel`] does, with no stairs, no time, and
    /// no word: the benches' way to fill a run with visited levels (`cargo xtask bench-turns`,
    /// its `long` row), never an action of the rules.
    #[doc(hidden)]
    pub fn dev_travel(&mut self, to: &str) -> Result<(), WorldError> {
        self.travel(to, None)?;
        self.perceive(&mut Vec::new());
        Ok(())
    }

    /// Level `id` as it is now, generating it on the first visit (entered from `from`).
    pub(in crate::world) fn visit(
        &mut self,
        id: &str,
        from: Option<&str>,
    ) -> Result<&LevelState, WorldError> {
        let content = self.content.clone();
        if let Some(unmade) = self.unmade(&content, id, from)? {
            self.commit(unmade);
        }
        Ok(&self.state.levels[id])
    }

    /// Level `id` before it is committed on the first visit, `from` the level it is entered
    /// from: hand-made, or its generated terrain; `None` once it is made. Changes nothing
    /// ([`unmade_level`] draws from the level's own streams only), so a caller may refuse after
    /// it.
    fn unmade<'c>(
        &self,
        content: &'c Content,
        id: &str,
        from: Option<&str>,
    ) -> Result<Option<Unmade<'c>>, WorldError> {
        if self.state.levels.contains_key(id) {
            return Ok(None);
        }
        // A Pit's first floor climbs out to its mouth, however it is reached (`pit.rs`).
        let out = self.state.pit_way_out(&self.content, id);
        let from = out.as_deref().or(from);
        let mut shape = self.as_now(id, |visit| Shape::of(content, id, visit));
        if let Some(level) = self.state.pit_player_level(content, id) {
            shape.player_level = level;
        }
        let place = (
            self.state.campaign.as_str(),
            self.state.level_seed(content, id),
        );
        unmade_level(content, place, id, (from, shape)).map(Some)
    }

    /// `p` if no actor stands there, else the nearest walkable unoccupied cell (ring search).
    pub(in crate::world) fn free_cell_near(&self, level_id: &str, p: Pos) -> Pos {
        if self.state.actor_at(level_id, p).is_none() {
            return p;
        }
        let level = &self.state.levels[level_id];
        let reach = level.focus_reach() - 1;
        self.free_cell_within(level_id, p, reach, |_| true)
            .unwrap_or(p)
    }

    /// The nearest walkable unoccupied cell around `p` that `allowed` lets in, from one cell
    /// away out to `reach` (ring search, in row order), and one could walk to from `p`
    /// ([`walk_from`]: never behind a wall, as inside a sealed room beside the stairs); `None` if
    /// there is none. A neighbour is a step away, so the walk is flooded only once the search goes
    /// past the first ring.
    pub(in crate::world) fn free_cell_within(
        &self,
        level_id: &str,
        p: Pos,
        reach: i32,
        allowed: impl Fn(Pos) -> bool,
    ) -> Option<Pos> {
        let level = &self.state.levels[level_id];
        // Never a cell of a frozen chunk: what is put there by a rule is put in focus (§5.2).
        let free = |q: Pos| {
            level.in_focus(q)
                && level.is_walkable(&self.content, q)
                && self.state.actor_at(level_id, q).is_none()
                && allowed(q)
        };
        let mut flood = None;
        for r in 1..=reach {
            let walk =
                (r > 1).then(|| &*flood.get_or_insert_with(|| walk_from(level, &self.content, p)));
            for dy in -r..=r {
                for dx in -r..=r {
                    let q = Pos::new(p.x + dx, p.y + dy);
                    let walked = walk.is_none_or(|w| w.get(q) == Some(&true));
                    if q.chebyshev(p) == r && walked && free(q) {
                        return Some(q);
                    }
                }
            }
        }
        None
    }

    /// Actor `id` crosses to level `to`, onto `pos`; what it heard stays behind,
    /// and one that stood frozen arrives thawed.
    /// The one way an actor changes level but the player (`World::follow_along`,
    /// `World::followers_arrive`, `World::bring_party`); each says what else it keeps of its mind.
    pub(in crate::world) fn cross_to(&mut self, id: ActorId, to: &str, pos: Pos) {
        let now = self.state.time;
        if let Some(from) = self.state.actors.set_level(id, to)
            && let Some(was) = self.state.actors.set_pos(id, pos)
            && let Some(a) = self.state.actors.get_mut(&id)
        {
            // One that stood frozen (a companion left in a chunk out of focus) arrives thawed,
            // moved on by its own gap (`world/turn/freeze.rs`, §7.4).
            if let Some(since) = a.frozen_at.take() {
                a.shift(now.since(since));
            }
            // A vault's monster pool stands outside its level's cap; on another level it counts.
            a.heard.clear();
            if let Some(s) = (self.state.levels.get_mut(from.as_str()))
                .and_then(|l| l.record_at_mut(was).spawner.as_mut())
            {
                s.outside.remove(&id);
            }
        }
    }
}

/// The first time the player is inside a special room: marks it
/// entered and returns what they are told; from then on they know it (look mode names it).
pub(in crate::world) fn enter_room(state: &mut WorldState, content: &Content) -> Option<Msg> {
    let here = state.player().pos;
    let room = state
        .current_mut()
        .rooms_mut()
        .iter_mut()
        .find(|r| r.contains(here))?;
    if room.entered {
        return None;
    }
    room.entered = true;
    room.glimpsed = true;
    let effect = content.room_effect(room.effect);
    Some(crate::content::data_line::said(
        crate::content::data_line::room_effect(effect, "enter"),
    ))
}

/// The template of level `id`: a hand-made level, or one generated from the run seed: a level of
/// a dungeon branch (`entered_from` is where the up staircase of a branch's first level leads)
/// or a local area of the overworld, its loot rolled with the player's finder as they first come
/// (Treasure hunter, Hoard sense).
pub(in crate::world) fn level_template<'a>(
    content: &'a Content,
    (campaign, seed): (&str, u64),
    id: &str,
    (entered_from, visit): (Option<&str>, &crate::mapgen::Visit),
) -> Result<Cow<'a, LevelTemplate>, WorldError> {
    let shape = Shape::of(content, id, visit);
    Ok(
        match unmade_level(content, (campaign, seed), id, (entered_from, shape))? {
            Unmade::Made(template) => Cow::Borrowed(template),
            Unmade::Terrain(terrain) => {
                Cow::Owned(crate::mapgen::contents(content, *terrain, visit))
            }
        },
    )
}

/// Level `id` before it is committed ([`Unmade`]): a hand-made level, or the terrain of one
/// generated from the run seed with `shape` ([`crate::mapgen::terrain`]).
pub(in crate::world) fn unmade_level<'a>(
    content: &'a Content,
    (campaign, seed): (&str, u64),
    id: &str,
    (entered_from, shape): (Option<&str>, Shape),
) -> Result<Unmade<'a>, WorldError> {
    if let Some(template) = content.level(id) {
        return Ok(Unmade::Made(template));
    }
    if !content.has_level(campaign, id) {
        return Err(WorldError::UnknownLevel(id.to_string()));
    }
    crate::mapgen::terrain(content, (campaign, seed), id, entered_from, shape)
        .map(|terrain| Unmade::Terrain(Box::new(terrain)))
        .map_err(|e| WorldError::Generation(id.to_string(), e.to_string()))
}

/// Creates the runtime state for a level and spawns its creatures, each with its type's stats,
/// carrying, wearing, and wielding what the level gives it; its shops are kept by the keepers
/// spawned at their posts. The food lying there and carried is made now (it rots from now on).
pub(in crate::world) fn instantiate_level(
    state: &mut WorldState,
    content: &Content,
    lights: &mut LightCache,
    template: &LevelTemplate,
) {
    let id = template.id.as_str();
    let size = (template.terrain.width(), template.terrain.height());
    let level = made_place(state, content, template, &Placement::alone(size));
    state.insert_level(level);
    // The hidden locations revealed before the level was made.
    super::reveal::apply_revealed(state, content, lights, id);
    // Under the open sky its water has frozen and thawed with the weather of the last weeks.
    state.pre_roll_ice(content, lights, id);
    make_creatures(state, content, (id, template), Pos::new(0, 0));
    // An escort a quest has waiting here (`escort_waits.rs`).
    crate::world::people::escort_waits::place_waiting(state, content);
    // An aristocrat's own servant, in the town that keeps them (`stipend.rs`).
    crate::world::classes::stipend::place_servant(state, content, id);
    // What a forgotten floor dropped, if this is where it turns up (`forgotten.rs`).
    super::forgotten::place_lost(state, content, id);
}

/// The runtime state of the level `template` makes, not yet in the run: its things (its food
/// made now, its wands' rungs drawn), its shops kept by the keepers to be made next
/// ([`make_creatures`], the next actor ids in its creatures' order), its spawner, its statues
/// named, and the dead laid in it, its map lying as `lies` says (a hand-made one's in its chunk
/// of a world).
pub(in crate::world) fn made_place(
    state: &mut WorldState,
    content: &Content,
    template: &LevelTemplate,
    lies: &Placement,
) -> LevelState {
    let id = template.id.as_str();
    let seed = state.level_seed(content, id);
    // A unique of the drop pool its loot holds is found: it comes no more (`drop_pool.rs`).
    let held = (template.chests.values()).flat_map(|c| c.holds.iter());
    let carried = (template.creatures.iter()).flat_map(|c| c.carry.iter());
    let laid = template
        .objects
        .values()
        .flatten()
        .chain(held)
        .chain(carried);
    state.note_dropped(content, laid);
    let mut level = LevelState::from_template(template, content, (&state.campaign, state.time));
    crate::rot::made_at(level.objects.values_mut().flatten(), content, state.time);
    // The wands lying there and in its chests that have no rung yet (a level file's, a
    // vault's) draw theirs now, from the level's objects stream, pile by pile in cell order.
    let mut rng = crate::rng::Rng::objects(seed, id);
    let held = level.chests.values_mut().flat_map(|c| c.holds.iter_mut());
    for stack in level.objects.values_mut().flatten().chain(held) {
        stack.draw_wand_rung(content, &mut rng);
    }
    // What the chests hold is made now too.
    let held = level.chests.values_mut().flat_map(|c| c.holds.iter_mut());
    crate::rot::made_at(held, content, state.time);
    let first = state.next_actor_id;
    for plan in &template.shops {
        let spawned = (template.creatures.iter()).position(|c| c.pos == plan.post);
        if let Some(k) = spawned {
            let keeper = ActorId(first + u32::try_from(k).unwrap_or(u32::MAX));
            let shop = Shop::from_plan(plan, keeper);
            shop.mark_goods(&mut level);
            level.shops.push(shop);
        }
    }
    // A level with a danger rule keeps what comes to it.
    if let Some((_, _, spawning)) = content.spawning(id) {
        let walkable = Spawner::count(content, level.terrain.iter().map(|(_, t)| t));
        let spawner = Spawner::new(seed, id, state.time, spawning.every, walkable);
        level.record_at_mut(Pos::new(0, 0)).spawner = Some(Box::new(spawner));
    }
    // Counted before its statues are named: their names draw from the seed the count gives.
    state.endless.made(content, id);
    let seed = state.level_seed(content, id);
    name_statues(&mut level, &state.graveyard, (id, seed));
    bury(&mut level, &state.graveyard, content, (id, lies));
    level
}

/// Makes the creatures `template` places onto level `on` (in the run), each moved by `by` (on a
/// world, its chunk's origin; else none), in the template's order; one placed outside the cap
/// counts on no spawner (`spawn.rs`).
pub(in crate::world) fn make_creatures(
    state: &mut WorldState,
    content: &Content,
    (on, template): (&str, &LevelTemplate),
    by: Pos,
) {
    for spawn in &template.creatures {
        let at = Pos::new(spawn.pos.x + by.x, spawn.pos.y + by.y);
        let made = match by == Pos::new(0, 0) {
            true => make_creature(state, content, on, spawn),
            false => {
                let moved = CreatureSpawn {
                    pos: at,
                    ..spawn.clone()
                };
                make_creature(state, content, on, &moved)
            }
        };
        if template.outside_cap.contains(&spawn.pos)
            && let Some(spawner) =
                (state.levels.get_mut(on)).and_then(|l| l.record_at_mut(at).spawner.as_mut())
        {
            spawner.outside.insert(made);
        }
    }
}

/// Makes the creature `spawn` places on level `id` (it must exist): one of its type, with the
/// type's stats, carrying, wearing, and wielding what the spawn gives it, its food made now; a unique type is remembered as met.
pub(in crate::world) fn make_creature(
    state: &mut WorldState,
    content: &Content,
    id: &str,
    spawn: &CreatureSpawn,
) -> ActorId {
    // A named character is one actor a run: its placers ask first (`stipend.rs`,
    // `escort_waits.rs`), and a level places its own once; a second is a bug, never a choice.
    if let Some(npc) = spawn.npc.as_deref().filter(|n| !content.is_voice(n))
        && let Some(there) = state.actors.named(npc)
    {
        panic!(
            "npc `{npc}` is actor {} already: a named character is one actor a run",
            there.id
        );
    }
    let actor_id = ActorId(state.next_actor_id);
    state.next_actor_id += 1;
    // Its key for keyed draws: where and when it was made (`rng.rs`, "Actor keys").
    let level = Ident::new(id);
    let key = (state.draws).actor_key(state.seed, state.time.seconds(), level, spawn.pos);
    let def = content.creature(spawn.creature);
    // A unique type comes once a run, however it came.
    if def.unique {
        state.progress.uniques.insert(def.id.clone());
    }
    // Its gear is of the place it comes to (`LevelState::record_at`).
    let item_level = (state.levels.get(id)).map_or(1, |l| l.record_at(spawn.pos).item_level);
    let text = key.to_string();
    let (carry, equipment) = placed_gear(
        content,
        (&state.campaign, state.seed),
        item_level,
        &text,
        spawn,
    );
    // An animated thing is made of its body or its pieces.
    let mut rng = crate::animated::stream(state.seed, &text);
    let (mut carry, equipment) =
        crate::animated::kit(content, &mut rng, spawn.creature, (carry, equipment));
    // Its food is fresh from now; a wand in a fixed kit draws its rung now (one rolled with its
    // gear has one already).
    crate::rot::made_at(&mut carry, content, state.time);
    let mut wands = crate::rng::Rng::objects(state.seed, &format!("actor/{key}"));
    for stack in &mut carry {
        stack.draw_wand_rung(content, &mut wands);
    }
    let weapon_skills = crate::animated::weapon_skills(content, spawn.creature, &carry, &equipment)
        .unwrap_or_else(|| def.weapon_skills.clone());
    // Its court and grade, each one draw on its own stream of the actor's key.
    let faction_override = (spawn.faction).or_else(|| {
        crate::world::creatures::court::join(content, state.seed, &text, spawn.creature)
    });
    let grade = crate::grade::draw(content, state.seed, &text, spawn);
    let mut actor = Actor {
        id: actor_id,
        key,
        level,
        pos: spawn.pos,
        patrol: Patrol::new(&spawn.route),
        ..Actor::born(
            content,
            spawn.creature,
            (carry, equipment),
            weapon_skills,
            grade,
        )
    };
    let npc = spawn.npc.as_deref().map(Ident::new);
    if faction_override.is_some() || spawn.alignment.is_some() || npc.is_some() {
        let mut rare = actor.rare_mut();
        rare.faction_override = faction_override;
        rare.alignment_override = spawn.alignment;
        rare.npc = npc;
    }
    crate::world::people::keeper::keep_pace(&mut actor, content, state.highest_level());
    // A teeming den's sleeper (`den.rs`).
    if let Some(asleep) = content.sleep_status().filter(|_| spawn.asleep) {
        actor
            .edit(content)
            .effects
            .add(asleep, content.status(asleep), 1, None);
    }
    // The statuses its legend places it with (a test world's buffed and hexed kobolds).
    for &(status, degrees) in &spawn.status {
        actor
            .edit(content)
            .effects
            .add(status, content.status(status), degrees, None);
    }
    // What its kind always has (`aura.rs`): Fire-cloaked, a devil's barbs.
    crate::world::creatures::aura::wear_innate(&mut actor, content);
    // A mimic is placed disguised as a chest (`mimic.rs`).
    if let Some(disguise) = content.disguise_status().filter(|_| def.mimic) {
        actor
            .edit(content)
            .effects
            .add(disguise, content.status(disguise), 1, None);
    }
    state.actors.insert(actor_id, actor);
    actor_id
}

impl Actor {
    /// A creature of type `kind` as every one is made, whole and risen to its type's level,
    /// carrying and wearing `gear`. Who and where it is (`id`, `key`, `level`, `pos`) its maker
    /// says ([`make_creature`]); the wiki's tables read one that is nowhere.
    pub fn born(
        content: &Content,
        kind: CreatureId,
        (carry, equipment): (Vec<Stack>, Equipment),
        weapon_skills: WeaponSkills,
        grade: i8,
    ) -> Actor {
        let def = content.creature(kind);
        let mut actor = Actor {
            id: ActorId(0),
            key: crate::world::PLAYER_KEY.into(),
            kind: ActorKind::Creature,
            level: Ident::new(""),
            pos: Pos::new(0, 0),
            patrol: None,
            energy: 0,
            heard: Vec::new(),
            mind: Default::default(),
            noticed: Default::default(),
            waited: false,
            hp: 0,
            regen: 0,
            mana: 0,
            mana_regen: 0,
            weapon_skills,
            // What its type or its calling starts it with; from here on they are its own.
            spells: spell_value::learned(def.spells.iter().copied()),
            stance: CombatStance::Neutral,
            frozen_at: None,
            // The rare fields a level gives (`world/turn/actor_rare.rs`) its maker sets: none for
            // most creatures, which hold no block.
            rare: None,
            inputs: crate::world::Locked::new(crate::world::Inputs {
                creature: kind,
                inventory: crate::inventory::Inventory::new(carry, equipment, content),
                stats: def.stats,
                hp_base: def.base_hp,
                mana_base: def.base_mana,
                skills: def.skills.clone(),
                effects: Default::default(),
                people: content.people_of(kind),
                own_level: content.born_level(def),
                grade,
            }),
            derived: Default::default(),
        };
        actor.rederive(content);
        // Its calling's levels, risen as anyone rises.
        actor.grow_to(content, def.level);
        // The templates it is made of, held as a player holds theirs.
        for &template in def.layered.iter().flat_map(|l| &l.templates) {
            let template = content.talents().get(template);
            actor.hold_for_life(content, template, None);
        }
        actor.hp = actor.max_hp();
        actor.mana = actor.max_mana();
        actor
    }
}

/// What creature `spawn`, placed as the actor keyed `key`, carries and of that wears and wields:
/// its fixed kit (or the gear its generated level rolled), or else its type's gear, rolled now
/// from `gear/<actor key>` at `item_level`, the place's.
fn placed_gear(
    content: &Content,
    (campaign, seed): (&str, u64),
    item_level: u8,
    key: &str,
    spawn: &CreatureSpawn,
) -> (Vec<Stack>, Equipment) {
    if !spawn.rolls_gear {
        return (spawn.carry.clone(), spawn.equipment.clone());
    }
    let mut rng = crate::rng::Rng::gear(seed, key);
    let mut condition = crate::gear::condition::stream(seed, key);
    let pack = crate::gear::equip(
        content,
        &mut rng,
        &mut condition,
        (spawn.creature, item_level, campaign),
    );
    (pack.items, pack.equipment)
}

/// The cells of `level` one walks to from `from` (always included) in 8-way steps through its ways
/// as `mapgen::connect::Ways` counts them, a shut seal gate a wall (a locked door kicks open and a secret
/// one is searched for), within the level's margin ([`LevelState::margin`], `world/turn/focus.rs`: the
/// whole of a dense level, so a flood never reads a frozen chunk). Flooded afresh each time: the
/// level changes between arrivals (a breach broken, a door found).
pub(in crate::world) fn walk_from(
    level: &LevelState,
    content: &Content,
    from: Pos,
) -> Window<bool> {
    let bound = level.margin();
    let passable = |p: Pos| {
        (level.terrain.get(p)).is_some_and(|t| content.terrain(*t).is_way())
            || level.secrets.contains_key(&p)
    };
    let mut seen = level.marks(bound);
    if !bound.contains(from) {
        return seen;
    }
    seen[from] = true;
    let mut next = vec![from];
    while let Some(p) = next.pop() {
        for dir in Dir::ALL {
            let q = p.step(dir);
            if bound.contains(q) && !seen[q] && passable(q) {
                seen[q] = true;
                next.push(q);
            }
        }
    }
    seen
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::ContentFiles;
    use std::sync::Arc;

    /// A travel to a level with no way in (no stairs, no start) is refused and changes nothing:
    /// the level is not made, and no stream has drawn.
    #[test]
    fn a_failed_travel_changes_nothing() {
        let mut files = ContentFiles::builtin();
        files.insert(
            "levels/test_from.toml",
            "name = \"From\"\nmap = '''\n...\n.@.\n...\n'''\n\
             [legend]\n\"@\" = { terrain = \"floor\", spawn = \"player\" }\n",
        );
        files.insert(
            "levels/test_nowhere.toml",
            "name = \"Nowhere\"\nmap = '''\n...\n...\n...\n'''\n",
        );
        files.insert(
            "scenarios/test_from.toml",
            "name = \"T\"\nstart_level = \"test_from\"\n",
        );
        let content = Arc::new(Content::load(&files).expect("fixture content is valid"));
        let mut w = World::new(content, "test_from", None).expect("world");
        let before = w.state_hash();
        let refused = w.travel("test_nowhere", None);
        assert!(
            matches!(refused, Err(WorldError::NoPlayerStart(_))),
            "{refused:?}"
        );
        assert!(!w.state.levels.contains_key("test_nowhere"));
        assert_eq!(w.state_hash(), before);
    }
}
