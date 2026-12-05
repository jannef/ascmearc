//! Neutral animals in the dungeons (#1195): the share of creatures not hostile to the player
//! among a branch floor's population and its timed spawns, with `[defaults]`'s `neutral` and
//! with it at 100 (as before).

use super::*;
use crate::content::{ContentFiles, CreatureId, Stance, danger};
use crate::rng::Rng;
use crate::test_support::CONTENT;
use std::collections::BTreeMap;
use std::sync::LazyLock;

/// The built-in content with neutral animals at their whole weight.
static BEFORE: LazyLock<Content> = LazyLock::new(|| {
    let mut files = ContentFiles::builtin();
    let (path, text) = (files.table("dungeons").next())
        .map(|(p, t)| (p.to_string(), t.to_string()))
        .expect("data/dungeons.toml");
    assert!(text.contains("\nneutral = 10\n"), "the shipped default");
    files.insert(
        &path,
        &text.replace("\nneutral = 10\n", "\nneutral = 100\n"),
    );
    Content::load(&files).expect("builtin")
});

/// Counts: (neutral, all).
type Share = [u32; 2];

/// Every branch floor with a population drawn (an endless branch's first 30; not the test
/// world's quiet Depths, whose patrols are placed) whose odds scale the neutral.
fn floors(content: &Content) -> Vec<String> {
    let mut ids = Vec::new();
    for def in content.dungeons() {
        let depth = if def.endless.is_some() { 30 } else { def.depth };
        for d in 1..=depth {
            let id = format!("{}:{d}", def.id);
            let drawn = |(_, _, s): (_, _, &crate::content::Spawning)| {
                s.count != crate::content::Count::Fixed(0)
            };
            if content.spawning(&id).is_some_and(drawn) {
                ids.push(id);
            }
        }
    }
    ids
}

fn neutral(content: &Content, c: CreatureId) -> bool {
    let player = content.creature_id("player").expect("player");
    content.stance(c, player) != Stance::Hostile
}

/// Per branch whose own `neutral` is under 100: the floors' populations (den sleepers aside)
/// over `seeds`, and `draws` timed-spawn draws a floor.
fn shares(content: &Content, seeds: u64, draws: u32) -> BTreeMap<String, (Share, Share)> {
    let mut out: BTreeMap<String, (Share, Share)> = BTreeMap::new();
    for id in floors(content) {
        let branch = id.split(':').next().expect("a branch").to_string();
        let e = out.entry(branch).or_default();
        let (rule, at, spawning) = content.spawning(&id).expect("spawning");
        // Only the drawn count as neutral: not a shop's keeper, who is placed.
        let drawn = |c| spawning.population.contains(&c) || spawning.generic.contains(&c);
        for seed in 0..seeds {
            let level = generate(content, ("ascmearc", seed), &id, None).expect("generates");
            for c in level.creatures.iter().filter(|c| !c.asleep) {
                e.0[0] += u32::from(drawn(c.creature) && neutral(content, c.creature));
                e.0[1] += 1;
            }
        }
        let danger = rule.at(at, 1);
        let odds = content.draw_odds_at(&id).expect("odds");
        let none = Default::default();
        let own = content.draw_candidates(&spawning.population, &none, &odds);
        let generic = content.draw_candidates(&spawning.generic, &none, &odds);
        let mut rng = Rng::spawn(7, &id);
        for _ in 0..draws {
            if let Some(c) = danger::draw(&mut rng, &own, &generic, danger, &odds) {
                e.1[0] += u32::from(neutral(content, c));
                e.1[1] += 1;
            }
        }
    }
    out
}

fn percent([n, all]: Share) -> f64 {
    f64::from(n) * 100.0 / f64::from(all.max(1))
}

/// The branches whose odds scale the neutral (Ælfhām's fey keep their weight) and whose floors
/// draw a population ([`floors`]).
fn scaled() -> Vec<String> {
    let drawn = floors(&CONTENT);
    (CONTENT.dungeons())
        .filter(|d| {
            CONTENT
                .draw_odds_at(&format!("{}:1", d.id))
                .is_some_and(|o| o.neutral < 100)
        })
        .filter(|d| {
            drawn
                .iter()
                .any(|id| id.split(':').next() == Some(d.id.as_str()))
        })
        .map(|d| d.id.clone())
        .collect()
}

/// A draw's neutral animals (`draw_candidates`, which a floor's population and its timed spawns
/// draw from) weigh a tenth of what they did, at least 1; the hostile keep their weight.
#[test]
fn neutral_animals_weigh_a_tenth_of_what_they_did_in_a_draw() {
    let scaled = scaled();
    assert!(scaled.iter().any(|b| b == "cealdhlaw"), "{scaled:?}");
    let none = Default::default();
    let mut neutrals = 0;
    for id in floors(&CONTENT)
        .iter()
        .filter(|id| scaled.iter().any(|b| id.starts_with(&format!("{b}:"))))
    {
        let (_, _, spawning) = CONTENT.spawning(id).expect("spawning");
        let odds = CONTENT.draw_odds_at(id).expect("odds");
        assert_eq!(odds.neutral, 10, "{id}: the shipped default");
        let kinds = [spawning.population.as_slice(), spawning.generic.as_slice()].concat();
        let whole = CONTENT.candidates(&kinds, &none);
        let drawn = CONTENT.draw_candidates(&kinds, &none, &odds);
        for (was, now) in whole.iter().zip(&drawn) {
            let want = if neutral(&CONTENT, was.0) {
                neutrals += 1;
                (u32::from(was.2) / 10).max(1)
            } else {
                u32::from(was.2)
            };
            assert_eq!(
                u32::from(now.2),
                want,
                "{id}: {}",
                CONTENT.creature(was.0).id
            );
        }
    }
    assert!(neutrals > 0, "there are neutral animals to scale");
}

#[test]
fn a_floor_holds_as_many_creatures_as_before() {
    let id = "cealdhlaw:1";
    for seed in 0..4 {
        let count = |content: &Content| {
            let level = generate(content, ("ascmearc", seed), id, None).expect("generates");
            level.creatures.len()
        };
        assert_eq!(count(&CONTENT), count(&BEFORE), "seed {seed}");
    }
}

/// Prints the shares per branch, before and after (`--ignored --nocapture`, best in release).
#[test]
#[ignore = "a measurement"]
fn print_neutral_shares() {
    let (after, before) = (shares(&CONTENT, 20, 2000), shares(&BEFORE, 20, 2000));
    for (branch, (floor, spawns)) in after {
        let (bf, bs) = before[&branch];
        println!(
            "| {branch} | {:.1}% → {:.1}% of {} | {:.1}% → {:.1}% of {} |",
            percent(bf),
            percent(floor),
            floor[1],
            percent(bs),
            percent(spawns),
            spawns[1]
        );
    }
}
