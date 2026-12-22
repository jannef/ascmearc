//! Flasks (the potions wave 2 design §3, §5): a potion thrown
//! shatters where it comes down, and a flask (a potion with `[object.throw]`,
//! [`crate::content::Flask`]) casts its spell there, as a scroll casts one where it is read.
//!
//! **The throw** ([`World::throw_flask`], from `throw:c:X,Y` through [`World::throw`]): any
//! potion may be thrown, a flask as far as its `range`, any other as far as an improvised
//! weapon, each plus the thrower's `throw_range` talents and items' range. Refused, with no time,
//! as every throw is: on the overworld, at oneself, out of range, unpaid goods, or while
//! Engulfed (`blocks = ["throw"]`). Priced as a throw (`attack_price(Throw)`, stance and burden
//! counted, no weapon skill's speed: glass, not a weapon), one taken from the stack (never kept:
//! it broke), "You throw the fizzy pink potion." by the name the player knows, the throw's noise
//! where they stand. It trains nothing and draws nothing of its own: no to-hit roll.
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
//! rules), and nothing is learned. A potion without a `throw` table spills where it lands, uselessly: "The
//! potion shatters; the draught soaks away." where seen, and nothing is learned.

use super::object_phrase;
use crate::action::{AttackKind, Event, MissileEnd};
use crate::content::{ActionKind, ObjectId, TrapNoise};
use crate::geom::Pos;
use crate::lang::{Arg, Msg};
use crate::msg;
use crate::noise::{Act, SHATTER_NOISE, SoundKind};
use crate::world::magic::cast::Cast;
use crate::world::{ActorId, AttackSkills, Cause, Spent, World};

impl World {
    /// The player throws one of inventory stack `item`, a potion, at cell `at` (module docs).
    /// [`World::throw`] has checked the overworld and the stack.
    pub(in crate::world) fn throw_flask(
        &mut self,
        item: usize,
        at: Pos,
        events: &mut Vec<Event>,
    ) -> Spent {
        let content = self.content.clone();
        let player = self.state.player;
        let Some(range) = self.state.player().throw_range(item, &content) else {
            return Spent::Nothing;
        };
        if let Err(why) = self.may_loose(item) {
            return self.refuse(why);
        }
        if !self.within_reach(at, range, crate::msg::combat::AIM_THROW) {
            return Spent::Nothing;
        }
        // Priced as the throw begins, with the flask still in the pack.
        let price = self.attack_price(player, ActionKind::Throw, None, AttackSkills::default());
        let flask = self.state.player().inventory[item].single();
        self.player_mut()
            .edit(&content)
            .inventory
            .spend(item, 1, &content);
        let title = self.lore().title_phrase(&flask);
        self.say(Msg::new(msg::health::THROW_FLASK).role("what", title));
        self.make_noise(player, Act::Attack(AttackKind::Thrown));
        let from = self.player_pos();
        self.shatter_flask(player, flask.object, (from, at, range), events);
        self.say_news();
        self.exert(crate::content::Activity::Fight);
        Spent::Turn(price)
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
        let level = self.state.current().record.id;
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
            if seen {
                self.say(msg::health::POTION_SHATTERS);
            }
            return;
        };
        if seen {
            if flask.words.is_some() {
                let key = crate::content::data_line::flask_words(&def.id);
                self.say(crate::lang::data_line(Arg::said(key)));
            }
            if self.learn_scroll(object) {
                let what = object_phrase(&content, object).count(1);
                self.say(Msg::new(msg::health::IT_WAS).role("what", what));
            }
        }
        let cast = Cast::by_flask(by, &content, flask);
        self.spell_goes_off(&cast, (center, center), events);
        if by == self.state.player {
            self.died_undealt(Cause::Flask(object));
        }
    }
}
