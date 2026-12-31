//! The narrator's lines of data: each is said by its key as the data writes it, and a line
//! naming a role is refused.

use super::*;
use crate::content::{Face, PrayerUse};
use crate::test_support::{CONTENT, english_of, refused};

/// The line at `key` in English, said alone.
fn read(key: String) -> String {
    english_of(&CONTENT, &said(key))
}

/// The lines of statuses, diseases, corpses, traps, and what the character is and does.
#[test]
fn a_line_reads_as_the_data_writes_it() {
    let content = &*CONTENT;
    let status = |id: &str| content.status(content.status_id(id).expect(id));
    let (bleeding, stiffening) = (status("bleeding"), status("stiffening"));
    let treat = bleeding.treat.as_ref().expect("Heal treats bleeding");
    let fever = content.disease(content.disease_id("filth_fever").expect("fever"));
    let corpses = content.hunger().corpses.as_ref().expect("corpses");
    let arrow = content.trap(content.trap_id("arrow").expect("arrow"));
    let rage = content.resource(content.resource_id("rage").expect("rage"));
    let alchemy = content.skill_id("alchemy").expect("alchemy");
    let alchemy = content.recipes().profession(alchemy);
    let altar = (content.room_effects().id("altar")).map(|id| content.room_effect(id));
    let altar = altar.expect("an altar room");
    let book = content.talents();
    let talent = |id: &str| book.get(book.id(id).expect(id));
    let bands = warmth_bands(talent("cold_blooded")).next().expect("bands");
    let (craving_rules, laws) = (content.craving(), content.laws());
    let mut rows: Vec<(String, Option<&str>)> = vec![
        (status_start(bleeding), bleeding.start.as_deref()),
        (status_end(bleeding), bleeding.end.as_deref()),
        (status_start(stiffening), Some(&stiffening.stages[0])),
        (status_stage(stiffening, 2), Some(&stiffening.stages[1])),
        (status_treat(bleeding, false), Some(&treat.failed)),
        (disease_onset(&fever.id), Some(&fever.onset)),
        (disease_recovered(&fever.id), Some(&fever.recovered)),
        (
            skill_gift("spellcraft", false),
            Some(&corpses.skills["spellcraft"].rise),
        ),
        (trap_message("arrow"), arrow.message.as_deref()),
        (lacking("rage"), rage.lacking.as_deref()),
        (profession("alchemy", false), alchemy.failed.as_deref()),
        (profession("alchemy", true), alchemy.fumbled.as_deref()),
        (room_effect(altar, "enter"), Some(&altar.enter)),
        (barred("horned", "head"), Some("Your horns are in the way.")),
        (warmth("cold_blooded", 0, true), bands[0].slower.as_deref()),
        (craving("first"), Some(&craving_rules.first)),
        (law_first("summon"), Some(&laws.summon.first)),
    ];
    let symptoms = u16::try_from(fever.symptoms.len()).expect("a few");
    rows.extend((1..=symptoms + 1).map(|n| {
        let key = disease_symptom(fever, n).expect("a symptom");
        (key, Some(fever.symptom(n)))
    }));
    for def in content.alignment().bands() {
        let turns = [(true, &def.rise), (false, &def.fall)];
        let written = turns.into_iter().filter(|(_, line)| line.is_some());
        rows.extend(written.map(|(up, line)| (alignment_band(def.band, up), line.as_deref())));
    }
    rows.extend(
        (craving_rules.thresholds.iter())
            .map(|r| (craving_threshold(content, r.talent), Some(&*r.message))),
    );
    rows.extend(
        (content.oaths().bands.iter()).map(|b| (oath_band(content, b.talent), Some(&*b.message))),
    );
    rows.extend(
        (content.profane().iter()).map(|gift| (profane(&gift.id, "line"), Some(&*gift.line))),
    );
    for (_, def) in content.rigs().iter() {
        rows.push((rig(&def.id, false), Some(&def.made)));
        rows.push((rig(&def.id, true), Some(&def.snaps)));
    }
    for (key, line) in rows {
        assert_eq!(Some(&*read(key.clone())), line, "{key}");
    }
    let (key, text) = handed_news(talent("jack_of_all_trades"))
        .next()
        .expect("news");
    assert_eq!(key, "talent:jack_of_all_trades.effects.take_up_skills.news");
    assert_eq!(read(key), text);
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
fn an_outcomes_lines_read_as_the_data_writes_them() {
    let altar = CONTENT.outcomes().get("dead_altar").expect("the altar");
    for outcome in &altar.outcomes {
        for (n, line) in outcome.messages.iter().enumerate() {
            assert_eq!(&read(outcome_message(outcome, n)), line, "{}", outcome.id);
        }
        if let Some(line) = &outcome.otherwise {
            assert_eq!(&read(outcome_otherwise(outcome)), line, "{}", outcome.id);
        }
    }
    let one = (altar.outcomes.iter())
        .find(|o| o.messages.len() == 1)
        .expect("an outcome of one line");
    assert!(outcome_message(one, 0).ends_with(".message"));
}

#[test]
fn the_prayers_words_read_as_the_data_writes_them() {
    let rules = CONTENT.prayer();
    for face in [Face::Holy, Face::Dark] {
        let words = rules.words(face);
        for (key, line) in [
            ("pray", &words.pray),
            ("weary", &words.weary),
            ("tired", &words.tired),
            ("worship", &words.worship),
            ("worship_full", &words.worship_full),
            ("worship_today", &words.worship_today),
            ("worship_here", &words.worship_here),
            ("sacrifice", &words.sacrifice),
            ("sacrifice_great", &words.sacrifice_great),
            ("spurned", &words.spurned),
            ("offended", &words.offended),
            ("offerings_here", &words.offerings_here),
            ("nothing", &words.nothing),
        ] {
            assert_eq!(&read(prayer_words(face, key)), line, "{key}");
        }
        for def in &rules.uses {
            assert_eq!(read(prayer_use(def.id, face)), def.words.of(face));
        }
    }
    let key = prayer_use(PrayerUse::Wounds, Face::Dark);
    assert_eq!(key, "prayer:use.wounds.dark");
}

#[test]
fn a_levels_and_a_branchs_arrival_read_as_the_data_writes_them() {
    let content = &*CONTENT;
    for level in ["ceaptun", "cealdhlaw:0", "aelfham:0", "aelfham:1"] {
        let key = arrival(content, level).expect("an arrival line");
        assert_eq!(Some(&*read(key)), content.arrival(level));
    }
    assert_eq!(arrival(content, "ceaptun"), Some(level_arrival("ceaptun")));
    assert_eq!(
        arrival(content, "cealdhlaw:1"),
        None,
        "the first level only"
    );
    assert_eq!(
        arrival(content, "aelfham:0"),
        Some(level_arrival("aelfham_mound")),
        "the entrance's own, and the branch's under it"
    );
}

#[test]
fn a_line_that_names_a_role_is_refused() {
    let first = &CONTENT.laws().summon.first;
    refused(&[(
        "rules/laws",
        first,
        "{who:The} sees.",
        "names `who`, which this line is not given",
    )]);
}
