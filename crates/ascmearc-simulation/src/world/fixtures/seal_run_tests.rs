//! Marks of the run (`seal.rs`) on the showcase's pair:
//! the Crown cell's gate on the sixth floor of the Depths, its stone in the Frost Grotto. A
//! far strike is heard and kept for the run, the gate opens as the player arrives, a level made
//! before the strike and one made after are the same once entered, and the strike is saved.

use crate::content::SealStone;
use crate::geom::{Dir, Pos};
use crate::test_support::{here_mut, last_text, run, times_said, world};
use crate::world::*;

const CELL_FLOOR: &str = "depths:6";
const FAR: &str =
    "You strike the stone with the sign of the crown. Far off, stone grinds on stone.";
/// From the Frost Grotto's `<`, where the scenario `far_seal` starts, to its stone.
const STRIKE_HERE: &str = "move:E move:E";
/// From anywhere else: to the grotto (`travel:` sets the player down on its `<`), then the stone.
const STRIKE: &str = "travel:frost_grotto move:E move:E";

/// The Crown cell's gate on the Depths' sixth floor, made.
fn gate(w: &World) -> Pos {
    let level = &w.state.levels[CELL_FLOOR];
    let gates: Vec<Pos> = (level.record_at(Pos::new(0, 0)).seals().gates.iter())
        .filter(|(_, g)| g.mark == "crown")
        .map(|(p, _)| *p)
        .collect();
    assert_eq!(gates.len(), 1, "one gate of the crown");
    gates[0]
}

fn at(w: &World, level: &str, p: Pos) -> String {
    let t = w.state.levels[level].terrain[p];
    w.content().terrain(t).id.clone()
}

#[test]
fn a_far_strike_is_kept_and_opens_the_gate_as_the_player_arrives() {
    let mut w = world("far_seal");
    assert_eq!(w.state.current_level, "frost_grotto");
    run(&mut w, &format!("travel:{CELL_FLOOR}"));
    let g = gate(&w);
    assert_eq!(at(&w, CELL_FLOOR, g), "seal_gate");
    run(&mut w, STRIKE);
    assert_eq!(last_text(&w), FAR, "the place is not named");
    assert!(w.state.seals_struck.contains("crown"));
    let top = w.state.current();
    assert!(
        top.record_at(Pos::new(0, 0))
            .seals()
            .stones
            .values()
            .all(|s| s.struck)
    );
    // Not while the player is away: on arrival.
    assert_eq!(at(&w, CELL_FLOOR, g), "seal_gate");
    run(&mut w, &format!("travel:{CELL_FLOOR}"));
    assert_eq!(at(&w, CELL_FLOOR, g), "seal_gate_open");
    // A second blow on the stone does nothing more.
    run(&mut w, STRIKE);
    assert_eq!(
        last_text(&w),
        "The stone has been struck; nothing more stirs."
    );
}

#[test]
fn a_level_made_before_the_strike_and_one_made_after_are_the_same_once_entered() {
    // Made after: the stone struck first.
    let mut after = world("far_seal");
    run(&mut after, &format!("{STRIKE_HERE} travel:{CELL_FLOOR}"));
    // Made before: the floor visited, left, the stone struck, the floor entered again.
    let mut before = world("far_seal");
    run(&mut before, &format!("travel:{CELL_FLOOR}"));
    let g = gate(&before);
    assert_eq!(at(&before, CELL_FLOOR, g), "seal_gate");
    run(&mut before, &format!("{STRIKE} travel:{CELL_FLOOR}"));
    let (a, b) = (
        &after.state.levels[CELL_FLOOR],
        &before.state.levels[CELL_FLOOR],
    );
    assert_eq!(a.terrain, b.terrain);
    assert_eq!(
        a.record_at(Pos::new(0, 0)).seals,
        b.record_at(Pos::new(0, 0)).seals
    );
    assert_eq!(at(&after, CELL_FLOOR, g), "seal_gate_open");
}

#[test]
fn a_stone_of_the_run_beside_its_gate_opens_it_there_and_then() {
    let mut w = world("far_seal");
    run(&mut w, &format!("travel:{CELL_FLOOR}"));
    let g = gate(&w);
    let here = w.player_pos();
    let stone = w.content().terrain_id("seal_stone").expect("stone");
    let s = here.step(Dir::E);
    w.set_terrain(s, stone);
    let mark = "crown".to_string();
    let struck = false;
    (here_mut(&mut w).seals_mut().stones).insert(s, SealStone { mark, struck });
    w.apply(&Action::Move(Dir::E));
    assert_eq!(at(&w, CELL_FLOOR, g), "seal_gate_open");
    assert!(
        times_said(
            &w,
            "You strike the stone with the sign of the crown. Stone grinds on stone."
        ) > 0
    );
    assert!(w.state.seals_struck.contains("crown"));
}

#[test]
fn the_strike_is_saved() {
    let mut w = world("far_seal");
    run(&mut w, STRIKE_HERE);
    let saved = serde_json::to_string(&w.state).expect("saves");
    assert!(saved.contains("seals_struck"));
    let back: WorldState = serde_json::from_str(&saved).expect("loads");
    assert_eq!(back.seals_struck, w.state.seals_struck);
    assert!(back.seals_struck.contains("crown"));
}

#[test]
fn a_run_over_the_pair_plays_the_same() {
    let play = || {
        let mut w = world("far_seal");
        run(
            &mut w,
            &format!("wait {STRIKE_HERE} travel:{CELL_FLOOR} wait"),
        );
        assert_eq!(at(&w, CELL_FLOOR, gate(&w)), "seal_gate_open");
        w.state_hash()
    };
    assert_eq!(play(), play());
}
