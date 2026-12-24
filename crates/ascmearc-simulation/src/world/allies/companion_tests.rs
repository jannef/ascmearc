//! The animal companion (`companion.rs`): the starting beast by race and
//! the rares, the name, the story's chapter, growth with the master's level, always coming
//! along (and the retinue), the nose through a closed door, the words, saves, and replays.

use super::*;
use crate::action::AttackKind;
use crate::character::CharacterSpec;
use crate::combat::Category;
use crate::content::{Content, Stance, Trait};
use crate::test_support::{
    CONTENT as BUILTIN, Rolled, Scene, english_of, first_of, keep, last, level_to,
    replays_and_saves, rig_blow, run, said, scene, snel, times_said, times_said_part,
};
use crate::world::{Order, stance_between};

fn spec(text: &str) -> CharacterSpec {
    text.parse().expect("a character")
}

/// A kitted run of `spec` on the Ascmearc's start, as New run makes one.
fn kitted(spec: &str, seed: u64) -> World {
    // A human's three creation picks (Versatile adds one), which no test here reads.
    let picks = vec!["keen_ears".into(), "lean".into(), "healthy".into()];
    let spec = self::spec(spec).with_talents(picks);
    World::start_run(
        BUILTIN.clone(),
        "ascmearc",
        Some(seed),
        Some(&spec),
        None,
        true,
    )
    .expect("world")
}

fn companion_of(w: &World) -> (&Actor, &CompanionData) {
    let id = w.companion().expect("a companion");
    let actor = &w.state.actors[&id];
    (actor, actor.companion().expect("companion data"))
}

// ---- the fixture: a lit hall with a door, a dark hall, and the floor below --------------------

const FACTIONS: &str = r##"
[[faction]]
id = "cp_kobolds"
name = "kobolds"
hostile = ["player"]

[[faction]]
id = "cp_wildlife"
name = "wildlife"
animal = true
"##;

/// A hound with a nose and a lynx without, both strong and sure; a kobold of one hit point that
/// never opens a door.
const CREATURES: &str = r##"
[[creature]]
id = "cp_kobold"
name = "kobold"
glyph = "k"
fg = "#c08040"
weight = 30000
faction = "cp_kobolds"
stats = { strength = 3, dexterity = 3, toughness = 3 }
base_hp = 1
level = 2
xp = 20
attack = { damage = "1d2", name = "claw", verb = "claws" }

[[creature]]
id = "cp_hound"
name = "hound"
glyph = "d"
fg = "#a0a0a0"
weight = 25000
faction = "cp_wildlife"
stats = { strength = 30, dexterity = 30 }
base_hp = 12
level = 1
xp = 15
speed = 1000
traits = ["tameable"]
nose = 6
attack = { damage = "1d4", name = "bite", verb = "bites" }

[[creature]]
id = "cp_lynx"
name = "lynx"
plural = "lynxes"
glyph = "f"
fg = "#c0a060"
weight = 20000
faction = "cp_wildlife"
stats = { strength = 30, dexterity = 30 }
base_hp = 12
level = 2
xp = 20
speed = 1000
traits = ["tameable"]
natural = { defence = 0, protection = 1, name = "scales", body = "bony" }
attack = { damage = "1d6", name = "claws", verb = "claws" }
"##;

/// A lit hall parted by a wall with a closed door in it, six cells east of where an ally is
/// made, a kobold just behind the door, stairs down at the far end.
const DOOR: &str = "
####################
#@.....+k..........#
#......#...........#
#......#..........>#
####################";

/// A lit hall with nothing in it but the stairs.
const EMPTY: &str = "
####################
#@.................#
#..................#
#.................>#
####################";

/// The hall on `map` (`+` a closed door, `>` the stairs down to the lit floor below); the player
/// strong and sure, with a hundred hit points.
fn fixture(map: &str) -> World {
    hall(map).world()
}

fn hall(map: &str) -> Scene {
    let below = scene("##########\n#<.......#\n#........#\n#........#\n##########");
    (scene(map).without_hunger())
        .without_noticing()
        .without_hearing_checks()
        .legend('+', "terrain = \"door_closed\"")
        .legend('k', "creature = \"cp_kobold\"")
        .legend('>', "terrain = \"stairs_down\", to = \"cp_below\"")
        .start("hp = 100")
        .start("stats = { strength = 30, dexterity = 30 }")
        .file("data/factions/zz_cp.toml", FACTIONS)
        .file("data/creatures/zz_cp.toml", CREATURES)
        .also(
            "cp_below",
            below.legend('<', "terrain = \"stairs_up\", to = \"scene\""),
        )
}

/// The player's ally of type `kind` is their companion Snel, as Tame makes one (the fixture has no
/// class that brings its own).
fn adopt(w: &mut World, kind: &str) -> ActorId {
    let id = first_of(w, kind);
    keep(w, id, AllySource::Companion(snel()));
    id
}

fn allies(w: &World) -> Vec<&Actor> {
    (w.state.actors.values())
        .filter(|a| a.master() == Some(w.state.player))
        .collect()
}

// ---- the draw ------------------------------------------------------------------------------

#[test]
fn every_races_list_holds_one_to_three_tameable_beasts_and_the_rares_are_tameable() {
    let content = &*BUILTIN;
    let rules = content.companions();
    assert!((rules.start.rare.iter()).all(|&b| content.creature(b).traits.has(Trait::Tameable)));
    for race in &content.races().list {
        let list = rules
            .start
            .list_of(&race.id)
            .expect("every shipped race has a list");
        assert!((1..=3).contains(&list.len()), "{}", race.id);
        assert!(
            list.iter()
                .all(|&b| content.creature(b).traits.has(Trait::Tameable)),
            "{}",
            race.id
        );
    }
}

/// For each race's ranger, the beast of the first run seed whose rare draw comes out `rare`
/// (below the rare odds or not), with the race's list and the rares.
fn drawn(rare: bool) -> Vec<(String, CreatureId, Vec<CreatureId>, Vec<CreatureId>)> {
    let content = &*BUILTIN;
    let rules = content.companions();
    let odds = rules.start.rare_per_mille;
    (content.races().list.iter())
        .map(|race| {
            let spec = spec(&format!("{},ranger", race.id));
            let seed = crate::test_support::rig_seed(&format!("companion/{spec}"), |r| {
                (r.below(1000) < odds) == rare
            });
            let beast = super::draw(content, seed, &spec).expect("a beast");
            let list = rules.start.list_of(&race.id).expect("a list").to_vec();
            (race.id.clone(), beast, list, rules.start.rare.clone())
        })
        .collect()
}

#[test]
fn a_draw_under_the_rare_odds_is_one_of_the_rares() {
    for (race, beast, _, rares) in drawn(true) {
        assert!(rares.contains(&beast), "{race}");
    }
}

#[test]
fn a_draw_over_the_rare_odds_is_one_of_the_races_list() {
    for (race, beast, list, _) in drawn(false) {
        assert!(list.contains(&beast), "{race}");
    }
}

// ---- the start -----------------------------------------------------------------------------

#[test]
fn a_ranger_begins_with_a_named_beast_and_its_story() {
    let content = &*BUILTIN;
    let w = kitted("human,ranger", 7);
    let (beast, data) = companion_of(&w);
    let kind = content.creature(beast.creature);
    assert!(
        content.companions().names.contains(&data.name),
        "{}",
        data.name
    );
    assert_eq!(
        data.grade,
        kind.level.max(1),
        "its master's level, never below its own"
    );
    assert_eq!(beast.hp, beast.max_hp(), "whole");
    let ally = beast.rare().ally.as_ref().expect("an ally");
    assert!(ally.until.is_none(), "for good");
    assert_eq!(beast.faction(content), w.state.player().faction(content));
    let line = format!("{}, your {}, pads at your heel.", data.name, kind.name);
    assert_eq!(times_said(&w, &line), 1, "{:?}", said(&w));
    // The story's chapter, with the beast's own line (made before the story is told).
    let story = &w.state.character.as_ref().unwrap().story;
    let told = (story.iter())
        .find(|t| t.chapter == "companion")
        .expect("told");
    let chapter = (content.view("ascmearc").chapter("companion")).unwrap();
    let line = chapter.line(&told.line).expect("a line of the chapter");
    assert!(
        line.only && line.when.companion == [beast.creature],
        "{}",
        told.line
    );
    let view = w.perception();
    let story = view.story();
    assert!(
        story
            .iter()
            .any(|p| english_of(content, p).contains(&line.text)),
        "shown"
    );
}

#[test]
fn a_warrior_begins_with_neither_beast_nor_its_story() {
    let w = kitted("human,warrior", 7);
    assert!(w.companion().is_none() && w.perception().companion().is_none());
    let story = &w.state.character.as_ref().unwrap().story;
    assert!(story.iter().all(|t| t.chapter != "companion"));
    assert_eq!(times_said_part(&w, "pads at your heel"), 0);
}

#[test]
fn one_raised_above_the_grade_it_gets_keeps_no_hit_points_past_its_maximum() {
    let mut w = fixture(EMPTY);
    run(&mut w, "ally:cp_hound");
    let id = first_of(&w, "cp_hound");
    let content = w.content.clone();
    let hound = w.state.actors.get_mut(&id).expect("it");
    hound.keep_pace(&content, 20);
    let raised = hound.max_hp();
    w.adopt(id).expect("a name");
    let hound = &w.state.actors[&id];
    assert!(hound.max_hp() < raised);
    assert_eq!(hound.hp, hound.max_hp());
}

#[test]
fn the_dumps_tell_the_companion() {
    let companion = crate::dump::parse_layers("companion").unwrap();
    let mut w = fixture(EMPTY);
    assert!(crate::dump::ascii(&w, &companion).contains("no companion"));
    assert!(crate::dump::json(&w, &[], false)["companion"].is_null());
    run(&mut w, "ally:cp_hound");
    let hound = adopt(&mut w, "cp_hound");
    run(&mut w, "wait");
    let text = crate::dump::ascii(&w, &companion);
    assert!(text.contains("Snel, a hound (grade 1)"), "{text}");
    assert!(text.contains(": unhurt, order follow"), "{text}");
    let actors = crate::dump::parse_layers("actors").unwrap();
    let text = crate::dump::ascii(&w, &actors);
    assert!(
        text.contains("(companion; follow; named Snel, grade 1)"),
        "{text}"
    );
    let json = crate::dump::json(&w, &[], false);
    assert_eq!(json["companion"]["name"], "Snel");
    assert_eq!(json["companion"]["creature"], "cp_hound");
    let at = serde_json::to_value(w.state.actors[&hound].pos).unwrap();
    assert_eq!(json["companion"]["pos"], at);
    assert_eq!(json["allies"][0]["source"], "companion");
    // What the player sees of it is marked theirs.
    let view = w.perception();
    let seen = (view.actors().iter())
        .find(|a| a.companion)
        .expect("in view");
    assert!(seen.id == hound && seen.ally);
    assert_eq!(view.companion().map(|(_, d)| d.name.as_str()), Some("Snel"));
}

#[test]
fn the_scenarios_rangers_have_their_beasts_and_a_restored_run_makes_none() {
    // Maren in the forest glade: her beast stands beside her.
    let w = World::new(BUILTIN.clone(), "forest", None).expect("forest");
    let (beast, _) = companion_of(&w);
    assert!(!beast.in_retinue());
    assert!(beast.pos.chebyshev(w.state.player().pos) <= 2);
    // Osric on the overworld: his rides in the retinue, never drawn.
    let w = World::new(BUILTIN.clone(), "world", None).expect("world");
    let (beast, _) = companion_of(&w);
    assert!(beast.in_retinue());
    assert_eq!(w.perception().allies_with(), 1);
    assert!(
        w.perception()
            .actors()
            .iter()
            .all(|a| a.id == w.state.player)
    );
    let layers = crate::dump::parse_layers("companion").unwrap();
    assert!(crate::dump::ascii(&w, &layers).contains(": with you"));
    // Restored, the run keeps the one it has and makes no second.
    let again = World::from_state(BUILTIN.clone(), w.state().clone()).expect("restored");
    assert_eq!(again.allies_of(again.state.player).len(), 1);
    assert_eq!(again.state_hash(), w.state_hash());
    // Tamsin the thief has none.
    let w = World::new(BUILTIN.clone(), "showcase", None).expect("showcase");
    assert!(w.companion().is_none());
}

// ---- growth --------------------------------------------------------------------------------

#[test]
fn a_kept_beast_grows_with_its_masters_level() {
    for source in [AllySource::Companion(snel()), AllySource::Familiar(snel())] {
        let mut w = fixture(EMPTY);
        run(&mut w, "ally:cp_hound");
        let hound = first_of(&w, "cp_hound");
        keep(&mut w, hound, source);
        level_to(&mut w, 4);
        let beast = &w.state.actors[&hound];
        assert_eq!(beast.kept().expect("kept").grade, 4);
        assert!(beast.max_hp() > beast.hp_base);
        assert_eq!(beast.hp, beast.max_hp(), "whole at its new hit points");
        assert_eq!(times_said(&w, "Snel grows stronger."), 1);
    }
}

#[test]
fn a_beasts_grade_above_its_type_makes_it_stronger() {
    // Every rate apart. The point of a score moves no modifier, but Toughness' is a hit point.
    let growth = "[growth]\ngrade_percent = 100\nhp_per_level = 3\nto_hit_every = 4\n\
                  damage_bonus_every = 6\ndamage_dice_every = 12\ndefence_every = 5\n\
                  stat_every = 12\n";
    let rates = |file: &str| {
        let (start, rest) = file.split_once("[growth]").expect("the growth");
        let names = rest.find("\n[").map_or("", |at| &rest[at..]);
        format!("{start}{growth}{names}")
    };
    let mut w = hall(EMPTY).rewrite("companions", rates).world();
    run(&mut w, "ally:cp_hound");
    let hound = adopt(&mut w, "cp_hound");
    let content = w.content().clone();
    let at_grade = |w: &mut World, grade: u8| {
        w.edit_actor(hound).unwrap().kept().unwrap().grade = grade;
        let beast = &w.state.actors[&hound];
        let blow = beast.melee(&content);
        let dice = i32::try_from(blow.damage.groups()[0].count()).unwrap();
        let score = |stat| i32::from(beast.effective_stats().score(stat));
        [
            beast.max_hp(),
            blow.to_hit,
            blow.bonus,
            dice,
            w.defence_of(hound).bonus(Category::Natural),
            score(Stat::Strength),
            score(Stat::Dexterity),
            score(Stat::Toughness),
            score(Stat::Willpower),
        ]
    };
    let young = at_grade(&mut w, 1);
    let grown = at_grade(&mut w, 13);
    let gained: Vec<i32> = grown.iter().zip(young).map(|(g, y)| g - y).collect();
    assert_eq!(gained, [36 + 1, 3, 2, 1, 2, 1, 1, 1, 0]);
}

#[test]
fn a_beasts_body_protects_it_at_its_grade_once_that_is_more_than_its_own() {
    // The hound has no natural armour: a hide. The lynx' is bony.
    for (kind, body, own) in [
        ("cp_hound", BodyKind::Hide, 0),
        ("cp_lynx", BodyKind::Bony, 1),
    ] {
        let mut w = fixture(EMPTY);
        run(&mut w, &format!("ally:{kind}"));
        let beast = adopt(&mut w, kind);
        assert_eq!(w.protection_of(beast).against(None), own, "{kind}");
        w.edit_actor(beast).unwrap().kept().unwrap().grade = 60;
        let grown = w.content().tuning().body.protection(body, 60);
        assert!(grown > own, "{kind}");
        assert_eq!(w.protection_of(beast).against(None), grown, "{kind}");
    }
    let body = BUILTIN.tuning().body;
    let [hide, bony] = [BodyKind::Hide, BodyKind::Bony].map(|kind| body.protection(kind, 60));
    assert_ne!(hide, bony);
}

#[test]
fn a_grown_companion_one_hit_point_short_is_not_whole() {
    let mut w = kitted("human,ranger", 7);
    let id = w.companion().expect("a companion");
    let own = BUILTIN.creature(w.state.actors[&id].creature).level;
    let mut edit = w.edit_actor(id).expect("the companion");
    edit.companion().expect("companion data").grade = own + 10;
    drop(edit);
    let beast = w.state.actors.get_mut(&id).unwrap();
    beast.hp = beast.max_hp() - 1;
    beast.mana = beast.max_mana();
    assert!(!w.state.actors[&id].is_whole());
}

#[test]
fn a_bodys_protection_at_a_grade() {
    let mut rule = BUILTIN.tuning().body;
    (rule.hide.from, rule.hide.every, rule.hide.plus) = (10, 8, 1);
    // Below `from` the count rounds down, not toward 0: a `plus` is not given for free.
    for (grade, protection) in [(1, 0), (9, 0), (10, 1), (17, 1), (18, 2)] {
        assert_eq!(
            rule.protection(BodyKind::Hide, grade),
            protection,
            "{grade}"
        );
        assert_eq!(rule.protection(BodyKind::None, grade), 0);
    }
}

// ---- following -----------------------------------------------------------------------------

/// A companion (Snel the hound) and a lynx summoned, both holding at the west end, the player
/// put on the stairs at the east end and gone down: the world and Snel.
fn gone_down_from_afar() -> (World, ActorId) {
    let mut w = fixture(EMPTY);
    run(&mut w, "ally:cp_hound ally:cp_lynx order:stay");
    let snel = adopt(&mut w, "cp_hound");
    run(&mut w, "goto:18,3");
    let me = w.state.player().pos;
    assert!(allies(&w).iter().all(|a| a.pos.chebyshev(me) > 3));
    run(&mut w, "descend");
    assert_eq!(w.state.current_level, "cp_below");
    (w, snel)
}

#[test]
fn a_companion_comes_along_from_anywhere() {
    let (w, snel) = gone_down_from_afar();
    let beast = &w.state.actors[&snel];
    assert_eq!(beast.level, "cp_below");
    assert!(beast.pos.chebyshev(w.state.player().pos) <= 2);
    assert_eq!(beast.rare().ally.as_ref().unwrap().order, Order::Follow);
    assert!(said(&w).contains(&"Snel comes with you.".to_string()));
    assert_eq!(w.companion(), Some(snel), "always at hand");
}

#[test]
fn a_summon_far_off_is_left_behind() {
    let (w, snel) = gone_down_from_afar();
    let lynx = (allies(&w).into_iter())
        .find(|a| a.id != snel)
        .expect("the lynx");
    assert_eq!(lynx.level, "scene", "a summon far off stays");
    assert!(said(&w).contains(&"Your lynx is left behind.".to_string()));
}

/// The Hall's cell on the overworld.
fn the_hall(w: &World) -> Pos {
    (w.state.current().stairs())
        .find(|s| s.to.as_deref() == Some("hub"))
        .expect("the Hall")
        .pos
}

/// The scenario's ranger and their companion, put on the Hall's cell on the overworld and gone
/// in: the world, the companion's id and name.
fn into_the_hall() -> (World, ActorId, String) {
    let mut w = World::new(BUILTIN.clone(), "world", None).expect("world");
    let (beast, data) = companion_of(&w);
    let (id, name) = (beast.id, data.name.clone());
    assert!(beast.in_retinue());
    let hall = the_hall(&w);
    run(&mut w, &format!("goto:{},{} descend", hall.x, hall.y));
    assert_eq!(w.state.current_level, "hub");
    (w, id, name)
}

#[test]
fn the_retinue_carries_the_companion_into_a_level() {
    let (w, id, _) = into_the_hall();
    let beast = &w.state.actors[&id];
    assert!(!beast.in_retinue() && beast.level == "hub");
    assert!(beast.pos.chebyshev(w.state.player().pos) <= 2);
}

#[test]
fn the_companion_is_said_to_follow_in() {
    let (w, _, name) = into_the_hall();
    assert!(
        said(&w).contains(&format!("{name} follows you in.")),
        "{:?}",
        said(&w)
    );
}

#[test]
fn back_out_the_companion_joins_the_retinue_again() {
    let (mut w, id, _) = into_the_hall();
    run(&mut w, "ascend");
    assert!(w.state.actors[&id].in_retinue());
}

#[test]
fn a_companion_keeps_through_a_save_and_a_replay() {
    let road = World::new(BUILTIN.clone(), "world", None).expect("world");
    let hall = the_hall(&road);
    let road_and_back = format!("goto:{},{} descend ascend", hall.x, hall.y);
    let grown = "wait*3 xp:1000 levelup:auto wait";
    for (world, actions) in [
        (road, road_and_back.as_str()),
        (kitted("human,ranger", 3), grown),
    ] {
        let (w, loaded) = replays_and_saves(world, actions);
        assert_eq!(companion_of(&loaded).1, companion_of(&w).1);
    }
}

// ---- the nose ------------------------------------------------------------------------------

/// A hostile of the player's, as `ally_decides`'s own predicate asks.
fn hostile(s: &WorldState, c: &Content, _: &Actor, a: &Actor) -> bool {
    stance_between(s, c, s.player(), a) == Stance::Hostile
}

#[test]
fn the_nose_finds_a_hostile_through_a_closed_door_that_the_eyes_do_not() {
    let mut w = fixture(DOOR);
    run(&mut w, "ally:cp_hound ally:cp_lynx");
    let kobold = first_of(&w, "cp_kobold");
    let kobold = (kobold, w.state.actors[&kobold].pos);
    let hound = adopt(&mut w, "cp_hound");
    let lynx = (allies(&w).into_iter()).find(|a| a.id != hound).unwrap().id;
    // The door stops every eye; the hound's nose reaches six cells, the lynx has none.
    assert_eq!(w.look_for(hound, &hostile), None);
    assert_eq!(w.smelled(hound, &hostile), Some(kobold));
    assert_eq!(w.smelled(lynx, &hostile), None);
    // It takes what it smells for its target and growls, once (the door it cannot open keeps it
    // from the kobold: it waits for the ranger to open it); the lynx heels and waits.
    run(&mut w, "wait*3");
    assert_eq!(
        w.state.actors[&hound].companion().unwrap().scent,
        Some(kobold.0)
    );
    let growls = (said(&w).iter())
        .filter(|m| *m == "Snel growls at the dark.")
        .count();
    assert_eq!(growls, 1, "{:?}", said(&w));
    assert!(w.state.actors[&lynx].pos.chebyshev(w.state.player().pos) <= 2);
}

#[test]
fn a_hostile_beyond_the_nose_is_not_smelled() {
    // The kobold ten cells from where the hound stands: farther than its nose reaches.
    const FAR: &str = "
####################
#@.....+....k......#
#......#...........#
#......#..........>#
####################";
    let mut w = fixture(FAR);
    run(&mut w, "ally:cp_hound");
    let hound = allies(&w)[0].id;
    assert_eq!(w.smelled(hound, &hostile), None);
    run(&mut w, "wait*3");
    assert!(allies(&w)[0].pos.chebyshev(w.state.player().pos) <= 2);
    assert!(said(&w).iter().all(|m| !m.contains("growls")));
}

// ---- the words -----------------------------------------------------------------------------

#[test]
fn the_words_say_the_companions_name() {
    let mut w = fixture(DOOR);
    run(&mut w, "ally:cp_hound ally:cp_lynx");
    adopt(&mut w, "cp_hound");
    for (order, line) in [
        ("order:follow", "Snel and your lynx come to heel."),
        ("order:stay", "Snel and your lynx hold."),
        ("order:hunt:3,2", "You set Snel and your lynx on that spot."),
    ] {
        run(&mut w, order);
        assert_eq!(last(&w), line);
    }
}

#[test]
fn a_companion_fights_in_its_own_name() {
    let mut w = fixture(DOOR);
    run(&mut w, "ally:cp_hound");
    let hound = adopt(&mut w, "cp_hound");
    let kobold = first_of(&w, "cp_kobold");
    rig_blow(&mut w, (hound, kobold), Rolled::Hit);
    let profile = w.state.actors[&hound].melee(w.content());
    w.state.actors.get_mut(&kobold).expect("there").pos = Pos::new(3, 1);
    *w.perception = w.computed_perception();
    let mut events = Vec::new();
    w.attack_with(hound, kobold, AttackKind::Melee, profile, &mut events);
    w.perceive(&mut events);
    assert_eq!(
        times_said_part(&w, "Snel bites the kobold"),
        1,
        "{:?}",
        said(&w)
    );
}

// ---- saves ---------------------------------------------------------------------------------

/// `called_phrase` says what `called` says: a shopkeeper or a named person by name, a servant as
/// the player's, anyone else by its type, so a line that names someone reads as it did.
#[test]
fn the_called_phrase_reads_as_called() {
    let w = crate::test_support::world("ceaptun");
    let content = w.content().clone();
    let mut named = 0;
    for actor in (w.state.actors.values()).filter(|a| a.id != w.state.player) {
        let phrase = w.called_phrase(actor);
        named += usize::from(phrase.proper);
        assert_eq!(content.english_of(&phrase, "the"), w.called(actor));
    }
    assert!(named > 0, "someone in town is named");
}
