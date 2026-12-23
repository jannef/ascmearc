//! Cutting a gem (`world/crafting/cut.rs`):
//! the bands at their margin edges, a failure by enough shattering it, a finer cut keeping the
//! size and a failure or a cut no finer losing one, the refusals with no time, an interruption,
//! the marks, Master's hand, and a replay.

use super::rigged::{at_bench, natural_for, rig_naturals};
use crate::content::{CutId, Cutting, Gems};
use crate::item_parts::ItemPart;
use crate::object::Stack;
use crate::skills::SkillId;
use crate::stats::{PerStat, Stat, Stats};
use crate::test_support::{
    CONTENT, Scene, gives, gives_stack, plain_marks, refuses, replays_and_saves, scene, texts,
    times_said, trained,
};
use crate::world::*;

/// A hall with a large rough ruby on the floor east of the player, and at `k` a kobold, when
/// asked for.
fn bench() -> Scene {
    scene(
        "
###########
#.........#
#.@.......#
#.........#
#.......k.#
###########",
    )
    .legend('k', "")
    .level("ambient = [120, 120, 120, 0]")
    .level(
        "[[item]]\nat = [3, 2]\nobject = \"gem\"\nparts = [{ of = \"ruby\", size \
= \"large\", cut = \"uncut\" }]",
    )
}

/// A hall with no one in it, or with a kobold in sight. The player is a human commoner carrying
/// nothing, Jewelcraft 100 with no marks, every score 10 (a modifier of 0), `seed` their fate.
fn world(kobold: bool, seed: u64) -> World {
    let mut w = at_bench(bench(), kobold, seed);
    trained(&mut w, "jewelcraft", Some(100));
    w
}

fn jewelcraft(w: &World) -> SkillId {
    w.content.skill_id("jewelcraft").expect("jewelcraft")
}

fn gems() -> &'static Gems {
    CONTENT.gems()
}

fn cutting(size: &str, cut_: &str) -> Cutting {
    Cutting {
        size: gems().size_id(size).expect(size),
        cut: cut(cut_),
    }
}

fn cut(id: &str) -> CutId {
    gems().cut_id(id).expect(id)
}

/// `count` loose gems of `gem` cut as `size` and `cut`.
fn loose(w: &World, gem: &str, size: &str, cut: &str, count: u32) -> Stack {
    let c = &w.content;
    let material = c.material_id(gem).expect(gem);
    let part = ItemPart::gem(c, None, material, cutting(size, cut));
    Stack::new(gems().object, count).with_parts(vec![part])
}

/// [`loose`] gems at the end of the pack.
fn gives_gem(w: &mut World, gem: &str, size: &str, cut: &str, count: u32) {
    let stack = loose(w, gem, size, cut, count);
    gives_stack(w, stack);
}

fn pack(w: &World) -> Vec<String> {
    (w.state.player().inventory.iter())
        .map(|s| s.describe(&w.content))
        .collect()
}

fn cut_action(item: usize) -> Action {
    Action::Craft {
        recipe: "cut".into(),
        picks: vec![Some(item)],
    }
}

/// With steps of 5, shattering at a failure by 10.
#[test]
fn each_band_starts_at_its_margin_edge() {
    let reaches = |id| CutBand::Cut(cut(id));
    for (margin, band) in [
        (-30, CutBand::Shattered),
        (-10, CutBand::Shattered),
        (-9, CutBand::Failed),
        (-1, CutBand::Failed),
        (0, reaches("crude")),
        (4, reaches("crude")),
        (5, reaches("fair")),
        (9, reaches("fair")),
        (10, reaches("fine")),
        (14, reaches("fine")),
        (15, reaches("exquisite")),
        (19, reaches("exquisite")),
        (20, reaches("flawless")),
        (40, reaches("flawless")),
    ] {
        assert_eq!(cut_band(gems(), 5, 10, margin), band, "margin {margin}");
    }
}

/// A finer cut keeps the size (spell components §9.2); a failure or a cut no finer keeps the
/// cut and takes a size, and a tiny stone has none to lose.
#[test]
fn a_cut_comes_to_its_band_from_the_gems_own_state() {
    let reaches = |id| CutBand::Cut(cut(id));
    for (from, band, left) in [
        (("large", "uncut"), CutBand::Shattered, None),
        (
            ("large", "uncut"),
            CutBand::Failed,
            Some(("medium", "uncut")),
        ),
        (
            ("large", "uncut"),
            reaches("crude"),
            Some(("large", "crude")),
        ),
        (
            ("large", "uncut"),
            reaches("flawless"),
            Some(("large", "flawless")),
        ),
        (("tiny", "uncut"), CutBand::Failed, None),
        (("tiny", "uncut"), reaches("crude"), Some(("tiny", "crude"))),
        (
            ("medium", "fair"),
            reaches("fine"),
            Some(("medium", "fine")),
        ),
        (("medium", "fine"), CutBand::Failed, Some(("small", "fine"))),
        (
            ("medium", "fine"),
            reaches("crude"),
            Some(("small", "fine")),
        ),
        (("medium", "fine"), reaches("fine"), Some(("small", "fine"))),
        (
            ("tiny", "fair"),
            reaches("exquisite"),
            Some(("tiny", "exquisite")),
        ),
        (("tiny", "fair"), reaches("fair"), None),
    ] {
        let left = left.map(|(size, cut)| cutting(size, cut));
        let from = cutting(from.0, from.1);
        assert_eq!(cut_outcome(from, band), left, "{from:?}, {band:?}");
    }
}

/// Spell components §9.2: a cut that makes a gem finer always raises its worth, at every size
/// and from every cut to every finer one.
#[test]
fn a_finer_cut_always_raises_a_gems_worth() {
    let ruby = CONTENT.material_id("ruby").expect("ruby");
    let def = CONTENT.material(ruby).gem.as_ref().expect("a gem");
    let g = gems();
    for size in 0..g.sizes().len() as u8 {
        for from in 0..g.cuts().len() as u8 {
            for to in from + 1..g.cuts().len() as u8 {
                let from = Cutting {
                    size: crate::content::GemSizeId(size),
                    cut: CutId(from),
                };
                let made = cut_outcome(from, CutBand::Cut(CutId(to))).expect("kept");
                assert!(g.value(def, made) > g.value(def, from), "{from:?} to {to}");
            }
        }
    }
}

#[test]
fn the_list_offers_any_uncut_gem_and_cut_ones_with_room_to_cut() {
    let w = world(false, 1);
    let c = &w.content;
    assert!(cuttable(c, &loose(&w, "ruby", "tiny", "uncut", 1)));
    assert!(cuttable(c, &loose(&w, "ruby", "huge", "exquisite", 1)));
    assert!(cuttable(c, &loose(&w, "ruby", "tiny", "crude", 1)));
    assert!(!cuttable(c, &loose(&w, "ruby", "huge", "flawless", 1)));
    let sword = c.object_id("long_sword").expect("sword");
    assert!(!cuttable(c, &Stack::one(sword)));
}

#[test]
fn a_cut_takes_half_an_hour_changes_one_gem_and_marks_jewelcraft() {
    let mut w = world(false, 3);
    gives_gem(&mut w, "ruby", "large", "uncut", 2);
    let start = w.state.time;
    w.apply(&cut_action(0));
    assert_eq!(
        w.state.time.since(start).as_seconds(),
        1800,
        "{:?}",
        texts(&w)
    );
    assert!(
        times_said(&w, "You set to cutting the uncut large ruby.") > 0,
        "{:?}",
        texts(&w)
    );
    let p = pack(&w);
    // The other stays as it was; the one cut is whatever came of the check (or nothing).
    assert_eq!(p[0], "an uncut large ruby", "{p:?}");
    assert!(p.len() <= 2, "{p:?}");
    let jewel = jewelcraft(&w);
    assert!(w.state.player().skills.get(jewel).map(|t| t.marks) > Some(0));
}

/// Rigs the cut of the loose gem at `item` to come to `margin`: its check, drawn as the
/// recipe's time is up.
fn rig_cut(w: &mut World, item: usize, margin: i32) {
    let c = w.content.clone();
    let def = c.recipe(c.recipes().id("cut").expect("cut"));
    let (gem, _) = w.state.player().inventory[item].gem(&c).expect("a gem");
    let (modifier, against) = w.gem_check(def, gem);
    let natural = natural_for(margin, modifier, against);
    rig_naturals(
        w,
        u64::from(w.craft_seconds(def.seconds)),
        "cut/player",
        [natural],
    );
}

/// An uncut large ruby (against 16) cut at Jewelcraft 100 and Dexterity 1 (+3), its check
/// rigged to come to `margin`: the world after.
fn cut_large_ruby(margin: i32) -> World {
    let mut w = world(false, 0);
    let mut scores = PerStat::splat(10);
    scores[Stat::Dexterity] = 1;
    w.edit_player().stats = Stats::new(scores, PerStat::splat(10));
    gives_gem(&mut w, "ruby", "large", "uncut", 1);
    rig_cut(&mut w, 0, margin);
    w.apply(&cut_action(0));
    w
}

/// Failed by `cut_shatters_by` (10) or more: shattered.
#[test]
fn a_cut_failed_by_shatters_by_shatters_the_gem_and_says_so() {
    let w = cut_large_ruby(-10);
    assert!(times_said(&w, "The ruby shatters.") > 0, "{:?}", texts(&w));
    assert!(pack(&w).is_empty());
}

/// Failed by less: a size smaller, still uncut.
#[test]
fn a_cut_failed_by_less_splits_the_stone_and_says_so() {
    for margin in [-9, -1] {
        let w = cut_large_ruby(margin);
        assert!(
            times_said(&w, "The stone splits badly; what is left is smaller.") > 0,
            "{margin}: {:?}",
            texts(&w)
        );
        assert_eq!(pack(&w), ["an uncut medium ruby"]);
        assert!(times_said(&w, "It is now an uncut medium ruby.") > 0);
    }
}

/// Made into the crude band (margin 0 to 4): roughed out, its size kept (§9.2).
#[test]
fn a_crude_cut_roughs_it_out_and_keeps_its_size() {
    let w = cut_large_ruby(0);
    assert!(times_said(&w, "You rough it out.") > 0, "{:?}", texts(&w));
    assert_eq!(pack(&w), ["a large crude ruby"]);
}

/// Made into the fair band (margin 5): cut, its size kept.
#[test]
fn a_better_cut_cuts_the_stone_and_keeps_its_size() {
    let w = cut_large_ruby(5);
    assert!(times_said(&w, "You cut the stone.") > 0, "{:?}", texts(&w));
    let gem = w.state.player().inventory[0]
        .gem(&w.content)
        .expect("a gem");
    assert_eq!(gem.1, cutting("large", "fair"));
}

/// A loose `gem` cut as `size` and `cut`, cut at Jewelcraft 100, its check rigged to come to
/// `margin`: the world after.
fn recut(gem: &str, size: &str, cut: &str, margin: i32) -> World {
    recut_by(world(false, 0), gem, size, cut, margin)
}

/// [`recut`] by the player of `w`.
fn recut_by(mut w: World, gem: &str, size: &str, cut: &str, margin: i32) -> World {
    gives_gem(&mut w, gem, size, cut, 1);
    rig_cut(&mut w, 0, margin);
    w.apply(&cut_action(0));
    w
}

/// A re-cut into a finer band (fine, margin 10) keeps the size and says so.
#[test]
fn a_recut_made_finer_cuts_the_stone_again_and_keeps_its_size() {
    let w = recut("ruby", "medium", "fair", 10);
    assert!(
        times_said(&w, "You cut the stone again.") > 0,
        "{:?}",
        texts(&w)
    );
    assert_eq!(pack(&w), ["a medium fine ruby"]);
}

/// A re-cut into a band no finer (fair, margin 5) keeps the cut, a size smaller.
#[test]
fn a_recut_no_finer_takes_stone_and_says_so() {
    let w = recut("ruby", "medium", "fair", 5);
    assert!(
        times_said(&w, "You take off more stone and make it no finer.") > 0,
        "{:?}",
        texts(&w)
    );
    let gem = w.state.player().inventory[0]
        .gem(&w.content)
        .expect("a gem");
    assert_eq!(gem.1, cutting("small", "fair"));
}

/// Master's hand eases a made cut by its grade: a margin short of the fine band by that much
/// is cut fine, and one more short is not (a small fair ruby, "a ruby"); a failure, which eased
/// would be a crude cut, stays one.
#[test]
fn masters_hand_cuts_a_gem_finer() {
    let master = || {
        let mut w = world(false, 0);
        w.player_takes("masters_hand", None);
        w
    };
    let ease = master()
        .state
        .player()
        .talent_mods(&CONTENT)
        .craft
        .grade_ease;
    assert!(ease > 0);
    for (size, cut, margin, left) in [
        ("medium", "fair", 10 - ease, "a medium fine ruby"),
        ("medium", "fair", 9 - ease, "a ruby"),
        ("large", "uncut", -1, "an uncut medium ruby"),
    ] {
        let w = recut_by(master(), "ruby", size, cut, margin);
        assert_eq!(pack(&w), [left], "margin {margin}");
    }
}

/// A tiny cut gem re-cut no finer has no size to lose: it crumbles.
#[test]
fn a_tiny_cut_gem_recut_no_finer_crumbles() {
    let w = recut("garnet", "tiny", "fair", 5);
    assert!(
        times_said(
            &w,
            "The stone crumbles under your tools; nothing worth keeping is left."
        ) > 0,
        "{:?}",
        texts(&w)
    );
    assert!(pack(&w).is_empty());
}

/// An uncut tiny garnet cut at Jewelcraft 100, its check rigged to come to `margin`, each mark
/// counted once: the world after.
fn cut_tiny_garnet(margin: i32) -> World {
    let mut w = world(false, 0);
    plain_marks(&mut w);
    gives_gem(&mut w, "garnet", "tiny", "uncut", 1);
    rig_cut(&mut w, 0, margin);
    w.apply(&cut_action(0));
    w
}

/// A failure takes a size: of a tiny stone, nothing is left.
#[test]
fn a_tiny_stone_failed_crumbles() {
    let w = cut_tiny_garnet(-1);
    assert!(
        times_said(
            &w,
            "The stone crumbles under your tools; nothing worth keeping is left."
        ) > 0,
        "{:?}",
        texts(&w)
    );
    assert!(pack(&w).is_empty());
}

/// Jewelcraft is marked whatever came of the cut.
#[test]
fn a_failed_cut_marks_jewelcraft() {
    let w = cut_tiny_garnet(-1);
    let jewel = jewelcraft(&w);
    assert!(w.state.player().skills.get(jewel).map(|t| t.marks) > Some(0));
}

#[test]
fn every_refusal_takes_no_time() {
    let mut w = world(false, 1);
    gives_gem(&mut w, "ruby", "huge", "flawless", 1);
    gives(&mut w, "long_sword", 1);
    for (action, line) in [
        (cut_action(0), "It could not be finer."),
        (cut_action(1), "That is no loose gem."),
        (cut_action(9), "You carry no such thing."),
        (
            Action::Craft {
                recipe: "cut".into(),
                picks: Vec::new(),
            },
            "You must choose the gem.",
        ),
        (
            Action::Craft {
                recipe: "cut".into(),
                picks: vec![Some(0), Some(1)],
            },
            "That is more than the work takes.",
        ),
    ] {
        refuses(&mut w, &action, line);
    }
}

#[test]
fn an_interrupted_cut_spends_nothing() {
    let mut w = world(true, 4);
    gives_gem(&mut w, "ruby", "large", "uncut", 1);
    let start = w.state.time;
    w.apply(&cut_action(0));
    assert!(
        (w.messages().iter()).any(|m| m.text.ends_with("you put down your work.")),
        "{:?}",
        texts(&w)
    );
    assert!(w.state.time.since(start).as_seconds() < 1800);
    assert_eq!(pack(&w), ["an uncut large ruby"]);
}

#[test]
fn a_cut_replays() {
    // As the scenario starts: a large uncut ruby lies east of the player.
    // A gnome, trained in Jewelcraft from birth: the untrained make nothing.
    let w = bench().character("gnome,commoner").seed(8).world();
    let (w, _) = replays_and_saves(w, "move:E pickup craft:cut:a wait");
    let begun = "You set to cutting the uncut large ruby.";
    assert_eq!(times_said(&w, begun), 1, "{:?}", texts(&w));
}
