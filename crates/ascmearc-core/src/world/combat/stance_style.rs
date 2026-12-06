//! Stance styles (#3014; `content/weapon_skill.rs`'s `Style::stance`): a fighting style fought
//! in a martial stance with the weapon skills it lists. Its `weapons` are the stance's too, their
//! one home: an attack of one of them made in the stance is the style's, ahead of the grip styles
//! ([`Actor::stance_style`], read first by `Actor::style`, so it trains the style and brings its
//! abilities); the stance may be taken only with them in hand, and with anything else it trades
//! as Neutral ([`Actor::fights_in`], read by `Actor::stance_refusal` and `Actor::fought_as`).
//! A martial stance no style names is fought with anything.

use crate::action::AttackKind;
use crate::content::{CombatStance, Content, ObjectId, WeaponSkillId};
use crate::world::Actor;

impl Actor {
    /// Whether its blows are fought with what `stance` is fought with now: every fixed stance,
    /// a martial one no style names, and one whose style lists [`Actor::melee_skill`].
    pub fn fights_in(&self, content: &Content, stance: CombatStance) -> bool {
        if !matches!(stance, CombatStance::Martial(_)) {
            return true;
        }
        let table = content.weapon_skills();
        match table.stance_style(content.stances().id(stance)) {
            None => true,
            Some((_, style)) => {
                (self.melee_skill(content)).is_some_and(|s| style.weapons.contains(&s))
            }
        }
    }

    /// The stance style a blow made `with` (as for [`Actor::attack_skill`]) is fought in: its
    /// stance's, when the blow's weapon skill is one the style lists.
    pub(in crate::world) fn stance_style(
        &self,
        content: &Content,
        with: Option<ObjectId>,
    ) -> Option<WeaponSkillId> {
        if !matches!(self.stance, CombatStance::Martial(_)) {
            return None;
        }
        let table = content.weapon_skills();
        let (id, style) = table.stance_style(content.stances().id(self.stance))?;
        let skill = self.attack_skill(content, AttackKind::Melee, with)?;
        style.weapons.contains(&skill).then_some(id)
    }
}
