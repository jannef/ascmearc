//! What a family hands down (the talents only for character creation):
//! Family wealth's gold and gems and Father's sword's heirloom weapon (and a Crafts trade's skill
//! and tools, `trade.rs`), handed out once, as the talent is taken ([`World::hand_down`], from `World::learn`). Their `creation` need keeps them
//! to the creation picks, so they come while the run is being made, on top of the starting kit.
//!
//! - **Gold** (`starting_gold`): `percent` of the gold coins the character carries then (the
//!   kit's and the scenario's), at least `at_least` and at most `at_most`, joining their coins.
//! - **Gems** (`starting_gems`): `min` to `max` loose gems at item level `level` ([`gem::roll`]),
//!   one draw for how many and then each gem's, from the stream
//!   `character/family-wealth/<race>,<class>`.
//! - **The heirloom** (`heirloom`): the race's weapon (else the effect's `fallback`) with `min` to
//!   `max` affixes at item level `level`, of the effect's `quality` ([`loot::heirloom`]), one
//!   draw for how many and then the affixes' (and the trim's, which never fires on the shipped
//!   heirloom: docs/dev/items.md), from the stream `character/fathers-sword/<race>,<class>`; identified (it
//!   is the family's own), readied in its own slot (the main hand, every hand for a two-handed
//!   one, the missile weapon slot for a launcher) when that is free, else carried: the kit's own
//!   weapon stays where it is.
//!
//! Each has a stream of its own, so no other roll of the run moves.

use crate::content::{Content, GOLD, TalentEffect};
use crate::equipment;
use crate::gem;
use crate::item_parts::ItemPart;
use crate::magic::loot;
use crate::object::Stack;
use crate::rng::Rng;
use crate::talent::{CraftEffect, FortuneEffect};
use crate::world::World;

impl World {
    /// Hands out what `effects` (a rank just taken) give once: gold, gems, an heirloom.
    pub(in crate::world) fn hand_down(&mut self, effects: impl Iterator<Item = TalentEffect>) {
        let content = self.content.clone();
        // Keyed by the character as chosen (a half-elf's spec names `half_elf`).
        let Some(spec) = self.lineage_spec().map(|s| s.to_string()) else {
            return;
        };
        let seed = self.state.seed;
        for effect in effects {
            match effect {
                TalentEffect::Fortune(FortuneEffect::StartingGold {
                    percent,
                    at_least,
                    at_most,
                }) => self.inherit_gold(&content, percent, at_least, at_most),
                TalentEffect::Fortune(FortuneEffect::StartingGems { min, max, level }) => {
                    let mut rng = Rng::stream(seed, &format!("character/family-wealth/{spec}"));
                    let count = rng.range(i32::from(min), i32::from(max));
                    for _ in 0..count {
                        if let Some(stack) = loose_gem(&content, &mut rng, level) {
                            self.carry_new(&content, stack);
                        }
                    }
                }
                TalentEffect::Fortune(FortuneEffect::Heirloom {
                    weapons,
                    fallback,
                    min,
                    max,
                    level,
                    quality,
                }) => {
                    // Keyed by the lineage (a half-elf's short sword), `template.rs`.
                    let race = self.lineage_spec().map(|s| s.race);
                    let weapon = (race.and_then(|r| weapons.get(&r).cloned())).unwrap_or(fallback);
                    let Some(object) = content.object_id(&weapon) else {
                        continue;
                    };
                    let mut rng = Rng::stream(seed, &format!("character/fathers-sword/{spec}"));
                    let count = rng.range(i32::from(min), i32::from(max)) as u8;
                    let mut stack =
                        loot::heirloom(&content, &mut rng, object, count, (level, quality));
                    stack.identify();
                    self.wield_heirloom(&content, stack);
                }
                TalentEffect::Craft(CraftEffect::Trade { skill, dice, tools }) => {
                    self.learn_trade(&content, &spec, skill.id(), dice, &tools)
                }
                _ => {}
            }
        }
    }

    /// Family wealth's gold: `percent` of the coins carried, between `at_least` and `at_most`.
    fn inherit_gold(&mut self, content: &Content, percent: u32, at_least: u32, at_most: u32) {
        let Some(gold) = content.object_id(GOLD) else {
            return;
        };
        let carried: u64 = (self.state.player().inventory.iter())
            .filter(|s| s.object == gold)
            .map(|s| u64::from(s.count))
            .sum();
        let more = inherited(carried, percent, at_least, at_most);
        if more > 0 {
            self.carry_new(content, Stack::new(gold, more));
        }
    }

    /// Puts `stack` in the player's pack (joining a stack of the same, else last).
    fn carry_new(&mut self, content: &Content, stack: Stack) {
        self.player_mut()
            .edit(content)
            .inventory
            .add(stack, content);
    }

    /// Puts the heirloom in the pack and readies it in its own slot (the main hand, the missile
    /// weapon slot for a launcher) if that is free.
    fn wield_heirloom(&mut self, content: &Content, stack: Stack) {
        let object = stack.object;
        let mut player = self.player_mut().edit(content);
        let item = player.inventory.push(stack, content);
        let own = content.object(object).slot.as_ref();
        let Some((slot, _)) = content.slot_ids().find(|(_, s)| own == Some(&s.fits)) else {
            return;
        };
        let slots = equipment::slots_taken(content, object, slot);
        if slots
            .iter()
            .all(|&s| player.inventory.equipment().get(s).is_none())
        {
            player.inventory.put_on(&slots, item, content);
        }
    }
}

/// What a family leaves one who carries `carried` coins: `percent` of them, between `at_least`
/// and `at_most`.
pub(super) fn inherited(carried: u64, percent: u32, at_least: u32, at_most: u32) -> u32 {
    let share = carried * u64::from(percent) / 100;
    share.clamp(u64::from(at_least), u64::from(at_most)) as u32
}

/// A loose gem found at item level `level`: a stack of one.
fn loose_gem(content: &Content, rng: &mut Rng, level: u8) -> Option<Stack> {
    let gems = content.gems();
    let (gem, cutting) = gem::roll(content, rng, level, false)?;
    Some(Stack::one(gems.object).with_parts(vec![ItemPart::gem(content, None, gem, cutting)]))
}
