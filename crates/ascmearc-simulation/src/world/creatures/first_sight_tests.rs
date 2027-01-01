//! First-sight lines (`first_sight.rs`): said once a run per type, the first time one is seen,
//! and remembered in the save.

use crate::test_support::{replays_and_saves, run, scene, times_said};
use crate::world::*;

// A lit hall split by a door: the player, a pixie in sight, and a second pixie and a nymph
// beyond the door.
const HALL: &str = "
###############
#.@..p..#..pn.#
#.......+.....#
###############
";

fn world() -> World {
    scene(HALL)
        .legend('p', "creature = \"pixie\", faction = \"peaceful\"")
        .legend('n', "creature = \"nymph\", faction = \"peaceful\"")
        .world()
}

const PIXIE: &str = "A pixie. When it laughs, your pack is lighter.";
const NYMPH: &str = "A nymph. Lovely, and light-fingered; mind your pack.";

#[test]
fn a_dread_type_seen_is_named_once_a_run_and_the_save_remembers() {
    let said = |w: &World| [PIXIE, NYMPH].map(|line| times_said(w, line));
    let mut w = world();
    assert_eq!(said(&w), [0, 0], "said by the turn's perception");
    run(&mut w, "wait");
    assert_eq!(said(&w), [1, 0], "the nymph is behind the door");
    let walk = "wait*3 move:E*4 move:SE open:E move:E";
    let (w, loaded) = replays_and_saves(world(), walk);
    assert_eq!(said(&w), [1, 1], "not again for the second pixie");
    let sighted = &loaded.state.progress.sighted;
    assert!(sighted.iter().eq(["nymph", "pixie"]), "{sighted:?}");
}

#[test]
fn a_rank_is_named_by_its_own_line() {
    let mut w = scene(HALL)
        .legend('p', "creature = \"elder_wraith\", faction = \"peaceful\"")
        .legend('n', "creature = \"wraith\", faction = \"peaceful\"")
        .world();
    run(&mut w, "wait");
    let lines = [
        "A wraith lord. The grave's cold walks at its side.",
        "A wraith. The cold of the grave comes with it.",
    ];
    assert_eq!(lines.map(|line| times_said(&w, line)), [1, 0]);
}

/// Last words are said as their speaker dies, to a player who sees it and to no other.
#[test]
fn last_words_are_said_where_the_player_sees_the_death() {
    let words = "\\\"So it ends,\\\" the kobold says.";
    let world = || {
        scene(HALL)
            .legend('p', "creature = \"kobold\", faction = \"peaceful\"")
            .legend('n', "creature = \"kobold\", faction = \"peaceful\"")
            .edit(
                "creatures",
                "id = \"kobold\"\n",
                &format!("id = \"kobold\"\nlast_words = \"{words}\"\n"),
            )
            .world()
    };
    for (seen, times) in [(true, 1), (false, 0)] {
        let mut w = world();
        run(&mut w, "wait");
        let at = |a: &Actor| w.perception.is_visible(a.pos) == seen && a.id != w.state.player;
        let id = (w.state.actors.values().find(|a| at(a)))
            .expect("a kobold")
            .id;
        // It bleeds to death on its own turn.
        let bleeding = w.content.status_id("bleeding").expect("a status");
        w.state.actors.get_mut(&id).expect("the kobold").hp = 1;
        w.afflict(id, bleeding, 9, None, &mut Vec::new());
        run(&mut w, "wait*3");
        assert!(!w.state.actors.contains_key(&id), "it died");
        assert_eq!(times_said(&w, "\"So it ends,\" the kobold says."), times);
    }
}

/// Hound's blood shows the living through walls, never the lifeless, and sensing one is not yet
/// seeing it: its line waits for the eye.
#[test]
fn the_living_are_sensed_through_walls_and_say_nothing_until_seen() {
    let mut w = scene(HALL)
        .legend('p', "creature = \"skeleton\", faction = \"peaceful\"")
        .legend('n', "creature = \"nymph\", faction = \"peaceful\"")
        .world();
    let of = |w: &World, id: &str| -> Vec<ActorId> {
        (w.state.actors.values())
            .filter(|a| w.content.creature(a.creature).id == id)
            .map(|a| a.id)
            .collect()
    };
    let nymph = of(&w, "nymph")[0];
    run(&mut w, "wait");
    assert!(!w.perception.shows(nymph), "behind the door");
    w.player_takes("hounds_blood", None);
    run(&mut w, "wait");
    assert!(w.perception.shows(nymph), "sensed");
    assert_eq!(times_said(&w, NYMPH), 0, "not seen");
    let shown = (of(&w, "skeleton").into_iter()).filter(|&s| w.perception.shows(s));
    assert_eq!(shown.count(), 1, "the one in the room alone");
}
