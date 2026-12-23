//! A spell turned back ([`World::turn_back`]) flashes on its way back as it did on its way there
//! (`world/magic/flash.rs`): a lightning bolt does, a ray of frost does not.

use super::{Shot, Turned};
use crate::combat::DEFAULT_THREAT;
use crate::test_support::{kobold_at, no_miscasts, showcase_caster};
use crate::world::*;

/// `caster`'s `spell`, of `to_hit`, turned back at them by `reflector` along `path`.
fn turn(
    w: &mut World,
    (reflector, caster): (ActorId, ActorId),
    (spell, to_hit): (&str, i32),
    path: &[Pos],
) {
    let content = w.content.clone();
    let def = content.spell(content.spell_id(spell).expect("a spell"));
    let turned = Turned {
        reflector,
        caster,
        path: path.to_vec(),
        shot: Shot {
            def,
            effect: spell,
            dice: "1d4".parse().expect("dice"),
            reroll: 0,
            to_hit,
            threat: DEFAULT_THREAT,
            skills: AttackSkills::default(),
            share: 100,
        },
    };
    w.turn_back(&turned, &mut Vec::new(), &mut Vec::new());
}

/// The player's `spell`, turned back at them by a kobold three cells east: its way back (the
/// kobold's cell first) and the cells flashing after.
fn turned_back(spell: &str) -> (Vec<Pos>, Vec<Pos>) {
    let mut w = showcase_caster(no_miscasts(), "wizard");
    let reflector = kobold_at(&mut w, (3, 0), 10_000);
    let (caster, here) = (w.state.player, w.player_pos());
    let path: Vec<Pos> = (0..3)
        .rev()
        .map(|dx| Pos::new(here.x + dx, here.y))
        .collect();
    w.state.current_mut().flashes.clear();
    turn(&mut w, (reflector, caster), (spell, 0), &path);
    let from = w.state.actors[&reflector].pos;
    let way = std::iter::once(from).chain(path).collect();
    (way, w.state.current().flashes.keys().copied().collect())
}

#[test]
fn a_bolt_turned_back_flashes_on_its_way_back() {
    let (way, flashed) = turned_back("lightning_bolt");
    assert!(
        way.iter().all(|p| flashed.contains(p)),
        "{way:?} {flashed:?}"
    );
    let (_, flashed) = turned_back("ray_of_frost");
    assert!(flashed.is_empty(), "frost does not flash");
}

#[test]
fn a_caster_killed_by_the_spell_the_player_turned_back_is_the_players_kill() {
    let mut w = showcase_caster(no_miscasts(), "wizard");
    let caster = kobold_at(&mut w, (3, 0), 1);
    let (player, at) = (w.state.player, w.state.actors[&caster].pos);
    let turned = |w: &mut World| turn(w, (player, caster), ("ray_of_frost", 100), &[at]);
    let dead = |w: &World, ()| !w.state.actors.contains_key(&caster);
    crate::test_support::rig_trial(&mut w, turned, dead);
    assert!(!w.state.progress.discovered.kills.contains("kobold"));
    turned(&mut w);
    assert!(w.state.progress.discovered.kills.contains("kobold"));
}
