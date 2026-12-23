//! Noticing (`world/combat/notice.rs`): the check's dice exactly, each term of the passive, the
//! sets per pair, noticing with no check (the not hostile, an attack), forgetting, the unseen blow
//! (no check), Stalker's eye, and no draw without the rules.

use super::notice::{self, Look};
use crate::check;
use crate::combat::roll_natural;
use crate::content::NoticeRules;
use crate::fov::radius2;
use crate::sight::LineOfSight;
use crate::skills::Use;
use crate::stats::{AVERAGE, PerStat, Stat, Stats};
use crate::test_support::{draws, rig_training, scene, skill_marks, train, ungrade};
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
    let kobold = "data/creatures/kobold.toml";
    let eyes = format!("vision = \"{eyes}\"");
    let mut corridor = (scene(CORRIDOR.trim_end()).legend('k', "creature = \"kobold\""))
        .level(&format!("ambient = [{ambient}, {ambient}, {ambient}, 0]"))
        .edit(kobold, "vision = \"darkvision\"", &eyes)
        // Its torch would light the player up: this one goes without.
        .edit(kobold, "light = \"torch\"\n", "");
    if !notice {
        corridor = corridor.without_noticing();
    }
    let mut w = corridor.world();
    even(&mut w);
    w
}

/// Even sides: nobody greater or lesser, every score average, so every modifier 0; no skill.
pub(super) fn even(w: &mut World) {
    let content = w.content.clone();
    ungrade(w);
    for actor in w.state.actors.values_mut() {
        let mut edit = actor.edit(&content);
        edit.stats = Stats::new(PerStat::splat(AVERAGE), PerStat::splat(AVERAGE));
        edit.skills = Default::default();
    }
}

fn world(ambient: u8) -> World {
    world_with(ambient, true, "darkvision")
}

pub(super) fn rules(w: &World) -> NoticeRules {
    notice::rules(&w.content).expect("noticing is on")
}

pub(super) fn kobold(w: &World) -> ActorId {
    (w.state.actors.values())
        .find(|a| a.kind == ActorKind::Creature)
        .expect("the kobold")
        .id
}

/// Actor `id`'s own side of its passive: its Dexterity modifier and Hide.
pub(super) fn own_side(w: &World, id: ActorId) -> i32 {
    let me = &w.state.actors[&id];
    me.effective_stats().modifier(Stat::Dexterity) + me.hiding(&w.content)
}

/// Puts actor `id` on cell (`x`, 1).
pub(super) fn put(w: &mut World, id: ActorId, x: i32) {
    w.state.actors.get_mut(&id).expect("actor").pos = Pos::new(x, 1);
}

/// Sets actor `id`'s score in `stat`.
pub(super) fn score(w: &mut World, id: ActorId, stat: Stat, value: u8) {
    let content = w.content.clone();
    let actor = w.state.actors.get_mut(&id).expect("actor");
    let mut scores = PerStat::splat(AVERAGE);
    for s in Stat::ALL {
        scores[s] = actor.stats.score(s);
    }
    scores[stat] = value;
    actor.edit(&content).stats = Stats::new(scores, scores);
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
    let modifier = me.effective_stats().modifier(Stat::Willpower)
        + me.skill_effect(&w.content, crate::skills::Effect::Spot);
    let label = label(w, id, other);
    crate::test_support::rig(w, &label, |rng| check::check(rng, modifier, needed) == made);
}

/// Whether actor `id` has noticed actor `other` (its set holds it), whether or not it sees it.
fn noticed(w: &World, id: ActorId, other: ActorId) -> bool {
    let actors = &w.state.actors;
    (actors.get(&id)).is_some_and(|me| me.noticed.contains_key(&actors[&other].key))
}

/// Of a thief in the dark: what the terms come to is `NoticeRules`' (`content/surprise.rs`).
#[test]
fn a_passive_is_the_hiders_side_the_distance_and_the_light() {
    let mut w = world(0);
    let (player, k) = (w.state.player, kobold(&w));
    score(&mut w, player, Stat::Dexterity, AVERAGE + 2);
    train(&mut w, player, "stealth", Some(17));
    let (rules, threshold) = (rules(&w), i32::from(eye(&w, k).threshold));
    let own = own_side(&w, player);
    assert!(own > 1, "Dexterity and Hide");
    for cells in [1, 3, 5] {
        put(&mut w, player, 12 - cells);
        let terms = rules.distance(cells, false) + rules.light(0, threshold, false);
        assert_eq!(passive(&mut w, k, player), own + terms, "{cells} cells");
    }
}

#[test]
fn hiding_is_the_skill_and_the_talents() {
    let mut w = world(0);
    let (player, k) = (w.state.player, kobold(&w));
    train(&mut w, player, "stealth", Some(17));
    train(&mut w, k, "stealth", Some(17));
    let hiding = |w: &World, id| w.state.actors[&id].hiding(&w.content);
    let skill = w.state.actors[&k].skill_effect(&w.content, crate::skills::Effect::Hide);
    assert!(skill > 0);
    assert_eq!((hiding(&w, player), hiding(&w, k)), (skill, skill));
    w.player_takes("shadow_wise", None);
    assert!(hiding(&w, player) > skill, "Shadow-wise");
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
    train(&mut w, player, "stealth", Some(200));
    score(&mut w, player, Stat::Dexterity, 30);
    let twenty_four = label(&w, k, player);
    crate::test_support::rig(&mut w, &twenty_four, |rng| roll_natural(rng) == 24);
    assert_eq!(look(&mut w, k, player), Look::Missed, "a 24 misses");
    assert!(!noticed(&w, k, player));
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
    w.edit_player().effects.add(lit, &def, 1, None);
    let preset = def.light.expect("it sheds light");
    assert_eq!(w.content.light(preset.id()).beacon, None, "the fallback");
    assert_eq!(passive(&mut w, k, player), -rules.beacon);
}

#[test]
fn inner_light_is_a_faint_beacon() {
    // The Phoenix's Inner light (§9.6, 5): the ember is a beacon of 1, so its bearer gets neither
    // the dark bonus nor the distance's and takes 1 off; under a full moon and Ember-veined, 2.
    let mut w = world(0);
    let (player, k) = (w.state.player, kobold(&w));
    put(&mut w, player, 8);
    w.player_takes("inner_light", None);
    assert_eq!(passive(&mut w, k, player), -1);
}

#[test]
fn a_busy_watcher_reads_its_set() {
    let mut w = world(0);
    let (player, k) = (w.state.player, kobold(&w));
    put(&mut w, player, 9);
    let (base, rules) = (passive(&mut w, k, player), rules(&w));
    let turn = w.state.turn + 10;
    w.state.turn = turn;
    let other = ActorKey::parse("elsewhere/1,1@0#0");
    w.state
        .actors
        .get_mut(&k)
        .expect("kobold")
        .noticed
        .insert(other, turn - 5);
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
    let key = w.state.actors[&player].key;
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
    (other.id, other.key, other.pos) = (id, format!("test/{}", id.0).into(), Pos::new(12, 2));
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
    w.state
        .actors
        .get_mut(&k)
        .expect("kobold")
        .rare_mut()
        .faction_override = Some(peaceful);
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
    let key = w.state.actors[&player].key;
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
        (other.id, other.key, other.pos) = (id, format!("test/{}", id.0).into(), Pos::new(x, 2));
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
fn the_unseen_blow_finds_one_that_lost_sight_unaware() {
    // The kobold hunts the player and has noticed them; the player stands in the dark beyond its
    // darkvision (normal eyes: none).
    let mut w = world_with(0, true, "normal");
    let (player, k) = (w.state.player, kobold(&w));
    put(&mut w, player, 11);
    let key = w.state.actors[&player].key;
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
    let key = w.state.actors[&player].key;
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
    w.edit_player().effects.add(invisible, &def, 5, None);
    assert!(w.unaware(k, player));
}

#[test]
fn unnoticed_it_is_unaware_and_stalkers_eye_says_so() {
    let mut w = world(0);
    let (player, k) = (w.state.player, kobold(&w));
    put(&mut w, player, 9);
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
        *w.perception = w.computed_perception();
        (w.perception().actors().iter())
            .find(|a| a.id == k)
            .map(|a| a.unaware)
    };
    assert_eq!(seen(&mut w), Some(false), "never without the talent");
    w.player_takes("stalkers_eye", None);
    assert_eq!(seen(&mut w), Some(true));
    let key = w.state.actors[&player].key;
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
    train(&mut w, player, "stealth", Some(10));
    for made in [true, false] {
        let mut w = w.clone();
        rig(&mut w, k, player, made);
        rig_training(&mut w, |w| w.train(Use::Sneak), |d| d == 0);
        let before = draws(&w);
        assert_eq!(w.look_for_hostile(k).is_some(), made);
        assert_eq!(draws(&w), before + 1, "the check");
        assert_eq!(skill_marks(&w, "stealth"), Some(u8::from(!made)));
    }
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
    assert_eq!(w.look_for_hostile(k), None);
    assert_eq!(w.look_for_hostile(k), None);
    assert_eq!(draws(&w), before + 1, "one check in the action");
    // Its next action looks afresh.
    w.missed_looks.clear();
    w.look_for_hostile(k);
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
