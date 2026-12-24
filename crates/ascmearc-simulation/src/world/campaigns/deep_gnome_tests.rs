//! Dēopgang and Gimmwīc: the branch's eleventh floor leads down to the deep gnomes' town,
//! a hand-made level (`bottom`), whose `<` leads back up onto that floor's `>`; the town's people
//! are peaceful, and its keepers and unique characters are deep gnomes.

use crate::test_support::{builtin, run as step, stairs_of, stand_and_look};
use crate::world::*;

#[test]
fn the_deepest_floor_leads_down_to_the_town_and_back() {
    let mut w = World::new(builtin(), "deopgang", None).expect("a run");
    assert_eq!(w.state.here().id, "deopgang:1");
    w.travel("deopgang:11", None).expect("the eleventh floor");
    let down = (stairs_of(&w, "deopgang:11").into_iter())
        .find(|s| s.dir == StairsDir::Down)
        .expect("a way down");
    assert_eq!(down.to.as_deref(), Some("gimmwic"));
    stand_and_look(&mut w, down.pos);
    // The levels the first arrivals' XP gave are taken first.
    step(&mut w, "levelup:auto descend");
    assert_eq!(w.state.here().id, "gimmwic");
    let up = (stairs_of(&w, "gimmwic").into_iter())
        .find(|s| s.dir == StairsDir::Up)
        .expect("a way up");
    assert_eq!(up.to.as_deref(), Some("deopgang:11"));
    assert_eq!(w.player_pos(), up.pos, "arrived on the stairs up");
    step(&mut w, "levelup:auto ascend");
    assert_eq!(w.state.here().id, "deopgang:11");
    assert_eq!(w.player_pos(), down.pos, "back on the stairs down");
}
