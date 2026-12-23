//! Ore veins (`vein.rs`): only of a branch's own ores and at their dangers; a floor's veins change
//! nothing but walls and the rock behind them.

use super::*;
use crate::content::Mined;
use crate::test_support::scene;
use std::sync::Arc;

/// The built-in content with veins on every floor (`[veins] chance` 100), or on none (0), and a
/// one-floor rooms branch `mine` at `danger` with `ores` (a line of its file, or empty).
fn content(chance: u8, danger: u8, ores: &str) -> Arc<Content> {
    let branch = format!(
        "[[dungeon]]\nid = \"mine\"\nname = \"Mine\"\ndepth = 1\n[dungeon.level]\n\
         generator = {{ kind = \"voronoi\" }}\nsize = [60, 30]\n{ores}\ndanger = {danger}\n\
         population = [\"rat\"]\npopulation_count = 0\n"
    );
    let chance = format!("[veins]\nchance = {chance}\n");
    (scene("").file("data/dungeons/mine.toml", &branch))
        .edit("mining", "[veins]\nchance = 20\n", &chance)
        .content()
}

/// Every vein cell of `level` with its metal's id and the danger its row starts at.
fn veins(content: &Content, level: &LevelTemplate) -> Vec<(Pos, String, u32)> {
    let rules = content.mining();
    (level.terrain.iter())
        .filter_map(|(p, t)| {
            let metal = rules.vein_of(*t)?;
            let row = (rules.finds.iter())
                .find(|f| f.what == Mined::Ore(metal))
                .expect("its row");
            Some((p, content.material(metal).id.clone(), row.danger))
        })
        .collect()
}

#[test]
fn a_branch_s_allow_list_keeps_its_veins_and_shallow_floors_hold_no_precious_ore() {
    let content = content(100, 2, "ores = [\"copper\", \"gold\"]");
    for seed in 0..5 {
        let level = generate(&content, ("showcase", seed), "mine:1", None).expect("generates");
        let found = veins(&content, &level);
        assert!(!found.is_empty(), "seed {seed}: every floor has veins here");
        // Gold starts at danger 6: only copper.
        assert!(found.iter().all(|(_, m, _)| m == "copper"), "{found:?}");
        // A vein shows: some cell of the floor's veins touches open ground.
        let open = |p: Pos| {
            (Dir::ALL.iter()).any(|d| {
                (level.terrain.get(p.step(*d))).is_some_and(|t| content.terrain(*t).walkable)
            })
        };
        assert!(
            found.iter().any(|(p, _, _)| open(*p)),
            "seed {seed}: hidden"
        );
    }
}

#[test]
fn veins_change_only_rock() {
    let (with, without) = (content(100, 5, ""), content(0, 5, ""));
    let wall = with.terrain_id("wall").expect("wall");
    let void = with.terrain_id("void").expect("void");
    for seed in 0..5 {
        let a = generate(&with, ("showcase", seed), "mine:1", None).expect("generates");
        let b = generate(&without, ("showcase", seed), "mine:1", None).expect("generates");
        assert!(veins(&without, &b).is_empty() && !veins(&with, &a).is_empty());
        let rules = with.mining();
        for (p, t) in a.terrain.iter().filter(|(p, t)| **t != b.terrain[*p]) {
            assert!(rules.vein_of(*t).is_some(), "seed {seed} {p}");
            assert!([wall, void].contains(&b.terrain[p]), "seed {seed} {p}");
        }
        assert_eq!(a.objects, b.objects);
        assert_eq!(a.traps, b.traps);
        assert_eq!(a.creatures.len(), b.creatures.len());
    }
}
