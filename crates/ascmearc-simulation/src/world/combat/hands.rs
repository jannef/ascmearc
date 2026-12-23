//! The hands that may strike after a melee attack's first blow, and what each strikes
//! ([`World::hand_blow`]): the other hand of the pair, then the grown ones (`extra_limbs.rs`),
//! asked one after another by the attack's one loop (`melee.rs`).
//!
//! - A **weapon** strikes ([`Actor::held_blow`]).
//! - A **shield** bashes after a first blow that hit, by the chance of the style it is fought in
//!   ([`Bash::follows`], one draw of the shield's own).
//! - With nothing from the pair's other hand the **flurry** may come ([`World::flurry`]).

use super::free_blow::{Free, FreeBlow};
use crate::action::{AttackKind, Event};
use crate::combat::Profile;
use crate::content::{Content, Grip, SlotId};
use crate::rng::{Rng, draw};
use crate::world::{Actor, ActorId, World};

/// A hand that may strike after the first blow.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Hand {
    /// The pair's other hand.
    Other,
    /// A grown hand, by its slot.
    Grown(SlotId),
}

/// A shield bash that may follow a blow that hit.
pub(super) struct Bash {
    /// Where in the inventory the shield is, and what the bash does.
    pub(super) blow: (usize, Profile),
    /// Its style's chance to follow, in percent.
    pub(super) chance: u8,
}

impl Bash {
    /// The bash, if it follows the first blow, which `hit` or not. `rng` is asked for only when
    /// there is a chance to roll.
    pub(super) fn follows(self, hit: bool, rng: impl FnOnce() -> Rng) -> Option<(usize, Profile)> {
        (hit && self.chance > 0 && rng().chance(u32::from(self.chance))).then_some(self.blow)
    }
}

impl Actor {
    /// The hands that may strike after its first blow, in the order they do.
    pub(super) fn further_hands(&self, content: &Content) -> Vec<Hand> {
        let grown = (self.extra_held(content).into_iter()).map(|(slot, ..)| Hand::Grown(slot));
        std::iter::once(Hand::Other).chain(grown).collect()
    }

    /// Where in its inventory what `hand` holds to strike with is, if anything.
    fn in_hand(&self, content: &Content, hand: Hand) -> Option<usize> {
        if let Hand::Grown(slot) = hand {
            return self.equipment().get(slot);
        }
        match self.grip(content)?.0 {
            Grip::TwoWeapons => self.off_hand(content).map(|(item, _)| item),
            Grip::WeaponAndShield => self.shield_item(content),
            Grip::TwoShields => self.two_shields(content).map(|(_, second)| second),
            _ => None,
        }
    }
}

impl World {
    /// The blow of `by`'s `hand` at `at` after a first that `hit` or not, if it strikes one.
    pub(super) fn hand_blow(
        &mut self,
        (by, at): (ActorId, ActorId),
        hand: Hand,
        hit: bool,
        events: &mut Vec<Event>,
    ) -> Option<FreeBlow> {
        match (self.held_strikes(by, hand, hit), hand) {
            (Some((with, profile)), _) => Some(FreeBlow {
                by,
                at,
                kind: Free::Second,
                with: Some(with),
                profile,
            }),
            (None, Hand::Other) => self.flurry(by, at, events),
            (None, Hand::Grown(_)) => None,
        }
    }

    /// The blow of `by`'s `hand` with what it holds (where that is in its inventory), after a
    /// first blow that `hit` or not: a weapon's always, a shield's if its bash follows.
    fn held_strikes(&mut self, by: ActorId, hand: Hand, hit: bool) -> Option<(usize, Profile)> {
        let content = self.content.clone();
        let me = self.state.actors.get(&by)?;
        let item = me.in_hand(&content, hand)?;
        let object = me.inventory.get(item)?.object;
        if content.object(object).bash.is_none() {
            return Some((item, me.held_blow(&content, item)?.1));
        }
        // The pair's shield follows by the style the first blow was fought in; a grown hand's by
        // its own (`extra_limbs.rs`).
        let fought = matches!(hand, Hand::Grown(_)).then_some(object);
        let chance = me.attack_benefit(&content, AttackKind::Melee, fought).bash;
        let blow = (item, me.bash_with(&content, item)?.1);
        Bash { blow, chance }.follows(hit, || match hand {
            Hand::Grown(slot) => draw!(self, "fight/extra_bash/{}/{}", me.key, slot.0),
            Hand::Other if me.two_shields(&content).is_some() => {
                draw!(self, "two_shields/bash/{}", me.key)
            }
            Hand::Other => draw!(self, "fight/bash/{}", me.key),
        })
    }
}
