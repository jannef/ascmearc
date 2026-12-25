//! Trapped chests (`world/fixtures/chest.rs`): a chest's trap springs at whoever opens it (a bump,
//! a key, Pick lock) and
//! at whoever smashes it with a kick, never on a kick that holds; its arrow flies out of the box;
//! a burst blows the chest apart with nothing spared (the fireball's own blast on a coffer, the
//! frost's or a kist's by the rule); Disarm made leaves the chest shut and untrapped, failed
//! badly at a burst blows it apart; searching finds it with the chest's sign; Chest-wise sees
//! it; Trap sense halves its blow; a blast from afar springs nothing and drops it; levels refuse
//! a pit on a chest and a trap on an open one; the dumps; a replay.

use crate::check::{self, Checked};
use crate::dump::{self, Layer};
use crate::test_support::{
    Scene, at_the_edge, lying, refused_by, replays_and_saves, run, scene, stand_and_look,
    terrain_at, times_said, trained,
};
use crate::world::skills::search::Hidden;
use crate::world::*;

/// A lit hall: the player at the west end of the walk (row 2), trapped chests along row 1: a
/// coffer with a hidden arrow trap holding bread (`A`, x 1), a coffer with a fireball trap
/// holding a ruby (`F`, x 3), a kist with a frost trap (`K`, x 5), a locked coffer with a spear
/// trap holding a dagger and coins (`S`, x 7), and a coffer with a known alarm trap (`N`, x 9).
fn hall() -> Scene {
    scene(
        "
#############
#A.F.K.S.N..#
#@..........#
#...........#
#############",
    )
    .level("item_level = 2")
    .legend(
        'A',
        "terrain = \"chest\", trap = \"arrow\", objects = [\"bread\"]",
    )
    .legend(
        'F',
        "terrain = \"chest\", trap = \"fireball\", objects = [\"gem:ruby\"]",
    )
    .legend(
        'K',
        "terrain = \"chest\", chest = \"kist\", trap = \"frost\", objects = \
[\"gem:ruby\"]",
    )
    .legend(
        'S',
        "terrain = \"chest\", locked = true, trap = \"spear\", objects = \
[\"dagger\", \"gold_coin*12\"]",
    )
    .legend('N', "terrain = \"chest\", trap = \"alarm\", known = true")
}

const ARROW: Pos = Pos::new(1, 1);
const FIRE: Pos = Pos::new(3, 1);
const KIST: Pos = Pos::new(5, 1);
const SPEAR: Pos = Pos::new(7, 1);
const ALARM: Pos = Pos::new(9, 1);

const WEAK: &str = "stats = { strength = 3 }";

/// The player of [`hall`] with `stats` (a scenario's lines).
fn world(stats: &str) -> World {
    hall().start(stats).world()
}

fn trapped(w: &World, p: Pos) -> bool {
    w.state.current().traps.contains_key(&p)
}

/// The player stands below x, on row 2.
fn below(w: &mut World, x: i32) {
    stand_and_look(w, Pos::new(x, 2));
}

/// Whether the trap at `at` went off at the player in `events`.
fn sprung_at_player(w: &World, events: &[Event], at: Pos) -> bool {
    let player = w.state.player;
    (events.iter()).any(
        |e| matches!(e, Event::TrapSprung { at: a, victim, .. } if *a == at && *victim == player),
    )
}

/// Fills the chest at `p` with `n` loose rubies, each its own stack.
fn rubies(w: &mut World, p: Pos, n: usize) {
    let ruby = w.state.current().chests[&FIRE].holds[0].clone();
    let chest = w.state.current_mut().chests.get_mut(&p).expect("chest");
    chest.holds = vec![ruby; n];
}

#[test]
fn a_chests_trap_is_hidden_unless_its_legend_says_known() {
    let w = world("");
    let traps = &w.state.current().traps;
    assert_eq!((traps[&ARROW].known, traps[&ALARM].known), (false, true));
}

#[test]
fn a_pit_on_a_chest_and_a_trap_on_an_open_one_are_refused() {
    refused_by(
        |legend| hall().legend('N', legend).load(),
        &[
            (
                "terrain = \"chest\", trap = \"pit\"",
                "places a pit on terrain",
            ),
            (
                "terrain = \"chest_open\", trap = \"arrow\"",
                "only a shut chest is trapped",
            ),
            (
                "terrain = \"chest_smashed\", trap = \"arrow\"",
                "only a shut chest is trapped",
            ),
        ],
    );
}

#[test]
fn an_arrow_flies_out_of_a_chest_at_whoever_opens_it() {
    let mut w = world("");
    let outcome = w.apply(&Action::Move(Dir::N));
    let events = &outcome.events;
    assert!(times_said(&w, "You open the coffer.") > 0);
    assert!(sprung_at_player(&w, events, ARROW), "{events:?}");
    let from = (events.iter()).find_map(|e| match e {
        Event::Missile { from, .. } => Some(*from),
        _ => None,
    });
    assert_eq!(from, Some(Some(ARROW)), "out of the box itself");
    assert_eq!(
        terrain_at(&w, ARROW),
        "chest_open",
        "an arrow leaves it whole"
    );
    assert!(!trapped(&w, ARROW), "its trap went with the lid");
    assert_eq!(lying(&w, ARROW, "bread"), 1);
    assert!(
        times_said(&w, "Inside you find a bread.") > 0
            || times_said(&w, "Inside you find a loaf of bread.") > 0
    );
}

#[test]
fn a_fireball_trap_springs_at_who_opens_a_coffer() {
    let (w, events) = open_on_a_burst(FIRE);
    assert!(sprung_at_player(&w, &events, FIRE));
}

#[test]
fn a_fireball_in_a_coffer_blows_it_apart() {
    let (w, _) = open_on_a_burst(FIRE);
    assert_eq!(terrain_at(&w, FIRE), "chest_smashed");
    assert!(times_said(&w, "The coffer is blown apart!") > 0);
}

#[test]
fn a_coffer_blown_apart_by_its_trap_is_no_longer_trapped() {
    let (w, _) = open_on_a_burst(FIRE);
    assert!(!trapped(&w, FIRE));
}

#[test]
fn a_burst_on_opening_is_told_in_the_order_it_happened() {
    let (w, _) = open_on_a_burst(FIRE);
    let log = w.messages();
    let texts: Vec<&str> = log.iter().map(|m| m.text.as_str()).collect();
    let at = |line: &str| texts.iter().rposition(|t| *t == line).expect(line);
    assert!(
        at("You open the coffer.") < at("A fireball explodes!"),
        "{texts:?}"
    );
    assert!(
        at("A fireball explodes!") < at("The coffer is blown apart!"),
        "{texts:?}"
    );
}

/// The player below the trapped chest at `at`, which holds one ruby.
fn below_one_ruby(at: Pos) -> World {
    let mut w = world("");
    rubies(&mut w, at, 1);
    below(&mut w, at.x);
    w
}

/// They open it, the ruby drawn for destroyed: the world and the events.
fn open_on_a_burst(at: Pos) -> (World, Vec<Event>) {
    let mut w = below_one_ruby(at);
    let label = format!("chest/destroyed/{},{}", at.x, at.y);
    crate::test_support::rig(&mut w, &label, |r| r.below(100) == 0);
    let outcome = w.apply(&Action::Open(Dir::N));
    (w, outcome.events)
}

/// Unlike a smash, a burst spares nothing: a gem goes on a draw under the percent.
#[test]
fn a_chest_blown_apart_by_its_trap_destroys_a_gem_on_a_draw_under_the_percent() {
    for at in [FIRE, KIST] {
        let w = below_one_ruby(at);
        let percent = u32::from(w.content().chests().destroyed);
        let label = format!("chest/destroyed/{},{}", at.x, at.y);
        let left = |w: &mut World| {
            w.apply(&Action::Open(Dir::N));
            lying(w, at, "gem")
        };
        at_the_edge(&w, &label, percent, left, (0, 1));
    }
}

#[test]
fn a_frost_trap_springs_at_who_opens_a_kist() {
    let (w, events) = open_on_a_burst(KIST);
    assert!(sprung_at_player(&w, &events, KIST));
}

#[test]
fn a_frost_trap_blows_a_kist_apart_though_its_blast_is_nothing() {
    let (w, _) = open_on_a_burst(KIST);
    assert_eq!(terrain_at(&w, KIST), "chest_smashed");
    assert!(times_said(&w, "The kist is blown apart!") > 0);
}

/// The weak player below the spear-trapped coffer kicks it, the kick's draw (`chest/kick/7,1`,
/// its `below(sturdiness)`) rigged to `drawn` (below their kick's force, `smash`, to burst it;
/// at the force to hold): the world and the events.
fn kick_the_spear_coffer(smash: bool) -> (World, Vec<Event>) {
    let mut w = world(WEAK);
    below(&mut w, 7);
    let level = w.state.current().chests[&SPEAR].level;
    let sturdiness = u32::from(
        w.content()
            .chests()
            .band_of(level)
            .expect("band")
            .sturdiness,
    );
    let force = u32::from(w.kick_force(w.state.player));
    let drawn = if smash { force - 1 } else { force };
    crate::test_support::rig(&mut w, "chest/kick/7,1", |r| r.below(sturdiness) == drawn);
    let outcome = w.apply(&Action::Kick(Dir::N));
    (w, outcome.events)
}

#[test]
fn a_kick_at_a_trapped_chest_that_holds_springs_nothing() {
    let (_, events) = kick_the_spear_coffer(false);
    assert!(!(events.iter()).any(|e| matches!(e, Event::TrapSprung { .. })));
}

#[test]
fn a_kick_at_a_trapped_chest_that_holds_leaves_it_trapped() {
    let (w, _) = kick_the_spear_coffer(false);
    assert_eq!(terrain_at(&w, SPEAR), "chest");
    assert!(trapped(&w, SPEAR));
}

#[test]
fn a_kick_that_smashes_a_trapped_chest_springs_its_trap_at_the_kicker() {
    let (w, events) = kick_the_spear_coffer(true);
    assert!(sprung_at_player(&w, &events, SPEAR));
}

#[test]
fn a_spear_trap_leaves_the_kicked_chest_smashed() {
    let (w, _) = kick_the_spear_coffer(true);
    assert_eq!(terrain_at(&w, SPEAR), "chest_smashed");
    assert!(times_said(&w, "The coffer bursts apart!") > 0);
}

#[test]
fn a_smashed_trapped_chest_spares_its_coins() {
    let (w, _) = kick_the_spear_coffer(true);
    assert_eq!(lying(&w, SPEAR, "gold_coin"), 12);
}

#[test]
fn a_smashed_trapped_chest_is_no_longer_trapped() {
    let (w, _) = kick_the_spear_coffer(true);
    assert!(!trapped(&w, SPEAR));
}

#[test]
fn a_kick_at_a_fireball_chest_blows_it_apart() {
    let mut w = world("stats = { strength = 18 }");
    w.player_takes("lockbreaker", None);
    rubies(&mut w, FIRE, 200);
    below(&mut w, 3);
    w.apply(&Action::Kick(Dir::N));
    assert_eq!(terrain_at(&w, FIRE), "chest_smashed");
    assert!(times_said(&w, "The coffer is blown apart!") > 0);
    assert!(times_said(&w, "The coffer bursts apart!") == 0);
    assert!(lying(&w, FIRE, "gem") < 200, "gems are not spared");
}

/// The trained player below the spear-trapped coffer picks its lock, the run seed rigged so
/// that it opens: the world and the events.
fn pick_the_spear_coffer() -> (World, Vec<Event>) {
    let mut w = world("");
    trained(&mut w, "open_lock", Some(100));
    below(&mut w, 7);
    crate::test_support::rig_trial(
        &mut w,
        |w| w.apply(&Action::PickLock(Dir::N)),
        |w, _| terrain_at(w, SPEAR) != "chest",
    );
    let outcome = w.apply(&Action::PickLock(Dir::N));
    (w, outcome.events)
}

#[test]
fn pick_lock_springs_the_trap() {
    let (w, events) = pick_the_spear_coffer();
    assert!(sprung_at_player(&w, &events, SPEAR));
}

#[test]
fn a_picked_lock_opens_the_trapped_chest() {
    let (w, _) = pick_the_spear_coffer();
    assert!(times_said(&w, "You pick the lock and open the coffer.") > 0);
    assert_eq!(terrain_at(&w, SPEAR), "chest_open");
}

/// Rigs the seed so that the next check at disarming the trap at `at` comes out as `want` says.
fn rig(w: &mut World, at: Pos, want: impl Fn(Checked) -> bool) {
    let kind = w.state.current().traps[&at].kind;
    let difficulty = w.difficulty_of(Hidden::Trap(kind), at);
    let modifier = w.disarm_modifier();
    crate::test_support::rig(w, "disarm/player", |rng| {
        want(check::roll(rng, modifier, difficulty))
    });
}

#[test]
fn disarming_a_chest_leaves_it_shut() {
    let mut w = world("");
    trained(&mut w, "disable_device", Some(20));
    below(&mut w, ALARM.x);
    rig(&mut w, ALARM, |c| c == Checked::Made);
    run(&mut w, "disarm:N");
    assert!(times_said(&w, "You disarm the alarm trap.") > 0);
    assert!(!trapped(&w, ALARM));
    assert_eq!(terrain_at(&w, ALARM), "chest", "still shut");
}

#[test]
fn failing_badly_at_disarming_a_burst_blows_the_chest_apart() {
    let mut w = world("stats = { dexterity = 3 }");
    trained(&mut w, "disable_device", Some(1));
    let traps = &mut w.state.current_mut().traps;
    traps.get_mut(&FIRE).expect("trap").known = true;
    below(&mut w, FIRE.x);
    let badly = |c| matches!(c, Checked::Failed { by } if by >= 5);
    rig(&mut w, FIRE, badly);
    run(&mut w, "disarm:N");
    assert!(times_said(&w, "You set off the fireball trap!") > 0);
    assert_eq!(terrain_at(&w, FIRE), "chest_smashed");
    assert!(times_said(&w, "The coffer is blown apart!") > 0);
}

#[test]
fn searching_finds_a_chests_trap_by_the_chests_sign() {
    let mut w = world("stats = { intelligence = 18 }");
    trained(&mut w, "search", Some(40));
    run(&mut w, "search:100");
    assert!(
        times_said(&w, "You notice that the coffer is trapped: an arrow trap.") > 0,
        "{:?}",
        w.messages().iter().map(|m| &m.text).collect::<Vec<_>>()
    );
    assert!(w.state.current().traps[&ARROW].known);
    // The chest keeps its glyph in the view; the trap is in the trap list.
    let view = dump::ascii(&w, &[Layer::View, Layer::Traps]);
    assert!(view.contains("\n#⊟⋅⊟⋅⊟⋅⊟⋅⊟⋅⋅#\n"), "{view}");
    assert!(view.contains("(1, 1) arrow trap"), "{view}");
}

#[test]
fn chest_wise_sees_a_chests_trap() {
    let mut w = world("");
    crate::test_support::rig(
        &mut w,
        &format!("search/passive/{},{}", ARROW.x, ARROW.y),
        |rng| crate::combat::roll_natural(rng) == crate::combat::FUMBLE,
    );
    w.apply(&Action::Wait);
    assert!(
        !w.state.current().traps[&ARROW].known,
        "unseen without the talent"
    );
    w.player_takes("chest_wise", None);
    w.apply(&Action::Wait);
    let level = w.state.current();
    assert!(
        [ARROW, FIRE, KIST, SPEAR]
            .iter()
            .all(|p| level.traps[p].known)
    );
    assert!(times_said(&w, "You notice that the coffer is trapped: an arrow trap.") > 0);
    assert!(times_said(&w, "You notice that the kist is trapped: a frost trap.") > 0);
    assert_eq!(w.perception().trap(FIRE), w.content().trap_id("fireball"));
}

#[test]
fn trap_sense_halves_a_chests_blow() {
    let lost = |sense: bool| {
        let mut w = world("");
        if sense {
            w.player_takes("trap_sense", None);
        }
        below(&mut w, 5);
        let hp = w.state.player().hp;
        w.apply(&Action::Open(Dir::N));
        hp - w.state.player().hp
    };
    let (plain, sensed) = (lost(false), lost(true));
    assert!(plain > 0, "the frost hurts");
    assert_eq!(sensed, (plain / 2).max(1), "{plain} halved");
}

#[test]
fn a_blast_from_afar_springs_nothing_and_drops_the_trap() {
    let mut w = world("");
    let mut events = Vec::new();
    w.blast(Pos::new(2, 3), 5, 1000, &mut events);
    assert_eq!(terrain_at(&w, ARROW), "chest_smashed");
    assert!(!trapped(&w, ARROW));
    assert!(!(events.iter()).any(|e| matches!(e, Event::TrapSprung { .. })));
    assert_eq!(terrain_at(&w, KIST), "chest", "a kist outlasts it");
    assert!(trapped(&w, KIST));
}

#[test]
fn the_truth_dump_lists_a_chests_trap() {
    let w = world("");
    let truth = dump::ascii(&w, &[Layer::Truth]);
    assert!(
        truth.contains("chest 2 (coffer) at (1, 1): shut, trapped (arrow), holds 1 stack"),
        "{truth}"
    );
    assert!(
        truth.contains("chest 2 (coffer) at (7, 1): shut, locked, trapped (spear), holds 2 stacks")
    );
}

#[test]
fn trapped_chests_replay_and_save() {
    for (stats, actions) in [
        ("", "move:N move:E*2 open:N move:E*2 open:N"),
        (WEAK, "move:E*6 kick:N*8"),
    ] {
        replays_and_saves(world(stats), actions);
    }
}
