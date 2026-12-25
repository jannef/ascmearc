//! Doors in the world ([`crate::door`]): opening (and unlocking), closing, and
//! kicking.
//!
//! - **Opening** a closed door swings it open (`open_door`, a noise). A locked one opens only
//!   to an actor carrying a key that fits ([`crate::world::Actor::key_for`]): it is unlocked (the lock
//!   is gone) and opened in one action, which costs `unlock` plus `open_door`. Without one the
//!   player is told "The door is locked." and no time passes; a creature that opens doors treats
//!   it as a wall.
//! - **Kicking** (`kick`): at a closed door (locked or not), a banging noise on the door and one
//!   draw of the gameplay stream: with a chance of the kicker's Strength score in the door's
//!   sturdiness it breaks ("The door crashes open!", [`World::break_door`]: the door is gone,
//!   its cell the ground it stood on, its `pieces` lying there, its lock gone), else "WHAMM!". At a creature, an unarmed blow ([`World::player_kicks`]; it draws on unarmed
//!   fighting). At anything else it is refused and takes no time:
//!   "You kick at empty space." where one could walk, else "Kicking the stone wall would only
//!   hurt your foot."
//! - **Trapped doors**: a trap on a door goes off
//!   ([`World::spring_trap`]) at whoever opens the door (unlocking it too: [`World::swing_open`],
//!   the player and creatures alike) or kicks it, as it swings open or as the kick lands, before
//!   the door breaks; walking through the doorway never sets it off. A door kicked in takes its
//!   trap with it ([`World::set_terrain`]).

use crate::action::{Breach, Event};
use crate::content::Effect as ItemEffect;
use crate::content::{ActionKind, ObjectId, Role};
use crate::door::kick_breaks;
use crate::geom::{Dir, Pos};
use crate::lang::{Msg, Phrase};
use crate::msg;
use crate::noise::Act;
use crate::object::add_to_pile;
use crate::rng::draw;
use crate::skills::{Effect, Use};
use crate::stats::Stat;
use crate::world::{ActorId, AttackSkills, Spent, World};

impl World {
    /// The closed door at `p` breaks, whatever broke it (a kick, a creature's at a wedge, a
    /// force blast): it is gone, its cell the ground it stood on (`LevelState::ground_at`, else
    /// the open door's own default), and its `pieces` of stock lie there, a count drawn by the
    /// cell (`door/pieces/x,y`). Its lock, trap, and wedge go with it (`set_terrain`). Pushes
    /// `Event::DoorBroken`.
    pub(in crate::world) fn break_door(&mut self, p: Pos, events: &mut Vec<Event>) {
        let content = self.content.clone();
        let level = self.state.current();
        let Some(&door) = level.terrain.get(p) else {
            return;
        };
        let ground = level.ground_at(&content, p);
        let Some(ground) = ground.or_else(|| content.default_ground(door)) else {
            return;
        };
        self.set_terrain(p, ground);
        events.push(Event::DoorBroken { pos: p, door });
        let Some(pieces) = content.terrain(door).pieces else {
            return;
        };
        let count = pieces
            .count
            .roll(&mut draw!(self, "door/pieces/{},{}", p.x, p.y));
        let stack = u32::try_from(count)
            .ok()
            .filter(|n| *n > 0)
            .and_then(|n| crate::piece::make(&content, pieces.material, n));
        if let Some(stack) = stack {
            let level = self.state.current_mut();
            add_to_pile(level.objects.entry(p).or_default(), &[stack], &content);
        }
    }

    /// The player opens the door at `p`; a locked one only with a key that fits, which unlocks
    /// it first. Returns what it cost.
    pub(in crate::world) fn open_door(&mut self, p: Pos, events: &mut Vec<Event>) -> Spent {
        // What they take for a chest is a mimic (`mimic.rs`).
        if let Some(spent) = self.touch_chest(p, events) {
            return spent;
        }
        let terrain = self.state.current().terrain.get(p).copied();
        let def = terrain.map(|t| self.content.terrain(t));
        match def {
            Some(def) if def.is_closed_door() => {}
            // A shut chest opens as a door does.
            Some(def) if def.is_shut_chest() => return self.open_chest(p, events),
            Some(def) if def.is_open_door() => return self.refuse(msg::doors::ALREADY_OPEN),
            _ => return self.refuse(msg::doors::NOTHING_TO_OPEN),
        }
        let wedged = self.state.current().wedged.contains_key(&p);
        let Some((price, key)) = self.unlock_and_open(self.state.player, p, events) else {
            let keys = self.state.player().keys(&self.content);
            if let Some(lock) = self.state.current_mut().locks.get_mut(&p) {
                lock.tried = Some(keys);
            }
            return self.refuse(msg::doors::LOCKED);
        };
        self.say(match key {
            Some(key) => {
                let key = Phrase::id(format!("object:{}", self.content.object(key).id));
                Msg::new(msg::doors::UNLOCK).role("what", key.owned_by(self.you()))
            }
            None if wedged => msg::doors::UNWEDGE.into(),
            None => msg::doors::OPEN.into(),
        });
        Spent::Turn(price)
    }

    /// Actor `id` opens the closed door at `p`, unlocking it first with a key of its own that fits
    /// if it is locked; returns the energy price and that key, or `None`, nothing done, without
    /// one.
    pub(in crate::world) fn unlock_and_open(
        &mut self,
        id: ActorId,
        p: Pos,
        events: &mut Vec<Event>,
    ) -> Option<(i64, Option<ObjectId>)> {
        let mut price = self.price_of(id, ActionKind::OpenDoor);
        let mut key = None;
        if let Some(lock) = self.state.current().locks.get(&p) {
            key = Some(self.state.actors.get(&id)?.key_for(&self.content, lock)?);
            price += self.price_of(id, ActionKind::Unlock);
            self.state.current_mut().locks.remove(&p);
        }
        self.swing_open(id, p, events);
        Some((price, key))
    }

    /// Actor `id` swings the closed door at `p` open (unlocked by now): its noise, the terrain
    /// it opens to, and the event; then a trap on the door goes off at them. No pit lies on a
    /// door (content refuses one), so opening it costs no more than it did.
    pub(in crate::world) fn swing_open(&mut self, id: ActorId, p: Pos, events: &mut Vec<Event>) {
        let terrain = self.state.current().terrain[p];
        let opened = (self.content.terrain(terrain).opens_to).expect("closed doors have opens_to");
        self.make_noise(id, Act::OpenDoor(p));
        self.set_terrain(p, opened);
        events.push(Event::DoorOpened { pos: p });
        self.spring_trap(p, id, events);
    }

    /// The player closes the open door at `p`, unless someone or something is in the doorway.
    /// Returns whether they did.
    pub(in crate::world) fn close_door(&mut self, p: Pos, events: &mut Vec<Event>) -> bool {
        let terrain = self.state.current().terrain.get(p).copied();
        let def = terrain.map(|t| self.content.terrain(t));
        match def {
            Some(def) if def.is_open_door() => {
                let closed = def.closes_to.expect("open doors have closes_to");
                if self.state.actor_at(&self.state.current_level, p).is_some()
                    || !self.state.current().objects_at(p).is_empty()
                {
                    self.say(msg::doors::IN_THE_WAY);
                    return false;
                }
                self.make_noise(self.state.player, Act::CloseDoor(p));
                self.set_terrain(p, closed);
                events.push(Event::DoorClosed { pos: p });
                self.say(msg::doors::CLOSE);
                true
            }
            Some(def) if def.is_closed_door() => {
                self.say(msg::doors::ALREADY_CLOSED);
                false
            }
            _ => {
                self.say(msg::doors::NOTHING_TO_CLOSE);
                false
            }
        }
    }

    /// The player kicks in `dir`: whoever stands there (an unarmed blow), else a closed door
    /// there (it may break). Kicking at anything else is refused and takes no time.
    pub(in crate::world) fn kick(&mut self, dir: Dir, events: &mut Vec<Event>) -> Spent {
        let at = self.player_pos().step(dir);
        // What they take for a chest is a mimic (`mimic.rs`).
        if let Some(spent) = self.touch_chest(at, events) {
            return spent;
        }
        // A kick is a fight, at a creature or a door (`hunger.rs`); one refused takes no time.
        self.exert(crate::content::Activity::Fight);
        let player = self.state.player;
        let level = self.state.current();
        if let Some(other) = self.state.actor_at(level.id(), at) {
            let target = other.id;
            let seen = self.perception.sees_actors_at(at);
            let unarmed = self.content.weapon_skills().of_role(Role::Unarmed);
            let skills = AttackSkills::only(unarmed);
            let price = self.attack_price(player, ActionKind::Kick, None, skills);
            self.player_kicks(target, dir, seen, events);
            return Spent::Turn(price);
        }
        let def = level.terrain.get(at).map(|t| self.content.terrain(*t));
        match def {
            Some(def) if def.is_closed_door() => Spent::Turn(self.kick_door(player, at, events)),
            Some(def) if def.is_shut_chest() => self.kick_chest(at, events),
            Some(def) if def.statue.is_some() => self.kick_statue(at, events),
            Some(def) if def.case => {
                let price = self.price_of(player, ActionKind::Kick);
                let what = Phrase::id(format!("terrain:{}", def.id));
                self.make_noise(player, Act::Kick(at));
                self.say(Msg::new(msg::doors::CASE_SHATTERS).role("what", what));
                self.break_wall(at, Breach::Kicked, events);
                Spent::Turn(price)
            }
            Some(def) if !def.walkable => {
                let what = Phrase::id(format!("terrain:{}", def.id));
                self.refuse(Msg::new(msg::doors::KICK_HURTS).role("what", what))
            }
            _ => self.refuse(msg::doors::KICK_EMPTY),
        }
    }

    /// The Strength actor `id`'s kick is rolled against, a door's or a chest's: its effective
    /// Strength, its athletics, its talents' (Mighty kick, Lockbreaker), and what it wears
    /// (Hobnailed): as if stronger.
    pub(in crate::world) fn kick_force(&self, id: ActorId) -> u8 {
        let me = &self.state.actors[&id];
        let strength = me.effective_stats().score(Stat::Strength);
        let athletics = me.skill_effect(&self.content, Effect::Kick);
        let mighty =
            me.talent_mods(&self.content).delving.door_kick + me.mods().get(ItemEffect::DoorKick);
        u8::try_from((i32::from(strength) + athletics + mighty).max(0)).unwrap_or(u8::MAX)
    }

    /// Actor `id` kicks the closed door at `p`: a banging noise, and with a chance of its
    /// [`World::kick_force`] in the door's sturdiness and its wedge's points it breaks for good
    /// (one draw of the gameplay stream; a door that cannot break draws nothing). A trap on the
    /// door goes off at them as the kick lands, before the door gives way. The player's trains
    /// their athletics and is told of; a creature's is heard. Kicking a door is no attack:
    /// neither the combat stance nor attack speed changes its price, which it returns.
    pub(in crate::world) fn kick_door(
        &mut self,
        id: ActorId,
        p: Pos,
        events: &mut Vec<Event>,
    ) -> i64 {
        let price = self.price_of(id, ActionKind::Kick);
        let kicked_in = (self.content.terrain(self.state.current().terrain[p])).kicked_in;
        let (force, wedge) = (self.kick_force(id), self.wedge_at(p));
        let broken = kicked_in.is_some_and(|sturdiness| {
            let mut rng = draw!(self, "door/kick/{},{}", p.x, p.y);
            kick_breaks(force, sturdiness.saturating_add(wedge), &mut rng)
        });
        let mine = id == self.state.player;
        if mine && self.trains(Use::Kick) {
            self.train(Use::Kick);
        }
        self.make_noise(id, Act::Kick(p));
        self.spring_trap(p, id, events);
        // Sindertread's kick sets it alight: it burns rather than breaks
        // (`world/levels/firewalk.rs`).
        let caught = broken && self.kick_alight(id, p);
        let breaks = broken && !caught;
        if breaks {
            self.break_door(p, events);
        } else {
            events.push(Event::DoorKicked { pos: p });
        }
        if mine {
            if caught {
                self.say(msg::uniques::DOOR_CATCHES);
            }
            self.say(match breaks {
                true => msg::doors::CRASHES_OPEN,
                false => msg::doors::WHAMM,
            });
        }
        price
    }
}
