//! The gates (docs/dev/creatures.md):
//! a gate row of the miscast table puts its gate beside the caster, and the gate, rooted and of
//! the `gates` faction (friendly to every monster, hostile to the player's side), lets its
//! fiends through on its cooldown at no cost, `loosed`, to its `most`; no creature but the
//! player's side picks it for a target, and a blast hurts it as anything.

use crate::content::{Stance, Trait};
use crate::test_support::{Noticed, kobold_at, showcase_caster, spawn_at};
use crate::world::magic::cast::Cast;
use crate::world::magic::miscast_tests::content;
use crate::world::*;

/// A wizard who cannot die of what follows casts Spark at a kobold two cells east, and the
/// table's one row opens `gate`; the world, the kobold, and the gate.
fn opened(gate: &str) -> (World, ActorId, ActorId) {
    let mut w = showcase_caster(content(78, Some(gate)), "wizard");
    let spark = w.content.spell_id("spark").expect("spark");
    w.player_mut()
        .spells
        .insert(spark, crate::skills::Trained::at(10));
    w.edit_player().hp_base = 100_000;
    let max = w.state.player().max_hp();
    w.player_mut().hp = max;
    w.player_mut().mana = 40;
    let k = kobold_at(&mut w, (2, 0), 100_000);
    *w.perception = w.computed_perception();
    let here = w.player_pos();
    w.apply(&Action::Cast(
        "spark".into(),
        Some(Pos::new(here.x + 2, here.y)),
    ));
    let kind = w.content.creature_id(gate).expect("the gate's type");
    let g = (w.state.actors.values())
        .find(|a| a.creature == kind)
        .expect("the gate opened")
        .id;
    (w, k, g)
}

#[test]
fn a_gate_row_opens_its_gate_beside_the_caster_hostile_to_the_caster_alone() {
    let (w, k, g) = opened("rift");
    let gate = &w.state.actors[&g];
    assert!(gate.pos.chebyshev(w.player_pos()) <= 1, "beside the caster");
    let content = w.content();
    assert!(gate.is(Trait::Rooted));
    let gates = content.factions().id("gates").expect("the gates");
    assert_eq!(gate.faction(content), Some(gates));
    let player = w.state.player();
    let kobold = &w.state.actors[&k];
    assert_eq!(
        stance_between(&w.state, content, player, gate),
        Stance::Hostile
    );
    assert_eq!(
        stance_between(&w.state, content, kobold, gate),
        Stance::Neutral
    );
}

/// A free cell beside actor `of`.
fn beside(w: &World, of: ActorId) -> Pos {
    let (level, at) = (&w.state.current_level, w.state.actors[&of].pos);
    (w.free_cell_within(level, at, 1, |_| true)).expect("a free cell beside it")
}

/// A loosed dretch beside the gate `g`.
fn dretch(w: &mut World, g: ActorId) -> ActorId {
    let at = beside(w, g);
    let fiend = spawn_at(w, "dretch", at, 100_000, Noticed::ByPlayer);
    let loosed = w.content().factions().id("loosed");
    (w.state.actors.get_mut(&fiend).expect("the fiend"))
        .rare_mut()
        .faction_override = loosed;
    fiend
}

#[test]
fn a_monsters_blast_hurts_a_gate_in_it() {
    let (mut w, k, g) = opened("rift");
    let content = w.content().clone();
    // The rift shrugs off fire, so the blast is acid: a kobold's Acid splash at the player, the
    // gate beside them.
    let splash = content.spell_id("acid_splash").expect("acid splash");
    w.state.actors.get_mut(&g).expect("the gate").hp = 100_000;
    let kobold = &w.state.actors[&k];
    let cast = Cast::by_creature(kobold, &content, (splash, content.spell(splash)));
    w.spell_goes_off(&cast, (kobold.pos, w.player_pos()), &mut Vec::new());
    assert!(w.state.actors[&g].hp < 100_000);
}

/// The rift opened: on the turn it does, it lets its first fiends through.
fn let_through() -> (World, ActorId, ActorId) {
    let (w, k, g) = opened("rift");
    assert!(!called(&w, g).is_empty(), "something came through");
    (w, k, g)
}

/// Those gate `g` let through.
fn called(w: &World, g: ActorId) -> Vec<&Actor> {
    (w.state.actors.values())
        .filter(|a| a.rare().summoner == Some(g))
        .collect()
}

#[test]
fn a_gate_at_its_most_lets_no_more_through() {
    let (mut w, _, g) = opened("rift");
    let content = w.content().clone();
    let summon =
        (content.creature(w.state.actors[&g].creature).summon.clone()).expect("a summoning");
    while w.live_summons(g) < usize::from(summon.most) {
        let fiend = dretch(&mut w, g);
        (w.state.actors.get_mut(&fiend).expect("the fiend"))
            .rare_mut()
            .summoner = Some(g);
    }
    // Its cooldown over: only its `most` holds it back.
    (w.edit_actor(g).expect("the gate").effects).remove(summon.status);
    w.apply(&Action::Wait);
    assert_eq!(w.live_summons(g), usize::from(summon.most));
}

#[test]
fn a_gate_never_moves() {
    let (mut w, _, g) = opened("rift");
    let at = w.state.actors[&g].pos;
    for _ in 0..10 {
        w.apply(&Action::Wait);
    }
    assert_eq!(w.state.actors[&g].pos, at);
}

#[test]
fn letting_fiends_through_costs_the_gate_nothing() {
    let (mut w, _, g) = let_through();
    let gate = &w.state.actors[&g];
    let status = (w.content().creature(gate.creature).summon.as_ref()).map(|s| s.status);
    let before = w.live_summons(g);
    // Its cooldown over, it lets more through, with not a point to spend.
    let mut gate = w.edit_actor(g).expect("the gate");
    gate.effects.remove(status.expect("a summoning"));
    drop(gate);
    w.state.actors.get_mut(&g).expect("the gate").mana = 0;
    w.apply(&Action::Wait);
    assert!(w.live_summons(g) > before, "it let more through");
}

#[test]
fn a_rift_lets_through_its_pool() {
    let (w, _, g) = let_through();
    let rift = w.content().creature(w.state.actors[&g].creature);
    let summon = rift.summon.as_ref().expect("a rift summons");
    let pool = summon.pool(w.content(), rift, Some(w.campaign()));
    for fiend in called(&w, g) {
        assert!(pool.contains(&fiend.creature));
    }
}

#[test]
fn what_a_gate_lets_through_comes_loosed() {
    let (w, _, g) = let_through();
    let loosed = w.content().factions().id("loosed").expect("the loosed");
    for fiend in called(&w, g) {
        assert_eq!(fiend.faction(w.content()), Some(loosed));
    }
}

#[test]
fn what_a_gate_lets_through_is_hostile_to_all_but_the_gate() {
    // Any monster is at peace with a gate: that these are says something only as they are at
    // war with the rest.
    let (w, k, g) = let_through();
    let player = w.state.player;
    for fiend in called(&w, g) {
        let stances = [k, player, g]
            .map(|id| stance_between(&w.state, w.content(), fiend, &w.state.actors[&id]));
        let to_all = [Stance::Hostile, Stance::Hostile, Stance::Neutral];
        assert_eq!(stances, to_all);
    }
}

/// The rift with the kobold and a loosed dretch beside it, everyone else sent far off; the
/// world, the kobold, the dretch, and the gate.
fn beside_the_gate() -> (World, ActorId, ActorId, ActorId) {
    let (mut w, k, g) = opened("rift");
    let player = w.state.player;
    for a in w.state.actors.values_mut() {
        if ![player, k, g].contains(&a.id) {
            a.pos = Pos::new(-100, -100);
        }
    }
    let free = beside(&w, g);
    w.state.actors.get_mut(&k).expect("the kobold").pos = free;
    let fiend = dretch(&mut w, g);
    *w.perception = w.computed_perception();
    (w, k, fiend, g)
}

#[test]
fn a_monster_or_a_loosed_fiend_beside_a_gate_never_picks_it() {
    let (mut w, k, fiend, g) = beside_the_gate();
    for other in [k, fiend] {
        let (them, gate) = (&w.state.actors[&other], &w.state.actors[&g]);
        assert_eq!(
            stance_between(&w.state, w.content(), them, gate),
            Stance::Neutral
        );
        assert_ne!(
            w.look_for_hostile(other).map(|(id, _)| id),
            Some(g),
            "it never picks the gate"
        );
    }
}

#[test]
fn the_player_may_strike_a_gate() {
    let (mut w, _, _, g) = beside_the_gate();
    let hp = w.state.actors[&g].hp;
    let to = Dir::ALL
        .into_iter()
        .find(|&d| w.player_pos().step(d) == w.state.actors[&g].pos)
        .expect("the gate beside the player");
    let player = w.state.player;
    crate::test_support::rig_blow(&mut w, (player, g), crate::test_support::Rolled::Hit);
    w.apply(&Action::Move(to));
    assert!(w.state.actors.get(&g).is_none_or(|a| a.hp < hp));
}
