//! Writing scrolls (the wizard design §2, #3109): anyone who knows the spell, the price, the
//! time, interruption, the check at the end, the scroll made known at its own rung, every
//! shipped spell writable, the refusals, the dumps, saves and replays.

use super::caster_tests::sp;
use crate::action::parse_actions;
use crate::check::{self, Checked};
use crate::content::{ContentFiles, Reading};
use crate::replay::Replay;
use crate::test_support::{builtin, last, rig_all_at, run};
use crate::time::Duration;
use crate::world::*;

/// The pack: a, two blank scrolls; b, a dagger.
const PACK: &str = "carry = [\"blank_scroll*2\", \"dagger\"]";

const HALL: &str = "#######\n#.....#\n#..@..#\n#.....#\n#######\n";

/// A lit hall of `map` (`@` the player, `r` a giant rat), the player with `mana` base mana and
/// `pack`, knowing Magic missile and Fireball (no talent).
fn world_with(map: &str, mana: u16, pack: &str) -> World {
    let mut files = ContentFiles::builtin();
    files.insert(
        "levels/hall.toml",
        &format!(
            "name = \"Hall\"\nambient = [255, 255, 255, 0]\nmap = '''\n{map}'''\n[legend]\n\
             \"@\" = {{ terrain = \"floor\", spawn = \"player\" }}\n\
             \"r\" = {{ terrain = \"floor\", creature = \"rat\" }}\n"
        ),
    );
    files.insert(
        "scenarios/hall.toml",
        &format!("name = \"Hall\"\nstart_level = \"hall\"\nhp = 500\nmana = {mana}\n{pack}\n"),
    );
    let content = Arc::new(Content::load(&files).expect("test content is valid"));
    let mut w = World::new(content, "hall", None).expect("world");
    let me = w.player_mut();
    me.spells
        .insert(sp("magic_missile"), crate::skills::Trained::at(10));
    me.spells
        .insert(sp("fireball"), crate::skills::Trained::at(10));
    me.mana = me.mana_base;
    w
}

fn world() -> World {
    world_with(HALL, 200, PACK)
}

fn count(w: &World, object: &str) -> u32 {
    let id = w.content.object_id(object).expect("object");
    (w.state.player().inventory.iter())
        .filter(|s| s.object == id)
        .map(|s| s.count)
        .sum()
}

fn cost(w: &World, spell: &str) -> i32 {
    let def = w.content.spell(sp(spell));
    (w.state.player().scribe_cost(&w.content, def)).expect("the study rules")
}

/// Runs `scribe:SPELL` in `w` with the check at the writing's end rigged to come out as `wanted`
/// says: the writing is run once on a copy to find the second the check is drawn at.
fn scribe_rigged(w: &mut World, spell: &str, wanted: impl Fn(Checked) -> bool) {
    let action = format!("scribe:{spell}");
    let mut probe = w.clone();
    run(&mut probe, &action);
    let at = probe.state.time.seconds();
    let def = w.content.spell(sp(spell)).clone();
    let (bonus, difficulty) = scribe_odds(w.state.player(), &w.content, &def).expect("rules");
    rig_all_at(w, at, ["scribe/check/player"], |[mut r]| {
        wanted(check::roll(&mut r, bonus, difficulty))
    });
    run(w, &action);
}

/// The study rules' `spoil_by`: a check failed by this much spoils the blank.
fn spoil_by(w: &World) -> i32 {
    w.content.study_rules().expect("rules").scribe.spoil_by
}

#[test]
fn scribing_needs_no_talent() {
    let mut w = world();
    assert!(w.state.player().rare().talents.iter().next().is_none());
    w.player_mut()
        .spells
        .insert(sp("blink"), crate::skills::Trained::at(10));
    scribe_rigged(&mut w, "blink", |c| c == Checked::Made);
    assert_eq!(count(&w, "scroll_of_blink"), 1, "{}", last(&w));
}

#[test]
fn a_failed_scribing_check_keeps_the_blank() {
    let mut w = world();
    let spoil = spoil_by(&w);
    scribe_rigged(
        &mut w,
        "magic_missile",
        |c| matches!(c, Checked::Failed { by } if by < spoil),
    );
    assert_eq!(count(&w, "blank_scroll"), 2, "{}", last(&w));
}

#[test]
fn a_badly_failed_scribing_check_spoils_the_blank() {
    let mut w = world();
    let spoil = spoil_by(&w);
    scribe_rigged(
        &mut w,
        "fireball",
        |c| matches!(c, Checked::Failed { by } if by >= spoil),
    );
    let written = count(&w, "scroll_of_fireball");
    assert_eq!((count(&w, "blank_scroll"), written), (1, 0), "{}", last(&w));
}

#[test]
fn the_price_is_the_rules_times_a_cast_of_the_spell() {
    let w = world();
    let times = i32::from(w.content.study_rules().expect("rules").scribe.mana_times);
    let me = w.state.player();
    for spell in ["fireball", "magic_missile", "identify"] {
        let def = w.content.spell(sp(spell));
        assert_eq!(
            cost(&w, spell),
            times * me.spell_cost(&w.content, def),
            "{spell}"
        );
    }
}

#[test]
fn a_scroll_is_written_in_a_studys_time_and_known() {
    let mut w = world();
    let scroll = w
        .content
        .object_id("scroll_of_magic_missile")
        .expect("scroll");
    assert!(w.lore().label(scroll).is_some(), "unknown before");
    let mana = w.state.player().mana;
    let price = cost(&w, "magic_missile");
    let started = w.state.time.seconds();
    scribe_rigged(&mut w, "magic_missile", |c| c == Checked::Made);
    // Magic missile is level 3: 100 + 3 × 20 = 160 turns, 16 minutes.
    let took = Duration::seconds(w.state.time.seconds() - started);
    assert_eq!(took, Duration::minutes(16));
    assert_eq!(w.state.player().mana, mana - price);
    assert_eq!(count(&w, "blank_scroll"), 1, "one used up");
    assert_eq!(count(&w, "scroll_of_magic_missile"), 1);
    assert!(
        w.lore().label(scroll).is_none(),
        "the writer knows what he wrote"
    );
    let said: Vec<String> = w.messages().iter().map(|m| m.display()).collect();
    assert!(
        said.contains(&"You begin to write.".to_string()),
        "{said:?}"
    );
    assert_eq!(last(&w), "You write a scroll of magic missile.");
    // It is the ordinary scroll, at its own rung (Fireball's is 1, as a found one).
    scribe_rigged(&mut w, "fireball", |c| c == Checked::Made);
    let fireball = w.content.object_id("scroll_of_fireball").expect("scroll");
    let written = (w.state.player().inventory.iter()).find(|s| s.object == fireball);
    assert!(written.is_some_and(|s| *s == crate::object::Stack::one(fireball)));
    let Some(Reading::Cast(read)) = &w.content.object(fireball).read else {
        panic!("a spell scroll");
    };
    assert_eq!(read.rungs, 1);
    assert_eq!(count(&w, "blank_scroll"), 0);
    // And it reads.
    let at = (w.state.player().inventory.iter()).position(|s| s.object == fireball);
    let text = format!("read:{}:3,1", at.expect("carried"));
    assert!(run(&mut w, &text)[0].took_turn);
}

#[test]
fn quick_study_does_not_shorten_it() {
    let mut w = world();
    w.player_mut().rare_mut().talents.take("quick_study", None);
    let out = run(&mut w, "scribe:magic_missile").remove(0);
    assert_eq!(out.elapsed, Duration::minutes(16));
}

#[test]
fn an_interruption_keeps_the_blank_and_the_mana() {
    let map = "#######\n#.....#\n#..@r.#\n#.....#\n#######\n";
    let mut w = world_with(map, 200, PACK);
    let mana = w.state.player().mana;
    let out = run(&mut w, "scribe:magic_missile").remove(0);
    assert!(out.took_turn);
    assert!(out.elapsed < Duration::minutes(16));
    assert_eq!(last(&w), "You stop writing.");
    assert_eq!(count(&w, "blank_scroll"), 2, "kept");
    assert_eq!(count(&w, "scroll_of_magic_missile"), 0);
    assert!(w.state.player().mana >= mana, "none spent");
}

#[test]
fn refusals_take_no_time_and_spend_nothing() {
    let refused = |w: &mut World, action: &str, said: &str| {
        let before = (w.state.player().mana, count(w, "blank_scroll"));
        let out = run(w, action).remove(0);
        assert!(!out.took_turn, "{action}: {}", last(w));
        assert_eq!(last(w), said, "{action}");
        let after = (w.state.player().mana, count(w, "blank_scroll"));
        assert_eq!(after, before, "{action}");
    };
    let mut w = world();
    refused(&mut w, "scribe:no_such", "There is no spell `no_such`.");
    refused(&mut w, "scribe:haste", "You do not know that spell.");
    // Too little mana for three casts of Fireball (78).
    let mut poor = world_with(HALL, 20, PACK);
    refused(
        &mut poor,
        "scribe:fireball",
        "You lack the mana to write it.",
    );
    // Nothing to write on.
    let mut bare = world_with(HALL, 200, "carry = [\"dagger\"]");
    refused(
        &mut bare,
        "scribe:fireball",
        "You have nothing to write on.",
    );
    // Raging: no mana is spent while raging.
    let mut raging = world();
    run(&mut raging, "resource:rage");
    refused(&mut raging, "scribe:fireball", "You are still raging.");
}

#[test]
fn a_blank_scroll_has_nothing_to_read() {
    let mut w = world();
    let out = run(&mut w, "read:a").remove(0);
    assert!(!out.took_turn);
    assert_eq!(last(&w), "There is nothing written on it.");
    assert_eq!(count(&w, "blank_scroll"), 2);
}

#[test]
fn every_shipped_spell_has_a_scroll_to_write() {
    let content = builtin();
    for spell in content.spells_by_difficulty() {
        let scroll = content.scroll_of(spell);
        let id = &content.spell(spell).id;
        assert!(scroll.is_some(), "{id}");
        let read = scroll.and_then(|s| content.object(s).read.as_ref());
        assert_eq!(read.and_then(Reading::spell), Some(spell), "{id}");
    }
    assert!(content.blank_scroll().is_some());
}

#[test]
fn whoever_knows_a_spell_has_scribe() {
    let mut w = world();
    let has = |w: &World| {
        (w.perception().abilities().iter()).any(|a| a.ability == crate::ability::Ability::Scribe)
    };
    assert!(has(&w), "knowing spells");
    w.player_mut().spells.clear();
    assert!(!has(&w), "knowing none");
}

#[test]
fn the_dumps_and_the_scribe_list_say_it() {
    use crate::dump::{layer_rows, parse_layers};
    let abilities = parse_layers("abilities").expect("layer")[0];
    let w = world();
    let rows = layer_rows(&w, abilities);
    assert!(
        rows.contains(&"Scribe (skill): a spell you know".to_string()),
        "{rows:?}"
    );
    let view = w.perception();
    let scribes = view.scribes();
    let mm = (scribes.iter()).find(|s| s.spell == sp("magic_missile"));
    assert_eq!(
        mm.map(|s| (s.mana, s.time)),
        Some((cost(&w, "magic_missile"), Duration::minutes(16)))
    );
    assert_eq!(view.blank_scrolls(), 2);
}

#[test]
fn writing_saves_and_replays() {
    // A level-1 wizard in the hall with its pack (two blanks) writes the spells its class gives.
    let content = world().content.clone();
    let spec: crate::character::CharacterSpec = "human,female,wizard".parse().expect("spec");
    let mut w = World::with_character(content.clone(), "hall", None, Some(&spec)).expect("world");
    let mut replay = Replay::new(&w);
    let actions = "scribe:ray_of_frost wait scribe:burning_hands";
    for action in parse_actions(actions).expect("actions") {
        w.apply(&action);
        replay.push(&action, &w);
    }
    let loaded = crate::save::decode(&crate::save::encode(&w), content.clone()).expect("loads");
    assert_eq!(loaded.state(), w.state());
    let played = replay.run(content).expect("replays");
    assert_eq!(played.state_hash(), w.state_hash());
}
