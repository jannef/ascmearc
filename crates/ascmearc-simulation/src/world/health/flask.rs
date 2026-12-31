//! Flasks (the potions wave 2 design §3, §5): a potion thrown
//! shatters where it comes down, and a flask (a potion with `[object.throw]`,
//! [`crate::content::Flask`]) casts its spell there, as a scroll casts one where it is read.
//!
//! **The throw** ([`World::throw_flask`], from [`World::throw_at`]): any
//! potion may be thrown, a flask as far as its `range`, any other as far as an improvised
//! weapon, each plus the thrower's `throw_range` talents and items' range. Refused and priced as
//! every throw is, one taken from the stack (never kept:
//! it broke), "You throw the fizzy pink potion." by the name the player knows, the throw's noise
//! where the thrower stands. It trains nothing and draws nothing of its own: no to-hit roll.
//!
//! **Where it breaks** ([`World::shatter_flask`]): by a burst spell's aim rule
//! ([`World::burst_center`]): the first creature on the line from the thrower through the cell
//! aimed at, else the last cell before something solid, else that cell. It flies there as an
//! [`Event::Missile`] (cut by perception to what the player sees, as any missile) and nothing
//! lands: its shattering is heard there (the flask's `noise`, a crash of glass by default; a
//! potion without a `throw` table as loud), and a flask's spell is cast there.
//!
//! **The splash** is the spell the flask names, cast by the thrower (its blows, kills, and zone
//! are theirs) from where it breaks, as any spell goes off ([`World::spell_goes_off`]), at the
//! flask's rung of each ladder and nobody's stats or hooks ([`Cast::by_flask`], `Pay::Flask`: no
//! school marks, no triggers): always a burst, one of no radius for a spell without one, which
//! falls on whoever stands where it broke.
//! A death of the player by their own flask is [`Cause::Flask`].
//!
//! **What the player learns**: a flask whose breaking cell they see is said ("A sweet mist puffs
//! from the shards.", its `words`) and its type learned ("It was a sleeping draught."); one they
//! do not see is only heard ("You hear a crash of glass."; creatures hear it by the hearing
//! rules), and nothing is learned. A potion without a `throw` table spills where it lands,
//! uselessly: "The potion shatters; the draught soaks away." where seen, and nothing is learned.
//!
//! **A healing potion** (one whose drink heals, [`Draught::Heal`]) is no flask, but does to the one
//! it breaks on what it does drunk ([`World::healing_draught`]): friend or foe healed, an undead
//! seared, which alone is an attack. Seen to work, its type is learned. On an empty cell it spills.

use super::object_phrase;
use crate::action::{AttackKind, Event, MissileEnd};
use crate::content::{Draught, ObjectId, TrapNoise};
use crate::geom::Pos;
use crate::lang::{Arg, Msg};
use crate::msg;
use crate::noise::{Act, SHATTER_NOISE, SoundKind};
use crate::world::magic::cast::Cast;
use crate::world::{ActorId, Cause, World};

impl World {
    /// Actor `by` throws a potion of kind `object`, one of its stack `item` if it carries it, at
    /// cell `at` as far as `range` cells (module docs): told, heard, and shattered.
    pub(in crate::world) fn throw_flask(
        &mut self,
        by: ActorId,
        (item, object, range): (Option<usize>, ObjectId, i32),
        at: Pos,
        events: &mut Vec<Event>,
    ) {
        let me = &self.state.actors[&by];
        let (from, creature) = (me.pos, me.creature);
        if by == self.state.player {
            let title = item.map(|i| self.lore().title_phrase(&me.inventory[i].single()));
            if let Some(title) = title {
                self.say(Msg::new(msg::health::THROW_FLASK).role("what", title));
            }
        } else if self.sees_doer(by, from) {
            let line = Msg::new(msg::combat::THROWS_FLASK)
                .role("actor", self.end_of(by, true).phrase())
                .role(
                    "verb",
                    self.content.throw_verb(self.content.creature(creature)),
                );
            self.say(line);
        }
        self.spend_one(by, item);
        self.make_noise(by, Act::Attack(AttackKind::Thrown));
        self.shatter_flask(by, object, (from, at, range), events);
    }

    /// A potion of kind `object`, thrown by `by` from `from` at `at` as far as `range` cells,
    /// flies and shatters (module docs): where it breaks it is heard, and a flask's splash is
    /// cast there. What the player sees is said and learned.
    pub(in crate::world) fn shatter_flask(
        &mut self,
        by: ActorId,
        object: ObjectId,
        (from, at, range): (Pos, Pos, i32),
        events: &mut Vec<Event>,
    ) {
        let content = self.content.clone();
        let center = self.burst_center(from, at, range);
        let steps = from.chebyshev(center).max(0) as usize;
        let path: Vec<Pos> = if center == from {
            Vec::new()
        } else {
            from.ray(at)
                .take(steps)
                .take_while(|&p| p != center)
                .chain([center])
                .collect()
        };
        let level = *self.state.current().id();
        let struck = (self.state.actor_at(&level, center)).is_some_and(|a| a.id != by);
        events.push(Event::Missile {
            object,
            from: Some(from),
            path,
            end: if struck {
                MissileEnd::Struck
            } else {
                MissileEnd::Fell
            },
        });
        let def = content.object(object);
        let noise = (def.flask.as_ref()).map_or(
            TrapNoise {
                sound: SoundKind::Shatter,
                loudness: SHATTER_NOISE,
            },
            |f| f.noise,
        );
        self.sound_at(Some(noise), center);
        let seen = self.perception.is_visible(center);
        // What the player makes in their own action is spent before they hear it (`run_turn`):
        // their own flask breaking unseen is told here.
        if !seen && by == self.state.player {
            self.say(msg::health::CRASH_OF_GLASS);
        }
        let Some(flask) = &def.flask else {
            let struck = self.state.actor_at(&level, center).map(|a| a.id);
            let heals = match def.drink.as_ref().map(|d| &d.does) {
                Some(Draught::Heal { dice, cures }) => struck.map(|id| (id, (dice, &cures[..]))),
                _ => None,
            };
            if seen {
                self.say(match heals {
                    Some(_) => msg::health::POTION_BREAKS,
                    None => msg::health::POTION_SHATTERS,
                });
            }
            if let Some((id, draught)) = heals {
                let own = id == self.state.player;
                let who = self.seen_phrase(&self.state.actors[&id]).filter(|_| !own);
                if self.healing_draught((by, id), who, draught, events) || own {
                    self.learn_broken(object);
                }
            }
            return;
        };
        if seen {
            if flask.words.is_some() {
                let key = crate::content::data_line::flask_words(&def.id);
                self.say(crate::lang::data_line(Arg::said(key)));
            }
            self.learn_broken(object);
        }
        let cast = Cast::by_flask(by, &content, flask);
        self.spell_goes_off(&cast, (center, center), events);
        if by == self.state.player {
            self.died_undealt(Cause::Flask(object));
        }
    }

    /// The player saw what the potion of kind `object` that broke does, and learns its type.
    fn learn_broken(&mut self, object: ObjectId) {
        if self.learn_scroll(object) {
            let what = object_phrase(&self.content, object).count(1);
            self.say(Msg::new(msg::health::IT_WAS).role("what", what));
        }
    }
}
