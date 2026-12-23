//! Writing scrolls (#2801 §2): anyone who knows the spell, the price, the time, interruption, the
//! check at the end, the scroll made and known, the refusals, the dumps, saves and replays.

use crate::check::{self, Checked};
use crate::stats::Stat;
use crate::test_support::{
    act, carried, last, learn, object, refuses, rig_all_at, run, said_in_order, scene, spell_id,
};
use crate::time::Duration;
use crate::world::*;

/// The pack: a, two blank scrolls; b, a dagger.
const PACK: &str = "carry = [\"blank_scroll*2\", \"dagger\"]";

const HALL: &str = "#######\n#.....#\n#..@..#\n#.....#\n#######\n";

/// A lit hall of `map` (`@` the player, `r` a giant rat), the player with `mana` base mana and
/// `pack`, knowing Magic missile and Fireball (no talent).
fn world_with(map: &str, mana: u16, pack: &str) -> World {
    let mut w = scene(map)
        .legend('r', "creature = \"rat\"")
        .start(&format!("hp = 500\nmana = {mana}\n{pack}"))
        .world();
    learn(&mut w, "magic_missile");
    learn(&mut w, "fireball");
    let me = w.player_mut();
    me.mana = me.mana_base;
    w
}

fn world() -> World {
    world_with(HALL, 200, PACK)
}

fn cost(w: &World, spell: &str) -> i32 {
    let def = w.content.spell(spell_id(spell));
    w.state.player().scribe_cost(&w.content, def)
}

/// Runs `scribe:SPELL` in `w` with the check at the writing's end rigged to come out as `wanted`
/// says: the writing is run once on a copy to find the second the check is drawn at.
fn scribe_rigged(w: &mut World, spell: &str, wanted: impl Fn(Checked) -> bool) {
    let action = format!("scribe:{spell}");
    let mut probe = w.clone();
    run(&mut probe, &action);
    let at = probe.state.time.seconds();
    let def = w.content.spell(spell_id(spell)).clone();
    let (bonus, difficulty) = scribe_odds(w.state.player(), &w.content, &def);
    rig_all_at(w, at, ["scribe/check/player"], |[mut r]| {
        wanted(check::roll(&mut r, bonus, difficulty))
    });
    run(w, &action);
}

/// The time the Scribe list gives for writing `spell`.
fn listed_time(w: &World, spell: &str) -> Duration {
    let list = w.perception().scribes();
    let row = list.iter().find(|s| s.spell == spell_id(spell));
    row.expect("listed").time
}

/// The study rules' `spoil_by`: a check failed by this much spoils the blank.
fn spoil_by(w: &World) -> i32 {
    w.content.study_rules().scribe.spoil_by
}

#[test]
fn scribing_needs_no_talent() {
    let mut w = world();
    assert!(w.state.player().rare().talents.iter().next().is_none());
    learn(&mut w, "blink");
    scribe_rigged(&mut w, "blink", |c| c == Checked::Made);
    assert_eq!(carried(&w, "scroll_of_blink"), 1, "{}", last(&w));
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
    assert_eq!(carried(&w, "blank_scroll"), 2, "{}", last(&w));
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
    let written = carried(&w, "scroll_of_fireball");
    assert_eq!(
        (carried(&w, "blank_scroll"), written),
        (1, 0),
        "{}",
        last(&w)
    );
}

#[test]
fn the_price_is_the_rules_times_a_cast_of_the_spell() {
    let w = world();
    let times = i32::from(w.content.study_rules().scribe.mana_times);
    let me = w.state.player();
    for spell in ["fireball", "magic_missile", "identify"] {
        let def = w.content.spell(spell_id(spell));
        assert_eq!(
            cost(&w, spell),
            times * me.spell_cost(&w.content, def),
            "{spell}"
        );
    }
}

#[test]
fn a_scroll_is_written_in_its_listed_time_and_known() {
    let mut w = world();
    let scroll = object(&w, "scroll_of_magic_missile");
    assert!(w.lore().label(scroll).is_some(), "unknown before");
    let mana = w.state.player().mana;
    let mind = |w: &World| w.state.player().rare().stat_marks[Stat::Intelligence];
    let marks = mind(&w);
    let (price, time) = (cost(&w, "magic_missile"), listed_time(&w, "magic_missile"));
    let started = w.state.time.seconds();
    scribe_rigged(&mut w, "magic_missile", |c| c == Checked::Made);
    let took = Duration::seconds(w.state.time.seconds() - started);
    assert_eq!(took, time);
    assert_eq!(w.state.player().mana, mana - price);
    assert_eq!(mind(&w), marks + 1, "a scroll written trains");
    assert_eq!(carried(&w, "blank_scroll"), 1, "one used up");
    assert_eq!(carried(&w, "scroll_of_magic_missile"), 1);
    assert!(
        w.lore().label(scroll).is_none(),
        "the writer knows what they wrote"
    );
    said_in_order(
        &w,
        "You begin to write.",
        "You write a scroll of magic missile.",
    );
}

#[test]
fn a_harder_spell_takes_longer_to_write() {
    let w = world();
    assert!(listed_time(&w, "fireball") > listed_time(&w, "magic_missile"));
}

#[test]
fn what_is_written_is_the_ordinary_scroll_and_reads() {
    let mut w = world();
    scribe_rigged(&mut w, "fireball", |c| c == Checked::Made);
    let fireball = object(&w, "scroll_of_fireball");
    let at = (w.state.player().inventory.iter()).position(|s| s.object == fireball);
    let at = at.expect("written");
    let written = &w.state.player().inventory[at];
    assert!(*written == crate::object::Stack::one(fireball));
    assert!(act(&mut w, &format!("read:{at}:3,1")).took_turn);
}

#[test]
fn quick_study_does_not_shorten_it() {
    let mut w = world();
    let time = listed_time(&w, "magic_missile");
    w.player_takes("quick_study", None);
    assert_eq!(act(&mut w, "scribe:magic_missile").elapsed, time);
}

#[test]
fn an_interruption_keeps_the_blank_and_the_mana() {
    let map = "#######\n#.....#\n#..@r.#\n#.....#\n#######\n";
    let mut w = world_with(map, 200, PACK);
    let mana = w.state.player().mana;
    let time = listed_time(&w, "magic_missile");
    let out = act(&mut w, "scribe:magic_missile");
    assert!(out.took_turn);
    assert!(out.elapsed < time);
    assert_eq!(last(&w), "You stop writing.");
    assert_eq!(carried(&w, "blank_scroll"), 2, "kept");
    assert_eq!(carried(&w, "scroll_of_magic_missile"), 0);
    assert!(w.state.player().mana >= mana, "none spent");
}

#[test]
fn refusals_take_no_time_and_spend_nothing() {
    let mut raging = world();
    run(&mut raging, "resource:rage");
    for (mut w, spell, line) in [
        (world(), "no_such", "There is no spell `no_such`."),
        (world(), "haste", "You do not know that spell."),
        // Too little mana for three casts of it.
        (
            world_with(HALL, 20, PACK),
            "fireball",
            "You lack the mana to write it.",
        ),
        (
            world_with(HALL, 200, "carry = [\"dagger\"]"),
            "fireball",
            "You have nothing to write on.",
        ),
        // No mana is spent while raging.
        (raging, "fireball", "You are still raging."),
    ] {
        refuses(&mut w, format!("scribe:{spell}"), line);
    }
}

#[test]
fn a_blank_scroll_has_nothing_to_read() {
    refuses(&mut world(), "read:a", "There is nothing written on it.");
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
    let missile = (scribes.iter()).find(|s| s.spell == spell_id("magic_missile"));
    assert_eq!(missile.map(|s| s.mana), Some(cost(&w, "magic_missile")));
    assert_eq!(view.blank_scrolls(), 2);
}

#[test]
fn writing_saves_and_replays() {
    // A level-1 wizard in the hall with its pack (two blanks) writes the spells its class gives.
    let content = world().content.clone();
    let spec: crate::character::CharacterSpec = "human,wizard".parse().expect("spec");
    let w = World::with_character(content, "scene", None, Some(&spec)).expect("world");
    crate::test_support::replays_and_saves(w, "scribe:ray_of_frost wait scribe:burning_hands");
}
