//! The gates (#1295, docs/dev/creatures/gates.md; design `docs/design/miscasts-review.md` §6):
//! a gate row of the miscast table puts its gate beside the caster, and the gate, rooted and of
//! the `gates` faction (#1316: friendly to every monster, hostile to the player's side), lets its
//! fiends through on its cooldown at no cost, `loosed`, to its `most`; no creature but the
//! player's side picks it for a target, and a blast hurts it as anything.

use crate::content::{ContentFiles, Stance};
use crate::test_support::builtin;
use crate::world::magic::caster_tests::{every_spell_at, kobold, world_with};
use crate::world::*;

/// The built-in content where every cast miscasts and the table is the `only` row alone,
/// covering every total.
fn content(only: &str) -> Arc<Content> {
    let mut files = ContentFiles::builtin();
    files.insert(
        "data/miscast.toml",
        "stat = \"intelligence\"\narmour_percent = 10\nrank_ease = 1\ndie = \"2d12\"\n\
         per_margin = 5\nsafe_below = 75\nnear = 6\nbackfire = { from = 8, every = 3 }\n\
         backfire_full = { from = 8, every = 2 }\n",
    );
    every_spell_at(&mut files, 78);
    let builtin = builtin();
    for m in builtin.miscasts() {
        files.remove(&format!("data/miscasts/{}.toml", m.id));
    }
    let entry = (builtin.miscasts().iter())
        .find(|m| m.id == only)
        .expect("a built-in entry");
    let text = std::fs::read_to_string(format!(
        "{}/../../assets/data/miscasts/{only}.toml",
        env!("CARGO_MANIFEST_DIR")
    ))
    .expect("its file");
    let text = text
        .replace(&format!("from = {}\n", entry.from), "from = 1\n")
        .lines()
        .filter(|l| !l.starts_with("to = "))
        .collect::<Vec<_>>()
        .join("\n");
    files.insert(&format!("data/miscasts/{only}.toml"), &text);
    Arc::new(Content::load(&files).expect("the content loads"))
}

/// A wizard who cannot die of what follows casts Spark at a kobold two cells east, and the
/// table's one row opens `gate`; the world, the kobold, and the gate.
fn opened(gate: &str) -> (World, ActorId, ActorId) {
    let mut w = world_with(content(gate), "wizard");
    let spark = w.content.spell_id("spark").expect("spark");
    w.player_mut()
        .spells
        .insert(spark, crate::skills::Trained::at(10));
    w.player_mut().hp_base = 100_000;
    let max = w.state.player().max_hp(w.content());
    w.player_mut().hp = max;
    w.player_mut().mana = 40;
    let k = kobold(&mut w, 2, 100_000);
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
    assert!(content.creature(gate.creature).rooted);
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
    let content = w.content();
    let at = w.state.actors[&of].pos;
    (Dir::ALL.iter())
        .map(|&d| at.step(d))
        .find(|&p| {
            w.state.current().is_walkable(content, p)
                && w.state.actor_at(&w.state.current_level, p).is_none()
        })
        .expect("a free cell beside it")
}

#[test]
fn a_monsters_blast_hurts_a_gate_in_it() {
    let (mut w, k, g) = opened("rift");
    let content = w.content().clone();
    // The rift shrugs off fire (resist 100), so the blast is acid: a kobold's Acid splash at the
    // player, the gate beside them.
    let splash = content.spell_id("acid_splash").expect("acid splash");
    w.state.actors.get_mut(&g).expect("the gate").hp = 100_000;
    let player = w.state.player;
    for _ in 0..30 {
        let kobold = w.state.actors.get_mut(&k).expect("the kobold");
        kobold.mana = 1000;
        let mut events = Vec::new();
        w.creature_casts(k, (splash, player), &mut events);
        if w.state.actors[&g].hp < 100_000 {
            return;
        }
    }
    panic!("the blast never hurt the gate");
}

/// The rift opened, and its first turn passed: it has let its first fiends through.
fn let_through() -> (World, ActorId, ActorId) {
    let (mut w, k, g) = opened("rift");
    w.apply(&Action::Wait);
    (w, k, g)
}

/// Those gate `g` let through.
fn called(w: &World, g: ActorId) -> Vec<&Actor> {
    (w.state.actors.values())
        .filter(|a| a.rare().summoner == Some(g))
        .collect()
}

#[test]
fn a_gate_lets_its_fiends_through_on_its_first_turn() {
    let (w, _, g) = let_through();
    assert!(w.live_summons(g) > 0);
}

#[test]
fn a_gate_at_its_most_lets_no_more_through() {
    let (mut w, _, g) = opened("rift");
    let content = w.content().clone();
    let summon =
        (content.creature(w.state.actors[&g].creature).summon.clone()).expect("a summoning");
    let dretch = content.creature_id("dretch").expect("a dretch");
    let level = w.state.current_level.clone();
    while w.live_summons(g) < usize::from(summon.most) {
        let spawn = crate::content::CreatureSpawn {
            creature: dretch,
            faction: content.factions().id("loosed"),
            alignment: None,
            npc: None,
            pos: beside(&w, g),
            route: Vec::new(),
            carry: Vec::new(),
            equipment: Default::default(),
            rolls_gear: false,
            asleep: false,
            status: Vec::new(),
        };
        let fiend = super::travel::make_creature(&mut w.state, &content, &level, &spawn);
        w.state
            .actors
            .get_mut(&fiend)
            .expect("the fiend")
            .rare_mut()
            .summoner = Some(g);
    }
    // Its cooldown over: only its `most` holds it back.
    (w.state.actors.get_mut(&g).expect("the gate").effects).remove(summon.status);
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
    let (mut w, _, g) = opened("rift");
    let mana = w.state.actors[&g].mana;
    w.apply(&Action::Wait);
    assert!(w.live_summons(g) > 0, "it let them through");
    assert_eq!(w.state.actors[&g].mana, mana);
}

#[test]
fn a_rift_lets_through_its_pool() {
    let (w, _, g) = let_through();
    let rift = w.content().creature(w.state.actors[&g].creature);
    let pool = &rift.summon.as_ref().expect("a rift summons").pool;
    let called = called(&w, g);
    assert!(!called.is_empty(), "something came through");
    for fiend in called {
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
fn what_a_gate_lets_through_is_at_peace_with_it() {
    let (w, _, g) = let_through();
    let gate = &w.state.actors[&g];
    for fiend in called(&w, g) {
        assert_eq!(
            stance_between(&w.state, w.content(), fiend, gate),
            Stance::Neutral
        );
    }
}

#[test]
fn what_a_gate_lets_through_is_hostile_to_the_monsters() {
    let (w, k, g) = let_through();
    let kobold = &w.state.actors[&k];
    for fiend in called(&w, g) {
        assert_eq!(
            stance_between(&w.state, w.content(), fiend, kobold),
            Stance::Hostile
        );
    }
}

/// The rift with the kobold and a loosed dretch beside it, everyone else sent far off; the
/// world, the kobold, the dretch, and the gate.
fn beside_the_gate() -> (World, ActorId, ActorId, ActorId) {
    let (mut w, k, g) = opened("rift");
    let content = w.content().clone();
    let player = w.state.player;
    for a in w.state.actors.values_mut() {
        if ![player, k, g].contains(&a.id) {
            a.pos = Pos::new(-100, -100);
        }
    }
    let free = beside(&w, g);
    w.state.actors.get_mut(&k).expect("the kobold").pos = free;
    let spawn = crate::content::CreatureSpawn {
        creature: content.creature_id("dretch").expect("a dretch"),
        faction: content.factions().id("loosed"),
        alignment: None,
        npc: None,
        pos: beside(&w, g),
        route: Vec::new(),
        carry: Vec::new(),
        equipment: Default::default(),
        rolls_gear: false,
        asleep: false,
        status: Vec::new(),
    };
    let level = w.state.current_level.clone();
    let fiend = super::travel::make_creature(&mut w.state, &content, &level, &spawn);
    w.state.actors.get_mut(&fiend).expect("the fiend").hp = 100_000;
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
            w.nearest_hostile_in_sight(other).map(|(id, _)| id),
            Some(g),
            "it never picks the gate"
        );
    }
}

#[test]
fn a_monster_or_a_loosed_fiend_beside_a_gate_never_strikes_it() {
    let (mut w, _, _, g) = beside_the_gate();
    let hp = w.state.actors[&g].hp;
    for _ in 0..20 {
        w.apply(&Action::Wait);
    }
    assert_eq!(w.state.actors[&g].hp, hp, "no creature struck the gate");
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
