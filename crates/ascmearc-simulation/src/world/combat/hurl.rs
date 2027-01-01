//! Throws ([`World::throw_at`]): of something in the pack, or a creature's own, a natural ranged
//! attack with no ammunition, `[creature.throw]` in its type (a giant's boulders). What shatters
//! (a potion, `flask.rs`) breaks where it lands; what else comes from the pack flies as any
//! missile ([`World::loose`]). The rest here is of a creature's own.
//!
//! **When**: a creature with a throw that is not next to its target throws whenever the target
//! is within the throw's range with a clear line of fire (no opaque cell and nobody in between,
//! as an archer's) and it stands in the open (an incorporeal thrower inside a wall comes out of
//! it first); otherwise it closes in, and next to its target it fights in melee. Nothing is
//! drawn at random to decide it. Two limits, each its type's to give: with a
//! `cooldown` it throws only while its cooldown status (`thrown`) is
//! off, and takes it as it throws; with a `supply` it throws only while one of the throw's object
//! is in its pack (it was made with them, `gear.rs`), and each throw spends one. Meanwhile, or
//! with none left, it closes in and fights in melee as any; what is left falls where it dies.
//!
//! **What**: a thrown attack ([`crate::world::Actor::hurled`]: Dexterity to hit, Strength to
//! damage), flying as any missile ([`World::fly`]) as the throw's object, which never lands:
//! without a `supply` the supply is endless, and the throw's price (its `cost`, else `throw`'s)
//! and its cooldown are what limit it. It
//! makes a throw's noise once. Its `on_hit` riders apply as a natural attack's do.
//!
//! **Words**: the player who sees the thrower is told it throws ("The hill giant hurls a
//! boulder."); its blow is said as a trap's missile is, by what flies ("The boulder strikes
//! you.", "You dodge the boulder."): what an unseen thrower did is said only to its target.
//!
//! **A bomber** (the potions wave 2 design §5): a throw whose object is a flask (`flask.rs`)
//! has no attack of its own. It is priced, heard, and shatters as any flask thrown
//! ([`World::throw_flask`]), the player who sees the thrower told that it throws ("The kobold
//! alchemist hurls a flask."), its splash cast by the thrower (its kills, its
//! zone; the type learned when the player sees where it breaks). The shipped bombers carry a
//! `supply` of their flasks and have a cooldown;
//! a flask in a pack is thrown only as a throw's supply. One of several kinds (`also`) throws the
//! kind it has most of, so they fly in turn.

use super::fight::{End, Guard, Verb, Words, attack_message};
use super::shoot::{Flight, Loose};
use crate::action::{AttackKind, Event};
use crate::combat::Strike;
use crate::content::{ActionKind, Content, CreatureId, DamageTypeId, ObjectId, Throw};
use crate::fov::radius2;
use crate::geom::Pos;
use crate::lang::Msg;
use crate::msg;
use crate::noise::Act;
use crate::world::turn::plan::Throws;
use crate::world::{Actor, ActorId, AttackSkills, World};
use std::cmp::Reverse;

impl Actor {
    /// The throw of inventory stack `item` as a missile; `None` for what is none (a potion).
    pub(in crate::world) fn throw(&self, item: usize, content: &Content) -> Option<Loose> {
        Some(Loose {
            kind: AttackKind::Thrown,
            item,
            profile: self.thrown(item, content)?,
            range: self.throw_range(item, content)?,
        })
    }
}

impl World {
    /// Whether creature `id` throws at actor `target`, standing at `at`, now: it has a throw
    /// that is ready (its cooldown off, one of its supply in its pack) and that no status stops
    /// (Engulfed), is not next to it, and has it in range with a clear line of fire.
    pub(in crate::world) fn hurls_at(&self, id: ActorId, target: ActorId, at: Pos) -> bool {
        let me = &self.state.actors[&id];
        let Some(throw) = self.content.creature(me.creature).throw.as_ref() else {
            return false;
        };
        let cooling = throw.cooldown.is_some_and(|(_, s, _)| me.effects.has(s));
        let bound = (me.effects.blocking(&self.content, ActionKind::Throw)).is_some();
        let spent = throw.supply.is_some() && supply_at(me, throw).is_none();
        // One inside solid rock (an earth elemental) comes out of it before it throws.
        !cooling
            && !bound
            && !spent
            && me.pos.chebyshev(at) > 1
            && !self.state.current().is_opaque(&self.content, me.pos)
            && me.pos.dist2(at) <= radius2(throw.range)
            && self.clear_shot(me.pos, at, id, target)
    }

    /// Actor `id` throws `what` at cell `at` (`Plan::Throw`). Returns the price
    /// ([`World::throw_price`]), set as the throw begins (every attack's is), before anything
    /// leaves the hand. A throw of its type's own takes its cooldown and one of its supply. With
    /// nothing to throw it waits.
    pub(in crate::world) fn throw_at(
        &mut self,
        id: ActorId,
        what: Throws,
        at: Pos,
        events: &mut Vec<Event>,
    ) -> i64 {
        let content = self.content.clone();
        let me = &self.state.actors[&id];
        let own = content.creature(me.creature).throw.as_ref();
        // Where in the pack it lies (nowhere: an endless supply), what it is, how far it flies.
        let thrown = match (what, own) {
            (Throws::Carried(item), _) => (me.inventory.get(item))
                .zip(me.throw_range(item, &content))
                .map(|(stack, range)| (Some(item), stack.object, range)),
            (Throws::Own, Some(own)) => {
                let item = own.supply.and_then(|_| supply_at(me, own));
                let object = item.map_or(own.object, |i| me.inventory[i].object);
                Some((item, object, own.range))
            }
            (Throws::Own, None) => None,
        };
        let Some((item, object, range)) = thrown else {
            return self.price_of(id, ActionKind::Wait);
        };
        let price = self.throw_price(id, what, object);
        let cooldown = own.filter(|_| what == Throws::Own).and_then(|t| t.cooldown);
        if let Some((_, status, degrees)) = cooldown {
            self.afflict(id, status, degrees, None, events);
        }
        if content.object(object).shatters() {
            self.throw_flask(id, (item, object, range), at, events);
            return price;
        }
        let me = &self.state.actors[&id];
        if let Throws::Carried(item) = what {
            if let Some(loose) = me.throw(item, &content) {
                self.loose(id, at, loose, events);
            }
        } else if let Some(profile) = me.hurled(&content) {
            self.spend_one(id, item);
            self.make_noise(id, Act::Attack(AttackKind::Thrown));
            let flight = Flight {
                kind: AttackKind::Thrown,
                with: object,
                flies: object,
                profile,
                range,
                lands: None,
                breaks: 0,
            };
            self.fly(id, at, flight, events);
        }
        price
    }

    /// What a throw of `what`, an `object`, costs actor `id`: a throwing weapon of its pack the
    /// thrown skill's cost, anything else the throw's (its type's own, for its own), less what its
    /// ranks take off; none off a flask: glass, not a weapon.
    pub(super) fn throw_price(&self, id: ActorId, what: Throws, object: ObjectId) -> i64 {
        let with = match what {
            Throws::Carried(item) => Some(item),
            Throws::Own => None,
        };
        let skills = match self.content.object(object).shatters() {
            true => AttackSkills::default(),
            false => self.skills_of(id, AttackKind::Thrown, Some(object)),
        };
        self.attack_price(id, ActionKind::Throw, with, skills)
    }

    /// Takes one of stack `item` out of actor `id`'s pack, if what it throws came from there (the
    /// last of a stack empties it, and what is worn follows its letters).
    pub(in crate::world) fn spend_one(&mut self, id: ActorId, item: Option<usize>) {
        if let (Some(me), Some(item)) = (self.state.actors.get_mut(&id), item) {
            me.edit(&self.content)
                .inventory
                .spend(item, 1, &self.content);
        }
    }
}

/// Where in `actor`'s pack what it throws next lies: of its throw's objects the one it has most of
/// (of as many, the first named), its last stack of it not worn or wielded.
fn supply_at(actor: &Actor, throw: &Throw) -> Option<usize> {
    let stack = |object| {
        (0..actor.inventory.len())
            .rev()
            .find(|&i| actor.inventory[i].object == object && !actor.equipment().holds(i))
    };
    (throw.objects().filter_map(stack)).min_by_key(|&i| Reverse(actor.inventory[i].count))
}

/// The throw of `attacker`'s type, if an attack of `kind` made `with` an object was one.
pub(in crate::world) fn thrown_by<'c>(
    content: &'c Content,
    attacker: &Actor,
    kind: AttackKind,
    with: Option<ObjectId>,
) -> Option<&'c Throw> {
    let throw = content.creature(attacker.creature).throw.as_ref()?;
    (kind == AttackKind::Thrown && with == Some(throw.object)).then_some(throw)
}

/// What the player is told of a creature's throw (module docs): by `thrower` (as they see it),
/// at `target`, what came of it, the kind of damage it did, and the target's guard.
pub(in crate::world) fn throw_messages(
    content: &Content,
    (by, _): (CreatureId, &Throw),
    (thrower, target): (&End, &End),
    strike: Option<Strike>,
    damage: Option<DamageTypeId>,
    guard: &Guard,
) -> Vec<Msg> {
    if thrower.is_unseen() && target.is_unseen() {
        return Vec::new();
    }
    // What it throws, by its type's word (`throw_noun:<creature>`).
    let noun = || content.throw_noun_phrase(content.creature(by));
    let mut said = Vec::new();
    if let End::Seen(_) | End::Yours(_) | End::Named(_) = thrower {
        said.push(
            Msg::new(msg::combat::THROWS)
                .role("actor", thrower.phrase())
                .role("verb", content.throw_verb(content.creature(by)))
                .role("what", noun()),
        );
    }
    let words = match damage {
        Some(kind) => Words::of_kind(noun(), kind, content),
        None => Words::new(noun(), Verb::Hits, content),
    };
    let blow = attack_message(
        &End::Trap(noun()),
        target,
        &words,
        AttackKind::Thrown,
        strike,
        guard,
    );
    said.extend(blow);
    said
}
