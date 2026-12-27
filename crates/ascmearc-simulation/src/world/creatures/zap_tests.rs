//! A creature zaps the wands and rods it carries (`carried.rs`), by the player's own code
//! (`magic/zap.rs`, `magic/rod.rs`), for a charge or its own mana; the player who sees it learns
//! the thing.

use crate::content::{LevelKind, Stance};
use crate::geom::Pos;
use crate::object::Stack;
use crate::test_support::{Scene, afflict, first_of, here_mut, object, run, said, scene, severity};
use crate::world::turn::plan::Plan;
use crate::world::*;

const HALL: &str = "############\n#..........#\n#..@...k...#\n#..........#\n############\n";

/// The player at `@` of `map`, a creature of type `kind` at `k` with a hundred hit points, twenty
/// mana, and `pack` alone, at `hp` in a hundred of its hit points.
fn zapper(map: &str, kind: &str, pack: &[&str], hp: i32) -> (World, ActorId) {
    zapper_in(scene(map), kind, pack, hp)
}

/// [`zapper`] in `place`.
fn zapper_in(place: Scene, kind: &str, pack: &[&str], hp: i32) -> (World, ActorId) {
    let mut w = place
        .level("ambient = [255, 255, 255, 0]")
        .legend('k', &format!("creature = \"{kind}\""))
        .legend('g', "creature = \"goblin\"")
        .without_noticing()
        .start("hp = 400")
        .world();
    let id = first_of(&w, kind);
    let content = w.content.clone();
    let stacks = (pack.iter()).map(|p| Stack::one(object(&w, p))).collect();
    let me = w.state.actors.get_mut(&id).expect("there");
    let mut edit = me.edit(&content);
    edit.inventory.set_equipment(Default::default(), &content);
    edit.inventory.set_stacks(stacks, &content);
    edit.hp_base = 100;
    drop(edit);
    (me.hp, me.mana) = (me.max_hp() * hp / 100, 20);
    *w.perception = w.computed_perception();
    (w, id)
}

/// Which of its pack `id` would zap at the player now.
fn chosen(w: &World, id: ActorId) -> Option<usize> {
    match w.magic_carried(id, w.state.player, w.player_pos())? {
        Plan::Zap { item, at } => {
            assert_eq!(at, w.player_pos());
            Some(item)
        }
        plan => panic!("{plan:?}"),
    }
}

fn known(w: &World, thing: &str) -> bool {
    w.state.known_scrolls.contains(&object(w, thing))
}

fn zap(w: &mut World, id: ActorId, item: usize) -> i64 {
    let at = w.player_pos();
    w.carry_out(id, Plan::Zap { item, at }, &mut Vec::new())
}

#[test]
fn an_orc_zaps_its_wand_at_the_player_who_learns_it() {
    let (mut w, orc) = zapper(HALL, "orc", &["wand_of_fireball"], 100);
    let (hp, mana) = (w.state.player().hp, w.state.actors[&orc].mana);
    run(&mut w, "wait");
    assert!(w.state.player().hp < hp);
    let me = &w.state.actors[&orc];
    assert_eq!(me.inventory[0].charges_left(&w.content), Some(6));
    assert!(me.mana >= mana, "a charge pays");
    let lines = said(&w);
    let told = |part: &str| lines.iter().any(|l| l.contains(part));
    assert!(told("The orc zaps a"), "{lines:?}");
    assert!(told("It is a wand of fireball."), "{lines:?}");
    assert!(known(&w, "wand_of_fireball"));
    assert_eq!(chosen(&w, orc), None, "an area wand is paced as a spell is");
}

/// What it carries, its hit points in a hundred, and which it zaps.
#[test]
fn it_zaps_what_the_moment_asks_for() {
    let (bolt, sleep) = ("wand_of_magic_missile", "rod_of_sleep");
    let (away, dig) = ("rod_of_teleport_other", "rod_of_digging");
    let rows: &[(&[&str], i32, Option<usize>)] = &[
        (&[dig, away, bolt], 100, Some(2)),
        (&[dig, bolt, away], 40, Some(2)),
        (&[sleep, bolt], 100, Some(0)),
        (&[bolt, "rod_of_terror"], 100, Some(0)),
        (&["rod_of_terror"], 100, Some(0)),
        (&[away], 100, None),
        (&[dig], 40, None),
    ];
    for &(pack, hp, zaps) in rows {
        let (w, orc) = zapper(HALL, "orc", pack, hp);
        assert_eq!(chosen(&w, orc), zaps, "{pack:?} at {hp}");
    }
}

#[test]
fn an_empty_wand_and_a_rod_beyond_its_mana_are_left_alone() {
    let (mut w, orc) = zapper(HALL, "orc", &["wand_of_magic_missile"], 100);
    let content = w.content.clone();
    let me = w.state.actors.get_mut(&orc).expect("there");
    while me.inventory[0].charges_left(&content) != Some(0) {
        (me.edit(&content).inventory).change(0, &content, |s| s.use_charge());
    }
    assert_eq!(chosen(&w, orc), None);
    let (mut w, orc) = zapper(HALL, "orc", &["rod_of_sleep"], 100);
    assert_eq!(chosen(&w, orc), Some(0));
    w.state.actors.get_mut(&orc).expect("there").mana = 8;
    assert_eq!(chosen(&w, orc), None);
}

#[test]
fn a_rod_takes_no_friend_nor_one_it_would_do_nothing_to() {
    let beside = "############\n#..........#\n#.g@...k...#\n#..........#\n############\n";
    let (w, orc) = zapper(beside, "orc", &["rod_of_sleep"], 100);
    assert_eq!(chosen(&w, orc), None, "a goblin is an orc's friend");
    let (mut w, orc) = zapper(HALL, "orc", &["rod_of_sleep"], 100);
    let player = w.state.player;
    afflict(&mut w, player, "asleep", 1);
    assert_eq!(chosen(&w, orc), None);
}

/// Sleep takes no one above the rod's level, and reaches no farther than its user's will does.
#[test]
fn a_rod_is_not_wasted_on_one_too_strong_or_too_far() {
    let (mut w, orc) = zapper(HALL, "orc", &["rod_of_sleep"], 100);
    w.edit_player().own_level = 30;
    assert_eq!(chosen(&w, orc), None);
    let far = format!("#{}#\n", "#".repeat(24))
        + &format!("#@{}k#\n", ".".repeat(22))
        + &format!("#{}#\n", "#".repeat(24));
    let (w, orc) = zapper(&far, "orc", &["rod_of_sleep"], 100);
    assert_eq!(chosen(&w, orc), None);
}

#[test]
fn a_beast_zaps_nothing_and_a_raging_one_no_rod() {
    let (w, rat) = zapper(HALL, "rat", &["wand_of_magic_missile"], 100);
    assert_eq!(chosen(&w, rat), None);
    let (mut w, orc) = zapper(HALL, "orc", &["rod_of_sleep"], 100);
    afflict(&mut w, orc, "raging", 5);
    assert_eq!(chosen(&w, orc), None);
}

/// A rod asks what a spell does, a status that lets it cast, besides what a wand asks; and one
/// whose data says that only the player uses it is left alone.
#[test]
fn a_rod_asks_that_it_may_cast_and_that_creatures_use_it() {
    let raging = |w: &mut World, orc| {
        afflict(w, orc, "raging", 5);
        chosen(w, orc)
    };
    let place = || scene(HALL).edit("status", "\"shoot\", \"cast\"", "\"cast\"");
    let (mut w, orc) = zapper_in(place(), "orc", &["wand_of_magic_missile"], 100);
    assert_eq!(raging(&mut w, orc), Some(0));
    let (mut w, orc) = zapper_in(place(), "orc", &["rod_of_sleep"], 100);
    assert_eq!(raging(&mut w, orc), None);
    let place = scene(HALL).edit(
        "rod_effects",
        "tags = [\"hinder\"",
        "player_only = \"a test\"\ntags = [\"hinder\"",
    );
    let (w, orc) = zapper_in(place, "orc", &["rod_of_sleep"], 100);
    assert_eq!(chosen(&w, orc), None);
}

#[test]
fn a_hole_in_the_world_and_one_on_the_overworld_zap_nothing() {
    for thing in ["wand_of_magic_missile", "rod_of_sleep"] {
        let (mut w, orc) = zapper(HALL, "orc", &[thing], 100);
        assert_eq!(chosen(&w, orc), Some(0));
        let kind = here_mut(&mut w).kind;
        here_mut(&mut w).kind = LevelKind::Overworld;
        assert_eq!(chosen(&w, orc), None);
        here_mut(&mut w).kind = kind;
        let content = w.content.clone();
        let it = w.state.actors.get_mut(&orc).expect("there");
        it.take_talent(&content, "hole_in_the_world", None);
        assert_eq!(chosen(&w, orc), None);
    }
}

#[test]
fn a_rod_of_sleep_costs_its_mana_and_lays_the_player_asleep() {
    let beside = "#####\n#...#\n#@k.#\n#...#\n#####\n";
    let (mut w, orc) = zapper(beside, "orc", &["rod_of_sleep"], 100);
    assert_eq!(chosen(&w, orc), None, "it stands in the area itself");
    assert!(zap(&mut w, orc, 0) > 0);
    assert_eq!(w.state.actors[&orc].mana, 11);
    assert!(severity(&w, orc, "asleep").is_none(), "not its user");
    assert!(severity(&w, w.state.player, "asleep").is_some());
    assert!(known(&w, "rod_of_sleep"));
}

#[test]
fn a_rod_of_teleport_other_sends_the_player_away() {
    let (mut w, orc) = zapper(HALL, "orc", &["rod_of_teleport_other"], 40);
    let here: Pos = w.player_pos();
    zap(&mut w, orc, 0);
    assert_ne!(w.player_pos(), here);
    let lines = said(&w);
    let told = |line: &str| lines.iter().any(|l| l == line);
    assert!(told("In a blink, you are elsewhere."), "{lines:?}");
}

/// Another's rod is no attack of the player's.
#[test]
fn one_sent_away_by_a_creature_does_not_turn_on_the_player() {
    let place = scene("############\n#..........#\n#..@.d.k...#\n#..........#\n############\n")
        .legend('d', "creature = \"deer\"");
    let (mut w, orc) = zapper_in(place, "orc", &["rod_of_teleport_other"], 40);
    let (me, deer) = (w.state.player, first_of(&w, "deer"));
    let (at, stance) = (w.state.actors[&deer].pos, w.stance(me, deer));
    assert_ne!(stance, Stance::Hostile);
    w.carry_out(orc, Plan::Zap { item: 0, at }, &mut Vec::new());
    assert_ne!(w.state.actors[&deer].pos, at);
    assert_eq!(w.stance(me, deer), stance);
}
