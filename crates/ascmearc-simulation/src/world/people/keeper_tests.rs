//! Who keeps a shop is no one's prey (`keeper.rs`): it keeps pace with the player's level, holds
//! its ground, serves no one, and stays in its town.

use crate::burden::Burden;
use crate::chunk::CHUNK;
use crate::content::{ActionKind, Content, CreatureId, Trait};
use crate::geom::{Dir, Pos};
use crate::test_support::{builtin, learn, refuses, run, shop};
use crate::world::test_actors::{creature_at, level_to};
use crate::world::test_casters::wizard_in;
use crate::world::test_walk::{anchor, cell, walk};
use crate::world::*;
use std::collections::BTreeSet;

/// What a fight with actor `id` is made of: hit points, Defence, and the blow.
fn might(w: &World, id: ActorId) -> (i32, i32, i32, i32) {
    let actor = &w.state.actors[&id];
    let blow = actor.melee(w.content());
    let defence = actor.defence(w.content(), Burden::Unburdened, None);
    (actor.max_hp(), defence.total(), blow.to_hit, blow.bonus)
}

fn keeper(w: &World) -> ActorId {
    w.state.current().shops[0].keeper
}

#[test]
fn a_keeper_met_long_ago_stands_as_one_met_now() {
    let mut w = shop().world();
    let old = keeper(&w);
    let before = might(&w, old);
    level_to(&mut w, 30);
    let grown = might(&w, old);
    assert!(
        grown.0 > before.0 && grown.1 > before.1 && grown.2 > before.2 && grown.3 > before.3,
        "{before:?} to {grown:?}"
    );
    assert_eq!(w.state.actors[&old].hp, grown.0, "unhurt, it still is");
    // One made only now is as strong, and as strong after a level lost, which weakens no one.
    let new = creature_at(&mut w, "shopkeeper", Pos::new(5, 2), Vec::new());
    assert_eq!(might(&w, new).0, grown.0);
    assert!(w.lose_level());
    let later = creature_at(&mut w, "shopkeeper", Pos::new(4, 1), Vec::new());
    assert_eq!(might(&w, later).0, grown.0);
    assert_eq!(might(&w, old), grown);
}

/// Every creature type that keeps a shop anywhere: the shared one, each branch's, each level's.
fn keepers(content: &Content) -> BTreeSet<CreatureId> {
    let placed = (content.levels()).flat_map(|level| {
        let at_post = |p: Pos| level.shops.iter().any(|s| s.post == p);
        (level.creatures.iter()).filter_map(move |c| at_post(c.pos).then_some(c.creature))
    });
    (content.dungeons())
        .flat_map(|d| (1..=d.depth).filter_map(|depth| d.shop_odds(depth)))
        .map(|s| s.keeper)
        .chain([content.shops().keeper.creature])
        .chain(placed)
        .collect()
}

#[test]
fn whoever_keeps_a_shop_is_a_shopkeeper_no_status_holds_or_turns() {
    let content = builtin();
    let all = keepers(&content);
    assert!(all.len() > 1, "{all:?}");
    for id in all {
        let def = content.creature(id);
        assert!(content.kind_has(id, Trait::Shopkeeper), "{}", def.id);
        for s in content.status_defs() {
            let stops = s.sleeps || s.flees || s.flat_footed || s.form.is_some() || s.cost >= 200;
            if stops || s.blocks.contains(&ActionKind::Step) {
                let status = content.status_id(&s.id).expect("it");
                assert!(def.immune.contains(&status), "{}: {}", def.id, s.id);
            }
        }
    }
}

#[test]
fn a_keeper_is_neither_driven_nor_sent_away_nor_charmed() {
    let mut w = wizard_in(shop(), 3);
    let id = keeper(&w);
    let at = w.state.actors[&id].pos;
    learn(&mut w, "beguile");
    w.edit_player().mana_base = 400;
    w.player_mut().mana = 400;
    run(&mut w, "wait");
    let mut events = Vec::new();
    assert_eq!(w.drive_back(id, Dir::E, &mut events), None);
    assert!(w.held_fast(id));
    assert!(!w.teleport_away(id, &mut events), "anchored");
    assert_eq!(w.state.actors[&id].pos, at);
    let outraged = w.content.factions().struck().expect("the outraged");
    let content = w.content.clone();
    let actor = w.state.actors.get_mut(&id).expect("the keeper");
    actor.turn_on_player(&content, outraged);
    w.perceive(&mut Vec::new());
    refuses(
        &mut w,
        format!("use:beguile:{},{}", at.x, at.y),
        "Orvald is no one's fool.",
    );
}

#[test]
fn a_keeper_never_leaves_its_place_on_the_walk() {
    let mut w = walk();
    let here = anchor(&w);
    let inside = (0..CHUNK)
        .map(|dy| cell(here, CHUNK - 1, dy))
        .find(|&p| w.lands_on(p) && w.lands_on(p.step(Dir::W)))
        .expect("open ground at the square's edge");
    run(
        &mut w,
        &format!(
            "summon:shopkeeper@{},{} summon:wolf@{},{}",
            inside.x,
            inside.y,
            inside.x - 1,
            inside.y
        ),
    );
    let level = *w.state.current().id();
    let at = |w: &World, p: Pos| w.state.actor_at(&level, p).expect("someone").id;
    let (keeper, wolf) = (at(&w, inside), at(&w, inside.step(Dir::W)));
    let beyond = inside.step(Dir::E);
    assert!(w.shuns(keeper)(beyond) && !w.shuns(keeper)(inside.step(Dir::W)));
    assert!(!w.shuns(wolf)(beyond));
}
