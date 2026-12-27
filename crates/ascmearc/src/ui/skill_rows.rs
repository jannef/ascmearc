//! Everything the player is trained in, as the rows the Skills screen and the level-up screen's
//! rolls both draw: the skills under the headings of `data/skills.toml` (`[[group]]`), each
//! spell under its school's skill, then the weapon skills, the armour skills, and the fighting
//! styles. A row carries the headings it stands under ([`SkillRow::path`]); which of them a line
//! must repeat is [`super::paged_list::headings`]'s.

use super::paged_list::INDENT;
use super::text::{label, skills_screen as T, ui};
use ascmearc_simulation::content::{Section, WeaponSkillId};
use ascmearc_simulation::perception::PerceptionView;
use ascmearc_simulation::skills::MAX_VALUE;
use ascmearc_simulation::world::SkillRoll;

/// A skill, weapon skill, fighting style, or spell the player has.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SkillRow {
    /// What it stands under, outermost first (a heading, the skills above it, trained or not),
    /// then its own name.
    pub path: Vec<String>,
    /// Its data id: what `advance:` names.
    pub id: String,
    /// The weapon skill or fighting style it is, if it is one.
    pub weapon_skill: Option<WeaponSkillId>,
    pub value: u16,
    /// How practised it is, in quarters (0 to 4).
    pub progress: u8,
    /// A fighting style the player fights or casts in now.
    pub in_use: bool,
    /// A skill's one-line description (empty for the rest).
    pub description: String,
    /// The level-up roll on it; none for a spell at the top value.
    pub roll: Option<SkillRoll>,
}

impl SkillRow {
    pub fn name(&self) -> &str {
        self.path.last().map_or("", String::as_str)
    }

    /// The columns its name stands in: a step for each skill above it.
    pub fn indent(&self) -> usize {
        INDENT * (self.path.len() - 2)
    }
}

/// Every row, in the order both screens list them.
pub fn skill_rows(view: &PerceptionView<'_>) -> Vec<SkillRow> {
    let content = view.content();
    let (own, spells) = (view.own_skills(), view.own_spells());
    let mut rows = Vec::new();
    for group in content.skill_groups() {
        for &(skill, parent) in &group.skills {
            let def = content.skill(skill);
            let mut path = vec![label(content.skill_group_phrase(group))];
            path.extend(parent.map(|p| label(content.skill_phrase(p))));
            path.push(label(content.skill_phrase(skill)));
            if let Some(s) = own.iter().find(|s| s.skill == skill) {
                rows.push(SkillRow {
                    path: path.clone(),
                    id: def.id.clone(),
                    weapon_skill: None,
                    value: s.value,
                    progress: s.progress,
                    in_use: false,
                    description: super::text::description("skill", &def.id),
                    roll: view.skill_roll(skill),
                });
            }
            for &spell in &spells {
                let known = content.spell_of(spell).zip(view.own_spell(spell));
                let Some((spell_def, known)) = known.filter(|(d, _)| d.school.id() == def.id)
                else {
                    continue;
                };
                let value = u16::from(known.value);
                let mut path = path.clone();
                path.push(label(content.spell_phrase(spell_def)));
                rows.push(SkillRow {
                    path,
                    id: spell_def.id.clone(),
                    weapon_skill: None,
                    value,
                    progress: view.own_spell_progress(spell).unwrap_or(0),
                    in_use: false,
                    description: String::new(),
                    roll: view.spell_roll(spell).filter(|_| value < MAX_VALUE),
                });
            }
        }
    }
    let (held, in_use) = (view.own_weapon_skills_held(), view.own_styles_in_use());
    for (section, heading) in [
        (Section::Weapons, T::WEAPONS),
        (Section::Armour, T::ARMOUR),
        (Section::Styles, T::STYLES),
    ] {
        for s in &held {
            let def = content.weapon_skills().skill(s.skill);
            if def.role.section() == section {
                rows.push(SkillRow {
                    path: vec![ui(heading), label(content.weapon_skill_phrase(s.skill))],
                    id: def.id.clone(),
                    weapon_skill: Some(s.skill),
                    value: s.value,
                    progress: s.progress,
                    in_use: in_use.contains(&s.skill),
                    description: String::new(),
                    roll: view.weapon_skill_roll(s.skill),
                });
            }
        }
    }
    rows
}
