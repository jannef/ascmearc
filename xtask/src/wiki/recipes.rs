//! The professions' recipes (professions; docs/dev/items.md): Woodcraft's ammunition and Alchemy's
//! brews from `data/recipes/<skill>/`, what a batch comes to by its check's margin
//! (`data/recipes.toml`'s bands), gem cutting (`world/crafting/cut.rs`: the cut bands, a large
//! uncut ruby's fates, the odds), and gem setting (`world/crafting/set.rs`: the odds).

use super::util::time_words;
use super::util::{Term, anchored, capital, link};
use ascmearc_simulation::check;
use ascmearc_simulation::combat::HIGHEST;
use ascmearc_simulation::content::{Content, CutId, Cutting, RecipeCount, RecipeUse, counted};
use ascmearc_simulation::skills::Effect;
use ascmearc_simulation::time::Duration;
use ascmearc_simulation::world::{CutBand, Grade, SetBand, cut_band, cut_outcome, grade, set_band};
use std::fmt::Write as _;

/// This topic's generated files: name and table (`super::generate`).
pub(super) const TABLES: &[(&str, super::Table)] = &[
    ("recipes-woodcraft.md", recipes_woodcraft),
    ("batches.md", batches),
    ("gem-cutting.md", gem_cutting),
    ("recipes-alchemy.md", brews),
    ("gem-setting.md", gem_setting),
];

/// The skill values the recipe tables give the odds of a made item at.
const ODDS_AT: [u16; 3] = [50, 100, 200];

/// Woodcraft's recipes, by the skill each is listed from and its name, in two tables. The first:
/// what it makes and how many, what it uses up, and what it needs (a knife, a launcher). The
/// second: the skill it is listed from, the time, the difficulty, and the chance a batch comes out
/// whole at three skill values with an average stat (modifier 0).
pub(super) fn recipes_woodcraft(content: &Content) -> String {
    let Some(skill) = content.skill_id("woodcraft") else {
        return String::new();
    };
    let skill_def = content.skill(skill);
    let craft = (skill_def.benefits.iter()).find(|b| b.effect == Effect::Craft);
    let at = ODDS_AT.map(|v| format!("{v}"));
    let mut out = String::from("| Recipe | Makes | Uses up | Needs |\n|---|:---:|---|---|\n");
    let mut work_rows = format!(
        "| Recipe | Listed from | Time | Difficulty | Whole at {} {} |\n\
         |---|:---:|---|:---:|:---:|\n",
        skill_def.name,
        at.join(" / ")
    );
    let mut rows: Vec<_> = content.recipes().of(skill).map(|(_, r)| r).collect();
    rows.sort_by(|a, b| (a.from, &a.name).cmp(&(b.from, &b.name)));
    let fletch = content.fletch();
    for r in rows {
        let Some(result) = r.result.as_ref() else {
            continue;
        };
        let makes = match result.count {
            RecipeCount::Dice(dice) if dice.is_fixed() => dice.max().to_string(),
            RecipeCount::Dice(dice) => dice.to_string(),
            RecipeCount::Fletch => format!(
                "{} + {} ÷ {}",
                fletch.count, skill_def.name, fletch.value_per_count
            ),
        };
        let uses: Vec<String> = (r.inputs.iter())
            .map(|i| {
                let def = content.object(i.object);
                let words = counted(&def.name, &def.plural, i.count);
                match i.per_made {
                    true => format!("{words} for each made"),
                    false => words,
                }
            })
            .collect();
        let needs: Vec<&str> = [
            (r.knife, "a knife"),
            (r.launcher, "a launcher for it, ready"),
        ]
        .into_iter()
        .filter_map(|(needed, what)| needed.then_some(what))
        .collect();
        let or_dash = |list: String| match list.is_empty() {
            true => "—".to_string(),
            false => list,
        };
        let odds: Vec<String> = (ODDS_AT.iter())
            .map(|&v| {
                let bonus = craft.map_or(0, |b| b.at(v));
                format!("{:.0}%", made_chance(content, bonus - r.difficulty))
            })
            .collect();
        let _ = writeln!(
            out,
            "| {} | {makes} | {} | {} |",
            anchored(Term::Recipe, &r.id, &r.name),
            or_dash(uses.join(", ")),
            or_dash(needs.join(", ")),
        );
        let _ = writeln!(
            work_rows,
            "| {} | {} | {} | {} | {} |",
            r.name,
            r.from,
            time_words(Duration::seconds(u64::from(r.seconds))),
            r.difficulty,
            odds.join(" / "),
        );
    }
    let _ = write!(
        out,
        "\nThe skill each is listed from, how long it takes, and how hard it is:\n\n{work_rows}"
    );
    out
}

/// What a batch comes to by its check's margin: how much of it, and its grade.
pub(super) fn batches(content: &Content) -> String {
    let settings = content.recipes().settings();
    let mut out = String::from("| Margin | You make | Grade |\n|:---:|---|---|\n");
    let (one, half) = (settings.one_within, settings.half_within);
    let rows = [
        (format!("below −{one}"), "nothing, and use up nothing", "—"),
        (format!("−{one} to −{}", half + 1), "one", "Plain"),
        (format!("−{half} to −1"), "half the batch", "Plain"),
        (format!("0 to {}", settings.fine - 1), "the batch", "Plain"),
        (
            format!("{} to {}", settings.fine, settings.marvellous - 1),
            "the batch",
            "Fine",
        ),
        (
            format!("{} to {}", settings.marvellous, settings.masterwork - 1),
            "the batch",
            "Marvellous",
        ),
        (
            format!("{} or more", settings.masterwork),
            "the batch",
            "Masterwork",
        ),
    ];
    for (margin, makes, grade) in rows {
        let _ = writeln!(out, "| {margin} | {makes} | {grade} |");
    }
    out
}

/// The Alchemy values the brewing odds have a column for.
const BREWERS: [u16; 3] = [20, 50, 100];

/// Alchemy's recipes (the brews: no part, no ornament), by the value they are listed from and
/// their name: the potion, what it takes (herbs, essences, a flask), time, difficulty, and the
/// chance of a potion (not a murky draught or a brewer's blunder) at three Alchemy values with an
/// average Intelligence.
pub(super) fn brews(content: &Content) -> String {
    let Some(alchemy) = content.skill_id("alchemy") else {
        return String::new();
    };
    let craft = (content.skill(alchemy).benefits.iter()).find(|b| b.effect == Effect::Craft);
    let bonus = |value: u16| craft.map_or(0, |b| b.at(value));
    let mut out = String::from("| Potion | Takes | Listed from | Time | Difficulty |");
    for value in BREWERS {
        let _ = write!(out, " Alchemy {value} |");
    }
    out.push_str("\n|---|---|:---:|---|:---:|");
    out.push_str(&":---:|".repeat(BREWERS.len()));
    out.push('\n');
    let mut rows: Vec<_> = (content.recipes().of(alchemy))
        .map(|(_, r)| r)
        .filter(|r| r.result.is_some())
        .collect();
    rows.sort_by(|a, b| (a.from, &a.name).cmp(&(b.from, &b.name)));
    for r in rows {
        let Some(result) = r.result.as_ref() else {
            continue;
        };
        let potion = content.object(result.object);
        let herbs: Vec<String> = (r.inputs.iter())
            .map(|i| {
                let def = content.object(i.object);
                let name = counted(&def.name, &def.plural, i.count);
                brew_input(content, i.object, &def.id, &name)
            })
            .collect();
        let _ = write!(
            out,
            "| {} | {} | {} | {} | {} |",
            anchored(Term::Brew, &r.id, &link(Term::Potion, &potion.id, &r.name)),
            herbs.join(", "),
            r.from,
            time_words(Duration::seconds(u64::from(r.seconds))),
            r.difficulty,
        );
        for value in BREWERS {
            if value < r.from {
                out.push_str(" — |");
                continue;
            }
            let percent = made_chance(content, bonus(value) - r.difficulty);
            let _ = write!(out, " {percent:.0}% |");
        }
        out.push('\n');
    }
    out
}

/// What a brew takes, linked where it is told of: a herb to its row, a flask (oil, tar) to its
/// potion row, an essence to the materials page's essences.
fn brew_input(
    content: &Content,
    object: ascmearc_simulation::content::ObjectId,
    id: &str,
    name: &str,
) -> String {
    let herb = (content.herbs().herbs.iter()).any(|h| h.object == object);
    if herb {
        link(Term::Herb, id, name)
    } else if content.object(object).drink.is_some() {
        link(Term::Potion, id, name)
    } else {
        format!("[{name}](materials.md#herbs-and-essences)")
    }
}

/// The chance in percent that a check of 2d12 plus `edge` (the bonus less the difficulty) comes
/// out made (no sure ends).
fn made_chance(content: &Content, edge: i32) -> f64 {
    let settings = content.recipes().settings();
    let sides = HIGHEST / 2;
    let mut made = 0;
    for a in 1..=sides {
        for b in 1..=sides {
            let natural = a + b;
            made += i32::from(grade(settings, natural + edge) != Grade::Failed);
        }
    }
    f64::from(made) * 100.0 / f64::from(sides * sides)
}

/// The gem the cutting tables follow, and the size it starts at: a large uncut ruby.
const CUT_GEM: (&str, &str) = ("ruby", "large");

/// The whole bonuses the cutting odds have a row for, and who reaches each.
const CUT_BONUSES: [(i32, &str); 4] = [
    (4, "an apprentice"),
    (8, "Jewelcraft 100"),
    (12, "Jewelcraft 200"),
    (16, "a master with a steady hand"),
];

/// Gem cutting (Jewelcraft's Cut, `world/crafting/cut.rs`): the cut each margin reaches and what it does
/// to the size (`cut_outcome`), a large uncut ruby at each outcome with its worth, then the odds by bonus on a
/// ruby and on a smokestone.
pub(super) fn gem_cutting(content: &Content) -> String {
    let gems = content.gems();
    let Some(recipe) = content.recipes().of_use(RecipeUse::Cut) else {
        return String::new();
    };
    let settings = content.recipes().settings();
    let (step, shatters_by) = (settings.cut_step, settings.cut_shatters_by);
    let cuts = gems.cuts();
    let first = cuts.iter().position(|c| !c.rough).unwrap_or(0);
    let name = |i: usize| capital(&cuts[i].name);
    let mut out =
        String::from("| Margin | Cut | On an uncut gem | On a cut gem |\n|:---:|---|---|---|\n");
    let _ = writeln!(
        out,
        "| below 0 | — | stays uncut, one size smaller | keeps its cut, one size \
         smaller |"
    );
    for i in first..cuts.len() {
        let low = (i - first) as i32 * step;
        let margin = match i + 1 < cuts.len() {
            true => format!("{low} to {}", low + step - 1),
            false => format!("{low} or more"),
        };
        // A cut gem is crude at least, so the roughest true cut is never finer than its own.
        let recut = match i == first {
            true => "keeps its cut, one size smaller",
            false => "size kept if finer than its cut; else keeps its cut, one size smaller",
        };
        let _ = writeln!(out, "| {margin} | {} | size kept | {recut} |", name(i));
    }
    let _ = writeln!(
        out,
        "\nA check that fails by {shatters_by} or more shatters the gem. Cutting takes {} against \
         a difficulty of {} plus the gem's work.\n",
        time_words(Duration::seconds(u64::from(recipe.seconds))),
        recipe.difficulty,
    );

    // A large uncut ruby at each outcome.
    let (gem_id, size_id) = CUT_GEM;
    let (Some(material), Some(size)) = (content.material_id(gem_id), gems.size_id(size_id)) else {
        return out;
    };
    let def = content.material(material);
    let Some(gem) = def.gem.as_ref() else {
        return out;
    };
    let start = Cutting {
        size,
        cut: ascmearc_simulation::content::CutId(0),
    };
    let words = |c: Cutting| {
        format!(
            "{} {} {}",
            gems.size(c.size).name,
            gems.cut(c.cut).name,
            def.name
        )
    };
    let _ = writeln!(
        out,
        "A {} (worth {} gold) at each outcome:\n",
        words(start),
        gems.value(gem, start)
    );
    out.push_str("| Outcome | Becomes | Worth |\n|---|---|---:|\n");
    let mut bands = vec![
        ("Shattered", CutBand::Shattered),
        ("Failed", CutBand::Failed),
    ];
    for (i, cut) in cuts.iter().enumerate().skip(first) {
        bands.push((cut.name.as_str(), CutBand::Cut(CutId(i as u8))));
    }
    for (label, band) in &bands {
        let (becomes, worth) = match cut_outcome(start, *band) {
            Some(c) => (format!("a {}", words(c)), gems.value(gem, c).to_string()),
            None => ("nothing".to_string(), "0".to_string()),
        };
        let _ = writeln!(out, "| {} | {becomes} | {worth} |", capital(label));
    }
    let crude = Cutting {
        size,
        cut: CutId(first as u8),
    };
    let best = CutId((cuts.len() - 1) as u8);
    if let Some(recut) = cut_outcome(crude, CutBand::Cut(best)) {
        let _ = writeln!(
            out,
            "\nRe-cut at best, a {} ({} gold) becomes a {} ({} gold).\n",
            words(crude),
            gems.value(gem, crude),
            words(recut),
            gems.value(gem, recut),
        );
    }

    // The odds, by the check's whole bonus.
    out.push_str("| Gem | Bonus | Who | Shattered | Failed |");
    for c in &cuts[first..] {
        let _ = write!(out, " {} |", capital(&c.name));
    }
    out.push_str("\n|---|:---:|---|:---:|:---:|");
    for _ in first..cuts.len() {
        out.push_str(":---:|");
    }
    out.push('\n');
    let soft = (content.materials().iter())
        .filter(|m| m.gem.is_some())
        .min_by_key(|m| (m.work, m.gem.as_ref().map_or(0, |g| g.value)));
    let mut rows: Vec<(&str, i32, i32, &str)> = (CUT_BONUSES.iter())
        .map(|&(bonus, who)| (def.name.as_str(), def.work, bonus, who))
        .collect();
    if let Some(soft) = soft.filter(|m| m.work != def.work) {
        let (bonus, who) = CUT_BONUSES[CUT_BONUSES.len() - 1];
        rows.push((soft.name.as_str(), soft.work, bonus, who));
    }
    let sides = HIGHEST / 2;
    for (gem_name, work, bonus, who) in rows {
        let mut counts = vec![0u32; cuts.len() + 2];
        let index = |band| match band {
            CutBand::Shattered => 0,
            CutBand::Failed => 1,
            CutBand::Cut(c) => 2 + usize::from(c.0),
        };
        for a in 1..=sides {
            for b in 1..=sides {
                let natural = a + b;
                let margin = check::margin(natural, bonus, recipe.difficulty + work);
                counts[index(cut_band(gems, step, shatters_by, margin))] += 1;
            }
        }
        let _ = write!(
            out,
            "| {} ({work:+}) | {bonus:+} | {who} |",
            capital(gem_name)
        );
        for i in (0..2).chain(2 + first..2 + cuts.len()) {
            let percent = f64::from(counts[i]) * 100.0 / f64::from(sides * sides);
            let _ = write!(out, " {percent:.0}% |");
        }
        out.push('\n');
    }
    out
}

/// Gem setting (Jewelcraft's Set, `world/crafting/set.rs`): the odds of each outcome by the check's whole
/// bonus, on the cutting tables' ruby and on the softest gem.
pub(super) fn gem_setting(content: &Content) -> String {
    let Some(recipe) = content.recipes().of_use(RecipeUse::Set) else {
        return String::new();
    };
    let mut out = String::from(
        "| Gem | Bonus | Who | Set | Chipped | Shattered |\n|---|:---:|---|:---:|:---:|:---:|\n",
    );
    let gems = (content.materials().iter()).filter(|m| m.gem.is_some());
    let ruby = gems.clone().find(|m| m.id == CUT_GEM.0);
    let soft = gems.min_by_key(|m| (m.work, m.gem.as_ref().map_or(0, |g| g.value)));
    let mut rows: Vec<(&str, i32, i32, &str)> = Vec::new();
    if let Some(ruby) = ruby {
        for &(bonus, who) in &CUT_BONUSES {
            rows.push((ruby.name.as_str(), ruby.work, bonus, who));
        }
    }
    if let Some(soft) = soft.filter(|m| Some(m.work) != ruby.map(|r| r.work)) {
        let (bonus, who) = CUT_BONUSES[0];
        rows.push((soft.name.as_str(), soft.work, bonus, who));
    }
    let sides = HIGHEST / 2;
    let shatters_by = content.recipes().settings().set_shatters_by;
    for (gem_name, work, bonus, who) in rows {
        let mut counts = [0u32; 3];
        for a in 1..=sides {
            for b in 1..=sides {
                let natural = a + b;
                let margin = check::margin(natural, bonus, recipe.difficulty + work);
                let i = match set_band(margin, shatters_by) {
                    SetBand::Set => 0,
                    SetBand::Chipped => 1,
                    SetBand::Shattered => 2,
                };
                counts[i] += 1;
            }
        }
        let _ = write!(
            out,
            "| {} ({work:+}) | {bonus:+} | {who} |",
            capital(gem_name)
        );
        for n in counts {
            let percent = f64::from(n) * 100.0 / f64::from(sides * sides);
            let _ = write!(out, " {percent:.0}% |");
        }
        out.push('\n');
    }
    let _ = writeln!(
        out,
        "\nSetting takes {} against a difficulty of {} plus the gem's work, and is listed from \
         Jewelcraft {}.",
        time_words(Duration::seconds(u64::from(recipe.seconds))),
        recipe.difficulty,
        recipe.from,
    );
    out
}
