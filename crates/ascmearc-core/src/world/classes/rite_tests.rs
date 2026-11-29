//! The rite's first slice (`world/classes/rite.rs`, `defile.rs`; the design
//! `docs/design/defile.md` §3, §5.1, §5.2, R1): who holds which rite, the standing gate for both,
//! a spent altar woken for each side, a flip within the side free and without a deed (a home
//! altar keeping its mark), the priest's own altar refused free, Defile refused with no altar,
//! an interrupted rite, and a save.

use crate::ability::Ability;
use crate::alignment::{Alignment, Score};
use crate::content::{Altar, ClassActive, ContentFiles};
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

/// The built-in content with [`ROOM`], its altar written `altar` (a legend entry), and a human
/// priest of `faith` at Neutral, piety 0 with it, who holds both rites (each had by its side
/// only) with mana to spare.
fn priest(altar: &str, faith: &str) -> World {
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
    let faith = id(&w, faith);
    w.state.progress.piety.insert(faith, Piety::new(0));
    let me = w.player_mut();
    me.faith = Some(faith);
    me.alignment = Some(Score::new(0));
    me.talents.take("consecrate", None);
    me.talents.take("defile", None);
    me.mana_base = 40;
    me.mana = 40;
    w
}

fn id(w: &World, faith: &str) -> crate::content::FaithId {
    w.content.faiths().id(faith).expect("a faith")
}

fn had(w: &World, active: ClassActive) -> bool {
    Ability::Class(active).had_by(w.state.player(), &w.content)
}

fn score(w: &World) -> i32 {
    w.state.player().alignment.map_or(0, i32::from)
}

fn piety(w: &World, faith: &str) -> i32 {
    let f = id(w, faith);
    (w.state.progress.piety.get(&f)).map_or(0, |p| p.value())
}

fn altar(w: &World) -> Option<Altar> {
    w.state.current().altar_at(ALTAR).copied()
}

#[test]
fn each_priest_holds_the_rite_of_their_side_only() {
    let w = priest("{ terrain = \"floor\" }", "dark");
    assert!(had(&w, ClassActive::Defile));
    assert!(!had(&w, ClassActive::Consecrate));
    let talents: Vec<String> = (w.perception().own_talents().iter())
        .map(|t| t.name.clone())
        .collect();
    assert!(talents.contains(&"Defile".to_string()), "{talents:?}");
    assert!(!talents.contains(&"Consecrate".to_string()), "{talents:?}");
    let w = priest("{ terrain = \"floor\" }", "mynster");
    assert!(had(&w, ClassActive::Consecrate));
    assert!(!had(&w, ClassActive::Defile));
    // A wicked priest's `use:consecrate` is no ability of theirs: refused, no time.
    let mut w = priest("{ terrain = \"spent_altar\" }", "dark");
    let turn = w.state.turn;
    run(&mut w, "use:consecrate");
    assert_eq!(w.state.turn, turn);
    assert_eq!(altar(&w), None);
    // The priest's level table gives both at 9; the paladin's only Consecrate.
    let table = |class: &str| -> Vec<(u8, String)> {
        w.content.class(class).expect("a class").abilities.clone()
    };
    let priest = table("priest");
    assert!(priest.contains(&(9, "consecrate".to_string())));
    assert!(priest.contains(&(9, "defile".to_string())));
    let paladin = table("paladin");
    assert!(paladin.iter().any(|(_, t)| t == "consecrate"));
    assert!(!paladin.iter().any(|(_, t)| t == "defile"));
}

#[test]
fn a_spent_altar_is_woken_for_either_side() {
    for (faith, side, rite, line, piety_worth, shift) in [
        (
            "mynster",
            Alignment::Good,
            "consecrate",
            "The altar is the Mynster's now.",
            10,
            100,
        ),
        (
            "dark",
            Alignment::Evil,
            "defile",
            "The altar is the Dark's now.",
            8,
            -100,
        ),
    ] {
        let mut w = priest("{ terrain = \"spent_altar\", faith = \"spark\" }", faith);
        let (start, mana) = (w.state.time, w.state.player().mana);
        run(&mut w, &format!("use:{rite}"));
        assert!(said(&w, line), "{faith}: {:?}", w.messages());
        assert!(w.state.time.since(start) >= crate::time::Duration::minutes(1));
        assert_eq!(w.state.player().mana, mana - 15);
        let taken = altar(&w).expect("a record");
        assert_eq!(
            taken,
            Altar {
                side,
                faith: Some(id(&w, faith)),
                home: false,
            }
        );
        let level = w.state.current();
        assert_eq!(level.terrain_at(ALTAR), w.content.terrain_id("altar"));
        assert_eq!(
            level.lights.get(&ALTAR).copied(),
            w.content.altar_glow(&taken)
        );
        // The deed: piety by the side's table, alignment by `dedicated_good` / `dedicated_evil`.
        assert_eq!(piety(&w, faith), piety_worth, "{faith}");
        assert_eq!(score(&w), shift, "{faith}");
        // Their own church's now: refused free.
        let (turn, mana) = (w.state.turn, w.state.player().mana);
        run(&mut w, &format!("use:{rite}"));
        assert_eq!((w.state.turn, w.state.player().mana), (turn, mana));
    }
}

#[test]
fn an_old_altar_is_taken_by_either_rite_as_before() {
    // Until the priced rows (R2), an unspent old altar is taken as a spent one is.
    let mut w = priest("{ terrain = \"altar\", side = \"unaligned\" }", "dark");
    run(&mut w, "use:defile");
    assert!(said(&w, "You begin the dark rite."));
    assert!(said(&w, "The altar is the Dark's now."));
    assert_eq!(altar(&w).map(|a| a.side), Some(Alignment::Evil));
    assert!(score(&w) < 0, "a wicked deed");
}

#[test]
fn a_flip_within_the_side_is_free_of_deeds_and_keeps_a_home_altar_home() {
    for (record, faith, rite) in [
        (
            "{ terrain = \"altar\", side = \"good\" }",
            "mynster",
            "consecrate",
        ),
        (
            "{ terrain = \"altar\", faith = \"spark\" }",
            "mynster",
            "consecrate",
        ),
        (
            "{ terrain = \"altar\", faith = \"howl\", home = true }",
            "dark",
            "defile",
        ),
        ("{ terrain = \"altar\", side = \"evil\" }", "dark", "defile"),
    ] {
        let mut w = priest(record, faith);
        let before = altar(&w).expect("a record");
        let piety_before = piety(&w, faith);
        run(&mut w, &format!("use:{rite}"));
        let after = altar(&w).expect("a record");
        assert_eq!(
            after,
            Altar {
                side: before.side,
                faith: Some(id(&w, faith)),
                home: before.home,
            },
            "{record}"
        );
        assert_eq!(score(&w), 0, "no deed: {record}");
        assert_eq!(piety(&w, faith), piety_before, "no deed: {record}");
    }
}

#[test]
fn the_other_sides_altar_and_bare_ground_are_refused_free() {
    // The attempt across the sides is R2's, cursing the ground R3's.
    for (record, faith, rite, line) in [
        (
            "{ terrain = \"altar\", side = \"good\" }",
            "dark",
            "defile",
            "There is nothing here to defile.",
        ),
        (
            "{ terrain = \"altar\", faith = \"dark\" }",
            "mynster",
            "consecrate",
            "There is nothing here to consecrate.",
        ),
        (
            "{ terrain = \"floor\" }",
            "dark",
            "defile",
            "There is nothing here to defile.",
        ),
    ] {
        let mut w = priest(record, faith);
        let before = altar(&w);
        let (turn, mana) = (w.state.turn, w.state.player().mana);
        run(&mut w, &format!("use:{rite}"));
        assert!(said(&w, line), "{record}");
        assert_eq!((w.state.turn, w.state.player().mana), (turn, mana), "free");
        assert_eq!(altar(&w), before);
    }
}

#[test]
fn the_rite_is_answered_from_heard_whatever_the_alignment() {
    for (faith, rite, unheard) in [
        (
            "mynster",
            "consecrate",
            "You pray, but the Light does not know you.",
        ),
        ("dark", "defile", "The dark does not know you."),
    ] {
        // Piety -1 (Unheard): the faith's `unheard` words, a cast's time, no mana, nothing done.
        let mut w = priest("{ terrain = \"spent_altar\" }", faith);
        let f = id(&w, faith);
        w.state.progress.piety.insert(f, Piety::new(-1));
        let (turn, mana) = (w.state.turn, w.state.player().mana);
        run(&mut w, &format!("use:{rite}"));
        assert!(said(&w, unheard), "{faith}: {:?}", w.messages());
        assert_eq!((w.state.turn, w.state.player().mana), (turn + 1, mana));
        assert_eq!(altar(&w), None);
        // At 0 (Heard) it is answered, and alignment bars nothing: a Callous priest of the
        // Mynster consecrates, a Kind priestess of the Dark defiles.
        w.state.progress.piety.insert(f, Piety::new(0));
        let band = if faith == "mynster" { -200 } else { 200 };
        w.player_mut().alignment = Some(Score::new(band));
        run(&mut w, &format!("use:{rite}"));
        assert_eq!(altar(&w).and_then(|a| a.faith), Some(f), "{faith}");
    }
}

#[test]
fn an_interrupted_defile_takes_nothing() {
    let mut w = priest("{ terrain = \"spent_altar\" }", "dark");
    let mana = w.state.player().mana;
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
    assert_eq!(altar(&w), None, "cold");
    assert_eq!(w.state.player().mana, mana - 15, "the mana is spent");
}

#[test]
fn a_defiled_altar_is_saved() {
    let mut w = priest("{ terrain = \"spent_altar\" }", "dark");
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
fn a_flipped_altar_casts_its_new_light_when_the_rite_ends() {
    for (record, faith, rite) in [
        (
            "{ terrain = \"altar\", faith = \"spark\" }",
            "mynster",
            "consecrate",
        ),
        (
            "{ terrain = \"altar\", faith = \"howl\" }",
            "dark",
            "defile",
        ),
    ] {
        let mut w = priest(record, faith);
        let beside = Pos::new(5, 3);
        let before = w.perception().light(beside).expect("seen").rgb;
        run(&mut w, &format!("use:{rite}"));
        let taken = altar(&w).expect("a record");
        let glow = w.content.altar_glow(&taken);
        assert_eq!(
            w.state.current().lights.get(&ALTAR).copied(),
            glow,
            "{rite}"
        );
        let seen = w.perception().light(beside).expect("seen").rgb;
        assert_ne!(seen, before, "{rite}: the old glow is gone");
        run(&mut w, "wait");
        let settled = w.perception().light(beside).expect("seen").rgb;
        assert_eq!(seen, settled, "{rite}: seen at once, not a turn later");
    }
}
