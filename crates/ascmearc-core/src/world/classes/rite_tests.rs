//! The rite (`world/classes/rite.rs`, `consecrate.rs`, `defile.rs`; the design
//! `docs/design/faithless-priest-paladin.md` §1; the spells of `docs/design/class-priest-paladin.md`
//! §7): the altar half making an altar old, the deed on every use, an old altar's lack of work,
//! bare ground, the new light, a save, anyone who knows the spell casting it, and its side.

use crate::alignment::{Alignment, Score};
use crate::content::Altar;
use crate::piety::Piety;
use crate::test_support::{run, said_text as said};
use crate::world::*;

/// A chapel with one altar at (5, 2), the player beside it at (4, 3).
const ROOM: &str = "\
###########
#.........#
#....A....#
#...@.....#
#.........#
###########
";

/// The altar.
const ALTAR: Pos = Pos::new(5, 2);

/// Makes the player a priest of `faith` (none for `None`) at score `lean`, piety 0, knowing both
/// rites (their class rows), with mana to spare.
fn devote(w: &mut World, faith: Option<&str>, lean: i32) {
    let faith = faith.map(|f| w.content.faiths().id(f).expect("a faith"));
    if let Some(faith) = faith {
        w.state.progress.piety.insert(faith, Piety::new(0));
    }
    let content = w.content.clone();
    let me = w.player_mut();
    me.rare_mut().faith = faith;
    me.rare_mut().alignment = Some(Score::new(lean));
    me.take_talent(&content, "consecrate", None);
    me.take_talent(&content, "defile", None);
    me.edit(&content).mana_base = 40;
    me.mana = 40;
}

/// The built-in files with [`ROOM`], its altar written `altar` (a legend entry), and a human of
/// `class`; no Spellcraft check after a cast (`caster_tests::files`), so the rite always goes off.
fn chapel(class: &str, altar: &str) -> World {
    let mut files = crate::world::magic::caster_tests::files();
    files.insert(
        "levels/test_chapel.toml",
        &format!(
            "name = \"Test\"\nambient = [120, 120, 120, 0]\nmap = '''\n{ROOM}'''\n\
             [legend]\n\"@\" = {{ terrain = \"floor\", spawn = \"player\" }}\n\"A\" = {altar}\n"
        ),
    );
    files.insert(
        "scenarios/test_chapel.toml",
        &format!(
            "name = \"T\"\nstart_level = \"test_chapel\"\n\
             character = {{ race = \"human\", gender = \"female\", class = \"{class}\" }}\n"
        ),
    );
    let content = Arc::new(Content::load(&files).expect("fixture content is valid"));
    World::new(content, "test_chapel", None).expect("world")
}

/// [`chapel`] with a priest of `faith` at score `lean`.
fn priest(altar: &str, faith: Option<&str>, lean: i32) -> World {
    let mut w = chapel("priest", altar);
    devote(&mut w, faith, lean);
    w
}

fn altar(w: &World) -> Option<Altar> {
    w.state.current().altar_at(ALTAR).copied()
}

/// An old altar's record.
const OLD: Altar = Altar {
    side: Alignment::Neutral,
    faith: None,
    home: false,
};

#[test]
fn consecrating_an_altar_makes_it_old() {
    // Cēaptūn's home altar, the Mynster's, at (26, 27); a priest of the Mynster below it.
    let town_altar = Pos::new(26, 27);
    let mut w = World::new(
        Arc::new(crate::world::magic::caster_tests::quiet()),
        "ceaptun",
        None,
    )
    .expect("Cēaptūn");
    devote(&mut w, Some("mynster"), 1);
    let me = w.state.player;
    w.state.actors.get_mut(&me).expect("player").pos = Pos::new(26, 28);
    w.perceive(&mut Vec::new());
    run(&mut w, "use:consecrate");
    assert_eq!(w.state.current().altar_at(town_altar).copied(), Some(OLD));
}

#[test]
fn every_altar_but_an_old_one_is_made_old_by_either_rite() {
    for (record, faith, lean, rite) in [
        (
            "{ terrain = \"altar\", faith = \"spark\" }",
            "mynster",
            1,
            "consecrate",
        ),
        (
            "{ terrain = \"altar\", faith = \"mynster\" }",
            "mynster",
            1,
            "consecrate",
        ),
        (
            "{ terrain = \"altar\", faith = \"dark\" }",
            "mynster",
            1,
            "consecrate",
        ),
        (
            "{ terrain = \"altar\", faith = \"big_ones\" }",
            "mynster",
            1,
            "consecrate",
        ),
        (
            "{ terrain = \"altar\", faith = \"howl\", home = true }",
            "dark",
            -1,
            "defile",
        ),
        (
            "{ terrain = \"altar\", faith = \"mynster\" }",
            "dark",
            -1,
            "defile",
        ),
    ] {
        let mut w = priest(record, Some(faith), lean);
        run(&mut w, &format!("use:{rite}"));
        assert_eq!(altar(&w), Some(OLD), "{record} by {rite}");
    }
}

#[test]
fn a_faithless_priest_works_the_rite() {
    let mut w = priest("{ terrain = \"altar\", faith = \"spark\" }", None, 1);
    run(&mut w, "use:consecrate");
    assert_eq!(altar(&w), Some(OLD));
}

#[test]
fn consecrating_moves_alignment_toward_good() {
    let mut w = priest(
        "{ terrain = \"altar\", faith = \"spark\" }",
        Some("mynster"),
        1,
    );
    run(&mut w, "use:consecrate");
    let shift = w.content.alignment().expect("the rules").shift.consecrate;
    assert_eq!(
        w.state.player().rare().alignment,
        Some(Score::new(1).shifted(shift))
    );
}

#[test]
fn an_old_altar_has_no_work_for_the_rite() {
    let mut w = priest(
        "{ terrain = \"altar\", side = \"unaligned\" }",
        Some("mynster"),
        1,
    );
    let (turn, mana) = (w.state.turn, w.state.player().mana);
    run(&mut w, "use:consecrate");
    assert_eq!((w.state.turn, w.state.player().mana), (turn, mana), "free");
}

#[test]
fn a_spent_altar_has_no_work_for_the_rite() {
    // Made old, it would offer the dead gods' gamble again: loot sources deplete.
    let mut w = priest("{ terrain = \"spent_altar\" }", Some("mynster"), 1);
    let (turn, mana) = (w.state.turn, w.state.player().mana);
    run(&mut w, "use:consecrate");
    assert_eq!((w.state.turn, w.state.player().mana), (turn, mana), "free");
}

#[test]
fn bare_ground_is_refused_free_to_consecrate() {
    // Defile curses it (`defile_ground_tests.rs`).
    let mut w = priest("{ terrain = \"floor\" }", Some("mynster"), 1);
    let (turn, mana) = (w.state.turn, w.state.player().mana);
    run(&mut w, "use:consecrate");
    assert!(said(&w, "There is nothing here to consecrate."));
    assert_eq!((w.state.turn, w.state.player().mana), (turn, mana), "free");
}

#[test]
fn an_altar_made_old_is_saved() {
    let mut w = priest(
        "{ terrain = \"altar\", faith = \"mynster\" }",
        Some("dark"),
        -1,
    );
    run(&mut w, "use:defile");
    let json = serde_json::to_string(&w.state).expect("saves");
    let back: WorldState = serde_json::from_str(&json).expect("loads");
    let level = &back.levels["test_chapel"];
    assert_eq!(level.altar_at(ALTAR), w.state.current().altar_at(ALTAR));
    assert_eq!(
        level.lights.get(&ALTAR),
        w.state.current().lights.get(&ALTAR)
    );
}

#[test]
fn an_altar_made_old_casts_its_new_light_when_the_rite_ends() {
    let mut w = priest(
        "{ terrain = \"altar\", faith = \"spark\" }",
        Some("mynster"),
        1,
    );
    let beside = Pos::new(5, 3);
    run(&mut w, "use:consecrate");
    let seen = w.perception().light(beside).expect("seen").rgb;
    run(&mut w, "wait");
    let settled = w.perception().light(beside).expect("seen").rgb;
    assert_eq!(seen, settled, "seen at once, not a turn later");
}

#[test]
fn an_altar_made_old_glows_as_an_old_altar() {
    let mut w = priest(
        "{ terrain = \"altar\", faith = \"spark\" }",
        Some("mynster"),
        1,
    );
    run(&mut w, "use:consecrate");
    assert_eq!(
        w.state.current().lights.get(&ALTAR).copied(),
        w.content.altar_glow(&OLD)
    );
}

/// The spell `id` known by the player as a grimoire teaches it, no talent giving it.
fn learn(w: &mut World, id: &str) {
    let spell = w.content.spell_id(id).expect("the spell");
    w.player_mut()
        .spells
        .insert(spell, crate::skills::Trained::at(10));
}

#[test]
fn a_wizard_who_learns_defile_can_cast_it() {
    let mut w = chapel("wizard", "{ terrain = \"altar\", faith = \"mynster\" }");
    let content = w.content.clone();
    learn(&mut w, "defile");
    let me = w.player_mut();
    me.rare_mut().alignment = Some(Score::new(-1));
    me.edit(&content).mana_base = 40;
    me.mana = 40;
    run(&mut w, "use:defile");
    assert_eq!(altar(&w), Some(OLD));
}

#[test]
fn the_rite_spell_is_refused_off_its_side_with_no_mana_spent() {
    let mut w = priest(
        "{ terrain = \"altar\", faith = \"mynster\" }",
        Some("mynster"),
        1,
    );
    let (turn, mana) = (w.state.turn, w.state.player().mana);
    run(&mut w, "use:defile");
    assert!(
        said(&w, "Your heart does not lean the way Defile asks."),
        "{:?}",
        w.messages()
    );
    assert_eq!((w.state.turn, w.state.player().mana), (turn, mana), "free");
}
