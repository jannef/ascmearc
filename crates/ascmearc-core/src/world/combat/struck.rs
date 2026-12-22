//! The powers of unique armour that answer a blow landing on its wearer (docs/dev/items.md
//! "Unique items"), asked once in `World::resolve` for an attack rolled against Defence that hit
//! (a blow, a shot, a throw), after a Negate power has had its say and before the damage is
//! taken:
//! - **Pain** (Hǣrsceorp): a hit that does damage pays into the wearer's pool (stamina), more
//!   for a critical, up to its maximum; nothing to one without the pool.
//! - **Scars** (Scarhide): a critical scars it: +1 Armour, +1 maximum hit point, or +1
//!   Toughness, one draw from `unique/scar/<wearer>`, kept on the item without end
//!   (`magic/scars.rs`).
//! - **Ring** (the Kettle Hat): any hit, soaked to nothing too, rings it: a clang heard as
//!   far as the power says (a critical's twice as far, up to [`crate::noise::MAX_LOUDNESS`]), and
//!   every creature beside the wearer, friend and foe, that fails a Toughness check is Staggered
//!   (a critical's twice as many degrees; the status's own `max` holds); never the wearer.
//!
//! Spells, breath, blasts, traps, and harm that is no attack never ask.

use crate::action::Event;
use crate::content::{Content, Power, ResourceId};
use crate::lang::Msg;
use crate::magic::scars::Scar;
use crate::msg;
use crate::noise::{Act, MAX_LOUDNESS, STEP_LOSS};
use crate::rng::draw;
use crate::stats::Stat;
use crate::world::{Actor, ActorId, World};

use super::powers::{CombatPower, Fired};

/// The status the Ring power's din gives.
const STAGGERED: &str = "staggered";

impl Actor {
    /// The powers of the uniques it wears that answer the hit `on` it (module docs).
    pub(super) fn armour_answers(&self, content: &Content, on: Fired) -> Vec<CombatPower> {
        let critical = on.critical();
        let harmed = on.blow.is_some_and(|b| b.damage > 0);
        let answer = |item: usize| {
            let id = self.inventory.get(item)?.magic()?.unique.as_deref()?;
            match *content.unique(id)?.power.as_ref()? {
                Power::Pain {
                    resource,
                    gain,
                    critical: more,
                } if harmed => {
                    let paid = if critical { more } else { gain };
                    Some(CombatPower::Pain { resource, paid })
                }
                Power::Scars if critical => Some(CombatPower::Scars(item)),
                Power::Ring {
                    cells,
                    stagger,
                    difficulty,
                } => Some(CombatPower::Ring {
                    cells,
                    stagger,
                    difficulty,
                }),
                _ => None,
            }
        };
        (self.equipment().items())
            .filter_map(|(_, item)| answer(item))
            .collect()
    }
}

impl World {
    /// The Pain power: `paid` into actor `wearer`'s pool of `resource`, up to its maximum;
    /// nothing to one without the pool.
    pub(super) fn pained(&mut self, wearer: ActorId, resource: ResourceId, paid: u16) {
        let max = self.resource_max(wearer, resource);
        let pool = (self.state.actors.get_mut(&wearer))
            .and_then(|a| a.rare_held_mut())
            .and_then(|r| r.resources.get_mut(resource));
        if let Some(pool) = pool {
            pool.value = pool.value.saturating_add(paid).min(max);
        }
    }

    /// The piece `item` actor `wearer` wears takes a scar, drawn among the three.
    pub(super) fn scarred(&mut self, wearer: ActorId, item: usize) {
        let mut rng = draw!(self, "unique/scar/{}", self.state.actors.key(wearer));
        let scar = Scar::ALL[rng.below(Scar::ALL.len() as u32) as usize];
        let Some(actor) = self.state.actors.get_mut(&wearer) else {
            return;
        };
        if item < actor.inventory.len() {
            actor
                .edit(&self.content)
                .inventory
                .change(item, &self.content, |s| s.add_scar(scar));
        }
        if wearer == self.state.player {
            self.action.news.push(msg::uniques::SCARRED.into());
        }
    }

    /// Actor `wearer`'s helm rings at the hit `on` it (a critical rings louder): heard `cells`
    /// away, said, and staggering those beside it that fail a Toughness check against
    /// `difficulty`.
    pub(super) fn ring(
        &mut self,
        wearer: ActorId,
        on: Fired,
        (cells, stagger, difficulty): (u8, u16, i32),
        events: &mut Vec<Event>,
    ) {
        let Some(me) = self.state.actors.get(&wearer) else {
            return;
        };
        let (pos, level) = (me.pos, me.level);
        let times: u16 = if on.critical() { 2 } else { 1 };
        let loudness = (u16::from(cells) * STEP_LOSS * times).min(MAX_LOUDNESS);
        if wearer == self.state.player {
            self.action.news.push(msg::uniques::RINGS_YOUR_HELM.into());
        } else if self.perception.sees_actors_at(pos) {
            let who = self.called_phrase(me);
            self.action
                .news
                .push(Msg::new(msg::uniques::RINGS_HELM).role("who", who));
        }
        self.make_noise(wearer, Act::Clang(loudness));
        let Some(status) = self.content.status_id(STAGGERED) else {
            return;
        };
        let near = self.state.in_focus(&level);
        let beside: Vec<ActorId> = (self.state.actors.of(&near))
            .filter(|a| a.id != wearer && a.pos.chebyshev(pos) == 1 && !a.in_retinue())
            .map(|a| a.id)
            .collect();
        for id in beside {
            if !self.resists(id, Some(wearer), Stat::Toughness, difficulty, 0) {
                self.afflict(
                    id,
                    status,
                    stagger.saturating_mul(times),
                    Some(wearer),
                    events,
                );
            }
        }
    }
}
