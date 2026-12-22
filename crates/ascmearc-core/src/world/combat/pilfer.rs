//! Blows that pick pockets (the Pilfer power, [`Power::Pilfer`]; docs/dev/items.md "Unique
//! items"): Snaffle's own blows and the blows with a dagger of whoever wears the
//! Fambles. Asked once in `World::resolve` for a melee blow of the player's that hit, before its
//! damage is dealt, so a blow that kills takes before the body's carry falls.
//!
//! Each power that applies is asked in turn: Snaffle's when the blow is struck with it (the main
//! hand's weapon, or the off hand's when the blow is the off hand's; never a kick),
//! the Fambles' when the blow's weapon skill is the power's `skill` (Daggers and knives). One
//! draw (`unique/pilfer/<target>`, made only then): below `disarm` the target's weapon leaves its hand and falls on its cell, and
//! it fights on with what nature gave it (no creature picks a weapon up again); below `disarm +
//! chance` one stack of its carry comes away into the player's pack, as the Steal skill takes
//! (`steal.rs`'s [`World::pockets`]: its coins first, else one picked uniformly, a draw from the
//! same stream with two or more). With `contest`, the take must also win the Steal skill's
//! contest against the target ([`World::steal_contest`], the same stream), but not on a blow
//! that kills (it notices nothing any more); a lost contest is nothing more (the fight is
//! already one). Nothing to take, or nothing in its hand, is only a blow.
//!
//! An animated thing carries only what it is, and a mimic what is inside it: neither is ever
//! robbed. No deed: plunder taken in a fight is no theft (`steal.rs::got_away_with`).

use crate::action::AttackKind;
use crate::content::{Content, Pilfer, Power, SlotId};
use crate::lang::{Msg, Phrase};
use crate::msg;
use crate::rng::draw;
use crate::world::turn::phrase::something;
use crate::world::{Actor, ActorId, World};

use super::powers::{CombatPower, Fired};

impl Actor {
    /// The Pilfer powers of the player's hit `on` another in melee: the weapon's own, and what
    /// they wear that works with the blow's skill (module docs).
    pub(super) fn pilfers(&self, content: &Content, on: Fired) -> Vec<CombatPower> {
        if !self.key.is_player() || on.kind != AttackKind::Melee || on.other == self.id {
            return Vec::new();
        }
        let struck = self.struck_with(content, on.with, on.skills);
        let pilfer = |(slot, item): (SlotId, usize)| {
            let id = self.inventory.get(item)?.magic()?.unique.as_deref()?;
            let Some(Power::Pilfer(p)) = content.unique(id)?.power else {
                return None;
            };
            let applies = match p.skill {
                Some(skill) => on.skills.skill == Some(skill),
                None => struck == Some(item),
            };
            applies.then_some(CombatPower::Pilfer(slot, p))
        };
        self.equipment().items().filter_map(pilfer).collect()
    }
}

/// What a Pilfer power comes to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Taken {
    /// The target's weapon falls from its hand.
    Weapon,
    /// A stack leaves its pack, if a contest is won or not asked for.
    Stack { contest: bool },
}

/// What power `p` comes to by a `roll` below 100, on a blow that `kills` or not.
pub(super) fn taken(p: Pilfer, roll: u32, kills: bool) -> Option<Taken> {
    let (disarm, chance) = (u32::from(p.disarm), u32::from(p.chance));
    if roll < disarm {
        return Some(Taken::Weapon);
    }
    (roll < disarm + chance).then_some(Taken::Stack {
        contest: p.contest && !kills,
    })
}

impl World {
    /// Pilfer power `p` of the player's hit `on` (module docs).
    pub(super) fn pilfer(&mut self, on: Fired, p: Pilfer) {
        let target = on.other;
        if !self.state.actors.contains_key(&target) {
            return;
        }
        let content = self.content.clone();
        let them = &self.state.actors[&target];
        let def = content.creature(them.creature);
        if def.animated.is_some() || content.is_mimic(them.creature) {
            return;
        }
        let kills = on.blow.is_some_and(|b| b.damage >= them.hp);
        let mut rng = draw!(self, "unique/pilfer/{}", them.key);
        match taken(p, rng.below(100), kills) {
            None => return,
            Some(Taken::Weapon) => return self.pluck_weapon(target),
            Some(Taken::Stack { contest }) => {
                if contest && !self.steal_contest(target, &mut rng) {
                    return;
                }
            }
        }
        let loose = self.pockets(target);
        let pick = match loose.len() {
            0 => return,
            1 => loose[0],
            n => loose[rng.index(n)],
        };
        let Some(stack) = self.take_from(target, pick) else {
            return;
        };
        let what = self.lore().phrase(&stack);
        let line = match p.skill {
            Some(_) => Msg::new(msg::uniques::PILFERED).role("who", self.who_of(target)),
            None => Msg::new(msg::uniques::SNAFFLED),
        };
        self.say(line.role("what", what));
    }

    /// `target`'s weapon (its first hand's) leaves its hand and falls on its cell, unless it is
    /// bound there by a curse or there is none.
    fn pluck_weapon(&mut self, target: ActorId) {
        let content = self.content.clone();
        let them = &self.state.actors[&target];
        let Some(item) = them.weapon_item(&content) else {
            return;
        };
        if them.inventory[item].is_cursed(&content) {
            return;
        }
        let who = self.who_of(target);
        let Some(them) = self.state.actors.get_mut(&target) else {
            return;
        };
        let at = them.pos;
        let stack = them.edit(&content).inventory.remove_one(item, &content);
        let what = Phrase::id(format!("object:{}", content.object(stack.object).id));
        self.fall(at, &[stack]);
        let line = Msg::new(msg::uniques::PLUCKED).role("who", who);
        self.say(line.role("what", what));
    }

    /// Creature `id` as a line names it: by its name if the player sees it, else "something".
    fn who_of(&self, id: ActorId) -> Phrase {
        match self.state.actors.get(&id) {
            Some(a) if self.perception.sees_actors_at(a.pos) => self.called_phrase(a),
            _ => something(),
        }
    }
}
