//! Make do and mend (the craftsperson design §7.5): one trained in the
//! profession of a damaged thing's material mends it, carried, anywhere, in ten minutes, by a
//! check that never destroys anything.

use crate::ability::{Ability, Aim, Unavailable};
use crate::action::{parse_actions, position_text};
use crate::content::{ActionKind, ItemHarm};
use crate::item_list::ItemList;
use crate::magic::Worked;
use crate::test_support::{Scene, last, refuses, replays_and_saves, run, scene, texts, times_said};
use crate::world::*;

const MEND: Ability = Ability::MakeDo;

/// A lit hall with an anvil in its corner, the player carrying a long sword and a wool cloak,
/// mending at `difficulty` (the rules file replaced, so a check is sure either way but for the
/// natural roll's ends).
fn hall(difficulty: i32) -> Scene {
    scene("#####\n#@A.#\n#####")
        .legend('A', "terrain = \"anvil\"")
        .start("hp = 500\ncarry = [\"long_sword\", \"wool_cloak\"]")
        .file(
            "data/rules/mend.toml",
            &format!(
                "[mend]\nseconds = 600\ndifficulty = {difficulty}\n\
             [field_forge]\nseconds = 3600\nskill = \"metalcraft\"\n"
            ),
        )
        .seed(3)
}

/// The player of [`hall`] with a long sword (a) and a wool cloak (b), trained in Metalcraft (so
/// with Make do and mend), mending at `difficulty`.
fn world(difficulty: i32) -> World {
    let mut w = hall(difficulty).world();
    trained_in(&mut w, "metalcraft");
    w
}

/// The player trained in `skill` alone.
fn trained_in(w: &mut World, skill: &str) {
    let content = w.content.clone();
    let id = w.content.skill_id(skill).expect(skill);
    let me = w.player_mut();
    me.edit(&content).skills = Default::default();
    me.edit(&content).skills.add(id, 10);
}

/// The stack at `at` damaged, after `attempts` attempts at the anvil.
fn damage(w: &mut World, at: usize, attempts: u8) {
    let content = w.content.clone();
    let mut worked = Worked::default();
    for _ in 0..attempts {
        worked.attempted();
    }
    worked.damage(ItemHarm::Rust);
    w.edit_player()
        .inventory
        .change(at, &content, |s| s.set_worked(worked));
}

fn worked(w: &World, at: usize) -> Worked {
    (w.state.player().inventory[at].worked().cloned()).unwrap_or_default()
}

/// Whether the ability's row is greyed, and why.
fn row(w: &World) -> Option<Option<Unavailable>> {
    (w.perception().abilities().iter())
        .find(|own| own.ability == MEND)
        .map(|own| own.unavailable)
}

#[test]
fn its_action_text_round_trips() {
    let action = Action::MakeDo(Some(2));
    assert_eq!(action.to_string(), "use:make_do_and_mend:c");
    assert_eq!(
        parse_actions("use:make_do_and_mend:c").expect("parses"),
        [action]
    );
    assert_eq!(MEND.cost(), Some(ActionKind::Craft));
}

#[test]
fn without_it_a_mend_is_refused_with_no_time() {
    let mut w = world(-100);
    // Trained in no profession.
    w.edit_player().skills = Default::default();
    damage(&mut w, 0, 0);
    refuses(
        &mut w,
        "use:make_do_and_mend:a",
        "You have no such ability.",
    );
    assert!(worked(&w, 0).damaged);
}

#[test]
fn the_row_is_greyed_with_nothing_to_mend() {
    let mut w = world(-100);
    assert_eq!(MEND.aim(&w.content), Aim::Item(ItemList::MakeDo));
    assert_eq!(row(&w), Some(Some(Unavailable::NothingToMend)));
    assert!(w.perception().item_choices(ItemList::MakeDo).is_empty());
    damage(&mut w, 0, 0);
    assert_eq!(row(&w), Some(None));
    // The list offers the damaged sword; Salvage the sword too, not the cloth cloak.
    assert_eq!(w.perception().item_choices(ItemList::MakeDo), [0]);
    assert_eq!(w.perception().item_choices(ItemList::Salvage), [0]);
    let layer = crate::dump::parse_layers("abilities").expect("layer")[0];
    let rows = crate::dump::layer_rows(&w, layer);
    assert!(
        rows.contains(&"Make do and mend (skill): an item you carry".to_string()),
        "{rows:?}"
    );
    // Wielded, it is not one to mend, nor to take apart.
    run(&mut w, "equip:main_hand:a");
    assert_eq!(row(&w), Some(Some(Unavailable::NothingToMend)));
    assert!(w.perception().item_choices(ItemList::MakeDo).is_empty());
    assert!(w.perception().item_choices(ItemList::Salvage).is_empty());
}

#[test]
fn mending_needs_the_materials_profession() {
    let mut w = world(-100);
    // Woodcraft gives the ability, but a steel sword is Metalcraft's to mend.
    trained_in(&mut w, "woodcraft");
    damage(&mut w, 0, 0);
    refuses(
        &mut w,
        "use:make_do_and_mend:a",
        "You are not trained in Metalcraft.",
    );
    assert!(worked(&w, 0).damaged);
}

#[test]
fn what_cannot_be_mended_is_refused_with_no_time() {
    let mut w = world(-100);
    refuses(&mut w, "use:make_do_and_mend", "Use it on what?");
    refuses(&mut w, "use:make_do_and_mend:z", "You carry no such thing.");
    refuses(
        &mut w,
        "use:make_do_and_mend:a",
        "There is nothing wrong with it.",
    );
    // Wool is cloth: no profession works it.
    damage(&mut w, 1, 0);
    refuses(
        &mut w,
        "use:make_do_and_mend:b",
        "You know no craft that would mend it.",
    );
    damage(&mut w, 0, 0);
    run(&mut w, "equip:main_hand:a");
    refuses(&mut w, "use:make_do_and_mend:a", "Take it off first.");
}

#[test]
fn a_mend_made_takes_ten_minutes_and_keeps_the_attempts() {
    let mut w = world(-100);
    damage(&mut w, 0, 2);
    let before = w.state.time;
    let out = run(&mut w, &Action::MakeDo(Some(0)).to_string());
    assert!(out[0].took_turn);
    assert_eq!(w.state.time.since(before), Duration::seconds(600));
    let state = worked(&w, 0);
    assert!(!state.damaged, "{}", last(&w));
    assert_eq!(state.attempts, 2, "the attempts stay as they were");
    assert!(state.improved.is_empty());
    assert_eq!(
        last(&w),
        "You make good the damage: it is a long sword again."
    );
}

#[test]
fn a_mend_failed_destroys_nothing_and_may_be_tried_again() {
    let mut w = world(100);
    damage(&mut w, 0, 1);
    let count = w.state.player().inventory.len();
    let out = run(
        &mut w,
        &format!("use:make_do_and_mend:{}", position_text(0)),
    );
    assert!(out[0].took_turn);
    assert_eq!(
        last(&w),
        "You cannot make it good here; it will need an anvil."
    );
    assert_eq!(w.state.player().inventory.len(), count, "nothing destroyed");
    let state = worked(&w, 0);
    assert!(state.damaged);
    assert_eq!(state.attempts, 1);
    // Again: refused never, only the time spent.
    let out = run(&mut w, "use:make_do_and_mend:a");
    assert!(out[0].took_turn);
    assert!(worked(&w, 0).damaged);
}

#[test]
fn the_make_lines_name_your_own_hands_with_it() {
    // Trained in Metalcraft: the long sword's steel is theirs, so its make lines show
    // (`perception/make_tests.rs`), and so does their own hands' mending.
    let mut w = world(-100);
    damage(&mut w, 0, 0);
    let lines = |w: &World| -> Vec<String> {
        let view = w.perception();
        (view.describe_item(&view.inventory()[0]).into_iter())
            .map(|l| l.english(w.content()))
            .collect()
    };
    let with = "It is damaged: work at the anvil would make it good, or your own hands.";
    assert!(lines(&w).contains(&with.to_string()), "{:?}", lines(&w));
}

#[test]
fn a_mend_replays() {
    // No attempt at the anvil can be made: the sword is damaged there, then mended by hand.
    let w = (hall(-100).character("dwarf,craftsperson"))
        .edit(
            "data/rules/temper.toml",
            "difficulty = 13",
            "difficulty = 90",
        )
        .world();
    let actions = "temper:a use:make_do_and_mend:a wait";
    let (w, _) = replays_and_saves(w, actions);
    let mended = "You make good the damage: it is a long sword again.";
    assert_eq!(times_said(&w, mended), 1, "{:?}", texts(&w));
}
