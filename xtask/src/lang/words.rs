//! The words a translation lacks (`docs/dev/localization.md` "The checker"): every lexicon
//! id the content names that can be listed (its creatures, objects, statuses, terrain, abilities,
//! and the rest below), asked of each language but English in every kind it has a
//! `lexicon/<kind>.toml` for, as a line of data is asked in every kind it has a file for. A word
//! the language lacks reads in English, so it is a warning (an error for `--strict`); a word
//! only the test world names is not asked for (`dev_only`).

use super::{LangFiles, Report};
use ascmearc_lang::{Lexicon, MapLexicon};
use ascmearc_simulation::ability::Ability;
use ascmearc_simulation::content::{Content, KillTarget, TRAIT_TARGET};
use std::collections::{BTreeMap, BTreeSet};

/// The creature traits a line can say, which alone are owed a word: a kill quest's target or
/// pick, a kind of `rules/foes.toml` (banes, sworn foes), a law's kind, a piety kill line.
fn spoken_traits(content: &Content) -> BTreeSet<String> {
    let mut out: BTreeSet<String> = content.foe_kinds().iter().cloned().collect();
    for quest in content.quests() {
        if let Some(KillTarget::Trait(t)) = quest.kill_target() {
            out.insert(t.clone());
        }
        let drawn = quest.candidates(content, &|_| true);
        let drawn = drawn
            .iter()
            .filter_map(|c| c.target.strip_prefix(TRAIT_TARGET));
        out.extend(drawn.map(str::to_string));
    }
    let laws = content.laws();
    out.extend([laws.summon.tag.clone(), laws.eat.tag.clone()]);
    let piety = content.piety();
    let tables = (content.faiths().list()).filter_map(|(id, _)| piety.table(id));
    out.extend(tables.flat_map(|t| t.tags.keys().cloned()));
    out
}

/// The lexicon ids of `content` that the checker can list, each one English has a word for.
pub fn word_ids(content: &Content) -> BTreeSet<String> {
    let mut ids = Vec::new();
    let mut add = |kind: &str, key: &str| ids.push(format!("{kind}:{key}"));
    for def in content.creature_defs() {
        // A rank's words are its entry's and the rank's own, but for a name of its own.
        if let Some(ranked) = &def.ranked {
            if ranked.named {
                add("creature", &def.id);
            }
            continue;
        }
        // The player is said by person ("you", "sinä"), never by this word.
        if def.id != "player" {
            add("creature", &def.id);
        }
        add("hide", &format!("creature.{}", def.id));
        for kind in ["breath_noun", "burst_noun", "throw_noun"] {
            add(kind, &def.id);
        }
        for n in 0..def.natural_attacks().count() {
            add("attack_name", &format!("{}.{n}", def.id));
        }
    }
    (content.ranks().iter()).for_each(|r| add("rank", &r.id));
    for template in content.templates().iter() {
        let Some(changes) = &template.creature else {
            continue;
        };
        add("template", &template.id);
        if changes.bare_attack.is_some() {
            add("attack_name", &format!("template.{}.0", template.id));
        }
        add("throw_noun", &format!("template.{}", template.id));
    }
    (0..2).for_each(|n| add("grade", &format!("undead.{n}")));
    spoken_traits(content).iter().for_each(|t| add("trait", t));
    content
        .object_defs()
        .iter()
        .for_each(|d| add("object", &d.id));
    for def in content.materials() {
        add("material", &def.id);
        add("stock", &def.id);
    }
    for def in content.status_defs() {
        add("status", &def.id);
        add("status_seen", &def.id);
    }
    content
        .disease_defs()
        .iter()
        .for_each(|d| add("disease", &d.id));
    (content.room_effects().defs().iter()).for_each(|d| add("room", &d.id));
    for kind in ascmearc_simulation::content::AltarKindId::ALL {
        add("altar", kind.id());
    }
    content.skills().iter().for_each(|d| add("skill", &d.id));
    (content.skill_groups().iter()).for_each(|g| add("skill_group", &g.id));
    content
        .terrain_defs()
        .iter()
        .for_each(|d| add("terrain", &d.id));
    content
        .resources()
        .iter()
        .for_each(|d| add("resource", &d.id));
    for def in &content.races().list {
        add("race", &def.id);
        add("hide", &format!("race.{}", def.id));
    }
    content.classes().iter().for_each(|d| add("class", &d.id));
    (content.weapon_abilities().iter()).for_each(|d| add("weapon_ability", &d.id));
    for def in content.weapon_skills().skills() {
        add("weapon_skill", &def.id);
        add("weapon_skill_phrase", &def.id);
        add("weapon_noun", &def.id);
    }
    content
        .talents()
        .iter()
        .for_each(|(_, d)| add("talent", &d.id));
    for def in content.trap_defs() {
        add("trap", &def.id);
        add("trap_noun", &def.id);
    }
    for def in content.spells() {
        add("spell", &def.id);
        add("spell_noun", &def.id);
    }
    content
        .quests()
        .iter()
        .for_each(|q| add("quest_what", &q.id));
    for ability in Ability::every(content) {
        let key = match ability {
            Ability::Weapon(skill, _) => {
                let skill = &content.weapon_skills().skill(skill).id;
                format!("{skill}.{}", ability.id(content))
            }
            _ => ability.id(content).to_string(),
        };
        add("ability", &key);
    }
    let horoscope = content.horoscope();
    for animal in &horoscope.animals {
        add("sign_animal", &animal.id);
        for element in &horoscope.elements {
            add("sign", &format!("{}.{}", element.id, animal.id));
        }
    }
    (horoscope.elements.iter()).for_each(|e| add("sign_element", &e.id));
    let seals = content.seals();
    (seals.marks.iter()).for_each(|m| add("seal_mark", &m.id));
    for band in &content.prayer().favour {
        for face in ascmearc_simulation::content::Face::ALL {
            add(
                "prayer_title",
                &format!("{}.{}", band.standing.id(), face.id()),
            );
        }
    }
    content
        .dialogues()
        .iter()
        .for_each(|d| add("speaker", &d.scope));
    (ids.into_iter())
        .filter(|id| content.word(id).is_some())
        .collect()
}

/// Every language but English, asked for each of `content`'s listed words in the kinds it has a
/// lexicon file for.
pub fn check_words(
    langs: &BTreeMap<String, LangFiles>,
    content: &Content,
    dev_only: &BTreeSet<String>,
    strict: &[String],
) -> Report {
    let mut report = Report::default();
    let mut ids = word_ids(content);
    ids.extend(super::neutral::core_words(&crate::workspace_root()));
    for (code, files) in langs.iter().filter(|(code, _)| *code != super::ENGLISH) {
        let strict = strict.contains(code);
        let mut kinds = BTreeSet::new();
        let mut lexicon = MapLexicon::default();
        for (_, kind, text) in super::lexicon_files(files) {
            kinds.insert(kind);
            if let Ok(words) = MapLexicon::parse(&format!("{kind}:"), text) {
                lexicon.extend(words);
            }
        }
        for id in &ids {
            let kind = id.split(':').next().unwrap_or_default();
            if lexicon.word(id).is_some()
                || dev_only.contains(id)
                || !(strict || kinds.contains(kind))
            {
                continue;
            }
            let missing = format!("{code}: word `{id}` is not translated");
            match strict {
                true => report.errors.push(missing),
                false => report.warnings.push(missing),
            }
        }
    }
    report
}
