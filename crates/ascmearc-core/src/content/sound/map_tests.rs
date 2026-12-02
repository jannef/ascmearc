//! The event map's seen triggers (docs/design/audio.md §5.2, PR 7) and its heard one (PR 8):
//! the shipped rules, the selectors that name the content and their refusals once it is loaded,
//! and the clash of two rules found only then (two creature tags one creature carries).

use super::{Happening, Key, Trigger};
use crate::content::{Content, ContentError, ContentFiles};

/// The sounds `happening` plays by the shipped map.
fn shipped(happening: &Happening) -> Vec<String> {
    let content = crate::test_support::builtin();
    let entries = content.sounds().map().plays(happening);
    entries.iter().map(|e| e.sound.clone()).collect()
}

/// The built-in content with its map replaced by `map`, loaded.
fn with_map(map: &str) -> Result<Content, ContentError> {
    let mut files = ContentFiles::builtin();
    files.insert("data/sounds/map.toml", map);
    Content::load(&files)
}

#[test]
fn the_shipped_map_answers_the_seen_happenings_of_the_first_rules() {
    let content = crate::test_support::builtin();
    let effect = |id: &str| (content.effects().iter().position(|e| e.id == id)).map(|i| i as u32);
    let step = |who| Happening::new(Trigger::Step).word(Key::Who, who);
    assert_eq!(shipped(&step("other")), ["step"]);
    assert_eq!(shipped(&step("player")), ["step"]);
    let player = content.sounds().map().plays(&step("player"));
    assert_eq!(player[0].gain, -6.0, "the player's own steps are quieter");
    let door = |act| Happening::new(Trigger::Door).word(Key::DoorAct, act);
    assert_eq!(shipped(&door("open")), ["door"]);
    assert_eq!(shipped(&door("close")), ["door"]);
    assert!(shipped(&door("kick")).is_empty());
    let attack = |strike| {
        (Happening::new(Trigger::Attack).word(Key::Kind, "melee")).word(Key::Strike, strike)
    };
    assert_eq!(shipped(&attack("hit")), ["hit"]);
    assert_eq!(shipped(&attack("critical")), ["hit"]);
    assert_eq!(shipped(&attack("missed")), ["miss"]);
    assert!(shipped(&attack("soaked")).is_empty());
    // An intent alone (a spell's) says no strike: no strike rule answers it.
    assert!(shipped(&Happening::new(Trigger::Attack).word(Key::Kind, "spell")).is_empty());
    let spell = |id, phase| {
        (Happening::new(Trigger::Spell).id(Key::Effect, effect(id))).word(Key::Phase, phase)
    };
    for id in ["fireball", "blaze", "dragon_fire"] {
        assert_eq!(shipped(&spell(id, "impact")), ["fire"], "{id}");
        assert!(shipped(&spell(id, "cast")).is_empty(), "{id}");
    }
    for id in ["frost_ray", "frost_burst"] {
        assert_eq!(shipped(&spell(id, "impact")), ["frost"], "{id}");
    }
    assert_eq!(shipped(&spell("lightning_bolt", "impact")), ["lightning"]);
    assert!(shipped(&spell("spark", "impact")).is_empty());
    let map = content.sounds().map();
    let message = |id| Happening::new(Trigger::Message).id(Key::Id, map.message(id));
    assert_eq!(shipped(&message("items.pick_up")), ["pickup"]);
    // A line no rule names has no value, so nothing answers it.
    assert_eq!(map.message("items.nothing_to_pick_up"), None);
    assert!(shipped(&message("items.nothing_to_pick_up")).is_empty());
    assert_eq!(shipped(&Happening::new(Trigger::Level)), ["descend"]);
    for silent in [
        Trigger::Launch,
        Trigger::Fall,
        Trigger::Trap,
        Trigger::Death,
    ] {
        assert!(shipped(&Happening::new(silent)).is_empty(), "{silent:?}");
    }
    assert!(map.answers(Trigger::Step) && !map.answers(Trigger::Fall));
}

#[test]
fn selectors_of_the_content_are_resolved_and_a_tag_is_every_creature_that_carries_it() {
    let content = with_map(
        r#"
[[on]]
event = "step"
terrain = "floor"
creature = "skeleton"
sound = "step"

[[on]]
event = "status"
status = "bleeding"
began = true
sound = "hit"

[[on]]
event = "attack"
damage = ["fire", "cold"]
sound = "fire"

[[on]]
event = "trap"
trap = "arrow"
sound = "miss"
"#,
    )
    .expect("the map loads");
    let map = content.sounds().map();
    let floor = content.terrain_id("floor").map(|t| u32::from(t.0));
    // A happening's `creature` is the map's tags the actor shows: `skeleton`, the only one, is
    // the first bit.
    let happening =
        (Happening::new(Trigger::Step).id(Key::Terrain, floor)).id(Key::Creature, Some(1));
    assert_eq!(map.plays(&happening)[0].sound, "step");
    // Another terrain, or no tag of the map's shown: the rule does not answer.
    let other = happening.id(Key::Terrain, Some(floor.unwrap() + 1));
    assert!(map.plays(&other).is_empty());
    assert!(map.plays(&happening.id(Key::Creature, Some(0))).is_empty());
    let bleeding = content.status_id("bleeding").map(|s| u32::from(s.0));
    let status = Happening::new(Trigger::Status).id(Key::Status, bleeding);
    assert_eq!(map.plays(&status.word(Key::Began, "true"))[0].sound, "hit");
    assert!(map.plays(&status.word(Key::Began, "false")).is_empty());
    let cold = content.damage_type_id("cold").map(|d| u32::from(d.0));
    let attack = Happening::new(Trigger::Attack).id(Key::Damage, cold);
    assert_eq!(map.plays(&attack)[0].sound, "fire");
    let arrow = content.trap_id("arrow").map(|t| u32::from(t.0));
    assert_eq!(
        map.plays(&Happening::new(Trigger::Trap).id(Key::Trap, arrow))[0].sound,
        "miss"
    );
}

#[test]
fn a_creature_selector_asks_what_the_actor_shows_so_a_reflection_never_breathes() {
    // #2346: a reflection in a hall of mirrors looks like what it reflects but draws no breath
    // (`SeenActor::has_tag`); a `creature = "breathing"` rule must not answer it.
    let content = with_map(
        r#"
[[on]]
event = "step"
creature = "breathing"
sound = "step"
"#,
    )
    .expect("the map loads");
    let content = std::sync::Arc::new(content);
    let world = crate::World::new(content.clone(), "arena", None).expect("the arena");
    let map = content.sounds().map();
    let view = world.perception();
    let breathes = (view.actors().iter())
        .find(|a| content.has_tag(a.creature, "breathing"))
        .copied()
        .expect("someone in the arena breathes");
    let step = |actor| {
        Happening::new(Trigger::Step).id(Key::Creature, Some(map.creature(&content, &actor)))
    };
    assert_eq!(map.plays(&step(breathes))[0].sound, "step");
    let reflection = crate::perception::SeenActor {
        breathless: true,
        ..breathes
    };
    assert!(
        map.plays(&step(reflection)).is_empty(),
        "a reflection breathes not"
    );
}

#[test]
fn each_refusal_of_the_contents_names_is_the_map_files() {
    let rule = |body: &str| format!("[[on]]\n{body}\nsound = \"step\"\n");
    let cases = [
        (
            rule("event = \"step\"\nterrain = \"lava_lake\""),
            "rule 1: `terrain`: no terrain is `lava_lake`",
        ),
        (
            rule("event = \"death\"\ncreature = \"gnoll\""),
            "rule 1: `creature`: no creature has the tag `gnoll`",
        ),
        (
            rule("event = \"attack\"\ndamage = \"sonic\""),
            "rule 1: `damage`: no damage type is `sonic`",
        ),
        (
            rule("event = \"spell\"\neffect = \"meteor\""),
            "rule 1: `effect`: no effect of `data/effects.toml` is `meteor`",
        ),
        (
            rule("event = \"trap\"\ntrap = \"pit_of_spikes\""),
            "rule 1: `trap`: no trap is `pit_of_spikes`",
        ),
        (
            rule("event = \"status\"\nstatus = \"sleepy\""),
            "rule 1: `status`: no status is `sleepy`",
        ),
        (
            rule("event = \"message\"\nid = \"items.pick_upp\""),
            "rule 1: `id`: no message is `items.pick_upp`",
        ),
        (
            rule("event = \"attack\"\nstrike = \"graze\""),
            "rule 1: `strike` `graze` is not one of hit, critical, missed, soaked, resisted",
        ),
        (
            rule("event = \"step\"\neffect = \"fireball\""),
            "rule 1: `effect` is no selector of `step`: its selectors are who, terrain, creature",
        ),
        (
            rule("event = \"level\"\nwho = \"player\""),
            "rule 1: `who` is no selector of `level`: its selectors are none",
        ),
        (
            rule("event = \"status\"\nbegan = 3"),
            "data did not match any variant",
        ),
        // Two tags one creature carries: the rules clash once the tags are creatures.
        (
            rule("event = \"death\"\ncreature = \"undead\"")
                + &rule("event = \"death\"\ncreature = \"skeleton\""),
            "rules 1 and 2 answer the same happening with as many selectors",
        ),
    ];
    for (text, expected) in cases {
        let error = with_map(&text).expect_err("refused");
        assert_eq!(error.file, "data/sounds/map.toml", "{text}");
        assert!(
            error.message.contains(expected),
            "{text}: {}",
            error.message
        );
    }
    // Tags no creature carries both, and a rule more particular than another, are no clash.
    let apart = rule("event = \"death\"\ncreature = \"skeleton\"")
        + &rule("event = \"death\"\ncreature = \"troll\"")
        + &rule("event = \"death\"\ncreature = \"troll\"\nwho = \"other\"");
    assert_eq!(
        with_map(&apart)
            .expect("loads")
            .sounds()
            .map()
            .rules()
            .len(),
        3
    );
}

#[test]
fn the_shipped_map_answers_what_is_heard_by_its_kind_at_every_volume() {
    let heard = |kind: &str, volume: &str| {
        (Happening::new(Trigger::Heard).word(Key::Heard, kind)).word(Key::Volume, volume)
    };
    for volume in crate::noise::Volume::NAMES {
        assert_eq!(shipped(&heard("footsteps", volume)), ["step"], "{volume}");
        assert_eq!(shipped(&heard("door_opened", volume)), ["door"]);
        assert_eq!(shipped(&heard("door_closed", volume)), ["door"]);
        assert_eq!(shipped(&heard("fighting", volume)), ["hit"]);
        assert_eq!(shipped(&heard("thunder", volume)), ["thunder_roll"]);
        assert!(shipped(&heard("howl", volume)).is_empty());
    }
    // A heard happening that says no kind matches no rule.
    assert!(shipped(&Happening::new(Trigger::Heard)).is_empty());
}

#[test]
fn the_heard_selectors_are_every_sound_kind_and_volume() {
    use crate::noise::{SoundKind, Volume};
    // `ALL` holds every kind once, in the order declared, so the words are every kind's name.
    for (place, kind) in SoundKind::ALL.iter().enumerate() {
        assert_eq!(*kind as usize, place);
        assert_eq!(SoundKind::NAMES[place], kind.name());
    }
    assert_eq!(SoundKind::ALL.len(), SoundKind::Clang as usize + 1);
    assert_eq!(Key::Heard.words(), Some(&SoundKind::NAMES[..]));
    for (place, volume) in Volume::ALL.iter().enumerate() {
        assert_eq!(*volume as usize, place);
        assert_eq!(Volume::NAMES[place], volume.name());
    }
    let map = with_map(
        r#"
[[on]]
event = "heard"
kind = "bell"
volume = ["clear", "loud"]
sound = "door"
"#,
    )
    .expect("loads");
    let bell = |volume| {
        (Happening::new(Trigger::Heard).word(Key::Heard, "bell")).word(Key::Volume, volume)
    };
    let plays = |volume| map.sounds().map().plays(&bell(volume)).len();
    assert_eq!((plays("faint"), plays("clear"), plays("loud")), (0, 1, 1));
    // A kind or a volume no sound has is refused, naming the file and the words.
    let cases = [
        (
            "kind = \"purr\"",
            "rule 1: `kind` `purr` is not one of footsteps, door_opened",
        ),
        (
            "volume = \"deafening\"",
            "rule 1: `volume` `deafening` is not one of faint, clear, loud",
        ),
        (
            "who = \"player\"",
            "rule 1: `who` is no selector of `heard`: its selectors are kind, volume",
        ),
    ];
    for (selector, expected) in cases {
        let text = format!("[[on]]\nevent = \"heard\"\n{selector}\nsound = \"door\"\n");
        let error = with_map(&text).expect_err("refused");
        assert_eq!(error.file, "data/sounds/map.toml");
        assert!(error.message.starts_with(expected), "{}", error.message);
    }
}
