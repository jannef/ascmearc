//! The player's look (`world/combat/notice.rs`, `World::player_looks`; the design,
//! #2552): the snapshot leaves out the unnoticed and never a friend,
//! the check's needed numbers, the unnoticed as the unseen ("Something hits you.", the blow at
//! the unseen), what the senses beyond sight show, the familiar's eyes, Spot's training, one
//! check a turn, saves, a replay, and the snapshot's second pass after a look (`World::look_round`).

use super::notice;
use crate::action::parse_actions;
use crate::check;
use crate::content::{ContentFiles, NoticeRules, Stance};
use crate::perception::{PerceivedLight, SeenLight};
use crate::replay::Replay;
use crate::skills::{Trained, Use};
use crate::stats::{AVERAGE, PerStat, Stat, Stats};
use crate::test_support::{draws, said, ungrade};
use crate::world::*;

/// A lit hall: the player at the west end, a kobold at `k`.
const HALL: &str = "\
##############
#@..........k#
#............#
##############
";

/// [`HALL`] with a second kobold below the first.
const HALL2: &str = "\
##############
#@..........k#
#...........k#
##############
";

/// The built-in content with [`HALL`] at `ambient` light, the kobold without its torch; a
/// `lurker` (Dexterity 16, Stealth 100) when asked.
fn content(ambient: u8, lurker: bool) -> Arc<Content> {
    content_in(ambient, lurker, HALL, false)
}

/// [`content`] with the map `hall`, the kobold with its torch if `torch`.
fn content_in(ambient: u8, lurker: bool, hall: &str, torch: bool) -> Arc<Content> {
    let mut files = ContentFiles::builtin();
    let kobold = include_str!("../../../../../assets/data/creatures/kobold.toml");
    // Its torch would light it up (a beacon): this one goes without, unless asked.
    let mut kobold = if torch {
        kobold.to_string()
    } else {
        kobold.replacen("light = \"torch\"\n", "", 1)
    };
    if lurker {
        kobold = (kobold.replacen("dexterity = 13", "dexterity = 16", 1)).replacen(
            "weapon_skills = { spears = 10 }",
            "skills = { stealth = 100 }\nweapon_skills = { spears = 10 }",
            1,
        );
    }
    files.insert("data/creatures/kobold.toml", &kobold);
    files.insert(
        "levels/test_look.toml",
        &format!(
            "name = \"Test\"\nambient = [{ambient}, {ambient}, {ambient}, 0]\nmap = '''\n{hall}'''\n\
             [legend]\n\"@\" = {{ terrain = \"floor\", spawn = \"player\" }}\n\
             \"k\" = {{ terrain = \"floor\", creature = \"kobold\" }}\n"
        ),
    );
    files.insert(
        "scenarios/test_look.toml",
        "name = \"T\"\nstart_level = \"test_look\"\nhp = 1000\n",
    );
    Arc::new(Content::load(&files).expect("fixture content is valid"))
}

/// The world of [`content`] (no lurker), every actor even (every score average, no skill).
fn world(ambient: u8) -> World {
    world_in(ambient, HALL, false)
}

/// [`world`] on the map `hall`, the kobold with its torch if `torch`.
fn world_in(ambient: u8, hall: &str, torch: bool) -> World {
    let content = content_in(ambient, false, hall, torch);
    let mut w = World::new(content, "test_look", Some(7)).expect("world");
    let built = w.content.clone();
    ungrade(&mut w);
    for actor in w.state.actors.values_mut() {
        actor.edit(&built).stats = Stats::new(PerStat::splat(AVERAGE), PerStat::splat(AVERAGE));
        actor.edit(&built).skills = Default::default();
    }
    w
}

/// Makes actor `id` a lurker (Dexterity +3, Stealth 100: Hide +16): noticed beside the player in
/// the light on 16 or more, neither sure nor hopeless.
fn lurker(w: &mut World, id: ActorId) {
    score(w, id, Stat::Dexterity, AVERAGE + 6);
    train(w, id, "stealth", 100);
}

fn rules(w: &World) -> NoticeRules {
    notice::rules(&w.content).expect("noticing is on")
}

fn kobold(w: &World) -> ActorId {
    (w.state.actors.values())
        .find(|a| a.kind == ActorKind::Creature)
        .expect("the kobold")
        .id
}

/// Puts actor `id` on cell (`x`, 1).
fn put(w: &mut World, id: ActorId, x: i32) {
    w.state.actors.get_mut(&id).expect("actor").pos = Pos::new(x, 1);
}

/// Sets actor `id`'s score in `stat`.
fn score(w: &mut World, id: ActorId, stat: Stat, value: u8) {
    let content = w.content.clone();
    let actor = w.state.actors.get_mut(&id).expect("actor");
    let mut scores = PerStat::splat(AVERAGE);
    for s in Stat::ALL {
        scores[s] = actor.stats.score(s);
    }
    scores[stat] = value;
    actor.edit(&content).stats = Stats::new(scores, scores);
}

/// Trains actor `id` in `skill` to `value`.
fn train(w: &mut World, id: ActorId, skill: &str, value: u16) {
    let skill = w.content.skill_id(skill).expect("skill");
    let mut edit = w.edit_actor(id).expect("actor");
    let skills = &mut edit.skills;
    let mut all: Vec<_> = skills.iter().filter(|(s, _)| *s != skill).collect();
    all.push((
        skill,
        Trained {
            value: u8::try_from(value).unwrap_or(u8::MAX),
            marks: 0,
        },
    ));
    *skills = all.into_iter().collect();
    drop(edit);
}

/// What the player's roll must reach to notice `other` where it stands.
fn needed(w: &mut World, other: ActorId) -> i32 {
    let (rules, eye, player) = (rules(w), w.state.eyes(&w.content), w.state.player);
    let at = w.state.actors[&other].pos;
    let World {
        state,
        content,
        lights,
        ..
    } = w;
    rules.base + notice::passive(state, content, lights, &rules, (player, &eye), other, at)
}

/// Forgets whom the player noticed, and rigs `w`'s seed so that their next check for `other`
/// comes out `made`: as if they had never looked.
fn unnoticed(w: &mut World, other: ActorId, made: bool) {
    w.player_mut().noticed.clear();
    w.player_missed.1.clear();
    let needed = needed(w, other);
    let me = w.state.player();
    let modifier = me.effective_stats().modifier(Stat::Willpower)
        + me.skill_effect(&w.content, crate::skills::Effect::Spot);
    let label = format!("notice/{PLAYER_KEY}/{}", w.state.actors.key(other));
    crate::test_support::rig(w, &label, |rng| check::check(rng, modifier, needed) == made);
}

fn shown(w: &World, id: ActorId) -> bool {
    w.perception().actors().iter().any(|a| a.id == id)
}

#[test]
fn an_unnoticed_foe_in_view_is_left_out_and_a_friend_never_is() {
    let mut w = world(100);
    let (player, k) = (w.state.player, kobold(&w));
    put(&mut w, k, 7);
    unnoticed(&mut w, k, false);
    w.look_round();
    assert!(
        w.perception.in_sight(Pos::new(7, 1)),
        "its cell is in plain sight"
    );
    assert!(!shown(&w, k), "but it is not shown");
    assert!(w.unaware(player, k));
    assert!(
        w.ground_truth().1.any(|a| a.id == k),
        "the dev reveal shows ground truth"
    );
    // A friend in view is noticed with no check: no draw.
    let kind = w.state.actors[&k].creature;
    let ally = w.make_ally(
        kind,
        Pos::new(5, 2),
        AllySource::Summoned { spell: None },
        None,
    );
    assert_ne!(w.stance(player, ally), Stance::Hostile);
    w.look_round();
    assert!(shown(&w, ally) && !shown(&w, k));
    // Made at the next turn's look, it is shown.
    unnoticed(&mut w, k, true);
    w.look_round();
    assert!(shown(&w, k) && !w.unaware(player, k));
}

#[test]
fn the_players_needed_numbers_are_the_designs() {
    // A lit room (100) to normal eyes: the light −3 (threshold 40, one step of 20 each 20 over).
    let mut w = world(100);
    let k = kobold(&w);
    // An untrained goblin-like hider (Dexterity +1) beside them: 4 + 1 − 4 − 3 = −2, every throw.
    score(&mut w, k, Stat::Dexterity, AVERAGE + 2);
    put(&mut w, k, 2);
    assert_eq!(needed(&mut w, k), -2);
    assert_eq!(check::ways(0, -2), 144);
    // At 6 cells: 4 + 1 + 6 − 3 = 8, 123 ways in 144 (85 %, #2552 §4.7).
    put(&mut w, k, 7);
    assert_eq!(needed(&mut w, k), 8);
    assert_eq!(check::ways(0, 8), 123);
    // A lurker (Dexterity +3, Stealth 50: Hide +13) at 3 cells: 4 + 16 + 0 − 3 = 17, 36 ways
    // (25 %); at 6: 23, 3 ways (2 %); beside: 13, 78 ways (54 %).
    score(&mut w, k, Stat::Dexterity, AVERAGE + 6);
    train(&mut w, k, "stealth", 50);
    put(&mut w, k, 4);
    assert_eq!(needed(&mut w, k), 17);
    assert_eq!(check::ways(0, 17), 36);
    put(&mut w, k, 7);
    assert_eq!(needed(&mut w, k), 23);
    put(&mut w, k, 2);
    assert_eq!(needed(&mut w, k), 13);
    assert_eq!(check::ways(0, 13), 78);
    // Failed at this look, it stays unseen.
    unnoticed(&mut w, k, false);
    w.look_round();
    assert!(!shown(&w, k), "a lurker missed beside them");
}

#[test]
fn an_unnoticed_attacker_is_something_and_its_blow_notices_it() {
    let mut w = world(100);
    let (player, k) = (w.state.player, kobold(&w));
    put(&mut w, k, 2);
    lurker(&mut w, k);
    crate::test_support::noticed(&mut w);
    unnoticed(&mut w, k, false);
    w.look_round();
    assert!(!shown(&w, k));
    // The turn's look is spent already: the kobold strikes unnoticed.
    w.player_missed = (w.state.turn + 1, vec![k]);
    w.apply(&Action::Wait);
    let lines = said(&w);
    assert!(
        lines.iter().any(|l| l.starts_with("Something")),
        "told as unseen: {lines:?}"
    );
    assert!(!lines.iter().any(|l| l.contains("kobold")), "{lines:?}");
    assert!(!w.unaware(player, k), "struck, they noticed it");
    assert!(shown(&w, k), "and see it now");
}

#[test]
fn a_move_into_an_unnoticed_foe_is_a_blow_at_the_unseen_and_notices_it() {
    let mut w = world(100);
    let (player, k) = (w.state.player, kobold(&w));
    put(&mut w, k, 2);
    lurker(&mut w, k);
    unnoticed(&mut w, k, false);
    w.look_round();
    assert!(w.perception.conceals(k));
    // At the unseen's to-hit.
    let profile = w.state.player().melee(&w.content);
    let to_hit = profile.to_hit;
    let struck = w.at_the_unseen(player, k, profile);
    assert_eq!(struck.to_hit, to_hit + w.content.tuning().unseen.to_hit);
    w.player_missed = (w.state.turn + 1, vec![k]);
    crate::test_support::run(&mut w, "move:E");
    assert!(
        said(&w).iter().any(|l| l == "You strike at something."),
        "{:?}",
        said(&w)
    );
    assert!(
        !w.unaware(player, k),
        "struck at, hit or miss, it is noticed"
    );
}

#[test]
fn senses_beyond_sight_show_the_unnoticed_and_notice_nothing() {
    let mut w = world(100);
    let (player, k) = (w.state.player, kobold(&w));
    put(&mut w, k, 4);
    lurker(&mut w, k);
    unnoticed(&mut w, k, false);
    w.look_round();
    let unseen = |w: &World, scented: &[ActorId], known: &[ActorId]| {
        unseen_by_player(&w.state, &w.content, &|_| false, scented, known)
            .iter()
            .any(|c| c.id == k)
    };
    assert!(unseen(&w, &[], &[]), "unnoticed");
    assert!(!unseen(&w, &[k], &[]), "Blood scent shows it");
    assert!(!unseen(&w, &[], &[k]), "the bond's beast shows it");
    // Seeing shows it too.
    let seeing = w.content.status_id("seeing").expect("seeing");
    let mut events = Vec::new();
    w.afflict(player, seeing, 1, None, &mut events);
    assert!(!unseen(&w, &[], &[]), "Seeing shows it");
    // Shown by a sense, the player has still not noticed it.
    assert!(w.unaware(player, k));
}

#[test]
fn through_the_familiars_eyes_she_sees_what_it_has_noticed() {
    // Two dim rooms with a wall between: the cat's (darkvision) beyond, the kobold with it, the
    // familiar's nose too short to reach it.
    let map = "##############\n#@....#......#\n#.....#..k...#\n#.....#......#\n##############\n";
    let level = format!(
        "name = \"Hall\"\nambient = [20, 20, 20, 0]\nmap = '''\n{map}'''\n[legend]\n\
         \"@\" = {{ terrain = \"floor\", spawn = \"player\" }}\n\
         \"k\" = {{ terrain = \"floor\", creature = \"kobold\" }}\n"
    );
    let mut files = ContentFiles::builtin();
    let familiars = include_str!("../../../../../assets/data/familiars.toml");
    files.insert(
        "data/familiars.toml",
        &familiars.replacen("nose = 6", "nose = 1", 1),
    );
    files.insert("levels/eyes_hall.toml", &level);
    files.insert(
        "scenarios/eyes_hall.toml",
        "name = \"Hall\"\nstart_level = \"eyes_hall\"\nseed = 7\nhp = 1000\n",
    );
    let content = Arc::new(Content::load(&files).expect("the fixture content loads"));
    let spec = "human,witch".parse().expect("a character");
    let mut w = World::with_character(content, "eyes_hall", Some(7), Some(&spec)).expect("world");
    crate::test_support::run(&mut w, "ally:cat");
    let cat = w.allies_of(w.state.player)[0];
    let data = CompanionData {
        name: "Mirri".into(),
        grade: 1,
        lift: 0,
        scent: None,
        quarry: None,
    };
    (w.edit_actor(cat).expect("cat").ally())
        .expect("an ally")
        .source = AllySource::Familiar(data);
    // A greater familiar's: its senses are hers.
    w.set_familiar_tier(2);
    w.state.actors.get_mut(&cat).expect("cat").pos = Pos::new(12, 1);
    let k = (w.state.actors.values())
        .find(|a| w.content.creature(a.creature).id == "kobold")
        .expect("the kobold")
        .id;
    let compute = |w: &mut World| w.computed_perception();
    let at = w.state.actors[&k].pos;
    assert!(compute(&mut w).in_sight(at), "the cat sees its cell");
    assert!(!compute(&mut w).shows(k), "but has not noticed it");
    let (key, turn) = (w.state.actors[&k].key, w.state.turn);
    w.state
        .actors
        .get_mut(&cat)
        .expect("cat")
        .noticed
        .insert(key, turn);
    assert!(compute(&mut w).shows(k), "noticed by the cat, she sees it");
    assert!(
        w.unaware(w.state.player, k),
        "and has not noticed it herself"
    );
}

#[test]
fn sharp_eyed_adds_its_notice_to_the_players_roll() {
    // A lurker 6 cells off in a lit hall needs 26: out of reach of an even player's 2d12, so
    // never noticed and never rolled; with Sharp-eyed (+2 Notice) a 24 makes it.
    let mut w = world(100);
    let k = kobold(&w);
    lurker(&mut w, k);
    put(&mut w, k, 7);
    let needed = needed(&mut w, k);
    assert_eq!(needed, 26);
    w.player_mut().noticed.clear();
    w.player_missed.1.clear();
    let before = draws(&w);
    w.look_round();
    assert!(!shown(&w, k));
    assert_eq!(draws(&w), before, "no throw makes it: not rolled");
    w.player_takes("sharp_eyed", None);
    assert_eq!(w.state.player().notice(&w.content), 2);
    w.player_mut().noticed.clear();
    w.player_missed.1.clear();
    let label = format!("notice/{PLAYER_KEY}/{}", w.state.actors.key(k));
    crate::test_support::rig(&mut w, &label, |rng| check::check(rng, 2, needed));
    w.look_round();
    assert!(shown(&w, k), "made with the +2");
}

#[test]
fn spot_trains_on_a_creature_noticed_by_the_check_only() {
    let mut w = world(100);
    let (player, k) = (w.state.player, kobold(&w));
    train(&mut w, player, "spot", 10);
    assert!(w.trains(Use::Sight));
    put(&mut w, k, 7);
    unnoticed(&mut w, k, true);
    let (before, training) = (draws(&w), w.state.training.clone());
    w.look_round();
    assert_eq!(draws(&w), before + 1, "the check");
    assert_ne!(
        w.state.training, training,
        "noticed by the check: Spot's use"
    );
    // Noticed already, the next turn's look refreshes it: no check, no use.
    w.player_missed.1.clear();
    let (before, training) = (draws(&w), w.state.training.clone());
    w.look_round();
    assert_eq!(draws(&w), before);
    assert_eq!(w.state.training, training);
}

#[test]
fn one_check_a_turn_however_often_the_player_perceives() {
    let mut w = world(100);
    let k = kobold(&w);
    put(&mut w, k, 7);
    unnoticed(&mut w, k, false);
    let before = draws(&w);
    w.look_round();
    assert_eq!(draws(&w), before + 1);
    // An action that takes no time perceives again in the same turn: no second check.
    w.look_round();
    w.look_round();
    assert_eq!(draws(&w), before + 1);
    assert!(!shown(&w, k));
}

#[test]
fn a_saved_snapshot_reads_the_saved_set_and_draws_nothing() {
    let mut w = world(100);
    let k = kobold(&w);
    put(&mut w, k, 7);
    unnoticed(&mut w, k, false);
    w.look_round();
    assert!(!shown(&w, k));
    let loaded = crate::save::decode(&crate::save::encode(&w), w.content.clone()).expect("loads");
    assert_eq!(draws(&loaded), draws(&w), "the load draws nothing");
    let ids = |w: &World| {
        (w.perception().actors().iter())
            .map(|a| a.id)
            .collect::<Vec<_>>()
    };
    assert_eq!(
        ids(&loaded),
        ids(&w),
        "the same actors, the kobold left out"
    );
    assert_eq!(loaded.state.player().noticed, w.state.player().noticed);
}

#[test]
fn walking_into_a_lit_hall_with_a_lurker_replays() {
    // A lurker (Dexterity +3, Stealth 100) waits at the far end; the player walks at it, and
    // each turn's look draws for it until they notice it.
    let mut w = World::new(content(100, true), "test_look", Some(7)).expect("world");
    let mut replay = Replay::new(&w);
    for action in &parse_actions("move:E*6 wait*3").expect("actions") {
        w.apply(action);
        replay.push(action, &w);
    }
    let replayed = replay.run(w.content.clone()).expect("the replay verifies");
    assert_eq!(replayed.state_hash(), w.state_hash());
}

#[test]
fn a_reload_makes_no_second_check_in_the_turn() {
    let mut w = world(100);
    let k = kobold(&w);
    put(&mut w, k, 7);
    unnoticed(&mut w, k, false);
    w.look_round();
    let before = draws(&w);
    // Unsaved, an action that takes no time makes no second check; nor after a load: a reload
    // is no second chance, and the loaded run goes on as the unsaved one.
    let mut loaded =
        crate::save::decode(&crate::save::encode(&w), w.content.clone()).expect("loads");
    for w in [&mut w, &mut loaded] {
        w.look_round();
        assert_eq!(draws(w), before);
        assert!(!shown(w, k));
    }
    assert_eq!(loaded.state_hash(), w.state_hash());
}

/// The look's second pass (`World::look_round`): the first pass's snapshot, the player's look,
/// which must change whom they have noticed, then only what depends on actors made again. It is
/// the snapshot a full computation makes; returned is the first pass's.
fn second_pass_is_the_full_snapshot(w: &mut World) -> Perception {
    let cover = w.ice_curves.cover().unwrap_or(crate::snow::Cover::NONE);
    let leaves = w.seen_leaves();
    let (first, found) = Perception::look(&w.state, &w.content, &mut w.lights, &cover, leaves);
    *w.perception = first.clone();
    assert!(w.player_looks(), "the look changed whom the player noticed");
    (w.perception).see_actors_again(&w.state, &w.content, &mut w.lights, &found);
    let full = w.computed_perception();
    assert!(
        *w.perception == full,
        "the second pass differs from a full computation"
    );
    first
}

#[test]
fn the_second_pass_shows_the_newly_noticed_and_drops_the_sound_it_placed() {
    let mut w = world(100);
    let k = kobold(&w);
    put(&mut w, k, 7);
    unnoticed(&mut w, k, true);
    // Its step, heard while it was unnoticed: placed on its cell, which counts as hidden.
    let at = Pos::new(7, 1);
    w.player_mut().heard.push(crate::noise::Heard {
        kind: crate::noise::SoundKind::Footsteps,
        at,
        source: at,
        loudness: 10,
        volume: crate::noise::Volume::Loud,
        seen: false,
    });
    let first = second_pass_is_the_full_snapshot(&mut w);
    assert!(!first.shows(k) && !first.sounds().is_empty());
    assert!(shown(&w, k) && w.perception.sounds().is_empty());
}

#[test]
fn the_second_pass_keeps_an_invisible_one_hidden() {
    let mut w = world_in(100, HALL2, false);
    let k = kobold(&w);
    let other = (w.state.actors.values())
        .find(|a| a.kind == ActorKind::Creature && a.id != k)
        .expect("the second kobold")
        .id;
    let invisible = w.content.status_id("invisible").expect("invisible");
    let def = w.content.status(invisible).clone();
    let mut them = w.edit_actor(other).expect("the second kobold");
    them.effects.add(invisible, &def, 50, None);
    drop(them);
    put(&mut w, k, 7);
    unnoticed(&mut w, k, true);
    second_pass_is_the_full_snapshot(&mut w);
    assert!(shown(&w, k) && !shown(&w, other) && w.perception.conceals(other));
}

#[test]
fn the_second_pass_keeps_the_players_allies() {
    let mut w = world(100);
    let k = kobold(&w);
    let kind = w.state.actors[&k].creature;
    let ally = w.make_ally(
        kind,
        Pos::new(2, 1),
        AllySource::Summoned { spell: None },
        None,
    );
    put(&mut w, k, 7);
    unnoticed(&mut w, k, true);
    second_pass_is_the_full_snapshot(&mut w);
    assert!(shown(&w, k) && shown(&w, ally));
}

/// What the player perceives of [`HALL`]: the light on each cell, and the light sources seen.
fn perceived(w: &World) -> (Vec<Option<PerceivedLight>>, Vec<SeenLight>) {
    let view = w.perception();
    let cells = (0..14).flat_map(|x| (0..4).map(move |y| Pos::new(x, y)));
    let light = cells.map(|p| view.light(p)).collect();
    (light, view.light_sources().to_vec())
}

#[test]
fn an_unnoticed_light_carriers_light_lands_on_seen_cells() {
    // In the dark, the kobold's torch: unnoticed, the kobold is not shown, but its light falls on
    // the cells the player sees as any light does (spec/04-perception.md).
    let (mut lit, mut dark) = (world_in(0, HALL, true), world_in(0, HALL, false));
    for w in [&mut lit, &mut dark] {
        let k = kobold(w);
        put(w, k, 7);
        w.player_mut().noticed.clear();
        w.look_again();
    }
    assert_ne!(perceived(&lit).0, perceived(&dark).0);
    assert!(!lit.perception().light_sources().is_empty());
    assert!(!shown(&lit, kobold(&lit)));
}

#[test]
fn an_unnoticed_light_carrier_is_looked_at_by_its_own_light() {
    // Its torch lights it: the player's look reaches it in the dark, though they missed it.
    let mut w = world_in(0, HALL, true);
    let k = kobold(&w);
    put(&mut w, k, 7);
    lurker(&mut w, k);
    unnoticed(&mut w, k, false);
    w.look_round();
    assert!(w.perception.reached().contains(&k));
    assert!(!shown(&w, k));
}

#[test]
fn the_look_shows_the_light_carrier_noticed_by_its_own_light_at_once() {
    // In the dark, the kobold's own torch lights it for the player's look; noticed, it and its
    // light are seen that turn, as a full computation sees them.
    let mut w = world_in(0, HALL, true);
    let k = kobold(&w);
    put(&mut w, k, 7);
    unnoticed(&mut w, k, true);
    w.look_round();
    assert!(shown(&w, k) && !w.perception().light_sources().is_empty());
    let full = w.computed_perception();
    assert!(
        *w.perception == full,
        "the look's snapshot differs from a full computation"
    );
}

/// In the dark, the kobold with its torch, a lurker the player's next check misses, at the turn
/// its entry in their set lapses (`notice::forget`): noticed before, now to be forgotten.
fn forgotten_light_carrier() -> (World, ActorId) {
    let mut w = world_in(0, HALL, true);
    let k = kobold(&w);
    put(&mut w, k, 7);
    lurker(&mut w, k);
    let memory = rules(&w).memory_turns;
    w.state.turn = memory + 1;
    unnoticed(&mut w, k, false);
    let key = w.state.actors[&k].key;
    w.player_mut().noticed.insert(key, 0);
    (w, k)
}

#[test]
fn a_forgotten_light_carrier_goes_from_sight_the_turn_it_is_forgotten() {
    let (mut w, k) = forgotten_light_carrier();
    w.look_round();
    let key = w.state.actors[&k].key;
    assert!(!w.state.player().noticed.contains_key(&key));
    assert!(!shown(&w, k));
}

#[test]
fn a_reload_of_the_turn_a_light_carrier_is_forgotten_perceives_the_same() {
    let (mut w, _) = forgotten_light_carrier();
    w.look_round();
    let loaded = crate::save::decode(&crate::save::encode(&w), w.content.clone()).expect("loads");
    assert!(
        *loaded.perception == *w.perception,
        "the reloaded snapshot differs from the live one"
    );
}

#[test]
fn a_creature_not_shown_casts_its_shadow_on_what_the_player_sees_but_the_invisible_none() {
    // A hall walled across: the player sees up to the wall at x 8 and not past it.
    let mut w = world_in(
        100,
        "##############\n#@......#...k#\n##############\n",
        false,
    );
    let k = kobold(&w);
    let glyph = w.content.creature(w.state.actors[&k].creature).glyph;
    let casters = |w: &mut World, x: i32| {
        put(w, k, x);
        w.player_mut().noticed.clear();
        w.look_again();
        assert!(!shown(w, k));
        (w.perception().unseen_casters().iter())
            .map(|c| (c.pos.x, c.glyph))
            .collect::<Vec<_>>()
    };
    assert_eq!(casters(&mut w, 7), [(7, glyph)], "unnoticed in view");
    assert_eq!(
        casters(&mut w, 9),
        [(9, glyph)],
        "out of sight beside the wall seen"
    );
    assert_eq!(casters(&mut w, 12), [], "too far from any cell seen");
    let invisible = w.content.status_id("invisible").expect("invisible");
    let def = w.content.status(invisible).clone();
    w.edit_actor(k)
        .expect("the kobold")
        .effects
        .add(invisible, &def, 50, None);
    assert_eq!(casters(&mut w, 7), [], "invisible");
}
