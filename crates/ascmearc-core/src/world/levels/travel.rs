//! Movement and travel: the player's step ([`crate::action::Action::Move`]),
//! stairs and the ways between levels ([`crate::action::Action::Descend`], `Ascend`), the edge
//! of a local area, arriving on a level (generated on the first visit) and spawning what lives
//! there, special rooms entered, and terrain changing under the light. `world/mod.rs` has only
//! the dispatch lines.

use super::commit::Unmade;
use super::enter::Entry;
use super::wriggle::Wriggled;
use crate::action::{AttackKind, Event};
use crate::burden;
use crate::content::{
    ActionKind, Activity, CombatStance, Content, CreatureSpawn, LevelKind, LevelTemplate, SURFACE,
    StairsDir, TerrainId, place_word,
};
use crate::equipment::Equipment;
use crate::geom::{Dir, Pos};
use crate::grid::Window;
use crate::ident::Ident;
use crate::lang::{Arg, Msg, Phrase};
use crate::mapgen::Shape;
use crate::msg;
use crate::object::Stack;
use crate::world::creatures::spawn::Spawner;
use crate::world::people::talk::Refusal;
use crate::world::{
    Actor, ActorId, ActorKind, LevelState, Patrol, Shop, Spent, World, WorldError, WorldState,
};
use std::borrow::Cow;

impl World {
    /// Whether the player can move under their load; if not, says so.
    pub(in crate::world) fn can_move(&mut self) -> bool {
        let movable = self.load_of(self.state.player).penalty().can_move();
        if !movable {
            self.say(burden::MOVE_REFUSED);
        }
        movable
    }

    /// Whether the player can step onto `to` under their load as it would be there: a heavy
    /// hall halves the limit, so one may be unable to go in, yet always able to step out. If not,
    /// says so.
    fn can_step_to(&mut self, to: Pos) -> bool {
        let player = &self.state.actors[&self.state.player];
        let there = self.state.load_at(&self.content, player, to).penalty();
        if there.can_move() {
            return true;
        }
        match self.load_of(self.state.player).penalty().can_move() {
            true => self.say(burden::HEAVY_REFUSED),
            false => self.say(burden::MOVE_REFUSED),
        }
        false
    }

    /// Changes terrain on the current level and invalidates light masks it may affect. A lock
    /// stays only on a closed door or a shut chest, a door's trap goes with the door (kicked in), and a secret
    /// door is gone with the wall it looked like.
    pub(in crate::world) fn set_terrain(&mut self, p: Pos, terrain: TerrainId) {
        // A frozen chunk of a world is not changed (`docs/design/continuous-world.md` §5.4,
        // `world/turn/freeze.rs`): a burst, a blast, a douse, a web, or a creature at the line
        // leaves the frozen side as it was.
        if !self.state.current().in_focus(p) {
            return;
        }
        let def = self.content.terrain(terrain);
        // A lock stays on a closed door or a shut chest.
        let (closed_door, door) = (def.is_closed_door() || def.is_shut_chest(), def.is_door());
        let closed_only = def.is_closed_door();
        let was_door = self.state.current().is_door(&self.content, p);
        let was_chest = self.state.current().is_shut_chest(&self.content, p);
        self.reshaped += 1;
        let level = self.state.current_mut();
        // The ground under a feature or a door stays through every change (`crate::ground`).
        if let Some(&old) = level.terrain.get(p) {
            let ground = (&mut level.ground, level.record.floor);
            crate::ground::keep(&self.content, ground, p, (old, terrain));
        }
        level.put_terrain(&self.content, p, terrain);
        if !closed_door {
            level.locks.remove(&p);
        }
        // A wedge holds only a closed door.
        if !closed_only {
            level.wedged.remove(&p);
        }
        // A trap on a door is part of it: it opens and shuts with the
        // door, and is gone when the door is.
        if was_door && !door {
            level.traps.remove(&p);
        }
        // A chest's trap goes with its lid, opened or broken, and is forgotten with it.
        if was_chest && !def.is_shut_chest() {
            level.traps.remove(&p);
            level.trap_memory.remove(&p);
        }
        // A secret door is the wall it looks like until it is found: whatever becomes of that
        // wall (dug through, blasted, found), the secret is gone.
        level.secrets.remove(&p);
        // So is a hollow wall the player found (a sealed room's breach) once it is broken.
        level.hollows.remove(&p);
        // A statue that is no more spills what it held (`statue.rs`).
        self.statue_gone(p);
        let level = self.state.current_mut();
        self.lights.terrain_changed(level, &self.content, p);
    }

    /// The player strikes at `target`, which they `seen` or not, in melee, moving against it.
    fn strike_at(&mut self, target: ActorId, seen: bool, events: &mut Vec<Event>) -> Spent {
        let player = self.state.player;
        let me = self.state.player();
        let melee = me.attack_skills(&self.content, AttackKind::Melee, None);
        let with = me.blow_item(&self.content);
        // Priced as the attack begins (every attack is), before the blows and the exertion,
        // which may burn enough to leave the player hungrier.
        let price = self.attack_price(player, ActionKind::Melee, with, melee);
        self.strike_at_unseen(target);
        // Holy wrath's swing strikes every hostile beside, from the one attacked (`holy_wrath.rs`).
        match self.wrath_around(target) {
            Some(around) => {
                let (here, there) = (self.player_pos(), self.state.actors[&target].pos);
                let from = Dir::from_delta(there.x - here.x, there.y - here.y).unwrap_or(Dir::N);
                self.strike_around(around, from, 0, events);
            }
            None => {
                self.player_attacks(target, seen, events);
            }
        }
        self.exert(crate::content::Activity::Fight);
        Spent::Turn(price)
    }

    pub(in crate::world) fn player_moves(&mut self, dir: Dir, events: &mut Vec<Event>) -> Spent {
        let from = self.player_pos();
        let mut to = from.step(dir);
        // A seal gate or seal-stone (`seal.rs`).
        if let Some(spent) = self.bump_seal((from, to), events) {
            return spent;
        }
        let level = self.state.current();
        let Some(&terrain) = level.terrain.get(to) else {
            self.say(msg::levels::CANNOT_GO_THAT_WAY);
            return Spent::Nothing;
        };
        let def = self.content.terrain(terrain);
        // A hostile incorporeal creature the player sees inside solid terrain there
        // (`incorporeal.rs`): they strike at it. Unseen, the terrain is in the way as ever.
        if !def.walkable
            && let Some(other) = self.state.actor_at(&level.record.id, to)
            && self.perception.sees_actors_at(to)
            && self.may_strike(self.state.player, other.id)
        {
            return self.strike_at(other.id, true, events);
        }
        if def.is_closed_door() || def.is_shut_chest() {
            return self.open_door(to, events);
        }
        if !def.walkable && !def.swim && !self.walks_on(self.state.player, def) {
            // An anvil, untrained in its Metalcraft, says what it needs (`temper.rs`).
            if let Some(text) = self.anvil_needs(terrain) {
                self.say(text);
                return Spent::Nothing;
            }
            let what = Phrase::id(format!("terrain:{}", def.id));
            self.say(Msg::new(msg::levels::WAY_BLOCKED).role("what", what));
            return Spent::Nothing;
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
        if let Some(spent) = self.touch(to, events) {
            return spent;
        }
        let level = self.state.current();
        let mut swap = None;
        if let Some(other) = self.state.actor_at(&level.record.id, to) {
            let target = other.id;
            let seen = self.perception.sees_actors_at(to);
            let player = self.state.player;
            // A target dummy is struck too (`dummy.rs`).
            if self.may_strike(player, target) || self.dummy(target).is_some() {
                return self.strike_at(target, seen, events);
            }
            // One that swims may take the swimmer's place in the water (`swim.rs`).
            let water = self.swimming() && !self.swims(target);
            let refusal = (self.refusal(target)).or(water.then_some(Refusal::Water));
            if let Some(why) = refusal {
                match self.wriggle(target, why, to, seen) {
                    Wriggled::No => {
                        self.refused(target, why, seen);
                        return Spent::Nothing;
                    }
                    Wriggled::Stuck(spent) => return spent,
                    Wriggled::Past => {}
                }
            }
            swap = Some((target, seen));
        } else if let Some(price) = self.meets_glass(to) {
            // An image in a hall of mirrors (`mirrors.rs`).
            return Spent::Turn(price);
        }
        if !self.can_step_to(to) {
            return Spent::Nothing;
        }
        // A step is a walk, a stroke in deep water a swim, climbing out onto ice a climb
        // (`hunger.rs`): the hardest counts.
        let activity = if self.swimming() {
            Activity::Swim
        } else {
            Activity::Walk
        };
        self.exert(activity);
        // A step that starts in deep water is a stroke, and may make no headway (`swim.rs`).
        if let Some(price) = self.stroke_fails(events) {
            return Spent::Turn(price);
        }
        // Out of a shop's door owing anything: the keeper turns the player back, a step the other
        // way, or none at all if the shop floor is full; whoever stood in the door stays there.
        // Turned back, the player did not choose the cell they step onto: no sidestepping a
        // trap there (`sidestep.rs`).
        let mut willing = true;
        if let Some(back) = self.turned_back(from, to) {
            to = back;
            swap = None;
            willing = false;
        }
        let player = self.state.player;
        let fleeing = self.flees(player, to);
        // Stepping away from beside a hostile opportunist, they are struck as they turn to go
        // (`free_blow.rs`), and may not live to take the step.
        if !self.step_away(player, to, events) {
            return Spent::Turn(self.step_price_at(player, to, fleeing));
        }
        // Ice there may give way (then it is a step into the water); climbing out onto it from
        // the water takes longer.
        let footing = self.tread(player, from, to);
        if footing == (super::ice::Footing::Held { climb: true }) {
            self.exert(Activity::Climb);
        }
        let step = self.step_price_at(player, to, fleeing);
        // Slip away: a step out of reach, cheaper.
        let step = self.slipped(player, to, step) + self.tread_price(player, footing);
        let overworld = self.state.current().record.kind == LevelKind::Overworld;
        self.state.overworld_step = overworld.then_some(dir);
        if to == from {
            // Turned back with nowhere to go: the step's time, spent at the door.
            return Spent::Turn(step);
        }
        // A step on the map goes on from the surface held below (`walk_map.rs`).
        if overworld {
            self.let_walk_go();
        }
        // Everything a step onto a cell does (`enter.rs`).
        let entry = Entry {
            from,
            to,
            footing,
            fleeing,
            noise: 100,
            price: step,
            willing,
            swap,
        };
        let climb = self.enter_cell(entry, events);
        // Stepping up beside a hostile that braces or shoots point-blank (weapon abilities,
        // `weapon_ability.rs`), they are met as they come, as a creature is (`free_blow.rs`).
        if self.state.death.is_none() {
            self.step_up(player, from, events);
        }
        // Who is met on the way is rolled once the step's time has passed (`encounter.rs`).
        if overworld {
            self.encounter_step(step);
        }
        Spent::Turn(step + climb)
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
            Some(level) => Arg::from(level.record.name),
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
            self.say(Msg::new(msg::levels::CANNOT_LEAVE).role("error", Arg::text(err.to_string())) /* lang: error */);
            return Spent::Nothing;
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
        if !self.can_move() {
            return false;
        }
        let what = Phrase::id(format!("terrain:{}", self.content.terrain(terrain).id));
        let what = Msg::new(msg::levels::EXPLORE).role("what", what);
        self.descend_onto_walk(at, what, events)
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
        let kind = self.state.current().record.kind;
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
        if !self.can_move() {
            return false;
        }
        // A hand-made level placed on the surface is its square there (`walk_map.rs`): `>` on
        // its map cell comes down onto the walk; a way up from below comes out on its stairs.
        let placed = self.placed_on_walk(&to);
        let place = (link.name.clone()).unwrap_or_else(|| self.level_name(&to));
        if let Some(c) = placed
            && kind == LevelKind::Overworld
        {
            let what = Msg::new(msg::levels::ENTER_PLACE).role("place", place);
            return self.descend_onto_walk(Pos::new(c.x, c.y), what, events);
        }
        let from = self.state.current_level.clone();
        // Those beside the player and after them come too (`stair_followers.rs`).
        let followers = self.stair_followers();
        let found = self.reveal_way_out(&from, &to);
        let (dest, at, thawed) = match placed {
            Some(c) => {
                let thawed = self.anchor_arrival(SURFACE, c.origin());
                (SURFACE.to_owned(), self.placed_arrival(&to, &from), thawed)
            }
            None => (to.clone(), None, Vec::new()),
        };
        if let Err(err) = self.travel(&dest, at) {
            self.say(Msg::new(msg::levels::STAIRS_BLOCKED).role("error", Arg::text(err.to_string())) /* lang: error */);
            return false;
        }
        self.fire_across(&thawed);
        events.push(Event::LevelChanged {
            from: from.clone(),
            to: dest,
        });
        let arrived = self.state.current().record.kind;
        let id = match (kind, arrived, dir) {
            (LevelKind::Overworld, _, _) => msg::levels::ENTER_PLACE,
            (_, LevelKind::Overworld, _) => msg::levels::CLIMB_OUT_TO,
            (_, _, StairsDir::Down) => msg::levels::DESCEND_TO,
            (_, _, StairsDir::Up) => msg::levels::CLIMB_TO,
        };
        self.say(Msg::new(id).role("place", place));
        if let Some(place) = found {
            self.say(Msg::new(msg::levels::MARK_FOUND).role("place", place));
        }
        self.followers_arrive(&followers, &from, dir);
        // A lure quest's creature that followed the player home is bound (`lure.rs`).
        self.lure_home(events);
        // A quarrel's wizard met for the first time offers their side (`quarrel.rs`).
        self.quarrel_arrives(events);
        true
    }

    /// Moves the player to level `to` (generating it on the first visit), arriving at `at` if
    /// given, else on the stairs that lead back, else at the level's start, else on its first
    /// staircase.
    pub(in crate::world) fn travel(&mut self, to: &str, at: Option<Pos>) -> Result<(), WorldError> {
        let from = self.state.current_level.clone();
        let old = self.player_pos();
        let new = !self.state.levels.contains_key(to) && self.state.endless.pays(&self.content, to);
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
        // Left from the surface, the stairs back lead to the place the player stood in there (a
        // hand-made level stamped in its square: a tower's clearing, `walk_map.rs`).
        let back = match self.state.levels.get(&from) {
            Some(level) if from != to && level.terrain.dense().is_none() => {
                level.record_at(old).id.to_string()
            }
            _ => from.clone(),
        };
        let target = &self.state.levels[to];
        // A world's stairs are on the records of the chunks stamped with them (`stamp.rs`).
        let records = std::iter::once(&target.record).chain(target.chunks.values());
        let arrival = at
            .or_else(|| {
                (records.flat_map(|r| r.stairs.iter()))
                    .find(|s| s.to.as_deref() == Some(back.as_str()))
                    .map(|s| s.pos)
            })
            .or(target.start)
            .or_else(|| target.record.stairs.first().map(|s| s.pos))
            .ok_or_else(|| WorldError::NoPlayerStart(to.to_string()))?;
        // On a world-sized level the arrival anchors it, its focus thawed and its 5 × 5 made
        // (`anchor.rs`, `world/turn/freeze.rs`).
        let thawed = self.anchor_arrival(to, arrival);
        let arrival = self.free_cell_near(to, arrival);
        // The player's marks end as they leave (`mark.rs`).
        self.marks_left();
        let player = self.state.player;
        self.state.actors.set_level(player, to);
        self.state.actors.set_pos(player, arrival);
        self.state.current_level = to.to_string();
        // Fire across the lines of the chunks that thawed, now the level is the player's.
        self.fire_across(&thawed);
        self.state.overworld_step = None;
        // The gates of the marks of the run struck elsewhere open (`seal.rs`).
        self.open_struck_gates();
        self.let_go(player, None);
        // The place the player arrives in: the level's, or on a chunked one the arrival's
        // chunk's (`place.rs`).
        let place = self.place_at(arrival).to_owned();
        self.reach(&place);
        if new {
            self.discover_level(&place);
        }
        // Floors the player was not on stay frozen: what comes, comes from now on.
        self.arrive_spawner(to, arrival);
        // The player's allies beside them come along, and the retinue steps out (`ally.rs`).
        self.follow_along(&from, to, old, arrival);
        // A world-sized level left freezes where it was in focus (`world/turn/freeze.rs`), and
        // is stored whole (`evict.rs`, §5.2's z rule); the surface left for the map is held,
        // loaded, until the player goes on from there (`walk_map.rs`).
        if from != to {
            self.freeze_focus(&from);
            if from == SURFACE && self.state.current().record.kind == LevelKind::Overworld {
                self.state.walk_left = Some(old);
            } else {
                self.store_left(&from);
            }
        }
        if to == SURFACE {
            self.state.walk_left = None;
        } else if from != SURFACE {
            self.let_walk_go();
        }
        // An escort brought home completes its quest (`escort.rs`).
        self.escorts_home();
        // A lure quest's creature waits on its level, formed anew if it was killed (`lure.rs`).
        self.lure_places(to);
        // A quarrel's wizards fight for their feud while hostile, on a level just made too.
        self.sync_wizards();
        // Sounds remembered on the level left say nothing about this one.
        self.state.recent_sounds.clear();
        self.arrival_line(&place);
        if let Some(line) = crate::world::fixtures::rooms::pervade_line(&self.state, &self.content)
        {
            self.say(line);
        }
        for line in crate::world::fixtures::treasury::arrive_lines(&self.state, &self.content) {
            self.say(line);
        }
        let _ = self.settle_in();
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
        let shape = self.as_now(id, |visit| Shape::of(content, id, visit));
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
    /// away out to `reach` (ring search, in row order), and one could walk to from `p` ([`walk_from`],
    /// #2644: never behind a wall, as inside a sealed room beside the stairs); `None` if there is
    /// none. A neighbour is a step away, so
    /// the walk is flooded only once the search goes past the first ring.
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
            let walk = (r > 1).then(|| {
                &*flood.get_or_insert_with(|| {
                    walk_from(level, &self.content, p)
                })
            });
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

    /// Actor `id` crosses to level `to` with the player, onto `pos`; what it heard stays behind.
    /// The one way an actor changes level but the player (`World::follow_along`,
    /// `World::followers_arrive`); each says what else it keeps of its mind.
    pub(in crate::world) fn cross_to(&mut self, id: ActorId, to: &str, pos: Pos) {
        let now = self.state.time;
        if let Some(from) = self.state.actors.set_level(id, to)
            && self.state.actors.set_pos(id, pos).is_some()
            && let Some(a) = self.state.actors.get_mut(&id)
        {
            // One that stood frozen (a companion left in a chunk out of focus) arrives thawed,
            // moved on by its own gap (`world/turn/freeze.rs`, §7.4).
            if let Some(since) = a.frozen_at.take() {
                a.shift(now.since(since));
            }
            // A vault's monster pool stands outside its level's cap; on another level it counts.
            a.heard.clear();
            if let Some(s) =
                (self.state.levels.get_mut(from.as_str())).and_then(|l| l.record.spawner.as_mut())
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
    let room = room.clone();
    Some(crate::world::fixtures::shrine::enter_line(
        &room,
        state.player(),
        content,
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
    template: &LevelTemplate,
) {
    let id = template.id.as_str();
    let level = made_level(state, content, template);
    state.insert_level(level);
    state.endless.made(content, id);
    crate::world::fixtures::graveyard::name_statues(state, content, id);
    crate::world::fixtures::graves::bury(state, content, id);
    // The hidden locations revealed before the level was made.
    super::reveal::apply_revealed(state, content, id);
    // Under the open sky its water has frozen and thawed with the weather of the last weeks.
    state.pre_roll_ice(content, id);
    make_creatures(state, content, (id, template), Pos::new(0, 0));
    // An escort a quest has waiting here (`escort_waits.rs`).
    crate::world::people::escort_waits::place_waiting(state, content, id);
    // An aristocrat's own servant, in the town that keeps them (`stipend.rs`).
    crate::world::classes::stipend::place_servant(state, content, id);
    // What a forgotten floor dropped, if this is where it turns up (`forgotten.rs`).
    super::forgotten::place_lost(state, content, id);
}

/// The runtime state of the level `template` makes, not yet in the run: its things (its food
/// made now, its wands' rungs drawn), its shops kept by the keepers to be made next
/// ([`make_creatures`], the next actor ids in its creatures' order), and its spawner.
pub(in crate::world) fn made_level(
    state: &mut WorldState,
    content: &Content,
    template: &LevelTemplate,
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
            let shop = Shop::from_plan(plan, keeper, &template.terrain, content);
            level.shops.push(shop);
        }
    }
    // A level with a danger rule keeps what comes to it.
    if let Some((_, _, spawning)) = content.spawning(id) {
        let walkable = Spawner::count(content, level.terrain.iter().map(|(_, t)| t));
        let spawner = Spawner::new(seed, id, state.time, spawning.every, walkable);
        level.record.spawner = Some(Box::new(spawner));
    }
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
    // A named character is one actor a run (#3254): its placers ask first (`stipend.rs`,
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
    let place = (state.levels.get(id)).map_or(id, |l| l.record_at(spawn.pos).id.as_str());
    let text = key.to_string();
    let (carry, equipment) =
        placed_gear(content, (&state.campaign, state.seed), place, &text, spawn);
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
        kind: ActorKind::Creature,
        level,
        pos: spawn.pos,
        patrol: Patrol::new(&spawn.route),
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
        spells: Default::default(),
        stance: CombatStance::Neutral,
        frozen_at: None,
        // The rare fields a level gives (`world/turn/actor_rare.rs`), set below: none for
        // most creatures, which hold no block.
        rare: None,
        inputs: crate::world::Locked::new(crate::world::Inputs {
            creature: spawn.creature,
            inventory: crate::inventory::Inventory::new(carry, equipment, content),
            stats: def.stats,
            hp_base: def.base_hp,
            mana_base: def.base_mana,
            skills: def.skills.clone(),
            effects: Default::default(),
            grade,
        }),
        derived: Default::default(),
    };
    actor.rederive(content);
    let npc = spawn.npc.as_deref().map(Ident::new);
    if faction_override.is_some() || spawn.alignment.is_some() || npc.is_some() {
        let mut rare = actor.rare_mut();
        rare.faction_override = faction_override;
        rare.alignment_override = spawn.alignment;
        rare.npc = npc;
    }
    actor.hp = actor.max_hp();
    actor.mana = actor.max_mana();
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
    if let Some(disguise) = content.disguise_status().filter(|_| def.mimic.is_some()) {
        actor
            .edit(content)
            .effects
            .add(disguise, content.status(disguise), 1, None);
    }
    state.actors.insert(actor_id, actor);
    actor_id
}

/// What creature `spawn`, placed in place `level` (a level's or a chunk's record) as the actor
/// keyed `key`, carries and of that wears and wields: its fixed kit (or the gear its generated
/// level rolled), or else its type's gear, rolled now from `gear/<actor key>` at the place's item
/// level.
fn placed_gear(
    content: &Content,
    (campaign, seed): (&str, u64),
    level: &str,
    key: &str,
    spawn: &CreatureSpawn,
) -> (Vec<Stack>, Equipment) {
    if !spawn.rolls_gear {
        return (spawn.carry.clone(), spawn.equipment.clone());
    }
    let mut rng = crate::rng::Rng::gear(seed, key);
    let mut condition = crate::gear::condition::stream(seed, key);
    let item_level = content.item_level(level);
    let pack = crate::gear::equip(
        content,
        &mut rng,
        &mut condition,
        (spawn.creature, item_level, campaign),
    );
    (pack.items, pack.equipment)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::ContentFiles;
    use std::sync::Arc;

    /// A travel to a level with no way in (no stairs, no start) is refused and changes nothing:
    /// the level is not made, and no stream has drawn (#1598).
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

/// The cells of `level` one walks to from `from` (always included) in 8-way steps through walkable
/// cells and every door (closed, locked, or still secret: a locked door kicks open and a secret one
/// is searched for), within the level's margin ([`LevelState::margin`], `world/turn/focus.rs`: the
/// whole of a dense level, so a flood never reads a frozen chunk). Flooded afresh each time: the
/// level changes between arrivals (a breach broken, a door found).
pub(in crate::world) fn walk_from(level: &LevelState, content: &Content, from: Pos) -> Window<bool> {
    let bound = level.margin();
    let passable = |p: Pos| {
        level.is_walkable(content, p) || level.is_door(content, p) || level.secrets.contains_key(&p)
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
