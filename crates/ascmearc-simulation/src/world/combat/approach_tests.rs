//! The unseen approach (`approach.rs`): the Stampers' steps counted, the blow that is a
//! sneak attack whatever its target knows (it counts as unaware), and the silent steps.

use crate::noise::{self, Act};
use crate::object::Stack;
use crate::test_support::{CONTENT, Scene, outfit, run, scene};
use crate::world::test_casters::{cast_untrained, learn};
use crate::world::*;

/// A lit hall, and a kobold walled off in a closet at its east end.
fn hall() -> Scene {
    scene(
        "
############
#@......#k.#
############",
    )
    .start("hp = 300")
    .legend('k', "creature = \"kobold\"")
    .seed(1)
}

/// The player wears the Stampers, and carries nothing else.
fn shod(w: &mut World) {
    let boots = CONTENT.unique("stampers").expect("the Stampers");
    let player = w.state.player;
    outfit(w, player, [boots.stack.clone()]);
}

fn kobold(w: &World) -> ActorId {
    (w.state.actors.values())
        .find(|a| a.id != w.state.player)
        .map(|a| a.id)
        .expect("the kobold")
}

#[test]
fn steps_unseen_count_to_the_power_s_three_and_a_step_seen_starts_again() {
    let mut w = hall().world();
    run(&mut w, "move:E");
    assert_eq!(w.state.unseen_steps, 0, "nothing counts without the power");
    shod(&mut w);
    run(&mut w, "move:E");
    assert_eq!(w.state.unseen_steps, 1);
    run(&mut w, "wait wait");
    assert_eq!(w.state.unseen_steps, 1, "standing counts nothing");
    run(&mut w, "move:E move:E move:E");
    assert_eq!(w.state.unseen_steps, 3, "up to three");
    // Out of its closet, the kobold sees down the lit hall: the next step is seen.
    let foe = kobold(&w);
    let to = w.player_pos().step(Dir::E).step(Dir::E);
    w.state.actors.get_mut(&foe).expect("kobold").pos = to;
    // It has looked and noticed the player (`notice.rs`).
    crate::test_support::noticed(&mut w);
    run(&mut w, "move:W");
    assert_eq!(w.state.unseen_steps, 0);
}

#[test]
fn an_attack_spell_spends_the_steps() {
    let mut w = hall().without_miscasts().world();
    shod(&mut w);
    let foe = kobold(&w);
    let beside = w.player_pos().step(Dir::E);
    w.state.actors.get_mut(&foe).expect("kobold").pos = beside;
    learn(&mut w, "ray_of_frost");
    w.state.unseen_steps = 3;
    cast_untrained(&mut w, "ray_of_frost", beside, Some(foe));
    assert_eq!(w.state.unseen_steps, 0);
}

#[test]
fn the_blow_of_an_approach_is_a_sneak_attack_whatever_it_knows() {
    let mut hall = hall().world();
    let (player, foe) = (hall.state.player, kobold(&hall));
    let beside = hall.player_pos().step(Dir::E);
    // It hunts the player and sees them: no sneak attack of itself.
    let kobold = hall.state.actors.get_mut(&foe).expect("kobold");
    kobold.pos = beside;
    kobold.mind.last_seen = Some(beside);
    kobold.noticed.insert(ActorKey::PLAYER, 0);
    // Without the Stampers the count is nothing.
    for (stampers, steps, sneak) in [(true, 2, false), (true, 3, true), (false, 3, false)] {
        let mut w = hall.clone();
        if stampers {
            shod(&mut w);
        }
        w.state.unseen_steps = steps;
        w.attack(player, foe, &mut Vec::new());
        assert_eq!(w.sneak_log, [(player, foe, sneak)], "{stampers}, {steps}");
        assert!(!stampers || w.state.unseen_steps == 0, "{steps}: spent");
    }
}

#[test]
fn the_stampers_steps_are_silent_while_unburdened() {
    let mut w = hall().world();
    let to = w.player_pos().step(Dir::E);
    let loud = |w: &World| {
        let me = w.state.player();
        let burden = crate::burden::load(me, w.content()).penalty();
        noise::noise(w.content(), w.state.current(), me, burden, Act::Step(to))
    };
    // Plain leather boots make a sound.
    let plain = Stack::new(CONTENT.object_id("leather_boots").expect("boots"), 1);
    let player = w.state.player;
    outfit(&mut w, player, [plain]);
    assert!(loud(&w).is_some());
    shod(&mut w);
    assert_eq!(loud(&w), None);
}
