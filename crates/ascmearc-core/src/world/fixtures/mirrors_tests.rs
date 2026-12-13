//! Halls of mirrors (`world/fixtures/mirrors.rs`): the images of everyone inside,
//! where they stand, what the player sees of them, the glass a blow meets, a missile flying on
//! through one, the creatures' aim from outside, and the `actors` dump.

use crate::action::Event;
use crate::content::ContentFiles;
use crate::dump::{Layer, layer_rows};
use crate::object::Stack;
use crate::test_support::{builtin, run, said_text as said};
use crate::world::*;
use std::collections::BTreeSet;

/// A hall, 31 wide, fully lit: the east part (x 14 to 24, walls included) a hall of mirrors with
/// a peaceful kobold at `k` inside it, another at `j` outside it.
const HALL: &str = "\
###############################
#.............................#
#.............................#
#...@.....j........k..........#
#.............................#
#.............................#
###############################
";

/// The hall's floor inside.
fn in_hall(p: Pos) -> bool {
    (15..=23).contains(&p.x) && (1..=5).contains(&p.y)
}

fn world() -> World {
    let mut files = ContentFiles::builtin();
    files.insert(
        "levels/test_mirrors.toml",
        &format!(
            "name = \"Test\"\nambient = [160, 160, 160, 0]\nmap = '''\n{HALL}'''\n\
             [[room]]\neffect = \"mirrors\"\narea = [14, 0, 24, 6]\n[legend]\n\
             \"@\" = {{ terrain = \"floor\", spawn = \"player\" }}\n\
             \"k\" = {{ terrain = \"floor\", creature = \"kobold\", faction = \"peaceful\" }}\n\
             \"j\" = {{ terrain = \"floor\", creature = \"kobold\", faction = \"peaceful\" }}\n"
        ),
    );
    files.insert(
        "scenarios/test_mirrors.toml",
        "name = \"T\"\nstart_level = \"test_mirrors\"\nhp = 1000\n",
    );
    let content = Arc::new(Content::load(&files).expect("fixture content is valid"));
    World::new(content, "test_mirrors", None).expect("world")
}

/// The kobold that started at column `x` (they are peaceful and keep still enough: found by id).
fn kobold(w: &World, x: i32) -> ActorId {
    let mut kobolds: Vec<&Actor> = (w.state.actors.values())
        .filter(|a| a.kind == ActorKind::Creature)
        .collect();
    kobolds.sort_by_key(|a| a.id);
    // `j` (x 10) comes before `k` (x 19) in the map's reading order.
    let i = usize::from(x != 10);
    kobolds[i].id
}

/// The player stands at `p` (inside the hall, say), and perceives it.
fn put_player(w: &mut World, p: Pos) {
    w.player_mut().pos = p;
    w.apply(&Action::Wait);
}

#[test]
fn the_hall_of_mirrors_never_pervades_a_level() {
    let content = builtin();
    let effects = content.room_effects();
    let hall = effects.get(effects.id("mirrors").expect("mirrors"));
    assert!(!hall.can_pervade());
}

#[test]
fn everyone_inside_has_two_images_on_free_floor_of_the_hall() {
    let w = world();
    let k = kobold(&w, 19);
    let images = w.images();
    // The player and `j` stand outside: only `k` has images.
    assert_eq!(images.len(), 2, "{images:?}");
    assert!(images.iter().all(|i| i.of == k));
    let cells: BTreeSet<Pos> = images.iter().map(|i| i.pos).collect();
    assert_eq!(cells.len(), 2, "distinct");
    let level = w.state.current();
    for i in &images {
        assert!(in_hall(i.pos), "{i:?}");
        assert!(level.is_walkable(&w.content, i.pos));
        assert!(w.state.actor_at(&level.record.id, i.pos).is_none());
    }
    // The player sees the kobold three times over, alike in all but where they stand.
    let view = w.perception();
    let real = *view.actors().iter().find(|a| a.id == k).expect("k seen");
    let kobolds: Vec<_> = (view.actors().iter())
        .filter(|a| a.creature == real.creature && a.id != kobold(&w, 10))
        .collect();
    assert_eq!(kobolds.len(), 3, "{kobolds:?}");
    for shown in &kobolds {
        assert_eq!(
            (shown.kind, shown.creature, shown.health, shown.faction),
            (real.kind, real.creature, real.health, real.faction)
        );
        assert!(shown.id == k || !w.state.actors.contains_key(&shown.id));
    }
    let shown: BTreeSet<Pos> = (kobolds.iter())
        .filter(|a| a.id != k)
        .map(|a| a.pos)
        .collect();
    assert_eq!(shown, cells);
    // Ids are unique, and still in ascending order.
    let ids: Vec<ActorId> = view.actors().iter().map(|a| a.id).collect();
    let mut sorted = ids.clone();
    sorted.sort();
    sorted.dedup();
    assert_eq!(ids, sorted);
}

#[test]
fn images_move_with_the_turns_and_are_the_same_however_asked() {
    let mut w = world();
    let mut seen = BTreeSet::new();
    for _ in 0..12 {
        let images = w.images();
        assert_eq!(
            images,
            w.images(),
            "no draw: the same each time it is asked"
        );
        let state = w.state.images(&w.content, w.state.current());
        assert_eq!(images, state);
        seen.insert(images.iter().map(|i| i.pos).collect::<Vec<_>>());
        w.apply(&Action::Wait);
    }
    assert!(seen.len() > 3, "they move from turn to turn: {seen:?}");
    // And nothing was drawn for them: the same walk elsewhere hashes alike.
    let (mut a, mut b) = (world(), world());
    run(&mut a, "wait*5");
    run(&mut b, "wait*5");
    assert_eq!(a.state_hash(), b.state_hash());
}

#[test]
fn one_outside_the_hall_has_none() {
    let mut w = world();
    let k = kobold(&w, 19);
    w.state.actors.get_mut(&k).expect("k").pos = Pos::new(12, 3);
    w.apply(&Action::Wait);
    assert!(w.images().is_empty() || w.images().iter().all(|i| i.of != k));
    let kobolds = (w.perception().actors().iter())
        .filter(|a| a.kind == ActorKind::Creature)
        .count();
    assert_eq!(kobolds, 2, "the two kobolds, no reflections");
}

#[test]
fn the_player_sees_their_own_reflection() {
    let mut w = world();
    put_player(&mut w, Pos::new(16, 3));
    let view = w.perception();
    let me: Vec<_> = (view.actors().iter())
        .filter(|a| a.kind == ActorKind::Player)
        .collect();
    assert_eq!(me.len(), 3, "{me:?}");
    assert!(said(
        &w,
        "Your reflection stares back at you from every side."
    ));
    // Creatures in view are the real ones only (a rest's disturbance reads them).
    let real: Vec<ActorId> = w.creatures_in_view();
    assert!(real.iter().all(|id| w.state.actors.contains_key(id)));
    assert_eq!(real.len(), 2);
}

/// Sets the clock's turn to the first one from now under which the player's level shows an image
/// where `fits` (where the images stand is a hash of the turn, `mirrors.rs`), and perceives it:
/// where that image is. No time passes in the game.
fn turn_to_an_image(w: &mut World, fits: impl Fn(&World, Pos) -> bool) -> Pos {
    let now = w.state.turn;
    for turn in now..now + 1000 {
        w.state.turn = turn;
        let found = (w.images().iter()).map(|i| i.pos).find(|&p| fits(w, p));
        if let Some(p) = found {
            w.perceive(&mut Vec::new());
            assert!(
                (w.perception().actors().iter())
                    .any(|a| a.pos == p && !w.state.actors.contains_key(&a.id)),
                "the image at {p:?} is seen"
            );
            return p;
        }
    }
    panic!("no turn shows an image where it was wanted");
}

#[test]
fn a_step_into_an_image_meets_only_glass() {
    let mut w = world();
    put_player(&mut w, Pos::new(18, 3));
    let me = w.player_pos();
    let image = turn_to_an_image(&mut w, |w, p| p.chebyshev(w.player_pos()) == 1);
    assert_eq!(w.player_pos(), me);
    let dir = Dir::ALL
        .into_iter()
        .find(|&d| me.step(d) == image)
        .expect("a direction");
    let before = w.time();
    w.apply(&Action::Move(dir));
    assert_eq!(w.player_pos(), me, "no step: the glass is in the way");
    assert!(said(&w, "Your blow meets only glass."));
    assert!(w.time() > before, "the blow's time");
}

#[test]
fn a_missile_aimed_at_an_image_flies_on_through_it() {
    let mut w = world();
    let content = w.content.clone();
    let dagger = w.content.object_id("dagger").expect("dagger");
    w.edit_player().inventory.push(Stack::one(dagger), &content);
    let letter = w.state.player().inventory.len() - 1;
    put_player(&mut w, Pos::new(16, 3));
    // An image a few cells off, with open floor beyond it on the dagger's line.
    let image = turn_to_an_image(&mut w, |w, p| {
        let me = w.player_pos();
        let far = p.chebyshev(me);
        let beyond = me.ray(p).nth(usize::try_from(far).unwrap_or(0));
        (2..=3).contains(&far)
            && beyond.is_some_and(|q| {
                in_hall(q) && w.state.actor_at(&w.state.current_level, q).is_none()
            })
    });
    assert!(w.reflected(w.state.player, image));
    let outs = run(&mut w, &format!("throw:{letter}:{},{}", image.x, image.y));
    let path: Vec<Pos> = (outs.iter().flat_map(|o| o.events.iter()))
        .find_map(|e| match e {
            Event::Missile { path, .. } => Some(path.clone()),
            _ => None,
        })
        .expect("the dagger flew");
    assert!(path.contains(&image), "{path:?}");
    assert_ne!(path.last(), Some(&image), "it flew on: {path:?}");
}

/// The player inside the hall at (16, 3): the world, the player, where they stand, their images
/// in the order the aim draws among them, and the kobolds outside (`j`) and inside (`k`).
fn aimed_at() -> (World, ActorId, Pos, Vec<Pos>, ActorId, ActorId) {
    let mut w = world();
    put_player(&mut w, Pos::new(16, 3));
    let (player, me) = (w.state.player, w.player_pos());
    let (j, k) = (kobold(&w, 10), kobold(&w, 19));
    assert!(!in_hall(w.state.actors[&j].pos) && in_hall(w.state.actors[&k].pos));
    let mine: Vec<Pos> = (w.images().iter())
        .filter(|i| i.of == player)
        .map(|i| i.pos)
        .collect();
    assert_eq!(mine.len(), 2);
    (w, player, me, mine, j, k)
}

/// Where the kobold outside aims at the player, the aim's draw (`mirrors/player`, its
/// `below(images + 1)`) rigged to `drawn`.
fn aim_from_outside(drawn: u32) -> (Pos, Pos, Vec<Pos>) {
    let (mut w, player, me, mine, j, _) = aimed_at();
    let of = mine.len() as u32 + 1;
    crate::test_support::rig(&mut w, "mirrors/player", |r| r.below(of) == drawn);
    (w.aim_at(j, player, me), me, mine)
}

#[test]
fn a_creature_outside_aims_at_the_player_on_the_first_share_of_its_draw() {
    let (aim, me, _) = aim_from_outside(0);
    assert_eq!(aim, me);
}

#[test]
fn a_creature_outside_aims_at_each_image_on_its_share_of_the_draw() {
    for (i, drawn) in [1, 2].into_iter().enumerate() {
        let (aim, _, mine) = aim_from_outside(drawn);
        assert_eq!(aim, mine[i], "drawn {drawn}");
    }
}

#[test]
fn a_creature_inside_the_hall_aims_at_the_player() {
    let (mut w, player, me, _, _, k) = aimed_at();
    // Whatever the draw would be: the first seed's draw that would pick an image.
    crate::test_support::rig(&mut w, "mirrors/player", |r| r.below(3) == 1);
    assert_eq!(w.aim_at(k, player, me), me);
}

#[test]
fn a_creature_aiming_at_a_creature_is_not_fooled() {
    let (mut w, _, _, _, j, k) = aimed_at();
    let at = w.state.actors[&k].pos;
    crate::test_support::rig(&mut w, "mirrors/player", |r| r.below(3) == 1);
    assert_eq!(w.aim_at(j, k, at), at);
}

#[test]
fn the_actors_dump_marks_images_and_the_view_shows_them() {
    let w = world();
    let rows = layer_rows(&w, Layer::Actors);
    let k = kobold(&w, 19);
    let row = (rows.iter())
        .find(|r| r.starts_with(&format!("{k} kobold")))
        .expect("k's row");
    assert!(row.contains("; images ("), "{row}");
    let view = layer_rows(&w, Layer::View);
    let kobolds: usize = view.iter().map(|r| r.matches('k').count()).sum();
    assert_eq!(
        kobolds,
        4,
        "both kobolds and k's two images:\n{}",
        view.join("\n")
    );
}

#[test]
fn resting_among_reflections_is_quiet() {
    let mut w = world();
    put_player(&mut w, Pos::new(16, 3));
    run(&mut w, "rest:10m");
    assert!(w.state.death.is_none());
}
