//! Skills: what each does and trains on, what it gives by value, who trains
//! it, the provisional increase curve, the odds of stealing, how long an
//! intimidated foe flees (Intimidate), and what foraging finds.

use super::util::{
    Term, anchored, capital, factor, link, percent, percent_of, signed, signed_or_zero,
};
use ascmearc_simulation::burden::Burden;
use ascmearc_simulation::check::{CONTEST_WAYS, contest_ways, ways};
use ascmearc_simulation::content::{
    Affinities, AffinityGroup, Content, Learnt, OptionalSkill, RecipeCount, SkillDef, Stance,
    TalentEffect, Theft, Trait,
};
use ascmearc_simulation::dice::Dice;
use ascmearc_simulation::skills::{Effect, SkillId, Use};
use ascmearc_simulation::stats::Stat;
use ascmearc_simulation::talent::{CraftEffect, StealthEffect};
use std::fmt::Write as _;

/// This topic's generated files: name and table (`super::generate`).
pub(super) const TABLES: &[(&str, super::Table)] = &[
    ("fletching.md", fletching),
    ("foraging.md", foraging),
    ("skills.md", skills),
    ("skill-benefits.md", skill_benefits),
    ("skill-dodging.md", skill_dodging),
    ("skill-resist.md", skill_resist),
    ("skill-grants.md", skill_grants),
    ("skill-ladder.md", skill_ladder),
    ("skill-halving.md", skill_halving),
    ("skill-rolls.md", skill_rolls),
    ("affinities-classes.md", class_affinities),
    ("affinities-races.md", race_affinities),
    ("affinities-signs.md", sign_affinities),
    ("noticing.md", noticing),
    ("stealing.md", stealing),
    ("shop-theft.md", shop_theft),
    ("feinting.md", feinting),
    ("intimidating.md", intimidating),
    ("marking.md", marking),
    ("heal-targets.md", heal_targets),
];

/// Every skill, a table for each heading of the Skills screen, in its order: what kind it is,
/// what it is about, what it gives (the benefits table has the numbers), and when it earns a
/// training mark (with the chance).
pub(super) fn skills(content: &Content) -> String {
    by_group(content, SKILLS_HEAD, |out, skill| {
        let gives: Vec<String> = (skill.benefits.iter())
            .map(|b| match gated_effect(b.effect) {
                true => format!("{} (**trained only**)", effect_name(b.effect)),
                false => effect_name(b.effect).to_string(),
            })
            .collect();
        let gives = if gives.is_empty() {
            "nothing yet".to_string()
        } else {
            gives.join("; ")
        };
        // A school skill's marks come from its own school's spells alone.
        let school = (skill.benefits.iter()).any(|b| b.effect == Effect::School);
        let trains: Vec<String> = (skill.marks.iter())
            .map(|m| match (school, m.on) {
                (true, Use::Cast) => format!("casting a spell of its school ({}%)", m.chance),
                (true, Use::Study) => {
                    format!("reading a grimoire of its school through ({}%)", m.chance)
                }
                _ => format!("{} ({}%)", m.on.describe(), m.chance),
            })
            .collect();
        let trains = if trains.is_empty() {
            "nothing yet".to_string()
        } else {
            trains.join("; ")
        };
        let _ = writeln!(
            out,
            "| {} | {} | {} | {gives} | {trains} |",
            anchored(Term::Skill, &skill.id, &skill.name),
            skill.kind.name(),
            skill.description
        );
    })
}

const SKILLS_HEAD: &str =
    "| Skill | Kind | What it is about | Gives | Trains on |\n|---|---|---|---|---|\n";

/// A table headed `head` for each heading of the Skills screen, under its name, `row` writing each
/// skill's rows in the screen's order.
fn by_group(content: &Content, head: &str, row: impl Fn(&mut String, &SkillDef)) -> String {
    let mut out = String::new();
    for group in content.skill_groups() {
        let _ = write!(out, "\n**{}**\n\n{head}", group.name);
        for &(skill, _) in &group.skills {
            row(&mut out, content.skill(skill));
        }
    }
    out
}

/// Whether `effect` is given only to those trained in its skill at all
/// (`Skills::trains_effect`: noticing in passing, identifying, disarming, picking, stealing, treating,
/// foraging): to the untrained, a magic item's bonus to the skill gives none of it.
pub(super) fn gated_effect(effect: Effect) -> bool {
    matches!(
        effect,
        Effect::Spot
            | Effect::Study
            | Effect::Freshness
            | Effect::Identify
            | Effect::IdentifyPotion
            | Effect::IdentifyMagic
            | Effect::Herbs
            | Effect::Disarm
            | Effect::Escape
            | Effect::Climb
            | Effect::Pick
            | Effect::Wedge
            | Effect::Steal
            | Effect::Feint
            | Effect::TalkPast
            | Effect::ThrowVoice
            | Effect::Heal
            | Effect::Tame
            | Effect::Forage
            | Effect::ManaRegen
            | Effect::MaxMana
            | Effect::Swim
    )
}

/// Whether everything `skill` gives is for those trained in it only (a skill suffix of it helps
/// them only).
pub(super) fn gated(skill: &ascmearc_simulation::content::SkillDef) -> bool {
    !skill.benefits.is_empty() && skill.benefits.iter().all(|b| gated_effect(b.effect))
}

/// What an effect does, in words.
fn effect_name(effect: Effect) -> &'static str {
    match effect {
        Effect::Dodge => "a Dodge bonus to Defence",
        Effect::Quiet => "steps and doors harder to hear (Quiet)",
        Effect::Listen => "keener hearing (Listen)",
        Effect::Search => "finding hidden things when you search, not traps",
        Effect::SearchReach => "searching farther around you",
        Effect::Spot => "noticing hidden things in passing, not traps",
        Effect::DetectTraps => "finding hidden traps, searching and in passing",
        Effect::Study => "learning spells from grimoires",
        Effect::Cast => "the Spellcraft check every cast makes: fewer miscasts",
        Effect::School => "learning and casting the spells of its school",
        Effect::Ward => "milder miscasts",
        Effect::Decipher => "reading a scroll you cannot simply read",
        Effect::Disarm => "disarming traps",
        Effect::Burden => "less slowdown from your load",
        Effect::Travel => "quicker journeys on the overworld",
        Effect::Forage => "foraging at all, and finding food more often",
        Effect::Bargain => "better prices in shops, and at a healer's or a sage's",
        Effect::Freshness => "telling how fresh food and corpses are",
        Effect::Identify => "now and then telling something you carry for what it is",
        Effect::IdentifyPotion => "now and then telling a potion or flask you carry for what it is",
        Effect::IdentifyMagic => "now and then telling a magic thing you carry for what it is",
        Effect::Herbs => "now and then a herb besides on a forage that finds something",
        Effect::Dig => "digging: more work a turn",
        Effect::Kick => "more Strength for kicking doors in",
        Effect::Hide => "staying unnoticed by watching eyes (Hide)",
        Effect::Lookout => "seeing those you meet on the overworld before they see you",
        Effect::Stalk => "going unseen by those you meet on the overworld",
        Effect::Evade => "slipping away from those you meet on the overworld",
        Effect::Steal => "stealing at all, and better",
        Effect::Feint => "feinting as you attack at all, and your feints fool foes more often",
        Effect::TalkPast => "talking your way past a party you meet on the overworld",
        Effect::ThrowVoice => "throwing your voice",
        Effect::Heal => "treating your bleeding, poison, and diseases",
        Effect::Tame => "taming beasts at all, and better",
        Effect::Escape => "slipping bonds",
        Effect::Climb => "out of a pit quicker",
        Effect::Sidestep => "avoiding a known trap you step onto",
        Effect::Fall => "a softer fall into a pit or through a floor",
        Effect::Pick => "picking locks",
        Effect::Intimidate => {
            "your threats and your war cry are harder to stand against, and a threat frightens longer"
        }
        Effect::SongDegrees => "your songs last longer",
        Effect::SongCraft => "your songs are harder to shake off",
        Effect::Wedge => "a door you wedge shut is harder to kick in",
        Effect::Craft => {
            "its craft: making its recipes, tempering or whittling, and salvaging the materials it works"
        }
        Effect::EnchantLevel => "the item level your enchanting rolls its magic at",
        Effect::Wade => "wading through water and marsh is quicker",
        Effect::Footing => "walking over rough ground (bush, reeds, rubble, ice) is quicker",
        Effect::SteadyEase => "less time lost when you are staggered",
        Effect::Swim => {
            "a plunge through the ice may hurt half as much, and a step in deep water goes as you meant it"
        }
        Effect::ManaRegen => "mana back faster",
        Effect::MaxMana => "a slightly larger mana pool (at most a fifth more)",
        Effect::Speed => "quicker in everything",
        Effect::Resist => "resisting the powers of creatures it stands above",
    }
}

/// The values the benefits table shows (the skill's value as a column, few enough to read).
const BENEFIT_VALUES: [u16; 6] = [0, 10, 20, 50, 100, 200];

/// What each skill's benefits give at a range of values, from the data, a table for each heading
/// of the Skills screen: one row per benefit, the skill named on its first row, the values as
/// columns.
pub(super) fn skill_benefits(content: &Content) -> String {
    let mut head = String::from("| Skill | Benefit |");
    for value in BENEFIT_VALUES {
        let _ = write!(head, " {value} |");
    }
    head.push_str("\n|---|---|");
    head.push_str(&"---:|".repeat(BENEFIT_VALUES.len()));
    head.push('\n');
    by_group(content, &head, |out, skill| {
        // Knowledge's resist is read above a creature's level, not at the value: its own table.
        // Bluff's Throw your voice gives no points, only the ability: nothing to tabulate.
        let benefits = (skill.benefits.iter())
            .filter(|b| !matches!(b.effect, Effect::Resist | Effect::ThrowVoice));
        for (i, b) in benefits.enumerate() {
            let name = if i == 0 {
                link(Term::Skill, &skill.id, &skill.name)
            } else {
                String::new()
            };
            let _ = write!(out, "| {name} | {} |", benefit_words(b.effect));
            for value in BENEFIT_VALUES {
                let _ = write!(out, " {} |", benefit_cell(b, value));
            }
            out.push('\n');
        }
    })
}

/// The highest value the Dodging table goes to.
const DODGING_TO: u16 = 200;

/// Every step of Dodging's benefits up to [`DODGING_TO`], in order of value: its ladders stand on
/// thresholds of their own, interleaved, which the benefits table's columns skip.
pub(super) fn skill_dodging(content: &Content) -> String {
    let skill = (content.skills().iter())
        .find(|s| s.id == "dodging")
        .expect("Dodging");
    let mut out = String::from("| Dodging | What improves | Now |\n|---:|---|---:|\n");
    for value in 1..=DODGING_TO {
        for b in &skill.benefits {
            if b.at(value) != b.at(value - 1) {
                let _ = writeln!(
                    out,
                    "| {value} | {} | {} |",
                    benefit_words(b.effect),
                    benefit_cell(b, value)
                );
            }
        }
    }
    out
}

/// A benefit's name in the benefits table.
fn benefit_words(effect: Effect) -> &'static str {
    match effect {
        Effect::Dodge => "Dodge",
        Effect::Quiet => "Quiet",
        Effect::Listen => "Listen",
        Effect::Search => "searching",
        Effect::SearchReach => "search reaches",
        Effect::Spot => "noticing",
        Effect::DetectTraps => "finding traps",
        Effect::Study => "study check",
        Effect::Cast => "casting check",
        Effect::School => "its school's learn and cast checks",
        Effect::Ward => "off a miscast's total",
        Effect::Decipher => "reading scrolls",
        Effect::Disarm => "disarming traps",
        Effect::Burden => "Burdened / Strained",
        Effect::Travel => "journeys",
        Effect::Forage => "foraging",
        Effect::Bargain => "prices",
        Effect::Freshness => "telling freshness, each hour",
        Effect::Identify => "identifying, each hour",
        Effect::IdentifyPotion => "telling potions, each hour",
        Effect::IdentifyMagic => "telling magic, each hour",
        Effect::Herbs => "a herb besides",
        Effect::Dig => "digging",
        Effect::Kick => "kicking doors in",
        Effect::Hide => "hide",
        Effect::Lookout => "lookout",
        Effect::Stalk => "their lookout",
        Effect::Evade => "slipping away",
        Effect::Steal => "stealing",
        Effect::Feint => "your feint roll",
        Effect::TalkPast => "talking past's difficulty",
        Effect::ThrowVoice => "throwing your voice",
        Effect::Heal => "treating",
        Effect::Tame => "taming",
        Effect::Escape => "slipping bonds",
        Effect::Climb => "a pit's climb",
        Effect::Sidestep => "avoiding a known trap",
        Effect::Fall => "a fall's damage",
        Effect::Pick => "picking locks",
        Effect::Intimidate => "threat's difficulty",
        Effect::SongDegrees => "song degrees",
        Effect::SongCraft => "song's difficulty",
        Effect::Wedge => "wedged door's sturdiness",
        Effect::Craft => "craft",
        Effect::EnchantLevel => "enchanting's item level",
        Effect::Wade => "wading's extra cost",
        Effect::Footing => "rough ground's extra cost",
        Effect::SteadyEase => "staggering's extra cost",
        Effect::Swim => "Swim check",
        Effect::ManaRegen => "mana back",
        Effect::MaxMana => "mana pool",
        Effect::Speed => "speed",
        Effect::Resist => "resisting",
    }
}

/// What a benefit gives at a value, as the benefits table says it.
fn benefit_cell(b: &ascmearc_simulation::skills::Benefit, value: u16) -> String {
    let n = b.at(value);
    match b.effect {
        _ if n == 0 => "—".to_string(),
        Effect::Dodge
        | Effect::Search
        | Effect::Spot
        | Effect::DetectTraps
        | Effect::Study
        | Effect::Cast
        | Effect::School
        | Effect::Decipher
        | Effect::Hide
        | Effect::Quiet
        | Effect::Listen
        | Effect::Lookout
        | Effect::Stalk
        | Effect::Evade
        | Effect::Steal
        | Effect::Feint
        | Effect::TalkPast
        | Effect::ThrowVoice
        | Effect::Heal
        | Effect::Tame
        | Effect::Disarm
        | Effect::Escape
        | Effect::Pick
        | Effect::Intimidate
        | Effect::SongDegrees
        | Effect::SongCraft
        | Effect::Wedge
        | Effect::Craft
        | Effect::Swim
        | Effect::Sidestep
        | Effect::Resist => format!("+{n}"),
        Effect::Climb if n == 1 => "halved".to_string(),
        Effect::Climb => "skipped".to_string(),
        Effect::Wade | Effect::Footing | Effect::SteadyEase => {
            format!("\u{2212}{n}%")
        }
        Effect::SearchReach => format!("+{n} cell{}", if n == 1 { "" } else { "s" }),
        Effect::Kick => format!("+{n} Strength"),
        Effect::Travel => format!("\u{2212}{n}%"),
        Effect::Ward | Effect::Fall => format!("\u{2212}{n}"),
        Effect::Bargain => format!("{n}% better"),
        Effect::Forage => format!("+{n}%"),
        Effect::Freshness
        | Effect::Identify
        | Effect::IdentifyPotion
        | Effect::IdentifyMagic
        | Effect::Herbs => format!("{n}%"),
        Effect::Dig => format!("+{n}%"),
        Effect::Speed | Effect::ManaRegen => format!("+{n}%"),
        Effect::MaxMana => format!("+{n} mana"),
        Effect::EnchantLevel => format!("item level {n}"),
        Effect::Burden => {
            let slowed = |b: Burden| factor(b.slow_eased(100, n));
            format!(
                "×{} / ×{}",
                slowed(Burden::Burdened),
                slowed(Burden::Strained)
            )
        }
    }
}

/// The margins the resist table shows: how far a skill's value stands above a creature's level.
const RESIST_MARGINS: [u16; 12] = [0, 1, 4, 5, 10, 15, 20, 25, 30, 35, 40, 60];

/// What the skills with the resist benefit (Knowledge) add to your check
/// against a creature's drain, a disease its attack carries, or its hold, by how far the skill's
/// value stands above the creature's level.
pub(super) fn skill_resist(content: &Content) -> String {
    let columns: Vec<(&str, &ascmearc_simulation::skills::Benefit)> = (content.skills().iter())
        .flat_map(|s| s.benefits.iter().map(move |b| (s.name.as_str(), b)))
        .filter(|(_, b)| b.effect == Effect::Resist)
        .collect();
    let mut out = String::from("| Above the creature's level |");
    for (name, _) in &columns {
        let _ = write!(out, " {name}: resisting |");
    }
    out.push_str("\n|---:|");
    out.push_str(&":---:|".repeat(columns.len()));
    out.push('\n');
    for margin in RESIST_MARGINS {
        let _ = write!(out, "| {margin} |");
        for (_, b) in &columns {
            let n = b.at(margin);
            let cell = if n == 0 {
                "—".to_string()
            } else {
                format!("+{n}")
            };
            let _ = write!(out, " {cell} |");
        }
        out.push('\n');
    }
    out
}

/// A skill's name, for the grants tables.
fn skill_name(content: &Content, id: SkillId) -> &str {
    &content.skill(id).name
}

/// What each race and each class trains, as dice (`1d6+4`), in the order New run offers them.
pub(super) fn skill_grants(content: &Content) -> String {
    let list = |grants: &[(SkillId, Dice)]| -> String {
        let parts: Vec<String> = (grants.iter())
            .map(|&(id, dice)| format!("{} `{dice}`", skill_name(content, id)))
            .collect();
        parts.join(", ")
    };
    // The optional skills, each by its dice and chance (the class's are rolled first, then the
    // race's).
    let optional = |skills: &[OptionalSkill]| -> String {
        let parts: Vec<String> = (skills.iter())
            .map(|o| {
                let name = skill_name(content, o.skill);
                format!("{name} `{}` ({} %)", o.dice, o.chance)
            })
            .collect();
        match parts.is_empty() {
            true => "-".into(),
            false => parts.join(", "),
        }
    };
    let mut out = String::from("| Race | Trains | May start with |\n|---|---|---|\n");
    for r in content.races().offered() {
        let mut trains = list(&r.skills);
        if !r.class_skill.is_zero() {
            if !trains.is_empty() {
                trains.push_str("; ");
            }
            let _ = write!(
                trains,
                "one of the class's skills `+{}`, picked at random",
                r.class_skill
            );
        }
        if trains.is_empty() {
            trains = "-".into();
        }
        let may = optional(&r.optional_skills);
        let _ = writeln!(out, "| {} | {trains} | {may} |", r.name);
    }
    out.push_str("\n| Class | Trains | May start with |\n|---|---|---|\n");
    for c in content.classes() {
        let may = optional(&c.optional_skills);
        let mut trains = list(&c.skills);
        if let Some(choice) = &c.skill_choice {
            let names: Vec<&str> = (choice.skills.iter())
                .map(|&id| skill_name(content, id))
                .collect();
            let _ = write!(
                trains,
                "; one of {} `{}`, picked at random",
                names.join(", "),
                choice.dice
            );
        }
        let _ = writeln!(out, "| {} | {trains} | {may} |", c.name);
    }
    out
}

/// How often a theft goes unnoticed, by the thief's edge: their Dexterity
/// modifier plus what their Steal skill gives, less the victim's Willpower modifier. The
/// contest's dice are the same on both sides, so only the difference counts.
pub(super) fn stealing(_content: &Content) -> String {
    let mut out = String::from("| Your edge | Unnoticed | Caught |\n|:---:|:---:|:---:|\n");
    for edge in -6..=10 {
        let won = contest_ways(edge, 0);
        let sign = if edge < 0 { "\u{2212}" } else { "+" };
        let _ = writeln!(
            out,
            "| {sign}{} | {} | {} |",
            edge.abs(),
            percent_of(won, CONTEST_WAYS),
            percent_of(CONTEST_WAYS - won, CONTEST_WAYS)
        );
    }
    out
}

/// How often a shopkeeper who sees the thief notices them (`data/rules/steal.toml`'s `[shop]`),
/// by the thief's passive.
pub(super) fn shop_theft(content: &Content) -> String {
    let rules = content.steal().shop;
    let base = content.surprise().notice.map_or(0, |n| n.base);
    let keeper = content.creature(content.creature_id("shopkeeper").expect("a shopkeeper"));
    let will = keeper.stats.modifier(Stat::Willpower);
    let need = |theft| rules.needed(theft, base, 0);
    let mut out = format!(
        "The shopkeeper notices you on this number + your passive or more: {} for a thing on the \
         floor, {} for one in a case, {} for what they carry, {} for a step with stolen goods. \
         What your Steal gives is added too, but not for a step. The lock of a case needs {} on \
         2d12 + your Dexterity modifier + your Open lock.\n\n\
         How often a human shopkeeper (Willpower modifier {}) notices you, by your passive (and, but \
         for a step, your Steal):\n\n\
         | You have | Floor | Case | What they carry | A step |\n\
         |:---:|:---:|:---:|:---:|:---:|\n",
        need(Theft::Display),
        need(Theft::Case),
        need(Theft::Keeper),
        need(Theft::Step),
        rules.lock,
        signed_or_zero(will),
    );
    for hidden in (-9..=15).step_by(3) {
        let _ = write!(out, "| {} |", signed_or_zero(hidden));
        for theft in [Theft::Display, Theft::Case, Theft::Keeper, Theft::Step] {
            let noticed = ways(will, rules.needed(theft, base + hidden, 0));
            let _ = write!(out, " {} |", percent_of(noticed, 144));
        }
        out.push('\n');
    }
    out
}

/// How often a feint staggers its foe (Bluff; `data/rules/feint.toml`, the thief design §4.2):
/// the rule's numbers from data, then the chance per attack by what Bluff and Practised feint add
/// and the foe's Willpower modifier. A check has no sure ends, so a foe out of reach is never
/// fooled.
pub(super) fn feinting(content: &Content) -> String {
    let rules = content.feint();
    let status = &content.status(rules.status.id()).name;
    let benefit = (content.skills().iter())
        .flat_map(|s| s.benefits.iter())
        .find(|b| b.effect == Effect::Feint);
    let bluff = |value: u16| benefit.map_or(0, |b| b.at(value));
    let book = content.talents();
    let practised = (book.id("practised_feint").map(|id| book.get(id))).map_or(0, |t| {
        (t.effects.iter())
            .map(|e| match e {
                TalentEffect::Stealth(StealthEffect::Feint { value }) => *value,
                _ => 0,
            })
            .sum()
    });
    let mut out = format!(
        "You roll 2d12 + what Bluff adds (+{} at 100, +{} at 200) + Practised feint's +{practised} \
         against {} + the foe's Willpower modifier. Made, it is {status}.\n\n\
         The chance per attack, by your Bluff and the foe's Willpower modifier (+0 is a score of \
         10, +4 of 18, +10 of 30):\n\n\
         | You | Willpower +0 | +4 | +10 |\n|---|---:|---:|---:|\n",
        bluff(100),
        bluff(200),
        rules.difficulty
    );
    let rows = [
        ("A new character's Bluff", 1, false),
        ("Bluff 60", 60, false),
        ("Bluff 150", 150, false),
        ("Practised feint, a new character's Bluff", 1, true),
        ("Practised feint, Bluff 60", 60, true),
        ("Practised feint, Bluff 150", 150, true),
    ];
    for (who, value, talent) in rows {
        let bonus = bluff(value) + if talent { practised } else { 0 };
        let cells: Vec<String> = [0, 4, 10]
            .iter()
            .map(|will| percent_of(ways(bonus, rules.difficulty + will), 144))
            .collect();
        let _ = writeln!(out, "| {who} (+{bonus}) | {} |", cells.join(" | "));
    }
    out
}

/// How long a foe that fails to keep its nerve against the player's Intimidate flees (Intimidate;
/// `data/rules/intimidate.toml`): each rung of the ladder, by the points Intimidate adds and the
/// lowest value of the skill that adds them.
pub(super) fn intimidating(content: &Content) -> String {
    let rules = content.intimidate();
    let benefit = (content.skills().iter())
        .flat_map(|s| s.benefits.iter())
        .find(|b| b.effect == Effect::Intimidate);
    let status = &content.status(rules.status.id()).name;
    let mut out = format!(
        "Within {} cells; the check is {} + your Strength modifier + what Intimidate adds.\n\n\
         | Intimidate | Adds | {status} for |\n|---:|---:|:---:|\n",
        rules.range, rules.difficulty
    );
    for &(points, degrees) in &rules.degrees {
        let value = (0..=ascmearc_simulation::skills::MAX_VALUE)
            .find(|&v| benefit.is_some_and(|b| b.at(v) >= points))
            .map_or("—".to_string(), |v| format!("{v}+"));
        let plural = if degrees == 1 { "" } else { "s" };
        let _ = writeln!(out, "| {value} | +{points} | {degrees} degree{plural} |");
    }
    out
}

/// What Survival's Mark gives and takes (`data/rules/mark.toml`): each value of the skill where
/// a ladder rises, with the bonus, the time, and the marks held there, and the Handle animal the
/// allies' share needs.
pub(super) fn marking(content: &Content) -> String {
    let rules = content.mark();
    let skill = &content.skill(rules.skill).name;
    let (allies, from) = rules.allies;
    let mut out = format!(
        "Your allies share the bonus from {} {from}.\n\n\
         | {skill} | To hit and damage | Time to mark | Marks held |\n|---:|---:|---:|---:|\n",
        content.skill(allies).name
    );
    let mut values: Vec<u16> = (rules.bonus.iter().chain(&rules.cost).chain(&rules.count))
        .map(|r| r.0)
        .collect();
    values.sort_unstable();
    values.dedup();
    for value in values {
        let time = match rules.cost_at(value) {
            1000 => "1 turn".to_string(),
            cost => format!("{} turns", f64::from(cost) / 1000.0),
        };
        let _ = writeln!(
            out,
            "| {value}+ | +{} | {time} | {} |",
            rules.bonus_at(value),
            rules.count_at(value)
        );
    }
    out
}

/// The noticing check (`data/surprise.toml` `[notice]`, `world/combat/notice.rs`): its terms, the
/// distance and the light by number, what each light given off takes, and the chance to be
/// noticed at one look, for an untrained hider and a level-1 thief, by distance and light, from
/// the dice exactly (`check::ways`).
pub(super) fn noticing(content: &Content) -> String {
    let Some(n) = content.surprise().notice else {
        return "Nobody hides from anyone: whoever a creature's sight reaches, it sees.\n".into();
    };
    let minus = |v: i32| {
        if v < 0 {
            format!("\u{2212}{}", -v)
        } else {
            format!("+{v}")
        }
    };
    let mut out = format!(
        "The watcher rolls 2d12 + its Willpower modifier + its Spot, and notices you on {} + \
         your passive or more. Your passive is the sum of these:\n\n\
         | Term | What it adds |\n|---|---|\n\
         | Dexterity | your Dexterity modifier |\n\
         | Hide | what your Stealth gives |\n\
         | Distance | {} a cell beyond {} cells, {} a cell nearer; from {} to {} |\n\
         | Light on your cell | {} under the watcher's eye's threshold; else {} per {} of light over it, at most {} |\n\
         | Your own light | its beacon number off (below), and no distance or dark bonus |\n\
         | A busy watcher | {} if it saw another foe it noticed within {} turns |\n\
         | Stillness | {} if your last action was a wait |\n\n\
         A watcher forgets you {} turns after it last saw you.\n\n",
        n.base,
        minus(n.per_cell),
        n.neutral,
        minus(-n.per_cell),
        minus(n.least),
        minus(n.most),
        minus(n.dark),
        minus(-1),
        n.light_step,
        minus(-n.light_most),
        minus(n.busy),
        n.busy_turns,
        minus(n.still),
        n.memory_turns,
    );
    out.push_str(
        "The distance (cells, counting diagonals as one):\n\n\
         | Cells | 1 | 2 | 3 | 4 | 5 | 6+ |\n|---|:---:|:---:|:---:|:---:|:---:|:---:|\n",
    );
    for (name, beacon) in [("Unlit", false), ("Giving off light", true)] {
        let cells: Vec<String> = (1..=6).map(|c| minus(n.distance(c, beacon))).collect();
        let _ = writeln!(out, "| {name} | {} |", cells.join(" | "));
    }
    out.push_str(
        "\nThe light on your cell, for normal eyes (threshold 40) and low-light eyes (12):\n\n\
         | Light | 0 | 30 | 50 | 80 | 100 | 150 | 200 | 250 |\n\
         |---|:---:|:---:|:---:|:---:|:---:|:---:|:---:|:---:|\n",
    );
    for (name, threshold) in [("Normal eyes", 40), ("Low-light eyes", 12)] {
        let cells: Vec<String> = [0, 30, 50, 80, 100, 150, 200, 250]
            .map(|b| minus(n.light(b, threshold, false)))
            .to_vec();
        let _ = writeln!(out, "| {name} | {} |", cells.join(" | "));
    }
    // The chance to be noticed at one look: an untrained hider against an untrained watcher, and
    // a level-1 thief (Dexterity +1, Stealth 17) against a goblin's Willpower −1, as §4.7 shows.
    let hide = |value: u16| -> i32 {
        (content.skills().iter())
            .flat_map(|s| s.benefits.iter())
            .filter(|b| b.effect == Effect::Hide)
            .map(|b| b.at(value))
            .sum()
    };
    // Each row: its name, the light on the cell, the busy term, a beacon, seen only within
    // darkvision, and the hider's own lantern.
    type Row<'a> = (&'a str, i32, i32, bool, bool, bool);
    let rows: [Row; 5] = [
        ("dark", 0, 0, false, true, false),
        ("dark, the watcher busy", 0, n.busy, false, true, false),
        ("dim (50)", 50, 0, false, false, false),
        ("lit (100)", 100, 0, false, false, false),
        ("dark, a lantern open", 0, 0, true, false, true),
    ];
    for (who, passive, watcher) in [
        (
            "An untrained hider against an untrained watcher with darkvision",
            0,
            0,
        ),
        (
            "A level-1 thief (Dexterity +1, Stealth 17) against a goblin (Willpower \u{2212}1)",
            1 + hide(17),
            -1,
        ),
    ] {
        let _ = write!(
            out,
            "\n{who}: the chance to be noticed at one look.\n\n\
             | Your cell | 1 cell | 3 cells | 6 cells |\n|---|:---:|:---:|:---:|\n"
        );
        for (name, light, busy, beacon, dark_only, own) in rows {
            let lantern = if own {
                (content.light_id("lantern"))
                    .and_then(|l| content.light(l).beacon)
                    .unwrap_or(n.beacon)
            } else {
                0
            };
            let cells: Vec<String> = [1, 3, 6]
                .map(|c| {
                    // In the dark and unlit, darkvision's 5 cells are all it sees.
                    if dark_only && c > 5 {
                        return "not seen".to_string();
                    }
                    let needed = n.base
                        + passive
                        + busy
                        + n.distance(c, beacon)
                        + n.light(light, 40, beacon)
                        - lantern;
                    percent_of(ways(watcher, needed), 144)
                })
                .to_vec();
            let _ = writeln!(out, "| {name} | {} |", cells.join(" | "));
        }
    }
    // The other way round (the design's §4.7, last table): each sneaky creature hostile to the
    // player in some faction it may be drawn from (wildlife is noticed with no check,
    // `notice::hostile`), and, to compare, the goblin and the kobold (untrained), walking
    // straight at a level-1 player (Willpower and Spot 0, normal eyes) from 6 cells in a lit room, one look a turn at 6, 5, ..., 1 cells; its
    // passive from its type's Dexterity and Stealth, and the light it carries as a beacon.
    out.push_str(
        "
A creature walking straight at you from 6 cells in a lit room (100), you with \
         Willpower and Spot 0 and normal eyes: your chance to notice it at one look, and its \
         chance to arrive beside you still unnoticed (one look a turn, at 6, 5, 4, 3, 2, and 1 \
         cells). In brackets, its passive before distance and light: its Dexterity modifier and \
         what its Stealth gives. The goblin and the kobold are untrained, and the kobold's torch \
         gives it away. Wild animals (the cat, the panther) leave you alone, and you notice them \
         at once.

\
         | The creature | 6 cells | 3 cells | 1 cell | Arrives unnoticed |\n\
         |---|:---:|:---:|:---:|:---:|\n",
    );
    let player = content.creature_id("player");
    let mut sneaky: Vec<_> = (super::order::creatures(content).into_iter())
        .filter(|&(_, c)| {
            // Hostile in one of the factions its creatures are drawn from (a darkling of either
            // court), or in its one faction.
            let mine = player.and_then(|p| content.creature(p).faction);
            (c.faction.iter().chain(c.factions.iter().map(|(f, _)| f)))
                .any(|&f| content.stance_of(Some(f), mine) == Stance::Hostile)
        })
        .map(|(id, c)| (c, super::creatures::bare(content, id)))
        .filter(|(c, a)| {
            ["goblin", "kobold"].contains(&c.id.as_str())
                || a.skill_effect(content, Effect::Hide) > 0
        })
        .collect();
    sneaky.sort_by_key(|(c, _)| (c.level, c.name.to_lowercase()));
    for (c, actor) in sneaky {
        let passive = actor.effective_stats().modifier(Stat::Dexterity)
            + actor.skill_effect(content, Effect::Hide);
        let beacon = (c.light).map(|l| content.light(l).beacon.unwrap_or(n.beacon));
        let needed = |cells: i32| {
            n.base
                + passive
                + n.distance(cells, beacon.is_some())
                + n.light(100, 40, beacon.is_some())
                - beacon.unwrap_or(0)
        };
        let look = |cells: i32| percent_of(ways(0, needed(cells)), 144);
        let missed: f64 = (1..=6)
            .map(|c| f64::from(144 - ways(0, needed(c))) / 144.0)
            .product();
        let _ = writeln!(
            out,
            "| {} ({}){} | {} | {} | {} | {} |",
            link(Term::Creature, &c.id, &capital(&c.name)),
            signed_or_zero(passive),
            // The invisible are seen only by those who see the invisible.
            if c.traits.has(Trait::Invisible) || c.fades.is_some() {
                ", if you see the invisible"
            } else {
                ""
            },
            look(6),
            look(3),
            look(1),
            percent(missed * 100.0)
        );
    }
    out
}

/// What a forage finds on each land (`data/forage.toml`), by landscape:
/// the chance before Survival, how many of a find, and each find's share, by name.
pub(super) fn foraging(content: &Content) -> String {
    let rules = content.forage();
    let mut out = format!(
        "A forage takes {} minutes.\n\n| Land | Chance | How many | Finds | Herbs (Herbalism) |\n|---|:---:|:---:|---|---|\n",
        rules.seconds / 60
    );
    let mut grounds: Vec<_> = rules.grounds.iter().collect();
    grounds.sort_by_key(|g| g.landscape);
    for g in grounds {
        let total = g.total_weight();
        let mut finds: Vec<(String, u32)> = (g.finds.iter())
            .map(|&(o, w)| (content.object(o).name.clone(), w))
            .collect();
        finds.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        let finds: Vec<String> = (finds.iter())
            .map(|(name, w)| format!("{name} {}", percent_of(*w, total)))
            .collect();
        let herb_total: u32 = g.herbs.iter().map(|(_, w)| *w).sum();
        let mut herbs: Vec<(String, u32)> = (g.herbs.iter())
            .map(|&(o, w)| (content.object(o).name.clone(), w))
            .collect();
        herbs.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        let herbs: Vec<String> = (herbs.iter())
            .map(|(name, w)| format!("{name} {}", percent_of(*w, herb_total)))
            .collect();
        let herbs = if herbs.is_empty() {
            "—".to_string()
        } else {
            herbs.join(", ")
        };
        let _ = writeln!(
            out,
            "| {} | {}% | `{}` | {} | {herbs} |",
            g.landscape.id().replace('_', " "),
            g.chance,
            g.count,
            finds.join(", ")
        );
    }
    out
}

/// Fletching's numbers (the `count = "fletch"` recipes, `data/fletch.toml`,
/// `data/recipes.toml`'s bands, and Fletcher's effect): the time, the check, the count, the
/// margin's bands, and what each head makes.
pub(super) fn fletching(content: &Content) -> String {
    let rules = content.fletch();
    let recipes = content.recipes();
    let fletch =
        (recipes.list.iter()).find(|r| r.result.is_some_and(|x| x.count == RecipeCount::Fletch));
    let Some(arrows) = fletch else {
        return "Nobody fletches.\n".into();
    };
    let settings = recipes.settings();
    let fletcher = (content.talents().iter())
        .flat_map(|(_, def)| &def.effects)
        .find_map(|e| match e {
            TalentEffect::Craft(CraftEffect::Fletcher {
                check,
                count_times,
                time_percent,
            }) => Some((*check, *count_times, *time_percent)),
            _ => None,
        });
    let (check, times, time) = fletcher.unwrap_or((0, 1, 100));
    let seconds = arrows.seconds;
    let per = rules.value_per_count;
    let skill = &content.skill(arrows.skill).name;
    let mut out = String::from("| | Anyone | With Fletcher |\n|---|:---:|:---:|\n");
    let _ = writeln!(
        out,
        "| Time | {} minutes | {} minutes |",
        seconds / 60,
        seconds * time / 100 / 60
    );
    let _ = writeln!(
        out,
        "| Check | 2d12 + Dexterity modifier + talents + {skill}'s craft points, against {} \
         and the head's work | the same, +{check} |",
        arrows.difficulty
    );
    let _ = writeln!(
        out,
        "| Count | `{}` + {skill}'s value ÷ {per} | the same |",
        rules.count
    );
    let _ = writeln!(
        out,
        "| Made, check {0} or more | the whole count | {times} times the count |",
        arrows.difficulty
    );
    let _ = writeln!(
        out,
        "| Made, up to {} short | half the count, rounded up | {times} times that |",
        settings.half_within
    );
    let _ = writeln!(
        out,
        "| Made, up to {} short | one | {times} |",
        settings.one_within
    );
    let _ = writeln!(out, "| Made, shorter still | none | none |");
    out
}

/// What the Heal skill treats: each status with a `treat` table at
/// its least and most degrees, then each disease, with the check's difficulty, the chance of
/// making it at a modifier of +0 and of +8 (Intelligence modifier plus Heal), and what comes of
/// a made and a failed try. Statuses in file order, diseases by name.
pub(super) fn heal_targets(content: &Content) -> String {
    let mut out = String::from(
        "| Ailment | Difficulty | Chance at +0 | Chance at +8 | Made | Failed |\n\
         |---|---:|---:|---:|---|---|\n",
    );
    let odds = |difficulty: i32| {
        let at = |m| percent_of(ascmearc_simulation::check::ways(m, difficulty), 144);
        (at(0), at(8))
    };
    for (_, def) in content.status_ids() {
        let Some(treat) = def.treat.as_ref() else {
            continue;
        };
        let (made, failed) = if treat.stops {
            ("it stops", "try again as often as you like")
        } else {
            ("it eases a degree", "no more tries at this dose")
        };
        let degrees = if def.max > 1 {
            vec![1, def.max]
        } else {
            vec![1]
        };
        for severity in degrees {
            let difficulty = treat.difficulty_at(severity);
            let (zero, eight) = odds(difficulty);
            let s = if severity == 1 { "" } else { "s" };
            let _ = writeln!(
                out,
                "| {} ({severity} degree{s}) | {difficulty} | {zero} | {eight} | {made} | {failed} |",
                def.name
            );
        }
    }
    let mut diseases: Vec<_> = content.disease_defs().iter().collect();
    diseases.sort_by(|a, b| a.name.cmp(&b.name));
    for def in diseases {
        let (zero, eight) = odds(def.difficulty);
        let made = if def.recovers() {
            "counts as a check won toward recovery (never the last one needed)"
        } else {
            "its next turn for the worse comes a full interval later"
        };
        let _ = writeln!(
            out,
            "| {} | {} | {zero} | {eight} | {made} | no more tries at this bout |",
            capital(&def.name),
            def.difficulty
        );
    }
    out
}

/// The skill ladder: the die a level-up roll throws by what the skill's marks count as.
pub(super) fn skill_ladder(content: &Content) -> String {
    let ladder = content.ladder();
    let mut out = String::from("| Marks count as | Die | Average |\n|---:|---|---:|\n");
    for (&marks, die) in ladder.marks.iter().zip(&ladder.dice) {
        let average = f64::from(die.min() + die.max()) / 2.0;
        let _ = writeln!(out, "| {marks} | `{die}` | {average:.1} |");
    }
    out
}

/// What 100 marks count as at each value ([`ascmearc_simulation::skills::RollRules::counted`]),
/// for the worst affinity, none, a good one, and the best.
fn skill_halving(content: &Content) -> String {
    let rules = content.skill_rolls();
    let mut out = String::from(
        "| Value | Affinity \u{2212}4 | No affinity | Affinity +3 | Affinity +6 |\n\
         |---:|---:|---:|---:|---:|\n",
    );
    for value in (0..=100).step_by(10).chain([150, 200]) {
        let counted = [-4, 0, 3, 6].map(|a| rules.counted(100, value, a).to_string());
        let _ = writeln!(out, "| {value} | {} |", counted.join(" | "));
    }
    out
}

/// Everyone's base skill rolls a level, then the races' extra rolls, each by name; and what
/// Intelligence adds.
pub(super) fn skill_rolls(content: &Content) -> String {
    let rules = content.skill_rolls();
    let mut out = format!(
        "Every character gets {} skill rolls a level, whatever their class.\n",
        rules.base
    );
    out.push_str("\n| Race | Extra rolls a level |\n|---|---:|\n");
    let mut races: Vec<_> = content.races().offered().collect();
    races.sort_by(|a, b| a.name.cmp(&b.name));
    for r in races {
        let _ = writeln!(out, "| {} | {} |", r.name, r.rolls);
    }
    let _ = writeln!(
        out,
        "\nIntelligence adds one roll at {} and one more for every {} points above it \
         ({}: +1, {}: +2, {}: +3).",
        rules.intelligence_from,
        rules.intelligence_every,
        rules.intelligence_from,
        u16::from(rules.intelligence_from) + u16::from(rules.intelligence_every),
        u16::from(rules.intelligence_from) + 2 * u16::from(rules.intelligence_every),
    );
    out
}

/// The affinities of `of`, one row each: what is easy to learn, then what is hard, the most so
/// first, with their numbers.
fn affinity_table<'c>(
    content: &Content,
    head: &str,
    of: impl Iterator<Item = (&'c str, &'c Affinities)>,
) -> String {
    let mut out = format!("| {head} | Easy to learn | Hard to learn |\n|---|---|---|\n");
    for (name, affinities) in of {
        let list = |easy| affinity_list(content, affinities, easy);
        let _ = writeln!(out, "| {name} | {} | {} |", list(true), list(false));
    }
    out
}

/// What `affinities` make easy to learn, or hard, the farthest from plain first; `-` for nothing.
pub(super) fn affinity_list(content: &Content, affinities: &Affinities, easy: bool) -> String {
    let mut rows: Vec<_> = affinities.iter().filter(|r| (r.1 > 0) == easy).collect();
    rows.sort_by_key(|r| std::cmp::Reverse(r.1.abs()));
    let rows: Vec<String> = (rows.into_iter())
        .map(|(learnt, value)| format!("{} {}", learnt_name(content, learnt), signed(value)))
        .collect();
    if rows.is_empty() {
        "-".into()
    } else {
        rows.join(", ")
    }
}

fn learnt_name(content: &Content, learnt: Learnt) -> &str {
    match learnt {
        Learnt::Skill(id) => skill_name(content, id),
        Learnt::Weapon(id) => &content.weapon_skills().skill(id).name,
        Learnt::Group(group) => match group {
            AffinityGroup::All => "every skill",
            AffinityGroup::Melee => "melee weapons",
            AffinityGroup::Missile => "missile weapons",
            AffinityGroup::Armour => "armour",
            AffinityGroup::Styles => "fighting styles",
            AffinityGroup::Schools => "schools of magic",
        },
    }
}

fn class_affinities(content: &Content) -> String {
    let mut classes: Vec<_> = content.classes().iter().filter(|c| !c.hidden).collect();
    classes.sort_by(|a, b| a.name.cmp(&b.name));
    let rows = classes.iter().map(|c| (c.name.as_str(), &c.affinity));
    affinity_table(content, "Class", rows)
}

fn race_affinities(content: &Content) -> String {
    let mut races: Vec<_> = content.races().offered().collect();
    races.sort_by(|a, b| a.name.cmp(&b.name));
    // A lineage (the half-elf) has its race's.
    let rows = (races.iter())
        .filter(|r| r.lineage.is_none())
        .map(|r| (r.name.as_str(), &r.affinity));
    affinity_table(content, "Race", rows)
}

/// The animals and elements with an affinity, then the skills a sign trains.
fn sign_affinities(content: &Content) -> String {
    let h = content.horoscope();
    let parts: Vec<_> = (h.animals.iter())
        .map(|a| (a.name.as_str(), &a.affinity, &a.skills))
        .chain((h.elements.iter()).map(|e| (e.name.as_str(), &e.affinity, &e.skills)))
        .collect();
    let rows = (parts.iter())
        .filter(|(_, affinity, _)| affinity.iter().next().is_some())
        .map(|&(name, affinity, _)| (name, affinity));
    let mut out = affinity_table(content, "Animal or element", rows);
    out.push_str("\n| Animal or element | Starts trained in |\n|---|---|\n");
    for (name, _, skills) in parts.iter().filter(|(_, _, skills)| !skills.is_empty()) {
        let skills: Vec<String> = (skills.iter())
            .map(|&(id, dice)| format!("{} `{dice}`", skill_name(content, id)))
            .collect();
        let _ = writeln!(out, "| {name} | {} |", skills.join(", "));
    }
    out
}
