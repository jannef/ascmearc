//! Throwing one's voice (#235): where it may go, what it costs, who hears it,
//! and who goes to look.

use crate::content::ContentFiles;
use crate::noise::SoundKind;
use crate::test_support::last_text as last_message;
use crate::world::*;

const TERRAIN: &str = r##"
[[terrain]]
id = "floor"
name = "floor"
glyph = "."
fg = "#808080"

[[terrain]]
id = "wall"
form = "wall"
name = "wall"
glyph = "#"
fg = "#a0a0a0"
walkable = false
transparent = false
"##;

const FACTIONS: &str = r##"
[[faction]]
id = "player"
name = "you"

[[faction]]
id = "vermin"
name = "vermin"
hostile = ["player"]

[[faction]]
id = "wildlife"
name = "wildlife"
"##;

const CREATURES: &str = r##"
[[creature]]
id = "player"
name = "you"
glyph = "@"
fg = "#ffffff"
weight = 1000
ears = 1

[[creature]]
id = "rat"
name = "giant rat"
glyph = "r"
fg = "#806040"
weight = 1000
base_hp = 500
faction = "vermin"
ears = 3

[[creature]]
id = "deer"
name = "deer"
glyph = "d"
fg = "#c09060"
weight = 1000
base_hp = 500
faction = "wildlife"
ears = 3
"##;

const LEGEND: &str = r##"
[legend]
"." = "floor"
"#" = "wall"
"@" = { terrain = "floor", spawn = "player" }
"r" = { terrain = "floor", creature = "rat" }
"d" = { terrain = "floor", creature = "deer" }
"##;

/// The player in a room, a rat and a deer in the passage below it, round a corner from the
/// room's way out at (7, 2): they hear what is said near it, but do not see it. No vision file:
/// every eye needs no light, so sight is line of sight.
const MAP: &str = "############\n#.@........#\n#######.####\n#...r....d.#\n############\n";

const RAT: ActorId = ActorId(1);
const DEER: ActorId = ActorId(2);

fn world() -> World {
    let mut files = ContentFiles::default();
    files.replace_table("terrain", TERRAIN);
    files.replace_table("factions", FACTIONS);
    files.insert("data/creatures.toml", CREATURES);
    files.insert("data/legend.toml", LEGEND);
    files.insert(
        "levels/room.toml",
        &format!("name = \"Room\"\nmap = '''\n{MAP}'''\n"),
    );
    files.insert(
        "scenarios/room.toml",
        "name = \"R\"\nstart_level = \"room\"\nhp = 500\n",
    );
    // Bluff, whose use it is (#3132), the player trained in it.
    files.insert(
        "data/skills/bluff.toml",
        include_str!("../../../../../assets/data/skills/bluff.toml"),
    );
    let content = Arc::new(Content::load(&files).expect("fixture content is valid"));
    let mut w = World::new(content, "room", None).expect("world");
    let bluff = w.content().skill_id("bluff").expect("bluff");
    let trained = crate::skills::Trained {
        value: 10,
        marks: 0,
    };
    w.edit_player().skills = [(bluff, trained)].into_iter().collect();
    w
}

#[test]
fn a_thrown_voice_draws_creatures_with_enemies_to_look() {
    let mut w = world();
    assert_eq!(w.state().actors[&RAT].pos, Pos::new(4, 3));
    let at = Pos::new(7, 1);
    let outcome = w.apply(&Action::ThrowVoice(at));
    assert!(outcome.took_turn);
    assert_eq!(outcome.elapsed, Duration::seconds(6), "a normal action");
    assert_eq!(outcome.events, [Event::VoiceThrown { at }]);
    assert_eq!(last_message(&w), "You throw your voice.");
    // The rat heard it round the corner, did not see where, and set off to look.
    let mind = w.state().actors[&RAT].mind;
    assert_eq!(mind.noise, Some(at));
    assert_eq!(mind.post, Some(Pos::new(4, 3)));
    assert_eq!(w.state().actors[&RAT].pos, Pos::new(5, 3), "it set off");
    // The deer heard it too, and does not care.
    assert!(w.state().actors[&DEER].mind.is_calm());
    assert_eq!(w.state().actors[&DEER].pos, Pos::new(9, 3));
    // The player made it: they do not hear their own voice.
    assert!(w.perception().sounds().is_empty());
    assert!(!w.messages().iter().any(|m| m.text.contains("You hear")));
}

#[test]
fn the_voice_is_heard_where_it_sounds_not_where_the_player_stands() {
    // Thrown to the far end of the room, it is too far from the way out to carry round the
    // corner; the player's own cell is farther still.
    let mut w = world();
    w.apply(&Action::ThrowVoice(Pos::new(3, 1)));
    assert!(w.state().actors[&RAT].mind.is_calm());
    assert_eq!(w.state().actors[&RAT].pos, Pos::new(4, 3));
    let plain = crate::noise::plain_noise(
        w.content(),
        w.state().current(),
        w.state().player(),
        crate::burden::Burden::Unburdened,
        crate::noise::Act::ThrowVoice(Pos::new(3, 1)),
    )
    .expect("a voice");
    assert_eq!(plain.kind, SoundKind::Voice);
    assert_eq!(plain.at, Pos::new(3, 1));
    assert_eq!(plain.loudness, crate::noise::VOICE_NOISE);
}

#[test]
fn the_voice_goes_only_to_a_place_the_player_sees_within_reach() {
    let mut w = world();
    let cases = [
        (Pos::new(2, 1), "You cannot throw your voice at yourself."),
        (Pos::new(9, 1), "That is out of range."),
        (
            Pos::new(5, 3),
            "You can throw your voice only to a place you see.",
        ),
        (
            Pos::new(2, 0),
            "You can throw your voice only to a place you see.",
        ),
    ];
    for (at, said) in cases {
        let outcome = w.apply(&Action::ThrowVoice(at));
        assert!(!outcome.took_turn, "{at:?}");
        assert!(outcome.events.is_empty(), "{at:?}");
        assert_eq!(last_message(&w), said, "{at:?}");
        assert_eq!(w.turn(), 0);
    }
    assert!(w.state().actors[&RAT].mind.is_calm(), "nothing was heard");
    assert_eq!(Pos::new(2, 1).dist2(Pos::new(8, 1)), 36);
    assert!(
        36 <= crate::fov::radius2(w.content().tuning().throw_voice.range),
        "six cells away is within reach"
    );
}

// Bluff's use (the bard design §2, #3132): whoever is trained in Bluff throws their voice.

/// A `class` of the showcase (`class_active_tests::world`), Bluff set to `value` (trained) or
/// untrained.
fn trained(class: &str, value: Option<u16>) -> World {
    let mut w = crate::world::classes::class_active_tests::world(class);
    let bluff = w.content().skill_id("bluff").expect("bluff");
    let mut edit = w.edit_player();
    let skills = &mut edit.skills;
    let mut all: Vec<_> = skills.iter().filter(|(s, _)| *s != bluff).collect();
    if let Some(value) = value {
        all.push((
            bluff,
            crate::skills::Trained {
                value: u8::try_from(value).unwrap_or(u8::MAX),
                marks: 0,
            },
        ));
    }
    *skills = all.into_iter().collect();
    drop(edit);
    w
}

/// A cell near the player that they see and that is not solid: one a voice may go to.
fn seen_near(w: &World) -> Pos {
    let me = w.player_pos();
    (-3..=3)
        .flat_map(|dx| (-3..=3).map(move |dy| Pos::new(me.x + dx, me.y + dy)))
        .find(|&p| {
            p != me
                && !w.state().current().is_opaque(w.content(), p)
                && w.perception.sees_actors_at(p)
        })
        .expect("a cell the player sees")
}

#[test]
fn a_thief_trained_in_bluff_can_throw_its_voice() {
    let mut w = trained("thief", Some(10));
    let at = seen_near(&w);
    let outcome = w.apply(&Action::ThrowVoice(at));
    assert!(outcome.took_turn, "{}", last_message(&w));
    assert_eq!(last_message(&w), "You throw your voice.");
}

#[test]
fn one_untrained_in_bluff_cannot_throw_its_voice() {
    let mut w = trained("thief", None);
    let at = seen_near(&w);
    let outcome = w.apply(&Action::ThrowVoice(at));
    assert!(!outcome.took_turn);
    assert_eq!(last_message(&w), "You do not know how to throw your voice.");
}

#[test]
fn a_thrown_voice_is_a_use_of_bluff() {
    let mut w = trained("thief", Some(10));
    crate::test_support::plain_marks(&mut w);
    let at = seen_near(&w);
    let bluff = w.content().skill_id("bluff").expect("bluff");
    // Every chance of 10 % or more comes up: Bluff's mark among them.
    crate::test_support::rig_training(
        &mut w,
        |w| {
            w.apply(&Action::ThrowVoice(at));
        },
        |d| d < 10,
    );
    w.apply(&Action::ThrowVoice(at));
    let marks = w.state().player().skills.get(bluff).map(|t| t.marks);
    assert_eq!(marks, Some(1), "a mark of Bluff");
}
