//! Alignment in play: starting bands, each deed that moves the score
//! (kills by stance and alignment, shopkeepers, theft, paying, eating kin, quests), diminishing,
//! band crossings said as notes, what reads it (cold greetings, quest offers, a good keeper's
//! prices, abilities that ask for an alignment), saves, and replays.

use super::alignment::{Deed, kill_deed, kill_worth};
use crate::action::Meal;
use crate::alignment::{Alignment, Band, Score};
use crate::content::{ByAlignment, ClassActive, Shifts};
use crate::object::Stack;
use crate::test_support::{
    Rolled, Scene, builtin, gives, last_text as last, object, replays_and_saves, rig_blow, run,
    said_in_order, scene, shop, times_said_part,
};
use crate::world::*;

const FACTIONS: &str = r##"
[[faction]]
id = "align_folk"
name = "folk"

[[faction]]
id = "align_wild"
name = "wild beasts"

[[faction]]
id = "align_foes"
name = "foes"
hostile = ["player"]
"##;

// Everyone but the player is frail (one hit point), so a kick or two kills.
const CREATURES: &str = r##"
[[creature]]
id = "align_priest"
name = "priest"
glyph = "@"
fg = "#ffffc0"
faction = "align_folk"
alignment = "good"
weight = 60000
stats = { toughness = 1, dexterity = 1 }

[[creature]]
id = "align_warlock"
name = "warlock"
glyph = "@"
fg = "#c040c0"
faction = "align_folk"
alignment = "evil"
weight = 60000
stats = { toughness = 1, dexterity = 1 }

[[creature]]
id = "align_deer"
name = "deer"
plural = "deer"
glyph = "d"
fg = "#a07040"
faction = "align_wild"
weight = 50000
stats = { toughness = 1, dexterity = 1 }

[[creature]]
id = "align_imp"
name = "imp"
glyph = "i"
fg = "#e04040"
faction = "align_foes"
alignment = "evil"
weight = 5000
stats = { toughness = 1, dexterity = 1, strength = 1 }
"##;

const DIALOGUE: &str = r##"
[[dialogue]]
creature = "align_priest"
greet = "Bless you, child."
greet_evil = ["Begone, foul one.", "I will pray for you. From afar."]
lines = ["Peace be with you."]

[[dialogue]]
creature = "align_warlock"
greet = "Well met, friend."
greet_good = ["Your light offends me."]
lines = ["Heh."]
"##;

const QUESTS: &str = r##"
[[quest]]
id = "alms"
name = "Alms"
giver = "align_priest"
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
giver = "align_priest"
type = "bring"
target = "apple"
offer = "An apple for my own table?"
accept = "Good."
reminder = "My apple?"
done = "Crunchy."

[[quest]]
id = "blessing"
name = "A blessing"
giver = "align_priest"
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
giver = "align_warlock"
type = "bring"
target = "apple"
alignment = -60
requires_alignment = { max = "callous" }
offer = "A poisoned apple, for the priest. Bring me one to poison."
accept = "Heh."
reminder = "The apple."
done = "Heh heh."
"##;

/// A lit yard of `map` (`P` a good priest, `V` an evil warlock, `i` an imp, all frail; `k` an
/// imp the level makes folk, `g` a good imp), the player strong, quick, and with five apples.
fn yard_of(map: &str) -> Scene {
    (scene(map.trim_end()).without_hunger())
        .start("hp = 30\nstats = { strength = 30, dexterity = 30 }\ncarry = [\"apple*5\"]")
        .legend('P', "creature = \"align_priest\"")
        .legend('V', "creature = \"align_warlock\"")
        .legend('i', "creature = \"align_imp\"")
        .legend('k', "creature = \"align_imp\", faction = \"align_folk\"")
        .legend('g', "creature = \"align_imp\", alignment = \"good\"")
        .file("data/factions/zz_align.toml", FACTIONS)
        .file("data/creatures/zz_align.toml", CREATURES)
        .file("data/dialogue/zz_align.toml", DIALOGUE)
        .file("data/quests/zz_align.toml", QUESTS)
}

fn yard(map: &str) -> World {
    yard_of(map).world()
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
    w.content().horoscope().alignment(sign)
}

fn band(w: &World) -> Band {
    w.perception().own_alignment()
}

fn said(w: &World, text: &str) -> bool {
    times_said_part(w, text) > 0
}

/// Kicks whoever stands in `dir` (one hit point), the kick rigged to hit: they die of it.
fn kick_to_death(w: &mut World, dir: Dir) {
    let at = w.player_pos().step(dir);
    let target = w.state.actor_at("scene", at).expect("someone there").id;
    rig_blow(w, (w.state.player, target), Rolled::Hit);
    w.apply(&Action::Kick(dir));
    assert!(
        w.state.actor_at("scene", at).is_none(),
        "nobody died at {at}"
    );
}

/// The score after the player kicks to death whoever stands west of them on `map`.
fn after_killing(map: &str) -> i32 {
    let mut w = yard(map);
    kick_to_death(&mut w, Dir::W);
    score(&w)
}

/// The race's and the class's alignment parts of `spec`, from their files.
fn parts(content: &Content, spec: &str) -> i32 {
    let spec: CharacterSpec = spec.parse().expect("spec");
    let race = content.race(&spec.race).expect("a race");
    let class = content.class(&spec.class).expect("a class");
    race.alignment + class.alignment
}

#[test]
fn characters_start_in_their_race_class_and_sign_band() {
    let content = builtin();
    let rules = content.alignment();
    let start = |spec: &str| {
        let spec: CharacterSpec = spec.parse().expect("spec");
        let w =
            World::with_character(content.clone(), "showcase", None, Some(&spec)).expect("world");
        (score(&w) - nudge(&w), score(&w), band(&w))
    };
    // The race's and the class's parts, then the stars; the band is the score's.
    for spec in [
        "human,paladin",
        "human,thief",
        "dwarf,warrior",
        "half_orc,paladin",
    ] {
        let (before_the_stars, score, band) = start(spec);
        assert_eq!(before_the_stars, parts(&content, spec), "{spec}");
        assert_eq!(band, rules.band(Score::new(score)), "{spec}");
    }
    // The summary's start says the same, before the run.
    let spec: CharacterSpec = "human,paladin".parse().unwrap();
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
    let rules = content.alignment();
    let paladin = content.class("paladin").expect("paladin").alignment;
    let horoscope = content.horoscope();
    let worst = horoscope.animals.iter().map(|a| a.alignment).min();
    let worst = worst.expect("animals");
    for active in [ClassActive::LayOnHands, ClassActive::Smite] {
        let def = content.class_active(active).expect("a paladin's power");
        assert_eq!(def.side, Some(Alignment::Good), "{active:?}");
    }
    for race in content.races().offered() {
        if rules.band(Score::new(race.alignment)) < Band::Neutral {
            continue;
        }
        let start = race.alignment + paladin + worst;
        assert!(start >= 1, "{} paladin starts at {start}", race.id);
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
}

#[test]
fn a_kill_is_judged_by_foe_nature_and_speech() {
    use Alignment::{Evil, Good, Neutral};
    for nature in [Good, Neutral, Evil] {
        for talks in [false, true] {
            assert_eq!(kill_deed(true, nature, talks), Deed::KilledHostile);
        }
        assert_eq!(kill_deed(false, nature, true), Deed::KilledPeaceful);
    }
    assert_eq!(kill_deed(false, Neutral, false), Deed::Hunted);
    assert_eq!(kill_deed(false, Good, false), Deed::KilledPeaceful);
    assert_eq!(kill_deed(false, Evil, false), Deed::KilledPeaceful);
}

#[test]
fn a_kill_is_worth_what_its_deed_and_the_victims_nature_say() {
    use Alignment::{Evil, Good, Neutral};
    let by = |good, neutral, evil| ByAlignment {
        good,
        neutral,
        evil,
    };
    let shift = Shifts {
        kill_peaceful: by(-30, -20, -10),
        kill_beast: 1,
        kill_hostile: by(2, 3, 4),
        ..shift()
    };
    for (deed, worths) in [
        (Deed::KilledPeaceful, [-30, -20, -10]),
        (Deed::Hunted, [1, 1, 1]),
        (Deed::KilledHostile, [2, 3, 4]),
    ] {
        let got = [Good, Neutral, Evil].map(|n| kill_worth(deed, n, &shift));
        assert_eq!(got, worths, "{deed:?}");
    }
}

/// The rules' worth of the fixed deeds.
fn shift() -> Shifts {
    builtin().alignment().shift
}

/// The rules' worth of killing someone peaceful, by their nature.
fn murder(nature: Alignment) -> i32 {
    kill_worth(Deed::KilledPeaceful, nature, &shift())
}

#[test]
fn a_kill_moves_the_players_score() {
    let worth = murder(Alignment::Good);
    assert!(worth < 0);
    assert_eq!(after_killing("#####\n#P@.#\n#####\n"), worth);
}

#[test]
fn killing_a_peaceful_evil_creature_is_evil_still() {
    // An imp the level made folk, struck before it dies: it turned on the player for their deed,
    // so its kill is judged by the folk it stood with.
    let mut w = yard("#####\n#k@.#\n#####\n");
    let imp = ActorId(1);
    assert_eq!(w.stance(w.player_id(), imp), Stance::Neutral);
    w.provoke(imp);
    assert_eq!(w.stance(w.player_id(), imp), Stance::Hostile);
    kick_to_death(&mut w, Dir::W);
    assert_eq!(score(&w), murder(Alignment::Evil));
}

#[test]
fn killing_a_peaceful_person_in_a_beasts_form_is_no_hunt() {
    // In a beast's form (Sheep's, here a deer's), the warlock is still a person who talks:
    // killing them is no beast's hunt.
    let deer = "[[status]]\nid = \"deer_shaped\"\nname = \"Deer-shaped\"\nmax = 1\neases = 60\n\
                form = \"align_deer\"\n";
    let mut w = (yard_of("#####\n#V@.#\n#####\n"))
        .file("data/status/zz_deer_shaped.toml", deer)
        .world();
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
    assert_eq!(score(&w), murder(Alignment::Neutral));
}

#[test]
fn killing_hostile_evil_is_a_little_good() {
    let worth = shift().kill_hostile.evil;
    assert!(worth > 0);
    assert_eq!(after_killing("#####\n#i@.#\n#####\n"), worth);
}

#[test]
fn killing_an_imp_a_level_made_good_is_no_good_deed() {
    let w = yard("#####\n#g@.#\n#####\n");
    assert_eq!(
        w.state.actors[&ActorId(1)].nature(w.content()),
        Alignment::Good
    );
    assert_eq!(
        after_killing("#####\n#g@.#\n#####\n"),
        shift().kill_hostile.good
    );
}

#[test]
fn a_peaceful_beast_may_be_hunted() {
    let mut w = (yard_of("#####\n#d@.#\n#####\n"))
        .legend('d', "creature = \"align_deer\"")
        .world();
    kick_to_death(&mut w, Dir::W);
    assert_eq!(score(&w), shift().kill_beast);
    assert_ne!(shift().kill_beast, murder(Alignment::Neutral));
}

#[test]
fn a_kill_counts_by_how_far_along_its_way_the_player_is() {
    let from_halfway_to_good = |map: &str| {
        let mut w = yard(map);
        set_score(&mut w, 500);
        kick_to_death(&mut w, Dir::W);
        score(&w) - 500
    };
    // Along the lean half counts, against it all.
    let imp = shift().kill_hostile.evil;
    assert_eq!(from_halfway_to_good("#####\n#i@.#\n#####\n"), imp / 2);
    let priest = murder(Alignment::Good);
    assert_eq!(from_halfway_to_good("#####\n#P@.#\n#####\n"), priest);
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
    said_in_order(&w, "The priest dies.", "You feel your kindness cool.");
}

#[test]
fn a_crossing_is_a_note_not_something_said() {
    // A rest would go on: the note counts for nothing said, so a kill that crosses a band says as
    // much as one that crosses none.
    let kill_from = |from: i32| {
        let mut w = yard("#####\n#P@.#\n#####\n");
        set_score(&mut w, from);
        let (before, was) = (w.counts.said, band(&w));
        kick_to_death(&mut w, Dir::W);
        (w.counts.said - before, band(&w) != was)
    };
    let (crossing, crossed) = kill_from(155);
    let (staying, stayed) = kill_from(90);
    assert_eq!((crossed, stayed), (true, false));
    assert_eq!(crossing, staying, "the same messages but the note");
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
    let id = w.state.actor_at("scene", at).expect("someone there").id;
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
    // Evil: the priest scorns them but offers his alms all the same; only the blessing's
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

/// The dagger for sale in Orvald's store.
const DAGGER: Pos = Pos::new(4, 2);

/// In Orvald's store with 60 gold, at a score of 0.
fn in_shop() -> World {
    let mut w = shop().world();
    gives(&mut w, "gold_coin", 60);
    assert_eq!(score(&w), 0);
    w
}

/// In the shop, the dagger bought (`b`).
fn dagger_bought() -> World {
    let mut w = in_shop();
    run(&mut w, "deal::a");
    assert!(said(&w, "You buy a dagger from Orvald"));
    w
}

/// What the dagger's price, of the 60 gold the player had, counts for of a full deal.
fn bought(w: &World) -> i32 {
    let paid = 60 - crate::world::test_actors::gold(w, w.player_id());
    shift().buy * paid as i32 / 100
}

#[test]
fn buying_is_a_little_good() {
    let w = dagger_bought();
    assert!(score(&w) > 0);
    assert_eq!(score(&w), bought(&w));
}

#[test]
fn attacking_a_keeper_who_trades_with_you_is_evil() {
    let mut w = dagger_bought();
    run(&mut w, "move:E throw:b:3,1");
    assert!(said(&w, "\"You will pay for that!\""));
    assert_eq!(score(&w), bought(&w) + shift().attack_shopkeeper);
}

#[test]
fn attacking_an_outraged_keeper_again_is_no_further_deed() {
    let mut w = dagger_bought();
    run(&mut w, "move:E throw:b:3,1");
    let keeper = w.state.current().shops[0].keeper;
    w.provoke(keeper);
    assert_eq!(score(&w), bought(&w) + shift().attack_shopkeeper);
}

/// What the good keeper asks for the dagger as look mode shows it, of a player at
/// alignment `score`.
fn dagger_price(score: i32) -> u32 {
    let mut w = in_shop();
    set_score(&mut w, score);
    let dagger = &w.state.current().objects_at(DAGGER)[0];
    w.perception().price_tag(DAGGER, dagger).expect("for sale")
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
    let dagger = Stack::one(object(&w, "dagger"));
    let at = DAGGER;
    let shown = w.perception().price_tag(at, &dagger);
    assert_eq!(w.asking_price(at, &dagger), shown);
}

#[test]
fn a_kind_or_callous_score_changes_no_price() {
    let neutral = dagger_price(0);
    assert_eq!(dagger_price(200), neutral);
    assert_eq!(dagger_price(-200), neutral);
}

/// What eating a fresh corpse of `creature` moves the score of a warrior of `race` by, a kobold
/// counting as human.
fn eaten(race: &str, creature: &str) -> i32 {
    let mut w = scene("###\n#@#\n###")
        .rewrite("creatures", |t| {
            t.replace("\nrace = \"kobold\"\n", "\nrace = \"human\"\n")
        })
        .character(&format!("{race},warrior"))
        .world();
    let corpse = (w.content().creature_id(creature))
        .and_then(|c| w.content().corpse_of(c))
        .expect("a corpse");
    let (here, fresh) = (w.player_pos(), Stack::corpse(corpse, w.time()));
    w.state.current_mut().set_pile(here, vec![fresh]);
    // Neutral, whatever the stars gave (a deed counts in full from 0).
    set_score(&mut w, 0);
    w.apply(&Action::Eat(Meal::Floor(0)));
    assert!(said(&w, "You eat the"), "{}", last(&w));
    score(&w)
}

#[test]
fn eating_ones_own_race_or_a_peaceful_creature_who_talks_is_evil() {
    let kin = shift().eat_kin;
    assert!(kin < 0);
    for (race, creature, worth) in [
        ("dwarf", "gardener", kin), // peaceful, and talks
        ("human", "rat", 0),
        ("human", "kobold", kin), // hostile, and human here
        ("elf", "kobold", 0),
    ] {
        assert_eq!(eaten(race, creature), worth, "a {race} eats a {creature}");
    }
}

#[test]
fn a_score_moved_by_a_kill_replays_and_saves() {
    let w = yard("######\n#i@P.#\n######\n");
    let (w, loaded) = replays_and_saves(w, "kick:W*3 chat:E");
    assert_eq!(score(&w), shift().kill_hostile.evil, "the imp died");
    assert_eq!(score(&loaded), score(&w));
}

#[test]
fn a_score_off_the_scale_does_not_load() {
    let w = yard("#####\n#@..#\n#####\n");
    let mut json = serde_json::to_value(w.state()).expect("json");
    let mut rare = serde_json::to_value(crate::world::Rare::default()).expect("json");
    rare["alignment"] = serde_json::json!(1001);
    json["actors"]["0"]["rare"] = rare;
    assert!(serde_json::from_value::<WorldState>(json).is_err());
}

#[test]
fn a_kobold_who_eats_a_kobold_eats_kin() {
    let eats = |spec: &str| {
        let spec = spec.parse().expect("spec");
        let mut w = World::with_character(builtin(), "showcase", None, Some(&spec)).expect("world");
        let (kobold, before) = (
            w.content().creature_id("kobold").expect("kobold"),
            score(&w),
        );
        w.ate_corpse(kobold);
        score(&w) - before
    };
    assert_eq!(eats("human,warrior"), 0);
    assert!(eats("kobold,warrior") < 0);
}
