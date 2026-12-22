//! A spell turned back ([`World::turn_back`]) flashes on its way back as it did on its way there
//! (`world/magic/flash.rs`): a lightning bolt does, a ray of frost does not.

use super::{Shot, Turned};
use crate::combat::DEFAULT_THREAT;
use crate::test_support::{kobold_at, no_miscasts, showcase_caster};
use crate::world::*;

/// The player's `spell`, turned back at them by a kobold three cells east: its way back (the
/// kobold's cell first) and the cells flashing after.
fn turned_back(spell: &str) -> (Vec<Pos>, Vec<Pos>) {
    let mut w = showcase_caster(no_miscasts(), "wizard");
    let reflector = kobold_at(&mut w, (3, 0), 10_000);
    let (caster, here) = (w.state.player, w.player_pos());
    let content = w.content.clone();
    let def = content.spell(content.spell_id(spell).expect("a spell"));
    let path: Vec<Pos> = (0..3)
        .rev()
        .map(|dx| Pos::new(here.x + dx, here.y))
        .collect();
    let turned = Turned {
        reflector,
        caster,
        path: path.clone(),
        shot: Shot {
            def,
            effect: spell,
            dice: "1d4".parse().expect("dice"),
            reroll: 0,
            to_hit: 0,
            threat: DEFAULT_THREAT,
            skills: AttackSkills::default(),
            share: 100,
        },
    };
    w.state.current_mut().flashes.clear();
    w.turn_back(&turned, &mut Vec::new());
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
