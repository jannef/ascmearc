//! Checks rigged for the health tests (#2931): a test names whether a check (`check::check`:
//! two draws, its natural roll) is made or failed, and the natural roll is rigged at the check's
//! edge, made by 0 or failed by 1, so a rig flipped flips what comes of it and a modifier left
//! out of the rule shows.

use crate::combat::roll_natural;
use crate::test_support::{rig, rig_all_at};
use crate::world::World;

/// The natural roll a check with `modifier` against `difficulty` is made on at its edge (`made`)
/// or failed by one on (`check::margin` 0 or -1). Panics when no roll of two dice does.
pub(super) fn edge(made: bool, modifier: i32, difficulty: i32) -> i32 {
    let natural = difficulty - modifier - i32::from(!made);
    assert!(
        (2..=24).contains(&natural),
        "no natural roll {} a check of {modifier} against {difficulty}: {natural}",
        if made { "makes" } else { "fails" },
    );
    natural
}

/// Rigs the next check drawn from `label` at the world's clock, with `modifier` against
/// `difficulty`, to be `made` at its edge or failed by one.
pub(super) fn rig_check(w: &mut World, label: &str, modifier: i32, difficulty: i32, made: bool) {
    let natural = edge(made, modifier, difficulty);
    rig(w, label, |rng| roll_natural(rng) == natural);
}

/// [`rig_check`] for a check drawn at `second` of the clock, not now: one made as a meal or a
/// turn ends.
pub(super) fn rig_check_at(
    w: &mut World,
    second: u64,
    label: &str,
    (modifier, difficulty): (i32, i32),
    made: bool,
) {
    let natural = edge(made, modifier, difficulty);
    rig_all_at(w, second, [label], |[mut rng]| {
        roll_natural(&mut rng) == natural
    });
}
