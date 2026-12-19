//! The armour hindrance (the spell components design §5, #2820): how the armour a caster wears
//! hinders a spell's gestures, read from `[somatic]` of `data/spells.toml`.
//!
//! - **Each piece's share**: every worn or held piece of an armour class (`classes`) hinders by
//!   its real weight ([`crate::object::Stack::weight`]: its material's, a weight affix's), `per_kg`
//!   tenths of a percent a kilogram, less its own Mage-wrought `spell_ease` (whole points, local,
//!   never below 0), then less its armour skill's `hinder` percent (#2822, §7.3: the skill the
//!   piece names, `armour_skill`, at the wearer's value). The shares are summed and rounded down
//!   once, to whole percent ([`Actor::armour_spell_cost`]; [`Actor::worn_spell_cost`] without the
//!   skills' ease). No caster style eases it: Battle caster's ease moved to the armour skills
//!   (§7.5).
//! - **Only gestures pay it** ([`Actor::spell_hindrance`]): a spell with a somatic component
//!   costs × (100 + hindrance) % mana ([`crate::content::SpellRules::mana`]) and its miscast
//!   difficulty rises a point per `armour_percent` (`miscast.rs`); a spoken-only spell is cast
//!   in plate as in a robe.
//! - **The armoured grip** ([`Actor::in_armoured_grip`]): from `grip_at`, the hindrance read
//!   before any ease (the armour stood in, not how well it is worn), every spell is cast in
//!   Battle caster's grip, spoken ones too (`cast_style.rs`).
//!
//! Without a `[somatic]` table nothing hinders. Nothing is drawn and nothing is saved.

use crate::content::{Component, Content, Effect as ItemEffect, SpellData};
use crate::magic::Mods;
use crate::world::Actor;

impl Actor {
    /// The shares of what it wears and holds that hinders, in tenths of a percent: each
    /// `(before, after)` its own Mage-wrought ease, and the `hinder` percent of the armour skill
    /// it names.
    fn hindering_shares(&self, content: &Content) -> Vec<(u64, u64, u64)> {
        let Some(rules) = content.spell_rules().and_then(|r| r.somatic.as_ref()) else {
            return Vec::new();
        };
        (self.equipment().items())
            .filter_map(|(_, item)| self.inventory.get(item))
            .filter(|s| rules.hinders(content.object(s.object)))
            .map(|s| {
                let share = rules.share(s.weight(content) / u64::from(s.count.max(1)));
                let ease = Mods::local(s, content).get(ItemEffect::SpellEase).max(0);
                let ease = u64::try_from(ease).unwrap_or(0) * 10;
                let skill = content.object(s.object).armour_skill;
                let hinder = self.benefit(content, skill).hinder.min(100);
                (share, share.saturating_sub(ease), u64::from(hinder))
            })
            .collect()
    }

    /// Its hindrance before any ease, in whole percent: what the armoured grip reads.
    pub fn worn_hindrance(&self, content: &Content) -> u32 {
        let tenths: u64 = self.hindering_shares(content).iter().map(|s| s.0).sum();
        u32::try_from(tenths / 10).unwrap_or(u32::MAX)
    }

    /// Its hindrance after each piece's own Mage-wrought ease, before its armour skill's, in
    /// whole percent (for the tests).
    #[cfg(test)]
    pub(crate) fn worn_spell_cost(&self, content: &Content) -> u32 {
        let tenths: u64 = self.hindering_shares(content).iter().map(|s| s.1).sum();
        u32::try_from(tenths / 10).unwrap_or(u32::MAX)
    }

    /// Its hindrance, every ease taken: each piece's share after its own Mage-wrought ease, less
    /// its armour skill's `hinder` percent, summed and rounded down once to whole percent.
    pub fn armour_spell_cost(&self, content: &Content) -> u32 {
        let shares = self.hindering_shares(content);
        // Thousandths of a percent: a tenth times the percent left.
        let left: u64 = shares.iter().map(|s| s.1 * (100 - s.2)).sum();
        u32::try_from(left / 1000).unwrap_or(u32::MAX)
    }

    /// The hindrance a cast of `spell` pays, in percent: [`Actor::armour_spell_cost`] for a
    /// spell with a somatic component, 0 for a spoken-only one.
    pub fn spell_hindrance(&self, content: &Content, spell: &SpellData) -> u32 {
        if spell.components.contains(&Component::Somatic) {
            self.armour_spell_cost(content)
        } else {
            0
        }
    }

    /// Whether it casts in the armoured grip: its hindrance before any ease reaches `grip_at`.
    pub fn in_armoured_grip(&self, content: &Content) -> bool {
        let Some(rules) = content.spell_rules().and_then(|r| r.somatic.as_ref()) else {
            return false;
        };
        let worn = self.worn_hindrance(content);
        worn > 0 && worn >= rules.grip_at
    }
}
