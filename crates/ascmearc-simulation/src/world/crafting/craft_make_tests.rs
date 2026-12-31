//! Making a generic recipe (docs/dev/items.md "Making a recipe"): the grades by margin, the
//! wizard's step and the dialog's plan, the training at the work's end and not when it is cut
//! short, and what is worn staying on as the stock is used up.

use super::craft_make::make_out_for_test;
use crate::object::Stack;
use crate::stats::Stat;
use crate::test_support::{
    gives, gives_stack, last_text as said, object, pack_names, recipe, refuses, run as apply,
    scene, trained,
};
use crate::world::turn::rigged::at_bench;
use crate::world::*;

/// A hall, alone or with a kobold in sight: a commoner of Woodcraft 50 with `arrows` arrows (a)
/// and a flask of oil (b) they know.
fn world(kobold: bool, arrows: u32) -> World {
    let hall = scene("########\n#@....k#\n########").level("ambient = [120, 120, 120, 0]");
    let mut w = at_bench(hall, kobold, 1);
    trained(&mut w, "woodcraft", Some(50));
    let stack = Stack::new(object(&w, "arrow"), arrows);
    gives_stack(&mut w, stack);
    gives(&mut w, "flask_of_oil", 1);
    w.learn_scroll(object(&w, "flask_of_oil"));
    w
}

#[test]
fn the_margin_alone_sets_the_grade() {
    let content = crate::test_support::builtin();
    let settings = content.recipes().settings();
    let grade = |margin| grade(settings, margin);
    let (fine, marvellous, masterwork) = (settings.fine, settings.marvellous, settings.masterwork);
    assert_eq!(grade(-1), Grade::Failed);
    assert_eq!(grade(0), Grade::Plain);
    assert_eq!(grade(fine - 1), Grade::Plain);
    assert_eq!(grade(fine), Grade::Fine);
    assert_eq!(grade(marvellous - 1), Grade::Fine);
    assert_eq!(grade(marvellous), Grade::Marvellous);
    assert_eq!(grade(masterwork - 1), Grade::Marvellous);
    assert_eq!(grade(masterwork), Grade::Masterwork);
}

#[test]
fn the_step_offers_the_stacks_that_fit_and_the_plan_says_what_goes() {
    let w = world(false, 12);
    let flaming = recipe(&w, "flaming_arrows");
    let view = w.perception();
    let steps = view.craft_steps(flaming);
    assert_eq!(steps.len(), 1);
    assert_eq!(
        steps[0].options.iter().map(|o| o.at).collect::<Vec<_>>(),
        [0]
    );
    let plan = view.craft_plan_en(flaming, &[Some(0)]).expect("a plan");
    assert_eq!([plan.verb, plan.name], ["Make", "flaming arrows"]);
    assert_eq!(plan.uses, "an arrow for each made and a flask of oil");
    assert_eq!(plan.time, "about 10 minutes");
    // The rules' refusals, as the dialog would hear them.
    for (picks, line) in [
        (&[][..], "You must choose the arrow."),
        (&[Some(1)], "That will not do for the arrow."),
        (&[Some(9)], "You carry no such thing."),
        (&[Some(0), Some(1)], "That is more than the work takes."),
    ] {
        assert_eq!(view.craft_plan_en(flaming, picks), Err(line.into()));
    }
}

/// The end of the work marks its skill and trains the stat it is made with; cut short, on the
/// same stream, it does neither and spends nothing.
#[test]
fn work_done_trains_and_work_cut_short_does_not() {
    let dexterity = |w: &World| w.state.player().rare().stat_marks[Stat::Dexterity];
    let done = |kobold: bool, training: u64| {
        let mut w = world(kobold, 12);
        w.state.training = crate::rng::Rng::training(training);
        apply(&mut w, "craft:flaming_arrows:a");
        w
    };
    let stream = (0..1000)
        .find(|&s| dexterity(&done(false, s)) > 0)
        .expect("a stream under which the work marks Dexterity");
    let cut_short = done(true, stream);
    assert!(said(&cut_short).contains("put down your work"));
    assert_eq!(dexterity(&cut_short), 0);
    assert_eq!(pack_names(&cut_short).len(), 2, "nothing spent");
}

/// Stock used up from before what is worn leaves the worn thing where it was: the
/// equipment follows the stacks moving up a place, never pointing at the next stack along.
#[test]
fn stock_used_up_leaves_what_is_worn_on() {
    let mut w = world(false, 4);
    gives(&mut w, "dagger", 1);
    apply(&mut w, "equip:main_hand:c");
    make_out_for_test(&mut w, "flaming_arrows", &[Some(0)], 0);
    let main = w.content.slot_id("main_hand").expect("main hand");
    let me = w.state.player();
    let held = me.equipment().get(main).map(|i| me.inventory[i].object);
    assert_eq!(held, Some(object(&w, "dagger")), "{:?}", pack_names(&w));
    assert!(me.equipment().is_valid_for(&me.inventory, &w.content));
}

#[test]
fn a_recipe_without_its_inputs_is_refused_with_no_time() {
    let mut w = world(false, 4);
    let content = w.content.clone();
    w.edit_player().inventory.spend(1, 1, &content);
    refuses(
        &mut w,
        "craft:flaming_arrows:a",
        "You have too few flasks of oil.",
    );
}
