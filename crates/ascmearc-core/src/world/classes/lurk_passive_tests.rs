//! Lurk, the thief's passive (#2662; `docs/design/stealth.md` §9.4, `thief.rs`): on a wait turn
//! it adds its Hide to stillness, and a hostile stepping up beside the waiting thief without
//! having noticed them takes one free sneak blow, at most one a turn; the blow makes it notice
//! them and ends a search. No ability, no status.

use crate::action::parse_actions;
use crate::content::ContentFiles;
use crate::stats::{AVERAGE, PerStat, Stats};
use crate::test_support::ungrade;
use crate::world::combat::notice;
use crate::world::*;

/// A dark corridor: the player at the west end, two kobolds at the east end.
const CORRIDOR: &str = "\
##############
#@..........k#
#...........k#
##############
";

/// The built-in content with [`CORRIDOR`] in the dark, the kobolds without their torches; every
/// actor even (every score average, no skill), the player with Lurk if `lurk`.
fn world(lurk: bool) -> World {
    let mut files = ContentFiles::builtin();
    let kobold = include_str!("../../../../../assets/data/creatures/kobold.toml");
    files.insert(
        "data/creatures/kobold.toml",
        &kobold.replacen("light = \"torch\"\n", "", 1),
    );
    files.insert(
        "levels/test_lurk_passive.toml",
        &format!(
            "name = \"Test\"\nambient = [0, 0, 0, 0]\nmap = '''\n{CORRIDOR}'''\n\
             [legend]\n\"@\" = {{ terrain = \"floor\", spawn = \"player\" }}\n\
             \"k\" = {{ terrain = \"floor\", creature = \"kobold\" }}\n"
        ),
    );
    files.insert(
        "scenarios/test_lurk_passive.toml",
        "name = \"T\"\nstart_level = \"test_lurk_passive\"\n",
    );
    let content = Arc::new(Content::load(&files).expect("fixture content is valid"));
    let mut w = World::new(content, "test_lurk_passive", None).expect("world");
    ungrade(&mut w);
    for actor in w.state.actors.values_mut() {
        actor.stats = Stats::new(PerStat::splat(AVERAGE), PerStat::splat(AVERAGE));
        actor.skills = Default::default();
    }
    if lurk {
        let me = w.player_mut();
        let mut talents: Vec<crate::talent::Taken> = me.rare().talents.iter().cloned().collect();
        talents.push(crate::talent::Taken {
            id: "lurk".into(),
            choice: None,
        });
        me.rare_mut().talents =
            serde_json::from_value(serde_json::to_value(&talents).expect("json")).expect("talents");
    }
    w
}

/// The kobolds, north to south.
fn kobolds(w: &World) -> Vec<ActorId> {
    let mut found: Vec<&Actor> = (w.state.actors.values())
        .filter(|a| a.kind == ActorKind::Creature)
        .collect();
    found.sort_by_key(|a| a.pos.y);
    found.into_iter().map(|a| a.id).collect()
}

/// Puts the kobolds back at the far end, every one of them with nothing noticed and calm, and
/// the player at the west end.
fn reset(w: &mut World) {
    let player = w.state.player;
    w.state.actors.get_mut(&player).expect("the player").pos = Pos::new(1, 1);
    for (i, id) in kobolds(w).into_iter().enumerate() {
        let k = w.state.actors.get_mut(&id).expect("a kobold");
        k.pos = Pos::new(12, 1 + i as i32);
        k.noticed.clear();
        k.rare_mut().mind = Default::default();
        k.effects = Default::default();
        k.hp = 500;
    }
    w.news.clear();
}

/// Moves creature `id` to `to` as a step and lets whoever it steps up beside answer
/// ([`World::step_up`]); the blows struck meanwhile, as (attacker, target, a sneak attack). In
/// the dark the player strikes what they do not see, which shows no attack: the blows are read
/// from what `fight.rs::resolve` logs.
fn step_to(w: &mut World, id: ActorId, to: Pos) -> Vec<(ActorId, ActorId, bool)> {
    let from = w.state.actors[&id].pos;
    w.state.actors.get_mut(&id).expect("the creature").pos = to;
    let before = w.sneak_log.len();
    w.step_up(id, from, &mut Vec::new());
    w.sneak_log[before..].to_vec()
}

/// Whether `blows` hold one by `by` at `at`.
fn struck(blows: &[(ActorId, ActorId, bool)], by: ActorId, at: ActorId) -> bool {
    blows.iter().any(|&(x, y, _)| (x, y) == (by, at))
}

/// Whether actor `id` has noticed the player.
fn noticed_player(w: &World, id: ActorId) -> bool {
    w.state.actors[&id].noticed.contains_key(&ActorKey::Player)
}

/// The player's passive against creature `id`, where they stand.
fn passive(w: &mut World, id: ActorId) -> i32 {
    let rules = notice::rules(&w.content).expect("noticing is on");
    let player = w.state.player;
    let eye = {
        let me = &w.state.actors[&id];
        let def = w.content.creature(me.creature);
        me.eyes(&w.content, &w.content.vision_profiles()[def.vision])
            .into_owned()
    };
    let at = w.player_pos();
    let World {
        state,
        content,
        lights,
        ..
    } = w;
    notice::passive(state, content, lights, &rules, (id, &eye), player, at)
}

#[test]
fn waiting_with_lurk_hides_six_more_and_a_step_ends_it() {
    let mut w = world(true);
    let k = kobolds(&w)[0];
    run_and_reset(&mut w, "move:E");
    let moving = passive(&mut w, k);
    run_and_reset(&mut w, "wait");
    assert_eq!(passive(&mut w, k), moving + 6, "stillness 2, Lurk 4");
    run_and_reset(&mut w, "move:E");
    assert_eq!(passive(&mut w, k), moving, "a step ends it");
    // Without Lurk, stillness alone.
    let mut w = world(false);
    let k = kobolds(&w)[0];
    run_and_reset(&mut w, "move:E");
    let moving = passive(&mut w, k);
    run_and_reset(&mut w, "wait");
    assert_eq!(passive(&mut w, k), moving + 2);
}

/// Runs `actions`, then puts everyone back where [`reset`] puts them.
fn run_and_reset(w: &mut World, actions: &str) {
    crate::test_support::run(w, actions);
    reset(w);
}

#[test]
fn an_unnoticing_hostile_stepping_up_takes_one_free_sneak_blow_a_turn() {
    let mut w = world(true);
    let player = w.state.player;
    let ks = kobolds(&w);
    let (a, b) = (ks[0], ks[1]);
    let here = Pos::new(1, 1);
    run_and_reset(&mut w, "wait");
    // The first kobold, unnoticing, steps up: struck at once, a sneak attack (flat-footed), and
    // it notices the thief.
    let blows = step_to(&mut w, a, Pos::new(2, 1));
    assert_eq!(blows, [(player, a, true)], "the free blow, a sneak attack");
    assert!(noticed_player(&w, a), "the blow makes it notice the thief");
    // A second kobold stepping up in the same turn, unnoticing too: none.
    let blows = step_to(&mut w, b, Pos::new(2, 2));
    assert!(!struck(&blows, player, b), "at most one a turn");
    // The next turn (another wait), one again.
    run_and_reset(&mut w, "wait");
    let blows = step_to(&mut w, b, here.step(Dir::SE));
    assert!(struck(&blows, player, b), "a new turn, a new blow");
}

#[test]
fn none_at_a_hostile_that_noticed_the_thief_none_when_not_waiting_none_without_lurk() {
    let mut w = world(true);
    let player = w.state.player;
    let a = kobolds(&w)[0];
    // Noticed: none.
    run_and_reset(&mut w, "wait");
    let key = ActorKey::Player;
    let turn = w.state.turn;
    w.state
        .actors
        .get_mut(&a)
        .expect("a kobold")
        .noticed
        .insert(key, turn);
    assert!(!struck(&step_to(&mut w, a, Pos::new(2, 1)), player, a));
    // Not waiting: none.
    run_and_reset(&mut w, "move:E");
    w.state.actors.get_mut(&player).expect("the player").pos = Pos::new(1, 1);
    assert!(!struck(&step_to(&mut w, a, Pos::new(2, 1)), player, a));
    // Without Lurk: none.
    let mut w = world(false);
    let a = kobolds(&w)[0];
    run_and_reset(&mut w, "wait");
    assert!(!struck(&step_to(&mut w, a, Pos::new(2, 1)), player, a));
}

#[test]
fn the_blow_ends_a_search_of_several_turns() {
    // The kobold comes to look at a noise by the thief's cell; it walks up in the dark, unseen
    // by the thief (no darkvision) and missing them (a hider far beyond its dice).
    let mut w = world(true);
    let player = w.state.player;
    let a = kobolds(&w)[0];
    let b = kobolds(&w)[1];
    w.state.actors.remove(&b);
    let skill = w.content.skill_id("stealth").expect("stealth");
    let me = w.player_mut();
    me.skills = [(
        skill,
        crate::skills::Trained {
            value: 200,
            marks: 0,
        },
    )]
    .into_iter()
    .collect();
    let k = w.state.actors.get_mut(&a).expect("a kobold");
    k.rare_mut().mind.noise = Some(Pos::new(1, 1));
    k.hp = 500;
    let turn = w.state.turn;
    let outcomes = crate::test_support::run(&mut w, "search:20");
    assert!(!outcomes.is_empty());
    let k = &w.state.actors[&a];
    assert_eq!(k.pos.chebyshev(w.player_pos()), 1, "it came up beside");
    assert!(
        k.noticed.contains_key(&ActorKey::Player),
        "struck, it noticed"
    );
    assert!(
        w.sneak_log.contains(&(player, a, true)),
        "the lurk's sneak attack"
    );
    assert!(w.state.turn - turn < 20, "the search ended early");
}

#[test]
fn lurk_is_no_ability_no_action_and_no_status() {
    let mut w = world(true);
    assert!(w.content.status_id("lurking").is_none(), "no Lurking");
    // `use:lurk` names no class active: read as a spell's id, which the rules refuse, no time.
    let parsed = parse_actions("use:lurk").expect("parses as a spell's id");
    assert!(!matches!(parsed[..], [Action::Use(..)]), "{parsed:?}");
    let turn = w.state.turn;
    crate::test_support::run(&mut w, "use:lurk");
    assert_eq!(w.state.turn, turn, "refused, no time");
    let names: Vec<String> = (w.perception().abilities().into_iter())
        .map(|a| a.ability.name(&w.content).to_string())
        .collect();
    assert!(!names.iter().any(|n| n.contains("Lurk")), "{names:?}");
}

/// The turn of the last lurk blow is not saved (`World::lurk_turn`): a save falls between two
/// of the thief's actions, so a run saved and loaded after every action, the lurk blow among
/// them, is the run played straight through.
#[test]
fn a_run_saved_and_loaded_after_every_action_keeps_step_with_one_played_through() {
    let (mut straight, mut saved) = (world(true), world(true));
    let player = straight.state.player;
    let reload =
        |w: &World| crate::save::decode(&crate::save::encode(w), w.content.clone()).expect("loads");
    // A turn each: the thief waits, a save falls, and a kobold steps up beside them.
    for (kobold, to) in kobolds(&straight)
        .into_iter()
        .zip([Pos::new(2, 1), Pos::new(2, 2)])
    {
        crate::test_support::run(&mut straight, "wait");
        crate::test_support::run(&mut saved, "wait");
        // Whatever the wait's turn drew, the kobold steps up having noticed nothing (a lurk
        // blow's premise), in both runs alike.
        for w in [&mut straight, &mut saved] {
            w.state
                .actors
                .get_mut(&kobold)
                .expect("a kobold")
                .noticed
                .clear();
        }
        saved = reload(&saved);
        let blows = step_to(&mut straight, kobold, to);
        assert!(struck(&blows, player, kobold), "a lurk blow at {kobold:?}");
        assert_eq!(step_to(&mut saved, kobold, to), blows);
        assert_eq!(saved.state_hash(), straight.state_hash());
    }
}

#[test]
fn none_while_the_thief_is_stunned() {
    // Flat-footed (Stunned), the thief strikes nothing out of their turn (`surprise.rs`).
    let mut w = world(true);
    let player = w.state.player;
    let a = kobolds(&w)[0];
    run_and_reset(&mut w, "wait");
    let stunned = w.content.status_id("stunned").expect("stunned");
    w.afflict(player, stunned, 1, None, &mut Vec::new());
    assert!(!struck(&step_to(&mut w, a, Pos::new(2, 1)), player, a));
}
