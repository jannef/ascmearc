//! What stops a rest (`rest.rs`, #1216): a hostile coming within
//! [`World::stop_within`] in view, an attack on the player (a shot or a spell, missed or
//! resisted too), a message that stops a rest (hunger worsening); never a hostile farther off
//! in view, nor a neutral creature however close. Long actions through `keep_at` (eating,
//! digging) follow the same rule.

use crate::action::{AttackKind, Event, Rest, parse_actions};
use crate::combat::Strike;
use crate::content::ContentFiles;
use crate::geom::Pos;
use crate::hunger::Hunger;
use crate::replay::Replay;
use crate::test_support::{builtin, last_text as last, run, said};
use crate::world::turn::rest::Ended;
use crate::world::*;

/// The built-in content with `map`: the player at `@` (a ration and a pick-axe under them), a
/// creature of type `them` at `k`, a kobold archer with a bow and arrows at `a`, a kobold walking west and back at `r`, a deer at `d`,
/// statues (transparent, not walkable) at `S`, packed earth to dig at `E`.
fn world_seeded(map: &str, them: &str, seed: u64) -> World {
    let mut files = ContentFiles::builtin();
    files.insert(
        "levels/test_room.toml",
        &format!(
            "name = \"Test\"\nambient = [200, 200, 200, 0]\nmap = '''\n{map}'''\n[legend]\n\
             \"@\" = {{ terrain = \"floor\", spawn = \"player\", \
             objects = [\"ration\", \"pick_axe\"] }}\n\
             \"k\" = {{ terrain = \"floor\", creature = \"{them}\" }}\n\
             \"r\" = {{ terrain = \"floor\", creature = \"kobold\", route = \"W8 E8\" }}\n\
             \"d\" = {{ terrain = \"floor\", creature = \"deer\" }}\n\
             \"a\" = {{ terrain = \"floor\", creature = \"kobold_archer\", \
             carry = [\"short_bow\", \"arrow*20\"], wield = [\"short_bow\", \"arrow\"] }}\n\
             \"S\" = \"statue\"\n\"E\" = \"packed_earth\"\n"
        ),
    );
    files.insert(
        "scenarios/test_room.toml",
        "name = \"T\"\nstart_level = \"test_room\"\nhp = 400\n",
    );
    let content = Arc::new(Content::load(&files).expect("fixture content is valid"));
    World::new(content, "test_room", Some(seed)).expect("world")
}

fn world(map: &str, them: &str) -> World {
    world_seeded(map, them, 1)
}

/// A lit hall, a creature penned behind statues seven rows off: it sees the player and never
/// comes closer. Packed earth west of the player.
const PEN: &str = "\
###############
#E@...........#
#.............#
#.............#
#.............#
#.............#
#.............#
#SSSSSSSSSSSSS#
#..k..........#
###############
";

/// A lit hall, a kobold nine cells east of the player walking west toward them.
const OPEN: &str = "\
###############
#E@........r..#
#.............#
#.............#
###############
";

fn of(w: &World, kind: &str) -> ActorId {
    let kind = w.content.creature_id(kind).expect("a type");
    (w.state.actors.values())
        .find(|a| a.creature == kind)
        .expect("there")
        .id
}

fn dist(w: &World, id: ActorId) -> i32 {
    w.state.actors[&id].pos.chebyshev(w.player_pos())
}

fn sees(w: &World, id: ActorId) -> bool {
    w.creatures_in_view().contains(&id)
}

#[test]
fn a_hostile_in_view_farther_off_than_close_does_not_stop_a_rest() {
    let mut w = world(PEN, "kobold");
    let kobold = of(&w, "kobold");
    assert!(sees(&w, kobold) && dist(&w, kobold) > w.stop_within());
    let out = w.apply(&Action::Rest(Rest::For(Duration::hours(1))));
    assert_eq!(out.elapsed, Duration::hours(1), "{}", last(&w));
    assert_eq!(last(&w), "You rest for 1 hour.");
    assert!(sees(&w, kobold), "it was in view all along");
}

#[test]
fn a_hostile_coming_close_stops_a_rest_on_that_very_turn() {
    // Waiting turn by turn: the first turn it stands that close.
    let mut waited = world(OPEN, "deer");
    let kobold = of(&waited, "kobold");
    assert!(sees(&waited, kobold) && dist(&waited, kobold) > waited.stop_within());
    while dist(&waited, kobold) > waited.stop_within() {
        waited.apply(&Action::Wait);
        assert!(waited.turn() < 100, "it never came");
    }
    let mut rested = world(OPEN, "deer");
    rested.apply(&Action::Rest(Rest::For(Duration::hours(1))));
    assert_eq!(rested.turn(), waited.turn());
    // The player's marks may differ: a wait is a search (#1326), a rest's turns are not.
    let others = |w: &World| {
        let player = w.state().player;
        (w.state().actors.iter())
            .filter(|(id, _)| **id != player)
            .map(|(_, a)| a.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(others(&rested), others(&waited));
    assert!(
        last(&rested).starts_with("The kobold comes close; you stop resting after"),
        "{}",
        last(&rested)
    );
}

#[test]
fn a_neutral_creature_never_stops_a_rest_however_close() {
    // A deer beside the player, wandering about in the light.
    let map = "\
#######
#@d...#
#.....#
#######
";
    let mut w = world(map, "deer");
    let deer = of(&w, "deer");
    assert!(sees(&w, deer));
    let out = w.apply(&Action::Rest(Rest::For(Duration::hours(1))));
    assert_eq!(out.elapsed, Duration::hours(1), "{}", last(&w));
    assert!(!w.disturbs_rest(&w.state.actors[&deer]));
}

/// Whether `line` is a fizzle's line of a creature seen (a built-in `fizzle` entry's `seen`,
/// past the caster's name).
fn fizzle_said(w: &World, line: &str) -> bool {
    (w.content.miscasts().iter())
        .filter(|m| m.fizzle)
        .filter_map(|m| m.seen.split_once("} ").map(|(_, rest)| rest))
        .any(|rest| line.ends_with(rest))
}

/// The position in the player's pack of their stack of `id`, as action text names it.
fn carried(w: &World, id: &str) -> usize {
    let id = w.content.object_id(id).expect("an object");
    let pack = &w.state.player().inventory;
    (pack.iter().position(|s| s.object == id)).expect("carried")
}

#[test]
fn a_meal_and_digging_go_on_with_a_hostile_farther_off_in_view() {
    let mut w = world(PEN, "kobold");
    w.learn_mining();
    run(&mut w, "pickup");
    let (ration, pick) = (carried(&w, "ration"), carried(&w, "pick_axe"));
    let turn = w.turn();
    run(&mut w, &format!("eat:{ration}"));
    assert!(w.turn() > turn + 1, "a meal of more than a turn");
    assert!(!last(&w).contains("comes"), "{}", last(&w));
    let id = w.content.object_id("ration").expect("a ration");
    assert!(
        !(w.state.player().inventory.iter()).any(|s| s.object == id),
        "eaten"
    );
    // Digging is the same loop: a pick-axe into the earth west of the player.
    let pick = if pick > ration { pick - 1 } else { pick };
    let turn = w.turn();
    run(&mut w, &format!("equip:tool:{pick} dig:W"));
    assert!(w.turn() > turn + 2, "dug for more than a turn");
    assert!(!last(&w).contains("comes"), "{}", last(&w));
}

#[test]
fn a_fight_seen_far_off_is_told_and_the_rest_goes_on() {
    // The arena's pit, seen from its dark corner: blows, shots, spells, and deaths among the
    // kobolds and the rats, none of them near the player.
    let content = builtin();
    let mut w = World::new(content, "arena", None).expect("world");
    w.apply(&Action::Rest(Rest::For(Duration::hours(1))));
    assert_eq!(last(&w), "You rest for 1 hour.");
    let told = |t: &str| w.messages().iter().any(|m| m.text.contains(t));
    assert!(told("The giant rat dies.") && told("casts"));
}

#[test]
fn hunger_worsening_to_weak_stops_a_rest_with_a_hostile_far_off_in_view() {
    let mut w = world(PEN, "kobold");
    let content = w.content.clone();
    let player = w.state.player;
    let fed = w.state.actors.get_mut(&player).unwrap();
    fed.edit(&content).rare().satiation = Some(crate::hunger::Satiation::new(725));
    assert_eq!(w.perception().own_hunger(), Some(Hunger::Hungry));
    let out = w.apply(&Action::Rest(Rest::Dawn));
    assert_eq!(w.perception().own_hunger(), Some(Hunger::Weak));
    assert!(out.elapsed < Duration::hours(1), "{:?}", out.elapsed);
    assert!(
        last(&w).starts_with("You stop resting after"),
        "{}",
        last(&w)
    );
}

#[test]
fn a_rest_beside_a_far_hostile_replays() {
    let mut w = world(PEN, "kobold");
    let mut replay = Replay::new(&w);
    for action in parse_actions("rest:1h wait rest:dawn").expect("actions") {
        w.apply(&action);
        replay.push(&action, &w);
    }
    let verified = Replay::from_json(&replay.to_json())
        .expect("json")
        .run(w.content.clone())
        .expect("the replay verifies");
    assert_eq!(verified.state_hash(), w.state_hash());
}

/// The archer's pen: [`PEN`] with an armed kobold archer behind the statues.
const ARCHERS_PEN: &str = "\
###############
#E@...........#
#.............#
#.............#
#.............#
#.............#
#.............#
#SSSSSSSSSSSSS#
#..a..........#
###############
";

/// The first attack on the player by creature `them`, waiting turn by turn (at most 200 turns):
/// its turn, kind, and strike. A spell that fizzled (#2819) never went off, so it makes no
/// `Attacked`, but its cast at the player stops a rest all the same: told by its fizzle's line.
fn first_attack(w: &World, them: ActorId) -> Option<(u64, AttackKind, Option<Strike>)> {
    let mut w = w.clone();
    let player = w.state.player;
    while w.turn() < 200 {
        let before = said(&w).len();
        let out = w.apply(&Action::Wait);
        let fizzled = said(&w)[before..].iter().any(|l| fizzle_said(&w, l));
        let attacked = (out.events.iter()).find_map(|e| match e {
            Event::Attacked {
                attacker,
                target,
                kind,
                strike,
                ..
            } if *attacker == them && *target == player => Some((*kind, *strike)),
            _ => None,
        });
        if let Some((kind, strike)) = attacked.or(fizzled.then_some((AttackKind::Spell, None))) {
            return Some((w.turn(), kind, strike));
        }
    }
    None
}

/// `map` with `them` behind the statues, its run seed rigged (`rig_trial`) so that its first
/// attack on the player is one `wanted` approves, made from farther off than a rest's stop; the
/// world, the attacker, and the turn of that attack.
fn first_attack_from_afar(
    map: &str,
    them: &str,
    wanted: impl Fn(AttackKind, Option<Strike>) -> bool,
) -> (World, ActorId, u64) {
    let mut w = world(map, them);
    let attacker = of(&w, them);
    crate::test_support::rig_trial(
        &mut w,
        |w| {
            let first = first_attack(w, attacker);
            if let Some((turn, ..)) = first {
                while w.turn() < turn {
                    w.apply(&Action::Wait);
                }
            }
            first
        },
        |w, first| {
            first.is_some_and(|(_, kind, strike)| wanted(kind, strike))
                && dist(w, attacker) > w.stop_within()
        },
    );
    let (turn, ..) = first_attack(&w, attacker).expect("rigged to attack");
    (w, attacker, turn)
}

#[test]
fn a_missed_arrow_from_afar_stops_a_rest_on_its_turn() {
    // The archer shoots over the statues from seven rows off, and misses.
    let missed =
        |kind, strike| kind == AttackKind::Ranged && matches!(strike, Some(Strike::Missed { .. }));
    let (mut w, _, turn) = first_attack_from_afar(ARCHERS_PEN, "kobold_archer", missed);
    w.apply(&Action::Rest(Rest::For(Duration::hours(1))));
    assert_eq!(w.turn(), turn, "{}", last(&w));
    assert!(
        last(&w).starts_with("You stop resting after"),
        "{}",
        last(&w)
    );
}

#[test]
fn a_spell_from_afar_stops_a_rest_on_its_turn() {
    let spell = |kind, _| kind == AttackKind::Spell;
    let (mut w, _, turn) = first_attack_from_afar(PEN, "hobgoblin_warcaster", spell);
    w.apply(&Action::Rest(Rest::For(Duration::hours(1))));
    assert_eq!(w.turn(), turn, "{}", last(&w));
    assert!(
        last(&w).starts_with("You stop resting after"),
        "{}",
        last(&w)
    );
}

#[test]
fn the_rest_stopped_by_an_attack_from_afar_leaves_the_attacker_where_waiting_would() {
    let any = |_, _| true;
    let (w, attacker, turn) = first_attack_from_afar(PEN, "hobgoblin_warcaster", any);
    let mut waited = w.clone();
    while waited.turn() < turn {
        waited.apply(&Action::Wait);
    }
    let mut rested = w;
    rested.apply(&Action::Rest(Rest::For(Duration::hours(1))));
    let at = |w: &World| w.state.actors[&attacker].pos;
    assert_eq!(at(&rested), at(&waited));
}

/// One stretch of a long action of up to ten turns of waiting in [`PEN`] whose third turn brings
/// `stir` (as if something happened there): how it ended, the turns the stretch took, and the
/// lines said with its end.
fn stirred_while_waiting(stir: impl Fn(&mut World, &mut Vec<Event>)) -> (Ended, u64, Vec<String>) {
    let mut w = world(PEN, "kobold");
    let wait = w.price_of(w.state.player, crate::content::ActionKind::Wait);
    let done = std::cell::Cell::new(0u8);
    let (turn, before) = (w.turn(), w.messages().len());
    let mut keep = w.keep_begin();
    w.keep_stretch(
        &mut keep,
        &mut Vec::new(),
        |_| done.get() < 10,
        |w, events| {
            done.set(done.get() + 1);
            if done.get() == 3 {
                stir(w, events);
            }
            wait
        },
    );
    let ended = w.keep_end(keep);
    let said = (w.messages().iter().skip(before))
        .filter(|m| !m.passing)
        .map(|m| m.text.clone())
        .collect();
    (ended, w.turn() - turn, said)
}

#[test]
fn every_event_a_long_action_may_stop_for_is_perceived_on_its_turn() {
    // Close to the player at (2, 1), or on them.
    let near = Pos::new(4, 1);
    let kinds = |w: &World| {
        let (me, kobold) = (w.state.player, of(w, "kobold"));
        let attacked = |target, to| Event::Attacked {
            attacker: kobold,
            target,
            kind: AttackKind::Melee,
            from: near,
            to,
            strike: Some(Strike::Missed { by: None }),
            with: None,
            damage: None,
            natural: None,
            caught: None,
        };
        let cells = vec![near];
        let shape = crate::action::SpellShape::Bolt {
            path: cells.clone(),
        };
        let (effect, origin) = ("fireball".to_owned(), Pos::new(9, 1));
        let arrow = w.content.object_id("arrow").expect("arrows");
        let end = crate::action::MissileEnd::Fell;
        let (trap, strike) = (crate::content::TrapId(0), Strike::Missed { by: None });
        let cause = crate::action::Breach::Blast;
        vec![
            attacked(me, w.player_pos()),
            attacked(kobold, near),
            Event::Died {
                actor: kobold,
                at: near,
                of: None,
            },
            Event::Missile {
                object: arrow,
                from: None,
                path: cells.clone(),
                end,
            },
            Event::Spell {
                effect,
                origin,
                shape,
                cells,
                cast: None,
            },
            Event::TrapStruck {
                trap,
                target: kobold,
                to: Pos::new(9, 5),
                strike,
            },
            Event::WallBroken {
                pos: Pos::new(9, 6),
                cause,
            },
            Event::FellThroughIce {
                actor: kobold,
                at: Pos::new(9, 5),
            },
            Event::Drained {
                actor: kobold,
                stat: None,
            },
        ]
    };
    let count = kinds(&world(PEN, "kobold")).len();
    for i in 0..count {
        let (_, turns, _) = stirred_while_waiting(|w, events| events.push(kinds(w).swap_remove(i)));
        assert_eq!(turns, 3, "event {i}");
    }
}

#[test]
fn a_flash_that_stops_a_long_action_unsaid_is_named() {
    let (ended, _, said) = stirred_while_waiting(|w, _| {
        let kind = w.content.damage_type_id("electricity");
        w.flash(kind, Pos::new(5, 1), &[]);
    });
    assert_eq!(ended, Ended::Said);
    assert_eq!(said, ["Magic flares close by."]);
}

#[test]
fn a_missile_that_stops_a_long_action_unsaid_is_named() {
    let (ended, _, said) = stirred_while_waiting(|w, events| {
        let arrow = w.content.object_id("arrow").expect("arrows");
        let path = (2..10).rev().map(|x| Pos::new(x, 2)).collect();
        let end = crate::action::MissileEnd::Fell;
        events.push(Event::Missile {
            object: arrow,
            from: None,
            path,
            end,
        });
    });
    assert_eq!(ended, Ended::Said);
    assert_eq!(said, ["Something flies past you."]);
}
