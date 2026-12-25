//! A spell's material (the spell components design §9): what its caster's own cast uses
//! up as it goes off (`material` in the spell's file, [`SpellMaterial`]).
//!
//! - **A gem** (`{ gem = N }`): a loose gem (the gems' object) whose value, its gem's × its
//!   size's × its cut's ([`Stack::value`], the true one), is at least N. The **least valuable**
//!   that qualifies is used up; of equals, the first in the pack.
//! - **Herbs** (`{ herbs = N }`): N herbs, any of `herbs.toml`'s, taken from the **biggest
//!   stack first** (of equals, the first in the pack), then the next.
//!
//! Without it the player's cast is refused, taking no time and no mana
//! ([`Unavailable::NoMaterial`], `ability.rs`), and a creature chooses another spell
//! (`creature_cast.rs`); a type that knows such a spell carries its material for certain, or does not
//! load ([`crate::content::Gear::surely_holds`]). It is spent only when the spell goes off, after
//! the Spellcraft check (`cast.rs::pay_cast`): a fizzle keeps it, as do a scroll, a wand, a flask,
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
use crate::world::{ActorId, World};

impl SpellMaterial {
    /// Which of `stacks` it would take, as (position, how many), in the order taken; `None` when
    /// they cannot give it all.
    pub(crate) fn picks(self, content: &Content, stacks: &[Stack]) -> Option<Vec<(usize, u32)>> {
        match self {
            SpellMaterial::Gem(worth) => (gems(stacks, content))
                .filter(|&(_, value)| value >= u64::from(worth))
                .min_by_key(|&(at, value)| (value, at))
                .map(|(at, _)| vec![(at, 1)]),
            SpellMaterial::Herbs(count) => {
                let mut stacks = herbs(stacks, content).collect::<Vec<_>>();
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

    /// How many casts `stacks` hold it for: a cast for each gem worth enough, whole casts of
    /// herbs.
    pub(crate) fn casts(self, content: &Content, stacks: &[Stack]) -> u32 {
        match self {
            SpellMaterial::Gem(worth) => (gems(stacks, content))
                .filter(|&(_, value)| value >= u64::from(worth))
                .map(|(at, _)| stacks[at].count)
                .sum(),
            SpellMaterial::Herbs(count) => {
                herbs(stacks, content).map(|(_, held)| held).sum::<u32>() / u32::from(count).max(1)
            }
        }
    }
}

/// The loose gems of `stacks`: (position, one's value).
fn gems<'a>(stacks: &'a [Stack], content: &'a Content) -> impl Iterator<Item = (usize, u64)> + 'a {
    (stacks.iter().enumerate())
        .filter(|(_, stack)| stack.gem(content).is_some())
        .map(|(at, stack)| (at, stack.single().value(content)))
}

/// The herbs of `stacks`: (position, how many).
fn herbs<'a>(stacks: &'a [Stack], content: &'a Content) -> impl Iterator<Item = (usize, u32)> + 'a {
    let rules = content.herbs();
    (stacks.iter().enumerate())
        .filter(move |(_, stack)| rules.herbs.iter().any(|h| h.object == stack.object))
        .map(|(at, stack)| (at, stack.count))
}

impl World {
    /// The cast by `by` of a spell with `material` went off: takes it from their pack, and the
    /// player is told each stack gone, a creature's if they see it. Nothing when the pack cannot
    /// give it (refused before: `ability.rs`, `creature_cast.rs`).
    pub(in crate::world) fn spend_material(&mut self, by: ActorId, material: SpellMaterial) {
        let content = self.content.clone();
        let Some(me) = self.state.actors.get_mut(&by) else {
            return;
        };
        let Some(picks) = material.picks(&content, &me.inventory) else {
            return;
        };
        let taken: Vec<Stack> = (picks.iter())
            .map(|&(at, count)| {
                let mut one = me.inventory[at].single();
                one.count = count;
                one
            })
            .collect();
        for &(at, count) in &picks {
            (me.edit(&content).inventory).change(at, &content, |s| s.count -= count);
        }
        let emptied = Positions::of(
            (picks.iter())
                .map(|&(at, _)| at)
                .filter(|&at| me.inventory[at].count == 0),
        );
        me.edit(&content).inventory.remove(&emptied, &content);
        let me = &self.state.actors[&by];
        let who = (by != self.state.player).then(|| self.called_phrase(me));
        if who.is_some() && !self.perception.sees_actors_at(me.pos) {
            return;
        }
        for stack in taken {
            let what = self.lore().title_phrase(&stack).count(stack.count);
            match &who {
                None => self.say(Msg::new(msg::magic::CRUMBLES_TO_DUST).role("what", what)),
                // Someone far off casting stops no rest (`creature_cast.rs::aside_if_far`).
                Some(who) => self.note(
                    Msg::new(msg::magic::CRUMBLES_BEFORE)
                        .role("what", what)
                        .role("who", who.clone()),
                ),
            }
        }
    }
}
