//! The first spell list (#397): a scroll of a spell casts it
//! through the one cast path at its own rungs, free of mana; the area hexes (Sleep, Web)
//! and Haste; the list's content checks (one scroll a spell, the classes' guaranteed spells,
//! mana for everyone).

use crate::action::parse_actions;
use crate::content::{ActionKind, ContentFiles, Reading, SpellPurpose, TalentEffect};
use crate::talent::MagicEffect;
use crate::test_support::{builtin, run, said};
use crate::world::*;

/// The pack: a, two scrolls of magic missile; b, one of haste; c, one of web; d, one of sleep;
/// e, one of fireball.
const PACK: &str = "carry = [\"scroll_of_magic_missile*2\", \"scroll_of_haste\", \
     \"scroll_of_web\", \"scroll_of_sleep\", \"scroll_of_fireball\"]";

/// A lit hall, the player (`@`) with a giant rat (`r`) two cells east of them, no mana.
const HALL: &str = "#########\n#.......#\n#..@.r..#\n#.......#\n#########\n";

fn world() -> World {
    let mut files = ContentFiles::builtin();
    // Reads without the check (`decipher_tests.rs` has it): these are about what a read does.
    files.remove("data/rules/decipher.toml");
    files.insert(
        "levels/hall.toml",
        &format!(
            "name = \"Hall\"\nambient = [255, 255, 255, 0]\nmap = '''\n{HALL}'''\n[legend]\n\
             \"@\" = {{ terrain = \"floor\", spawn = \"player\" }}\n\
             \"r\" = {{ terrain = \"floor\", creature = \"rat\" }}\n"
        ),
    );
    files.insert(
        "scenarios/hall.toml",
        &format!("name = \"Hall\"\nstart_level = \"hall\"\nhp = 500\n{PACK}\n"),
    );
    let content = Arc::new(Content::load(&files).expect("test content is valid"));
    World::new(content, "hall", Some(3)).expect("world")
}

fn count(w: &World, object: &str) -> u32 {
    let id = w.content.object_id(object).expect("object");
    (w.state.player().inventory.iter())
        .filter(|s| s.object == id)
        .map(|s| s.count)
        .sum()
}

/// The rat, put back two cells east of the player with plenty of hit points; its id.
fn rat(w: &mut World) -> ActorId {
    let content = w.content.clone();
    let here = w.player_pos();
    let player = w.state.player;
    let rat = (w.state.actors.values())
        .find(|a| a.id != player)
        .map(|a| a.id)
        .expect("the rat");
    let actor = w.state.actors.get_mut(&rat).expect("the rat");
    actor.pos = Pos::new(here.x + 2, here.y);
    actor.hp = 1000;
    actor.edit(&content).hp_base = 1000;
    *w.perception = crate::perception::Perception::compute(&w.state, &w.content, &mut w.lights);
    rat
}

fn suffers(w: &World, who: ActorId, status: &str) -> bool {
    let id = w.content.status_id(status).expect("a status");
    w.state.actors[&who].effects.has(id)
}

#[test]
fn a_spell_scroll_casts_its_spell_free_of_mana_and_teaches_it() {
    let mut w = world();
    let target = rat(&mut w);
    let at = w.state.actors[&target].pos;
    let mana = w.state.player().mana;
    // Without a cell an aimed spell is not read: no time, the scroll kept.
    let out = run(&mut w, "read:a").remove(0);
    assert!(!out.took_turn);
    assert_eq!(
        said(&w).last().map(String::as_str),
        Some("Cast it where? Name a cell: `read:a:12,5`.")
    );
    assert_eq!(count(&w, "scroll_of_magic_missile"), 2);
    let out = run(&mut w, &format!("read:a:{},{}", at.x, at.y)).remove(0);
    assert!(out.took_turn);
    assert_eq!(count(&w, "scroll_of_magic_missile"), 1, "used up");
    assert_eq!(w.state.player().mana, mana, "free of mana");
    // Magic missile never misses: 2d4 force at the scroll's level (3, the spell's own).
    let lost = 1000 - w.state.actors[&target].hp;
    assert!((2..=8).contains(&lost), "{lost}");
    let said = said(&w);
    assert!(
        said.iter().any(|m| m == "It is a scroll of magic missile."),
        "{said:?}"
    );
    // Its grimoire teaches its spell.
    let scroll = w
        .content
        .object_id("scroll_of_magic_missile")
        .expect("scroll");
    let casts = (w.content.object(scroll).read.as_ref()).and_then(Reading::spell);
    assert_eq!(casts, w.content.spell_id("magic_missile"));
    let grimoire = w.content.grimoires().of(scroll).expect("a grimoire");
    assert_eq!(w.content.object(grimoire).grimoire, casts);
}

#[test]
fn haste_read_on_oneself_makes_everything_quicker() {
    let mut w = world();
    let player = w.state.player;
    let step = w.price_of(player, ActionKind::Step);
    // A spell on oneself is read without aiming.
    let out = run(&mut w, "read:b").remove(0);
    assert!(out.took_turn);
    assert!(suffers(&w, player, "hasted"));
    assert_eq!(count(&w, "scroll_of_haste"), 0);
    assert_eq!(w.price_of(player, ActionKind::Step), (step * 75 + 99) / 100);
    assert!(said(&w).contains(&"The world slows around you.".to_string()));
}

#[test]
fn an_area_hex_falls_on_everyone_it_reaches_but_the_caster() {
    let mut w = world();
    let player = w.state.player;
    rat(&mut w);
    // Web, aimed at the cell between them: its burst of radius 1 lays webs under both, which do
    // the catching (`world/levels/web.rs`), the reader's own cell too.
    let here = w.player_pos();
    run(&mut w, &format!("read:c:{},{}", here.x + 1, here.y));
    let web = w.content.terrain_id("web");
    for x in [here.x, here.x + 1] {
        let laid = w.state.current().terrain_at(Pos::new(x, here.y));
        assert_eq!(laid, web, "a web at {x}");
    }
    let target = rat(&mut w);
    run(&mut w, &format!("read:c:{},{}", here.x + 2, here.y));
    // The web is gone (read), so Sleep: it is now c.
    assert!(suffers(&w, target, "drowsy"));
    assert!(!suffers(&w, player, "drowsy"));
}

#[test]
fn a_spell_scroll_that_kills_its_reader_is_what_killed_them() {
    let mut w = world();
    w.player_mut().hp = 1;
    let here = w.player_pos();
    // The fireball (a burst scroll) next to the reader catches them.
    run(&mut w, &format!("read:e:{},{}", here.x + 1, here.y));
    let death = w.state.death.as_ref().expect("dead");
    let scroll = w.content.object_id("scroll_of_fireball").expect("scroll");
    assert_eq!(death.cause, Some(Cause::Scroll(scroll)));
}

#[test]
fn reading_spell_scrolls_replays_and_saves_the_same() {
    let mut w = world();
    let content = w.content.clone();
    let mut replay = crate::replay::Replay::new(&w);
    let here = w.player_pos();
    let (x, y) = (here.x + 2, here.y);
    let text = format!("read:b read:a:{x},{y} wait read:c:{x},{y}");
    for action in parse_actions(&text).expect("actions") {
        w.apply(&action);
        replay.push(&action, &w);
    }
    let played = replay.run(content.clone()).expect("replays");
    assert_eq!(played.state_hash(), w.state_hash());
    let loaded = crate::save::decode(&crate::save::encode(&w), content).expect("loads");
    assert_eq!(loaded.state(), w.state());
}

#[test]
fn every_spell_comes_on_one_scroll_and_every_scroll_names_a_spell() {
    let content = builtin();
    for (i, spell) in content.spells().iter().enumerate() {
        let id = crate::content::SpellId(i as u16);
        let scrolls: Vec<&str> = (content.object_defs().iter())
            .filter(|o| o.read.as_ref().and_then(Reading::spell) == Some(id))
            .map(|o| o.id.as_str())
            .collect();
        assert_eq!(scrolls.len(), 1, "{}: {scrolls:?}", spell.id);
        let scroll = content.object(content.object_id(scrolls[0]).expect("scroll"));
        assert_eq!(
            content.item_class(scroll.class).id,
            "scrolls",
            "{}",
            spell.id
        );
        // Loot by difficulty: the lower the difficulty, the sooner and the commoner.
        assert!(scroll.frequency > 0, "{} is loot", scroll.id);
    }
    // The scroll of identify keeps its own loot (the commonest scroll, #592), whatever its
    // difficulty, and so do the calls whose difficulty the spell difficulty design §4 raised
    // past their tier (their mana given outright: a price that is not their difficulty).
    let scrolls: Vec<(u8, u8, u32, &str)> = (content.object_defs().iter())
        .filter(|o| o.id != "scroll_of_identify")
        .filter_map(|o| Some((o, content.spell(o.read.as_ref()?.spell()?))))
        .filter(|(_, s)| s.mana.is_none())
        .map(|(o, s)| (s.difficulty, o.level, o.frequency, o.id.as_str()))
        .collect();
    for lower in &scrolls {
        for higher in scrolls.iter().filter(|h| h.0 > lower.0) {
            assert!(
                lower.1 <= higher.1 && lower.2 >= higher.2,
                "{} before {}",
                lower.3,
                higher.3
            );
        }
    }
    let first = |l: u8| scrolls.iter().find(|s| s.0 == l).map(|s| s.1);
    assert!(first(9) < first(11) && first(11) < first(14) && first(14) < first(19));
}

#[test]
fn every_class_has_mana_and_its_guaranteed_spells() {
    // The full casters; every other class is a hybrid or casts nothing it is given. A spell a
    // class gives is its holder's at that level, whatever its level (the learning design §4).
    const FULL: [&str; 4] = ["druid", "priest", "witch", "wizard"];
    let content = builtin();
    let book = content.talents();
    // Mana is the race's (#2807): every race has some, so every class can cast what it is given.
    for race in &content.races().list {
        assert!(race.mana >= 1, "{} has mana", race.id);
    }
    for class in content.classes() {
        let mut spells = Vec::new();
        for (level, talent) in &class.abilities {
            let def = book.get(book.id(talent).expect("a talent"));
            for effect in &def.effects {
                let TalentEffect::Magic(MagicEffect::Spell { spell }) = effect else {
                    continue;
                };
                let s = content.spell(content.spell_id(spell).expect("a spell"));
                spells.push((*level, s.difficulty, s.kind));
            }
        }
        // A full caster: a cantrip at level 1 and at most thirteen spells in all (the spell types
        // design §8, Q13; the wizard's fewest: it starts with its spells and learns the rest from
        // grimoires, the wizard design §4, #3112; the priest's rite is the prayer,
        // docs/dev/prayer.md), the
        // druid's calls (summons, #839) counted apart: they are its pack, not its spellbook. The
        // witch's thirteenth is Soulglass (the enchanting design §6, the owner's answer 11).
        let full = FULL.contains(&class.id.as_str());
        if full {
            assert!(
                spells.iter().any(|&(l, t, _)| l == 1 && t <= 9),
                "{}'s cantrip",
                class.id
            );
            let book = (spells.iter())
                .filter(|&&(_, _, k)| k != SpellPurpose::Summon)
                .count();
            assert!((1..=13).contains(&book), "{}: {spells:?}", class.id);
        }
        // Only the casters and the hybrids have any, and a hybrid's are few (the bard's five:
        // Mend, Mesmerise, Thunderclap, Bind, Sense the quick): a class's row is a way to meet a
        // spell, not what the spell is (the spell types design §8, Q13).
        if !full {
            assert!(spells.len() <= 5, "{}: {spells:?}", class.id);
        }
    }
}
