//! The dev `blood:X,Y` (`blood_dev.rs`): blood put on a cell of the player's level at once, and
//! its refusal.

use crate::geom::Pos;
use crate::test_support::{last, run, world};

/// The arena's floor beside the player's start, at `20,18`.
const BESIDE: Pos = Pos::new(21, 18);

#[test]
fn blood_stains_the_cell() {
    let mut w = world("arena");
    assert!(
        !w.state().current().blood.contains_key(&BESIDE),
        "the premise"
    );
    run(&mut w, "blood:21,18");
    let stain = w.state().current().blood.get(&BESIDE).copied();
    assert_eq!(
        stain.map(|s| s.word(false)),
        Some("blood-stained"),
        "{}",
        last(&w)
    );
}

#[test]
fn blood_takes_no_time() {
    let mut w = world("arena");
    let time = w.state().time;
    let outcome = run(&mut w, "blood:21,18");
    assert!(!outcome[0].took_turn);
    assert_eq!(w.state().time, time);
}

#[test]
fn blood_refuses_a_cell_off_the_level() {
    let mut w = world("arena");
    let width = w.state().current().width();
    run(&mut w, &format!("blood:{width},0"));
    assert!(w.state().current().blood.is_empty());
    assert!(last(&w).contains("(dev)"), "{}", last(&w));
}
