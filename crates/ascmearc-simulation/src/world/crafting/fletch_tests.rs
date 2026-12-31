//! Fletching (docs/dev/items.md "Counted recipes"): the arrows and bolts of Woodcraft
//! (`count = "fletch"`), each batch from one billet and none in the woods; the sling stones and
//! the flaming arrows; the knife and the launcher; the ranger's Fletcher; the marks; the makes;
//! and a replay.

use super::craft_make::rig_recipe;
use crate::character::CharacterSpec;
use crate::object::Stack;
use crate::skills::SkillId;
use crate::stats::{PerStat, Stat, Stats};
use crate::test_support::{
    CONTENT as BUILTIN, carried, gives, gives_stack, last_text as last_message, object, pack_names,
    profess, recipe, refuses, replays_and_saves, rig_all_at, run as apply, scene, trained,
};
use crate::world::turn::rigged::at_bench;
use crate::world::*;

/// A hall with no one in it, or with a kobold in sight. The player is a human commoner carrying
/// nothing, every score 10 (a modifier of 0), trained in Woodcraft at 1 (the least, which adds
/// nothing to a batch's count; the untrained make none), `seed` their fate.
fn world(kobold: bool, seed: u64) -> World {
    let hall = scene("########\n#@....k#\n########").level("ambient = [120, 120, 120, 0]");
    let mut w = at_bench(hall, kobold, seed);
    trained(&mut w, "woodcraft", Some(1));
    w
}

fn skill(w: &World, id: &str) -> SkillId {
    w.content.skill_id(id).expect(id)
}

/// Object `id` ready in the missile weapon slot.
fn ready(w: &mut World, id: &str) {
    let content = w.content.clone();
    let item = gives(w, id, 1);
    let slot = w.content.slot_id("missile_weapon").expect("slot");
    w.edit_player().inventory.put_on(&[slot], item, &content);
}

/// `launcher` ready, a knife, and three billets.
fn equipped(kobold: bool, seed: u64, launcher: &str) -> World {
    let mut w = world(kobold, seed);
    ready(&mut w, launcher);
    gives(&mut w, "knife", 1);
    gives(&mut w, "billet", 3);
    w
}

/// Every score `score`: a modifier far above (60) or below (1) any roll's reach.
fn scores(w: &mut World, score: u8) {
    w.edit_player().stats = Stats::new(PerStat::splat(score), PerStat::splat(score));
}

/// Why recipe `id`, listed on its profession's screen, cannot be made now.
fn lack(w: &World, id: &str) -> Option<RecipeLack> {
    let recipe = recipe(w, id);
    let rows = w.perception().recipes(w.content.recipe(recipe).skill);
    let row = rows.into_iter().find(|r| r.id == recipe);
    row.expect("listed").unavailable
}

/// Applies `craft:ID:PICKS` (action text); the seconds it took.
fn craft(w: &mut World, text: &str) -> u64 {
    let start = w.state.time;
    apply(w, text);
    w.state.time.since(start).as_seconds()
}

/// A batch made by a check that cannot fail (every score 60).
fn sure_batch(w: &mut World, text: &str) {
    scores(w, 60);
    let seconds = craft(w, text);
    assert_eq!(seconds, 600, "{text}: {}", last_message(w));
}

/// Rigs the count of the batch of arrows begun next to come to `count`.
fn rig_count(w: &mut World, count: i32) {
    let content = w.content.clone();
    let def = content.recipe(recipe(w, "arrows"));
    let share = super::fletch::share(&content, w.state.player(), def);
    let seconds = super::fletch::seconds(&content, w.state.player(), def);
    let at = w.state.time.seconds() + u64::from(seconds);
    rig_all_at(w, at, ["craft/count/player"], |[mut r]| {
        super::fletch::fletch_count(&mut r, &content, share) == count
    });
}

#[test]
fn a_billet_makes_a_batch_of_arrows() {
    let mut w = equipped(false, 2, "short_bow");
    assert!(
        w.perception().craft_steps(recipe(&w, "arrows")).is_empty(),
        "nothing to choose"
    );
    rig_count(&mut w, 3);
    sure_batch(&mut w, "craft:arrows");
    assert_eq!((carried(&w, "arrow"), carried(&w, "billet")), (3, 2));
    assert!(
        last_message(&w).starts_with("You make 3 "),
        "{}",
        last_message(&w)
    );
}

#[test]
fn bolts_are_the_twin_for_a_crossbow() {
    let mut w = equipped(false, 6, "crossbow");
    let bow = RecipeLack::Launcher(object(&w, "arrow"));
    assert_eq!((lack(&w, "arrows"), lack(&w, "bolts")), (Some(bow), None));
    sure_batch(&mut w, "craft:bolts");
    assert!(carried(&w, "bolt") > 0, "{:?}", pack_names(&w));
    refuses(&mut w, "craft:arrows", "You have no bow ready.");
}

#[test]
fn the_knife_the_launcher_and_the_billet_are_asked_for_with_no_time() {
    let mut w = world(false, 7);
    refuses(&mut w, "craft:arrows", "You have no knife.");
    gives(&mut w, "dagger", 1); // a dagger in the pack is a knife
    // A bow in the pack is not ready, and a sling shoots stones.
    gives(&mut w, "short_bow", 1);
    refuses(&mut w, "craft:arrows", "You have no bow ready.");
    ready(&mut w, "sling");
    refuses(&mut w, "craft:arrows", "You have no bow ready.");
    ready(&mut w, "short_bow");
    refuses(&mut w, "craft:arrows", "You have too few wood billets.");
    gives(&mut w, "billet", 1);
    assert_eq!(lack(&w, "arrows"), None);
    for knife in ["dagger", "stiletto", "knife"] {
        assert!(w.content.is_knife(object(&w, knife)), "{knife}");
    }
    assert!(!w.content.is_knife(object(&w, "short_sword")));
}

#[test]
fn the_margin_scales_the_count_by_the_bands() {
    use super::craft_make::batch_made;
    let settings = BUILTIN.recipes().settings();
    for (margin, made) in [(5, 5), (0, 5), (-1, 3), (-3, 3), (-4, 1), (-6, 1), (-7, 0)] {
        assert_eq!(batch_made(settings, margin, 5), made, "margin {margin}");
    }
}

/// So low a margin no batch is made (failed by more than `one_within`): the spoiled batch says
/// so, and the billet is kept.
#[test]
fn a_spoiled_batch_says_so_and_spends_nothing() {
    let mut w = equipped(false, 0, "short_bow");
    let one_within = BUILTIN.recipes().settings().one_within;
    rig_recipe(&mut w, "arrows", -one_within - 1);
    craft(&mut w, "craft:arrows");
    assert_eq!(last_message(&w), "You spoil the whole batch.");
    assert_eq!((carried(&w, "arrow"), carried(&w, "billet")), (0, 3));
}

#[test]
fn sling_stones_take_nothing_but_time() {
    let mut w = world(false, 10);
    sure_batch(&mut w, "craft:sling_stones");
    assert_eq!(carried(&w, "sling_stone"), 10);
}

#[test]
fn flaming_arrows_take_an_arrow_each_and_a_flask_of_oil() {
    for (carries, made, left) in [(12, 10, 2), (4, 4, 0)] {
        let mut w = world(false, 11);
        let arrows = Stack::new(object(&w, "arrow"), carries);
        gives_stack(&mut w, arrows); // a
        gives(&mut w, "flask_of_oil", 1);
        // Unknown, the oil is no input: refused, with no time.
        refuses(
            &mut w,
            "craft:flaming_arrows:a",
            "You have too few flasks of oil.",
        );
        let oil = object(&w, "flask_of_oil");
        w.learn_scroll(oil);
        sure_batch(&mut w, "craft:flaming_arrows:a");
        let counts = ["flaming_arrow", "arrow", "flask_of_oil"].map(|id| carried(&w, id));
        assert_eq!(counts, [made, left, 0], "{carries} arrows");
    }
}

/// A level-one ranger with their kit, in `scenario`.
fn ranger(scenario: &str, seed: u64) -> World {
    let spec: CharacterSpec = "human,ranger".parse().expect("a character");
    let spec = spec.with_talents(vec!["keen_ears".into(), "lean".into(), "healthy".into()]);
    World::start_run(
        BUILTIN.clone(),
        scenario,
        Some(seed),
        Some(&spec),
        None,
        true,
    )
    .expect("world")
}

/// The player ready to make arrows by a sure check (every score 60), a fletcher or not.
fn fletcher(fletches: bool) -> World {
    let mut w = equipped(false, 0, "short_bow");
    if fletches {
        w.player_takes("fletcher", None);
    }
    scores(&mut w, 60);
    w
}

/// The same count drawn, a fletcher makes twice as many in half the time, with +4 on the check.
#[test]
fn a_fletcher_makes_twice_the_count_in_half_the_time() {
    let made = |fletches: bool| {
        let mut w = fletcher(fletches);
        rig_count(&mut w, 3);
        (craft(&mut w, "craft:arrows"), carried(&w, "arrow"))
    };
    assert_eq!((made(false), made(true)), ((600, 3), (300, 6)));
    let check = |fletches| {
        let w = fletcher(fletches);
        w.craft_modifier(w.content.recipe(recipe(&w, "arrows")))
    };
    assert_eq!(check(true), check(false) + 4);
}

/// The generated forest area's glade, with a knife and a bow ready.
fn in_the_woods() -> World {
    let mut w = World::new(BUILTIN.clone(), "forest", Some(3)).expect("world");
    crate::world::turn::rigged::bare(&mut w);
    trained(&mut w, "woodcraft", Some(1));
    gives(&mut w, "knife", 1);
    ready(&mut w, "short_bow");
    w
}

/// In the glade no billet is asked for, none spent.
#[test]
fn wood_is_free_in_the_woods() {
    let mut w = in_the_woods();
    assert_eq!(lack(&w, "arrows"), None);
    gives(&mut w, "billet", 1);
    scores(&mut w, 60);
    craft(&mut w, "craft:arrows");
    assert!(carried(&w, "arrow") > 0, "{:?}", pack_names(&w));
    assert_eq!(carried(&w, "billet"), 1);
}

/// What twenty batches of `text` give one of the Spark, whom a recipe finished pleases: whether
/// Woodcraft marks, Dexterity marks, and piety.
fn gained(w: &mut World, text: &str, margin: Option<i32>) -> [bool; 3] {
    let spark = w.content.faiths().id("spark").expect("spark");
    profess(w, "spark");
    let woodcraft = skill(w, "woodcraft");
    let now = |w: &World| {
        let me = w.state.player();
        (
            me.skills.get(woodcraft),
            me.rare().stat_marks[Stat::Dexterity],
            w.state.progress.piety.get(&spark).map(|p| p.value()),
        )
    };
    let before = now(w);
    for _ in 0..20 {
        if let Some(margin) = margin {
            rig_recipe(w, "arrows", margin);
        }
        craft(w, text);
        let said = last_message(w);
        let ended = ["You make ", "You spoil "]
            .iter()
            .any(|l| said.starts_with(l));
        assert!(ended, "{text}: {said}");
    }
    let after = now(w);
    [
        before.0 != after.0,
        before.1 != after.1,
        before.2 != after.2,
    ]
}

/// One rule for every recipe: only a batch that uses something up trains and pleases a god. The
/// stones take nothing, the woods give the wood, and a spoiled batch keeps its billet.
#[test]
fn a_batch_that_uses_nothing_up_gives_no_mark_and_no_piety() {
    let fletcher = || {
        let mut w = equipped(false, 12, "short_bow");
        gives(&mut w, "billet", 20);
        w
    };
    let spoiled = -BUILTIN.recipes().settings().one_within - 1;
    assert_eq!(
        gained(&mut fletcher(), "craft:arrows", Some(0)),
        [true; 3],
        "a billet a batch"
    );
    assert_eq!(
        gained(&mut fletcher(), "craft:arrows", Some(spoiled)),
        [false; 3],
        "spoiled"
    );
    let mut stones = world(false, 12);
    assert_eq!(
        gained(&mut stones, "craft:sling_stones", None),
        [false; 3],
        "stones"
    );
    let mut woods = in_the_woods();
    scores(&mut woods, 60);
    assert_eq!(
        gained(&mut woods, "craft:arrows", None),
        [false; 3],
        "woods"
    );
}

#[test]
fn a_batch_trains_woodcraft_and_an_interruption_spends_nothing() {
    let mut w = equipped(false, 12, "short_bow");
    sure_batch(&mut w, "craft:arrows");
    let marks = w.state.player().skills.get(skill(&w, "woodcraft"));
    assert!(marks.map(|t| t.marks) > Some(0), "every batch");
    // A kobold in sight stops the work: the billet is kept, nothing made.
    let mut w = equipped(true, 12, "short_bow");
    let spent = craft(&mut w, "craft:arrows");
    assert!(spent > 0 && spent < 600, "{spent}");
    assert_eq!((carried(&w, "arrow"), carried(&w, "billet")), (0, 3));
    let said = last_message(&w);
    assert!(said.contains("put down your work"), "{said}");
}

#[test]
fn fletching_replays_verify() {
    // A ranger in the forest area's glade, where wood is free.
    let w = ranger("forest", 9);
    let kit = carried(&w, "arrow");
    let (w, _) = replays_and_saves(w, "craft:arrows wait craft:arrows");
    assert!(carried(&w, "arrow") > kit, "{:?}", pack_names(&w));
}

/// The arrows carried, by their make's word: (count, word).
fn arrow_stacks(w: &World) -> Vec<(u32, Option<&'static str>)> {
    let arrow = object(w, "arrow");
    (w.state.player().inventory.iter())
        .filter(|s| s.object == arrow)
        .map(|s| (s.count, s.worked().and_then(crate::magic::Worked::word)))
        .collect()
}

/// A batch far past the bands is Masterwork, the whole of it alike and always the same make: the
/// next joins it, and plain arrows stay apart.
#[test]
fn a_batch_far_past_the_bands_is_masterwork_and_always_the_same_make() {
    let mut w = equipped(false, 2, "short_bow");
    for _ in 0..2 {
        sure_batch(&mut w, "craft:arrows");
        let stacks = arrow_stacks(&w);
        assert!(
            matches!(stacks.as_slice(), [(_, Some("Masterwork"))]),
            "{stacks:?}"
        );
    }
    let content = w.content.clone();
    let plain = Stack::new(object(&w, "arrow"), 5);
    w.edit_player().inventory.add(plain, &content);
    assert_eq!(arrow_stacks(&w).len(), 2, "{:?}", pack_names(&w));
}

/// At an even check the grade is the margin's: plain below `fine`, Fine from it.
#[test]
fn a_batch_takes_the_grade_of_its_margin() {
    let fine = BUILTIN.recipes().settings().fine;
    for (margin, word) in [(fine - 1, None), (fine, Some("Fine"))] {
        let mut w = equipped(false, 0, "short_bow");
        rig_recipe(&mut w, "arrows", margin);
        craft(&mut w, "craft:arrows");
        let words: Vec<_> = arrow_stacks(&w).into_iter().map(|(_, word)| word).collect();
        assert_eq!(words, [word], "margin {margin}");
    }
}

/// What the make of the arrows nocked adds to the shot: Fine +1 to hit, Marvellous +1 to hit and
/// +1 damage, Masterwork +2 to hit and +1 damage; on top of the bow's own make.
#[test]
fn a_fine_arrow_hits_better_than_a_plain_one() {
    use crate::magic::{Aspect, Quality, Worked};
    let shot = |bow: Option<Quality>, arrows: Option<Quality>| {
        let mut w = equipped(false, 1, "short_bow");
        let content = w.content.clone();
        if let Some(q) = bow {
            let at = (w.state.player().launcher_item(&content)).expect("bow");
            let def = content.object(w.state.player().inventory[at].object);
            let mut worked = Worked::default();
            for _ in 0..q.improvements() {
                worked.improve(Aspect::ToHit);
            }
            assert!(worked.is_valid(def));
            w.edit_player()
                .inventory
                .change(at, &content, |s| s.set_worked(worked));
        }
        let mut stack = Stack::new(object(&w, "arrow"), 10);
        if let Some(q) = arrows {
            stack.set_worked(q.worked(content.object(stack.object)).expect("aspects"));
        }
        let item = gives_stack(&mut w, stack);
        let slot = content.slot_id("missiles").expect("slot");
        w.edit_player().inventory.put_on(&[slot], item, &content);
        let p = w.state.player().ranged(&content).expect("a shot");
        (p.to_hit, p.bonus)
    };
    let (hit, bonus) = shot(None, None);
    let more = |q| {
        let (h, b) = shot(None, Some(q));
        (h - hit, b - bonus)
    };
    assert_eq!(
        [Quality::Fine, Quality::Marvellous, Quality::Masterwork].map(more),
        [(1, 0), (1, 1), (2, 1)]
    );
    // A Fine bow (+1 to hit) with Masterwork arrows: the two add up.
    let (h, b) = shot(Some(Quality::Fine), Some(Quality::Masterwork));
    assert_eq!((h - hit, b - bonus), (3, 1));
}

/// The count's share reads Woodcraft with what talents and affixes add to it, as every
/// other read of a skill does: Master of none's +5 lifts 20 to a share at 25.
#[test]
fn the_counts_share_reads_the_bonused_skill() {
    let mut w = equipped(false, 2, "short_bow");
    trained(&mut w, "woodcraft", Some(20));
    let content = w.content.clone();
    let def = content.recipe(content.recipes().id("arrows").expect("arrows"));
    let per = i32::from(content.fletch().value_per_count);
    assert_eq!(per, 25);
    assert_eq!(super::fletch::share(&content, w.state.player(), def), 0);
    w.player_takes("master_of_none", None);
    assert_eq!(
        w.state
            .player()
            .skill_value_of(&content, skill(&w, "woodcraft")),
        25
    );
    assert_eq!(super::fletch::share(&content, w.state.player(), def), 1);
}
