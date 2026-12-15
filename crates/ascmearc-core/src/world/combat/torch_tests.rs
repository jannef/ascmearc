//! A creature's torch as it dies (`torch.rs`): it falls burning on its cell or one beside it,
//! burns out after its time, and lights less on the floor than carried.

use crate::content::{ContentFiles, ObjectId};
use crate::test_support::run;
use crate::world::combat::fight::Harm;
use crate::world::*;
use std::sync::LazyLock;

/// A dark hall: the player at the west end, a kobold with its torch in the middle.
const LEVEL: &str = r##"name = "Torch hall"
ambient = [0, 0, 0, 0]
map = '''
###########
#@...k....#
#.........#
###########
'''
[legend]
"." = "floor"
"#" = "wall"
"@" = { terrain = "floor", spawn = "player" }
"k" = { terrain = "floor", creature = "kobold" }
"##;

static CONTENT: LazyLock<Arc<Content>> = LazyLock::new(|| {
    let mut files = ContentFiles::builtin();
    files.insert("levels/torch_hall.toml", LEVEL);
    files.insert(
        "scenarios/torch_hall.toml",
        "name = \"torch hall\"\nstart_level = \"torch_hall\"\n",
    );
    Arc::new(Content::load(&files).expect("fixture content is valid"))
});

fn world() -> World {
    World::new(CONTENT.clone(), "torch_hall", None).expect("world")
}

/// The kobold, and where it stands.
fn kobold(w: &World) -> (ActorId, Pos) {
    let kind = w.content().creature_id("kobold").expect("a kobold");
    (w.state.actors.values())
        .find(|a| a.creature == kind)
        .map(|a| (a.id, a.pos))
        .expect("the kobold")
}

/// The object a kobold's torch falls as.
fn torch(w: &World) -> ObjectId {
    let kind = w.content().creature_id("kobold").expect("a kobold");
    w.content()
        .creature(kind)
        .gear
        .torch
        .expect("a kobold's torch")
}

/// The player kills the kobold outright; where it stood.
fn kill(w: &mut World) -> Pos {
    let (id, at) = kobold(w);
    let player = w.state.player;
    assert!(w.hurt(id, 100_000, Harm::Actor(player), &mut Vec::new()));
    at
}

/// The one fire burning on the level, and where.
fn fire(w: &World) -> Option<(Pos, Fire)> {
    (w.state.current().fires.iter().next()).map(|(p, f)| (*p, *f))
}

#[test]
fn a_kobold_drops_its_torch_burning_on_or_beside_its_cell() {
    let mut w = world();
    let at = kill(&mut w);
    let (p, _) = fire(&w).expect("its torch burns");
    assert!(p.chebyshev(at) <= 1, "{p:?} beside {at:?}");
    let pile = w.state.current().objects_at(p);
    assert!(pile.iter().any(|s| s.object == torch(&w)), "{pile:?}");
}

#[test]
fn a_fallen_torch_burns_its_time_then_is_gone() {
    let mut w = world();
    let died = w.time();
    kill(&mut w);
    let (p, f) = fire(&w).expect("its torch burns");
    let lasts = w.content().object(torch(&w)).burning.expect("burns").lasts;
    assert_eq!(f.until, died + lasts);
    while w.time() < f.until {
        assert!(fire(&w).is_some(), "still burning at {:?}", w.time());
        run(&mut w, "wait");
    }
    assert!(fire(&w).is_none());
    let pile = w.state.current().objects_at(p);
    assert!(pile.iter().all(|s| s.object != torch(&w)), "{pile:?}");
}

#[test]
fn a_fallen_torch_lights_less_than_a_carried_one() {
    let mut w = world();
    let (_, at) = kobold(&w);
    let carried = (w.perception().light(at)).expect("lit").brightness();
    kill(&mut w);
    run(&mut w, "wait");
    let (p, _) = fire(&w).expect("its torch burns");
    let fallen = (w.perception().light(p)).expect("lit").brightness();
    assert!(0 < fallen && fallen < carried, "{fallen} < {carried}");
}
