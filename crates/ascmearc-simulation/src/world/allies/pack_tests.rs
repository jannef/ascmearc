//! Pack tactics (`pack.rs`), anyone's pick, and the ranger's own bond beside it: flanking for the
//! master's melee and the companion's blows, never for a shot.

use crate::action::AttackKind;
use crate::combat::Profile;
use crate::geom::Pos;
use crate::test_support::{Noticed, first_of, in_a_room, in_retinue, run, spawn_at, take};
use crate::world::*;

/// The player at `me`, the companion at `pet`, a kobold at `foe` (positions only: the hook
/// reads nothing else of the ground); the companion's and the kobold's ids.
fn stand(w: &mut World, me: Pos, pet: Pos, foe: Pos) -> (ActorId, ActorId) {
    let companion = w.companion().expect("a companion");
    assert!(!w.state.actors[&companion].in_retinue());
    w.player_mut().pos = me;
    w.state.actors.get_mut(&companion).unwrap().pos = pet;
    let kobold = spawn_at(w, "kobold", foe, 10, Noticed::ByPlayer);
    (companion, kobold)
}

fn at(p: Pos, dx: i32, dy: i32) -> Pos {
    Pos::new(p.x + dx, p.y + dy)
}

fn base() -> Profile {
    Profile::melee(
        &crate::combat::Attack::unarmed(None),
        &crate::stats::Stats::default(),
    )
}

/// What `pack_blow` adds: (to hit, damage).
fn added(w: &World, attacker: ActorId, target: ActorId, kind: AttackKind) -> (i32, i32) {
    let p = w.pack_blow(attacker, target, kind, base());
    (p.to_hit - base().to_hit, p.bonus - base().bonus)
}

#[test]
fn a_creature_beside_both_is_flanked_for_the_masters_melee_and_the_companions() {
    let mut commoner = in_a_room("human,commoner");
    run(&mut commoner, "ally:wolf");
    let wolf = first_of(&commoner, "wolf");
    commoner.adopt(wolf).expect("adopted");
    // The ranger's Animal companion has a +1 of its own (the stronger bond).
    for (mut w, own) in [(in_a_room("human,ranger"), 1), (commoner, 0)] {
        let me = w.player_pos();
        let (pet, foe) = stand(&mut w, me, at(me, 2, 0), at(me, 1, 0));
        let player = w.state.player;
        assert_eq!(added(&w, player, foe, AttackKind::Melee), (own, 0));
        assert_eq!(added(&w, pet, foe, AttackKind::Melee), (own, 0));
        take(&mut w, "pack_tactics");
        assert_eq!(added(&w, player, foe, AttackKind::Melee), (own + 2, 0));
        assert_eq!(added(&w, pet, foe, AttackKind::Melee), (own + 2, 0));
        // A shot, a throw, a spell: flanking is about footing.
        for kind in [AttackKind::Ranged, AttackKind::Thrown, AttackKind::Spell] {
            assert_eq!(added(&w, player, foe, kind), (0, 0), "{kind:?}");
        }
        // The kobold's blows at either get nothing.
        assert_eq!(added(&w, foe, player, AttackKind::Melee), (0, 0));
        assert_eq!(added(&w, foe, pet, AttackKind::Melee), (0, 0));
        // Diagonals count: the companion at the kobold's corner.
        w.state.actors.get_mut(&pet).unwrap().pos = at(me, 2, 1);
        assert_eq!(added(&w, player, foe, AttackKind::Melee), (own + 2, 0));
    }
}

#[test]
fn a_creature_beside_only_one_of_them_is_not_flanked() {
    let mut w = in_a_room("human,ranger");
    take(&mut w, "pack_tactics");
    let me = w.state.player().pos;
    let (pet, foe) = stand(&mut w, me, at(me, 3, 0), at(me, 1, 0));
    let player = w.state.player;
    assert_eq!(added(&w, player, foe, AttackKind::Melee), (0, 0));
    assert_eq!(added(&w, pet, foe, AttackKind::Melee), (0, 0));
    // The companion in the retinue stands nowhere.
    w.state.actors.get_mut(&pet).unwrap().pos = at(me, 2, 0);
    assert_eq!(added(&w, player, foe, AttackKind::Melee), (3, 0));
    in_retinue(&mut w, pet);
    assert_eq!(added(&w, player, foe, AttackKind::Melee), (0, 0));
}
