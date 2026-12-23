//! Piety (`world/faith/piety.rs`, `data/piety.toml`; #2181 §3, §4.1–§4.4): no start
//! by class, the base tables by side and each faith's own over them, the kills by tag and
//! status, linearity within the play range, the dawn that moves nothing, the band notes, the
//! standing prayer reads, the craving left alone, and saves.

use super::piety::earned;
use super::test_chapel::faith;
use crate::action::{Action, Meal};
use crate::alignment::Score;
use crate::character::CharacterSpec;
use crate::content::{Standing, Trait};
use crate::object::Stack;
use crate::piety::{Deed, Piety};
use crate::test_support::{
    CONTENT as BUILTIN, english_of, object, profess, replays_and_saves, run, said, scene,
    set_nutrition,
};
use crate::time::DAY;
use crate::world::*;

/// A Neutral `who` (`race,class`) in the showcase.
fn world_of(who: &str) -> World {
    let spec: CharacterSpec = who.parse().expect("a character");
    let mut w =
        World::with_character(BUILTIN.clone(), "showcase", Some(7), Some(&spec)).expect("world");
    w.player_mut().rare_mut().alignment = Some(Score::new(0));
    // Everyone starts faithless: of the faith of their people, as if taken up.
    let race = w
        .state
        .character
        .as_ref()
        .expect("a character")
        .spec
        .race
        .clone();
    let own = w.content().race(&race).and_then(|r| r.faith);
    w.player_mut().rare_mut().faith = own;
    w
}

/// The player's score with faith `id`, `None` before it has an opinion.
fn score(w: &World, id: &str) -> Option<i32> {
    let f = faith(w, id);
    w.state.progress.piety.get(&f).map(|p| p.value())
}

fn set(w: &mut World, id: &str, value: i32) {
    let f = faith(w, id);
    w.state.progress.piety.insert(f, Piety::new(value));
}

fn standing(w: &World, id: &str) -> Standing {
    w.standing(faith(w, id))
}

/// A warrior of faith `id`, whose score rests at 0.
fn warrior_of(id: &str) -> World {
    let mut w = world_of("human,warrior");
    profess(&mut w, id);
    w
}

/// What `deed` is worth to faith `id`, by its table.
fn worth(id: &str, deed: Deed) -> i32 {
    let faith = BUILTIN.faiths().id(id).expect("a faith");
    BUILTIN.piety().table(faith).expect("a table").worth(deed)
}

/// The least score of `standing`.
fn least(standing: Standing) -> i32 {
    BUILTIN.piety().band(standing).from
}

fn creature(w: &World, id: &str) -> crate::content::CreatureId {
    w.content().creature_id(id).expect("a creature")
}

/// The one test here that reads the shipped worths; the others compare with the tables.
#[test]
fn a_deed_counts_its_sides_base_or_the_faiths_own_over_it() {
    // A consecration: the goodly base's 8 to the Spark, the Mynster's own 10 over it, the
    // wicked base's -5 to the Howl, the Never-Full's own -10.
    for (id, worth) in [
        ("spark", 8),
        ("mynster", 10),
        ("howl", -5),
        ("never_full", -10),
    ] {
        let mut w = warrior_of(id);
        w.player_did(Deed::Consecrated);
        assert_eq!(score(&w, id), Some(worth), "{id}");
    }
    // The Dark's 0 cancels the wicked base's make_peace.
    let mut w = warrior_of("dark");
    w.player_did(Deed::MadePeace);
    assert_eq!(score(&w, "dark"), None);
    // A faith with no side and no table notices nothing.
    let mut w = warrior_of("frogs");
    w.player_did(Deed::Consecrated);
    w.player_did(Deed::KilledPeaceful);
    assert!(w.state.progress.piety.is_empty());
    assert_eq!(standing(&w, "frogs"), Standing::Heard);
    // A deed no table names is worth nothing.
    let mut w = warrior_of("mynster");
    w.player_did(Deed::GemCut);
    assert_eq!(score(&w, "mynster"), None);
    // The Glimmering counts it.
    let mut w = warrior_of("glimmering");
    w.player_did(Deed::GemCut);
    assert_eq!(score(&w, "glimmering"), Some(3));
}

#[test]
fn deeds_are_linear_and_stop_at_the_play_range() {
    let (rules, good) = (BUILTIN.piety(), worth("mynster", Deed::Consecrated));
    let evil = worth("mynster", Deed::EatProfane);
    assert!(good > 1 && evil < -1);
    for (from, deed, to) in [
        (0, Deed::Consecrated, good),
        (500, Deed::Consecrated, 500 + good), // No diminishing.
        (rules.most - 1, Deed::Consecrated, rules.most),
        (rules.least + 1, Deed::EatProfane, rules.least),
    ] {
        let mut w = warrior_of("mynster");
        set(&mut w, "mynster", from);
        w.player_did(deed);
        assert_eq!(score(&w, "mynster"), Some(to), "{deed:?} from {from}");
    }
}

#[test]
fn a_kill_sums_its_kind_its_tags_and_the_status_it_was_made_under() {
    use Deed::{KilledHostile, KilledPeaceful};
    let kind = |with: Trait, without: Trait| {
        let mut kinds = BUILTIN.creature_defs().iter();
        let def = kinds.find(|d| d.traits.has(with) && !d.traits.has(without));
        BUILTIN
            .creature_id(&def.expect("a creature").id)
            .expect("a creature")
    };
    let undead = kind(Trait::Undead, Trait::Fiend);
    let fiend = kind(Trait::Fiend, Trait::Undead);
    let raging = BUILTIN.status_id("raging").expect("raging");
    // The tag and the status that count beside the deed. The Howl's: only a hostile kill, and
    // only while Raging.
    for (id, killed, deed, rages, tag, under) in [
        (
            "mynster",
            undead,
            KilledHostile,
            false,
            Some("undead"),
            false,
        ),
        ("mynster", fiend, KilledHostile, false, Some("fiend"), false),
        (
            "mynster",
            undead,
            KilledPeaceful,
            false,
            Some("undead"),
            false,
        ),
        ("howl", undead, KilledHostile, false, None, false),
        ("howl", undead, KilledHostile, true, None, true),
        ("howl", undead, KilledPeaceful, true, None, false),
    ] {
        let mut w = warrior_of(id);
        if rages {
            let def = BUILTIN.status(raging).clone();
            w.edit_player().effects.add(raging, &def, 1, None);
        }
        let table = (BUILTIN.piety().table(faith(&w, id))).expect("a table");
        let tagged = tag.map_or(0, |tag| table.tags[tag]);
        let raged = if under { table.statuses[&raging] } else { 0 };
        assert_eq!(tag.is_some(), tagged != 0);
        assert_eq!(under, raged != 0);
        w.please_kill(killed, deed);
        let sum = table.worth(deed) + tagged + raged;
        let moved = score(&w, id).unwrap_or(0);
        assert_eq!(moved, sum, "{id}: {killed:?}, {deed:?}, raging: {rages}");
    }
}

#[test]
fn a_dragons_death_is_apostasy_to_the_old_scales_in_one_blow() {
    let trait_id = BUILTIN.trait_id("dragon").expect("dragon");
    let mut kinds = BUILTIN.creature_defs().iter();
    let dragon = kinds.find(|d| d.traits.has(trait_id)).expect("a dragon");
    let mut w = warrior_of("old_scales");
    w.please_kill(creature(&w, &dragon.id), Deed::KilledHostile);
    let floor = BUILTIN.piety().least;
    assert_eq!(score(&w, "old_scales"), Some(floor), "stopped at the floor");
    assert_eq!(standing(&w, "old_scales"), Standing::Shunned);
}

#[test]
fn the_hooks_count_their_deeds() {
    type Hook = fn(&mut World);
    let hooks: [(Hook, Option<Deed>); 5] = [
        (
            |w| w.ate_flesh(creature(w, "kobold")),
            Some(Deed::AteSapient),
        ),
        (
            |w| {
                let mut kinds = BUILTIN.creature_defs().iter();
                let fiend = kinds.find(|d| d.traits.has(Trait::Fiend)).expect("a fiend");
                w.player_summoned(creature(w, &fiend.id));
            },
            Some(Deed::SummonedFiend),
        ),
        (|w| w.quest_done(50), Some(Deed::QuestGood)),
        (|w| w.quest_done(-50), Some(Deed::QuestEvil)),
        (|w| w.quest_done(0), None),
    ];
    for (hook, deed) in hooks {
        let mut w = warrior_of("mynster");
        hook(&mut w);
        let moved = deed.map(|deed| worth("mynster", deed));
        assert_ne!(moved, Some(0));
        assert_eq!(score(&w, "mynster"), moved, "{deed:?}");
    }
}

#[test]
fn a_meal_that_is_no_corpse_pleases_the_hearth() {
    let mut w = warrior_of("hearth");
    let bread = Stack::one(object(&w, "bread"));
    let here = w.player_pos();
    w.state.current_mut().set_pile(here, vec![bread]);
    set_nutrition(&mut w, 1000);
    w.apply(&Action::Eat(Meal::Floor(0)));
    let pleased = worth("hearth", Deed::AteMeal);
    assert!(pleased > 0);
    assert_eq!(score(&w, "hearth"), Some(pleased), "{:?}", said(&w));
}

#[test]
fn the_dawn_moves_no_score() {
    // The owner, 2026-11-29: no drift back toward the start, either way, for any god, whatever
    // the alignment.
    let mut w = world_of("human,priest");
    set(&mut w, "mynster", 300);
    set(&mut w, "dark", -5);
    w.player_mut().rare_mut().alignment = Some(Score::new(-800));
    for _ in 0..30 {
        w.greet_dawn();
    }
    assert_eq!(score(&w, "mynster"), Some(300));
    assert_eq!(score(&w, "dark"), Some(-5));
    let mut w = warrior_of("howl");
    set(&mut w, "howl", -150);
    w.greet_dawn();
    assert_eq!(score(&w, "howl"), Some(-150));
}

#[test]
fn a_god_counts_the_dawns_under_the_open_sky_with_no_stat_training() {
    let mut w = scene("#####\n#@..#\n#####")
        .level("kind = \"outdoor\"")
        .without_stat_training()
        .without_hunger()
        .world();
    profess(&mut w, "elder_light");
    let (player, start) = (w.player_id(), w.time());
    w.pass_time([player].into_iter(), start, 2 * DAY, &mut Vec::new());
    assert_eq!(score(&w, "elder_light"), Some(2));
}

#[test]
fn the_dev_action_sets_the_own_faiths_score() {
    let mut w = world_of("human,priest");
    run(&mut w, "piety:2000");
    assert_eq!(score(&w, "mynster"), Some(2000));
    assert_eq!(standing(&w, "mynster"), Standing::Exalted);
    assert!(
        said(&w).iter().any(|s| s.contains("is 2000 (dev)")),
        "{:?}",
        said(&w)
    );
    run(&mut w, "piety:-60");
    assert_eq!(score(&w, "mynster"), Some(-60));
    // Without a faith, refused.
    let mut w = world_of("human,warrior");
    w.player_mut().rare_mut().faith = None;
    let before = w.state.progress.piety.clone();
    run(&mut w, "piety:400");
    assert_eq!(w.state.progress.piety, before);
    let refused = said(&w).iter().any(|s| s == "You follow no god (dev).");
    assert!(refused, "{:?}", said(&w));
}

#[test]
fn a_band_crossed_says_its_line_once() {
    use Deed::{Consecrated, KilledPeaceful};
    use Standing::{Blessed, Exalted, Favoured, Heard};
    for (id, from, deed, line) in [
        (
            "mynster",
            least(Favoured) - 1,
            Consecrated,
            Some("The Light is with you."),
        ),
        ("mynster", least(Favoured), Consecrated, None),
        (
            "spark",
            least(Heard),
            KilledPeaceful,
            Some("The Spark in you is dim."),
        ),
        // Favoured, reached from above, in the Spark's own word.
        (
            "spark",
            least(Blessed),
            KilledPeaceful,
            Some("The Spark burns bright in you."),
        ),
        // Where the faith says nothing of its own, the band's line, rising and falling.
        (
            "spark",
            least(Blessed) - 1,
            Consecrated,
            Some("You feel your god's blessing upon you."),
        ),
        (
            "spark",
            least(Exalted),
            KilledPeaceful,
            Some("You feel your god's regard dim."),
        ),
    ] {
        let mut w = warrior_of(id);
        set(&mut w, id, from);
        // The gifts held already: their own line is `gifts_tests.rs`'s.
        let god = faith(&w, id);
        w.give_gifts(god, Standing::Chosen);
        w.action.notes.clear();
        w.player_did(deed);
        let notes: Vec<String> = (w.action.notes.iter())
            .map(|m| english_of(w.content(), m))
            .collect();
        assert_eq!(notes, Vec::from_iter(line), "{id}: {deed:?} at {from}");
    }
}

#[test]
fn only_deeds_move_a_god_never_the_alignment() {
    let mut w = warrior_of("mynster");
    w.player_mut().rare_mut().alignment = Some(Score::new(-800));
    assert_eq!(standing(&w, "mynster"), Standing::Heard);
}

#[test]
fn piety_writes_nothing_of_the_craving() {
    let mut w = world_of("ratfolk,thief");
    assert_eq!(w.state.player().rare().faith, Some(faith(&w, "never_full")));
    let laws = serde_json::to_string(&w.state.progress.laws).unwrap();
    let talents = w.state.player().rare().talents.clone();
    let stripped = w.state.progress.stripped.clone();
    for _ in 0..50 {
        w.greet_dawn();
    }
    set(&mut w, "never_full", -220);
    w.player_did(Deed::Consecrated);
    w.player_did(Deed::Consecrated);
    w.player_did(Deed::Consecrated);
    w.player_did(Deed::Consecrated);
    w.player_did(Deed::Consecrated);
    assert_eq!(standing(&w, "never_full"), Standing::Shunned);
    set(&mut w, "never_full", 0);
    for _ in 0..10 {
        w.please(Deed::EatProfane);
    }
    assert_eq!(standing(&w, "never_full"), Standing::Favoured);
    for _ in 0..50 {
        w.greet_dawn();
    }
    assert_eq!(serde_json::to_string(&w.state.progress.laws).unwrap(), laws);
    assert_eq!(w.state.player().rare().talents, talents);
    assert_eq!(w.state.progress.stripped, stripped);
    assert!(
        score(&w, "never_full").is_some(),
        "her score moved through it"
    );
}

#[test]
fn piety_saves_and_replays() {
    let hall = scene("#####\n#.@.#\n#####").character("human,priest");
    let (_, w) = replays_and_saves(
        hall.world(),
        "profess:dark piety:-6 profess:mynster piety:300",
    );
    assert_eq!(score(&w, "dark"), Some(-6));
    assert_eq!(score(&w, "mynster"), Some(300));
}

#[test]
fn pray_says_the_standing_in_the_faiths_words_or_the_bands() {
    for (id, own, said) in [
        ("mynster", Standing::Heard, None),
        (
            "mynster",
            Standing::Unheard,
            Some("The Light is far from you."),
        ),
        (
            "spark",
            Standing::Favoured,
            Some("The Spark burns bright in you."),
        ),
        // The Spark says nothing of it: the band's words.
        (
            "spark",
            Standing::Chosen,
            Some("Your god holds you above all others."),
        ),
    ] {
        let mut w = warrior_of(id);
        set(&mut w, id, least(own));
        let view = w.perception();
        assert_eq!(view.own_standing(), Some(own));
        let clause = view.pray_clause().map(|m| english_of(w.content(), &m));
        assert_eq!(clause.as_deref(), said, "{id} at {own:?}");
    }
}

#[test]
fn a_faith_that_notices_nothing_shows_no_standing() {
    assert_eq!(warrior_of("frogs").perception().own_standing(), None);
}

#[test]
fn the_stats_dump_says_the_word_and_the_progress_dump_the_score() {
    let mut w = world_of("human,priest");
    let stats = crate::dump::layer_rows(&w, crate::dump::Layer::Stats);
    assert!(stats.iter().any(|r| r == "Standing heard"), "{stats:?}");
    set(&mut w, "dark", -6);
    let progress = crate::dump::layer_rows(&w, crate::dump::Layer::Progress);
    let row = "piety dark -6 (unheard)";
    assert!(progress.iter().any(|r| r == row), "{progress:?}");
}

#[test]
fn a_gain_grows_by_its_percent_and_stops_at_its_room_and_a_loss_is_whole() {
    for (worth, more, room, moved) in [
        (10, 25, None, 12), // Rounded down.
        (10, 0, None, 10),
        (10, 25, Some(11), 11),
        (10, 25, Some(0), 0),
        (0, 25, None, 0),
        (-10, 25, None, -10),
        (-10, 25, Some(0), -10),
    ] {
        assert_eq!(earned(worth, more, room), moved, "{worth} {more} {room:?}");
    }
}

#[test]
fn anointed_grows_its_paladins_gains() {
    let mut w = world_of("human,paladin");
    profess(&mut w, "mynster");
    let percent = i32::from(w.state.player().talent_mods(w.content()).faith.piety_gain);
    let mut plain = w.clone();
    plain.player_forgets("anointed");
    w.player_did(Deed::Consecrated);
    plain.player_did(Deed::Consecrated);
    let score = |w: &World| score(w, "mynster").expect("a score");
    assert!(percent > 0, "Anointed held");
    assert_eq!(score(&w), earned(score(&plain), percent, None));
}

#[test]
fn a_faith_percent_out_of_its_range_is_refused() {
    let load = |effect: &str| {
        scene("")
            .file(
                "data/talents/test_vow.toml",
                &format!(
                    "[[talent]]\nid = \"test_vow\"\nname = \"Vow\"\ntree = \"class\"\n\
                 granted = true\ndescription = \"A vow.\"\neffects = [{effect}]\n\
                 systems = [\"special_rooms\"]\n"
                ),
            )
            .load()
            .is_ok()
    };
    assert!(
        load("{ kind = \"prayer_price\", percent = 100 }"),
        "the file is sound"
    );
    assert!(
        load("{ kind = \"piety_gain\", percent = 1000 }"),
        "the file is sound"
    );
    assert!(!load("{ kind = \"prayer_price\", percent = 0 }"));
    assert!(!load("{ kind = \"prayer_price\", percent = 101 }"));
    assert!(!load("{ kind = \"piety_gain\", percent = 1001 }"));
}
