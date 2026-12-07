//! Dungeons and danger levels: every branch's
//! floors with their danger, who lives there, and how they come back.

use super::util::{Term, link, percent, percent_of};
use ascmearc_core::content::danger::{self, Odds, StrayPool, TOO_WEAK};
use ascmearc_core::content::{Content, Count, DangerRule, Generator, Spawning, Stance, TrapId};
use std::collections::BTreeSet;
use std::fmt::Write as _;

/// This topic's generated files: name and table (`super::generate`).
pub(super) const TABLES: &[(&str, super::Table)] = &[
    ("dungeons.md", dungeons),
    ("dungeon-floors.md", dungeon_floors),
    ("dungeon-towers.md", towers),
    ("dungeon-endless.md", endless_branches),
    ("cave-outlines.md", cave_outlines),
    ("layer-bosses.md", layer_bosses),
    ("danger-weights.md", danger_weights),
    ("creature-rarities.md", creature_rarities),
    ("neutral-weight.md", neutral_weight),
    ("draw-odds.md", draw_odds),
    ("dread-draws.md", dread_draws),
    ("seal-backtrack.md", seal_backtrack),
];

/// How often a seal puzzle's stone stands further back than the stretch just before its gate,
/// in words ("one time in four"), anchored `backtrack` for the dungeon guide's sentence: the
/// `backtrack` of the floors with seals (`data/generators.toml`), which must all agree.
pub(super) fn seal_backtrack(content: &Content) -> String {
    let odds: BTreeSet<u32> = (content.dungeons())
        .flat_map(|d| d.plans())
        .filter(|p| p.seals[1] > 0)
        .filter_map(|p| match &p.generator {
            Generator::Rooms(rooms) => Some(rooms.backtrack),
            _ => None,
        })
        .collect();
    let [percent] = odds.iter().copied().collect::<Vec<_>>()[..] else {
        panic!("the floors with seals draw their stones back by one `backtrack`, not {odds:?}");
    };
    let words = match percent {
        0 => "never".to_string(),
        100 => "always".to_string(),
        p if 100 % p == 0 && 100 / p <= 10 => format!("one time in {}", in_words(100 / p)),
        p => format!("{p} times in 100"),
    };
    // Between anchors, so the page includes the words inline, without the file's header.
    format!("<!-- ANCHOR: backtrack -->\n{words}\n<!-- ANCHOR_END: backtrack -->\n")
}

/// A small number in words.
fn in_words(n: u32) -> &'static str {
    const WORDS: [&str; 11] = [
        "no", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten",
    ];
    WORDS.get(n as usize).copied().unwrap_or("many")
}

/// A danger rule in words: `4`, `2 + 1 a floor down`, with a player-scaled part.
fn rule_text(rule: DangerRule, branch: bool) -> String {
    let mut text = rule.base.to_string();
    if branch && rule.per_depth > 0 {
        let _ = write!(text, ", +{} a floor down", rule.per_depth);
    }
    if let Some(p) = rule.player {
        let _ = write!(
            text,
            ", +{}% of each of your levels past {}, at most {}",
            p.percent, p.from, p.max
        );
    }
    text
}

fn count_text(count: Count) -> String {
    match count {
        Count::Fixed(n) => n.to_string(),
        Count::PerCells {
            per_1000,
            least,
            most,
        } => format!("{per_1000} per 1000 walkable cells, {least} to {most}"),
    }
}

/// The types that live there, by level then name: `giant rat (1)`, with `unique` marked, a
/// family by its levels: `animated blade (5 to 20)`.
fn population_text(content: &Content, s: &Spawning) -> String {
    let mut kinds: Vec<_> = (s.population.iter())
        .map(|&c| (content.creature(c), content.family_levels(c)))
        .collect();
    kinds.sort_by(|(a, _), (b, _)| (a.level, &a.name).cmp(&(b.level, &b.name)));
    let names: Vec<String> = (kinds.iter())
        .map(|(d, family)| {
            let once = if d.unique { ", once a run" } else { "" };
            match family {
                Some((from, to)) => format!("{} ({from} to {to})", d.name),
                None => format!("{} ({}{once})", d.name, d.level),
            }
        })
        .collect();
    names.join(", ")
}

/// Where an area's strays come from, in words.
fn strays_text(s: &Spawning) -> &'static str {
    match (s.odds.stray, s.pool) {
        (0, _) => "none",
        (_, StrayPool::All) => "any hostile kind of the land",
        (_, StrayPool::Populations) => "only kinds that live in its dungeons",
    }
}

fn spawn_text(content: &Content, s: &Spawning) -> String {
    let cap = match s.cap {
        Some(cap) => format!("up to {cap} hostile"),
        None => "up to its population".into(),
    };
    // The dread draws have their own table (`dread_draws`).
    let usual = content.draw_odds().map(|o| o.without_dread());
    let odds = if Some(s.odds.without_dread()) == usual {
        "the usual strays and deeper draws".to_string()
    } else {
        let o = s.odds;
        format!(
            "{}% strays; {}% of draws deeper, each further step {}%; kinds not hostile to you \
             at {}% of their weight",
            o.stray, o.above_danger, o.deeper, o.neutral
        )
    };
    format!(
        "every {} of game time, {}% each time, {cap}; {odds}",
        s.every, s.chance
    )
}

/// Every dungeon branch and every hand-made level with a danger: the
/// danger of its floors, who lives there, how many, and how they come back. Branches by id, then
/// levels by id.
pub(super) fn dungeons(content: &Content) -> String {
    let mut out = String::from(
        "| Place | Floors | Danger | Lives there | Strays | Population | Coming back |\n\
         |---|---|---|---|---|---|---|\n",
    );
    let mut branches: Vec<_> = content.dungeons().collect();
    branches.sort_by(|a, b| a.id.cmp(&b.id));
    for d in branches {
        let danger = match (d.plan(1).and_then(|p| p.danger), &d.spawning) {
            (Some(rule), Some(_)) => rule_text(rule, true),
            _ => "0".into(),
        };
        let (lives, strays, count, back) = match &d.spawning {
            Some(s) => (
                population_text(content, s),
                strays_text(s),
                count_text(s.count),
                spawn_text(content, s),
            ),
            None => (
                "only the patrols the generator places".into(),
                "—",
                "—".into(),
                "nothing comes".into(),
            ),
        };
        let floors = match d.endless {
            Some(_) => "no end".to_string(),
            None => d.depth.to_string(),
        };
        let _ = writeln!(
            out,
            "| {} | {floors} | {danger} | {lives} | {strays} | {count} | {back} |",
            d.name
        );
    }
    let mut levels: Vec<_> = (content.levels())
        .filter_map(|l| Some((l, l.spawning.as_ref()?)))
        .collect();
    levels.sort_by(|a, b| a.0.id.cmp(&b.0.id));
    for (l, (rule, s)) in levels {
        let _ = writeln!(
            out,
            "| {} | 1 | {} | {} | {} | {} | {} |",
            l.name,
            rule_text(*rule, false),
            population_text(content, s),
            strays_text(s),
            count_text(s.count),
            spawn_text(content, s)
        );
    }
    out
}

/// The branches without end: the odds of a floor's generator, its sizes, and the floor from which
/// the draws stay as they are, the roster's top. Branches by id.
pub(super) fn endless_branches(content: &Content) -> String {
    let mut out = String::from(
        "| Place | Rooms | Rooms' size | Caves | Caves' size | Draws stop rising below |\n\
         |---|:---:|:---:|:---:|:---:|:---:|\n",
    );
    let mut branches: Vec<_> = content.dungeons().collect();
    branches.sort_by(|a, b| a.id.cmp(&b.id));
    for d in branches {
        let (Some(e), Some(plan), Some(caves)) = (d.endless, d.plan(1), d.caves_plan()) else {
            continue;
        };
        let _ = writeln!(
            out,
            "| {} | {} % | {}×{} | {} % | {}×{} | floor {} |",
            d.name,
            100 - e.caves,
            plan.width,
            plan.height,
            e.caves,
            caves.width,
            caves.height,
            e.roster_depth
        );
    }
    out
}

/// The shapes a cave floor is drawn in (`outline` of `data/generators.toml`'s caves): each
/// branch with cave floors, by id, and its chances of each shape and the size of a ring's core.
/// A branch whose cave floors draw by different weights has a row for each.
pub(super) fn cave_outlines(content: &Content) -> String {
    let mut out = String::from(
        "| Place | Whole floor | Oval | Ring | Ring's core |\n|---|:---:|:---:|:---:|:---:|\n",
    );
    let mut branches: Vec<_> = content.dungeons().collect();
    branches.sort_by(|a, b| a.id.cmp(&b.id));
    for d in branches {
        let mut outlines = Vec::new();
        for plan in d.plans() {
            if let Generator::Caves(p) = &plan.generator
                && !outlines.contains(&p.outline)
            {
                outlines.push(p.outline);
            }
        }
        for o in outlines {
            let total = o.boxed + o.round + o.ring;
            let _ = writeln!(
                out,
                "| {} | {} | {} | {} | {}% as wide and tall |",
                d.name,
                percent_of(o.boxed, total),
                percent_of(o.round, total),
                percent_of(o.ring, total),
                o.hole
            );
        }
    }
    out
}

/// The layer bosses of the branches without end: by branch id, then depth, the keeper of each
/// layer (linked to its creature row), its level, and its lair's name.
pub(super) fn layer_bosses(content: &Content) -> String {
    let mut out =
        String::from("| Place | Floor | Keeper | Level | Lair |\n|---|:---:|---|:---:|---|\n");
    let mut branches: Vec<_> = content.dungeons().collect();
    branches.sort_by(|a, b| a.id.cmp(&b.id));
    // A Pit's warden is told on the Pits' page.
    for d in branches.into_iter().filter(|d| d.endless.is_some()) {
        for boss in &d.bosses {
            let creature = content.creature(boss.creature);
            let lair = (content.vaults().iter())
                .find(|v| v.id() == boss.vault)
                .map_or(boss.vault.as_str(), |v| v.template.name.as_str());
            let _ = writeln!(
                out,
                "| {} | {} | [{}](creatures.md#creature-{}) | {} | {lair} |",
                d.name, boss.depth, creature.name, creature.id, creature.level
            );
        }
    }
    out
}

/// Every floor of every branch with a danger: its generator, size, danger, and the weight of
/// each type that lives there at that danger. Branches by id, floors by depth.
pub(super) fn dungeon_floors(content: &Content) -> String {
    let mut out = String::from(
        "| Floor | Generator | Size | Danger | Drawn, by weight |\n|---|---|---|---|---|\n",
    );
    let mut branches: Vec<_> = content.dungeons().collect();
    branches.sort_by(|a, b| a.id.cmp(&b.id));
    let mut any = false;
    for d in branches {
        let Some(s) = &d.spawning else { continue };
        // Its floors are drawn as they are made: `endless_branches` tells them.
        if d.endless.is_some() {
            continue;
        }
        for depth in 1..=d.depth {
            let Some(plan) = d.plan(depth) else { continue };
            let Some(rule) = plan.danger else { continue };
            any = true;
            let danger = rule.at(depth, 1);
            let generator = plan.generator.kind().name();
            // A climbing castle's top floor is its open roof.
            let roof = if d.is_roof(depth) { " (roof)" } else { "" };
            let mut kinds: Vec<_> = (s.population.iter())
                .map(|&c| {
                    let def = content.creature(c);
                    let factor = content.creature_rarity(def.rarity).factor;
                    // A family weighs as its member at the danger.
                    let level = (content.family_levels(c))
                        .map_or(def.level, |(from, to)| danger.clamp(from, to));
                    (danger::weight(level, factor, danger), def)
                })
                .filter(|(w, _)| *w > 0)
                .collect();
            kinds.sort_by(|a, b| (b.0, &a.1.name).cmp(&(a.0, &b.1.name)));
            let drawn: Vec<String> = (kinds.iter())
                .map(|(w, def)| format!("{} {w}", def.name))
                .collect();
            let scaled = if rule.scales() { " (at level 1)" } else { "" };
            let _ = writeln!(
                out,
                "| {} | {generator}{roof} | {}×{} | {danger}{scaled} | {} |",
                d.level_name(depth),
                plan.width,
                plan.height,
                if drawn.is_empty() {
                    "nothing".to_string()
                } else {
                    drawn.join(", ")
                }
            );
        }
    }
    if !any {
        out.push_str("| (no branch has a danger yet) | | | | |\n");
    }
    out
}

/// Trap types by name, each linked to its row: `[arrow trap](traps.md#trap-arrow), [pit](...)`.
fn trap_names(content: &Content, traps: impl IntoIterator<Item = TrapId>) -> String {
    let mut defs: Vec<_> = traps.into_iter().map(|t| content.trap(t)).collect();
    defs.sort_by(|a, b| a.name.cmp(&b.name));
    defs.dedup_by(|a, b| a.id == b.id);
    let names: Vec<String> = (defs.iter())
        .map(|t| link(Term::Trap, &t.id, &t.name))
        .collect();
    names.join(", ")
}

/// The wizards' towers floor by floor (#1788): each floor's danger (the ground floor's is its
/// clearing's, for its traps; the floors above by the branch's rule; the top has none), its
/// traps, and who keeps it. Towers by their ground floor's danger, floors from the ground up;
/// a test tower without a danger (the showcase's) is left out.
pub(super) fn towers(content: &Content) -> String {
    let mut out = String::from("| Floor | Danger | Traps | Who is there |\n|---|:---:|---|---|\n");
    let mut towers: Vec<_> = (content.dungeons())
        .filter(|d| d.spawning.is_some())
        .filter_map(|d| Some((d, d.tower.as_ref()?)))
        .collect();
    let ground_danger = |clearing: &str| {
        (content.spawning(clearing)).map_or(0, |(rule, depth, _)| rule.at(depth, 1))
    };
    towers.sort_by_key(|(d, t)| (ground_danger(&t.clearing), d.name.clone()));
    for (d, t) in towers {
        // The ground floor: the clearing's hand-placed traps and its comers.
        let ground = content.level(&t.clearing).expect("a tower's clearing");
        let hidden = ground.traps.values().filter(|tr| !tr.known).count();
        let seen = ground.traps.len() - hidden;
        let kinds = trap_names(content, ground.traps.values().map(|tr| tr.kind));
        let comers = match content.spawning(&t.clearing) {
            Some((_, _, s)) => {
                format!("now and then from outside: {}", population_text(content, s))
            }
            None => "nobody".into(),
        };
        let _ = writeln!(
            out,
            "| {} 1, the ground floor | {} | {seen} in sight and {hidden} hidden, laid by hand: \
             {kinds} | {comers} |",
            d.name,
            ground_danger(&t.clearing)
        );
        // The floors above, new each run.
        let Some(first) = d.plan(1) else { continue };
        let [least, most] = first.traps_per_level;
        let kinds = trap_names(content, first.traps.iter().copied());
        for depth in 1..=d.depth {
            let Some(rule) = d.plan(depth).and_then(|p| p.danger) else {
                continue;
            };
            // Who they are is said once, on the first floor above the ground.
            let folk = match &d.spawning {
                Some(s) if depth == 1 => format!(
                    "the household, {}: {}",
                    count_text(s.count),
                    population_text(content, s)
                ),
                Some(s) => format!("the same household, {}", count_text(s.count)),
                None => "nobody".into(),
            };
            let _ = writeln!(
                out,
                "| {} | {} | {least} to {most}, all hidden: {kinds} | {folk} |",
                d.level_name(depth),
                rule.at(depth, 1)
            );
        }
        // The top: a home, with no danger, no traps, and its wizard.
        let top = content.level(&t.top).expect("a tower's top");
        let wizards: Vec<String> = (top.creatures.iter())
            .filter(|c| content.has_tag(c.creature, "tower_wizard"))
            .map(|c| {
                let def = content.creature(c.creature);
                format!("{} (level {})", def.name, def.level)
            })
            .collect();
        let _ = writeln!(
            out,
            "| {} {}, the top | none | none | {}, at home |",
            d.name,
            t.floors,
            wizards.join(", ")
        );
    }
    out
}

/// The weight of a creature type in a draw, by how far its level is below the danger.
pub(super) fn danger_weights(_: &Content) -> String {
    let mut out = String::from("| Its level | Weight |\n|---|---|\n");
    let d = 20u8;
    let rows = [
        ("above the danger".to_string(), d + 1),
        ("the danger".into(), d),
        ("1 below".into(), d - 1),
        ("2 below".into(), d - 2),
        ("3 below".into(), d - 3),
        (format!("4 to {TOO_WEAK} below"), d - 4),
        (format!("{} or more below", TOO_WEAK + 1), d - TOO_WEAK - 1),
    ];
    for (name, level) in rows {
        let _ = writeln!(out, "| {name} | {} |", danger::level_weight(level, d));
    }
    out
}

/// The creature rarities and their factors, in file order (commonest first), with the types of
/// each that some population or stray draw may bring, by name.
pub(super) fn creature_rarities(content: &Content) -> String {
    let mut out = String::from("| Rarity | Weight | Drawn among |\n|---|---:|---|\n");
    let branches = content.dungeons().filter_map(|d| d.spawning.as_ref());
    let levels = content
        .levels()
        .filter_map(|l| Some(&l.spawning.as_ref()?.1));
    let drawn: BTreeSet<_> = (branches.chain(levels))
        .flat_map(|s| s.population.iter().chain(&s.generic).copied())
        .collect();
    for (i, tier) in content.creature_rarities().iter().enumerate() {
        let mut names: Vec<&str> = (drawn.iter())
            .map(|&c| content.creature(c))
            .filter(|def| def.rarity == i)
            .map(|def| def.name.as_str())
            .collect();
        names.sort_unstable();
        let names = if names.is_empty() {
            "-".to_string()
        } else {
            names.join(", ")
        };
        let _ = writeln!(out, "| {} | {}% | {names} |", tier.name, tier.factor);
    }
    out
}

/// The weight of the kinds not hostile to the player (#1195): `[defaults]`'s `neutral`, and the
/// kinds of the dungeons' populations it scales, by name.
pub(super) fn neutral_weight(content: &Content) -> String {
    let Some(odds) = content.draw_odds() else {
        return "(no defaults)\n".into();
    };
    let player = content.creature_id("player");
    let branches = content.dungeons().filter_map(|d| d.spawning.as_ref());
    let levels = content
        .levels()
        .filter_map(|l| Some(&l.spawning.as_ref()?.1));
    let mut names: Vec<&str> = (branches.chain(levels))
        .flat_map(|s| s.population.iter().copied())
        .filter(|&c| player.is_some_and(|p| content.stance(c, p) != Stance::Hostile))
        .map(|c| content.creature(c).name.as_str())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    names.sort_unstable();
    let names = if names.is_empty() {
        "-".to_string()
    } else {
        names.join(", ")
    };
    let mut out =
        String::from("| Kind | Weight | Among the dungeons' own folk |\n|---|---:|---|\n");
    let _ = writeln!(out, "| hostile to you | 100% | the rest |");
    let _ = writeln!(out, "| not hostile to you | {}% | {names} |", odds.neutral);
    out
}

/// The default odds of a draw (`data/dungeons.toml`'s `[defaults]`): strays, out-of-depth
/// draws, and how far deeper those go, each as a share of all draws.
pub(super) fn draw_odds(content: &Content) -> String {
    let Some(Odds {
        stray,
        above_danger,
        deeper,
        dread_one_in,
        ..
    }) = content.draw_odds()
    else {
        return "(no defaults)\n".into();
    };
    let mut out = String::from("| A draw | Chance |\n|---|---:|\n");
    let _ = writeln!(out, "| a stray, from the generic list | {stray}% |");
    let _ = writeln!(
        out,
        "| [dread](#dread), among the dread kinds alone | 1 in {dread_one_in} ({}) |",
        percent(100.0 / f64::from(dread_one_in.max(1)))
    );
    let _ = writeln!(out, "| out of depth, all told | {above_danger}% |");
    let (ood, more) = (f64::from(above_danger) / 100.0, f64::from(deeper) / 100.0);
    // No cap (#1711): the first few steps one by one, then the rest together.
    let shown = 3;
    for step in 0..=shown {
        // `step` further steps, then a miss.
        let chance = ood * more.powi(step) * (1.0 - more);
        let _ = writeln!(
            out,
            "| {} deeper than the danger | {} |",
            step + 1,
            percent(chance * 100.0)
        );
    }
    let rest = ood * more.powi(shown + 1);
    let _ = writeln!(
        out,
        "| {} or more deeper, with no limit | {} |",
        shown + 2,
        percent(rest * 100.0)
    );
    out
}

/// One in `n` in words with its percent: `1 in 100 (1%)`.
fn one_in(n: u16) -> String {
    format!("1 in {n} ({})", percent(100.0 / f64::from(n.max(1))))
}

/// How often a draw is dread, place by place (docs/design/monster-dread.md §8): every branch with
/// a danger by id, its floors grouped where the chance is the same (an endless branch's curve by
/// its steps, each at the first floor of its danger, then floors past the last until the least),
/// then every hand-made level with a danger by id.
pub(super) fn dread_draws(content: &Content) -> String {
    let mut out = String::from("| Place | Floors | A draw is dread |\n|---|---|---|\n");
    let mut branches: Vec<_> = content.dungeons().collect();
    branches.sort_by(|a, b| a.id.cmp(&b.id));
    for d in branches {
        let Some(s) = &d.spawning else { continue };
        let at = |depth: u32| d.dread_one_in(depth).unwrap_or(s.odds.dread_one_in);
        let name = &d.name;
        if let Some(curve) = &d.dread {
            // The curve is by danger (#2094): each step from the first floor of its danger.
            let rule = d.plan(1).and_then(|p| p.danger);
            let per = rule.map_or(0, |r| u32::from(r.per_depth));
            let floor_of = |danger: u32| match rule {
                Some(r) if per > 0 => 1 + danger.saturating_sub(r.base.into()).div_ceil(per),
                _ => 1,
            };
            let first = curve.steps.first().map_or(1, |&(from, _)| floor_of(from));
            if first > 1 {
                let _ = writeln!(out, "| {name} | 1 to {} | {} |", first - 1, one_in(at(1)));
            }
            for pair in curve.steps.windows(2) {
                let ((from, n), (next, _)) = (pair[0], pair[1]);
                let (from, next) = (floor_of(from), floor_of(next));
                let _ = writeln!(out, "| {name} | {from} to {} | {} |", next - 1, one_in(n));
            }
            let Some(&(last, _)) = curve.steps.last() else {
                continue;
            };
            let last = floor_of(last);
            let Some(halves) = curve.halves else {
                let _ = writeln!(out, "| {name} | {last} on | {} |", one_in(at(last)));
                continue;
            };
            // Past the last step, a floor every half a halving until the least is reached.
            let step = (halves / 2 / per.max(1)).max(1);
            let mut depth = last;
            loop {
                let n = at(depth);
                if n <= curve.least {
                    let _ = writeln!(out, "| {name} | {depth} on | {} |", one_in(n));
                    break;
                }
                let _ = writeln!(out, "| {name} | {depth} | {} |", one_in(n));
                depth += step;
            }
            continue;
        }
        let mut from = 1;
        for depth in 1..=d.depth {
            let n = at(depth);
            if depth < d.depth && at(depth + 1) == n {
                continue;
            }
            let floors = match (from, depth) {
                (a, b) if a == b => a.to_string(),
                (a, b) => format!("{a} to {b}"),
            };
            let _ = writeln!(out, "| {name} | {floors} | {} |", one_in(n));
            from = depth + 1;
        }
    }
    let mut levels: Vec<_> = (content.levels())
        .filter_map(|l| Some((l, &l.spawning.as_ref()?.1)))
        .collect();
    levels.sort_by(|(a, _), (b, _)| a.id.cmp(&b.id));
    for (l, s) in levels {
        let _ = writeln!(out, "| {} | — | {} |", l.name, one_in(s.odds.dread_one_in));
    }
    out
}
