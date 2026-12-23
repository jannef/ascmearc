//! Banes (docs/dev/items.md "Affix rules"): a bane affix on a weapon, a missile weapon, or
//! ammunition (`of orc-bane`) adds its value to hit and to damage against a creature whose type
//! carries its tag, and nothing against anyone else. The attack carries its banes
//! (`Profile::banes`, summed by tag in `Mods::sharpen`); they count here, where the attack meets
//! its target, whoever makes it (the player, or a creature with such gear).
//!
//! A unique launcher's Feller power (Entbana's; [`Power::Feller`]) is a bane of its own,
//! by size, not by tag: its shots add its bonus to hit and to damage against a creature larger
//! than its size (`data/sizes.toml`, in order, smallest first; a race's size for a person), and
//! nothing against the rest ([`World::felled`]). It is a power of the unique's table, never an
//! affix, so no pool rolls it.
//!
//! [`Power::Feller`]: crate::content::Power::Feller

use crate::action::AttackKind;
use crate::combat::Profile;
use crate::content::Power;
use crate::world::{ActorId, World};

impl World {
    /// `profile` against `target`: with every bane it carries for a trait `target` has.
    pub(in crate::world) fn baned(&self, target: ActorId, mut profile: Profile) -> Profile {
        if profile.banes.is_empty() {
            return profile;
        }
        let Some(them) = self.state.actors.get(&target) else {
            return profile;
        };
        let more: i32 = (profile.banes.iter())
            .filter(|(tag, _)| them.is_named(&self.content, tag))
            .map(|(_, value)| value)
            .sum();
        profile.to_hit += more;
        profile.bonus += more;
        profile
    }

    /// `profile` of a shot (`kind`) against `target`: with its launcher's Feller bonus if
    /// `target` is larger than its size (module docs).
    pub(in crate::world) fn felled(
        &self,
        target: ActorId,
        kind: AttackKind,
        mut profile: Profile,
    ) -> Profile {
        let Some(Power::Feller { larger_than, bonus }) = profile.power else {
            return profile;
        };
        let them = self.state.actors.get(&target);
        let larger = them.is_some_and(|a| self.state.size_of(&self.content, a) > larger_than);
        if kind == AttackKind::Ranged && larger {
            profile.to_hit += bonus;
            profile.bonus += bonus;
        }
        profile
    }
}
