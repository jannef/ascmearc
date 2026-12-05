//! The rite (`world/classes/rite.rs`, `consecrate.rs`, `defile.rs`; the design
//! `docs/design/faithless-priest-paladin.md` §1): who holds which rite (the sign of the
//! alignment), the altar half making an altar old, the deed on every use, an old altar's lack of
//! work, bare ground, an interrupted rite, the new light, and a save.

use crate::ability::Ability;
use crate::alignment::{Alignment, Score};
use crate::content::{Altar, ClassActive, ContentFiles};
use crate::piety::Piety;
use crate::test_support::{CONTENT, run, said_text as said};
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

/// Makes the player a priest of `faith` (none for `None`) at score `lean`, piety 0, holding both
/// rites (each had by its side only), with mana to spare.
fn devote(w: &mut World, faith: Option<&str>, lean: i32) {
    let faith = faith.map(|f| w.content.faiths().id(f).expect("a faith"));
    if let Some(faith) = faith {
        w.state.progress.piety.insert(faith, Piety::new(0));
    }
    let me = w.player_mut();
    me.faith = faith;
    me.alignment = Some(Score::new(lean));
    me.talents.take("consecrate", None);
    me.talents.take("defile", None);
    me.mana_base = 40;
    me.mana = 40;
}

/// The built-in content with [`ROOM`], its altar written `altar` (a legend entry), and a human
/// priest of `faith` at score `lean`.
fn priest(altar: &str, faith: Option<&str>, lean: i32) -> World {
    let mut files = ContentFiles::builtin();
    files.insert(
        "levels/test_chapel.toml",
        &format!(
            "name = \"Test\"\nambient = [120, 120, 120, 0]\nmap = '''\n{ROOM}'''\n\
             [legend]\n\"@\" = {{ terrain = \"floor\", spawn = \"player\" }}\n\"A\" = {altar}\n"
        ),
    );
    files.insert(
        "scenarios/test_chapel.toml",
        "name = \"T\"\nstart_level = \"test_chapel\"\n\
         character = { race = \"human\", gender = \"female\", class = \"priest\" }\n",
    );
    let content = Arc::new(Content::load(&files).expect("fixture content is valid"));
    let mut w = World::new(content, "test_chapel", None).expect("world");
    devote(&mut w, faith, lean);
    w
}

fn had(w: &World, active: ClassActive) -> bool {
    Ability::Class(active).had_by(w.state.player(), &w.content)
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
fn a_priest_at_0_holds_neither_rite() {
    let w = priest("{ terrain = \"floor\" }", Some("mynster"), 0);
    assert_eq!(
        (
            had(&w, ClassActive::Consecrate),
            had(&w, ClassActive::Defile)
        ),
        (false, false)
    );
}

#[test]
fn a_priest_of_the_mynster_at_minus_1_holds_defile_not_consecrate() {
    let w = priest("{ terrain = \"floor\" }", Some("mynster"), -1);
    assert_eq!(
        (
            had(&w, ClassActive::Consecrate),
            had(&w, ClassActive::Defile)
        ),
        (false, true)
    );
}

#[test]
fn consecrating_an_altar_makes_it_old() {
    // Cēaptūn's home altar, the Mynster's, at (26, 27); a priest of the Mynster below it.
    let town_altar = Pos::new(26, 27);
    let mut w = World::new(CONTENT.clone(), "ceaptun", None).expect("Cēaptūn");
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
        w.state.player().alignment,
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
fn an_interrupted_defile_takes_nothing() {
    let mut w = priest(
        "{ terrain = \"altar\", faith = \"mynster\" }",
        Some("dark"),
        -1,
    );
    let before = altar(&w);
    let start = w.state.time;
    // A rat comes into view twenty seconds into the rite.
    let rat = w.content.creature_id("rat").expect("rat");
    let corpse = w.content.corpse_of(rat).expect("corpse");
    let at = Pos::new(8, 3);
    (w.state.current_mut()).set_pile(at, vec![crate::object::Stack::corpse(corpse, start)]);
    w.state.current_mut().risings.push(crate::world::Rising {
        at: start + crate::time::Duration::seconds(20),
        pos: at,
        from: rat,
        into: rat,
    });
    run(&mut w, "use:defile");
    assert!(
        said(&w, "A giant rat comes into view; you break off the rite."),
        "{:?}",
        w.messages()
    );
    assert_eq!(altar(&w), before, "still the Mynster's");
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
