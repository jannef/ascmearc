//! The resource talents (#253): Battle trance's higher start
//! and slower decay of rage, Inner calm's larger and quicker stamina, Steady hand's quicker focus,
//! and Zealot's second zeal a blow taken (#914).
//! Each reads the one hook it names: `Actor::resource_start`, `Actor::resource_max`,
//! `World::resource_rate`, and `World::gain_resource`.

use super::talent::Due;
use crate::character::CharacterSpec;
use crate::content::{Build, ContentFiles, ResourceId};
use crate::test_support::run;
use crate::world::*;
use std::sync::LazyLock;

/// A pitch-dark corridor: the player at its west end, a giant rat beside them.
const DEN: &str = r#"
name = "Den"
ambient = [0, 0, 0, 0]
map = '''
#######
#@r...#
#######
'''
[legend]
"@" = { terrain = "floor", spawn = "player" }
"r" = { terrain = "floor", creature = "rat" }
"#;

static CONTENT: LazyLock<Arc<Content>> = LazyLock::new(|| {
    let mut files = ContentFiles::builtin();
    files.insert("levels/den.toml", DEN);
    files.insert(
        "scenarios/den.toml",
        "name = \"Den\"\nstart_level = \"den\"\nhp = 1000\n\
         stats = { strength = 40, dexterity = 40 }\n",
    );
    Arc::new(Content::load(&files).expect("test content is valid"))
});

fn world(seed: u64) -> World {
    World::new(CONTENT.clone(), "den", Some(seed)).expect("scenario starts")
}

fn id(name: &str) -> ResourceId {
    CONTENT.resource_id(name).expect("a resource")
}

fn held(w: &World, name: &str) -> Option<u16> {
    (w.state.player().resources.get(id(name))).map(|p| p.value)
}

fn set(w: &mut World, name: &str, value: u16) {
    w.player_mut().resources.set(id(name), value);
}

/// The player takes talent `id`, without a level to pick it at.
fn give(w: &mut World, talent: &str) {
    assert!(CONTENT.talents().id(talent).is_some(), "{talent}");
    w.player_mut().talents.take(talent, None);
}

/// A twin of `w` without its talents.
fn plain(w: &World) -> World {
    let mut twin = World::from_state(CONTENT.clone(), w.state().clone()).expect("restores");
    twin.player_mut().talents = Default::default();
    twin
}

#[test]
fn battle_trance_starts_the_rage_higher_and_slows_its_decay() {
    let mut w = world(1);
    give(&mut w, "battle_trance");
    let mut twin = plain(&w);
    run(&mut w, "resource:rage");
    run(&mut twin, "resource:rage");
    assert_eq!(held(&twin, "rage"), Some(12));
    assert_eq!(held(&w, "rage"), Some(18), "six higher");
    assert_eq!(w.state.player().resource_max(&CONTENT, id("rage"), 1), 20);
    // A third slower: 6 points in ten base turns, where the plain rage loses 10.
    run(&mut w, "wait*10");
    run(&mut twin, "wait*10");
    assert_eq!(held(&twin, "rage"), Some(2));
    assert_eq!(held(&w, "rage"), Some(12));
}

#[test]
fn inner_calm_holds_more_stamina() {
    let mut w = world(1);
    give(&mut w, "inner_calm");
    let twin = plain(&w);
    let max = |w: &World| (w.state.player()).resource_max(&CONTENT, id("stamina"), 1);
    assert!(max(&w) > max(&twin), "{} > {}", max(&w), max(&twin));
}

#[test]
fn inner_calm_brings_stamina_back_faster() {
    let mut w = world(1);
    give(&mut w, "inner_calm");
    let twin = plain(&w);
    let player = w.state.player;
    let rate = |w: &World| w.resource_rate(player, id("stamina"));
    assert!(rate(&w) > rate(&twin), "{} > {}", rate(&w), rate(&twin));
}

#[test]
fn steady_hand_brings_focus_back_faster_but_not_while_resting() {
    let mut w = world(1);
    give(&mut w, "steady_hand");
    let mut twin = plain(&w);
    run(&mut w, "resource:focus");
    run(&mut twin, "resource:focus");
    set(&mut w, "focus", 0);
    set(&mut twin, "focus", 0);
    run(&mut w, "wait*4");
    run(&mut twin, "wait*4");
    assert_eq!(held(&twin, "focus"), Some(4));
    assert_eq!(held(&w, "focus"), Some(6));
    let player = w.state.player;
    assert_eq!(w.resource_rate(player, id("focus")), 150);
    w.resting = true;
    assert_eq!(
        w.resource_rate(player, id("focus")),
        0,
        "resting stops it still"
    );
}

#[test]
fn zealot_builds_two_zeal_a_blow_taken_and_no_more_a_blow_given() {
    let spec: CharacterSpec = "human,male,paladin".parse().expect("a character");
    let mut w = World::with_character(CONTENT.clone(), "den", Some(1), Some(&spec)).expect("world");
    let mut twin = World::from_state(CONTENT.clone(), w.state().clone()).expect("restores");
    give(&mut w, "zealot");
    set(&mut w, "zeal", 0);
    set(&mut twin, "zeal", 0);
    let player = w.state.player;
    w.gain_resource(player, Build::Struck);
    twin.gain_resource(player, Build::Struck);
    assert_eq!(held(&w, "zeal"), Some(2));
    assert_eq!(held(&twin, "zeal"), Some(1));
    w.gain_resource(player, Build::Hit);
    twin.gain_resource(player, Build::Hit);
    assert_eq!(held(&w, "zeal"), Some(3), "a blow given builds its one");
    assert_eq!(held(&twin, "zeal"), Some(2));
}

/// The giant rat's bite at a paladin with no zeal (a zealot if `zealot`), rigged to land, from
/// the fight's own path: the zeal it built.
fn bitten(zealot: bool) -> Option<u16> {
    let spec: CharacterSpec = "human,male,paladin".parse().expect("a character");
    let mut w = World::with_character(CONTENT.clone(), "den", Some(0), Some(&spec)).expect("world");
    if zealot {
        give(&mut w, "zealot");
    }
    set(&mut w, "zeal", 0);
    let player = w.state.player;
    let rat = *(w.state.actors.keys())
        .find(|&&id| id != player)
        .expect("the rat");
    crate::test_support::rig_blow(&mut w, (rat, player), crate::test_support::Rolled::Hit);
    let profile = w.state.actors[&rat].melee(w.content());
    let kind = crate::action::AttackKind::Melee;
    let blow = w.attack_with(rat, player, kind, Some(profile), &mut Vec::new());
    assert!(blow.expect("a bite").strike.is_hit());
    held(&w, "zeal")
}

#[test]
fn a_bite_in_a_fight_builds_a_zealot_two_zeal() {
    assert_eq!(bitten(true), Some(2));
}

#[test]
fn a_bite_in_a_fight_builds_anyone_else_one() {
    assert_eq!(bitten(false), Some(1));
}

#[test]
fn the_resource_talents_need_their_class_and_level() {
    // `smite`: the player holds Smite, the Mynster's gift (#3115), as Zealot needs.
    let pick_holding = |spec: &str, level: u8, talent: &str, smite: bool| {
        let spec: CharacterSpec = spec.parse().expect("a character");
        let mut w =
            World::with_character(CONTENT.clone(), "den", Some(1), Some(&spec)).expect("world");
        if smite {
            w.player_mut().talents.take("smite", None);
        }
        let step = (w.content().experience().threshold(level) / 200).max(1);
        while w.player_level() < level {
            w.grant_xp(step);
        }
        w.state.progress.due.clear();
        w.state.progress.due.push(Due {
            level,
            talents: 1,
            rolls: 0,
            bonus: 0,
            free: 0,
        });
        run(&mut w, &format!("talent:{talent}"));
        w.state.player().talents.holds(talent, None)
    };
    let pick = |spec: &str, level: u8, talent: &str| pick_holding(spec, level, talent, false);
    assert!(pick("human,male,berserker", 6, "battle_trance"));
    assert!(
        !pick("human,male,berserker", 5, "battle_trance"),
        "too early"
    );
    assert!(
        !pick("human,male,warrior", 6, "battle_trance"),
        "without Rage"
    );
    assert!(pick("human,male,ranger", 12, "steady_hand"));
    assert!(!pick("human,male,thief", 12, "steady_hand"));
    assert!(pick("human,male,ascetic", 18, "inner_calm"));
    assert!(!pick("human,male,ranger", 18, "inner_calm"));
    assert!(pick_holding("human,male,paladin", 6, "zealot", true));
    assert!(
        !pick_holding("human,male,paladin", 5, "zealot", true),
        "too early"
    );
    assert!(!pick("human,male,warrior", 6, "zealot"), "holds no Smite");
}
