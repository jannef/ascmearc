//! The rug of smothering: it engulfs at its own gentler harm, and lets go as it dies.

use crate::test_support::{first_of, hp_lost, run, scene, severity, status};
use crate::world::combat::fight::Harm;
use crate::world::*;

/// A lit hall: the player at (2, 2), a rug east of them, a charnel heap below.
fn world() -> World {
    scene("#########\n#.......#\n#.@r....#\n#..h....#\n#########")
        .legend('r', "creature = \"animated_rug\"")
        .legend('h', "creature = \"charnel_heap\"")
        .still()
        .world()
}

#[test]
fn a_hold_harms_at_its_holders_own_rate_else_at_its_statuss() {
    let lost = |holder: Option<&str>| {
        let mut w = world();
        let (by, player) = (holder.map(|h| first_of(&w, h)), w.player_id());
        let engulfed = status(&w, "engulfed");
        w.afflict(player, engulfed, 1, by, &mut Vec::new());
        let own: Vec<_> = w.hold_harms(player).iter().map(|h| h.1).collect();
        run(&mut w, "wait*5");
        (own, hp_lost(&w, player))
    };
    let (rug, gently) = lost(Some("animated_rug"));
    assert_eq!(rug, [1], "its blow's own harm");
    // The heap's blow names none: the status's.
    let (heap, heaped) = lost(Some("charnel_heap"));
    assert!(heap.is_empty());
    assert_eq!(heaped, lost(None).1);
    assert!(0 < gently && gently < heaped, "{gently} {heaped}");
}

#[test]
fn a_holder_lets_go_when_it_dies() {
    let mut w = world();
    let (player, rug) = (w.player_id(), first_of(&w, "animated_rug"));
    let engulfed = status(&w, "engulfed");
    w.afflict(player, engulfed, 1, Some(rug), &mut Vec::new());
    assert!(severity(&w, player, "engulfed").is_some());
    assert!(w.hurt(rug, 1000, Harm::Actor(player), &mut Vec::new()));
    run(&mut w, "wait");
    assert_eq!(severity(&w, player, "engulfed"), None);
}
