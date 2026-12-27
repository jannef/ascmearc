//! A creature reads the scrolls it carries (`carried.rs`), by the player's own code
//! (`magic/read.rs`), choosing as it chooses a spell of its own; the player who sees it learns the
//! scroll.

use crate::action::ReadTarget;
use crate::geom::Pos;
use crate::object::Stack;
use crate::stats::Stat;
use crate::test_support::{afflict, first_of, object, run, said, scene, severity};
use crate::world::turn::plan::Plan;
use crate::world::*;

const HALL: &str = "############\n#..........#\n#..@...k...#\n#..........#\n############\n";

/// The player at `@` of `map`, a creature of type `kind` at `k`, lit at `light`, of Intelligence
/// `wits`, with no spells of its own and `pack` alone, at `hp` in a hundred of its hit points.
fn reader(
    map: &str,
    kind: &str,
    pack: &[&str],
    (hp, wits, light): (i32, u8, u8),
) -> (World, ActorId) {
    let mut w = scene(map)
        .level(&format!("ambient = [{light}, {light}, {light}, 0]"))
        .legend('k', &format!("creature = \"{kind}\""))
        .legend('g', "creature = \"goblin\"")
        .without_noticing()
        .start("hp = 400")
        .world();
    let id = first_of(&w, kind);
    let content = w.content.clone();
    let stacks = (pack.iter()).map(|p| Stack::one(object(&w, p))).collect();
    let me = w.state.actors.get_mut(&id).expect("there");
    let mut edit = me.edit(&content);
    edit.inventory.set_equipment(Default::default(), &content);
    edit.inventory.set_stacks(stacks, &content);
    let more = i32::from(wits) - i32::from(edit.stats.score(Stat::Intelligence));
    edit.stats.shift(Stat::Intelligence, more, more);
    edit.hp_base = 100;
    drop(edit);
    me.hp = me.max_hp() * hp / 100;
    *w.perception = w.computed_perception();
    (w, id)
}

/// Well, clever, and in the light.
const WELL: (i32, u8, u8) = (100, 40, 255);

/// Which of its pack `id` would read now, and at which cell.
fn chosen(w: &World, id: ActorId) -> Option<(usize, Pos)> {
    match w.magic_carried(id, w.state.player, w.player_pos())? {
        Plan::Read {
            item,
            at: ReadTarget::Cell(at),
        } => Some((item, at)),
        plan => panic!("{plan:?}"),
    }
}

fn known(w: &World, scroll: &str) -> bool {
    w.state.known_scrolls.contains(&object(w, scroll))
}

#[test]
fn a_cultist_reads_its_scroll_at_the_player_who_learns_it() {
    let (mut w, cultist) = reader(HALL, "cultist", &["scroll_of_fireball"], WELL);
    let before = w.state.player().hp;
    run(&mut w, "wait");
    assert!(w.state.player().hp < before);
    assert!(
        w.state.actors[&cultist].inventory.is_empty(),
        "read, and gone"
    );
    let lines = said(&w);
    let told = |part: &str| lines.iter().any(|l| l.contains(part));
    assert!(told("The cultist reads a scroll labelled"), "{lines:?}");
    assert!(told("It is a scroll of fireball."), "{lines:?}");
    assert!(known(&w, "scroll_of_fireball"));
}

/// What it carries, its hit points in a hundred, and which it reads, at the player or itself.
type Row<'a> = (&'a [&'a str], i32, Option<(usize, bool)>);

#[test]
fn it_reads_what_the_moment_asks_for() {
    let (fire, mend) = ("scroll_of_fireball", "scroll_of_mend");
    let (armour, light) = ("scroll_of_mage_armour", "scroll_of_light");
    let rows: &[Row<'_>] = &[
        (&[light, fire], 100, Some((1, true))),
        (&[mend, fire], 100, Some((1, true))),
        (&[fire, armour, mend], 40, Some((2, false))),
        (&[fire, armour], 100, Some((1, false))),
        (&["scroll_of_frost", fire], 100, Some((0, true))),
        (
            &[light, "scroll_of_identify", "scroll_of_restoration"],
            40,
            None,
        ),
        (&["scroll_of_blink", "scroll_of_call_familiar"], 40, None),
        (
            &["scroll_of_call_lightning", "scroll_of_pitch_fire"],
            100,
            None,
        ),
        (&["blank_scroll"], 40, None),
    ];
    for &(pack, hp, reads) in rows {
        let (w, id) = reader(HALL, "cultist", pack, (hp, 40, 255));
        let own = w.state.actors[&id].pos;
        let reads = reads.map(|(item, at_foe)| (item, if at_foe { w.player_pos() } else { own }));
        assert_eq!(chosen(&w, id), reads, "{pack:?} at {hp}");
    }
}

#[test]
fn it_burns_no_friend_and_not_itself() {
    let beside = "############\n#..........#\n#.g@...k...#\n#..........#\n############\n";
    let near = "############\n#..........#\n#..@k......#\n#..........#\n############\n";
    let (w, id) = reader(HALL, "goblin", &["scroll_of_fireball"], WELL);
    assert!(chosen(&w, id).is_some());
    let (w, _) = reader(beside, "goblin", &["scroll_of_fireball"], WELL);
    let id = (w.state.actors.values())
        .find(|a| !a.inventory.is_empty() && a.id != w.state.player)
        .expect("the reader")
        .id;
    assert_eq!(chosen(&w, id), None);
    let (w, id) = reader(near, "goblin", &["scroll_of_fireball"], WELL);
    assert_eq!(chosen(&w, id), None);
}

#[test]
fn one_that_could_not_make_it_out_or_say_it_lets_it_be() {
    let pack = &["scroll_of_fireball"];
    let (w, dull) = reader(HALL, "cultist", pack, (100, 6, 255));
    assert_eq!(chosen(&w, dull), None);
    let (w, wolf) = reader(HALL, "wolf", &["scroll_of_mage_armour"], WELL);
    assert_eq!(chosen(&w, wolf), None);
    let (mut w, id) = reader(HALL, "cultist", pack, WELL);
    afflict(&mut w, id, "silenced", 5);
    assert_eq!(chosen(&w, id), None);
}

/// After one burst it reads no other for a while, as it casts none.
#[test]
fn its_area_scrolls_are_paced() {
    let (mut w, id) = reader(
        HALL,
        "cultist",
        &["scroll_of_fireball", "scroll_of_frost"],
        WELL,
    );
    run(&mut w, "wait");
    assert_eq!(w.state.actors[&id].inventory.len(), 1);
    assert_eq!(chosen(&w, id), None);
}

#[test]
fn a_scroll_it_cannot_make_out_costs_its_turn_and_is_kept() {
    let (mut w, id) = reader(HALL, "cultist", &["scroll_of_fireball"], (100, 1, 255));
    let at = ReadTarget::Cell(w.player_pos());
    let price = w.carry_out(id, Plan::Read { item: 0, at }, &mut Vec::new());
    assert!(price > 0);
    assert_eq!(w.state.actors[&id].inventory.len(), 1);
    let lines = said(&w);
    let last = lines.last().expect("a line");
    assert!(
        last.contains("The cultist cannot make out a scroll labelled"),
        "{lines:?}"
    );
    assert!(!known(&w, "scroll_of_fireball"));
}

#[test]
fn a_reading_in_the_dark_strikes_and_teaches_nothing() {
    let (mut w, id) = reader(HALL, "cultist", &["scroll_of_spark"], (100, 40, 0));
    let at = ReadTarget::Cell(w.player_pos());
    w.carry_out(id, Plan::Read { item: 0, at }, &mut Vec::new());
    assert!(w.state.actors[&id].inventory.is_empty());
    let lines = said(&w);
    assert!(!lines.iter().any(|l| l.contains("read")), "{lines:?}");
    assert!(!known(&w, "scroll_of_spark"));
}

#[test]
fn a_scroll_of_barkskin_and_of_restoration_work_on_their_reader() {
    let (mut w, id) = reader(HALL, "cultist", &["scroll_of_barkskin"], WELL);
    run(&mut w, "wait");
    assert!(severity(&w, id, "barkskin").is_some());
    let (mut w, id) = reader(HALL, "cultist", &["scroll_of_restoration"], WELL);
    let content = w.content.clone();
    let hurt = w.state.actors.get_mut(&id).expect("there");
    hurt.edit(&content)
        .rare()
        .damage
        .take(Stat::Strength, 3, 14);
    let at = ReadTarget::Cell(w.state.actors[&id].pos);
    w.carry_out(id, Plan::Read { item: 0, at }, &mut Vec::new());
    assert_eq!(w.state.actors[&id].rare().damage.get(Stat::Strength), 0);
}
