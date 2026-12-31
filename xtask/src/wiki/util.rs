//! The helpers two or more tables share: glyphs, yes/no, capitals, table cells, articles,
//! numbers (signs, ordinals, factors, percentages), damage, durations, and the terms' anchors
//! and links. A helper one topic alone uses stays in its module.

use ascmearc_simulation::content::{Content, DamageTypeId, NORMAL_SPEED, TraitId};
use ascmearc_simulation::dice::Roll;
use ascmearc_simulation::stats::Stat;
use ascmearc_simulation::time::Duration;
use std::sync::{Arc, LazyLock};

/// The built-in content, whose English the wiki says core's words in, and which the tests share.
pub(crate) fn builtin() -> &'static Arc<Content> {
    static CONTENT: LazyLock<Arc<Content>> =
        LazyLock::new(|| Arc::new(ascmearc_assets::content().expect("content loads")));
    &CONTENT
}

/// A stat's name as a label: `Strength`.
pub(super) fn stat_name(stat: impl std::borrow::Borrow<Stat>) -> String {
    builtin().english_word(stat.borrow().name(), "Bare")
}

/// A stat's abbreviation: `St`.
pub(super) fn stat_abbrev(stat: impl std::borrow::Borrow<Stat>) -> String {
    builtin().english_word(stat.borrow().abbrev(), "bare")
}

/// A span of time in words: `2 hours and 30 minutes`.
pub(super) fn time_words(duration: Duration) -> String {
    builtin().english_word(duration.spoken(), "bare")
}

/// A span of time in words to the second: `15 minutes and 45 seconds` (the game's own words,
/// [`time_words`], drop the seconds once it is a minute or more).
pub(super) fn exact_time_words(duration: Duration) -> String {
    let seconds = duration.as_seconds() % 60;
    if seconds == 0 || duration.as_seconds() < 60 {
        return time_words(duration);
    }
    format!(
        "{} and {}",
        time_words(Duration::seconds(duration.as_seconds() - seconds)),
        time_words(Duration::seconds(seconds))
    )
}

/// A word core picks (a message id: a hunger's name, how hurt a creature looks) in English in
/// `form`.
pub(super) fn word(id: ascmearc_simulation::lang::MessageId, form: &str) -> String {
    builtin().english_word(id, form)
}

/// A spell ladder in words: `Intelligence 13: 3d6, 16: 4d6`.
pub(super) fn ladder_words(ladder: &ascmearc_simulation::content::SpellLadder) -> String {
    ladder.words(builtin())
}

/// Only where `ladder`'s rungs start, as the wiki prints them: `Presence 14, 18, 22` (a ladder
/// whose values say nothing, a familiar spell's).
pub(super) fn ladder_scores(ladder: &ascmearc_simulation::content::SpellLadder) -> String {
    let scores: Vec<String> = ladder.rungs.iter().map(|(at, _)| at.to_string()).collect();
    let stat = builtin().english_word(ladder.stat.name(), "Bare");
    format!("{stat} {}", scores.join(", "))
}

pub(super) fn glyph(c: char) -> String {
    if c == ' ' {
        "(blank)".into()
    } else {
        format!("`{c}`")
    }
}

/// The trait the tables spell as `id`: a word no file of `data/traits/` declares is a bug here.
pub(super) fn the_trait(content: &Content, id: &str) -> TraitId {
    (content.trait_id(id))
        .unwrap_or_else(|| panic!("the wiki names a trait `{id}` no file declares"))
}

/// `values` a table of what a skill's value gives shows: those below the most a skill reaches,
/// then that ([`ascmearc_simulation::skills::RollRules::most`]).
pub(super) fn up_to_cap(content: &Content, values: &[u16]) -> Vec<u16> {
    let most = u16::from(content.skill_rolls().most);
    (values.iter().copied().filter(|&v| v < most))
        .chain([most])
        .collect()
}

pub(super) fn yes(b: bool) -> &'static str {
    if b { "yes" } else { "no" }
}

/// `12920` as `12,920`.
pub(super) fn thousands(n: u32) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// A name for a player-facing table, first letter capitalized: the game's own helper.
pub(super) use ascmearc_simulation::text::capitalized as capital;

/// A percentage, `p` in percent, as every table writes one: `0%`, `25%`, `12.5%`, `0.35%`; a
/// tenth from 1% up and two significant digits below, trailing zeros left out, and `under
/// 0.0001%` for a chance that rounds to nothing.
pub(super) fn percent(p: f64) -> String {
    if p <= 0.0 {
        return "0%".into();
    }
    if p < 0.0001 {
        return "under 0.0001%".into();
    }
    let decimals = if p >= 1.0 {
        1
    } else {
        (-p.log10()).floor() as usize + 2
    };
    let text = format!("{p:.decimals$}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    format!("{text}%")
}

/// `part` of `of` as a [`percent`].
pub(super) fn percent_of(part: u32, of: u32) -> String {
    percent(f64::from(part) * 100.0 / f64::from(of))
}

/// A per mille chance as a [`percent`].
pub(super) fn per_mille(n: u32) -> String {
    percent(f64::from(n) / 10.0)
}

/// Free text for a table cell: command-line flags (`--seed`) as code, so they keep both hyphens,
/// and `|` escaped.
pub(super) fn table_text(text: &str) -> String {
    text.split(' ')
        .map(|word| match word.strip_prefix("--") {
            Some(flag) if !flag.is_empty() => format!("`--{flag}`"),
            _ => word.replace('|', "\\|"),
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// `a` or `an` for a noun: the game's own helper.
pub(super) use ascmearc_simulation::text::article;

/// A signed number with a real minus sign: `+1`, `−1`.
pub(super) fn signed(n: i32) -> String {
    if n < 0 {
        format!("\u{2212}{}", -n)
    } else {
        format!("+{n}")
    }
}

/// A score or a worth with its sign (a real minus), 0 bare.
pub(super) fn signed_or_zero(n: i32) -> String {
    if n == 0 { "0".into() } else { signed(n) }
}

/// `1st`, `2nd`, `3rd`, `5th`, `11th`, `21st`.
pub(super) use ascmearc_lang::en::ordinal;

/// `percent` as a factor: `1`, `0.75`, `1.25`, `1.5`.
pub(super) fn factor(percent: i64) -> String {
    let text = format!("{}.{:02}", percent / 100, percent % 100);
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// A multiplier in percent as a factor with a times sign: `×0.3`, `×1`, `×15`.
pub(super) fn times(percent: u32) -> String {
    let whole = percent / 100;
    match percent % 100 {
        0 => format!("×{whole}"),
        r if r % 10 == 0 => format!("×{whole}.{}", r / 10),
        r => format!("×{whole}.{r:02}"),
    }
}

/// Damage dice with `bonus` added to every roll, its own fixed bonus included, with a real minus
/// sign: `1d4`, `1d3−1`, `1d8+3` (a `1d8+2` bow and +1).
pub(super) fn damage_text(dice: Roll, bonus: i32) -> String {
    let total = dice.bonus() + bonus;
    if dice.is_fixed() {
        return total.max(0).to_string();
    }
    let base = dice
        .plus(-dice.bonus())
        .to_string()
        .replace('-', "\u{2212}");
    match total {
        0 => base,
        n => format!("{base}{}", signed(n)),
    }
}

/// How long an action of energy price `price` takes at normal speed (the player's,
/// [`NORMAL_SPEED`]): `6 seconds`, `5.4 seconds`, `45 minutes`.
pub(super) fn at_normal_pace(price: i64) -> String {
    at_speed(price, NORMAL_SPEED)
}

/// How long an action of energy price `price` takes an actor of `speed` (it
/// gains its speed in energy a second), to a tenth of a second under a minute: `6 seconds`,
/// `7.5 seconds`, `45 minutes`, to the second above it: `15 minutes and 45 seconds`.
pub(super) fn at_speed(price: i64, speed: u32) -> String {
    let speed = i64::from(speed.max(1));
    let tenths = (price * 10 + speed / 2) / speed;
    if tenths % 10 != 0 && tenths < 600 {
        return format!("{}.{} seconds", tenths / 10, tenths % 10);
    }
    // Up to a minute, the whole seconds are the rounded tenths' (8.97 is 9, not 8; 59.97 is 60).
    let seconds = match tenths <= 600 {
        true => u64::try_from(tenths / 10).unwrap_or(0),
        false => u64::try_from(price.div_euclid(speed)).unwrap_or(0),
    };
    exact_time_words(Duration::seconds(seconds))
}

/// A kind of term a generated table defines, one row each: the page the table is on and the
/// prefix of its rows' anchors (`status-staggered`, `skill-open-lock`). Prose links a row as
/// `[Staggered](status-list.md#status-staggered)`; the term map (`wiki/TERMS.md`) lists them.
#[derive(Clone, Copy)]
pub(super) enum Term {
    Ability,
    /// An Alchemy recipe: on the brewing page.
    Brew,
    /// A caster style (Sniper, Toucher, Battle caster) and its abilities: on the schools page,
    /// not the fighting styles'.
    CasterStyle,
    CasterStyleAbility,
    Creature,
    Damage,
    Disease,
    /// A faith: on the character page, where creation chooses it.
    Faith,
    Herb,
    ItemClass,
    /// A land of the overworld's local areas: on the overworld page.
    Land,
    Potion,
    /// A use of the priest's prayer (disease, wounds, ...): on the prayer page.
    PrayerUse,
    Race,
    /// A profession's recipe: on the crafting page.
    Recipe,
    Resource,
    Room,
    School,
    Scroll,
    Skill,
    Spell,
    Stance,
    Stat,
    Status,
    Style,
    StyleAbility,
    Talent,
    Terrain,
    Trap,
    WeaponAbility,
    WeaponSkill,
}

impl Term {
    /// The page whose table defines it, and its anchors' prefix.
    fn place(self) -> (&'static str, &'static str) {
        match self {
            Term::Ability => ("abilities.md", "ability"),
            Term::Brew => ("recipes-alchemy.md", "brew"),
            Term::CasterStyle => ("schools.md", "style"),
            Term::CasterStyleAbility => ("schools.md", "style-ability"),
            Term::Creature => ("creatures.md", "creature"),
            Term::Damage => ("damage-types.md", "damage"),
            Term::Disease => ("diseases.md", "disease"),
            Term::Faith => ("character.md", "faith"),
            Term::Herb => ("herbs.md", "herb"),
            Term::ItemClass => ("objects.md", "class"),
            Term::Land => ("overworld.md", "land"),
            Term::Potion => ("potions.md", "potion"),
            Term::PrayerUse => ("prayer.md", "prayer"),
            Term::Race => ("races.md", "race"),
            Term::Recipe => ("crafting.md", "recipe"),
            Term::Resource => ("resources.md", "resource"),
            Term::Room => ("special-rooms.md", "room"),
            Term::School => ("schools.md", "school"),
            Term::Scroll => ("scrolls.md", "scroll"),
            Term::Skill => ("skills.md", "skill"),
            Term::Spell => ("magic.md", "spell"),
            Term::Stance => ("stances.md", "stance"),
            Term::Stat => ("stats.md", "stat"),
            Term::Status => ("status-list.md", "status"),
            Term::Style => ("fighting-styles.md", "style"),
            Term::StyleAbility => ("fighting-styles.md", "style-ability"),
            Term::Talent => ("talents.md", "talent"),
            Term::Terrain => ("terrain.md", "terrain"),
            Term::Trap => ("traps.md", "trap"),
            Term::WeaponAbility => ("weapon-skills.md", "weapon-ability"),
            Term::WeaponSkill => ("weapon-skills.md", "weapon-skill"),
        }
    }

    fn anchor_id(self, id: &str) -> String {
        let id = id.to_lowercase().replace(['_', ' ', '+'], "-");
        let prefix = self.place().1;
        // `potion_of_healing` is `potion-of-healing`, not `potion-potion-of-healing`.
        if id
            .strip_prefix(prefix)
            .is_some_and(|rest| rest.starts_with('-'))
        {
            id
        } else {
            format!("{prefix}-{id}")
        }
    }
}

/// A row's name with the anchor prose links to: `<a id="status-staggered"></a>Staggered`.
pub(super) fn anchored(term: Term, id: &str, name: &str) -> String {
    format!("<a id=\"{}\"></a>{name}", term.anchor_id(id))
}

/// A link to the row that defines a term: `[Staggered](status-list.md#status-staggered)`.
pub(super) fn link(term: Term, id: &str, name: &str) -> String {
    format!("[{name}]({}#{})", term.place().0, term.anchor_id(id))
}

/// A damage type's name linked to its row: `[fire](damage-types.md#damage-fire)`.
pub(super) fn damage_link(content: &Content, kind: DamageTypeId) -> String {
    let def = content.damage_type(kind);
    link(Term::Damage, &def.id, &def.name)
}

/// A stat's name linked to its row: `[Toughness](stats.md#stat-toughness)`.
pub(super) fn stat_link(stat: Stat) -> String {
    link(Term::Stat, &stat_name(stat), &stat_name(stat))
}

/// The line above a table whose columns are the stats' abbreviations, so a reader meets
/// "To" and "Pr" spelled out: "**St** Strength, **Dx** Dexterity, …", and a blank line.
pub(super) fn stat_key() -> String {
    let names: Vec<String> = (Stat::ALL.iter())
        .map(|&s| format!("**{}** {}", stat_abbrev(s), stat_link(s)))
        .collect();
    format!("Stats: {}.\n\n", names.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_written_as_every_table_writes_them() {
        assert_eq!(thousands(12_920), "12,920");
        let percents = [0.0, 0.00001, 25.0, 12.5, 0.35].map(percent);
        assert_eq!(percents, ["0%", "under 0.0001%", "25%", "12.5%", "0.35%"]);
        assert_eq!(
            [signed(1), signed(-1), signed_or_zero(0)],
            ["+1", "\u{2212}1", "0"]
        );
        assert_eq!(
            [factor(100), factor(75), factor(125)],
            ["1", "0.75", "1.25"]
        );
        assert_eq!([times(30), times(100), times(1500)], ["×0.3", "×1", "×15"]);
        assert_eq!(table_text("--seed a|b"), "`--seed` a\\|b");
    }

    #[test]
    fn a_time_that_rounds_up_to_a_whole_second_says_that_second() {
        // 8.97 seconds is 9.0 to the tenth: never the 8 its whole seconds round down to.
        assert_eq!(at_speed(8970, 1000), "9 seconds");
    }

    #[test]
    fn a_time_that_rounds_up_to_a_minute_says_a_minute() {
        // 59.97 seconds is 60.0 to the tenth: a minute, not the 59 seconds it rounds down to.
        let minute = super::time_words(ascmearc_simulation::time::Duration::seconds(60));
        assert_eq!(at_speed(59_970, 1000), minute);
    }
}
