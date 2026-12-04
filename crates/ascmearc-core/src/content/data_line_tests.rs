//! The narrator's lines of data: each is said by its key as the data writes it, and a line
//! naming a role is refused.

use super::*;
use crate::content::ContentFiles;
use crate::test_support::{CONTENT, builtin, english_of};

/// The line at `key` in English, said alone.
fn said_text(content: &Content, key: String) -> String {
    english_of(content, &said(key))
}

#[test]
fn each_line_is_english_by_its_key_and_reads_as_the_data_writes_it() {
    let content = builtin();
    let said = |key: String| said_text(&content, key);
    let bleeding = content.status(content.status_id("bleeding").expect("bleeding"));
    assert_eq!(Some(said(status_start(bleeding))), bleeding.start.clone());
    assert_eq!(Some(said(status_end(bleeding))), bleeding.end.clone());
    let stiffening = content.status(content.status_id("stiffening").expect("stiffening"));
    assert_eq!(said(status_start(stiffening)), stiffening.stages[0]);
    assert_eq!(said(status_stage(stiffening, 2)), stiffening.stages[1]);
    let treat = bleeding.treat.as_ref().expect("Heal treats bleeding");
    assert_eq!(said(status_treat(bleeding, false)), treat.failed);
    let fever = content.disease(content.disease_id("filth_fever").expect("fever"));
    assert_eq!(said(disease_recovered(&fever.id)), fever.recovered);
    let corpses = content.hunger().and_then(|h| h.corpses.as_ref());
    let spellcraft = &corpses.expect("corpses").skills["spellcraft"];
    assert_eq!(said(skill_gift("spellcraft", false)), spellcraft.rise);
    // The fragments said inside a template are English by their keys too.
    let lines = content.english().data_lines();
    for key in [
        familiar_arrives("cat"),
        charm("beguile", true),
        depart("hare"),
    ] {
        assert!(lines.get(&key).is_some(), "{key}");
    }
}

#[test]
fn the_characters_lines_read_as_the_data_writes_them() {
    let content = &CONTENT;
    let said = |key: String| said_text(content, key);
    let rules = content.alignment().expect("alignment");
    for def in rules.bands() {
        if let Some(rise) = &def.rise {
            assert_eq!(&said(alignment_band(def.band, true)), rise);
        }
        if let Some(fall) = &def.fall {
            assert_eq!(&said(alignment_band(def.band, false)), fall);
        }
    }
    let rules = content.craving().expect("craving");
    assert_eq!(said(craving("first")), rules.first);
    for row in &rules.thresholds {
        assert_eq!(said(craving_threshold(content, row.talent)), row.message);
    }
    let laws = content.laws().expect("laws");
    assert_eq!(said(law_first("summon")), laws.summon.first);
    for band in &content.oaths().expect("oaths").bands {
        assert_eq!(said(oath_band(content, band.talent)), band.message);
    }
    for gift in content.profane().iter() {
        assert_eq!(said(profane(&gift.id, "line")), gift.line);
    }
    let cold = content
        .talents()
        .get(content.talents().id("cold_blooded").expect("talent"));
    let bands = warmth_bands(cold).next().expect("bands");
    let slower = bands[0].slower.as_ref().expect("a slower line");
    assert_eq!(&said(warmth("cold_blooded", 0, true)), slower);
}

#[test]
fn a_levels_and_a_branchs_arrival_read_as_the_data_writes_them() {
    let content = &CONTENT;
    for level in ["ceaptun", "cealdhlaw:1"] {
        let key = arrival(content, level).expect("an arrival line");
        assert_eq!(
            Some(said_text(content, key).as_str()),
            content.arrival(level)
        );
    }
    assert_eq!(arrival(content, "ceaptun"), Some(level_arrival("ceaptun")));
    assert_eq!(
        arrival(content, "cealdhlaw:2"),
        None,
        "the first level only"
    );
}

#[test]
fn a_professions_lines_read_as_the_data_writes_them() {
    let content = &CONTENT;
    let alchemy = content.skill_id("alchemy").expect("alchemy");
    let text = content
        .recipes()
        .profession(alchemy)
        .expect("Alchemy's lines");
    let said = |fumbled| said_text(content, profession("alchemy", fumbled));
    assert_eq!(Some(said(false)), text.failed.clone());
    assert_eq!(Some(said(true)), text.fumbled.clone());
}

#[test]
fn the_fixtures_and_items_lines_read_as_the_data_writes_them() {
    let content = builtin();
    let said = |key: String| said_text(&content, key);
    let altar = content.outcomes().get("dead_altar").expect("the altar");
    for outcome in &altar.outcomes {
        for (n, line) in outcome.messages.iter().enumerate() {
            assert_eq!(&said(outcome_message(outcome, n)), line, "{}", outcome.id);
        }
        if let Some(line) = &outcome.otherwise {
            assert_eq!(&said(outcome_otherwise(outcome)), line, "{}", outcome.id);
        }
    }
    let one = (altar.outcomes.iter())
        .find(|o| o.messages.len() == 1)
        .expect("an outcome of one line");
    assert!(outcome_message(one, 0).ends_with(".message"));
    let shrine = (content.room_effects().defs().iter())
        .find(|d| d.shrine.is_some())
        .expect("a shrine");
    assert_eq!(said(room_effect(shrine, "enter")), shrine.enter);
    let welcome = &shrine.shrine.as_ref().expect("a shrine").welcome;
    assert_eq!(&said(room_effect(shrine, "shrine.welcome")), welcome);
    assert_eq!(said(barred("horned", "head")), "Your horns are in the way.");
}

#[test]
fn a_rigs_lines_read_as_the_data_writes_them() {
    let content = &CONTENT;
    let rules = content.rigs().expect("rigs.toml");
    for (_, def) in rules.iter() {
        assert_eq!(said_text(content, rig(&def.id, false)), def.made);
        assert_eq!(said_text(content, rig(&def.id, true)), def.snaps);
    }
}

#[test]
fn a_line_that_names_a_role_is_refused() {
    let mut files = ContentFiles::builtin();
    let laws = "[summon]\ntag = \"fiend\"\nfirst = \"{who:The} sees.\"\n\
                [eat]\ntag = \"sapient\"\nfirst = \"x\"\n";
    files.insert("data/rules/laws.toml", laws);
    let err = Content::load(&files).expect_err("refused");
    assert!(
        err.message
            .contains("names `who`, which this line is not given"),
        "{}",
        err.message
    );
}

#[test]
fn the_classes_lines_read_as_the_data_writes_them() {
    let content = &CONTENT;
    let said = |key: String| said_text(content, key);
    let book = content.talents();
    let hands = book.get(book.id("travelled_hands").expect("talent"));
    let (key, text) = handed_news(hands).next().expect("news");
    assert_eq!(key, "talent:travelled_hands.effects.weapon_values.news");
    assert_eq!(said(key), text);
    let rage = content.resource(content.resource_id("rage").expect("rage"));
    assert_eq!(Some(said(lacking("rage"))), rage.lacking);
}

#[test]
fn the_prayers_words_read_as_the_data_writes_them() {
    use crate::content::{Face, PrayerUse};
    let content = &CONTENT;
    let said = |key: String| said_text(content, key);
    let rules = content.prayer().expect("prayer");
    for face in [Face::Holy, Face::Dark] {
        let words = rules.words(face);
        assert_eq!(said(prayer_words(face, "pray")), words.pray);
        assert_eq!(said(prayer_words(face, "weary")), words.weary);
        assert_eq!(said(prayer_words(face, "tired")), words.tired);
        assert_eq!(said(prayer_words(face, "worship")), words.worship);
        assert_eq!(said(prayer_words(face, "worship_full")), words.worship_full);
        assert_eq!(
            said(prayer_words(face, "worship_today")),
            words.worship_today
        );
        assert_eq!(said(prayer_words(face, "worship_here")), words.worship_here);
        assert_eq!(said(prayer_words(face, "sacrifice")), words.sacrifice);
        assert_eq!(
            said(prayer_words(face, "sacrifice_great")),
            words.sacrifice_great
        );
        assert_eq!(said(prayer_words(face, "spurned")), words.spurned);
        assert_eq!(said(prayer_words(face, "offended")), words.offended);
        assert_eq!(
            said(prayer_words(face, "offerings_here")),
            words.offerings_here
        );
        assert_eq!(said(prayer_words(face, "nothing")), words.nothing);
        for def in &rules.uses {
            assert_eq!(said(prayer_use(def.id, face)), def.words.of(face));
        }
    }
    let key = prayer_use(PrayerUse::Wounds, Face::Dark);
    assert_eq!(key, "prayer:use.wounds.dark");
    assert_eq!(said(key), "Your wounds close, cold to the touch.");
}

#[test]
fn the_turns_lines_read_as_the_data_writes_them() {
    let content = &CONTENT;
    let said = |key: String| said_text(content, key);
    let arrow = content.trap(content.trap_id("arrow").expect("arrow"));
    assert_eq!(Some(said(trap_message("arrow"))), arrow.message);
    let fever = content.disease(content.disease_id("filth_fever").expect("fever"));
    assert_eq!(said(disease_onset(&fever.id)), fever.onset);
    let count = u16::try_from(fever.symptoms.len()).expect("a few");
    for n in 1..=count + 1 {
        let key = disease_symptom(fever, n).expect("a symptom");
        assert_eq!(said(key), fever.symptom(n), "progression {n}");
    }
    // No built-in resource says `ended` today; any that does reads as written.
    for def in content.resources() {
        if let Some(ended) = &def.ended {
            assert_eq!(&said(resource_ended(&def.id)), ended);
        }
    }
}
