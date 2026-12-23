//! Mimics (`world/creatures/mimic.rs`): a
//! disguised mimic is a chest in every snapshot; a touch reveals it with a free blow and no
//! time; Knock reveals it without one; a blow reveals it; a search and the passive Spot find it;
//! Chest-wise sees it; Chest-wise slips its grip; it takes no turn and no creature sets on it; it
//! counts toward the cap; it carries the chest's loot and drops it; a sneak attack lands on an
//! unaware one; it survives a save and a replay.

use crate::action::AttackKind;
use crate::chest::{ChestLook, ChestState};
use crate::combat::Strike;
use crate::dump::{self, Layer};
use crate::test_support::{
    Rolled, Scene, attacks, events, first_of, gives, hp_lost, known, learn, replays_and_saves,
    rig_blow, run, scene, stand_and_look, texts, times_said, times_said_part, trained,
};
use crate::world::combat::fight::Harm;
use crate::world::*;

/// A lit hall: the player at the west end of row 2; on row 1 a mimic disguised as a coffer
/// (`M`, x 3) carrying a dagger and coins, and a real coffer (`C`, x 7).
fn hall() -> Scene {
    scene("###########\n#..M...C..#\n#@........#\n#.........#\n###########")
        .level("item_level = 2")
        .legend(
            'M',
            "chest = 2, mimic = true, objects = [\"dagger\", \"gold_coin*12\"]",
        )
        .legend('C', "terrain = \"chest\", objects = [\"bread\"]")
        // Knock goes off when cast.
        .without_miscasts()
}

/// The same hall with a real coffer where the mimic stands, holding what it carries.
fn twin() -> Scene {
    scene("###########\n#..M...C..#\n#@........#\n#.........#\n###########")
        .level("item_level = 2")
        .legend(
            'M',
            "terrain = \"chest\", chest = 2, objects = [\"dagger\", \"gold_coin*12\"]",
        )
        .legend('C', "terrain = \"chest\", objects = [\"bread\"]")
}

const MIMIC: Pos = Pos::new(3, 1);

/// The mimic's actor.
fn mimic(w: &World) -> ActorId {
    (w.state.actors.values())
        .find(|a| w.content().is_mimic(a.creature))
        .map(|a| a.id)
        .expect("a mimic")
}

fn disguised(w: &World) -> bool {
    w.disguised(mimic(w))
}

/// The player stands below x.
fn below(w: &mut World, x: i32) {
    stand_and_look(w, Pos::new(x, 2));
}

#[test]
fn a_legend_places_a_disguised_mimic_of_the_chests_level_carrying_its_objects() {
    let w = hall().world();
    let id = mimic(&w);
    let actor = &w.state.actors[&id];
    assert_eq!(actor.pos, MIMIC);
    assert_eq!(w.content().creature(actor.creature).id, "mimic_2");
    assert_eq!(actor.inventory.len(), 2, "the chest's objects");
    assert!(disguised(&w));
    assert!(!w.state.current().chests.contains_key(&MIMIC), "no chest");
}

#[test]
fn a_mimic_is_never_locked_or_trapped_and_stands_on_no_chest() {
    let floor = "terrain = \"floor\", chest = 2, mimic = true";
    for (fields, message) in [
        (
            format!("{floor}, trap = \"spear\""),
            "never locked or trapped",
        ),
        (
            format!("{floor}, creature = \"rat\""),
            "a mimic is the creature",
        ),
        (floor.replace("floor", "chest"), "terrain that is no chest"),
        (floor.replace("chest = 2, ", ""), "needs a `chest`"),
    ] {
        let said = hall().legend('M', &fields).refusal();
        assert!(said.contains(message), "{fields}: {said}");
    }
}

#[test]
fn a_disguised_mimic_is_a_chest_in_every_snapshot() {
    let (mut w, mut twin) = (hall().world(), twin().world());
    for _ in 0..2 {
        let strip = |w: &World| {
            let mut json = dump::json(w, &[Layer::View, Layer::Memory], false);
            let object = json.as_object_mut().expect("an object");
            for key in ["hash", "level", "scenario", "messages"] {
                object.remove(key);
            }
            json
        };
        assert_eq!(strip(&w), strip(&twin));
        assert_eq!(
            w.perception().chest_at(MIMIC),
            Some(ChestLook {
                band: 0,
                state: ChestState::Shut,
                locked: None
            })
        );
        assert!(w.perception().actor_at(MIMIC).is_none());
        run(&mut w, "wait");
        run(&mut twin, "wait");
    }
}

#[test]
fn a_touch_reveals_it_with_a_free_blow_and_no_time() {
    for actions in ["move:N", "open:N", "kick:N"] {
        let mut w = hall().world();
        below(&mut w, 3);
        let (turn, id, player) = (w.state.turn, mimic(&w), w.player_id());
        rig_blow(&mut w, (id, player), Rolled::Hit);
        // The same blow at one who had noticed it.
        let mut wary = w.clone();
        known(&mut wary, id);
        run(&mut wary, actions);
        let events = events(&mut w, actions);
        assert!(!disguised(&w), "{actions}");
        assert_eq!(times_said(&w, "The coffer lurches: it is a mimicling!"), 1);
        assert_eq!(w.state.turn, turn, "{actions}: no time");
        let blows = attacks(&events, id, player);
        let hits = |(kind, strike): &(AttackKind, Option<Strike>)| {
            *kind == AttackKind::Melee && strike.is_some_and(Strike::is_hit)
        };
        assert!(blows.len() == 1 && hits(&blows[0]), "{actions}: {blows:?}");
        let lost = [&wary, &w].map(|w| hp_lost(w, player));
        assert!(0 < lost[0] && lost[0] < lost[1], "a sneak attack: {lost:?}");
        assert!(times_said_part(&w, "The mimicling") > 0, "{:?}", texts(&w));
        assert_eq!(times_said_part(&w, "Something"), 0, "{:?}", texts(&w));
        // Revealed, it is a creature: the next step into it is an attack.
        assert!(w.perception().actor_at(MIMIC).is_some(), "{actions}");
    }
}

#[test]
fn knock_reveals_it_without_a_blow_and_spends_the_mana() {
    let mut w = hall().world();
    let content = w.content.clone();
    learn(&mut w, "knock");
    let me = w.player_mut();
    me.edit(&content).mana_base = 40;
    me.mana = 40;
    below(&mut w, 3);
    run(&mut w, &format!("use:knock:{},{}", MIMIC.x, MIMIC.y));
    assert!(!disguised(&w));
    assert!(times_said(&w, "The coffer lurches: it is a mimicling!") > 0);
    assert!(w.state.player().mana < 40, "the cast paid");
    // The reveal itself strikes no blow (the mimic's own turn may, after).
    let mut w = hall().world();
    let (id, hp) = (mimic(&w), w.state.player().hp);
    w.reveal_mimic(id, super::mimic::Reveal::Knocked, &mut Vec::new());
    assert!(!disguised(&w));
    assert_eq!(w.state.player().hp, hp, "no blow");
}

#[test]
fn a_blow_or_harm_reveals_it() {
    // A missile stops at it.
    let mut w = hall().world();
    gives(&mut w, "dagger", 1);
    run(&mut w, "throw:a:3,1");
    assert!(!disguised(&w));
    assert!(times_said(&w, "The coffer shudders: it is a mimicling!") > 0);
    // A burst.
    let mut w = hall().world();
    let mut events = Vec::new();
    let id = mimic(&w);
    w.hurt(id, 1, Harm::Place, &mut events);
    assert!(!disguised(&w));
}

#[test]
fn searching_and_spot_find_it_out() {
    let mut w = hall()
        .start("stats = { intelligence = 20, willpower = 20 }")
        .world();
    below(&mut w, 3);
    run(&mut w, "search:100");
    assert!(!disguised(&w));
    assert!(times_said(&w, "You notice the coffer breathing: a mimicling!") > 0);
    // In passing, only those who notice everything notice it: trained in Spot.
    let mut w = hall()
        .start("stats = { intelligence = 20, willpower = 20 }")
        .world();
    below(&mut w, 2);
    // Resting: a wait would search.
    w.rest_until(
        w.time() + crate::time::Duration::minutes(3),
        &mut Vec::new(),
    );
    assert!(disguised(&w), "untrained: never");
    trained(&mut w, "spot", Some(60));
    w.rest_until(
        w.time() + crate::time::Duration::minutes(3),
        &mut Vec::new(),
    );
    assert!(!disguised(&w), "trained in Spot");
}

#[test]
fn chest_wise_sees_a_mimic_it_close_by_and_it_stays_disguised() {
    let mut w = hall().world();
    w.player_takes("chest_wise", None);
    below(&mut w, 6);
    assert!(w.perception().actor_at(MIMIC).is_none(), "too far");
    run(&mut w, "move:W");
    assert!(w.perception().actor_at(MIMIC).is_some(), "within two cells");
    assert_eq!(w.perception().chest_at(MIMIC), None, "no chest to them");
    assert!(disguised(&w), "the rules still see a chest");
}

#[test]
fn chest_wise_slips_its_grip() {
    let held = |slick: bool| {
        let mut w = hall().world();
        if slick {
            w.player_takes("chest_wise", None);
        }
        let id = mimic(&w);
        let player = w.state.player;
        let status = w.content().status_id("held").expect("held");
        let mut events = Vec::new();
        w.afflict(player, status, 3, Some(id), &mut events);
        w.state.player().effects.has(status)
    };
    assert!(held(false));
    assert!(!held(true));
}

#[test]
fn it_takes_no_turn_and_no_creature_sets_on_it() {
    // A berserk kobold down the hall from it, the player behind a wall.
    for hides in [true, false] {
        let mut w = scene("########\n#@##M.k#\n########")
            .legend('M', "chest = 2, mimic = true")
            .legend('k', "creature = \"kobold\", faction = \"berserk\"")
            .without_noticing()
            .world();
        let (id, kobold) = (mimic(&w), first_of(&w, "kobold"));
        assert_eq!(w.stance(kobold, id), Stance::Hostile);
        assert_eq!(
            w.stance(w.player_id(), id),
            Stance::Hostile,
            "the cap's count"
        );
        if !hides {
            w.reveal_mimic(id, super::mimic::Reveal::Knocked, &mut Vec::new());
        }
        // Two cells apart: the kobold steps up to a mimic it sees.
        let stood = [id, kobold].map(|a| w.state.actors[&a].pos);
        w.creature_turn(kobold, &mut Vec::new());
        if hides {
            w.creature_turn(id, &mut Vec::new());
        }
        let stand = [id, kobold].map(|a| w.state.actors[&a].pos);
        assert_eq!(stand == stood, hides, "{stand:?}");
        assert_eq!(disguised(&w), hides);
    }
}

#[test]
fn killed_it_drops_the_chests_loot() {
    let mut w = hall().world();
    let id = mimic(&w);
    let mut events = Vec::new();
    let player = w.state.player;
    let hp = w.state.actors[&id].hp;
    w.hurt(id, hp, Harm::Actor(player), &mut events);
    assert!(!w.state.actors.contains_key(&id));
    let pile = w.state.current().objects_at(MIMIC);
    let dagger = w.content().object_id("dagger").expect("dagger");
    assert!(
        pile.iter().any(|s| s.object == dagger),
        "the chest's dagger"
    );
}

#[test]
fn a_disguised_mimic_is_unaware_so_a_sneak_attack_lands() {
    let mut w = hall().world();
    let id = mimic(&w);
    let player = w.state.player;
    assert!(w.unaware(id, player), "disguised, it has seen no one");
}

#[test]
fn a_mimic_found_out_replays_and_saves() {
    let (w, _) = replays_and_saves(hall().world(), "move:E*2 move:N move:N wait");
    assert!(!disguised(&w));
}

#[test]
fn the_dumps_hide_it_but_the_dev_layers() {
    let w = hall().world();
    let view = dump::ascii(&w, &[Layer::View]);
    let truth = dump::ascii(&w, &[Layer::Truth]);
    let row = |dump: &str| dump.lines().nth(3).map(str::to_string).unwrap_or_default();
    assert!(!row(&view).contains('m'), "{view}");
    assert!(row(&truth).contains('m'), "{truth}");
    let actors = dump::ascii(&w, &[Layer::Actors]);
    assert!(actors.contains("disguised"), "{actors}");
    let json = dump::json(&w, &[], false);
    assert_eq!(json["chests"].as_array().map(Vec::len), Some(2));
}
