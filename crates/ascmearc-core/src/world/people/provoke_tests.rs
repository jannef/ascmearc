//! The player's attack on someone, by whatever means (`world/people/provoke.rs`): one of a
//! town's folk turns the town, an ally leaves the player's side, any other creature not hostile
//! turns on the player alone, and a hostile one changes nothing.

use crate::content::{FactionId, Stance};
use crate::test_support::{Rolled, alone, rig_blow, run, said, stand_at};
use crate::world::classes::class_active_tests::world;
use crate::world::magic::caster_tests::{learn, quiet, world_with};
use crate::world::skills::intimidate_tests::foe_at;
use crate::world::*;

/// Whether actor `id` is hostile to the player.
fn hostile(w: &World, id: ActorId) -> bool {
    w.stance(w.state.player, id) == Stance::Hostile
}

/// The first way, in compass order, with `n` open cells in a row from the player, nobody in
/// them.
fn open_way(w: &World, n: i32) -> Dir {
    let here = w.player_pos();
    let level = w.state.current();
    (Dir::ALL.into_iter())
        .find(|&d| {
            let mut p = here;
            (0..n).all(|_| {
                p = p.step(d);
                level.is_walkable(w.content(), p) && w.state.actor_at(&level.record.id, p).is_none()
            })
        })
        .expect("an open way from the player")
}

/// Cēaptūn's folk's faction (its town's `faction`).
fn townsfolk(w: &World) -> FactionId {
    w.content.factions().id("ceaptun").expect("ceaptun")
}

/// The player at Cēaptūn, standing beside one of its plain folk (no npc, no shop), seen; that
/// one, and the way to it.
fn beside_a_villager() -> (World, ActorId, Dir) {
    let mut w = World::new(Arc::new(quiet()), "ceaptun", None).expect("Cēaptūn");
    let faction = townsfolk(&w);
    let level = w.state.current().record.id.clone();
    let player = w.state.player;
    let shopkeepers: Vec<ActorId> = (w.state.current().shops.iter()).map(|s| s.keeper).collect();
    let folk: Vec<(ActorId, Pos)> = (w.state.actors.on_level(&level))
        .filter(|a| a.id != player && a.npc.is_none() && !shopkeepers.contains(&a.id))
        .filter(|a| a.faction(&w.content) == Some(faction))
        .map(|a| (a.id, a.pos))
        .collect();
    let (villager, dir) = (folk.into_iter())
        .find_map(|(id, at)| {
            let stand = (Dir::ALL.into_iter()).find(|&d| {
                let p = at.step(d);
                w.state.current().is_walkable(w.content(), p)
                    && w.state.actor_at(&level, p).is_none()
            })?;
            Some((id, stand))
        })
        .expect("one of the town's folk with room beside it");
    let at = w.state.actors[&villager].pos;
    stand_at(&mut w, at.step(dir));
    w.perceive(&mut Vec::new());
    assert!(!hostile(&w, villager));
    (w, villager, dir.opposite())
}

#[test]
fn an_arrow_at_a_deer_makes_it_hostile() {
    let mut w = world("ranger");
    alone(&mut w);
    let bow = w.content().object_id("short_bow").expect("bow");
    let arrow = w.content().object_id("arrow").expect("arrow");
    w.player_mut().inventory = vec![Stack::one(bow), Stack::new(arrow, 5)];
    run(&mut w, "equip:missile_weapon:a equip:missiles:b");
    let dir = open_way(&w, 3);
    let at = w.player_pos().step(dir).step(dir).step(dir);
    let deer = foe_at(&mut w, "deer", at, 10);
    w.perceive(&mut Vec::new());
    assert!(!hostile(&w, deer));
    run(&mut w, &format!("fire:{},{}", at.x, at.y));
    assert!(hostile(&w, deer));
}

#[test]
fn a_kick_at_a_villager_turns_the_town() {
    let (mut w, _, dir) = beside_a_villager();
    run(&mut w, &format!("kick:{dir}"));
    assert!(w.state.progress.turned_factions.contains(&townsfolk(&w)));
    assert!(
        said(&w)
            .iter()
            .any(|l| l == "Cēaptūn will not forgive this.")
    );
}

#[test]
fn a_kill_still_turns_the_town() {
    let (mut w, villager, dir) = beside_a_villager();
    w.state.actors.get_mut(&villager).expect("the villager").hp = 1;
    let player = w.state.player;
    rig_blow(&mut w, (player, villager), Rolled::Critical);
    run(&mut w, &format!("kick:{dir}"));
    assert!(!w.state.actors.contains_key(&villager), "killed");
    assert!(w.state.progress.turned_factions.contains(&townsfolk(&w)));
}

#[test]
fn a_spell_on_an_ally_drops_it_from_the_players_side() {
    let mut w = world_with(Arc::new(quiet()), "wizard");
    learn(&mut w, "arcane_bolt");
    alone(&mut w);
    run(&mut w, "ally:panther");
    let ally = (w.state.actors.values())
        .find(|a| a.ally.is_some())
        .map(|a| a.id)
        .expect("an ally");
    w.state.actors.get_mut(&ally).expect("the ally").hp = 10_000;
    w.perceive(&mut Vec::new());
    let at = w.state.actors[&ally].pos;
    w.apply(&Action::Cast("arcane_bolt".into(), Some(at)));
    assert!(w.state.actors[&ally].ally.is_none(), "no one's ally");
    assert!(hostile(&w, ally));
}

#[test]
fn a_hostile_creature_struck_changes_nothing() {
    let mut w = world("warrior");
    alone(&mut w);
    let dir = open_way(&w, 1);
    let at = w.player_pos().step(dir);
    let kobold = foe_at(&mut w, "kobold", at, 10);
    w.perceive(&mut Vec::new());
    assert!(hostile(&w, kobold));
    run(&mut w, &format!("kick:{dir}"));
    let actor = &w.state.actors[&kobold];
    assert_eq!(actor.faction_override, None);
    assert!(w.state.progress.turned_factions.is_empty());
}

#[test]
fn a_struck_summons_still_fades_at_its_time() {
    let mut w = world("warrior");
    alone(&mut w);
    run(&mut w, "ally:wolf:1:1m");
    let wolf = (w.state.actors.values())
        .find(|a| a.ally.is_some())
        .map(|a| a.id)
        .expect("the wolf");
    let until = (w.state.actors[&wolf].ally.as_ref())
        .and_then(|a| a.until)
        .expect("its time");
    w.state.actors.get_mut(&wolf).expect("the wolf").hp = 10_000;
    let at = w.state.actors[&wolf].pos;
    let dir = Dir::toward(w.player_pos(), at).expect("beside");
    run(&mut w, &format!("kick:{dir}"));
    assert!(hostile(&w, wolf));
    w.state.time = until;
    run(&mut w, "wait");
    assert!(!w.state.actors.contains_key(&wolf), "gone at its time");
}
