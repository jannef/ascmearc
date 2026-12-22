//! The halfling's pipe (docs/dev/items.md "Routes"): only a halfling trained in Woodcraft
//! sees or makes it; its bowl is any wood and its mouthpiece an optional trim; the wood and the
//! trim raise a made pipe's grade (`finer`), to a Masterwork at most, and a failure stays one.

use super::rigged::bare;
use crate::content::RecipeId;
use crate::magic::{Aspect, capacity};
use crate::object::Stack;
use crate::skills::{SkillId, Trained};
use crate::test_support::{gives_pieces, last_text as said, run as apply, scene, trained};
use crate::world::*;

/// The built-in content on a bare floor, the player a `race` craftsperson carrying a knife and
/// nothing else, Woodcraft at 200.
fn world(race: &str) -> World {
    let mut w = scene("#######\n#.....#\n#..@..#\n#.....#\n#######")
        .level("ambient = [120, 120, 120, 0]")
        .start(&format!(
            "character = {{ race = \"{race}\", class = \"craftsperson\" }}"
        ))
        .world();
    bare(&mut w);
    trained(&mut w, "woodcraft", Some(200));
    let knife = w.content.object_id("knife").expect("knife");
    w.edit_player().inventory.push(Stack::one(knife), &content);
    w
}

fn pipe_recipe(w: &World) -> RecipeId {
    w.content.recipes().id("pipe").expect("pipe")
}

fn listed(w: &World) -> bool {
    let skill = w.content.recipe(pipe_recipe(w)).skill;
    (w.perception().recipes(skill).iter()).any(|r| r.id == pipe_recipe(w))
}

/// The pipe made from the picks at a check of natural 12 by `margin`: its grade's word, its
/// parts' materials, and what it can hold.
fn made(w: &mut World, picks: &[Option<usize>], margin: i32) -> (Option<&'static str>, Stack) {
    super::craft_make::make_out_for_test(w, "pipe", picks, margin);
    let pipe = w.content.object_id("pipe").expect("pipe");
    let stack = (w.state.player().inventory.iter())
        .find(|s| s.object == pipe)
        .expect("a pipe")
        .clone();
    (stack.worked().and_then(|k| k.word()), stack)
}

#[test]
fn only_a_halfling_sees_and_makes_the_pipe() {
    let mut dwarf = world("dwarf");
    gives_pieces(&mut dwarf, "wood", 2);
    assert!(!listed(&dwarf));
    let start = dwarf.state.time;
    apply(&mut dwarf, "craft:pipe:b,-");
    assert_eq!(said(&dwarf), "You know no such recipe.");
    assert_eq!(dwarf.state.time, start, "no time");
    let mut halfling = world("halfling");
    gives_pieces(&mut halfling, "wood", 2);
    assert!(listed(&halfling));
    // The bowl of wood, then the mouthpiece's trim, which may be left off.
    gives_pieces(&mut halfling, "horn", 2);
    let steps = halfling.perception().craft_steps(pipe_recipe(&halfling));
    let shown: Vec<(&str, bool)> = (steps.iter()).map(|s| (s.label_en(), s.optional)).collect();
    assert_eq!(shown, [("bowl", false), ("mouthpiece", true)]);
    // Made whole: ten minutes, a plain pipe of the wood.
    let start = halfling.state.time;
    apply(&mut halfling, "craft:pipe:b,-");
    assert!(halfling.state.time.since(start).as_seconds() >= 600);
    let pipe = halfling.content.object_id("pipe").expect("pipe");
    assert!((halfling.state.player().inventory.iter()).any(|s| s.object == pipe));
}

#[test]
fn the_wood_and_the_trim_add_to_the_margin_of_a_made_check() {
    // (bowl, trim, margin): the grade's word. The bands: Fine 6, Marvellous 12, Masterwork 20;
    // hardwood and bone, horn, amber +3, ironwood, ivory, dragonbone +6.
    for (bowl, trim, margin, word) in [
        ("wood", None, 0, None),
        ("hardwood", None, 0, None),
        ("hardwood", None, 3, Some("Fine")),
        ("ironwood", None, 0, Some("Fine")),
        ("wood", Some("bone"), 3, Some("Fine")),
        ("wood", Some("horn"), 2, None),
        ("wood", Some("amber"), 3, Some("Fine")),
        ("wood", Some("ivory"), 0, Some("Fine")),
        ("hardwood", Some("dragonbone"), 3, Some("Marvellous")),
        ("ironwood", Some("dragonbone"), 0, Some("Marvellous")),
        // The check still matters: the best wood and trim want a margin of 8 for a Masterwork.
        ("ironwood", Some("dragonbone"), 7, Some("Marvellous")),
        ("ironwood", Some("dragonbone"), 8, Some("Masterwork")),
        ("hardwood", None, 9, Some("Marvellous")),
    ] {
        let mut w = world("halfling");
        gives_pieces(&mut w, bowl, 4);
        let mouthpiece = trim.map(|t| {
            gives_pieces(&mut w, t, 4);
            2
        });
        let (got, pipe) = made(&mut w, &[Some(1), mouthpiece], margin);
        assert_eq!(got, word, "{bowl} {trim:?} {margin}");
        // Its one aspect is its make.
        if let Some(worked) = pipe.worked() {
            assert_eq!(worked.count(Aspect::Make), worked.improvements() as i32);
        }
        let parts = pipe.parts(&w.content);
        let of = |i: usize| w.content.material(parts[i].material).id.clone();
        assert_eq!(of(0), bowl);
        assert_eq!(of(1), trim.unwrap_or(bowl), "no trim: the bowl's wood");
    }
    // A failure stays one, whatever the trim.
    let mut w = world("halfling");
    gives_pieces(&mut w, "ironwood", 4);
    gives_pieces(&mut w, "dragonbone", 4);
    super::craft_make::make_out_for_test(&mut w, "pipe", &[Some(1), Some(2)], -1);
    assert_eq!(
        said(&w),
        "The work goes wrong, and you save what you can of it."
    );
}

#[test]
fn a_finer_pipe_holds_more_enchantment() {
    let mut plain = world("halfling");
    gives_pieces(&mut plain, "wood", 4);
    let (_, plain) = made(&mut plain, &[Some(1), None], 0);
    let mut best = world("halfling");
    gives_pieces(&mut best, "ironwood", 4);
    gives_pieces(&mut best, "ivory", 4);
    let (word, best_pipe) = made(&mut best, &[Some(1), Some(2)], 8);
    assert_eq!(word, Some("Masterwork"));
    // The base 2; a Masterwork +2; ironwood's binding +1.
    assert_eq!(capacity(&plain, &best.content), 2);
    assert_eq!(capacity(&best_pipe, &best.content), 5);
}
