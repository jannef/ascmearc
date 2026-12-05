//! What the magic talents do, in the wiki's words (`ascmearc_core::talent::MagicEffect`, #1495): one
//! arm a variant, beside the area's enum and sum in `ascmearc-core/src/talent/magic.rs`.

use super::{spell_mod_text, spell_text};
use crate::wiki::util::signed;
use ascmearc_core::content::Content;
use ascmearc_core::talent::MagicEffect;

/// The name of weapon skill `id` as the wiki writes it, its id if the content lacks it.
fn weapon_skill_name(content: &Content, id: &str) -> String {
    let table = content.weapon_skills();
    table
        .id(id)
        .map_or_else(|| id.to_string(), |s| table.skill(s).name.clone())
}

/// The shields by the armour skill each names: "Light armour for a buckler or a small shield,
/// Heavy armour for a large shield or a tower shield".
fn shields_by_skill(content: &Content) -> String {
    let shields: Vec<_> = (crate::wiki::order::objects(content).into_iter())
        .map(|(_, o)| o)
        .filter(|o| o.bash.is_some())
        .filter_map(|o| o.armour_skill.map(|skill| (skill, o.name.as_str())))
        .collect();
    let table = content.weapon_skills();
    let mut skills: Vec<_> = shields.iter().map(|&(skill, _)| skill).collect();
    skills.sort_unstable();
    skills.dedup();
    let each = skills.into_iter().map(|skill| {
        let names: Vec<String> = (shields.iter())
            .filter(|&&(s, _)| s == skill)
            .map(|&(_, name)| format!("a {name}"))
            .collect();
        format!("{} for {}", table.skill(skill).name, or_list(&names))
    });
    each.collect::<Vec<_>>().join(", ")
}

/// `a`, `a or b`, `a, b, or c`.
fn or_list(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [a, b] => format!("{a} or {b}"),
        [rest @ .., last] => format!("{}, or {last}", rest.join(", ")),
    }
}

/// What `effect` does, as the talents' tables say it.
pub(super) fn text(content: &Content, effect: &MagicEffect) -> String {
    let percent = |v: i32| format!("{} %", signed(v));
    match effect.clone() {
        MagicEffect::ManaRegenPercent { value } => {
            format!("mana regeneration pace {}", percent(value))
        }
        MagicEffect::MaxManaPercent { value } => {
            format!(
                "maximum [mana](mana.md#how-much-mana-you-have) {}",
                percent(value)
            )
        }
        MagicEffect::MaxManaPerLevels {
            per_levels,
            at_least,
        } => format!("+1 maximum mana per {per_levels} levels, at least +{at_least}"),
        MagicEffect::ManaRestingPercent { value } => {
            format!("mana regeneration pace while resting {}", percent(value))
        }
        MagicEffect::ManaCostPercent { value } => format!(
            "abilities' mana costs {} (rounded to the nearest, at least 1)",
            percent(value)
        ),
        MagicEffect::RodCostPercent { value } => format!(
            "rods' mana costs {} (rounded to the nearest, at least 1), before other cuts",
            percent(value)
        ),
        MagicEffect::BloodMagic { hp, mana } => format!(
            "active (the time of a wait): give {hp} hit points (never your last) for {mana} \
             mana, up to your maximum; not while your mana is full"
        ),
        MagicEffect::ReadPercent { value } => format!("reading time {}", percent(value)),
        MagicEffect::Study {
            bonus,
            percent: time,
        } => {
            let mut parts = Vec::new();
            if bonus != 0 {
                parts.push(format!("study check {}", signed(bonus)));
            }
            if time != 0 {
                parts.push(format!("study time {}", percent(time)));
            }
            parts.join(", ")
        }
        MagicEffect::ScrollKept { chance } => {
            format!("a {chance} % chance a scroll you read is not used up")
        }
        MagicEffect::SparesSelf => {
            "your own bursts, a scroll's or a spell's, never catch you".to_string()
        }
        MagicEffect::PotionKept { chance } => {
            format!("a {chance} % chance a potion you drink is not used up")
        }
        MagicEffect::Cackle { degrees, noise } => {
            let hexes: Vec<String> = (content.hex_statuses().iter())
                .map(|&s| content.status(s).name.clone())
                .collect();
            format!(
                "active (the time of a spell; no mana, cooldown, or check, as often as you like): \
                 a cackle, a voice of loudness {noise}; every hex you laid ({}) on a creature you \
                 see grows {degrees} degree{}, up to its maximum, and its degree's time starts \
                 again (one at its maximum only starts again). Another's hex and a creature out \
                 of sight are untouched. With no creature in sight under a hex of yours it is \
                 refused, with no time spent",
                hexes.join(", "),
                if degrees == 1 { "" } else { "s" },
            )
        }
        MagicEffect::Spell { spell } => (content.spell_id(&spell))
            .map(|id| content.spell(id))
            .map_or_else(|| spell.clone(), |def| spell_text(content, def)),
        MagicEffect::SpellMod(spec) => spell_mod_text(content, &spec, false),
        MagicEffect::SpellType { arc_chance, when } => format!(
            "your {} spells arc {arc_chance} % of the time",
            when.join(", ")
        ),
        MagicEffect::SpellManaPercent { value } => {
            format!("your spells' mana {} (at least 1)", percent(value))
        }
        MagicEffect::HexTithe { per_levels } => format!(
            "when a creature dies under a hex you laid, whoever killed it, your mana rises by its \
             level divided by {per_levels} (rounded down, at least 1), never past your maximum"
        ),
        MagicEffect::Knock { mana } => format!(
            "active (aimed in a direction, for {mana} mana, the time of a spell): the lock of \
             the locked door or shut chest there springs open; nothing opens and no trap \
             springs. Where nothing locked stands it is refused, with no time or mana spent"
        ),
        MagicEffect::Scribe { mana_times } => format!(
            "active (a spell you know, from the scribe list): on the first [blank \
             scroll](scrolls.md#writing-scrolls) you carry, a scroll of the spell is written, for \
             {mana_times} times the spell's mana (what casting it would cost before Frugal \
             caster's cut; Frugal caster then cuts the whole) and as many turns of writing as a \
             study of the spell takes (Quick study does not shorten it). The mana is spent and \
             the blank used up only at the end; interrupted, nothing is spent. Refused, with no \
             time spent, without a blank scroll or the mana"
        ),
        MagicEffect::SpellHandWeapon { skill } => {
            let kind = skill.as_deref().map_or_else(
                || {
                    let skills = content.weapon_skills();
                    let names: Vec<String> = (skills.ids())
                        .filter(|&(id, _)| ascmearc_core::talent::frees_a_hand(content, id))
                        .map(|(_, def)| def.name.clone())
                        .collect();
                    format!("your chosen weapon skill ({})", or_list(&names))
                },
                |id| weapon_skill_name(content, id),
            );
            format!(
                "a hand holding a weapon of {kind} counts as a [free \
                 hand](spellcasting.md#the-free-hand) for a spell's gesture"
            )
        }
        MagicEffect::SpellHandShield { value } => format!(
            "a hand holding a shield counts as a [free hand](spellcasting.md#the-free-hand) for \
             a spell's gesture while your value in the shield's own [armour \
             skill](weapon-skills.md#armour-skills) is {value} or more ({})",
            shields_by_skill(content)
        ),
    }
}
