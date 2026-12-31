//! The event map with the content (docs/design/audio.md §5.2): the shipped rules, the selectors
//! that name the content and their refusals, and the clash of two rules found only then (two
//! creature tags one creature carries).

use super::files::{heard, load, tags};
use crate::game::GameContent;
use crate::test_support::{CONTENT, GAME};
use ascmearc_sfx::files::{Happening, Key, Sounds, Trigger};
use ascmearc_simulation::content::{ContentError, ContentFiles, ModStamp};
use ascmearc_simulation::noise::{SoundKind, Volume};
use std::path::Path;

/// The sounds `happening` plays by the shipped map.
fn shipped(happening: &Happening) -> Vec<String> {
    let entries = GAME.1.map().plays(happening);
    entries.iter().map(|e| e.sound.clone()).collect()
}

/// The built-in sounds with their map replaced by `map`.
fn with_map(map: &str) -> Result<Sounds, ContentError> {
    let mut files: ContentFiles = ascmearc_assets::files();
    files.insert("data/sounds/map.toml", map);
    load(&files, &CONTENT).map(|(sounds, _)| sounds)
}

#[test]
fn selectors_of_the_content_are_resolved_and_a_tag_is_every_creature_that_carries_it() {
    let content = &*CONTENT;
    let sounds = with_map(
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
    let map = sounds.map();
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
fn a_creature_selector_asks_what_the_actor_shows() {
    // A `creature = "breathing"` rule answers a seen actor by its type's traits (`SeenActor::is`).
    let content = &*CONTENT;
    let sounds = with_map(
        r#"
[[on]]
event = "step"
creature = "breathing"
sound = "step"
"#,
    )
    .expect("the map loads");
    let world = ascmearc_simulation::World::new(CONTENT.clone(), "arena", None).expect("the arena");
    let map = sounds.map();
    let view = world.perception();
    let breathes = (view.actors().iter())
        .find(|a| content.kind_is(a.creature, "breathing"))
        .copied()
        .expect("someone in the arena breathes");
    let step =
        |actor| Happening::new(Trigger::Step).id(Key::Creature, Some(tags(map, content, &actor)));
    assert_eq!(map.plays(&step(breathes))[0].sound, "step");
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
        (
            rule("event = \"heard\"\nkind = \"purr\""),
            "rule 1: `kind`: no sound heard is `purr`",
        ),
        (
            rule("event = \"heard\"\nvolume = \"deafening\""),
            "rule 1: `volume`: no volume is `deafening`",
        ),
        (
            rule("event = \"heard\"\nwho = \"player\""),
            "rule 1: `who` is no selector of `heard`: its selectors are kind, volume",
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
    assert_eq!(with_map(&apart).expect("loads").map().rules().len(), 3);
}

#[test]
fn the_shipped_map_answers_what_is_heard_by_its_kind_at_every_volume() {
    for volume in Volume::ALL {
        assert_eq!(
            shipped(&heard(SoundKind::Footsteps, volume)),
            ["step"],
            "{volume:?}"
        );
        assert_eq!(shipped(&heard(SoundKind::DoorOpened, volume)), ["door"]);
        assert_eq!(shipped(&heard(SoundKind::DoorClosed, volume)), ["door"]);
        assert_eq!(shipped(&heard(SoundKind::Fighting, volume)), ["hit"]);
        assert_eq!(
            shipped(&heard(SoundKind::Thunder, volume)),
            ["thunder_roll"]
        );
        assert!(shipped(&heard(SoundKind::Howl, volume)).is_empty());
    }
    // A heard happening that says no kind matches no rule.
    assert!(shipped(&Happening::new(Trigger::Heard)).is_empty());
}

#[test]
fn the_shipped_sounds_and_looks_name_nothing_of_the_test_world() {
    // A release holds none (docs/dev/campaign.md), and a name it lacks would stop its start.
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let files = ContentFiles::from_dir(&assets, false).expect("read assets/");
    let content = GameContent::load(&files).expect("a release's sounds and looks load");
    assert!(content.0.campaign("showcase").is_none());
}

#[test]
fn a_heard_selector_is_a_sound_kind_or_a_volume() {
    // `ALL` holds every kind: one left out could not be named.
    for (place, kind) in SoundKind::ALL.iter().enumerate() {
        assert_eq!(*kind as usize, place);
    }
    assert_eq!(SoundKind::ALL.len(), SoundKind::Clang as usize + 1);
    // The director reads a happening's volume back by its number (`world.rs`'s `place`).
    for (place, volume) in Volume::ALL.iter().enumerate() {
        assert_eq!(*volume as usize, place);
    }
    let sounds = with_map(
        r#"
[[on]]
event = "heard"
kind = "bell"
volume = ["clear", "loud"]
sound = "door"
"#,
    )
    .expect("loads");
    let plays = |volume| sounds.map().plays(&heard(SoundKind::Bell, volume)).len();
    let all = (
        plays(Volume::Faint),
        plays(Volume::Clear),
        plays(Volume::Loud),
    );
    assert_eq!(all, (0, 1, 1));
}

#[test]
fn a_mods_fault_stops_the_game_with_the_mods_file_named() {
    let score = include_str!("../../../../assets/music/fixture.abc");
    let giddy = "[reel]\nstatuses = [\"giddy\"]\npixels = [1, 1]\nseconds = 3\nease = 1\n";
    let lawn = "[[placement]]\nkind = \"breath\"\nterrain = [\"lawn\"]\n";
    let score = score.replacen("C,4 |", "C,4 C, |", 1);
    // A piece no score has, on a floor, in a region, and on a level.
    let (floors, map) = (
        "campaigns/showcase/data/dungeons/showcase.toml",
        "campaigns/showcase/levels/overworld.toml",
    );
    let whole = GAME
        .1
        .music
        .all()
        .iter()
        .find(|p| p.id.starts_with("star_boys_greeting+"));
    let troupes = &whole.expect("the troupe's piece").id;
    let reel = |path: &str, after: &str| {
        let files = ascmearc_assets::files();
        let text = files.under(path)[0].1;
        assert!(text.contains(after), "{path}");
        text.replacen(
            after,
            &format!("{after}music = {{ pieces = [\"reel\"] }}\n"),
            1,
        )
    };
    let bard = "campaigns/showcase/data/creatures/bard.toml";
    let singer = |cue: &str| {
        let named = format!("{{ {cue} = {{ pieces = [\"reel\"] }} }}");
        reel(bard, "grades = false\n").replace("{ pieces = [\"reel\"] }", &named)
    };
    let endless = reel(floors, "from = 3\n").replace("[\"reel\"]", "[], silence = 9");
    let no_reel = "`music` names the piece `reel`, and there is no music/reel.abc";
    for (path, text, says) in [
        (
            "data/sounds/map.toml",
            "[[on]]\nevent = \"dance\"\n",
            "TOML parse error at line 2",
        ),
        (
            "data/sounds/map.toml",
            "[[on]]\nevent = \"step\"\nterrain = \"lava_lake\"\nsound = \"step\"\n",
            "no terrain is `lava_lake`",
        ),
        (
            "data/sounds/interface.toml",
            "[[sound]]\nid = 3\n",
            "TOML parse error at line 1",
        ),
        // A bar with a beat too many, on the score's line 17.
        ("music/fixture.abc", &score, ": 17:"),
        (floors, &reel(floors, "from = 3\n"), no_reel),
        (map, &reel(map, "name = \"Greenmarch\"\n"), no_reel),
        (map, &reel(map, "kind = \"overworld\"\n"), no_reel),
        (
            floors,
            &reel(floors, "from = 3\n").replace("reel", "star_boys_star"),
            "`star_boys_star`, which is a troupe's",
        ),
        (
            floors,
            &reel(floors, "from = 3\n").replace("reel", troupes),
            "`star_boys_greeting+star_boys_herod",
        ),
        (floors, &endless, "a `silence` and no `repeats`"),
        (bard, &singer("when_engaged"), no_reel),
        (
            bard,
            &singer("when_defeated"),
            "it has `repeats` and no `silence`",
        ),
        (
            "data/looks/pace.toml",
            "still = 20\nframe = 3\n",
            "at line 2",
        ),
        ("data/looks/sway.toml", giddy, "at line 2"),
        ("data/looks/sway.toml", giddy, "unknown status `giddy`"),
        ("data/looks/swaying.toml", "", "no loader reads this file"),
        ("data/looks/particles/zz.toml", lawn, "at line 3"),
        (
            "data/looks/particles/zz.toml",
            lawn,
            "unknown terrain `lawn`",
        ),
        (
            "data/looks/anim.toml",
            "[terrain]\nponds = { kind = \"wave\" }\n",
            "unknown terrain `ponds`",
        ),
        (
            "data/looks/effects.toml",
            "effect = []\n",
            "effect `blaze` has no look",
        ),
    ] {
        let mut files = ascmearc_assets::files();
        let stamp = ModStamp {
            id: "loud".into(),
            version: "1".into(),
        };
        files.overlay(stamp, [(path, text)]);
        let Err(error) = GameContent::load(&files) else {
            panic!("{path} is refused");
        };
        assert!(error.contains(&format!("mods/loud/{path}: ")), "{error}");
        assert!(error.contains(says), "{error}");
    }
}

#[test]
fn a_cue_for_a_creature_that_does_not_perform_warns() {
    // No creature of the content's (a world without the organist's campaign), or one that makes
    // no music. The game logs it and `cargo xtask music --check` fails on it.
    assert!(GAME.2.warnings().is_empty(), "{:?}", GAME.2.warnings());
    let cues = include_str!("../../../../assets/music/cues.toml");
    for creature in ["bagpiper", "rat"] {
        let mut files = ascmearc_assets::files();
        let cues = cues.replacen("\"organist\"", &format!("\"{creature}\""), 1);
        files.insert("music/cues.toml", &cues);
        let music = GameContent::load(&files).expect("loads").2;
        let warnings = music.warnings();
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        assert!(warnings[0].starts_with(&format!("music/cues.toml: `{creature}`")));
    }
}
