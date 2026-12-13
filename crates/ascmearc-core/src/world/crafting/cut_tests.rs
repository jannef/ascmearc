//! Cutting a gem (docs/design/recipes.md §5, spell-components.md §9.2; `world/crafting/cut.rs`):
//! the bands at their margin edges, a failure by enough shattering it, a finer cut keeping the
//! size and a failure or a cut no finer losing one, the refusals with no time, an interruption,
//! the marks, the odds the design gives, and a replay.

use super::rigged::{natural_for, rig_naturals};
use crate::action::parse_actions;
use crate::content::{ContentFiles, CutId, Cutting, Gems};
use crate::item_parts::ItemPart;
use crate::object::Stack;
use crate::replay::Replay;
use crate::skills::{SkillId, Trained};
use crate::stats::{PerStat, Stat, Stats};
use crate::test_support::plain_marks;
use crate::test_support::{said_text as said, texts};
use crate::world::*;
use std::sync::LazyLock;

const ROOM: &str = "\
###########
#.........#
#.@.......#
#.........#
#.......k.#
###########
";

/// The built-in content with [`ROOM`] twice: with no one in it, and with a kobold.
static FIXTURE: LazyLock<Arc<Content>> = LazyLock::new(|| {
    let mut files = ContentFiles::builtin();
    for (name, k) in [
        ("test_alone", "\"floor\""),
        (
            "test_watched",
            "{ terrain = \"floor\", creature = \"kobold\" }",
        ),
    ] {
        files.insert(
            &format!("levels/{name}.toml"),
            &format!(
                "name = \"Test\"\nambient = [120, 120, 120, 0]\nmap = '''\n{ROOM}'''\n\
                 [legend]\n\"@\" = {{ terrain = \"floor\", spawn = \"player\" }}\n\"k\" = {k}\n\
                 [[item]]\nat = [3, 2]\nobject = \"gem\"\n\
                 parts = [{{ of = \"ruby\", size = \"large\", cut = \"uncut\" }}]\n"
            ),
        );
        files.insert(
            &format!("scenarios/{name}.toml"),
            &format!(
                "name = \"T\"\nstart_level = \"{name}\"\n\
                 character = {{ race = \"human\", gender = \"female\", class = \"commoner\" }}\n"
            ),
        );
    }
    Arc::new(Content::load(&files).expect("fixture content is valid"))
});

/// A hall with no one in it, or with a kobold in sight. The player is a human commoner carrying
/// nothing, Jewelcraft 100 with no marks, every score 10 (a modifier of 0), `seed` their fate.
fn world(kobold: bool, seed: u64) -> World {
    let scenario = if kobold { "test_watched" } else { "test_alone" };
    let mut w = World::new(FIXTURE.clone(), scenario, Some(seed)).expect("world");
    let content = w.content.clone();
    let me = w.player_mut();
    me.edit(&content).hp_base = 1000;
    me.hp = 1000;
    me.edit(&content).inventory.set_stacks(Vec::new(), &content);
    me.edit(&content)
        .inventory
        .set_equipment(Default::default(), &content);
    me.edit(&content).stats = Stats::new(PerStat::splat(10), PerStat::splat(10));
    let jewel = jewelcraft(&w);
    let mut edit = w.edit_player();
    let skills = &mut edit.skills;
    let mut all: Vec<(SkillId, Trained)> = skills.iter().filter(|(k, _)| *k != jewel).collect();
    all.push((
        jewel,
        Trained {
            value: 100,
            marks: 0,
        },
    ));
    *skills = all.into_iter().collect();
    drop(edit);
    w
}

fn jewelcraft(w: &World) -> SkillId {
    w.content.skill_id("jewelcraft").expect("jewelcraft")
}

fn gems(w: &World) -> &Gems {
    w.content.gems().expect("gems")
}

fn cutting(w: &World, size: &str, cut: &str) -> Cutting {
    let gems = gems(w);
    Cutting {
        size: gems.size_id(size).expect(size),
        cut: gems.cut_id(cut).expect(cut),
    }
}

fn cut(w: &World, id: &str) -> CutId {
    gems(w).cut_id(id).expect(id)
}

/// `count` loose gems of `gem` cut as `size` and `cut`.
fn loose(w: &World, gem: &str, size: &str, cut: &str, count: u32) -> Stack {
    let c = &w.content;
    let material = c.material_id(gem).expect(gem);
    let part = ItemPart::gem(c, None, material, cutting(w, size, cut));
    Stack::new(gems(w).object, count).with_parts(vec![part])
}

fn give(w: &mut World, stack: impl FnOnce(&World) -> Stack) {
    let content = w.content.clone();
    let stack = stack(w);
    w.edit_player()
        .inventory
        .edit_stacks(&content, |v| v.insert(0, stack));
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

/// The step data/recipes.toml gives.
fn step(w: &World) -> i32 {
    w.content.recipes().settings().cut_step
}

#[test]
fn each_band_starts_at_its_margin_edge() {
    let w = world(false, 1);
    let shatters_by = w.content.recipes().settings().cut_shatters_by;
    assert_eq!(shatters_by, 10);
    let band = |margin| cut_band(gems(&w), step(&w), shatters_by, margin);
    assert_eq!(band(-1), CutBand::Failed);
    for (margin, id) in [
        (0, "crude"),
        (4, "crude"),
        (5, "fair"),
        (9, "fair"),
        (10, "fine"),
        (14, "fine"),
        (15, "exquisite"),
        (19, "exquisite"),
        (20, "flawless"),
        (40, "flawless"),
    ] {
        assert_eq!(band(margin), CutBand::Cut(cut(&w, id)), "margin {margin}");
    }
    // Failing by `cut_shatters_by` or more shatters it; less is a plain failure (#2578).
    assert_eq!(band(-9), CutBand::Failed);
    assert_eq!(band(-10), CutBand::Shattered);
    assert_eq!(band(-30), CutBand::Shattered);
}

/// `band` on a gem cut as `size` and `cut`, as [`cut_outcome`] gives it.
fn outcome(w: &World, size: &str, cut: &str, band: CutBand) -> Option<Cutting> {
    cut_outcome(cutting(w, size, cut), band)
}

/// The band of a check reaching cut `id`.
fn reaches(w: &World, id: &str) -> CutBand {
    CutBand::Cut(cut(w, id))
}

#[test]
fn an_uncut_gem_failed_stays_uncut_a_size_smaller() {
    let w = world(false, 1);
    assert_eq!(
        outcome(&w, "large", "uncut", CutBand::Failed),
        Some(cutting(&w, "medium", "uncut"))
    );
}

/// Spell components §9.2: a first cut that reaches only crude no longer costs a size.
#[test]
fn an_uncut_gem_cut_crude_keeps_its_size() {
    let w = world(false, 1);
    assert_eq!(
        outcome(&w, "large", "uncut", reaches(&w, "crude")),
        Some(cutting(&w, "large", "crude"))
    );
}

#[test]
fn an_uncut_gem_cut_flawless_keeps_its_size() {
    let w = world(false, 1);
    assert_eq!(
        outcome(&w, "large", "uncut", reaches(&w, "flawless")),
        Some(cutting(&w, "large", "flawless"))
    );
}

#[test]
fn a_shattered_gem_is_lost() {
    let w = world(false, 1);
    assert_eq!(outcome(&w, "large", "uncut", CutBand::Shattered), None);
}

/// A tiny stone has no size to lose: a failure leaves nothing.
#[test]
fn a_tiny_uncut_gem_failed_is_lost() {
    let w = world(false, 1);
    assert_eq!(outcome(&w, "tiny", "uncut", CutBand::Failed), None);
}

/// Spell components §9.2: a re-cut that reaches a finer cut keeps the size.
#[test]
fn a_fair_medium_ruby_recut_fine_stays_medium() {
    let w = world(false, 1);
    assert_eq!(
        outcome(&w, "medium", "fair", reaches(&w, "fine")),
        Some(cutting(&w, "medium", "fine"))
    );
}

/// Spell components §9.2: a cut that makes a gem finer always raises its worth, at every size
/// and from every cut to every finer one.
#[test]
fn a_finer_cut_always_raises_a_gems_worth() {
    let w = world(false, 1);
    let ruby = w.content.material_id("ruby").expect("ruby");
    let def = w.content.material(ruby).gem.as_ref().expect("a gem");
    let g = gems(&w);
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

/// A re-cut that reaches no finer a cut than the gem's keeps its cut and takes stone.
#[test]
fn a_recut_no_finer_keeps_its_cut_a_size_smaller() {
    let w = world(false, 1);
    for short in [CutBand::Failed, reaches(&w, "crude"), reaches(&w, "fine")] {
        assert_eq!(
            outcome(&w, "medium", "fine", short),
            Some(cutting(&w, "small", "fine")),
            "{short:?}"
        );
    }
}

/// Spell components §9.2: a tiny cut gem may be cut again, and a finer cut keeps it tiny.
#[test]
fn a_tiny_cut_gem_recut_finer_stays_tiny() {
    let w = world(false, 1);
    assert_eq!(
        outcome(&w, "tiny", "fair", reaches(&w, "exquisite")),
        Some(cutting(&w, "tiny", "exquisite"))
    );
}

#[test]
fn a_tiny_cut_gem_recut_no_finer_is_lost() {
    let w = world(false, 1);
    assert_eq!(outcome(&w, "tiny", "fair", reaches(&w, "fair")), None);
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
    give(&mut w, |w| loose(w, "ruby", "large", "uncut", 2));
    let start = w.state.time;
    w.apply(&cut_action(0));
    assert_eq!(
        w.state.time.since(start).as_seconds(),
        1800,
        "{:?}",
        texts(&w)
    );
    assert!(
        said(&w, "You set to cutting the uncut large ruby."),
        "{:?}",
        texts(&w)
    );
    let p = pack(&w);
    // The other stays as it was; the one cut is whatever came of the check (or nothing).
    assert_eq!(p[0], "an uncut large ruby", "{p:?}");
    assert!(p.len() <= 2, "{p:?}");
    let jewel = jewelcraft(&w);
    assert_eq!(w.state.player().skills.get(jewel).map(|t| t.marks), Some(1));
}

#[test]
fn a_cut_trains_dexterity() {
    let mut w = world(false, 3);
    give(&mut w, |w| loose(w, "ruby", "large", "uncut", 1));
    let spent = w.start_craft("cut", &[Some(0)]);
    assert_eq!(
        super::work::stat_of(&w, spent),
        Some(crate::stats::Stat::Dexterity)
    );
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
    give(&mut w, |w| loose(w, "ruby", "large", "uncut", 1));
    rig_cut(&mut w, 0, margin);
    w.apply(&cut_action(0));
    w
}

/// Failed by `cut_shatters_by` (10) or more: shattered.
#[test]
fn a_cut_failed_by_shatters_by_shatters_the_gem_and_says_so() {
    let w = cut_large_ruby(-10);
    assert!(said(&w, "The ruby shatters."), "{:?}", texts(&w));
    assert!(pack(&w).is_empty());
}

/// Failed by less: a size smaller, still uncut.
#[test]
fn a_cut_failed_by_less_splits_the_stone_and_says_so() {
    for margin in [-9, -1] {
        let w = cut_large_ruby(margin);
        assert!(
            said(&w, "The stone splits badly; what is left is smaller."),
            "{margin}: {:?}",
            texts(&w)
        );
        assert_eq!(pack(&w), ["an uncut medium ruby"]);
        assert!(said(&w, "It is now an uncut medium ruby."));
    }
}

/// Made into the crude band (margin 0 to 4): roughed out, its size kept (§9.2).
#[test]
fn a_crude_cut_roughs_it_out_and_keeps_its_size() {
    let w = cut_large_ruby(0);
    assert!(said(&w, "You rough it out."), "{:?}", texts(&w));
    assert_eq!(pack(&w), ["a large crude ruby"]);
}

/// Made into the fair band (margin 5): cut, its size kept.
#[test]
fn a_better_cut_cuts_the_stone_and_keeps_its_size() {
    let w = cut_large_ruby(5);
    assert!(said(&w, "You cut the stone."), "{:?}", texts(&w));
    let gem = w.state.player().inventory[0]
        .gem(&w.content)
        .expect("a gem");
    assert_eq!(gem.1, cutting(&w, "large", "fair"));
}

/// A loose `gem` cut as `size` and `cut`, cut at Jewelcraft 100, its check rigged to come to
/// `margin`: the world after.
fn recut(gem: &str, size: &str, cut: &str, margin: i32) -> World {
    let mut w = world(false, 0);
    give(&mut w, |w| loose(w, gem, size, cut, 1));
    rig_cut(&mut w, 0, margin);
    w.apply(&cut_action(0));
    w
}

/// A re-cut into a finer band (fine, margin 10) keeps the size and says so.
#[test]
fn a_recut_made_finer_cuts_the_stone_again_and_keeps_its_size() {
    let w = recut("ruby", "medium", "fair", 10);
    assert!(said(&w, "You cut the stone again."), "{:?}", texts(&w));
    assert_eq!(pack(&w), ["a medium fine ruby"]);
}

/// A re-cut into a band no finer (fair, margin 5) keeps the cut, a size smaller.
#[test]
fn a_recut_no_finer_takes_stone_and_says_so() {
    let w = recut("ruby", "medium", "fair", 5);
    assert!(
        said(&w, "You take off more stone and make it no finer."),
        "{:?}",
        texts(&w)
    );
    let gem = w.state.player().inventory[0]
        .gem(&w.content)
        .expect("a gem");
    assert_eq!(gem.1, cutting(&w, "small", "fair"));
}

/// A tiny cut gem re-cut no finer has no size to lose: it crumbles.
#[test]
fn a_tiny_cut_gem_recut_no_finer_crumbles() {
    let w = recut("garnet", "tiny", "fair", 5);
    assert!(
        said(
            &w,
            "The stone crumbles under your tools; nothing worth keeping is left."
        ),
        "{:?}",
        texts(&w)
    );
    assert!(pack(&w).is_empty());
}

/// A tiny cut gem re-cut finer stays tiny.
#[test]
fn a_tiny_cut_gem_recut_finer_in_play_stays_tiny() {
    let w = recut("garnet", "tiny", "fair", 10);
    assert_eq!(pack(&w), ["a tiny fine garnet"]);
}

/// An uncut tiny garnet cut at Jewelcraft 100, its check rigged to come to `margin`, each mark
/// counted once: the world after.
fn cut_tiny_garnet(margin: i32) -> World {
    let mut w = world(false, 0);
    plain_marks(&mut w);
    give(&mut w, |w| loose(w, "garnet", "tiny", "uncut", 1));
    rig_cut(&mut w, 0, margin);
    w.apply(&cut_action(0));
    w
}

/// A failure takes a size: of a tiny stone, nothing is left.
#[test]
fn a_tiny_stone_failed_crumbles() {
    let w = cut_tiny_garnet(-1);
    assert!(
        said(
            &w,
            "The stone crumbles under your tools; nothing worth keeping is left."
        ),
        "{:?}",
        texts(&w)
    );
    assert!(pack(&w).is_empty());
}

/// A crude cut keeps a tiny stone tiny (§9.2).
#[test]
fn a_tiny_stone_cut_crude_stays_tiny() {
    let w = cut_tiny_garnet(0);
    assert_eq!(pack(&w), ["a tiny crude garnet"]);
}

/// Jewelcraft is marked whatever came of the cut.
#[test]
fn a_failed_cut_marks_jewelcraft() {
    let w = cut_tiny_garnet(-1);
    let jewel = jewelcraft(&w);
    assert_eq!(w.state.player().skills.get(jewel).map(|t| t.marks), Some(1));
}

#[test]
fn every_refusal_takes_no_time() {
    let mut w = world(false, 1);
    let sword = w.content.object_id("long_sword").expect("sword");
    give(&mut w, |_| Stack::one(sword));
    give(&mut w, |w| loose(w, "ruby", "huge", "flawless", 1));
    let before = w.state.time;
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
        w.apply(&action);
        assert!(said(&w, line), "{line}: {:?}", texts(&w));
    }
    assert_eq!(w.state.time, before);
}

#[test]
fn an_interrupted_cut_spends_nothing() {
    let mut w = world(true, 4);
    give(&mut w, |w| loose(w, "ruby", "large", "uncut", 1));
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

/// The share of the 144 natural rolls whose band, for a gem of `work` against the recipe's 12
/// with a whole bonus of `bonus`, is each of: shattered, failed, then each true cut.
fn odds(w: &World, work: i32, bonus: i32) -> Vec<f64> {
    let g = gems(w);
    let mut counts = vec![0u32; g.cuts().len() + 2];
    for a in 1..=12 {
        for b in 1..=12 {
            let natural = a + b;
            let margin = crate::check::margin(natural, bonus, 12 + work);
            let i = match cut_band(g, step(w), 10, margin) {
                CutBand::Shattered => 0,
                CutBand::Failed => 1,
                CutBand::Cut(c) => 2 + usize::from(c.0),
            };
            counts[i] += 1;
        }
    }
    counts
        .iter()
        .map(|&n| f64::from(n) * 100.0 / 144.0)
        .collect()
}

#[test]
fn the_odds_are_the_designs() {
    let w = world(false, 1);
    // Shattered (failed by 10 or more), failed, crude, fair, fine, exquisite, flawless
    // (recipes.md §5, #2578): an uncut ruby (+4) by bonus, then a smokestone (0) at +16.
    for (work, bonus, want) in [
        (4, 4, [0.7, 37.5, 36.8, 20.8, 4.2, 0.0, 0.0]),
        (4, 8, [0.0, 14.6, 31.2, 34.7, 17.4, 2.1, 0.0]),
        (4, 12, [0.0, 2.1, 17.4, 34.7, 31.2, 13.9, 0.7]),
        (4, 16, [0.0, 0.0, 4.2, 20.8, 36.8, 27.8, 10.4]),
        (0, 16, [0.0, 0.0, 0.0, 6.9, 24.3, 37.5, 31.2]),
    ] {
        let got = odds(&w, work, bonus);
        // The uncut band (index 2) never comes of a check.
        let got: Vec<f64> = (got.iter().enumerate())
            .filter(|&(i, _)| i != 2)
            .map(|(_, &p)| p)
            .collect();
        for (g, x) in got.iter().zip(want) {
            assert!((g - x).abs() <= 1.0, "work {work} bonus {bonus}: {got:?}");
        }
    }
}

#[test]
fn a_cut_replays() {
    // As the scenario starts: a large uncut ruby lies east of the player.
    // A gnome, trained in Jewelcraft from birth: the untrained make nothing (#1387).
    let gnome: crate::character::CharacterSpec = "gnome,female,commoner".parse().expect("spec");
    let mut w =
        World::with_character(FIXTURE.clone(), "test_alone", Some(8), Some(&gnome)).expect("world");
    let mut replay = Replay::new(&w);
    for action in parse_actions("move:E pickup craft:cut:a wait").expect("actions") {
        w.apply(&action);
        replay.push(&action, &w);
    }
    assert!(
        said(&w, "You set to cutting the uncut large ruby."),
        "{:?}",
        texts(&w)
    );
    let (verified, divergence) = replay.play(FIXTURE.clone()).expect("replays");
    assert_eq!(divergence, None);
    assert_eq!(verified.state_hash(), w.state_hash());
}
