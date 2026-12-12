//! The familiar (`familiar.rs`): the name and the arrival, none at the start, the touch (her hex,
//! her the giver, her other hexes kept going), the harrying, the shared kept-beast rules (growth,
//! always along, the words, the dumps), a companion beside it, and saves. The familiar spells'
//! own: `world/magic/familiar_spell_tests.rs`.

use super::*;
use crate::action::AttackKind;
use crate::character::CharacterSpec;
use crate::combat::Blow;
use crate::content::{Content, ContentFiles, Stance};
use crate::perception::Perception;
use crate::test_support::{CONTENT as BUILTIN, run, said};
use crate::world::stance_between;
use std::sync::{Arc, LazyLock};

/// The builtin content with a lit hall of two kobolds, stairs down to a quiet floor.
static HALL: LazyLock<Arc<Content>> = LazyLock::new(|| {
    let mut files = ContentFiles::builtin();
    files.insert("levels/famil_hall.toml", HALL_LEVEL);
    files.insert("levels/famil_below.toml", BELOW_LEVEL);
    files.insert(
        "scenarios/famil_hall.toml",
        "name = \"Hall\"\nstart_level = \"famil_hall\"\nhp = 100\n",
    );
    Arc::new(Content::load(&files).expect("test content is valid"))
});

const HALL_LEVEL: &str = r##"
name = "Hall"
ambient = [255, 255, 255, 0]
map = '''
######################
#@..k...k...........>#
#....................#
#....................#
######################
'''
[legend]
"@" = { terrain = "floor", spawn = "player" }
"k" = { terrain = "floor", creature = "kobold" }
">" = { terrain = "stairs_down", to = "famil_below" }
"##;

const BELOW_LEVEL: &str = r##"
name = "Below"
ambient = [255, 255, 255, 0]
map = '''
##########
#<.......#
#........#
##########
'''
[legend]
"<" = { terrain = "stairs_up", to = "famil_hall" }
"##;

fn spec(text: &str) -> CharacterSpec {
    text.parse().expect("a character")
}

/// A kitted run of `spec` on the Ascmearc's start, as New run makes one, with a familiar.
fn kitted(spec: &str, seed: u64) -> World {
    // Not Keen ears: a Griffin (some seeds' sign) holds it from birth.
    let picks = vec!["deep_lungs".into(), "lean".into(), "healthy".into()];
    let spec = self::spec(spec).with_talents(picks);
    let mut w = World::start_run(
        BUILTIN.clone(),
        "ascmearc",
        Some(seed),
        Some(&spec),
        None,
        true,
    )
    .expect("world");
    w.give_familiar();
    w
}

/// A human witch in the hall (no kit, no story), with a familiar.
fn hall(seed: u64) -> World {
    let mut w = World::with_character(
        HALL.clone(),
        "famil_hall",
        Some(seed),
        Some(&spec("human,female,witch")),
    )
    .expect("world");
    w.give_familiar();
    w
}

fn familiar_of(w: &World) -> (&Actor, &CompanionData) {
    let id = w.familiar().expect("a familiar");
    let actor = &w.state.actors[&id];
    (actor, actor.familiar().expect("familiar data"))
}

/// The kobolds of the hall, nearest the player first.
fn kobolds(w: &World) -> Vec<ActorId> {
    let kobold = w.content().creature_id("kobold").unwrap();
    let mut out: Vec<&Actor> = (w.state.actors.values())
        .filter(|a| a.creature == kobold && a.level == w.state.current_level)
        .collect();
    out.sort_by_key(|a| a.pos.x);
    out.into_iter().map(|a| a.id).collect()
}

fn status(w: &World, id: &str) -> crate::content::StatusId {
    w.content().status_id(id).expect(id)
}

// ---- the coming ----------------------------------------------------------------------------

#[test]
fn every_familiar_a_spell_may_call_arrives() {
    let rules = BUILTIN.familiars().expect("familiars.toml");
    for beast in rules.every_kind() {
        assert!(rules.arrives(beast).is_some(), "{beast:?}");
    }
}

#[test]
fn a_familiars_name_is_one_of_the_names() {
    let names = &BUILTIN.familiars().unwrap().names;
    assert!(names.contains(&super::name_for(&BUILTIN, 7, ActorId(1))));
}

#[test]
fn a_familiar_comes_named_whole_and_shown_in_the_dumps() {
    let content = &*BUILTIN;
    let rules = content.familiars().unwrap();
    let w = kitted("human,female,witch", 7);
    let (beast, data) = familiar_of(&w);
    let kind = content.creature(beast.creature);
    assert!(rules.names.contains(&data.name), "{}", data.name);
    assert_eq!(data.grade, kind.level.max(1));
    assert_eq!(beast.hp, beast.max_hp(content), "whole");
    assert!(
        beast.rare().ally.as_ref().unwrap().until.is_none(),
        "for good"
    );
    assert_eq!(beast.faction(content), w.state.player().faction(content));
    assert!(w.companion().is_none(), "a familiar is no companion");
    let line = format!(
        "{}, your {}, {}.",
        data.name,
        kind.name,
        rules.arrives(beast.creature).unwrap()
    );
    assert!(said(&w).contains(&line), "{:?}", said(&w));
    // The dumps.
    let layers = crate::dump::parse_layers("familiar").unwrap();
    let text = crate::dump::ascii(&w, &layers);
    let head = format!(
        "{}, {} {} (grade {})",
        data.name,
        crate::text::article(&kind.name),
        kind.name,
        data.grade
    );
    assert!(text.contains(&head), "{text}");
    let json = crate::dump::json(&w, &[], false);
    assert_eq!(json["familiar"]["name"], data.name.as_str());
    assert_eq!(json["familiar"]["creature"], kind.id.as_str());
    assert_eq!(json["companion"], serde_json::Value::Null);
    assert_eq!(json["allies"][0]["source"], "familiar");
    let actors = crate::dump::parse_layers("actors").unwrap();
    let text = crate::dump::ascii(&w, &actors);
    // On the overworld: it rides in the retinue.
    assert!(
        text.contains(&format!("(familiar; follow; retinue; named {}", data.name)),
        "{text}"
    );
}

#[test]
fn a_witch_begins_with_no_familiar() {
    let picks = vec!["deep_lungs".into(), "lean".into(), "healthy".into()];
    let witch = spec("human,female,witch").with_talents(picks);
    let w = World::start_run(
        BUILTIN.clone(),
        "ascmearc",
        Some(7),
        Some(&witch),
        None,
        true,
    )
    .expect("world");
    assert!(w.familiar().is_none());
    let layers = crate::dump::parse_layers("familiar").unwrap();
    assert!(crate::dump::ascii(&w, &layers).contains("no familiar"));
}

#[test]
fn a_restored_run_makes_no_second_familiar() {
    let w = hall(3);
    let again = World::from_state(HALL.clone(), w.state().clone()).expect("restored");
    assert_eq!(again.allies_of(again.state.player).len(), 1);
    assert_eq!(again.state_hash(), w.state_hash());
}

// ---- the touch -----------------------------------------------------------------------------

#[test]
fn the_touch_lays_her_evil_eye_with_her_as_the_giver_and_keeps_her_hexes_going() {
    let mut w = hall(3);
    let content = w.content().clone();
    let player = w.state.player;
    let familiar = w.familiar().unwrap();
    let kobold = kobolds(&w)[0];
    let hexed = status(&w, "ill_wished");
    let weakened = status(&w, "weakened");
    let evil_eye = content.spell(content.spell_id("evil_eye").unwrap());
    let degrees = w.state.player().spell_degrees(&content, evil_eye).unwrap();
    let mut events = Vec::new();
    // Her Hex of weakness, worn a while.
    w.afflict(kobold, weakened, 2, Some(player), &mut events);
    w.state
        .actors
        .get_mut(&kobold)
        .unwrap()
        .effects
        .get_mut(weakened)
        .unwrap()
        .wear = 30;
    w.familiar_touch(familiar, kobold, AttackKind::Melee, &mut events);
    let effects = &w.state.actors[&kobold].effects;
    let eye = effects.get(hexed).expect("hexed");
    assert_eq!(eye.by, Some(player), "her hex, not the cat's");
    assert_eq!(eye.severity, degrees.min(content.status(hexed).max));
    let weak = effects.get(weakened).expect("still weakened");
    assert_eq!(
        (weak.severity, weak.wear),
        (2, 0),
        "refreshed at its own degree"
    );
    // Cackle sees the familiar's hex as hers.
    assert!(
        (w.own_hexes_in_sight().iter()).any(|&(id, s, _)| id == kobold && s == hexed),
        "{:?}",
        w.own_hexes_in_sight()
    );
    // A missile, or a blow at the master, lays nothing.
    let other = kobolds(&w)[1];
    w.familiar_touch(familiar, other, AttackKind::Thrown, &mut events);
    w.familiar_touch(familiar, player, AttackKind::Melee, &mut events);
    assert!(!w.state.actors[&other].effects.has(hexed));
    assert!(!w.state.player().effects.has(hexed));
}

#[test]
fn a_greater_familiars_blow_bites_a_hexed_foe() {
    let mut w = hall(3);
    let player = w.state.player;
    let familiar = w.familiar().unwrap();
    let kobold = kobolds(&w)[0];
    let weakened = status(&w, "weakened");
    w.afflict(kobold, weakened, 1, Some(player), &mut Vec::new());
    let blow = Blow::plain(5, None);
    let lesser = w.familiar_bite(familiar, kobold, blow).damage;
    assert_eq!(lesser, 5, "a lesser familiar's blow is its own");
    w.set_familiar_tier(2);
    assert!(w.familiar_bite(familiar, kobold, blow).damage > 5);
}

#[test]
fn a_summoned_cats_blow_hexes_no_one() {
    let mut w = hall(3);
    run(&mut w, "ally:cat");
    let cat = content_id(&w, "cat");
    let summon = (w.allies_of(w.state.player).into_iter())
        .find(|id| {
            let a = &w.state.actors[id];
            a.creature == cat && a.familiar().is_none()
        })
        .expect("the summoned cat");
    let kobold = kobolds(&w)[0];
    w.familiar_touch(summon, kobold, AttackKind::Melee, &mut Vec::new());
    assert!(w.state.actors[&kobold].effects.iter().next().is_none());
}

fn content_id(w: &World, id: &str) -> crate::content::CreatureId {
    w.content().creature_id(id).expect(id)
}

#[test]
fn the_familiars_scratch_hexes_what_it_fights() {
    let mut w = hall(5);
    let hexed = status(&w, "ill_wished");
    let player = w.state.player;
    let familiar = w.familiar().expect("a familiar");
    let foe = kobolds(&w)[0];
    let at = w.state.actors[&foe].pos;
    // Beside the kobold, the scratch rigged to land.
    let beside = (crate::geom::Dir::ALL.into_iter())
        .map(|d| at.step(d))
        .find(|&p| {
            let level = w.state.current();
            level.is_walkable(w.content(), p) && w.state.actor_at(&level.record.id, p).is_none()
        })
        .expect("room beside the kobold");
    w.state.actors.get_mut(&familiar).expect("there").pos = beside;
    crate::test_support::rig_blow(&mut w, (familiar, foe), crate::test_support::Rolled::Hit);
    let profile = w.state.actors[&familiar].melee(w.content());
    let kind = crate::action::AttackKind::Melee;
    let blow = w.attack_with(familiar, foe, kind, Some(profile), &mut Vec::new());
    assert!(blow.expect("a scratch").strike.is_hit());
    let hex = w.state.actors[&foe].effects.get(hexed);
    assert_eq!(hex.and_then(|e| e.by), Some(player), "{:?}", said(&w));
}

// ---- the harrying --------------------------------------------------------------------------

fn hostile(s: &WorldState, c: &Content, _: &Actor, a: &Actor) -> bool {
    stance_between(s, c, s.player(), a) == Stance::Hostile
}

#[test]
fn the_familiar_goes_for_what_she_hexed_before_what_is_nearer() {
    let mut w = hall(3);
    let player = w.state.player;
    let familiar = w.familiar().unwrap();
    let [near, far] = kobolds(&w)[..] else {
        panic!("two kobolds");
    };
    // Where whatever kind it is sees both.
    let at = crate::geom::Pos::new(3, 2);
    w.state.actors.get_mut(&familiar).unwrap().pos = at;
    assert_eq!(w.quarry(familiar, &hostile).map(|q| q.0), Some(near));
    let hexed = status(&w, "ill_wished");
    w.afflict(far, hexed, 1, Some(player), &mut Vec::new());
    assert_eq!(
        w.quarry(familiar, &hostile).map(|q| q.0),
        Some(far),
        "her hexed first"
    );
    // Another's hex is not hers.
    let mut w = hall(3);
    let familiar = w.familiar().unwrap();
    w.state.actors.get_mut(&familiar).unwrap().pos = at;
    w.afflict(far, hexed, 1, None, &mut Vec::new());
    assert_eq!(w.quarry(familiar, &hostile).map(|q| q.0), Some(near));
}

// ---- the kept beast's rules ----------------------------------------------------------------

#[test]
fn the_familiar_grows_with_its_witch() {
    let content = &*BUILTIN;
    let mut w = kitted("human,female,witch", 7);
    run(&mut w, "xp:2000 levelup:auto");
    assert_eq!(w.player_level(), 4);
    let (beast, data) = familiar_of(&w);
    assert_eq!(data.grade, 4.max(content.creature(beast.creature).level));
    assert!(said(&w).contains(&format!("{} grows stronger.", data.name)));
}

#[test]
fn a_familiar_held_fast_across_the_hall_comes_down_the_stairs_all_the_same() {
    let mut w = hall(3);
    let familiar = w.familiar().unwrap();
    let webbed = status(&w, "webbed");
    w.afflict(familiar, webbed, 2, None, &mut Vec::new());
    w.state.actors.get_mut(&familiar).unwrap().pos = crate::geom::Pos::new(10, 3);
    for k in kobolds(&w) {
        w.state.actors.remove(&k);
    }
    w.state.actors.get_mut(&w.state.player).unwrap().pos = crate::geom::Pos::new(19, 1);
    run(&mut w, "move:E descend");
    assert_eq!(w.state.current_level, "famil_below");
    let (beast, data) = familiar_of(&w);
    assert_eq!(beast.level, "famil_below");
    assert!(said(&w).contains(&format!("{} comes with you.", data.name)));
}

#[test]
fn a_witch_may_keep_a_familiar_and_a_companion_at_once() {
    let mut w = hall(3);
    run(&mut w, "ally:hound");
    let hound = content_id(&w, "hound");
    let id = (w.allies_of(w.state.player).into_iter())
        .find(|id| w.state.actors[id].creature == hound)
        .unwrap();
    w.state
        .actors
        .get_mut(&id)
        .unwrap()
        .rare_mut()
        .ally
        .as_mut()
        .unwrap()
        .source = AllySource::Companion(CompanionData {
        name: "Snel".into(),
        grade: 1,
        lift: 0,
        scent: None,
        quarry: None,
    });
    assert!(w.companion().is_some() && w.familiar().is_some());
    *w.perception = Perception::compute(&w.state, &w.content, &mut w.lights);
    let view = w.perception();
    assert_eq!(view.kept().count(), 2);
    assert!(view.companion().is_some() && view.familiar().is_some());
    // Both beside the player: tending asks which way.
    let familiar = w.familiar().unwrap();
    let me = w.state.player().pos;
    w.state.actors.get_mut(&familiar).unwrap().pos = me.step(crate::geom::Dir::S);
    w.state.actors.get_mut(&id).unwrap().pos = me.step(crate::geom::Dir::SE);
    *w.perception = Perception::compute(&w.state, &w.content, &mut w.lights);
    assert_eq!(w.perception().kept_beside().len(), 2);
}

#[test]
fn a_save_round_trip_keeps_the_familiar() {
    let mut w = kitted("human,female,witch", 3);
    run(&mut w, "wait*3 xp:1000 levelup:auto wait");
    let bytes = crate::save::encode(&w);
    let loaded = crate::save::decode(&bytes, BUILTIN.clone()).expect("loads");
    assert_eq!(loaded.state_hash(), w.state_hash());
    let (before, data) = familiar_of(&w);
    let (after, loaded_data) = familiar_of(&loaded);
    assert_eq!(before.id, after.id);
    assert_eq!(data, loaded_data);
}
