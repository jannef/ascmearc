//! The `weapon_skills` and `attacks` layers: the player's values and ready attacks.

use super::*;

/// How far the marks are toward the skill's automatic roll (its `auto_at`), in whole percent;
/// `None` for a skill not held.
pub(super) fn progress_percent(view: &PerceptionView<'_>, id: WeaponSkillId) -> Option<u32> {
    let table = view.content().weapon_skills();
    let (marks, auto_at) = view.own_weapon_skills().progress(table, id)?;
    Some(u32::try_from(u64::from(marks) * 100 / u64::from(auto_at.max(1))).unwrap_or(100))
}

/// The player's weapon skills and fighting styles they hold, in file order, with their values
/// and how far toward the automatic roll (`Long blades 20 (40%)`), and the styles they fight in
/// now marked (`Duelist 10 (0%), in use`).
pub(super) fn weapon_skill_rows(view: &PerceptionView<'_>) -> Vec<String> {
    ranked_rows(view, |_| true)
}

/// The player's skills of the weapon skill table that `pick` takes and that they hold, in file
/// order, with their values and progress, the styles in use marked.
pub(super) fn ranked_rows(
    view: &PerceptionView<'_>,
    pick: impl Fn(WeaponSkillId) -> bool,
) -> Vec<String> {
    let skills = view.own_weapon_skills();
    let in_use = view.own_styles_in_use();
    let table = view.content().weapon_skills();
    (table.ids())
        .filter(|&(id, _)| pick(id) && skills.holds(id))
        .map(|(id, def)| {
            let value = skills.value(id);
            let row = match progress_percent(view, id) {
                Some(percent) => format!("{} {value} ({percent}%)", def.name),
                None => format!("{} {value}", def.name),
            };
            if in_use.contains(&id) {
                format!("{row}, in use")
            } else {
                row
            }
        })
        .collect()
}

/// The player's attacks, one a line (`Main hand long sword: +4 to hit, 1d8+2 slashing`; see
/// [`Layer::Attacks`]).
pub(super) fn attack_rows(view: &PerceptionView<'_>) -> Vec<String> {
    (view.own_attacks().iter())
        .map(|a| {
            let content = view.content();
            let line = crate::messages::english_msg(content, &a.summary(content));
            let label = content.english_word(a.source.label(), "Bare");
            format!("{label} {}: {line}", a.english_name(content))
        })
        .collect()
}

/// The player's attacks for JSON: `source`, `kind`, `name`, `to_hit`, `damage` (the text the
/// screen shows), and `range` (null for a blow).
pub(super) fn attacks_json(view: &PerceptionView<'_>) -> Value {
    (view.own_attacks().iter())
        .map(|a| {
            json!({
                "source": a.source.id(),
                "kind": a.kind,
                "name": a.english_name(view.content()),
                "to_hit": a.to_hit,
                "damage": a.damage_text(view.content()),
                "range": a.range,
            })
        })
        .collect()
}
