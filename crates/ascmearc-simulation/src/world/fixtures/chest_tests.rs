//! Chests (`world/fixtures/chest.rs`): a
//! coffer opens on a bump and on `open`; a locked one refuses without a key and opens with a
//! skeleton key or Pick lock (Knock: `knock_tests.rs`); kicks smash it (half the stacks, never
//! coins or gems; Lockbreaker's quarter; a kick that holds changes nothing); a blast blows a
//! coffer apart, coins and gems too, and not a kist; what a shut chest holds is not in the
//! snapshot; Chest-wise sees locks; legends place chests with their objects and levels; chests
//! survive a save and replay exactly; the dumps.

use crate::chest::{Breaking, ChestLook, ChestState};
use crate::dump::{self, Layer};
use crate::object::Stack;
use crate::test_support::{
    Scene, affixed, afflict, at_the_edge, gives, last_text as last_message, lying, refused_by,
    replays_and_saves, rig_check, run, scene, stand_and_look, status, terrain_at, times_said,
    trained,
};
use crate::world::*;

/// A lit hall: the player at the west end of the walk (row 2), chests along row 1: a coffer
/// holding a dagger and coins (`C`, x 1), a locked coffer (`L`, x 3), a locked kist (`K`, x 5,
/// "kist": level 15), an easy lock (`E`, x 7, a hutch by level), and an empty coffer (`O`,
/// x 9).
fn hall() -> Scene {
    scene("###########\n#C.L.K.E.O#\n#@........#\n#.........#\n###########")
        .level("item_level = 2")
        .legend(
            'C',
            "terrain = \"chest\", objects = [\"dagger\", \"gold_coin*12\"]",
        )
        .legend(
            'L',
            "terrain = \"chest\", locked = true, objects = [\"bread\"]",
        )
        .legend(
            'K',
            "terrain = \"chest\", chest = \"kist\", locked = true, objects = \
[\"gem:ruby\"]",
        )
        .legend(
            'E',
            "terrain = \"chest\", chest = 6, lock = \"box\", lock_difficulty = 1",
        )
        .legend('O', "terrain = \"chest\"")
}

const COFFER: Pos = Pos::new(1, 1);
const LOCKED: Pos = Pos::new(3, 1);
const KIST: Pos = Pos::new(5, 1);
const EASY: Pos = Pos::new(7, 1);
const EMPTY: Pos = Pos::new(9, 1);

const STRONG: &str = "stats = { strength = 18 }";
const WEAK: &str = "stats = { strength = 3 }";

/// The player of [`hall`] with `stats` (a scenario's lines).
fn world(stats: &str) -> World {
    hall().start(stats).in_campaign("showcase").world()
}

/// The player stands below x, on row 2.
fn below(w: &mut World, x: i32) {
    stand_and_look(w, Pos::new(x, 2));
}

#[test]
fn legends_place_chests_of_their_level_with_what_they_hold() {
    let w = world("");
    let chests = &w.state.current().chests;
    assert_eq!(chests.len(), 5, "one on every chest cell");
    assert_eq!(chests[&COFFER].level, 2, "the level's item level");
    assert_eq!(chests[&KIST].level, 15, "a band's least level");
    assert_eq!(chests[&EASY].level, 6);
    assert_eq!(chests[&COFFER].holds.len(), 2);
    assert!(chests[&EMPTY].holds.is_empty());
    assert!(
        w.state.current().objects_at(COFFER).is_empty(),
        "held, not lying"
    );
    assert!(w.state.current().locks.contains_key(&LOCKED));
    assert!(w.state.current().locks.contains_key(&KIST));
}

#[test]
fn bad_chest_legends_are_refused() {
    refused_by(
        |legend| hall().legend('E', legend).load(),
        &[
            (
                "terrain = \"floor\", chest = \"coffer\"",
                "which is no shut chest",
            ),
            (
                "terrain = \"chest\", chest = \"casket\"",
                "no band `casket`",
            ),
            (
                "terrain = \"chest_open\", trap = \"arrow\"",
                "only a shut chest is trapped",
            ),
        ],
    );
}

#[test]
fn a_coffer_opens_on_a_bump_and_spills_what_it_held() {
    let mut w = world("");
    let start = w.state.time;
    w.apply(&Action::Move(Dir::N));
    assert_eq!(w.player_pos(), Pos::new(1, 2), "the chest is in the way");
    assert!(times_said(&w, "You open the coffer.") > 0);
    assert_eq!(
        last_message(&w),
        "Inside you find a dagger and 12 gold coins."
    );
    assert_eq!(terrain_at(&w, COFFER), "chest_open");
    assert!(w.state.time > start, "it took time");
    assert_eq!(lying(&w, COFFER, "dagger"), 1);
    assert_eq!(lying(&w, COFFER, "gold_coin"), 12);
    assert!(w.state.current().chests[&COFFER].holds.is_empty());
    // An open chest is walkable: step in and pick up.
    run(&mut w, "move:N pickup");
    assert_eq!(w.player_pos(), COFFER);
    assert!(w.state.current().objects_at(COFFER).is_empty());
    // Nothing closes it again.
    run(&mut w, "move:S close:N");
    assert_eq!(terrain_at(&w, COFFER), "chest_open");
}

#[test]
fn open_says_an_empty_chest_is_empty() {
    let mut w = world("");
    below(&mut w, 9);
    run(&mut w, "open:N");
    assert!(times_said(&w, "You open the coffer.") > 0);
    assert_eq!(last_message(&w), "It is empty.");
}

#[test]
fn a_locked_chest_refuses_without_a_key_and_opens_with_a_skeleton_key() {
    let mut w = world("");
    below(&mut w, 3);
    let turn = w.state.turn;
    run(&mut w, "open:N");
    assert_eq!(last_message(&w), "The coffer is locked.");
    assert_eq!(w.state.turn, turn, "no time");
    run(&mut w, "move:N");
    assert_eq!(last_message(&w), "The coffer is locked.");
    assert_eq!(w.state.turn, turn, "a bump is no time either");
    gives(&mut w, "iron_key", 1);
    run(&mut w, "open:N");
    assert_eq!(
        last_message(&w),
        "The coffer is locked.",
        "only a skeleton key fits"
    );
    gives(&mut w, "skeleton_key", 1);
    let start = w.state.time;
    run(&mut w, "open:N");
    assert!(
        times_said(
            &w,
            "You unlock the coffer with your skeleton key and open it."
        ) > 0
    );
    assert_eq!(terrain_at(&w, LOCKED), "chest_open");
    assert!(!w.state.current().locks.contains_key(&LOCKED));
    assert_eq!(lying(&w, LOCKED, "bread"), 1);
    // Unlocking and opening: two actions' time.
    assert!(w.state.time.since(start) >= crate::time::Duration::seconds(12));
}

#[test]
fn pick_lock_opens_a_chest() {
    let mut w = world("");
    trained(&mut w, "open_lock", Some(60));
    below(&mut w, 9);
    let turn = w.state.turn;
    run(&mut w, "pick:N");
    assert_eq!(last_message(&w), "The coffer is not locked.");
    assert_eq!(w.state.turn, turn);
    run(&mut w, "move:W*2 pick:N");
    assert!(times_said(&w, "You pick the lock and open the hutch.") > 0);
    assert_eq!(terrain_at(&w, EASY), "chest_open");
    assert!(!w.state.current().locks.contains_key(&EASY));
}

#[test]
fn a_strong_kick_smashes_a_coffer_sparing_coins() {
    let mut w = world(STRONG);
    w.player_takes("lockbreaker", None);
    // Strength 18 + Lockbreaker's 6 against a coffer's 20: it always bursts.
    w.apply(&Action::Kick(Dir::N));
    assert!(times_said(&w, "The coffer bursts apart!") > 0);
    assert_eq!(terrain_at(&w, COFFER), "chest_smashed");
    assert_eq!(lying(&w, COFFER, "gold_coin"), 12, "coins are spared");
    assert!(w.state.current().chests[&COFFER].holds.is_empty());
    assert!(!w.state.current().locks.contains_key(&COFFER));
}

/// The kick's draw at the kist (`chest/kick/5,1`, its `below(sturdiness)`) rigged to `drawn`.
fn rig_kist_kick(w: &mut World, drawn: u32) {
    let level = w.state.current().chests[&KIST].level;
    let band = w
        .content()
        .chests()
        .band_of(level)
        .expect("the kist's band");
    let sturdiness = u32::from(band.sturdiness);
    crate::test_support::rig(w, "chest/kick/5,1", |r| r.below(sturdiness) == drawn);
}

/// The weak player below the kist, their next kick at it rigged to hold.
fn kist_kick_that_holds() -> World {
    let mut w = world(WEAK);
    below(&mut w, 5);
    let force = u32::from(w.kick_force(w.state.player));
    rig_kist_kick(&mut w, force);
    w
}

#[test]
fn a_kick_at_a_chest_that_holds_says_so() {
    let mut w = kist_kick_that_holds();
    w.apply(&Action::Kick(Dir::N));
    assert_eq!(last_message(&w), "You kick the kist. It holds.");
}

#[test]
fn a_kick_at_a_chest_that_holds_takes_time() {
    let mut w = kist_kick_that_holds();
    let turn = w.state.turn;
    w.apply(&Action::Kick(Dir::N));
    assert!(w.state.turn > turn);
}

#[test]
fn a_kick_at_a_chest_that_holds_leaves_it_shut_full_and_locked() {
    let mut w = kist_kick_that_holds();
    w.apply(&Action::Kick(Dir::N));
    assert_eq!(terrain_at(&w, KIST), "chest");
    assert_eq!(w.state.current().chests[&KIST].holds.len(), 1);
    assert!(w.state.current().locks.contains_key(&KIST));
}

#[test]
fn a_kick_at_a_chest_bursts_it_on_a_draw_under_the_kickers_strength() {
    let mut w = world(WEAK);
    below(&mut w, 5);
    let force = u32::from(w.kick_force(w.state.player));
    rig_kist_kick(&mut w, force - 1);
    w.apply(&Action::Kick(Dir::N));
    assert!(times_said(&w, "The kist bursts apart!") > 0);
    assert_eq!(terrain_at(&w, KIST), "chest_smashed");
}

/// The strong player's hall, the coffer holding `holds` alone.
fn holding(holds: Vec<Stack>) -> World {
    let mut w = world(STRONG);
    let level = w.state.current_mut();
    level.chests.get_mut(&COFFER).expect("coffer").holds = holds;
    w
}

/// The coffer holding `holds` alone, broken `how` with every stack drawn for destroyed.
fn broken(holds: Vec<Stack>, how: Breaking) -> World {
    let mut w = holding(holds);
    crate::test_support::rig(&mut w, "chest/destroyed/1,1", |r| r.below(100) == 0);
    w.break_chest(COFFER, how, &mut Vec::new());
    w
}

/// One dagger.
fn a_dagger(w: &World) -> Vec<Stack> {
    vec![Stack::one(w.content().object_id("dagger").expect("dagger"))]
}

/// The kist's ruby, as its legend placed it.
fn a_ruby(w: &World) -> Vec<Stack> {
    vec![w.state.current().chests[&KIST].holds[0].clone()]
}

/// The chests' `destroyed` percent, read from the content, and Lockbreaker's cut of it.
fn destroyed() -> (u32, u32) {
    let mut w = world(STRONG);
    let plain = u32::from(w.content().chests().destroyed);
    w.player_takes("lockbreaker", None);
    let cut = (w.state.player().talent_mods(w.content()).delving).smash_destroy_percent;
    (plain, plain * (100 + cut).max(0) as u32 / 100)
}

#[test]
fn a_breaking_destroys_a_stack_on_a_draw_under_its_percent() {
    let (plain, cut) = destroyed();
    assert!(cut < plain, "Lockbreaker's {cut} of {plain}");
    let (dagger, ruby) = (a_dagger(&world("")), a_ruby(&world("")));
    for (holds, id, how, deft, percent) in [
        (&dagger, "dagger", Breaking::Smashed, false, plain),
        (&dagger, "dagger", Breaking::Smashed, true, cut),
        (&ruby, "gem", Breaking::BlownUp, false, plain),
    ] {
        let mut w = holding(holds.clone());
        if deft {
            w.player_takes("lockbreaker", None);
        }
        let left = |w: &mut World| {
            w.break_chest(COFFER, how, &mut Vec::new());
            lying(w, COFFER, id)
        };
        at_the_edge(&w, "chest/destroyed/1,1", percent, left, (0, 1));
    }
}

#[test]
fn what_a_smash_destroys_is_told() {
    let w = broken(a_dagger(&world("")), Breaking::Smashed);
    assert!((w.messages().iter()).any(|m| m.text.ends_with(" destroyed.")));
}

#[test]
fn a_smash_spares_gems_whatever_the_draw() {
    let w = broken(a_ruby(&world("")), Breaking::Smashed);
    assert_eq!(lying(&w, COFFER, "gem"), 1);
}

/// The hall after a fireball's blast (1000 strong) at (2, 2), and its events.
fn blasted() -> (World, Vec<Event>) {
    let mut w = world("");
    let mut events = Vec::new();
    w.blast(Pos::new(2, 2), 5, 1000, &mut events);
    (w, events)
}

#[test]
fn a_blast_blows_a_coffer_apart() {
    let (w, events) = blasted();
    assert_eq!(terrain_at(&w, COFFER), "chest_smashed");
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::ChestBroken { pos } if *pos == COFFER))
    );
}

#[test]
fn a_coffer_blown_apart_is_told() {
    let (w, _) = blasted();
    assert!(times_said(&w, "The coffer is blown apart!") > 0);
}

#[test]
fn a_kist_outlasts_a_fireball() {
    let (w, _) = blasted();
    assert_eq!(terrain_at(&w, KIST), "chest");
}

fn adamantium(content: &Content) -> Stack {
    let adamantium = content.material_id("adamantium").expect("adamantium");
    Stack::one(content.object_id("mace").expect("mace")).with_parts(vec![
        crate::item_parts::ItemPart::material(content, None, adamantium),
    ])
}

/// What no harm reaches (`World::item_protected`, `worked::proof`) is not even drawn for: what a
/// quest asks for, an item of Proof, adamantium.
#[test]
fn what_no_harm_reaches_survives_a_chests_breaking() {
    let w = world("");
    let content = w.content();
    let apple = content.object_id("apple").expect("apple");
    assert!(
        w.quest_objects().contains(&apple),
        "the showcase asks for it"
    );
    for (kept, id) in [
        (Stack::one(apple), "apple"),
        (
            affixed(content, "long_sword", &[("of_proof", 1)]),
            "long_sword",
        ),
        (adamantium(content), "mace"),
    ] {
        for how in [Breaking::Smashed, Breaking::BlownUp] {
            let mut holds = vec![kept.clone()];
            holds.extend(a_dagger(&w));
            let w = broken(holds, how);
            let left = (lying(&w, COFFER, id), lying(&w, COFFER, "dagger"));
            assert_eq!(left, (1, 0), "{id}, {how:?}: the dagger beside it goes");
        }
    }
}

#[test]
fn a_chest_is_no_wall_to_dig() {
    let mut w = world("");
    w.learn_mining();
    let axe = gives(&mut w, "pick_axe", 1);
    run(&mut w, &format!("equip:tool:{axe}"));
    let turn = w.state.turn;
    run(&mut w, "dig:N");
    assert_eq!(last_message(&w), "You cannot dig through the chest.");
    assert_eq!(terrain_at(&w, COFFER), "chest");
    assert_eq!(w.state.turn, turn, "no time");
}

#[test]
fn the_snapshot_sees_the_band_not_the_contents() {
    let mut w = world("");
    let view = w.perception();
    assert_eq!(
        view.chest_at(COFFER),
        Some(ChestLook {
            band: 0,
            state: ChestState::Shut,
            locked: None
        })
    );
    let kist = view.chest_at(KIST).expect("seen");
    assert_eq!(w.content().chests().bands[kist.band].id, "kist");
    assert_eq!(kist.locked, None, "a lock is not seen without Chest-wise");
    assert!(view.objects(COFFER).is_empty(), "what it holds is not seen");
    run(&mut w, "open:N");
    let view = w.perception();
    assert_eq!(
        view.chest_at(COFFER).map(|c| c.state),
        Some(ChestState::Open)
    );
    assert_eq!(view.objects(COFFER).len(), 2, "open, it is a pile");
}

#[test]
fn chest_wise_tells_locked_from_unlocked() {
    let mut w = world("");
    w.player_takes("chest_wise", None);
    w.apply(&Action::Wait);
    let view = w.perception();
    let rules = w.content().chests();
    let name = |p| {
        let (name, state) = view
            .chest_at(p)
            .expect("seen")
            .phrase(rules)
            .expect("a band");
        let state = state
            .map(crate::lang::Modifier::Adjective)
            .expect("a state");
        w.content().english_of(&name.with(state), "bare")
    };
    assert_eq!(name(LOCKED), "locked coffer");
    assert_eq!(name(COFFER), "unlocked coffer");
    assert_eq!(name(KIST), "locked kist");
}

#[test]
fn chests_kicked_and_opened_replay_and_save() {
    for (stats, actions) in [
        (WEAK, "kick:N*6 move:E*4 kick:N*3"),
        (STRONG, "kick:N"),
        ("", "move:N move:E*8 open:N"),
    ] {
        replays_and_saves(world(stats), actions);
    }
}

#[test]
fn the_dumps_show_chests() {
    let mut w = world("");
    let truth = dump::ascii(&w, &[Layer::Truth]);
    assert!(
        truth.contains("chest 2 (coffer) at (1, 1): shut, holds 2 stacks"),
        "{truth}"
    );
    assert!(truth.contains("chest 15 (kist) at (5, 1): shut, locked, holds 1 stack"));
    run(&mut w, "open:N");
    let truth = dump::ascii(&w, &[Layer::Truth]);
    assert!(truth.contains("chest 2 (coffer) at (1, 1): open"));
    let json = dump::json(&w, &[], false);
    let chests = json["chests"].as_array().expect("chests");
    assert_eq!(chests.len(), 5);
    assert_eq!(chests[0]["band"], "coffer");
    assert_eq!(chests[0]["state"], "open");
    assert!(
        !json.to_string().contains("holds"),
        "no contents in the JSON"
    );
}

/// A hold stops the feet, not the hands: the held lift a lid, pick a lock, and pick things up
/// beside them. The engulfed and the swallowed, their struggle failed, do none of it.
#[test]
fn the_swallowed_open_no_chest_pick_no_lock_and_pick_nothing_up() {
    for (name, hands) in [("held", true), ("engulfed", false), ("swallowed", false)] {
        for (action, x) in [("move:N", 1), ("open:N", 1), ("pick:N", 7), ("pickup", 9)] {
            let mut w = world("");
            trained(&mut w, "open_lock", Some(60));
            below(&mut w, x);
            gives(&mut w, "bread", 1);
            run(&mut w, "drop");
            let player = w.state.player;
            let hold = status(&w, name);
            afflict(&mut w, player, name, 5);
            let (modifier, difficulty) = (w.struggle_odds(w.state.player(), hold)).expect("odds");
            rig_check(&mut w, "hold/struggle/player", modifier, difficulty, false);
            assert!(run(&mut w, action)[0].took_turn, "{name}, {action}");
            let done = match action {
                "pickup" => lying(&w, Pos::new(x, 2), "bread") == 0,
                _ => terrain_at(&w, Pos::new(x, 1)) == "chest_open",
            };
            assert_eq!(done, hands, "{name}, {action}");
        }
    }
}
