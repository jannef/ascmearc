//! A spider spinning (`world/creatures/spin.rs`): an idle spider spins a web beside it
//! by its chance, takes its cooldown, and is told; it spins none while webs crowd it, none as an
//! ally, none on someone; it spins toward the foe it saw; and the web it spins catches.

use crate::test_support::{draws, kobold_at, pond_hall, rig, times_said, wizard_in};
use crate::world::*;

/// The [`pond_hall`] (the player at (2, 3), a pond at x 5 to 7), and a large spider
/// at (12, 3) that has seen no one.
fn hall() -> (World, ActorId) {
    let mut w = wizard_in(pond_hall(), 1);
    let content = w.content.clone();
    let id = kobold_at(&mut w, (10, 0), 10_000);
    let spider = w.content().creature_id("large_spider").expect("a spider");
    let actor = w.state.actors.get_mut(&id).expect("there");
    actor.edit(&content).creature = spider;
    actor.mind = Mind::default();
    (w, id)
}

fn key(w: &World, id: ActorId) -> String {
    w.state.actors[&id].key.to_string()
}

/// Rigs the spider's next chance to spin: `spins` or not.
fn rig_spin(w: &mut World, id: ActorId, spins: bool) {
    let chance = (w
        .content()
        .creature(w.state.actors[&id].creature)
        .spins
        .clone())
    .expect("a spinner")
    .chance;
    rig(w, &format!("spin/{}", key(w, id)), |r| {
        r.chance(u32::from(chance)) == spins
    });
}

fn is_web(w: &World, p: Pos) -> bool {
    let web = w.content().webs().web;
    w.state.current().terrain_at(p) == Some(web)
}

/// The webs on the eight cells around `p`.
fn webs_around(w: &World, p: Pos) -> Vec<Pos> {
    Dir::ALL
        .iter()
        .map(|&d| p.step(d))
        .filter(|&q| is_web(w, q))
        .collect()
}

fn spun(w: &World, id: ActorId) -> bool {
    let status = w.content().status_id("spun").expect("the cooldown status");
    w.state.actors[&id].effects.has(status)
}

#[test]
fn a_spinning_is_checked_as_it_loads() {
    let refused = |spins: &str, message: &str| {
        let spider = |text: &str| {
            let lines = text.lines().map(|l| match l.starts_with("spins = ") {
                true => format!("spins = {{ {spins} }}\n"),
                false => format!("{l}\n"),
            });
            lines.collect::<String>()
        };
        let said = pond_hall().rewrite("creatures", spider).refusal();
        assert!(said.contains(message), "{spins}: {said}");
    };
    refused(
        "chance = 0, cooldown = 90, most = 4",
        "`chance` is 1 to 100",
    );
    refused(
        "chance = 10, cooldown = 0, most = 4",
        "`cooldown` is at least 1",
    );
    refused(
        "chance = 10, cooldown = 90, most = 0",
        "`most` is at least 1",
    );
}

#[test]
fn an_idle_spider_spins_a_web_beside_it_takes_its_cooldown_and_is_told() {
    let (mut w, id) = hall();
    let at = w.state.actors[&id].pos;
    rig_spin(&mut w, id, true);
    w.creature_turn(id, &mut Vec::new());
    assert_eq!(w.state.actors[&id].pos, at, "it spun instead of moving");
    assert_eq!(webs_around(&w, at).len(), 1, "one web beside it");
    assert!(spun(&w, id), "its cooldown");
    assert!(times_said(&w, "The large spider spins a web.") > 0);

    // Its cooldown off is the only way it spins again: no draw while it lasts.
    let before = draws(&w);
    w.creature_turn(id, &mut Vec::new());
    assert_eq!(webs_around(&w, at).len(), 1);
    assert_eq!(
        draws(&w),
        before,
        "nothing drawn for a spider with its cooldown on"
    );
}

#[test]
fn a_failed_chance_spins_nothing() {
    let (mut w, id) = hall();
    let at = w.state.actors[&id].pos;
    rig_spin(&mut w, id, false);
    w.creature_turn(id, &mut Vec::new());
    assert!(webs_around(&w, at).is_empty());
    assert!(!spun(&w, id));
}

#[test]
fn a_spider_crowded_by_webs_spins_no_more_and_draws_nothing() {
    let (mut w, id) = hall();
    let at = w.state.actors[&id].pos;
    let most = w
        .content()
        .creature(w.state.actors[&id].creature)
        .spins
        .clone();
    let most = most.expect("a spinner").most;
    let web = w.content().webs().web;
    // Its webs two cells off, so the cells beside it stay open.
    for dx in 0..i32::from(most) {
        w.set_terrain(Pos::new(at.x - 2 + dx, at.y - 2), web);
    }
    rig_spin(&mut w, id, true);
    let before = draws(&w);
    w.creature_turn(id, &mut Vec::new());
    assert!(webs_around(&w, at).is_empty(), "no web beside it");
    assert_eq!(draws(&w), before, "nothing drawn");
}

#[test]
fn an_ally_spins_nothing() {
    let (mut w, id) = hall();
    let at = w.state.actors[&id].pos;
    let player = w.state.player;
    w.state.actors.set_ally(
        &w.content,
        id,
        Some(Ally {
            master: player,
            source: AllySource::Summoned { spell: None },
            order: Order::Follow,
            retinue: false,
            until: None,
            rooted: false,
        }),
    );
    rig_spin(&mut w, id, true);
    let before = draws(&w);
    let plan = w.spin_plan(id, crate::world::creatures::ai::Plan::Wait);
    assert_eq!(plan, crate::world::creatures::ai::Plan::Wait);
    assert_eq!(draws(&w), before);
    assert!(webs_around(&w, at).is_empty());
}

#[test]
fn it_spins_on_no_one_and_toward_the_foe_it_saw() {
    let (mut w, id) = hall();
    let at = w.state.actors[&id].pos;
    // Someone beside it, to its west: never webbed by it.
    let kobold = kobold_at(&mut w, (9, 0), 10_000);
    assert_eq!(w.state.actors[&kobold].pos, at.step(Dir::W));
    // It saw a foe off to the north-west, beyond the kobold.
    w.state.actors.get_mut(&id).expect("there").mind.last_seen = Some(Pos::new(at.x - 3, at.y - 2));
    rig_spin(&mut w, id, true);
    let plan = w.spin_plan(id, crate::world::creatures::ai::Plan::Wait);
    assert_eq!(
        plan,
        crate::world::creatures::ai::Plan::Spin(at.step(Dir::NW)),
        "the free cell nearest the foe"
    );
}

#[test]
fn the_web_it_spins_catches_who_walks_in() {
    let (mut w, id) = hall();
    let at = w.state.actors[&id].pos;
    rig_spin(&mut w, id, true);
    w.creature_turn(id, &mut Vec::new());
    let web = webs_around(&w, at)[0];
    let kobold = kobold_at(&mut w, (0, 0), 10_000);
    w.state.actors.get_mut(&kobold).expect("there").pos = web;
    let k = key(&w, kobold);
    rig(&mut w, &format!("web/catch/{k}"), |r| {
        crate::combat::roll_natural(r) == crate::combat::FUMBLE
    });
    w.web_tread(kobold, web, &mut Vec::new());
    let webbed = w.content().status_id("webbed").expect("webbed");
    assert!(w.state.actors[&kobold].effects.has(webbed));
}
