//! Smoulder's Zone power (`shot_zone.rs`): every bolt it shoots, hit or miss, leaves the
//! Fume's smoke (radius 1, 8 turns) where it stops; a plain crossbow's bolt and a throw leave
//! none; the smoke blinds the shooter as well; and it fades.

use crate::action::Action;
use crate::content::ZoneKind;
use crate::geom::Pos;
use crate::object::Stack;
use crate::test_support::{Rolled, actor_at, outfit, refused_files, rig_blow, run, scene};
use crate::world::*;

// The player and an open hall east, lit; a kobold far off east on the row below.
fn world() -> World {
    let range = scene(
        "
################
#..............#
#@.............#
#..............#
#.............k#
################",
    );
    let range = range
        .level("ambient = [200, 200, 200, 0]")
        .start("vision = \"normal\"");
    range.legend('k', "creature = \"kobold\"").seed(1).world()
}

/// The player readies `launcher` and twenty bolts.
fn arm(w: &mut World, launcher: Stack) {
    let content = w.content().clone();
    let bolts = Stack::new(content.object_id("bolt").expect("bolts"), 20);
    let player = w.state.player;
    outfit(w, player, [launcher, bolts]);
}

fn smoulder(w: &World) -> Stack {
    w.content()
        .unique("smoulder")
        .expect("Smoulder")
        .stack
        .clone()
}

fn smoke(w: &World) -> Vec<(ZoneKind, Vec<Pos>)> {
    (w.zones().iter())
        .map(|z| (z.kind(), z.cells().collect()))
        .collect()
}

/// The cells within 1 of `c`, in position order.
fn around(c: Pos) -> Vec<Pos> {
    let mut cells: Vec<Pos> = (-1..=1)
        .flat_map(|dy| (-1..=1).map(move |dx| Pos::new(c.x + dx, c.y + dy)))
        .collect();
    cells.sort();
    cells
}

/// A bolt at an empty cell leaves smoke around where it fell, which hides what lies beyond it
/// from the shooter too, and is gone after its 8 turns.
#[test]
fn a_bolt_that_falls_leaves_smoke_that_blinds_and_fades() {
    let mut w = world();
    let stack = smoulder(&w);
    arm(&mut w, stack);
    let beyond = Pos::new(8, 2);
    assert!(w.perception().is_visible(beyond));
    let at = Pos::new(4, 2);
    w.apply(&Action::Fire(at));
    assert_eq!(smoke(&w), [(ZoneKind::Smoke, around(at))]);
    assert!(
        !w.perception().is_visible(beyond),
        "smoke is smoke: the shooter sees through it no more than anyone"
    );
    run(&mut w, "wait*5");
    assert_eq!(smoke(&w).len(), 1, "still there");
    run(&mut w, "wait*4");
    assert!(smoke(&w).is_empty(), "gone after 8 turns");
}

/// A bolt at a creature in a corner leaves smoke where it stopped, hit or miss: on the
/// creature's cell (a miss flies on into the wall behind it), the floor around it (never a wall).
/// The player sees none of what the bolt did there (the smoke hides it).
#[test]
fn a_bolt_at_a_creature_leaves_smoke_where_it_stops() {
    let corner = [(13, 3), (13, 4), (14, 3), (14, 4)].map(|(x, y)| Pos::new(x, y));
    for rolled in [Rolled::Hit, Rolled::Miss] {
        let mut w = world();
        let stack = smoulder(&w);
        arm(&mut w, stack);
        let (player, kobold) = (w.state.player, actor_at(&w, 14, 4));
        w.state.actors.get_mut(&kobold).expect("the kobold").hp = 1000;
        rig_blow(&mut w, (player, kobold), rolled);
        let at = w.state.actors[&kobold].pos;
        w.apply(&Action::Fire(at));
        let hurt = w.state.actors[&kobold].hp < 1000;
        assert_eq!(hurt, rolled == Rolled::Hit);
        let smoke = smoke(&w);
        assert_eq!(smoke, [(ZoneKind::Smoke, corner.to_vec())], "{rolled:?}");
        assert!(!w.perception().is_visible(at), "{rolled:?}");
    }
}

/// A plain heavy crossbow's bolt leaves nothing, nor does a throw while Smoulder is readied.
#[test]
fn only_its_shots_smoke() {
    let mut w = world();
    let content = w.content().clone();
    let plain = Stack::one(content.object_id("heavy_crossbow").expect("crossbow"));
    arm(&mut w, plain);
    w.apply(&Action::Fire(Pos::new(6, 2)));
    assert!(smoke(&w).is_empty());

    let mut w = world();
    let stack = smoulder(&w);
    arm(&mut w, stack);
    let dagger = Stack::one(content.object_id("dagger").expect("dagger"));
    w.edit_player().inventory.push(dagger, &content);
    let item = w.state.player().inventory.len() - 1;
    w.apply(&Action::Throw {
        item,
        at: Pos::new(6, 2),
    });
    assert!(smoke(&w).is_empty(), "a throw is no shot");
}

#[test]
fn a_zone_power_out_of_place_is_refused() {
    let bad = |object: &str, power: &str| {
        format!(
            "[[unique]]\nid = \"zz_bad\"\nname = \"Bad\"\nlevel = 20\n{object}\n\
             power = {{ {power}, phrase = \"x\" }}\n"
        )
    };
    let boots = "object = \"leather_boots\"\naffixes = [\"nimble=1\"]";
    let bow = "object = \"heavy_crossbow\"\naffixes = [\"keen=1\"]";
    let rows = [
        (
            boots,
            "zone = \"smoke\", radius = 1, turns = 8",
            "missile weapon",
        ),
        (bow, "zone = \"fire\", radius = 1, turns = 8", "no harm"),
        (bow, "zone = \"smoke\", radius = 1", "`turns`"),
    ];
    let path = "data/uniques/zz_bad.toml";
    refused_files(&rows.map(|(object, power, why)| (path, bad(object, power), why)));
}
