//! What a class, a race, or a birth sign makes easy and hard to learn (its skill affinities,
//! `ascmearc_simulation::content::Affinities`), in words, as creation and the Talents page say it:
//! "Easy to learn: stealth, steal". The numbers are the level-up screen's (`level_up_screen`)
//! and the wiki's. The words are `assets/lang/en/ui/affinity_lines.toml`.

use super::text::{UiText, affinity_lines as T, ui, ui_with, word};
use ascmearc_simulation::character::Character;
use ascmearc_simulation::content::{Affinities, AffinityGroup, Content, Learnt};
use ascmearc_simulation::lang::Arg;

/// A line of what `affinities` make easy, then one of what they make hard, the most so first:
/// as many of each as fit in `width`. No line for none.
pub(super) fn affinity_lines(
    content: &Content,
    affinities: &[&Affinities],
    width: i32,
) -> Vec<String> {
    let mut rows: Vec<(Learnt, i32)> = affinities.iter().flat_map(|a| a.iter()).collect();
    rows.sort_by_key(|&(_, value)| std::cmp::Reverse(value.abs()));
    [(T::EASY, true), (T::HARD, false)]
        .into_iter()
        .filter_map(|(text, easy)| {
            let of_kind = rows.iter().filter(|&&(_, value)| (value > 0) == easy);
            fitted(text, of_kind.map(|&(l, _)| name(content, l)), width)
        })
        .collect()
}

/// What a birth sign gives its born in skills: what it trains, then its [`affinity_lines`].
pub(super) fn sign_lines(content: &Content, character: &Character, width: i32) -> Vec<String> {
    let parts = character.sign.as_ref();
    let Some((animal, element)) = parts.and_then(|s| content.horoscope().parts(s)) else {
        return Vec::new();
    };
    let trained = (animal.skills.iter().chain(&element.skills))
        .map(|&(id, _)| word(content.skill_phrase(id), "bare"));
    let mut lines: Vec<String> = fitted(T::TRAINED, trained, width).into_iter().collect();
    lines.extend(affinity_lines(
        content,
        &[&animal.affinity, &element.affinity],
        width,
    ));
    lines
}

/// `text` with as many of `names` as fit in `width`; `None` without any.
fn fitted(text: UiText, names: impl Iterator<Item = String>, width: i32) -> Option<String> {
    let line = |list: &str| ui_with(text, &[("skills", Arg::text(list))]);
    let mut list = String::new();
    for name in names {
        let longer = match list.is_empty() {
            true => name,
            false => format!("{list}, {name}"),
        };
        if !list.is_empty() && line(&longer).chars().count() as i32 > width {
            break;
        }
        list = longer;
    }
    (!list.is_empty()).then(|| line(&list))
}

fn name(content: &Content, learnt: Learnt) -> String {
    match learnt {
        Learnt::Skill(id) => word(content.skill_phrase(id), "bare"),
        Learnt::Weapon(id) => word(content.weapon_skill_phrase(id), "bare"),
        Learnt::Group(group) => ui(match group {
            AffinityGroup::All => T::ALL,
            AffinityGroup::Melee => T::MELEE,
            AffinityGroup::Missile => T::MISSILE,
            AffinityGroup::Armour => T::ARMOUR,
            AffinityGroup::Styles => T::STYLES,
            AffinityGroup::Schools => T::SCHOOLS,
        }),
    }
}
