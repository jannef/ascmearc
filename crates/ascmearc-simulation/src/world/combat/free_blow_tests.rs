//! Free blows in the world: a cleave after a kill (the next hostile
//! clockwise, one an attack, more with great cleave), a riposte after a blow the Parry turned
//! (never answered by another), an opportunist's blow at a hostile stepping away (before it
//! steps), the player's blows in another's turn said after what they answer, and none of it
//! drawing or changing anything while the switches are off or the triggers do not fire.

use super::hands::Bash;
use crate::action::AttackKind;
use crate::combat::{Attack, Profile};
use crate::object::Stack;
use crate::test_support::{
    Rolled, Scene, actor_at, blow_label, drawing, hp_lost, object, rig_blow, rig_each, rig_hits,
    rig_trial, said, said_in_order, scene, spoken, times_said_part, weapon_values, wear,
};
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
fn arm(w: &mut World, id: &str) {
    let (player, stack) = (w.state.player, Stack::one(object(w, id)));
    wear(w, player, stack);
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

/// The player with the axe in the [`RING`], their free blows `free`, their next blow at each rat
/// rigged to a sure hit, or the one east to a miss: the world, and the rats to the `ways` of them.
fn in_the_ring(free: FreeBlows, hit: bool, ways: &[Dir]) -> (World, Vec<ActorId>) {
    let mut w = world(RING);
    arm(&mut w, "fb_axe");
    let (player, here) = (w.player_id(), w.player_pos());
    switch(&mut w, player, |f| *f = free);
    let rat = |dir: &Dir| {
        let at = here.step(*dir);
        actor_at(&w, at.x, at.y)
    };
    let labels = [Dir::E, Dir::SE, Dir::S].map(|dir| blow_label(&w, player, rat(&dir)));
    let rats = ways.iter().map(&rat).collect();
    // A sure hit, a critical or not: any kills a rat.
    let sure = |r: &mut crate::rng::Rng| crate::combat::roll_natural(r) >= crate::combat::SURE_HIT;
    let miss = |r: &mut crate::rng::Rng| Rolled::Miss.rolls(r);
    let [a, b, c] = &labels;
    if hit {
        rig_each(&mut w, &[(a, &sure), (b, &sure), (c, &sure)]);
    } else {
        rig_each(&mut w, &[(a, &miss)]);
    }
    (w, rats)
}

const CLEAVE: FreeBlows = FreeBlows {
    cleave: true,
    great_cleave: false,
    riposte: false,
    opportunist: false,
    flurry: false,
    gatekeeper: false,
};
const GREAT_CLEAVE: FreeBlows = FreeBlows {
    great_cleave: true,
    ..CLEAVE
};

#[test]
fn a_cleave_turns_to_the_next_hostile_clockwise_after_a_kill() {
    for (free, way, struck) in [
        (FreeBlows::default(), Dir::E, &[Dir::E][..]),
        (CLEAVE, Dir::E, &[Dir::E, Dir::SE]),
        // Past the gardener south-west, no enemy.
        (CLEAVE, Dir::S, &[Dir::S, Dir::E]),
        // On while the blows kill.
        (GREAT_CLEAVE, Dir::E, &[Dir::E, Dir::SE, Dir::S]),
    ] {
        let (mut w, rats) = in_the_ring(free, true, struck);
        let outcome = w.apply(&Action::Move(way));
        assert_eq!(struck_by(&outcome, w.player_id()), rats, "{free:?} {way:?}");
        // Each said as it is struck, and all in one action's time.
        assert_eq!(times_said_part(&w, "dies"), struck.len());
        assert_eq!(outcome.elapsed, Duration::seconds(6));
    }
}

#[test]
fn a_cleave_needs_a_kill() {
    // The kobold east stands: no cleave at the rats.
    let mut w = world("#####\n#...#\n#.@k#\n#.rr#\n#####\n");
    arm(&mut w, "fb_axe");
    let (player, kobold) = (w.player_id(), actor_at(&w, 3, 2));
    switch(&mut w, player, |f| f.great_cleave = true);
    rig_blow(&mut w, (player, kobold), Rolled::Hit);
    let outcome = w.apply(&Action::Move(Dir::E));
    assert_eq!(struck_by(&outcome, player), [kobold]);
}

#[test]
fn a_kick_that_kills_cleaves_as_a_blow_does() {
    for (hit, struck) in [(true, &[Dir::E, Dir::SE][..]), (false, &[Dir::E])] {
        let (mut w, rats) = in_the_ring(CLEAVE, hit, struck);
        let outcome = w.apply(&Action::Kick(Dir::E));
        assert_eq!(struck_by(&outcome, w.player_id()), rats, "hit: {hit}");
    }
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
    let kobold = actor_at(&w, 3, 1);
    switch(&mut w, player, |f| f.riposte = riposte);
    rig_trial(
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
    let duellist = actor_at(&w, 3, 1);
    hold(&mut w, duellist);
    switch(&mut w, player, |f| f.riposte = true);
    switch(&mut w, duellist, |f| f.riposte = true);
    rig_trial(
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
    let kobold = actor_at(&w, 3, 2);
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
    let kobold = actor_at(&w, 3, 2);
    switch(&mut w, player, |f| f.opportunist = true);
    w.state.actors.get_mut(&kobold).expect("kobold").hp = 1;
    rig_blow(&mut w, (player, kobold), Rolled::Hit);
    w.step_or_wait(kobold, Dir::E, &mut Vec::new());
    assert!(!w.state.actors.contains_key(&kobold), "the blow killed it");
}

#[test]
fn the_player_strikes_a_hostile_stepping_away_and_says_it_last() {
    let mut w = world("######\n#....#\n#.@k.#\n#....#\n######\n");
    arm(&mut w, "fb_axe");
    let player = w.player_id();
    let kobold = actor_at(&w, 3, 2);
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
    let elemental = actor_at(&w, 3, 1);
    w.state.actors.get_mut(&elemental).expect("there").hp = 1;
    rig_trial(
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
    weapon_values(&mut w, player, &[("bows", 50)]);
    throes_follow_the_free_kill(w);
}

#[test]
fn a_free_blow_is_said_before_the_rage_it_provokes_is_mastered() {
    // The kobold's cloak burns the player for a third of their hit points.
    let mut w = yard("######\n#....#\n#.@k.#\n#....#\n######\n")
        .start("hp = 6")
        .world();
    arm(&mut w, "fb_axe");
    let (player, kobold) = (w.player_id(), actor_at(&w, 3, 2));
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
    rig_trial(&mut w, leaves, |w, ()| {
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
    let kobold = actor_at(&w, 3, 2);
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
    let kobold = actor_at(&w, 4, 2);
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
fn the_gatekeepers_gift_strikes_at_its_stances_odds() {
    use crate::content::CombatStance as S;
    let mut w = world("#######\n#.....#\n#.@k..#\n#.....#\n#######\n");
    arm(&mut w, "fb_axe");
    let (player, kobold) = (w.player_id(), actor_at(&w, 3, 2));
    w.player_takes("gatekeeper", None);
    let mods = w.state.player().talent_mods(&w.content);
    let one_in = mods.offence.gatekeeper_one_in.expect("a chance");
    let mut chances = Vec::new();
    for stance in [
        S::Coward,
        S::Defensive,
        S::Neutral,
        S::Aggressive,
        S::Frenzy,
    ] {
        w.player_mut().stance = stance;
        let (odds, of) = w.gatekeeper_odds(w.state.player()).expect("the gift");
        chances.push(odds);
        // One in the gift's, by the stance's percent, at most always.
        let percent = w.content.stance_def(stance).gatekeeper;
        assert_eq!(odds * one_in * 100, (of * percent).min(of * one_in * 100));
        // Its draw of the approach, one under the odds and one on them.
        let label = format!(
            "gatekeeper/{}/{}/{}",
            player.0,
            kobold.0,
            w.state.time.seconds()
        );
        for draw in [odds - 1, odds].into_iter().filter(|&d| d < of) {
            let mut twin = w.clone();
            twin.state.seed = crate::test_support::rig_seed(&label, |r| r.below(of) == draw);
            let mut events = Vec::new();
            twin.step_up(kobold, Pos::new(5, 2), &mut events);
            assert_eq!(
                !events.is_empty(),
                draw < odds,
                "{stance}: {draw} of {odds} in {of}"
            );
        }
        assert_eq!(odds == of, stance == S::Frenzy, "only a frenzy is sure");
    }
    assert!(
        chances.is_sorted_by(|a, b| a < b),
        "bolder, likelier: {chances:?}"
    );
}

#[test]
fn a_hostile_walking_up_to_the_gatekeeper_takes_its_blow() {
    // The kobold hunts the player from three cells away: it comes, and is struck as it comes.
    let mut w = world("#######\n#.....#\n#.@..k#\n#.....#\n#######\n");
    arm(&mut w, "fb_axe");
    let player = w.player_id();
    switch(&mut w, player, |f| f.gatekeeper = true);
    let kobold = actor_at(&w, 5, 2);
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
    let (player, kobold) = (w.player_id(), actor_at(&w, 3, 2));
    switch(&mut w, player, |f| f.opportunist = true);
    // The blow is no event of theirs: they see neither it nor the kobold.
    rig_trial(
        &mut w,
        |w| {
            for _ in 0..3 {
                w.apply(&Action::Wait);
            }
        },
        |w, ()| hp_lost(w, kobold) > 0,
    );
    for _ in 0..3 {
        w.apply(&Action::Wait);
    }
    assert!(hp_lost(&w, kobold) > 0, "struck as it walked away");
    assert!(times_said_part(&w, "something") > 0, "{:#?}", said(&w));
}

/// The player (an axe) bumps the stand-in, which never acts of its own and never dies, three
/// times, every switch on when `on`: no trigger can fire.
fn bumped(on: bool) -> World {
    let mut w = world("#####\n#.@c#\n#####\n");
    arm(&mut w, "fb_axe");
    let player = w.player_id();
    let stand_in = actor_at(&w, 3, 1);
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
