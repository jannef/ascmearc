//! Dēopgang and Gimmwīc (#1434): the branch's eleventh floor leads down to the deep gnomes' town,
//! a hand-made level (`bottom`), whose `<` leads back up onto that floor's `>`; the town's people
//! are peaceful, and its keepers and unique characters are deep gnomes.

use crate::test_support::{builtin, run as step};
use crate::world::*;

#[test]
fn the_deepest_floor_leads_down_to_the_town_and_back() {
    let mut w = World::new(builtin(), "deopgang", None).expect("a run");
    assert_eq!(w.perception().level_id(), "deopgang:1");
    w.travel("deopgang:11", None).expect("the eleventh floor");
    let down = (w.state.levels["deopgang:11"].record.stairs.iter())
        .find(|s| s.dir == StairsDir::Down)
        .cloned()
        .expect("a way down");
    assert_eq!(down.to.as_deref(), Some("gimmwic"));
    let player = w.state.player;
    w.state.actors.get_mut(&player).expect("the player").pos = down.pos;
    // The levels the first arrivals' XP gave are taken first (#1850).
    step(&mut w, "levelup:auto descend");
    assert_eq!(w.perception().level_id(), "gimmwic");
    let up = (w.state.levels["gimmwic"].record.stairs.iter())
        .find(|s| s.dir == StairsDir::Up)
        .cloned()
        .expect("a way up");
    assert_eq!(up.to.as_deref(), Some("deopgang:11"));
    assert_eq!(w.player_pos(), up.pos, "arrived on the stairs up");
    step(&mut w, "levelup:auto ascend");
    assert_eq!(w.perception().level_id(), "deopgang:11");
    assert_eq!(w.player_pos(), down.pos, "back on the stairs down");
}
