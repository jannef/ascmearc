//! Holds: a bite's hold ties the held to its holder, ends as the
//! holder dies, leaves, or is held or slowed, lasts a few turns at most, and the held player's
//! step is a struggle to break free.

use crate::content::{Affliction, StatusId};
use crate::geom::{Dir, Pos};
use crate::test_support::{
    Scene, afflict, draws, replays_and_saves, rig_check, said as messages, scene, status,
};
use crate::world::turn::plan::Plan;
use crate::world::*;

/// A creature whose bite always holds, with a grip of 40 (a natural 24 alone breaks it), and one
/// whose bite holds with the status's own grip.
const GRABBERS: &str = r##"
[[creature]]
id = "zz_grabber"
level = 1
xp = 15
name = "grabber"
glyph = "g"
fg = "#8a6a9a"
faction = "vermin"
weight = 20000
stats = { strength = 10, dexterity = 4, toughness = 30, intelligence = 1, willpower = 12, presence = 4 }

[creature.attack]
damage = "1d2"
name = "claw"
verb = "claws"
on_hit = [{ status = "held", chance = 100, difficulty = 40 }]

[[creature]]
id = "zz_clutcher"
level = 1
xp = 15
name = "clutcher"
glyph = "g"
fg = "#6a8a9a"
faction = "vermin"
weight = 20000
stats = { strength = 10, dexterity = 4, toughness = 30, intelligence = 1, willpower = 12, presence = 4 }

[creature.attack]
damage = "1d2"
name = "claw"
verb = "claws"
on_hit = [{ status = "held", chance = 100 }]
"##;

/// The player beside a grabber, room to step west.
const BESIDE: &str = "#########\n#...@g..#\n#.......#\n#########\n";

fn holds() -> Scene {
    scene(BESIDE)
        .legend('g', "creature = \"zz_grabber\"")
        .file("data/creatures/zz_grabbers.toml", GRABBERS)
}

fn fresh() -> World {
    holds().seed(3).world()
}

fn world() -> World {
    let mut w = fresh();
    let content = w.content.clone();
    // Hardy enough to take the claws for as long as a test runs.
    let me = w.player_mut();
    me.edit(&content).hp_base = 500;
    me.hp = 500;
    w
}

fn held(w: &World) -> StatusId {
    w.content().status_id("held").expect("held")
}

fn grabber(w: &World) -> ActorId {
    let kind = w.content().creature_id("zz_grabber").expect("grabber");
    (w.state.actors.values())
        .find(|a| a.creature == kind)
        .map(|a| a.id)
        .expect("a grabber")
}

/// The player's hold, if any: its degrees (turns left) and holder.
fn hold(w: &World) -> Option<(u16, Option<ActorId>)> {
    let status = held(w);
    (w.state.player().effects.get(status)).map(|e| (e.severity, e.by))
}

/// Holds the player fast by `by`, as a bite does.
fn grab(w: &mut World, by: Option<ActorId>) -> Vec<Event> {
    let status = held(w);
    let player = w.state.player;
    let mut events = Vec::new();
    w.afflict(player, status, 1, by, &mut events);
    events
}

fn ends(events: &[Event], status: StatusId) -> bool {
    events
        .iter()
        .any(|e| matches!(e, Event::Status { status: s, began: false, .. } if *s == status))
}

/// The claw of creature `id` of the grabbers.
fn claw(w: &World, id: &str) -> Affliction {
    let content = w.content();
    let kind = content.creature_id(id).expect(id);
    let attack = content.creature(kind).attack.as_ref().expect("a claw");
    attack.on_hit[0].what
}

/// Slipped as its status's `rider_check` says, at a level-1 creature's.
#[test]
fn the_grabbers_claw_holds_with_its_grip_of_forty() {
    let w = world();
    assert_eq!(
        claw(&w, "zz_grabber"),
        Affliction::Hold {
            status: held(&w),
            difficulty: Some(40),
            damage: None,
            check: Some((crate::stats::Stat::Dexterity, 15)),
        }
    );
}

#[test]
fn the_clutchers_claw_holds_with_the_holds_own_grip() {
    let w = world();
    assert_eq!(
        claw(&w, "zz_clutcher"),
        Affliction::Hold {
            status: held(&w),
            difficulty: None,
            damage: None,
            check: Some((crate::stats::Stat::Dexterity, 15)),
        }
    );
}

/// A hold's degrees are the turns it lasts, drawn (`hold/turns/player`), and it is tied to the
/// biter.
#[test]
fn a_hold_lasts_the_turns_drawn_and_is_tied_to_its_holder() {
    let mut w = world();
    let g = grabber(&w);
    let turns = (w.content().status(held(&w)).hold)
        .expect("held is a hold")
        .turns;
    crate::test_support::rig(&mut w, "hold/turns/player", |r| turns.roll(r) == 7);
    grab(&mut w, Some(g));
    assert_eq!(hold(&w), Some((7, Some(g))));
}

/// A claw that holds (rigged: the premise, a hold begun in the turn a wait passes) ties the
/// hold to the one whose claw it was.
#[test]
fn a_claw_that_holds_ties_the_hold_to_the_clawer() {
    let mut w = world();
    let (g, player, status) = (grabber(&w), w.state.player, held(&w));
    let wait = |w: &mut World| w.apply(&Action::Wait).events;
    crate::test_support::rig_trial(&mut w, wait, |_, events| {
        events.contains(&Event::Status {
            actor: player,
            status,
            began: true,
        })
    });
    w.apply(&Action::Wait);
    assert_eq!(hold(&w).map(|(_, by)| by), Some(Some(g)));
}

/// The player held by the grabber beside them, `what` then done to it, and the holds loosened:
/// the hold left, and whether its end was told.
fn loosened(what: impl Fn(&mut World, ActorId)) -> (bool, bool) {
    let mut w = world();
    let (status, g) = (held(&w), grabber(&w));
    grab(&mut w, Some(g));
    what(&mut w, g);
    let mut events = Vec::new();
    w.loosen_holds(&mut events);
    (hold(&w).is_some(), ends(&events, status))
}

#[test]
fn the_hold_ends_as_the_holder_dies_leaves_or_is_held_or_slowed() {
    assert_eq!(loosened(|_, _| {}), (true, false), "it holds while beside");
    let ended = (false, true);
    let dies = |w: &mut World, g: ActorId| drop(w.state.actors.remove(&g));
    assert_eq!(loosened(dies), ended);
    let knocked_away = |w: &mut World, g: ActorId| {
        w.state.actors.get_mut(&g).expect("grabber").pos = Pos::new(7, 2);
    };
    assert_eq!(loosened(knocked_away), ended);
    for hex in ["sluggish", "held"] {
        let hexed = |w: &mut World, g: ActorId| afflict(w, g, hex, 1);
        assert_eq!(loosened(hexed), ended, "{hex}");
    }
}

/// The turn's end asks too: a holder gone during it lets go, and it is said.
#[test]
fn a_holder_gone_by_the_turns_end_lets_go() {
    let mut w = world();
    let g = grabber(&w);
    grab(&mut w, Some(g));
    w.state.actors.remove(&g);
    w.apply(&Action::Wait);
    assert!(hold(&w).is_none());
    assert!(messages(&w).iter().any(|m| m == "You are free to move."));
}

#[test]
fn no_hold_outlasts_its_turns() {
    let mut w = world();
    let g = grabber(&w);
    // Out of reach of its own claws, but held by nothing (the dev hold): only time frees.
    w.state.actors.remove(&g);
    grab(&mut w, None);
    let (turns, _) = hold(&w).expect("held");
    for _ in 1..turns {
        w.apply(&Action::Wait);
    }
    assert!(hold(&w).is_some(), "still held before its last turn");
    w.apply(&Action::Wait);
    assert!(hold(&w).is_none(), "free after {turns} turns");
}

/// The player held by the grabber beside them (its type turned to `holder`, a zz_ creature), the
/// struggle's check (`hold/struggle/player`) rigged to the natural roll `natural`, and a step
/// west tried: the world, what the step took, what was said since, and where the player stood.
fn struggled(holder: &str, natural: i32) -> (World, Outcome, Vec<String>, Pos) {
    let mut w = world();
    let g = grabber(&w);
    let kind = w.content().creature_id(holder).expect(holder);
    w.edit_actor(g).expect("grabber").creature = kind;
    let start = w.player_pos();
    grab(&mut w, Some(g));
    crate::test_support::rig(&mut w, "hold/struggle/player", |r| {
        crate::combat::roll_natural(r) == natural
    });
    let turn = w.state.turn;
    let outcome = w.apply(&Action::Move(Dir::W));
    // What was said since (a repeat is logged again at its latest turn).
    let said: Vec<String> = (w.messages().iter())
        .filter(|m| m.turn >= turn)
        .map(|m| m.text.clone())
        .collect();
    (w, outcome, said, start)
}

/// A holder's grip stands before the hold's own; bonds are Strength against their `escape`; what
/// is neither is no struggle.
#[test]
fn the_odds_of_a_struggle_are_the_grips_or_the_bonds() {
    let mut w = world();
    let content = w.content().clone();
    let (g, clutcher) = (grabber(&w), content.creature_id("zz_clutcher"));
    let hold = (content.status(held(&w)).hold).expect("held is a hold");
    let id = |name: &str| content.status_id(name).expect(name);
    let webs = content.status(id("webbed")).escape.expect("bonds");
    let strength = crate::stats::Stat::Strength;
    for (status, holder, odds) in [
        (
            held(&w),
            content.creature_id("zz_grabber"),
            Some((hold.check, 40)),
        ),
        (held(&w), clutcher, Some((hold.check, hold.difficulty))),
        (held(&w), None, Some((hold.check, hold.difficulty))),
        (id("webbed"), None, Some((strength, webs))),
        (id("silenced"), None, None),
    ] {
        if let Some(kind) = holder {
            w.edit_actor(g).expect("grabber").creature = kind;
        }
        let mut me = w.state.player().clone();
        let by = holder.map(|_| g);
        (me.edit(&content).effects).add(status, content.status(status), 1, by);
        let odds = odds.map(|(stat, difficulty)| (me.check_modifier(&content, stat), difficulty));
        assert_eq!(w.struggle_odds(&me, status), odds, "{status:?} {holder:?}");
    }
}

/// The natural roll that makes (`made`) the player's struggle against the hold's own grip at its
/// edge, or fails it by one.
fn own_grip_edge(made: bool) -> i32 {
    let w = world();
    let hold = (w.content().status(held(&w)).hold).expect("held is a hold");
    let modifier = w.state.player().check_modifier(w.content(), hold.check);
    crate::test_support::edge(made, modifier, hold.difficulty)
}

#[test]
fn a_struggle_made_against_the_holds_own_grip_breaks_free_and_steps() {
    let (w, _, said, start) = struggled("zz_clutcher", own_grip_edge(true));
    assert_eq!(w.player_pos(), start.step(Dir::W));
    assert!(hold(&w).is_none());
    assert!(
        said.contains(&"You break free of the clutcher.".to_string()),
        "{said:?}"
    );
}

#[test]
fn a_struggle_failed_costs_the_turn_and_holds_fast() {
    let (w, outcome, said, start) = struggled("zz_clutcher", own_grip_edge(false));
    assert_eq!(w.player_pos(), start);
    assert!(outcome.took_turn);
    assert!(hold(&w).is_some());
    let fast = "You struggle, but the clutcher holds you fast.".to_string();
    assert!(said.contains(&fast), "{said:?}");
}

/// A holder's grip is the difficulty, not the hold's own: the roll that breaks the clutcher's
/// leaves the grabber's 40 fast, and so does the highest.
#[test]
fn a_grip_of_forty_holds_where_the_holds_own_would_break() {
    for natural in [own_grip_edge(true), crate::combat::HIGHEST] {
        let (w, _, said, start) = struggled("zz_grabber", natural);
        assert_eq!(w.player_pos(), start, "{natural}");
        let fast = "You struggle, but the grabber holds you fast.".to_string();
        assert!(said.contains(&fast), "{natural}: {said:?}");
    }
}

#[test]
fn an_attack_while_held_is_no_struggle() {
    let mut w = world();
    let g = grabber(&w);
    grab(&mut w, Some(g));
    let before = w.player_pos();
    w.apply(&Action::Move(Dir::E));
    assert_eq!(w.player_pos(), before);
    assert!(!messages(&w).iter().any(|m| m.contains("struggle")));
}

/// The holder is the hold's cause, saved with it.
#[test]
fn holds_replay_and_are_saved() {
    let (held, loaded) = replays_and_saves(fresh(), "wait*4 move:W*2 wait*2");
    let g = grabber(&held);
    assert!(
        matches!(hold(&loaded), Some((_, Some(by))) if by == g),
        "{:?}",
        messages(&held)
    );
}

/// The grabber under `status`, its struggle (`hold/struggle/<it>`) rigged to be `made` at its edge
/// or failed by one, as it plans a step: whether the step goes ahead, the status left, and the
/// world.
fn creature_struggles(status: &str, made: bool) -> (bool, bool, World) {
    let mut w = world();
    let g = grabber(&w);
    let id = self::status(&w, status);
    w.perceive(&mut Vec::new());
    // By nobody: the status's own difficulty.
    w.afflict(g, id, 5, None, &mut Vec::new());
    let me = &w.state.actors[&g];
    let (modifier, difficulty) = w.struggle_odds(me, id).expect("a struggle");
    let label = format!("hold/struggle/{}", w.state.actors.key(g));
    rig_check(&mut w, &label, modifier, difficulty, made);
    let step = Plan::Step(Dir::E);
    let plan = w.struggle_first(g, step, &mut Vec::new());
    assert!(plan == step || plan == Plan::Wait, "{plan:?}");
    let left = w.state.actors[&g].effects.has(id);
    (plan == step, left, w)
}

#[test]
fn a_held_or_webbed_creature_struggles_by_the_players_check() {
    for status in ["webbed", "held"] {
        let (steps, left, mut w) = creature_struggles(status, true);
        assert_eq!((steps, left), (true, false), "{status}");
        w.say_news();
        let said = messages(&w);
        let free = |m: &String| m.starts_with("The grabber breaks free.");
        assert!(said.iter().any(free), "{status}: {said:?}");
        let (steps, left, _) = creature_struggles(status, false);
        assert_eq!((steps, left), (false, true), "{status}");
    }
}

/// Waiting or fighting is no struggle: no draw, the plan stands.
#[test]
fn a_held_creature_that_waits_does_not_struggle() {
    let mut w = world();
    let g = grabber(&w);
    afflict(&mut w, g, "held", 5);
    let before = draws(&w);
    let plan = w.struggle_first(g, Plan::Wait, &mut Vec::new());
    assert_eq!((plan, draws(&w)), (Plan::Wait, before));
}

/// A hold stops the feet, not the hands: the held open the door beside them and stay held, a
/// creature as the player does. The engulfed and the swallowed, their struggle failed, reach none.
#[test]
fn the_held_open_a_door_and_the_swallowed_do_not() {
    for (name, opens) in [
        ("held", true),
        ("webbed", true),
        ("engulfed", false),
        ("swallowed", false),
    ] {
        for (who, dir) in [("player", Dir::W), ("kobold", Dir::E)] {
            let mut w = scene("######\n#+@k+#\n######\n")
                .legend('k', "creature = \"kobold\"")
                .world();
            let player = who == "player";
            let id = match player {
                true => w.state.player,
                false => crate::test_support::actor_at(&w, 3, 1),
            };
            let bonds = status(&w, name);
            afflict(&mut w, id, name, 5);
            let me = &w.state.actors[&id];
            let door = me.pos.step(dir);
            let (modifier, difficulty) = w.struggle_odds(me, bonds).expect("a struggle");
            let label = format!("hold/struggle/{}", w.state.actors.key(id));
            rig_check(&mut w, &label, modifier, difficulty, false);
            if player {
                w.apply(&Action::Move(dir));
            } else {
                let plan = w.struggle_first(id, Plan::Step(dir), &mut Vec::new());
                w.carry_out(id, plan, &mut Vec::new());
            }
            let open = (w.content().terrain(w.state.current().terrain[door])).is_open_door();
            let left = w.state.actors[&id].effects.has(bonds);
            assert_eq!((open, left), (opens, true), "{who}, {name}");
        }
    }
}
