//! Noticing (`world/combat/notice.rs`): the check's dice exactly, each term of the passive, the
//! sets per pair, noticing with no check (the not hostile, an attack), forgetting, the unseen
//! blow (no check: #2650), Stalker's eye, saves and replays, and no draw without the rules.

use super::notice::{self, Look};
use crate::action::parse_actions;
use crate::check;
use crate::combat::roll_natural;
use crate::content::{ContentFiles, NoticeRules};
use crate::fov::radius2;
use crate::replay::Replay;
use crate::sight::LineOfSight;
use crate::skills::{Trained, Use};
use crate::stats::{AVERAGE, PerStat, Stat, Stats};
use crate::test_support::{draws, ungrade};
use crate::world::*;

/// A corridor: the player at the west end, a kobold at `k` (12, 1).
const CORRIDOR: &str = "\
##############
#@..........k#
#............#
##############
";

/// The built-in content with [`CORRIDOR`] at `ambient` light, the kobold without its torch and
/// seeing with `eyes`; `notice` off switches `[notice]` off.
fn world_with(ambient: u8, notice: bool, eyes: &str) -> World {
    fixture(ambient, notice, eyes, true)
}

/// [`world_with`], its actors as the content made them unless `even`.
fn fixture(ambient: u8, notice: bool, eyes: &str, even: bool) -> World {
    let mut files = ContentFiles::builtin();
    let text = include_str!("../../../../../assets/data/surprise.toml");
    if !notice {
        files.insert(
            "data/surprise.toml",
            &text.replacen("enabled = true", "enabled = false", 1),
        );
    }
    let kobold = include_str!("../../../../../assets/data/creatures/kobold.toml");
    files.insert(
        "data/creatures/kobold.toml",
        &kobold
            .replacen(
                "vision = \"darkvision\"",
                &format!("vision = \"{eyes}\""),
                1,
            )
            // Its torch would light the player up: this one goes without.
            .replacen("light = \"torch\"\n", "", 1),
    );
    files.insert(
        "levels/test_notice.toml",
        &format!(
            "name = \"Test\"\nambient = [{ambient}, {ambient}, {ambient}, 0]\nmap = '''\n{CORRIDOR}'''\n\
             [legend]\n\"@\" = {{ terrain = \"floor\", spawn = \"player\" }}\n\
             \"k\" = {{ terrain = \"floor\", creature = \"kobold\" }}\n"
        ),
    );
    files.insert(
        "scenarios/test_notice.toml",
        "name = \"T\"\nstart_level = \"test_notice\"\n",
    );
    let content = Arc::new(Content::load(&files).expect("fixture content is valid"));
    let mut w = World::new(content, "test_notice", None).expect("world");
    if !even {
        return w;
    }
    ungrade(&mut w);
    // Even sides: every score average, so every modifier 0; no skill.
    for actor in w.state.actors.values_mut() {
        actor.stats = Stats::new(PerStat::splat(AVERAGE), PerStat::splat(AVERAGE));
        actor.skills = Default::default();
    }
    w
}

fn world(ambient: u8) -> World {
    world_with(ambient, true, "darkvision")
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
    let actor = w.state.actors.get_mut(&id).expect("actor");
    let mut scores = PerStat::splat(AVERAGE);
    for s in Stat::ALL {
        scores[s] = actor.stats.score(s);
    }
    scores[stat] = value;
    actor.stats = Stats::new(scores, scores);
}

/// Trains actor `id` in `skill` to `value`.
fn train(w: &mut World, id: ActorId, skill: &str, value: u16) {
    let skill = w.content.skill_id(skill).expect("skill");
    let skills = &mut w.state.actors.get_mut(&id).expect("actor").skills;
    let mut all: Vec<_> = skills.iter().filter(|(s, _)| *s != skill).collect();
    all.push((skill, Trained { value, marks: 0 }));
    *skills = all.into_iter().collect();
}

/// The eyes creature `id` sees with.
fn eye(w: &World, id: ActorId) -> crate::content::VisionProfile {
    let me = &w.state.actors[&id];
    let def = w.content.creature(me.creature);
    me.eyes(&w.content, &w.content.vision_profiles()[def.vision])
        .into_owned()
}

/// Hider `other`'s passive against creature `id`, where it stands.
fn passive(w: &mut World, id: ActorId, other: ActorId) -> i32 {
    let (rules, eye) = (rules(w), eye(w, id));
    let at = w.state.actors[&other].pos;
    let World {
        state,
        content,
        lights,
        ..
    } = w;
    notice::passive(state, content, lights, &rules, (id, &eye), other, at)
}

/// What creature `id`'s look ([`notice::looks_at`]) comes to of `other` now.
fn look(w: &mut World, id: ActorId, other: ActorId) -> Look {
    let eye = eye(w, id);
    let World {
        state,
        content,
        lights,
        ..
    } = w;
    let (me, them) = (&state.actors[&id], &state.actors[&other]);
    let (from, at) = (me.pos, them.pos);
    let def = content.creature(me.creature);
    assert!(from.dist2(at) <= radius2(def.sight));
    let level = state.current();
    let los = LineOfSight::compute(from, def.sight, |p| level.is_opaque(content, p));
    notice::looks_at(state, content, lights, &los, &eye, id, other, at)
}

/// The label of creature `id`'s check for `other`.
fn label(w: &World, id: ActorId, other: ActorId) -> String {
    format!(
        "notice/{}/{}",
        w.state.actors.key(id),
        w.state.actors.key(other)
    )
}

/// Rigs `w`'s seed so that creature `id`'s next check for `other` comes out `made`.
fn rig(w: &mut World, id: ActorId, other: ActorId, made: bool) {
    let rules = rules(w);
    let needed = rules.base + passive(w, id, other);
    let me = &w.state.actors[&id];
    let modifier = me.effective_stats(&w.content).modifier(Stat::Willpower)
        + me.skill_effect(&w.content, crate::skills::Effect::Spot);
    let label = label(w, id, other);
    crate::test_support::rig(w, &label, |rng| check::check(rng, modifier, needed) == made);
}

/// Whether actor `id` has noticed actor `other` (its set holds it), whether or not it sees it.
fn noticed(w: &World, id: ActorId, other: ActorId) -> bool {
    let actors = &w.state.actors;
    (actors.get(&id)).is_some_and(|me| me.noticed.contains_key(actors.key(other).as_ref()))
}

#[test]
fn the_designs_two_examples_exactly() {
    // Two untrained actors in the dark, 3 cells apart: needed 4 + 2 (dark) = 6, 134 ways in 144.
    let mut w = world(0);
    let (player, k) = (w.state.player, kobold(&w));
    put(&mut w, player, 9);
    let needed = rules(&w).base + passive(&mut w, k, player);
    assert_eq!(needed, 6);
    assert_eq!(check::ways(0, needed), 134);
    // A level-1 thief (Dexterity +1, Stealth 17: Hide +12) beside a goblin (Willpower −1) in the
    // dark: needed 4 + 1 + 12 − 4 + 2 = 15 against −1, 45 ways in 144.
    score(&mut w, player, Stat::Dexterity, AVERAGE + 2);
    train(&mut w, player, "stealth", 17);
    score(&mut w, k, Stat::Willpower, AVERAGE - 1);
    put(&mut w, player, 11);
    let needed = rules(&w).base + passive(&mut w, k, player);
    assert_eq!(needed, 15);
    let willpower = w.state.actors[&k]
        .effective_stats(&w.content)
        .modifier(Stat::Willpower);
    assert_eq!(willpower, -1);
    assert_eq!(check::ways(willpower, needed), 45);
}

#[test]
fn shadow_wise_adds_to_hide_and_a_creatures_hide_is_its_skill() {
    // §9.3: the level-1 thief beside a goblin in the dark needs 15 against −1 (45 ways in 144 a
    // look); with Shadow-wise (+2 Hide) 17, 28 ways.
    let mut w = world(0);
    let (player, k) = (w.state.player, kobold(&w));
    score(&mut w, player, Stat::Dexterity, AVERAGE + 2);
    train(&mut w, player, "stealth", 17);
    score(&mut w, k, Stat::Willpower, AVERAGE - 1);
    put(&mut w, player, 11);
    assert_eq!(rules(&w).base + passive(&mut w, k, player), 15);
    w.player_mut().talents.take("shadow_wise", None);
    let needed = rules(&w).base + passive(&mut w, k, player);
    assert_eq!(needed, 17);
    assert_eq!(check::ways(-1, needed), 28);
    // A creature's Hide is its Stealth's alone (it has no talents): the kobold trained as the
    // thief is hides 2 worse than the thief with the talent.
    train(&mut w, k, "stealth", 17);
    let me = &w.state.actors[&k];
    assert_eq!(
        me.hiding(&w.content),
        me.skill_effect(&w.content, crate::skills::Effect::Hide)
    );
    assert_eq!(
        me.hiding(&w.content),
        w.state.actors[&player].hiding(&w.content) - 2
    );
}

#[test]
fn no_automatic_results() {
    // A natural 2 notices when the watcher's side is far enough ahead...
    let mut w = world(0);
    let (player, k) = (w.state.player, kobold(&w));
    put(&mut w, player, 11);
    score(&mut w, k, Stat::Willpower, 30);
    let two = label(&w, k, player);
    crate::test_support::rig(&mut w, &two, |rng| roll_natural(rng) == 2);
    assert_eq!(look(&mut w, k, player), Look::Seen, "a 2 notices");
    // ... and a natural 24 misses when the hider's is.
    let mut w = world(0);
    put(&mut w, player, 7);
    train(&mut w, player, "stealth", 200);
    score(&mut w, player, Stat::Dexterity, 30);
    let twenty_four = label(&w, k, player);
    crate::test_support::rig(&mut w, &twenty_four, |rng| roll_natural(rng) == 24);
    assert_eq!(look(&mut w, k, player), Look::Missed, "a 24 misses");
    assert!(!noticed(&w, k, player));
}

#[test]
fn the_distance_term_by_cells() {
    let mut w = world(0);
    let (player, k) = (w.state.player, kobold(&w));
    let dark = rules(&w).dark;
    // In the dark, within the kobold's darkvision (5): beside it to 5 cells off.
    for (cells, term) in [(1, -4), (2, -2), (3, 0), (4, 2), (5, 4)] {
        put(&mut w, player, 12 - cells);
        assert_eq!(passive(&mut w, k, player), dark + term, "{cells} cells");
    }
    // In light, as far as it sees: 6 cells and 9 give the most, +6.
    let mut w = world(120);
    let light = rules(&w).light(120, 40, false);
    for (cells, term) in [(6, 6), (9, 6)] {
        put(&mut w, player, 12 - cells);
        assert_eq!(passive(&mut w, k, player), light + term, "{cells} cells");
    }
}

#[test]
fn the_light_term_reads_the_watchers_eyes() {
    let rules = rules(&world(0));
    // At 3 cells the distance gives nothing: the passive is the light term alone.
    for (ambient, eyes, threshold) in [
        (0u8, "darkvision", 40),
        (50, "darkvision", 40),
        (100, "darkvision", 40),
        (30, "low_light", 12),
        (100, "low_light", 12),
    ] {
        let mut w = world_with(ambient, true, eyes);
        let (player, k) = (w.state.player, kobold(&w));
        assert_eq!(i32::from(eye(&w, k).threshold), threshold, "{eyes}");
        put(&mut w, player, 9);
        let want = rules.light(i32::from(ambient), threshold, false);
        assert_eq!(passive(&mut w, k, player), want, "{ambient} to {eyes}");
    }
}

#[test]
fn a_beacon_loses_its_bonuses_and_its_own_light_is_counted_once() {
    // Lit (the Light spell's status, a preset with no `beacon` of its own: the fallback), 4 cells
    // off in the dark: its own light leaves its cell dark to the rules of noticing, but it gets
    // neither the dark bonus nor the distance's +2, and takes the beacon off.
    let mut w = world(0);
    let (player, k) = (w.state.player, kobold(&w));
    put(&mut w, player, 8);
    let rules = rules(&w);
    assert_eq!(passive(&mut w, k, player), rules.dark + 2);
    let lit = w.content.status_id("lit").expect("lit");
    let def = w.content.status(lit).clone();
    w.player_mut().effects.add(lit, &def, 1, None);
    let preset = def.light.expect("it sheds light");
    assert_eq!(w.content.light(preset).beacon, None, "the fallback");
    assert_eq!(passive(&mut w, k, player), -rules.beacon);
    // The lights an actor carries name their own.
    let beacon = |id: &str| {
        let light = w.content.light_id(id).expect("light");
        w.content.light(light).beacon
    };
    assert_eq!(
        [
            "candle",
            "lantern",
            "lantern_bright",
            "lantern_hooded",
            "torch"
        ]
        .map(beacon),
        [Some(2), Some(6), Some(7), Some(3), Some(8)]
    );
}

#[test]
fn inner_light_is_a_faint_beacon() {
    // The Phoenix's Inner light (§9.6, 5): the ember is a beacon of 1, so its bearer gets neither
    // the dark bonus nor the distance's and takes 1 off; under a full moon and Ember-veined, 2.
    let mut w = world(0);
    let (player, k) = (w.state.player, kobold(&w));
    put(&mut w, player, 8);
    w.player_mut().talents.take("inner_light", None);
    assert_eq!(passive(&mut w, k, player), -1);
    let beacon = |id: &str| {
        let light = w.content.light_id(id).expect("light");
        w.content.light(light).beacon
    };
    assert_eq!(
        ["ember", "ember_full", "ember_glow"].map(beacon),
        [Some(1), Some(2), Some(2)]
    );
}

#[test]
fn a_busy_watcher_reads_its_set() {
    let mut w = world(0);
    let (player, k) = (w.state.player, kobold(&w));
    put(&mut w, player, 9);
    let (base, rules) = (passive(&mut w, k, player), rules(&w));
    let turn = w.state.turn + 10;
    w.state.turn = turn;
    let other = "elsewhere/1,1@0#0".to_string();
    w.state
        .actors
        .get_mut(&k)
        .expect("kobold")
        .noticed
        .insert(other.clone(), turn - 5);
    assert_eq!(
        passive(&mut w, k, player),
        base + rules.busy,
        "seen 5 turns ago"
    );
    w.state
        .actors
        .get_mut(&k)
        .expect("kobold")
        .noticed
        .insert(other, turn - 6);
    assert_eq!(passive(&mut w, k, player), base, "6 turns ago: not busy");
    // Its own entry for the hider makes it no busier.
    let key = w.state.actors[&player].key.clone();
    w.state
        .actors
        .get_mut(&k)
        .expect("kobold")
        .noticed
        .insert(key, turn);
    assert_eq!(passive(&mut w, k, player), base);
}

#[test]
fn stillness_after_a_wait_gone_after_a_step() {
    let mut w = world(0);
    let (player, k) = (w.state.player, kobold(&w));
    w.apply(&Action::Move(Dir::E));
    put(&mut w, player, 9);
    put(&mut w, k, 12);
    assert!(!w.state.actors[&player].waited);
    let moving = passive(&mut w, k, player);
    w.apply(&Action::Wait);
    assert!(w.state.actors[&player].waited);
    put(&mut w, player, 9);
    put(&mut w, k, 12);
    assert_eq!(passive(&mut w, k, player), moving + rules(&w).still);
    w.apply(&Action::Move(Dir::S));
    assert!(!w.state.actors[&player].waited, "a step ends it");
}

#[test]
fn per_pair_and_creatures_hide_from_creatures_alike() {
    let mut w = world(0);
    let (player, k) = (w.state.player, kobold(&w));
    put(&mut w, player, 8);
    // A second kobold beside the first.
    let id = ActorId(w.state.next_actor_id);
    w.state.next_actor_id += 1;
    let mut other = w.state.actors[&k].clone();
    (other.id, other.key, other.pos) = (id, format!("test/{}", id.0), Pos::new(12, 2));
    w.state.actors.insert(id, other);
    rig(&mut w, k, player, true);
    assert_eq!(look(&mut w, k, player), Look::Seen);
    assert!(noticed(&w, k, player));
    assert!(!noticed(&w, id, player), "one kobold's notice is its own");
    // An ally of the player hides from the kobold by the same check, and the kobold from it.
    let goblin = w.content.creature_id("goblin").expect("goblin");
    let ally = w.make_ally(
        goblin,
        Pos::new(9, 2),
        crate::world::allies::ally::AllySource::Summoned { spell: None },
        None,
    );
    rig(&mut w, k, ally, false);
    assert_eq!(look(&mut w, k, ally), Look::Missed);
    assert!(!noticed(&w, k, ally));
    rig(&mut w, ally, k, true);
    assert_eq!(look(&mut w, ally, k), Look::Seen);
    assert!(noticed(&w, ally, k));
}

#[test]
fn the_not_hostile_are_noticed_with_no_check() {
    let mut w = world(0);
    let (player, k) = (w.state.player, kobold(&w));
    put(&mut w, player, 9);
    let peaceful = w.content.factions().id("peaceful").expect("peaceful");
    w.state.actors.get_mut(&k).expect("kobold").faction_override = Some(peaceful);
    let before = draws(&w);
    assert_eq!(look(&mut w, k, player), Look::Seen);
    assert_eq!(draws(&w), before, "no check");
    assert!(w.sees_now(k, player));
    assert!(!w.unaware(k, player));
}

#[test]
fn an_entry_lapses_after_its_turns_and_the_gone_are_forgotten() {
    let mut w = world(0);
    let (player, k) = (w.state.player, kobold(&w));
    let memory = rules(&w).memory_turns;
    let key = w.state.actors[&player].key.clone();
    let turn = w.state.turn;
    let set = &mut w.state.actors.get_mut(&k).expect("kobold").noticed;
    set.insert(key, turn);
    set.insert("gone/1,1@0#0".into(), turn);
    w.state.turn = turn + memory;
    notice::forget(&mut w.state, &w.content, k);
    assert!(noticed(&w, k, player), "its last turn");
    assert_eq!(w.state.actors[&k].noticed.len(), 1, "the gone one went");
    w.state.turn += 1;
    notice::forget(&mut w.state, &w.content, k);
    assert!(!noticed(&w, k, player), "lapsed");
}

#[test]
fn being_hurt_reveals_no_one_but_an_attack_does() {
    let mut w = world(0);
    let (player, k) = (w.state.player, kobold(&w));
    put(&mut w, player, 9);
    let mut events = Vec::new();
    w.hurt(k, 1, super::fight::Harm::Place, &mut events);
    assert!(!noticed(&w, k, player), "hurt by the place");
    // A second kobold within its darkvision of the player, and a third out of every sight
    // (beyond its darkvision in the dark).
    let spawn = |w: &mut World, x: i32| {
        let id = ActorId(w.state.next_actor_id);
        w.state.next_actor_id += 1;
        let mut other = w.state.actors[&k].clone();
        (other.id, other.key, other.pos) = (id, format!("test/{}", id.0), Pos::new(x, 2));
        w.state.actors.insert(id, other);
        id
    };
    let (near, far) = (spawn(&mut w, 8), spawn(&mut w, 1));
    put(&mut w, player, 11);
    assert!(w.sight_reaches(near, player) && !w.sight_reaches(far, player));
    w.attack_noticed(player, k);
    assert!(noticed(&w, k, player), "its target");
    assert!(noticed(&w, near, player), "in its sight");
    assert!(!noticed(&w, far, player), "out of its sight");
}

#[test]
fn an_attack_on_a_third_in_view_is_noticed() {
    let mut w = world(0);
    let (player, k) = (w.state.player, kobold(&w));
    put(&mut w, player, 10);
    let id = ActorId(w.state.next_actor_id);
    w.state.next_actor_id += 1;
    let mut other = w.state.actors[&k].clone();
    (other.id, other.key, other.pos) = (id, format!("test/{}", id.0), Pos::new(9, 2));
    w.state.actors.insert(id, other);
    assert!(w.sight_reaches(k, player));
    w.attack_noticed(player, id);
    assert!(noticed(&w, id, player));
    assert!(noticed(&w, k, player), "it saw the blow");
}

#[test]
fn the_unseen_blow_finds_one_that_lost_sight_unaware() {
    // The kobold hunts the player and has noticed them; the player stands in the dark beyond its
    // darkvision (normal eyes: none).
    let mut w = world_with(0, true, "normal");
    let (player, k) = (w.state.player, kobold(&w));
    put(&mut w, player, 11);
    let key = w.state.actors[&player].key.clone();
    let turn = w.state.turn;
    let me = w.state.actors.get_mut(&k).expect("kobold");
    me.noticed.insert(key, turn);
    me.mind.last_seen = Some(Pos::new(11, 1));
    assert!(w.unaware(k, player), "hunting, but it does not see them");
    // The player's blow at it is a sneak attack all the same, and draws nothing of its own.
    let before = draws(&w);
    let caught = w.caught_by(player, k, true);
    assert_eq!(caught, Some(crate::action::Caught::Unaware));
    assert_eq!(draws(&w), before, "no check");
    // Seen, it is aware.
    let mut w = world_with(120, true, "normal");
    let (player, k) = (w.state.player, kobold(&w));
    put(&mut w, player, 11);
    let key = w.state.actors[&player].key.clone();
    let turn = w.state.turn;
    w.state
        .actors
        .get_mut(&k)
        .expect("kobold")
        .noticed
        .insert(key, turn);
    assert!(!w.unaware(k, player));
    // Invisible, unaware again, whatever it hunts.
    let invisible = w.content.status_id("invisible").expect("invisible");
    let def = w.content.status(invisible).clone();
    w.player_mut().effects.add(invisible, &def, 5, None);
    assert!(w.unaware(k, player));
}

#[test]
fn unnoticed_it_is_unaware_and_stalkers_eye_says_so() {
    let mut w = world(0);
    let (player, k) = (w.state.player, kobold(&w));
    put(&mut w, player, 9);
    w.player_mut().talents.take("stalkers_eye", None);
    w.apply(&Action::SetVision("darkvision".to_string()));
    put(&mut w, player, 9);
    w.state.actors.get_mut(&k).expect("kobold").noticed.clear();
    // The player has noticed it: it is shown.
    crate::test_support::known(&mut w, k);
    assert!(
        w.unaware(k, player),
        "its sight reaches them, but it has not noticed them"
    );
    let seen = |w: &mut World| {
        *w.perception = crate::perception::Perception::compute(&w.state, &w.content, &mut w.lights);
        (w.perception().actors().iter())
            .find(|a| a.id == k)
            .map(|a| a.unaware)
    };
    assert_eq!(seen(&mut w), Some(true));
    let key = w.state.actors[&player].key.clone();
    let turn = w.state.turn;
    w.state
        .actors
        .get_mut(&k)
        .expect("kobold")
        .noticed
        .insert(key, turn);
    assert_eq!(seen(&mut w), Some(false));
}

#[test]
fn a_look_the_player_stays_unnoticed_by_trains_stealth() {
    let mut w = world(0);
    let (player, k) = (w.state.player, kobold(&w));
    put(&mut w, player, 9);
    train(&mut w, player, "stealth", 10);
    assert!(w.trains(Use::Sneak));
    rig(&mut w, k, player, false);
    let (before, training) = (draws(&w), w.state.training.clone());
    assert_eq!(w.nearest_hostile_in_sight(k), None);
    assert_eq!(draws(&w), before + 1, "the check");
    assert_ne!(w.state.training, training, "the training");
}

#[test]
fn one_check_per_pair_in_an_action_however_often_it_looks() {
    // An ally or a familiar looks several times in one action (`ally.rs`, `familiar.rs`): a
    // hider it missed gets no second check until its next action.
    let mut w = world(0);
    let (player, k) = (w.state.player, kobold(&w));
    put(&mut w, player, 9);
    rig(&mut w, k, player, false);
    let before = draws(&w);
    assert_eq!(w.nearest_hostile_in_sight(k), None);
    assert_eq!(w.nearest_hostile_in_sight(k), None);
    assert_eq!(draws(&w), before + 1, "one check in the action");
    // Its next action looks afresh.
    w.missed_looks.clear();
    w.nearest_hostile_in_sight(k);
    assert_eq!(draws(&w), before + 2, "a check in the next");
}

#[test]
fn no_draws_and_sight_alone_without_the_rules() {
    let mut w = world_with(0, false, "darkvision");
    let (player, k) = (w.state.player, kobold(&w));
    put(&mut w, player, 9);
    let before = draws(&w);
    assert_eq!(look(&mut w, k, player), Look::Seen);
    assert_eq!(draws(&w), before);
    assert!(w.sees_now(k, player));
    assert!(w.state.actors[&k].noticed.is_empty());
}

#[test]
fn the_sets_survive_saves_and_replays() {
    for ambient in [0, 120] {
        // The player creeping on the kobold, waiting on the way.
        let mut w = fixture(ambient, true, "darkvision", false);
        let mut replay = Replay::new(&w);
        for action in &parse_actions("move:E*5 wait move:E*3 wait*3").expect("actions") {
            w.apply(action);
            replay.push(action, &w);
        }
        let loaded =
            crate::save::decode(&crate::save::encode(&w), w.content.clone()).expect("loads");
        assert_eq!(loaded.state(), w.state());
        let replayed = replay.run(w.content.clone()).expect("the replay verifies");
        assert_eq!(replayed.state_hash(), w.state_hash());
    }
}

/// The built-in content with [`CORRIDOR`] in a lit room (100), creature `creature` (as its type
/// makes it, ungraded) at the east end, and a level-1 player with every score average (Willpower
/// modifier 0) and no skill (Spot 0).
fn lit_room_with(creature: &str) -> (World, ActorId) {
    let mut files = ContentFiles::builtin();
    files.insert(
        "levels/test_notice.toml",
        &format!(
            "name = \"Test\"\nambient = [100, 100, 100, 0]\nmap = '''\n{CORRIDOR}'''\n\
             [legend]\n\"@\" = {{ terrain = \"floor\", spawn = \"player\" }}\n\
             \"k\" = {{ terrain = \"floor\", creature = \"{creature}\" }}\n"
        ),
    );
    files.insert(
        "scenarios/test_notice.toml",
        "name = \"T\"\nstart_level = \"test_notice\"\n",
    );
    let content = Arc::new(Content::load(&files).expect("fixture content is valid"));
    let mut w = World::new(content, "test_notice", None).expect("world");
    ungrade(&mut w);
    let player = w.state.player;
    let me = w.state.actors.get_mut(&player).expect("player");
    me.stats = Stats::new(PerStat::splat(AVERAGE), PerStat::splat(AVERAGE));
    me.skills = Default::default();
    let it = kobold(&w);
    (w, it)
}

#[test]
fn the_player_notices_creatures_by_their_stealth_as_the_design_gives() {
    // The design's §4.7, last table: a level-1 player (Willpower and Spot 0, normal eyes) in a
    // lit room (100: −3 on normal eyes), at 6, 3, and 1 cells. The barrow spider: Dexterity +3,
    // Stealth 50 (Hide +13), passive +16; the cat: +4, Stealth 60 (+14), +18.
    for (creature, passive, odds) in [
        ("barrow_spider", 16, [(6, 23, 3), (3, 17, 36), (1, 13, 78)]),
        ("cat", 18, [(6, 25, 0), (3, 19, 21), (1, 15, 55)]),
    ] {
        let (mut w, it) = lit_room_with(creature);
        let player = w.state.player;
        let them = &w.state.actors[&it];
        let before = them.effective_stats(&w.content).modifier(Stat::Dexterity)
            + them.skill_effect(&w.content, crate::skills::Effect::Hide);
        assert_eq!(
            before, passive,
            "{creature}'s passive before distance and light"
        );
        let rules = rules(&w);
        let eye = w.state.eyes(&w.content);
        for (cells, needed, ways) in odds {
            put(&mut w, player, 12 - cells);
            let World {
                state,
                content,
                lights,
                ..
            } = &mut w;
            let at = state.actors[&it].pos;
            let got = rules.base
                + notice::passive(state, content, lights, &rules, (player, &eye), it, at);
            assert_eq!(got, needed, "{creature} at {cells} cells");
            assert_eq!(check::ways(0, got), ways, "{creature} at {cells} cells");
        }
    }
}
