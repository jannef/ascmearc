//! The invisible shed no light (`world/creatures/unseen.rs`; docs/design/stealth.md §7.1): every
//! light an actor carries goes out while it is invisible, by status, by type, or by a unique it
//! wears, and comes back as the invisibility ends. One test per kind of source
//! (`light/cache.rs`): a type's light, the player's lantern (open and hooded), glowing gear, Holy
//! radiance, Inner light, and a status's light (Lit, Burning, a fire cloak).

use crate::content::{Content, ContentFiles};
use crate::geom::Pos;
use crate::perception::Perception;
use crate::test_support::run;
use crate::world::*;
use std::sync::Arc;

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
    let level = format!(
        "name = \"Dark\"\nambient = [0, 0, 0, 0]\nmap = '''\n{ROOM}'''\n\
         [legend]\n\"@\" = {{ terrain = \"floor\", spawn = \"player\" }}\n\
         \"T\" = {{ terrain = \"floor\", light = \"torch\" }}\n\
         \"c\" = {{ terrain = \"floor\", creature = \"{creature}\" }}\n"
    );
    let mut files = ContentFiles::builtin();
    files.insert("levels/dark_room.toml", &level);
    files.insert(
        "scenarios/dark_room.toml",
        "name = \"Dark\"\nstart_level = \"dark_room\"\nseed = 7\nhp = 1000\nvision = \"normal\"\n\
         wield = [\"lantern\"]\n",
    );
    let content = Arc::new(Content::load(&files).expect("the fixture content loads"));
    let mut w = World::new(content, "dark_room", Some(7)).expect("world");
    crate::test_support::ungrade(&mut w);
    let id = creature_id(&w);
    // It neither moves nor acts: light alone is under test.
    w.state.actors.get_mut(&id).expect("the creature").energy = i64::MIN / 2;
    w
}

fn creature_id(w: &World) -> ActorId {
    let found: Vec<ActorId> = (w.state.actors.values())
        .filter(|a| a.kind == ActorKind::Creature)
        .map(|a| a.id)
        .collect();
    assert_eq!(found.len(), 1, "one creature");
    found[0]
}

fn status(w: &World, id: &str) -> StatusId {
    w.content().status_id(id).expect(id)
}

fn afflict(w: &mut World, actor: ActorId, id: &str) {
    let status = status(w, id);
    w.afflict(actor, status, 1, None, &mut Vec::new());
    assert!(w.state.actors[&actor].effects.has(status), "{id} took");
}

fn cure(w: &mut World, actor: ActorId, id: &str) {
    let status = status(w, id);
    let me = w.state.actors.get_mut(&actor).expect("the actor");
    assert!(me.effects.remove(status), "{id} was on");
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
    let view = Perception::compute(&w.state, &w.content, &mut w.lights);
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
    let me = w.player_mut();
    let mut talents: Vec<crate::talent::Taken> = me.talents.iter().cloned().collect();
    talents.push(crate::talent::Taken {
        id: id.into(),
        choice: None,
    });
    me.talents =
        serde_json::from_value(serde_json::to_value(&talents).expect("json")).expect("talents");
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
    let kobold = creature_id(&w);
    goes_out_and_back(&mut w, kobold);
}

#[test]
fn glowing_gear_goes_dark_on_the_invisible() {
    let mut w = room("duergar_warrior");
    let duergar = creature_id(&w);
    let content = w.content().clone();
    let stack = content
        .unique("radiant")
        .expect("the Radiant")
        .stack
        .clone();
    let me = w.state.actors.get_mut(&duergar).expect("the duergar");
    me.inventory.push(stack);
    let item = me.inventory.len() - 1;
    let slot = content.slot_id("main_hand").expect("slot");
    let taken = crate::equipment::slots_taken(&content, me.inventory[item].object, slot);
    me.equipment.put(&taken, item);
    assert!(me.mods(&content).light.is_some(), "it glows");
    goes_out_and_back(&mut w, duergar);
}

#[test]
fn a_statuss_light_goes_out_while_invisible() {
    for lit in ["lit", "burning", "fire_cloaked"] {
        let mut w = room("duergar_warrior");
        let duergar = creature_id(&w);
        afflict(&mut w, duergar, lit);
        goes_out_and_back(&mut w, duergar);
    }
}

#[test]
fn the_innately_invisible_shed_no_light_of_a_status() {
    let mut w = room("invisible_stalker");
    let stalker = creature_id(&w);
    assert!(w.state.actors[&stalker].invisible(w.content()));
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
    let view = Perception::compute(&w.state, &w.content, &mut w.lights);
    assert!(!view.is_visible(beside), "not even the cell beside them");
    // Hooded, the same.
    run(&mut w, "use_tool");
    assert!(!sheds(&mut w, me), "hooded and invisible");
    run(&mut w, "use_tool use_tool");
    // The light comes back the turn the status ends.
    let invisible = status(&w, "invisible");
    let mut turns = 0;
    while w.state.player().effects.has(invisible) {
        assert!(only_the_torch(&mut w), "dark while it lasts");
        run(&mut w, "wait");
        turns += 1;
        assert!(turns < 100, "it ends");
    }
    assert!(sheds(&mut w, me), "visible again, lit again");
    assert!(
        !only_the_torch(&mut w),
        "the lantern's light is back in the snapshot"
    );
}

#[test]
fn holy_radiance_and_inner_light_go_out_on_the_invisible_player() {
    for talent in ["holy_radiance", "inner_light"] {
        let mut w = room("rat");
        let me = w.player_id();
        grant(&mut w, talent);
        if talent == "holy_radiance" {
            afflict(&mut w, me, "radiant");
        }
        assert!(sheds(&mut w, me), "{talent}: it shines");
        afflict(&mut w, me, "invisible");
        assert!(!sheds(&mut w, me), "{talent}: out while invisible");
        assert!(
            only_the_torch(&mut w),
            "{talent}: no light of theirs in the snapshot"
        );
        cure(&mut w, me, "invisible");
        assert!(sheds(&mut w, me), "{talent}: back");
    }
}
