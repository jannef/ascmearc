//! A spell's material (#2825, the spell components design §9): what its caster's own cast uses
//! up as it goes off (`material` in the spell's file, [`SpellMaterial`]).
//!
//! - **A gem** (`{ gem = N }`): a loose gem (the gems' object) whose value, its gem's × its
//!   size's × its cut's ([`Stack::value`], the true one), is at least N. The **least valuable**
//!   that qualifies is used up; of equals, the first in the pack.
//! - **Herbs** (`{ herbs = N }`): N herbs, any of `herbs.toml`'s, taken from the **biggest
//!   stack first** (of equals, the first in the pack), then the next.
//!
//! Without it the cast is refused, taking no time and no mana ([`Unavailable::NoMaterial`],
//! `ability.rs`). It is spent only when the spell goes off, after the Spellcraft check
//! (`cast.rs::pay_cast`): a fizzle keeps it, as do a scroll, a wand, a creature's cast, a flask,
//! and a unique's power, which ask for none. Each stack taken is said ("The medium ruby crumbles
//! to dust."). A corpse spell's corpse is its own rule (`corpse_spell.rs`). Determinism: the picks
//! read the pack in order; nothing is drawn.
//!
//! [`Unavailable::NoMaterial`]: crate::ability::Unavailable::NoMaterial

use crate::action::Positions;
use crate::content::{Content, SpellMaterial};
use crate::lang::Msg;
use crate::msg;
use crate::object::Stack;
use crate::world::{Actor, World};

impl Actor {
    /// The stacks of its pack `material` would take, as (position, how many), in the order
    /// taken; `None` when the pack cannot give it all.
    pub(crate) fn material_picks(
        &self,
        content: &Content,
        material: SpellMaterial,
    ) -> Option<Vec<(usize, u32)>> {
        match material {
            SpellMaterial::Gem(worth) => (gems(self, content))
                .filter(|&(_, value)| value >= u64::from(worth))
                .min_by_key(|&(at, value)| (value, at))
                .map(|(at, _)| vec![(at, 1)]),
            SpellMaterial::Herbs(count) => {
                let mut stacks = herbs(self, content).collect::<Vec<_>>();
                stacks.sort_by_key(|&(at, held)| (std::cmp::Reverse(held), at));
                let mut left = u32::from(count);
                let mut picks = Vec::new();
                for (at, held) in stacks {
                    if left == 0 {
                        break;
                    }
                    let take = held.min(left);
                    picks.push((at, take));
                    left -= take;
                }
                (left == 0).then_some(picks)
            }
        }
    }

    /// How many casts its pack holds `material` for: a cast for each gem worth enough, whole
    /// casts of herbs.
    pub(crate) fn material_casts(&self, content: &Content, material: SpellMaterial) -> u32 {
        match material {
            SpellMaterial::Gem(worth) => (gems(self, content))
                .filter(|&(_, value)| value >= u64::from(worth))
                .map(|(at, _)| self.inventory[at].count)
                .sum(),
            SpellMaterial::Herbs(count) => {
                herbs(self, content).map(|(_, held)| held).sum::<u32>() / u32::from(count).max(1)
            }
        }
    }
}

/// The loose gems of `actor`'s pack: (position, one's value).
fn gems<'a>(actor: &'a Actor, content: &'a Content) -> impl Iterator<Item = (usize, u64)> + 'a {
    (actor.inventory.iter().enumerate())
        .filter(|(_, stack)| stack.gem(content).is_some())
        .map(|(at, stack)| (at, stack.single().value(content)))
}

/// The herbs of `actor`'s pack: (position, how many).
fn herbs<'a>(actor: &'a Actor, content: &'a Content) -> impl Iterator<Item = (usize, u32)> + 'a {
    let rules = content.herbs();
    (actor.inventory.iter().enumerate())
        .filter(move |(_, stack)| {
            rules.is_some_and(|r| r.herbs.iter().any(|h| h.object == stack.object))
        })
        .map(|(at, stack)| (at, stack.count))
}

impl World {
    /// The player's cast of a spell with `material` went off: takes it from the pack and says
    /// each stack gone. Nothing when the pack cannot give it (refused before, `ability.rs`).
    pub(in crate::world) fn spend_material(&mut self, material: SpellMaterial) {
        let content = self.content.clone();
        let Some(picks) = self.state.player().material_picks(&content, material) else {
            return;
        };
        let taken: Vec<Stack> = (picks.iter())
            .map(|&(at, count)| {
                let mut one = self.state.player().inventory[at].single();
                one.count = count;
                one
            })
            .collect();
        let player = self.player_mut();
        for &(at, count) in &picks {
            player.inventory[at].count -= count;
        }
        let emptied: Vec<usize> = (picks.iter())
            .map(|&(at, _)| at)
            .filter(|&at| player.inventory[at].count == 0)
            .collect();
        // Last first, so the positions still hold as each goes.
        let mut gone = emptied.clone();
        gone.sort_unstable_by(|a, b| b.cmp(a));
        for at in gone {
            player.inventory.remove(at);
        }
        if !emptied.is_empty() {
            player.equipment.after_removal(&Positions::of(emptied));
        }
        for stack in taken {
            let what = self.lore().title_phrase(&stack).count(stack.count);
            self.say(Msg::new(msg::magic::CRUMBLES_TO_DUST).role("what", what));
        }
    }
}
