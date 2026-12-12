//! What an attack with a weapon in each hand costs (#2834, `docs/design/attack-speed.md` §9):
//! both blows ([`World::second_blow`]) for the two hands' prices together, each hand's cost less
//! its own pool of "faster" (its own weapon skill's speed and affixes, the style and what the
//! actor wears shared), times the two-weapon style's `pair` percent by its value (Twin Blades:
//! dearer than two single blows untrained, half of them at mastery). The one place it is priced,
//! read by [`World::attack_price`].

use crate::action::AttackKind;
use crate::content::{ActionKind, COSTS, Content, WeaponSkillId};
use crate::talent::TalentMods;
use crate::world::{Actor, ActorId, AttackSkills, World};

impl World {
    /// The cost of attack `kind` by actor `id` made `with` the object at that position in its
    /// inventory, drawing on `skills`, less its pool of "faster" ([`World::attack_speed_pool`]),
    /// rounded down, at least the cheapest action. A blow with the main hand's weapon while it
    /// holds a weapon in each hand is both hands' blows: the off hand's weapon priced the same
    /// way on its own skills, added, times the style's [`Actor::pair_percent`].
    pub(in crate::world) fn hands_cost(
        &self,
        id: ActorId,
        kind: ActionKind,
        with: Option<usize>,
        skills: AttackSkills,
    ) -> u64 {
        let one = |with, skills| {
            let pool = self.attack_speed_pool(id, kind, with, skills);
            let cost = u64::from(self.attack_cost(id, kind, with));
            (cost * u64::from(100 - pool.min(100)) / 100).max(u64::from(*COSTS.start()))
        };
        let main = one(with, skills);
        let content = &self.content;
        let actor = &self.state.actors[&id];
        if kind != ActionKind::Melee {
            return main;
        }
        let Some((off, _)) = actor.off_hand(content) else {
            return main;
        };
        if with.is_none() || with != actor.in_hands(content).first().map(|&(i, _)| i) {
            return main;
        }
        let object = actor.inventory[off].object;
        let off_skills = actor.attack_skills(content, AttackKind::Melee, Some(object));
        let both = main + one(Some(off), off_skills);
        both * u64::from(actor.pair_percent(content, off_skills.style)) / 100
    }
}

impl Actor {
    /// The percent of both hands' prices that one attack with a weapon in each hand costs it,
    /// fought in `style`: the style's `pair` curve at its value (read higher by Stylist, as the
    /// style's benefits are, [`Actor::benefit`]); 100 in no style or one without the curve.
    pub fn pair_percent(&self, content: &Content, style: Option<WeaponSkillId>) -> u32 {
        let Some(id) = style else {
            return 100;
        };
        let table = content.weapon_skills();
        let def = table.skill(id);
        let Some(style) = &def.style else {
            return 100;
        };
        let value = self.weapon_skills.value(id);
        let by = match self.rare().talents.is_empty() {
            true => 0,
            false => {
                let offence = &self.talent_mods(content).offence;
                offence.weapon_benefit(&def.id, def.role, value).1
            }
        };
        style.pair_percent(TalentMods::raised(value, by))
    }
}
