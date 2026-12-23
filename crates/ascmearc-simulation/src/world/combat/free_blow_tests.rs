//! Free blows in the world: a cleave after a kill (the next hostile
//! clockwise, one an attack, more with great cleave), a riposte after a blow the Parry turned
//! (never answered by another), an opportunist's blow at a hostile stepping away (before it
//! steps), the player's blows in another's turn said after what they answer, and none of it
//! drawing or changing anything while the switches are off or the triggers do not fire.

use super::hands::Bash;
use crate::action::AttackKind;
use crate::combat::{Attack, Profile};
use crate::equipment;
use crate::test_support::spoken;
use crate::test_support::{Scene, drawing, rig_hits, scene};
use crate::test_support::{said, said_in_order};
use crate::world::*;

/// The bash with its chance, after a first blow that hit or not, its draw (`None`: it must not
/// ask for one) and whether it follows.
#[test]
fn a_bash_follows_a_hit_by_its_chance() {
    let blow = (0, Profile::bare(&Attack::unarmed(None)));
    for (chance, hit, drawn, follows) in [
        (30, true, Some(29), true),
        (30, true, Some(30), false),
        (100, true, Some(99), true),
        (30, false, None, false),
        (0, true, None, false),
    ] {
        let bash = Bash {
            blow: blow.clone(),
            chance,
        };
        let rng = || drawing("bash", &[(100, drawn.expect("no draw to make"))]);
        let struck = bash.follows(hit, rng);
        assert_eq!(
            struck.is_some(),
            follows,
            "{chance} %, hit: {hit}, {drawn:?}"
        );
    }
}

const FACTIONS: &str = r##"
[[faction]]
id = "fb_folk"
name = "folk"
"##;

// Rats die of any hit; the kobold stands for as long as it takes; the duellist parries; the
// stand-in never acts of its own (`hold`); the gardener is no one's enemy.
const CREATURES: &str = r##"
[[creature]]
id = "fb_rat"
name = "rat"
glyph = "r"
fg = "#806040"
weight = 300
faction = "vermin"
stats = { toughness = 1 }

[[creature]]
id = "fb_kobold"
name = "kobold"
glyph = "k"
fg = "#c08040"
weight = 25000
faction = "vermin"
base_hp = 1000
# A blow a turn: bare hands are quicker than a turn (#2845), and the riposte tests count one.
attack_cost = 1000

[[creature]]
id = "fb_stand_in"
name = "stand-in"
glyph = "c"
fg = "#c08040"
weight = 25000
faction = "vermin"
base_hp = 1000

[[creature]]
id = "fb_gardener"
name = "gardener"
glyph = "g"
fg = "#40c040"
weight = 60000
faction = "fb_folk"
base_hp = 1
"##;

// The axe never misses but on a fumble; the foil parries nearly everything.
const OBJECTS: &str = r##"
[[object]]
id = "fb_axe"
name = "axe"
glyph = ")"
fg = "#c0c0c0"
class = "melee_weapons"
materials = ["steel"]
weight = 1000
value = 0
slot = "main_hand"
damage = "1d6"
to_hit = 20
category = "long_blades"

[[object]]
id = "fb_foil"
name = "foil"
glyph = ")"
fg = "#c0c0c0"
class = "melee_weapons"
materials = ["steel"]
weight = 500
value = 0
slot = "main_hand"
damage = "1d2"
parry = 20
category = "long_blades"
"##;

/// `map` on the built-in content with the fixtures above, marks worth whole (so a blow's marks
/// are its earned marks); the player has a thousand hit points.
fn yard(map: &str) -> Scene {
    (scene(map.trim_end()).without_hunger().whole_weapon_marks())
        .without_noticing()
        .without_hearing_checks()
        .legend('r', "creature = \"fb_rat\"")
        .legend('k', "creature = \"fb_kobold\"")
        .legend(
            'K',
            "creature = \"fb_kobold\", carry = [\"fb_foil\"], wield = [\"fb_foil\"]",
        )
        .legend(
            'c',
            "creature = \"fb_stand_in\", carry = [\"fb_foil\"], wield = [\"fb_foil\"]",
        )
        .legend('g', "creature = \"fb_gardener\"")
        .legend('F', "creature = \"fire_elemental\"")
        .legend('p', "creature = \"fb_kobold\", route = \"E1 W1\"")
        .file("data/factions/zz_fb.toml", FACTIONS)
        .file("data/creatures/zz_fb.toml", CREATURES)
        .file("data/objects/zz_fb.toml", OBJECTS)
}

fn world(map: &str) -> World {
    yard(map).world()
}

/// The player wields `object`.
fn arm(w: &mut World, object: &str) {
    let content = w.content().clone();
    let player = w.state.player;
    let me = w.state.actors.get_mut(&player).expect("the player");
    let object = content.object_id(object).expect("an object");
    me.edit(&content)
        .inventory
        .push(crate::object::Stack::new(object, 1), &content);
    let item = me.inventory.len() - 1;
    let slot = equipment::free_slot(&content, me.equipment(), object).expect("a free slot");
    me.edit(&content).inventory.put_on(
        &equipment::slots_taken(&content, object, slot),
        item,
        &content,
    );
}

/// Switches actor `id`'s free blows as `set` does.
fn switch(w: &mut World, id: ActorId, set: impl FnOnce(&mut FreeBlows)) {
    set(&mut w
        .state
        .actors
        .get_mut(&id)
        .expect("the actor")
        .rare_mut()
        .free_blows);
}

/// Who stands at (`x`, `y`).
fn at(w: &World, x: i32, y: i32) -> ActorId {
    let level = &w.state.current().record.id;
    w.state.actor_at(level, Pos::new(x, y)).expect("someone").id
}

/// Holds actor `id` still: its energy so far below 0 that it never acts of its own in a test
/// (a free blow still answers for it).
fn hold(w: &mut World, id: ActorId) {
    w.state.actors.get_mut(&id).expect("there").energy = i64::MIN / 4;
}

/// The melee blows in `outcome`: who struck whom, in order.
fn blows(outcome: &Outcome) -> Vec<(ActorId, ActorId)> {
    (outcome.events.iter())
        .filter_map(|e| match e {
            Event::Attacked {
                attacker,
                target,
                kind: AttackKind::Melee,
                ..
            } => Some((*attacker, *target)),
            _ => None,
        })
        .collect()
}

/// Whom actor `by` struck in melee in `outcome`, in order.
fn struck_by(outcome: &Outcome, by: ActorId) -> Vec<ActorId> {
    (blows(outcome).into_iter())
        .filter_map(|(a, t)| (a == by).then_some(t))
        .collect()
}

/// The melee blows in `outcome` with what came of each.
fn strikes(outcome: &Outcome) -> Vec<(ActorId, ActorId, Option<crate::combat::Strike>)> {
    (outcome.events.iter())
        .filter_map(|e| match e {
            Event::Attacked {
                attacker,
                target,
                kind: AttackKind::Melee,
                strike,
                ..
            } => Some((*attacker, *target, *strike)),
            _ => None,
        })
        .collect()
}

/// Rats east, south-east, and south of the player, and a gardener south-west.
const RING: &str = "#####\n#...#\n#.@r#\n#grr#\n#####\n";

#[test]
fn a_cleave_turns_to_the_next_hostile_clockwise_after_a_kill() {
    let (east, south_east, south) = {
        let w = world(RING);
        (at(&w, 3, 2), at(&w, 3, 3), at(&w, 2, 3))
    };
    let gardener = at(&world(RING), 1, 3);
    // Without the switch: one blow, the rat east dies, nothing more.
    let mut w = world(RING);
    arm(&mut w, "fb_axe");
    let player = w.player_id();
    let outcome = w.apply(&Action::Move(Dir::E));
    assert_eq!(struck_by(&outcome, player), [east]);
    // Cleave: the next hostile clockwise from where it fell, the rat south-east; one only.
    let mut w = world(RING);
    arm(&mut w, "fb_axe");
    switch(&mut w, player, |f| f.cleave = true);
    let outcome = w.apply(&Action::Move(Dir::E));
    assert_eq!(struck_by(&outcome, player), [east, south_east]);
    assert!(w.state.actors.contains_key(&south));
    // Each said as it is struck: two blows, two deaths.
    let deaths = said(&w).iter().filter(|m| m.contains("dies")).count();
    assert_eq!(deaths, 2, "{:#?}", said(&w));
    // From the south, clockwise passes the gardener (no enemy) and comes to the east.
    let mut w = world(RING);
    arm(&mut w, "fb_axe");
    switch(&mut w, player, |f| f.cleave = true);
    let outcome = w.apply(&Action::Move(Dir::S));
    assert_eq!(struck_by(&outcome, player), [south, east]);
    // Great cleave: on while the blows kill, all three rats, never the gardener.
    let mut w = world(RING);
    arm(&mut w, "fb_axe");
    switch(&mut w, player, |f| f.great_cleave = true);
    let outcome = w.apply(&Action::Move(Dir::E));
    assert_eq!(struck_by(&outcome, player), [east, south_east, south]);
    assert!(w.state.actors.contains_key(&gardener));
    // All in one action's time.
    assert_eq!(outcome.elapsed, Duration::seconds(6));
}

#[test]
fn a_cleave_needs_a_kill_and_follows_a_kick_too() {
    // The kobold east stands: no cleave at the rats.
    let mut w = world("#####\n#...#\n#.@k#\n#.rr#\n#####\n");
    arm(&mut w, "fb_axe");
    let player = w.player_id();
    switch(&mut w, player, |f| f.great_cleave = true);
    let kobold = at(&w, 3, 2);
    let outcome = w.apply(&Action::Move(Dir::E));
    assert_eq!(struck_by(&outcome, player), [kobold]);
    // A kick that kills cleaves as a blow does.
    let mut w = world(RING);
    arm(&mut w, "fb_axe");
    switch(&mut w, player, |f| f.cleave = true);
    let (east, south_east) = (at(&w, 3, 2), at(&w, 3, 3));
    let mut cleaved = false;
    for _ in 0..4 {
        if !w.state.actors.contains_key(&east) {
            break;
        }
        let outcome = w.apply(&Action::Kick(Dir::E));
        let struck = struck_by(&outcome, player);
        if w.state.actors.contains_key(&east) {
            assert_eq!(struck, [east], "a kick that misses gives nothing");
        } else {
            assert_eq!(struck, [east, south_east]);
            cleaved = true;
        }
    }
    assert!(cleaved);
}

const PARRY: Option<crate::combat::Strike> = Some(crate::combat::Strike::Missed {
    by: Some(crate::combat::Category::Parry),
});

/// The player with a foil beside a kobold (east), the riposte switched on when `riposte`, and
/// the seed rigged so that the kobold's first blow in the next wait comes to what `parried`
/// says (turned by the player's Parry, or anything else): the world and the kobold.
fn kobold_strikes(riposte: bool, parried: bool) -> (World, ActorId) {
    let mut w = world("#####\n#.@k#\n#####\n");
    arm(&mut w, "fb_foil");
    let player = w.player_id();
    let kobold = at(&w, 3, 1);
    switch(&mut w, player, |f| f.riposte = riposte);
    crate::test_support::rig_trial(
        &mut w,
        |w| w.apply(&Action::Wait),
        |_, out| match strikes(&out).first() {
            Some(&(by, _, strike)) => by == kobold && (strike == PARRY) == parried,
            None => false,
        },
    );
    (w, kobold)
}

#[test]
fn without_the_switch_a_parried_blow_goes_unanswered() {
    let (mut w, kobold) = kobold_strikes(false, true);
    let player = w.player_id();
    let outcome = w.apply(&Action::Wait);
    assert_eq!(blows(&outcome), [(kobold, player)]);
}

#[test]
fn a_riposte_answers_a_blow_the_parry_turned() {
    let (mut w, kobold) = kobold_strikes(true, true);
    let player = w.player_id();
    let outcome = w.apply(&Action::Wait);
    assert_eq!(blows(&outcome), [(kobold, player), (player, kobold)]);
}

#[test]
fn a_riposte_is_said_after_the_parry() {
    let (mut w, _) = kobold_strikes(true, true);
    w.apply(&Action::Wait);
    let log = said(&w);
    let parried = log.iter().rposition(|m| m.contains("parry"));
    let back = (log.iter())
        .rposition(|m| m.starts_with("You hit the kobold") || m.starts_with("You miss"));
    assert!(parried < back && parried.is_some(), "{log:#?}");
}

#[test]
fn a_blow_the_parry_did_not_turn_is_not_riposted() {
    let (mut w, kobold) = kobold_strikes(true, false);
    let player = w.player_id();
    let outcome = w.apply(&Action::Wait);
    assert_eq!(blows(&outcome), [(kobold, player)]);
}

#[test]
fn a_riposte_trains_the_weapon_skill_as_any_blow() {
    let (mut w, _) = kobold_strikes(true, true);
    let blades = (w.content().weapon_skills().id("long_blades")).expect("a skill");
    let before = w.state.player().weapon_skills.get(blades);
    rig_hits(&mut w, "wait");
    w.apply(&Action::Wait);
    assert!(w.state.player().weapon_skills.get(blades) != before);
}

/// The player (foil, riposte on) bumps the duellist (foil, riposte on, never acting of its
/// own), the seed rigged so that the duellist parries the blow, and the player parries its
/// riposte when `both`.
fn duel(both: bool) -> (World, ActorId) {
    let mut w = world("#####\n#.@c#\n#####\n");
    arm(&mut w, "fb_foil");
    let player = w.player_id();
    let duellist = at(&w, 3, 1);
    hold(&mut w, duellist);
    switch(&mut w, player, |f| f.riposte = true);
    switch(&mut w, duellist, |f| f.riposte = true);
    crate::test_support::rig_trial(
        &mut w,
        |w| w.apply(&Action::Move(Dir::E)),
        |_, out| {
            let struck = strikes(&out);
            struck.first().is_some_and(|s| s.2 == PARRY)
                && (!both
                    || struck
                        .get(1)
                        .is_some_and(|s| s.0 == duellist && s.2 == PARRY))
        },
    );
    (w, duellist)
}

#[test]
fn a_creature_ripostes_a_blow_it_parried() {
    let (mut w, duellist) = duel(false);
    let player = w.player_id();
    let outcome = w.apply(&Action::Move(Dir::E));
    assert_eq!(
        blows(&outcome)[..2],
        [(player, duellist), (duellist, player)]
    );
}

#[test]
fn a_riposte_parried_is_never_answered() {
    let (mut w, duellist) = duel(true);
    let player = w.player_id();
    let outcome = w.apply(&Action::Move(Dir::E));
    assert_eq!(blows(&outcome), [(player, duellist), (duellist, player)]);
}

#[test]
fn the_opportunist_strikes_a_hostile_stepping_away_before_it_steps() {
    let mut w = world("######\n#....#\n#.@k.#\n#....#\n######\n");
    let player = w.player_id();
    let kobold = at(&w, 3, 2);
    switch(&mut w, kobold, |f| f.opportunist = true);
    // A step still beside it gives nothing.
    let outcome = w.apply(&Action::Move(Dir::N));
    let moved = outcome
        .events
        .iter()
        .position(|e| matches!(e, Event::ActorMoved { actor, .. } if *actor == player))
        .expect("the player moved");
    assert!(
        !(outcome.events[..moved].iter())
            .any(|e| matches!(e, Event::Attacked { attacker, .. } if *attacker == kobold))
    );
    // A step out of its reach (it stood and fought): it strikes first.
    assert_eq!(w.state.player().pos, Pos::new(2, 1));
    assert_eq!(w.state.actors[&kobold].pos, Pos::new(3, 2));
    let outcome = w.apply(&Action::Move(Dir::W));
    match outcome.events.first() {
        Some(Event::Attacked {
            attacker, target, ..
        }) => assert_eq!((*attacker, *target), (kobold, player)),
        other => panic!("{other:?}"),
    }
    assert!(
        (outcome.events.iter())
            .any(|e| matches!(e, Event::ActorMoved { actor, .. } if *actor == player))
    );
}

#[test]
fn a_creature_struck_down_stepping_away_is_dead_and_its_turn_goes_on() {
    // Regression: the blow removes the actor, and the step was priced as a blocked one.
    let mut w = world("######\n#....#\n#.@k.#\n#....#\n######\n");
    arm(&mut w, "fb_axe");
    let player = w.player_id();
    let kobold = at(&w, 3, 2);
    switch(&mut w, player, |f| f.opportunist = true);
    w.state.actors.get_mut(&kobold).expect("kobold").hp = 1;
    crate::test_support::rig_blow(&mut w, (player, kobold), crate::test_support::Rolled::Hit);
    w.step_or_wait(kobold, Dir::E, &mut Vec::new());
    assert!(!w.state.actors.contains_key(&kobold), "the blow killed it");
}

#[test]
fn the_player_strikes_a_hostile_stepping_away_and_says_it_last() {
    let mut w = world("######\n#....#\n#.@k.#\n#....#\n######\n");
    arm(&mut w, "fb_axe");
    let player = w.player_id();
    let kobold = at(&w, 3, 2);
    // The kobold steps east, out of the player's reach: without the switch, nothing.
    let mut events = Vec::new();
    assert!(w.step_away(kobold, Pos::new(4, 2), &mut events));
    assert!(events.is_empty());
    switch(&mut w, player, |f| f.opportunist = true);
    // A step that stays beside the player: nothing.
    assert!(w.step_away(kobold, Pos::new(3, 1), &mut events));
    assert!(events.is_empty());
    // Out of reach: the blow, its words held for the news (said after the turn's reports).
    let before = w.messages().len();
    assert!(w.step_away(kobold, Pos::new(4, 2), &mut events));
    assert!(matches!(
        events.first(),
        Some(Event::Attacked { attacker, target, .. }) if (*attacker, *target) == (player, kobold)
    ));
    assert_eq!(w.messages().len(), before, "nothing said yet");
    assert!(
        spoken(&w, &w.action.news)
            .iter()
            .any(|m| m.contains("kobold")),
        "{:?}",
        w.action.news
    );
    w.say_news();
    assert!(said(&w).iter().any(|m| m.starts_with("You hit the kobold")));
}

/// The player waits, and their free blow kills the elemental, at 1 hit point: its throes are
/// said after the blow.
fn throes_follow_the_free_kill(mut w: World) {
    let elemental = at(&w, 3, 1);
    w.state.actors.get_mut(&elemental).expect("there").hp = 1;
    crate::test_support::rig_trial(
        &mut w,
        |w| w.apply(&Action::Wait),
        |w, _| !w.state.actors.contains_key(&elemental),
    );
    w.apply(&Action::Wait);
    said_in_order(&w, "The fire elemental dies.", "comes apart in flame");
}

#[test]
fn a_ripostes_kill_is_said_before_the_death_throes() {
    let mut w = world("#####\n#.@F#\n#####\n");
    arm(&mut w, "fb_foil");
    let player = w.player_id();
    switch(&mut w, player, |f| f.riposte = true);
    throes_follow_the_free_kill(w);
}

#[test]
fn a_point_blank_shots_kill_is_said_before_the_death_throes() {
    let mut w = world("#####\n#@.F#\n#####\n");
    arm(&mut w, "short_bow");
    arm(&mut w, "arrow");
    let player = w.player_id();
    super::weapon_ability_tests::values(&mut w, player, &[("bows", 50)]);
    throes_follow_the_free_kill(w);
}

#[test]
fn a_free_blow_is_said_before_the_rage_it_provokes_is_mastered() {
    // The kobold's cloak burns the player for a third of their hit points.
    let mut w = yard("######\n#....#\n#.@k.#\n#....#\n######\n")
        .start("hp = 6")
        .world();
    arm(&mut w, "fb_axe");
    let (player, kobold) = (w.player_id(), at(&w, 3, 2));
    switch(&mut w, player, |f| f.opportunist = true);
    let content = w.content().clone();
    w.player_mut().take_talent(&content, "rage", None);
    let cloak = content.status_id("fire_cloaked").expect("a cloak");
    w.afflict(kobold, cloak, 1, None, &mut Vec::new());
    let leaves = |w: &mut World| {
        w.step_away(kobold, Pos::new(4, 2), &mut Vec::new());
        w.say_news();
    };
    let mastered = "Your blood rises, but you master it.";
    crate::test_support::rig_trial(&mut w, leaves, |w, ()| {
        said(w).iter().any(|m| m == mastered)
    });
    leaves(&mut w);
    said_in_order(&w, "You hit the kobold", mastered);
}

#[test]
fn a_free_blow_keeps_the_lines_held_around_it() {
    let mut w = world("######\n#....#\n#.@k.#\n#....#\n######\n");
    arm(&mut w, "fb_axe");
    let player = w.player_id();
    let kobold = at(&w, 3, 2);
    switch(&mut w, player, |f| f.opportunist = true);
    w.action.held = Some(vec![crate::msg::health::BREAK_FREE.into()]);
    assert!(w.step_away(kobold, Pos::new(4, 2), &mut Vec::new()));
    assert!(!w.action.news.is_empty(), "the blow was struck");
    assert_eq!(w.action.held.map(|held| held.len()), Some(1));
}

#[test]
fn an_aside_holds_what_is_told_after_in_it() {
    // A far-off cast's lines, a burst's among them, are its own to note: none joins the news.
    let mut w = world("####\n#.@#\n####\n");
    w.action.news = vec![crate::msg::health::BREAK_FREE.into()];
    let lines = w.aside(|w| w.told_after(|w| w.say(crate::msg::classes::RAGE_MASTERED)));
    assert_eq!(spoken(&w, &lines), ["Your blood rises, but you master it."]);
    assert_eq!(w.action.news.len(), 1);
}

#[test]
fn the_gatekeeper_strikes_a_hostile_stepping_up_beside_it() {
    let mut w = world("#######\n#.....#\n#.@.k.#\n#.....#\n#######\n");
    arm(&mut w, "fb_axe");
    let player = w.player_id();
    let kobold = at(&w, 4, 2);
    let step = |w: &mut World, to: Pos| {
        let from = w.state.actors[&kobold].pos;
        w.state.actors.get_mut(&kobold).expect("the kobold").pos = to;
        let mut events = Vec::new();
        w.step_up(kobold, from, &mut events);
        events
    };
    // Up beside the player without the switch: nothing.
    assert!(step(&mut w, Pos::new(3, 2)).is_empty());
    step(&mut w, Pos::new(4, 2));
    switch(&mut w, player, |f| f.gatekeeper = true);
    // A step that stays out of reach: nothing.
    assert!(step(&mut w, Pos::new(4, 1)).is_empty());
    // Up beside: the blow.
    let events = step(&mut w, Pos::new(3, 1));
    assert!(matches!(
        events.first(),
        Some(Event::Attacked { attacker, target, .. }) if (*attacker, *target) == (player, kobold)
    ));
    // Already beside, a step that stays beside: nothing more.
    assert!(step(&mut w, Pos::new(3, 2)).is_empty());
}

#[test]
fn a_hostile_walking_up_to_the_gatekeeper_takes_its_blow() {
    // The kobold hunts the player from three cells away: it comes, and is struck as it comes.
    let mut w = world("#######\n#.....#\n#.@..k#\n#.....#\n#######\n");
    arm(&mut w, "fb_axe");
    let player = w.player_id();
    switch(&mut w, player, |f| f.gatekeeper = true);
    let kobold = at(&w, 5, 2);
    let mut struck = false;
    for _ in 0..6 {
        let outcome = w.apply(&Action::Wait);
        struck |= struck_by(&outcome, player).contains(&kobold);
    }
    assert!(struck, "{:#?}", said(&w));
}

#[test]
fn a_creature_walking_away_in_the_dark_takes_the_opportunists_blow() {
    // The kobold patrols east and back beside the player in the dark: it never sees them.
    let mut w = (yard("######\n#....#\n#.@p.#\n#....#\n######\n"))
        .level("ambient = [0, 0, 0, 0]")
        .world();
    arm(&mut w, "fb_axe");
    let player = w.player_id();
    let kobold = at(&w, 3, 2);
    let full = w.state.actors[&kobold].max_hp();
    switch(&mut w, player, |f| f.opportunist = true);
    for _ in 0..3 {
        w.apply(&Action::Wait);
    }
    assert!(
        w.state.actors[&kobold].hp < full,
        "struck as it walked away"
    );
    assert!(
        said(&w).iter().any(|m| m.contains("something")),
        "{:#?}",
        said(&w)
    );
}

/// The player (an axe) bumps the stand-in, which never acts of its own and never dies, three
/// times, every switch on when `on`: no trigger can fire.
fn bumped(on: bool) -> World {
    let mut w = world("#####\n#.@c#\n#####\n");
    arm(&mut w, "fb_axe");
    let player = w.player_id();
    let stand_in = at(&w, 3, 1);
    hold(&mut w, stand_in);
    if on {
        switch(&mut w, player, |f| {
            *f = FreeBlows {
                cleave: true,
                great_cleave: true,
                riposte: true,
                opportunist: true,
                flurry: true,
                gatekeeper: true,
            };
        });
    }
    for _ in 0..3 {
        w.apply(&Action::Move(Dir::E));
    }
    w
}

#[test]
fn switches_draw_nothing_until_their_triggers_fire() {
    let (off, mut on) = (bumped(false), bumped(true));
    assert_eq!(said(&off), said(&on));
    let player = on.player_id();
    switch(&mut on, player, |f| *f = FreeBlows::default());
    assert_eq!(off.state_hash(), on.state_hash());
}

#[test]
fn the_switches_are_hashed_state() {
    let mut w = world("#####\n#.@c#\n#####\n");
    let before = w.state_hash();
    let player = w.player_id();
    switch(&mut w, player, |f| f.riposte = true);
    assert_ne!(w.state_hash(), before);
}

#[test]
fn a_switch_on_round_trips() {
    let mut w = world("#####\n#.@c#\n#####\n");
    let player = w.player_id();
    switch(&mut w, player, |f| f.riposte = true);
    let json = serde_json::to_string(w.state.player()).expect("json");
    let back: Actor = serde_json::from_str(&json).expect("an actor");
    assert_eq!(back.rare().free_blows, w.state.player().rare().free_blows);
}
