//! Sindertread: unique boots whose Firewalk power walks lava as floor, stands in fire
//! unburnt, burns with every kick (a door kicked catches), and leaves a weak fire on every cell
//! its wearer steps off (`firewalk.rs`).

use crate::action::Action;
use crate::content::{Firewalk, Power, ZoneKind};
use crate::geom::Dir;
use crate::test_support::{CONTENT, Scene, outfit, scene};
use crate::world::*;

/// A lit forge: lava to the player's east, a closed door to their west.
fn smeltery() -> Scene {
    scene("#########\n#.+@LL..#\n#########")
        .legend('L', "terrain = \"lava\"")
        .legend('+', "terrain = \"door_closed\"")
        .start("hp = 30")
}

/// The forge, the player wearing Sindertread or not.
fn world(shod: bool) -> World {
    let mut w = smeltery().world();
    if shod {
        let boots = CONTENT.unique("sindertread").expect("Sindertread");
        let me = w.state.player;
        outfit(&mut w, me, [boots.stack.clone()]);
    }
    w
}

/// What Sindertread's Firewalk power does.
fn walk() -> &'static Firewalk {
    match &CONTENT.unique("sindertread").expect("Sindertread").power {
        Some(Power::Firewalk(walk)) => walk,
        power => panic!("a Firewalk power: {power:?}"),
    }
}

fn fire_zone_at(w: &World, p: Pos) -> Option<i32> {
    let zone = w.state.current().zone_at(p, w.state.time)?;
    (zone.kind() == ZoneKind::Fire).then(|| zone.harm())
}

#[test]
fn its_wearer_walks_the_lava_and_leaves_fire_where_they_stepped() {
    let mut w = world(true);
    let start = w.player_pos();
    let hp = w.state.player().hp;
    w.apply(&Action::Move(Dir::E));
    assert_eq!(w.player_pos(), start.step(Dir::E), "onto the lava");
    // The floor stepped off burns; the lava stepped onto takes no zone.
    assert_eq!(fire_zone_at(&w, start), Some(walk().trail));
    w.apply(&Action::Move(Dir::E));
    assert_eq!(
        fire_zone_at(&w, start.step(Dir::E)),
        None,
        "no fire on lava"
    );
    assert_eq!(w.state.player().hp, hp, "unharmed");
    // Back over the burning floor: it never burns its wearer.
    w.apply(&Action::Move(Dir::W));
    w.apply(&Action::Move(Dir::W));
    w.apply(&Action::Wait);
    assert_eq!(w.player_pos(), start);
    assert_eq!(w.state.player().hp, hp, "the fire spares its wearer");
}

#[test]
fn barefoot_the_lava_stops_them_and_no_fire_is_left() {
    let mut w = world(false);
    let start = w.player_pos();
    w.apply(&Action::Move(Dir::E));
    assert_eq!(w.player_pos(), start, "the lava is in the way");
    assert!(w.state.current().zones.is_empty());
}

#[test]
fn a_fire_zone_burns_another_but_never_its_wearer() {
    for shod in [true, false] {
        let mut w = world(shod);
        let (here, player) = (w.player_pos(), w.state.player);
        w.lay_cells(
            (ZoneKind::Fire, player, 5, None),
            vec![here],
            60,
            &mut Vec::new(),
        );
        let hp = w.state.player().hp;
        w.apply(&Action::Wait);
        assert_eq!(w.state.player().hp == hp, shod, "shod {shod}");
    }
}

#[test]
fn a_death_on_their_own_trail_is_the_fires_doing() {
    let mut w = world(false);
    let (here, player) = (w.player_pos(), w.state.player);
    let trail = (ZoneKind::Fire, player, 5, None);
    w.lay_cells(trail, vec![here], 60, &mut Vec::new());
    w.player_mut().hp = 1;
    w.apply(&Action::Wait);
    let death = w.state.death.as_ref().expect("dead");
    assert_eq!((death.by, death.cause), (None, Some(Cause::Fire)));
}

#[test]
fn its_kick_burns_and_the_door_kicked_catches_fire() {
    let w = world(true);
    let kick = w.state.player().kick(w.content());
    let fire = CONTENT.damage_type_id("fire").expect("fire");
    let burn = walk().kick.dice;
    assert!((kick.riders.iter()).any(|r| r.kind == fire && r.dice == burn));
    let plain = world(false).state.player().kick(w.content());
    assert!(!(plain.riders.iter()).any(|r| r.kind == fire));
    let mut w = world(true);
    let door = w.player_pos().step(Dir::W);
    w.apply(&Action::Kick(Dir::W));
    assert!(w.state.current().is_burning(door), "the door burns");
    assert!(
        w.messages()
            .iter()
            .any(|m| m.text == "The door catches fire!")
    );
    // Barefoot, a kick is only a kick.
    let mut w = world(false);
    w.apply(&Action::Kick(Dir::W));
    assert!(!w.state.current().is_burning(door));
}
