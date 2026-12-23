//! The invisible shed no light (`world/creatures/unseen.rs`): every
//! light an actor carries goes out while it is invisible, by status, by type, or by a unique it
//! wears, and comes back as the invisibility ends. One test per kind of source
//! (`light/cache.rs`): a type's light, the player's lantern (open and hooded), glowing gear,
//! Inner light, and a status's light (Lit, Burning, a fire cloak).

use crate::content::Trait;
use crate::geom::Pos;
use crate::test_support::{first_of, run, scene, status, wear};
use crate::world::*;

/// A dark room: the player (a lantern ready, unlit, normal eyes) at its west end, `c` the one
/// creature, far beyond any darkvision, and a torch `T` in the east end, out of the player's
/// lantern's reach.
const ROOM: &str = "\
##########################
#........................#
#.@..........c..........T#
#........................#
##########################
";

/// The room with `creature` (a built-in id) on `c`.
fn room(creature: &str) -> World {
    // It neither moves nor acts: light alone is under test.
    let mut w = (scene(ROOM).still())
        .level("ambient = [0, 0, 0, 0]")
        .legend('T', "light = \"torch\"")
        .legend('c', &format!("creature = \"{creature}\""))
        .start("vision = \"normal\"\nwield = [\"lantern\"]")
        .seed(7)
        .world();
    crate::test_support::ungrade(&mut w);
    w
}

fn afflict(w: &mut World, actor: ActorId, id: &str) {
    let status = status(w, id);
    w.afflict(actor, status, 1, None, &mut Vec::new());
    assert!(w.state.actors[&actor].effects.has(status), "{id} took");
}

fn cure(w: &mut World, actor: ActorId, id: &str) {
    let content = w.content.clone();
    let status = status(w, id);
    let me = w.state.actors.get_mut(&actor).expect("the actor");
    assert!(me.edit(&content).effects.remove(status), "{id} was on");
}

/// Whether a light source stands on `actor`'s cell (no other source in the room does).
fn sheds(w: &mut World, actor: ActorId) -> bool {
    let at = w.state.actors[&actor].pos;
    (w.lights.near(&w.state, &w.content, at, 0).iter()).any(|(s, _)| s.pos == at)
}

/// Whether the player sees `actor`'s cell or any cell beside it: in this dark room only by a
/// light there.
fn lit_about(w: &mut World, actor: ActorId) -> bool {
    let at = w.state.actors[&actor].pos;
    let view = w.computed_perception();
    std::iter::once(at)
        .chain(Dir::ALL.iter().map(|&d| at.step(d)))
        .any(|p| view.is_visible(p))
}

/// The creature sheds its light, not while invisible, and again once it is visible.
fn goes_out_and_back(w: &mut World, actor: ActorId) {
    assert!(sheds(w, actor), "visible, it sheds its light");
    assert!(lit_about(w, actor), "visible, its light shows its cell");
    afflict(w, actor, "invisible");
    assert!(!sheds(w, actor), "invisible, it sheds none");
    assert!(!lit_about(w, actor), "invisible, its cell is dark");
    cure(w, actor, "invisible");
    assert!(sheds(w, actor), "visible again, its light is back");
    assert!(
        lit_about(w, actor),
        "visible again, its light shows its cell"
    );
}

/// Gives the player talent `id`, as the table's level would.
fn grant(w: &mut World, id: &str) {
    w.player_takes(id, None);
}

/// The player's lit cells (`light_sources`' contributions) are only the torch's.
fn only_the_torch(w: &mut World) -> bool {
    w.perceive(&mut Vec::new());
    let torch = Pos::new(24, 2);
    (w.perception().light_sources().iter()).all(|s| s.pos() == Some(torch))
}

#[test]
fn a_creatures_own_light_goes_out_while_it_is_invisible() {
    let mut w = room("kobold");
    let kobold = first_of(&w, "kobold");
    goes_out_and_back(&mut w, kobold);
}

#[test]
fn glowing_gear_goes_dark_on_the_invisible() {
    let mut w = room("duergar_warrior");
    let duergar = first_of(&w, "duergar_warrior");
    let content = w.content().clone();
    let mut me = w.edit_actor(duergar).expect("it");
    me.inventory.set_equipment(Default::default(), &content);
    drop(me);
    let radiant = content.unique("radiant").expect("the Radiant");
    wear(&mut w, duergar, radiant.stack.clone());
    goes_out_and_back(&mut w, duergar);
}

#[test]
fn a_statuss_light_goes_out_while_invisible() {
    for lit in ["lit", "burning", "fire_cloaked"] {
        let mut w = room("duergar_warrior");
        let duergar = first_of(&w, "duergar_warrior");
        afflict(&mut w, duergar, lit);
        goes_out_and_back(&mut w, duergar);
    }
}

#[test]
fn the_innately_invisible_shed_no_light_of_a_status() {
    let mut w = room("invisible_stalker");
    let stalker = first_of(&w, "invisible_stalker");
    assert!(w.state.actors[&stalker].is(Trait::Invisible));
    afflict(&mut w, stalker, "lit");
    assert!(!sheds(&mut w, stalker), "Lit, and still dark");
    assert!(!lit_about(&mut w, stalker));
}

#[test]
fn the_invisible_players_lantern_is_dark_open_or_hooded_until_the_status_ends() {
    let mut w = room("rat");
    let me = w.player_id();
    run(&mut w, "use_tool");
    assert!(sheds(&mut w, me), "lit");
    assert!(!only_the_torch(&mut w), "the lantern lights the room");
    run(&mut w, "afflict:invisible");
    assert!(!sheds(&mut w, me), "invisible, the lantern is dark");
    assert!(only_the_torch(&mut w), "the player sees by the torch alone");
    let beside = w.player_pos().step(Dir::E);
    let view = w.computed_perception();
    assert!(!view.is_visible(beside), "not even the cell beside them");
    // Hooded, the same.
    run(&mut w, "use_tool");
    assert!(!sheds(&mut w, me), "hooded and invisible");
    run(&mut w, "use_tool use_tool");
    assert!(only_the_torch(&mut w), "dark while it lasts");
    cure(&mut w, me, "invisible");
    assert!(sheds(&mut w, me), "visible again, lit again");
    assert!(
        !only_the_torch(&mut w),
        "the lantern's light is back in the snapshot"
    );
}

#[test]
fn inner_light_goes_out_on_the_invisible_player() {
    let mut w = room("rat");
    let me = w.player_id();
    grant(&mut w, "inner_light");
    assert!(sheds(&mut w, me), "it shines");
    afflict(&mut w, me, "invisible");
    assert!(!sheds(&mut w, me), "out while invisible");
    assert!(only_the_torch(&mut w), "no light of theirs in the snapshot");
    cure(&mut w, me, "invisible");
    assert!(sheds(&mut w, me), "back");
}
