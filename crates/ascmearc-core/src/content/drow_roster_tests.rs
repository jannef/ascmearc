//! The drow (#519): their stance toward the others, and how they fight: venomed bolts and
//! blades, priestesses calling demons, gear worn and none wielded.

use super::Content;
use crate::test_support::{builtin, run, said};

/// Every drow type.
const DROW: &[&str] = &[
    "drow_warrior",
    "drow_crossbowman",
    "drow_stalker",
    "drow_mage",
    "drow_priestess",
    "drow_blademaster",
    "drow_assassin",
    "drow_arbalester",
    "drow_captain",
    "drow_archmage",
    "drow_high_priestess",
    "drow_matron",
];

#[test]
fn the_drow_hunt_the_player_and_leave_their_old_rivals_be() {
    use super::Stance;
    let content = builtin();
    let stance = |a: &str, b: &str| {
        let id = |n: &str| content.creature_id(n).expect(n);
        content.stance(id(a), id(b))
    };
    for (a, b, want) in [
        ("drow_warrior", "player", Stance::Hostile),
        ("drow_warrior", "kobold", Stance::Neutral),
        ("drow_crossbowman", "goblin", Stance::Neutral),
        ("drow_captain", "hobgoblin", Stance::Neutral),
        ("drow_blademaster", "orc_warrior", Stance::Neutral),
        ("drow_stalker", "duergar_warrior", Stance::Neutral),
        ("drow_priestess", "dretch", Stance::Neutral),
        ("drow_matron", "balor", Stance::Neutral),
        ("drow_warrior", "barrow_spider", Stance::Neutral),
        ("drow_mage", "skeleton", Stance::Neutral),
        ("drow_assassin", "fire_salamander", Stance::Neutral),
        ("drow_warrior", "drow_matron", Stance::Neutral),
    ] {
        assert_eq!(stance(a, b), want, "{a} and {b}");
    }
}

/// A lit corridor in the shared content with the player at `@` and the drow of `legend` on
/// its letters; the player is hard to kill.
fn range(map: &str, legend: &str) -> crate::world::World {
    let mut files = super::ContentFiles::builtin();
    files.insert(
        "campaigns/showcase/levels/drow_range.toml",
        &format!(
            "name = \"Range\"\nambient = [255, 255, 255, 0]\nmap = '''\n{map}'''\n[legend]\n\"@\" \
             = {{ terrain = \"floor\", spawn = \"player\" }}\n{legend}\n"
        ),
    );
    files.insert(
        "campaigns/showcase/scenarios/drow_range.toml",
        "name = \"Range\"\nstart_level = \"drow_range\"\nhp = 1000\n",
    );
    let content = std::sync::Arc::new(Content::load(&files).expect("content"));
    crate::world::World::new(content, "drow_range", Some(7)).expect("world")
}

/// The crossbowman in its range, eight cells from the player, each aware of the other.
fn crossbowman() -> crate::world::World {
    crate::test_support::noticing(range(
        "##########\n#@.....c.#\n##########\n",
        "\"c\" = { terrain = \"floor\", creature = \"drow_crossbowman\" }",
    ))
}

/// Whether the player has status `status`.
fn has(w: &crate::world::World, status: &str) -> bool {
    let id = w.content().status_id(status).expect(status);
    w.state().player().effects.has(id)
}

/// From afar the crossbowman shoots poisoned bolts.
#[test]
fn a_drow_crossbowman_shoots_poisoned_bolts() {
    let mut w = crossbowman();
    crate::test_support::rig_trial(
        &mut w,
        |w| run(w, "wait"),
        |w, _| {
            said(w)
                .iter()
                .any(|m| m == "The drow crossbowman shoots a poisoned bolt.")
        },
    );
    run(&mut w, "wait");
    assert!(
        said(&w)
            .iter()
            .any(|m| m == "The drow crossbowman shoots a poisoned bolt.")
    );
}

/// A bolt that sends the player to sleep is told so.
#[test]
fn a_drow_bolt_that_drugs_the_player_is_told() {
    let mut w = crossbowman();
    crate::test_support::rig_trial(&mut w, |w| run(w, "wait"), |w, _| has(w, "drowsy"));
    run(&mut w, "wait");
    assert!(
        said(&w).iter().any(|m| m == "You feel terribly drowsy."),
        "{:?}",
        said(&w)
    );
}

/// Up close, a blow of the warrior's envenomed sword that poisons is told so.
#[test]
fn a_drow_warriors_venom_is_told() {
    let mut w = crate::test_support::noticing(range(
        "######\n#@w..#\n######\n",
        "\"w\" = { terrain = \"floor\", creature = \"drow_warrior\" }",
    ));
    crate::test_support::rig_trial(&mut w, |w| run(w, "wait"), |w, _| has(w, "poisoned"));
    run(&mut w, "wait");
    assert!(
        said(&w).iter().any(|m| m == "You feel sick."),
        "{:?}",
        said(&w)
    );
}

/// The priestess in her range, aware of the player, rigged to call forth in her first turn.
fn calling() -> crate::world::World {
    let mut w = crate::test_support::noticing(range(
        "##########\n#@.....p.#\n##########\n",
        "\"p\" = { terrain = \"floor\", creature = \"drow_priestess\" }",
    ));
    crate::test_support::rig_trial(&mut w, |w| run(w, "wait"), |w, _| !called(w).is_empty());
    run(&mut w, "wait");
    w
}

/// Those the priestess has called forth.
fn called(w: &crate::world::World) -> Vec<&crate::world::Actor> {
    let priestess = w.content().creature_id("drow_priestess").expect("type");
    let by = (w.state().actors.values())
        .find(|a| a.creature == priestess)
        .expect("the priestess")
        .id;
    (w.state().actors.values())
        .filter(|a| a.rare().summoner == Some(by))
        .collect()
}

/// A priestess calling forth is told so.
#[test]
fn a_drow_priestess_calling_forth_is_told() {
    let w = calling();
    assert!(
        said(&w).iter().any(|m| m.contains("calls forth")),
        "{:?}",
        said(&w)
    );
}

/// What she calls forth are demons.
#[test]
fn a_drow_priestess_calls_forth_demons() {
    let w = calling();
    for a in called(&w) {
        let def = w.content().creature(a.creature);
        assert!(def.tags.iter().any(|t| t == "demon"), "{}", def.id);
    }
}

/// They stand with the drow.
#[test]
fn the_demons_a_drow_priestess_calls_stand_with_the_drow() {
    let w = calling();
    let drow = w.content().factions().id("drow");
    for a in called(&w) {
        assert_eq!(
            a.faction(w.content()),
            drow,
            "{}",
            w.content().creature(a.creature).id
        );
    }
}

#[test]
fn the_drow_wear_their_gear_and_wield_none() {
    use crate::gear;
    use crate::rng::Rng;
    let content = builtin();
    for &id in DROW {
        let creature = content.creature_id(id).expect(id);
        for seed in 0..200 {
            let pack = gear::roll(&content, &mut Rng::gear(seed, "test"), creature, 30);
            for (i, stack) in pack.items.iter().enumerate() {
                let object = content.object(stack.object);
                assert!(
                    object.attack.is_none() && object.launches.is_none(),
                    "{id} {seed}: armed with {}",
                    object.id
                );
                if object.slot.is_some() {
                    assert!(
                        pack.equipment.holds(i),
                        "{id} {seed}: {} not worn",
                        object.id
                    );
                }
            }
        }
    }
}
