//! Alignment (#254) in play: starting bands, each deed that moves the score
//! (kills by stance and alignment, shopkeepers, theft, paying, eating kin, quests), diminishing,
//! band crossings said as notes, what reads it (cold greetings, quest offers, a good keeper's
//! prices, abilities that ask for an alignment), saves, and replays.

use crate::action::{Meal, parse_actions};
use crate::alignment::{Alignment, Band, Score};
use crate::content::{ClassActive, ContentFiles, Sign};
use crate::object::Stack;
use crate::replay::Replay;
use crate::test_support::{Rolled, builtin, last_text as last, rig_blow, run};
use crate::world::*;

const TERRAIN: &str = r##"
[[terrain]]
id = "floor"
name = "floor"
glyph = "."
fg = "#808080"

[[terrain]]
id = "wall"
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
id = "folk"
name = "folk"

[[faction]]
id = "wild"
name = "wild beasts"

[[faction]]
id = "foes"
name = "foes"
hostile = ["player"]
"##;

// Everyone but the player is frail (one hit point), so a kick or two kills.
const CREATURES: &str = r##"
[[creature]]
id = "player"
name = "you"
glyph = "@"
fg = "#ffffff"
weight = 70000

[[creature]]
id = "priest"
name = "priest"
glyph = "@"
fg = "#ffffc0"
faction = "folk"
alignment = "good"
weight = 60000
stats = { toughness = 1, dexterity = 1 }

[[creature]]
id = "warlock"
name = "warlock"
glyph = "@"
fg = "#c040c0"
faction = "folk"
alignment = "evil"
weight = 60000
stats = { toughness = 1, dexterity = 1 }

[[creature]]
id = "deer"
name = "deer"
plural = "deer"
glyph = "d"
fg = "#a07040"
faction = "wild"
weight = 50000
stats = { toughness = 1, dexterity = 1 }

[[creature]]
id = "imp"
name = "imp"
glyph = "i"
fg = "#e04040"
faction = "foes"
alignment = "evil"
weight = 5000
stats = { toughness = 1, dexterity = 1, strength = 1 }

[[creature]]
id = "wolf"
name = "wolf"
glyph = "C"
fg = "#909090"
faction = "foes"
weight = 30000
stats = { toughness = 1, dexterity = 1, strength = 1 }

[[creature]]
id = "knight"
name = "knight"
glyph = "K"
fg = "#c0c0ff"
faction = "foes"
alignment = "good"
weight = 80000
stats = { toughness = 1, dexterity = 1, strength = 1 }
"##;

const MATERIALS: &str = r##"
[[material]]
id = "plant"
name = "plant"
"##;

const OBJECTS: &str = r##"
[[object]]
id = "apple"
name = "apple"
glyph = "%"
fg = "#d84838"
class = "food"
materials = ["plant"]
weight = 150
value = 0
stackable = true
"##;

const DIALOGUE: &str = r##"
[[dialogue]]
creature = "priest"
greet = "Bless you, child."
greet_evil = ["Begone, foul one.", "I will pray for you. From afar."]
lines = ["Peace be with you."]

[[dialogue]]
creature = "warlock"
greet = "Well met, friend."
greet_good = ["Your light offends me."]
lines = ["Heh."]
"##;

const QUESTS: &str = r##"
[[quest]]
id = "alms"
name = "Alms"
giver = "priest"
type = "bring"
target = "apple"
alignment = 40
offer = "An apple for the poor?"
accept = "Bless you."
reminder = "The apple?"
done = "The poor thank you."

[[quest]]
id = "chore"
name = "A chore"
giver = "priest"
type = "bring"
target = "apple"
offer = "An apple for my own table?"
accept = "Good."
reminder = "My apple?"
done = "Crunchy."

[[quest]]
id = "blessing"
name = "A blessing"
giver = "priest"
type = "bring"
target = "apple"
requires_alignment = { min = "kind" }
offer = "You have a kind heart. An apple for the altar?"
accept = "Good."
reminder = "The altar waits."
done = "Blessed be."

[[quest]]
id = "dark"
name = "A dark errand"
giver = "warlock"
type = "bring"
target = "apple"
alignment = -60
requires_alignment = { max = "callous" }
offer = "A poisoned apple, for the priest. Bring me one to poison."
accept = "Heh."
reminder = "The apple."
done = "Heh heh."
"##;

const LEGEND: &str = r##"
[legend]
"." = "floor"
"#" = "wall"
"@" = { terrain = "floor", spawn = "player" }
"P" = { terrain = "floor", creature = "priest" }
"V" = { terrain = "floor", creature = "warlock" }
"d" = { terrain = "floor", creature = "deer" }
"i" = { terrain = "floor", creature = "imp" }
"C" = { terrain = "floor", creature = "wolf" }
"K" = { terrain = "floor", creature = "knight" }
"k" = { terrain = "floor", creature = "imp", faction = "folk" }
"g" = { terrain = "floor", creature = "imp", alignment = "good" }
"##;

/// Fixture content with the built-in alignment rules, the yard on `map`.
fn files_with(map: &str) -> ContentFiles {
    let mut files = ContentFiles::default();
    files.insert(
        "data/item_classes.toml",
        crate::content::BUILTIN_ITEM_CLASSES,
    );
    for (path, text) in [
        ("data/terrain.toml", TERRAIN),
        ("data/factions.toml", FACTIONS),
        ("data/creatures.toml", CREATURES),
        ("data/materials.toml", MATERIALS),
        ("data/objects.toml", OBJECTS),
        ("data/dialogue.toml", DIALOGUE),
        ("data/quests.toml", QUESTS),
        ("data/legend.toml", LEGEND),
        (
            "data/alignment.toml",
            include_str!("../../../../../assets/data/alignment.toml"),
        ),
        (
            "data/vision.toml",
            "[[vision]]\nid = \"normal\"\nname = \"Normal\"\nthreshold = 40\n",
        ),
    ] {
        files.insert(path, text);
    }
    files.insert(
        "levels/yard.toml",
        &format!("name = \"The Yard\"\nambient = [255, 255, 255, 0]\nmap = '''\n{map}'''\n"),
    );
    files.insert(
        "scenarios/yard.toml",
        "name = \"Yard\"\nstart_level = \"yard\"\nhp = 30\n\
         stats = { strength = 30, dexterity = 30 }\ncarry = [\"apple*5\"]\n",
    );
    files
}

fn yard(map: &str) -> World {
    let content = Content::load(&files_with(map)).expect("test content is valid");
    World::new(Arc::new(content), "yard", None).expect("world")
}

fn score(w: &World) -> i32 {
    w.state
        .player()
        .rare()
        .alignment
        .expect("the player has a score")
        .value()
}

fn set_score(w: &mut World, value: i32) {
    let player = w.state.player;
    w.state
        .actors
        .get_mut(&player)
        .expect("player")
        .rare_mut()
        .alignment = Some(Score::new(value));
}

/// What the player's birth animal added to their starting score.
fn nudge(w: &World) -> i32 {
    let sign = (w.character().and_then(|c| c.sign.as_ref())).expect("a sign");
    w.content()
        .horoscope()
        .expect("a horoscope")
        .alignment(sign)
}

fn band(w: &World) -> Band {
    w.perception().own_alignment().expect("alignment rules")
}

fn said(w: &World, text: &str) -> bool {
    w.messages().iter().any(|m| m.text.contains(text))
}

/// Kicks whoever stands in `dir` (one hit point), the kick rigged to hit: they die of it.
fn kick_to_death(w: &mut World, dir: Dir) {
    let at = w.player_pos().step(dir);
    let target = w.state.actor_at("yard", at).expect("someone there").id;
    rig_blow(w, (w.state.player, target), Rolled::Hit);
    w.apply(&Action::Kick(dir));
    assert!(
        w.state.actor_at("yard", at).is_none(),
        "nobody died at {at}"
    );
}

/// The score after the player kicks to death whoever stands west of them on `map`.
fn after_killing(map: &str) -> i32 {
    let mut w = yard(map);
    kick_to_death(&mut w, Dir::W);
    score(&w)
}

/// The score after the player, at `from`, kicks to death whoever stands west of them on `map`.
fn after_killing_from(map: &str, from: i32) -> i32 {
    let mut w = yard(map);
    set_score(&mut w, from);
    kick_to_death(&mut w, Dir::W);
    score(&w)
}

#[test]
fn characters_start_in_their_race_class_and_sign_band() {
    let content = builtin();
    let rules = content.alignment().expect("alignment rules");
    let start = |spec: &str| {
        let spec: CharacterSpec = spec.parse().expect("spec");
        let w =
            World::with_character(content.clone(), "showcase", None, Some(&spec)).expect("world");
        (score(&w) - nudge(&w), score(&w), band(&w))
    };
    // The race's and the class's parts; a race leans a little, never alone out of Neutral.
    for (spec, theirs) in [
        ("human,male,paladin", 550),
        ("human,female,thief", -200),
        ("human,other,witch", -200),
        ("dwarf,female,warrior", 0),
        ("elf,female,wizard", 50),
        ("half_orc,male,paladin", 500),
        ("halfling,male,thief", -150),
    ] {
        let (before_the_stars, score, band) = start(spec);
        assert_eq!(before_the_stars, theirs, "{spec}");
        assert_eq!(band, rules.band(Score::new(score)), "{spec}");
    }
    // The showcase's human paladin is Basilisk-born: the stars take them down, still Good.
    assert_eq!(start("human,male,paladin"), (550, 450, Band::Good));
    // The summary's start says the same, before the run.
    let spec: CharacterSpec = "human,male,paladin".parse().unwrap();
    let showcase = content.scenario("showcase").expect("showcase");
    let s = spec.start(&content, 1, showcase.start).expect("start");
    let w = World::with_character(content.clone(), "showcase", Some(1), Some(&spec)).expect("w");
    assert_eq!(s.alignment, Score::new(score(&w)));
}

#[test]
fn a_paladin_of_a_race_not_evil_starts_good_under_any_star() {
    // The paladin's holy powers are held by the good (`side = "good"`: a score of 1 or more):
    // no birth animal starts a paladin outside them, whatever their race, unless the race itself
    // starts on the evil side.
    let content = builtin();
    let rules = content.alignment().expect("alignment rules");
    let paladin = content.class("paladin").expect("paladin").alignment;
    let horoscope = content.horoscope().expect("a horoscope");
    let worst = horoscope.animals.iter().map(|a| a.alignment).min();
    let worst = worst.expect("animals");
    for active in [ClassActive::LayOnHands, ClassActive::Smite] {
        let def = content.class_active(active).expect("a paladin's power");
        assert_eq!(def.side, Some(Alignment::Good), "{active:?}");
    }
    for race in &content.races().list {
        if rules.band(Score::new(race.alignment)) < Band::Neutral {
            continue;
        }
        let start = race.alignment + paladin + worst;
        assert!(start >= 1, "{} paladin starts at {start}", race.id);
    }
}

#[test]
fn the_element_nudges_nothing() {
    let content = builtin();
    let horoscope = content.horoscope().expect("a horoscope");
    assert!(horoscope.elements.iter().all(|e| e.alignment == 0));
    // The same animal under another element: the same nudge.
    let wood = Sign {
        animal: "unicorn".into(),
        element: "wood".into(),
    };
    let water = Sign {
        element: "water".into(),
        ..wood.clone()
    };
    assert_eq!(horoscope.alignment(&wood), 100);
    assert_eq!(horoscope.alignment(&water), 100);
}

#[test]
fn a_start_is_the_race_and_class_part_and_the_birth_animals_nudge() {
    // A human warrior's own part is 0; a paladin's 550.
    let content = builtin();
    let horoscope = content.horoscope().expect("a horoscope");
    let today = content.scenario("showcase").expect("showcase").start;
    for (spec, theirs) in [("human,male,warrior", 0), ("human,female,paladin", 550)] {
        let spec: CharacterSpec = spec.parse().unwrap();
        let s = spec.start(&content, 7, today).expect("start");
        let sign = s.character.sign.clone().expect("a sign");
        let nudge = horoscope.alignment(&sign);
        assert_eq!(s.alignment, Score::new(theirs + nudge), "{spec} {sign:?}");
    }
}

#[test]
fn a_score_stays_on_the_scale() {
    // A Unicorn-born at the far good end stays there.
    assert_eq!(Score::new(1000 + 100), Score::new(1000));
}

#[test]
fn a_run_without_a_character_starts_neutral_and_dumps_say_the_band_only() {
    let w = yard("#####\n#@..#\n#####\n");
    assert_eq!((score(&w), band(&w)), (0, Band::Neutral));
    let rows = crate::dump::layer_rows(&w, crate::dump::Layer::Stats);
    assert!(rows.iter().any(|r| r == "Alignment Neutral"), "{rows:?}");
    let json = crate::dump::json(&w, &[], false);
    assert_eq!(json["alignment"], "neutral");
    // The dev layer has the number and every creature's nature.
    let actors = crate::dump::layer_rows(&w, crate::dump::Layer::Actors).join("\n");
    assert!(actors.contains("; alignment 0 (neutral)"), "{actors}");
    // Without the rules, nobody has a score and nothing is shown.
    let mut files = files_with("#####\n#@..#\n#####\n");
    files.remove("data/alignment.toml");
    let content = Arc::new(Content::load(&files).expect("content"));
    let w = World::new(content, "yard", None).expect("world");
    assert_eq!(w.state.player().rare().alignment, None);
    assert_eq!(w.perception().own_alignment(), None);
    let rows = crate::dump::layer_rows(&w, crate::dump::Layer::Stats);
    assert!(!rows.iter().any(|r| r.starts_with("Alignment")), "{rows:?}");
}

#[test]
fn killing_a_good_priest_who_talks_is_the_worst() {
    assert_eq!(after_killing("#####\n#P@.#\n#####\n"), -150);
}

#[test]
fn killing_a_peaceful_evil_creature_is_evil_still() {
    // An imp the level made folk.
    let w = yard("#####\n#k@.#\n#####\n");
    assert_eq!(w.stance(w.player_id(), ActorId(1)), Stance::Neutral);
    assert_eq!(after_killing("#####\n#k@.#\n#####\n"), -100);
}

#[test]
fn killing_a_peaceful_neutral_person_is_evil() {
    let mut w = yard("#####\n#V@.#\n#####\n");
    let warlock = ActorId(1);
    w.state
        .actors
        .get_mut(&warlock)
        .unwrap()
        .rare_mut()
        .alignment_override = Some(Alignment::Neutral);
    kick_to_death(&mut w, Dir::W);
    assert_eq!(score(&w), -100);
}

#[test]
fn killing_a_peaceful_person_in_a_beasts_form_is_no_hunt() {
    // In a beast's form (Sheep's, here a deer's), the warlock is still a person who talks:
    // killing them is no beast's hunt.
    let mut files = files_with("#####\n#V@.#\n#####\n");
    files.insert(
        "data/status/790-deer_shaped.toml",
        "[[status]]\nid = \"deer_shaped\"\nname = \"Deer-shaped\"\nmax = 1\neases = 60\n\
         form = \"deer\"\n",
    );
    let content = Content::load(&files).expect("test content is valid");
    let mut w = World::new(Arc::new(content), "yard", None).expect("world");
    let warlock = ActorId(1);
    w.state
        .actors
        .get_mut(&warlock)
        .unwrap()
        .rare_mut()
        .alignment_override = Some(Alignment::Neutral);
    let shaped = w.content().status_id("deer_shaped").expect("the form");
    w.afflict(warlock, shaped, 1, None, &mut Vec::new());
    assert!(
        w.state.actors[&warlock].rare().underneath.is_some(),
        "in the form"
    );
    kick_to_death(&mut w, Dir::W);
    assert_eq!(score(&w), -100);
}

#[test]
fn a_beast_may_be_hunted() {
    // A deer: neutral, no words.
    assert_eq!(after_killing("#####\n#d@.#\n#####\n"), 0);
}

#[test]
fn killing_hostile_evil_is_a_little_good() {
    assert_eq!(after_killing("#####\n#i@.#\n#####\n"), 10);
}

#[test]
fn killing_a_hostile_neutral_beast_is_nothing() {
    assert_eq!(after_killing("#####\n#C@.#\n#####\n"), 0);
}

#[test]
fn killing_a_hostile_good_knight_is_nothing() {
    assert_eq!(after_killing("#####\n#K@.#\n#####\n"), 0);
}

#[test]
fn killing_an_imp_a_level_made_good_is_no_good_deed() {
    let w = yard("#####\n#g@.#\n#####\n");
    assert_eq!(
        w.state.actors[&ActorId(1)].nature(w.content()),
        Alignment::Good
    );
    assert_eq!(after_killing("#####\n#g@.#\n#####\n"), 0);
}

#[test]
fn a_deed_with_the_lean_halfway_along_is_worth_half() {
    assert_eq!(
        after_killing_from("#####\n#i@.#\n#####\n", 500),
        505,
        "half of 10 halfway to good"
    );
}

#[test]
fn a_deed_against_the_lean_is_worth_it_all() {
    assert_eq!(after_killing_from("#####\n#P@.#\n#####\n", 500), 350);
}

#[test]
fn an_evil_deed_halfway_to_evil_is_worth_half() {
    assert_eq!(
        after_killing_from("#####\n#P@.#\n#####\n", -500),
        -575,
        "half of -150 halfway to evil"
    );
}

/// A Kind player (155) who kills the priest: down into Neutral.
fn cooled() -> World {
    let mut w = yard("#####\n#P@.#\n#####\n");
    set_score(&mut w, 155);
    assert_eq!(band(&w), Band::Kind);
    kick_to_death(&mut w, Dir::W);
    w
}

#[test]
fn crossing_into_a_band_is_said() {
    let w = cooled();
    assert_eq!(band(&w), Band::Neutral);
    assert_eq!(last(&w), "You feel your kindness cool.");
}

#[test]
fn a_crossing_is_said_after_the_deeds_own_messages() {
    let w = cooled();
    let all: Vec<String> = w.messages().iter().map(|m| m.text.clone()).collect();
    let kill = all.iter().position(|m| m == "The priest dies.");
    let note = all.iter().position(|m| m == "You feel your kindness cool.");
    assert!(kill.is_some() && kill < note, "{all:?}");
}

#[test]
fn a_crossing_is_a_note_not_something_said() {
    // A rest would go on: the note counts for nothing said, so a deed crossing one band (Kind to
    // Neutral) says as much as one crossing another (Good to Kind).
    let mut w = yard("#####\n#P@.#\n#####\n");
    set_score(&mut w, 155);
    let before = w.said;
    kick_to_death(&mut w, Dir::W);
    let kicks = w.said - before;
    let mut quiet = yard("#####\n#P@.#\n#####\n");
    set_score(&mut quiet, 400);
    let before = quiet.said;
    kick_to_death(&mut quiet, Dir::W);
    assert_eq!(band(&quiet), Band::Kind, "400 - 150");
    assert_eq!(last(&quiet), "You feel your righteousness waver.");
    assert_eq!(quiet.said - before, kicks, "the same messages but the note");
}

#[test]
fn a_small_move_within_a_band_is_silent() {
    let mut w = yard("#####\n#i@.#\n#####\n");
    kick_to_death(&mut w, Dir::W);
    assert!(!said(&w, "You feel"), "{}", last(&w));
}

#[test]
fn good_folk_greet_the_evil_coldly_and_evil_folk_the_good() {
    let mut w = yard("#####\n#P@V#\n#####\n");
    run(&mut w, "chat:W");
    assert_eq!(last(&w), "The priest says: \"Bless you, child.\"");
    set_score(&mut w, -500);
    assert_eq!(band(&w), Band::Evil);
    run(&mut w, "chat:W");
    assert!(last(&w).starts_with("The priest says: \""));
    let cold = ["Begone, foul one.", "I will pray for you. From afar."];
    assert!(cold.iter().any(|c| last(&w).contains(c)), "{}", last(&w));
    // Callous is not evil enough to be scorned.
    set_score(&mut w, -300);
    run(&mut w, "chat:W chat:W");
    assert_eq!(last(&w), "The priest says: \"Peace be with you.\"");
    // The warlock is cold to the good, from the first word.
    set_score(&mut w, 450);
    run(&mut w, "chat:E");
    assert_eq!(last(&w), "The warlock says: \"Your light offends me.\"");
    set_score(&mut w, 0);
    run(&mut w, "chat:E");
    assert_eq!(last(&w), "The warlock says: \"Heh.\"");
}

/// The quest topics the creature in `dir` offers now.
fn quest_topics(w: &World, dir: Dir) -> Vec<String> {
    let at = w.player_pos().step(dir);
    let id = w.state.actor_at("yard", at).expect("someone there").id;
    (w.topics(id).into_iter())
        .map(|t| t.id)
        .filter(|t| t.starts_with("quest-"))
        .collect()
}

#[test]
fn quests_ask_for_an_alignment_and_the_good_offer_theirs_to_the_evil_too() {
    let mut w = yard("#####\n#P@V#\n#####\n");
    // Neutral: the priest's alms and chore, not the blessing (Kind or better); the warlock's dark
    // errand wants Callous or worse.
    assert_eq!(quest_topics(&w, Dir::W), ["quest-alms", "quest-chore"]);
    assert!(quest_topics(&w, Dir::E).is_empty());
    set_score(&mut w, 200);
    assert_eq!(
        quest_topics(&w, Dir::W),
        ["quest-alms", "quest-chore", "quest-blessing"]
    );
    // Evil: the priest scorns them but offers his alms all the same (#692); only the blessing's
    // `requires_alignment` still shuts it.
    set_score(&mut w, -500);
    assert_eq!(quest_topics(&w, Dir::W), ["quest-alms", "quest-chore"]);
    assert_eq!(quest_topics(&w, Dir::E), ["quest-dark"]);
    // Asking about a quest not offered is refused.
    run(&mut w, "ask:W:quest-blessing");
    assert_eq!(last(&w), "The priest knows nothing about that.");
}

#[test]
fn an_evil_character_does_a_good_givers_quest_and_is_still_greeted_coldly() {
    let mut w = yard("#####\n#P@V#\n#####\n");
    set_score(&mut w, -500);
    run(&mut w, "chat:W");
    let cold = ["Begone, foul one.", "I will pray for you. From afar."];
    assert!(cold.iter().any(|c| last(&w).contains(c)), "{}", last(&w));
    run(&mut w, "ask:W:quest-alms ask:W:quest-alms");
    assert!(said(&w, "Quest complete: Alms."));
    // Toward good, in full: the score leaned the other way.
    assert_eq!(score(&w), -500 + 40);
    // Scorned still: the cold greeting stays.
    run(&mut w, "chat:W");
    assert!(cold.iter().any(|c| last(&w).contains(c)), "{}", last(&w));
}

#[test]
fn a_quest_moves_the_score_as_it_is_completed() {
    let mut w = yard("#####\n#P@V#\n#####\n");
    run(&mut w, "ask:W:quest-alms");
    assert_eq!(score(&w), 0, "nothing until it is done");
    run(&mut w, "ask:W:quest-alms");
    assert!(said(&w, "Quest complete: Alms."));
    assert_eq!(score(&w), 40);
    // A dark errand, the other way (from Callous, where the warlock offers it).
    set_score(&mut w, -200);
    run(&mut w, "ask:E:quest-dark ask:E:quest-dark");
    assert!(said(&w, "Quest complete: A dark errand."));
    assert_eq!(score(&w), -200 - 60 * 800 / 1000);
    // Accepted, a quest is done whatever the player became meanwhile.
    let mut w = yard("#####\n#P@V#\n#####\n");
    run(&mut w, "ask:W:quest-alms");
    set_score(&mut w, -800);
    run(&mut w, "ask:W:quest-alms");
    assert!(said(&w, "Quest complete: Alms."));
}

/// The courtyard's gold and scroll picked up where they lie, then put inside Grimbold's General
/// Store, by its door.
const INTO_SHOP: &str = "goto:42,10 pickup goto:44,8 pickup:b goto:54,14";

fn in_shop() -> World {
    let mut w = World::new(builtin(), "courtyard", None).expect("courtyard");
    run(&mut w, INTO_SHOP);
    assert_eq!(w.player_pos(), Pos::new(54, 14), "in the shop");
    // A human druid's 0, before the stars (the courtyard's sign nudges it to -100).
    set_score(&mut w, 0);
    w
}

/// In the shop, the dagger at 56,13 picked up.
fn holding_the_dagger() -> World {
    let mut w = in_shop();
    run(&mut w, "goto:56,13 pickup");
    w
}

#[test]
fn paying_is_a_little_good() {
    let mut w = holding_the_dagger();
    run(&mut w, "pay");
    assert!(said(&w, "You pay Grimbold"));
    assert_eq!(score(&w), 5);
}

#[test]
fn paying_nothing_is_no_deed() {
    let mut w = holding_the_dagger();
    run(&mut w, "pay pay");
    assert_eq!(score(&w), 5);
}

#[test]
fn walking_off_with_a_dagger_is_theft() {
    // Through a hole in the wall beside the player.
    let mut w = holding_the_dagger();
    run(&mut w, "goto:62,14");
    let hole = Pos::new(63, 14);
    let floor = w.content().terrain_id("plank_floor").expect("plank floor");
    w.set_terrain(hole, floor);
    run(&mut w, "move:E");
    assert!(said(&w, "\"Stop, thief!\""));
    assert_eq!(score(&w), -100);
}

#[test]
fn attacking_a_keeper_who_trades_with_you_is_evil() {
    let mut w = holding_the_dagger();
    run(&mut w, "pay throw:d:54,13");
    assert!(said(&w, "\"You will pay for that!\""));
    assert_eq!(score(&w), 5 - 100);
}

#[test]
fn attacking_an_outraged_keeper_again_is_no_further_deed() {
    let mut w = holding_the_dagger();
    run(&mut w, "pay throw:d:54,13");
    let keeper = w.state.current().shops[0].keeper;
    w.provoke(keeper);
    assert_eq!(score(&w), 5 - 100);
}

/// What the good keeper asks for the dagger at 56,13 as look mode shows it, of a player at
/// alignment `score`.
fn dagger_price(score: i32) -> u32 {
    let mut w = in_shop();
    set_score(&mut w, score);
    let dagger = Stack::one(w.content().object_id("dagger").expect("dagger"));
    w.perception()
        .price_tag(Pos::new(56, 13), &dagger)
        .expect("for sale")
}

#[test]
fn a_good_keeper_charges_the_saintly_less_and_the_evil_more() {
    let (saintly, neutral, evil, wicked) = (
        dagger_price(900),
        dagger_price(0),
        dagger_price(-500),
        dagger_price(-900),
    );
    assert!(
        saintly < neutral && neutral < evil && evil < wicked,
        "{saintly} {neutral} {evil} {wicked}"
    );
}

#[test]
fn the_rules_ask_the_price_look_mode_shows() {
    let mut w = in_shop();
    set_score(&mut w, -900);
    let dagger = Stack::one(w.content().object_id("dagger").expect("dagger"));
    let at = Pos::new(56, 13);
    let shown = w.perception().price_tag(at, &dagger);
    assert_eq!(w.asking_price(at, &dagger), shown);
}

#[test]
fn a_kind_or_callous_score_changes_no_price() {
    let neutral = dagger_price(0);
    assert_eq!(dagger_price(200), neutral);
    assert_eq!(dagger_price(-200), neutral);
}

#[test]
fn eating_kin_is_evil() {
    let content = builtin();
    let eat = |spec: &str, creature: &str, files: Option<ContentFiles>| {
        let content = match files {
            Some(f) => Arc::new(Content::load(&f).expect("content")),
            None => content.clone(),
        };
        let spec: CharacterSpec = spec.parse().expect("spec");
        // The quarry, where nobody comes to interrupt the meal.
        let mut w =
            World::with_character(content.clone(), "quarry", None, Some(&spec)).expect("world");
        let corpse = (content.creature_id(creature))
            .and_then(|c| content.corpse_of(c))
            .expect("a corpse");
        let here = w.player_pos();
        let fresh = Stack::corpse(corpse, w.time());
        w.state.current_mut().set_pile(here, vec![fresh]);
        // Neutral, whatever the stars gave (a deed counts in full from 0).
        set_score(&mut w, 0);
        let before = score(&w);
        w.apply(&Action::Eat(Meal::Floor(0)));
        assert!(said(&w, "You eat the"), "{}", last(&w));
        score(&w) - before
    };
    // A gardener: a peaceful creature who talks, and a human: kin to anyone.
    assert_eq!(eat("dwarf,male,warrior", "gardener", None), -200);
    assert_eq!(eat("human,male,warrior", "gardener", None), -200);
    // A rat: no kin of anyone's.
    assert_eq!(eat("human,male,warrior", "rat", None), 0);
    // A hostile kobold of the player's own race would be kin by race alone.
    let mut files = ContentFiles::builtin();
    files.edit_table("creatures", |text| {
        text.replace("id = \"kobold\"\n", "id = \"kobold\"\nrace = \"human\"\n")
    });
    assert_eq!(
        eat("human,male,warrior", "kobold", Some(files.clone())),
        -200
    );
    assert_eq!(eat("elf,male,warrior", "kobold", Some(files)), 0);
}

/// The imp killed by a rigged kick, then a chat with the priest.
fn imp_killed() -> World {
    let mut w = yard("######\n#i@P.#\n######\n");
    let (player, imp) = (w.state.player, ActorId(1));
    rig_blow(&mut w, (player, imp), Rolled::Hit);
    run(&mut w, "kick:W chat:E");
    assert_eq!(score(&w), 10);
    w
}

#[test]
fn the_score_replays_exactly() {
    let mut w = yard("######\n#i@P.#\n######\n");
    let mut replay = Replay::new(&w);
    for action in parse_actions("kick:W*3 chat:E").expect("actions") {
        w.apply(&action);
        replay.push(&action, &w);
    }
    let verified = Replay::from_json(&replay.to_json())
        .expect("json")
        .run(w.content().clone())
        .expect("the replay verifies");
    assert_eq!(verified.state_hash(), w.state_hash());
}

#[test]
fn the_score_survives_a_save() {
    let w = imp_killed();
    let bytes = crate::save::encode(&w);
    let loaded = crate::save::decode(&bytes, w.content().clone()).expect("loads");
    assert_eq!(loaded.state(), w.state());
    assert_eq!(loaded.perception().own_alignment(), Some(Band::Neutral));
}

#[test]
fn a_score_off_the_scale_does_not_load() {
    let w = yard("#####\n#@..#\n#####\n");
    let mut json = serde_json::to_value(w.state()).expect("json");
    json["actors"]["0"]["alignment"] = serde_json::json!(1001);
    assert!(serde_json::from_value::<WorldState>(json).is_err());
}
