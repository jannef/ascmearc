//! Sacrifice (`world/faith/sacrifice.rs`; the design `docs/design/sacrifice.md` §2.1 step 1,
//! §2.2, its K2 tests): the order (an offering beats an ailment and worship), each row key and a
//! faith's row over its side's, the worth of gold, copper, and a stack, piety stopped at the
//! play range and the strain at 0, unwanted, unique, and quest things left, nothing taken at
//! the other side's or an old altar, the Big Ones at both sides' altars, what Pray says.

use crate::alignment::Score;
use crate::content::ContentFiles;
use crate::object::Stack;
use crate::piety::Piety;
use crate::test_support::{english_of, said_text as said};
use crate::world::*;

/// A chapel with one altar at [`ALTAR`], the player beside it at (4, 3).
const ROOM: &str = "\
###########
#.........#
#....A....#
#...@.....#
#.........#
###########
";

pub(super) const ALTAR: Pos = Pos::new(5, 2);

/// The content `files` with [`ROOM`], its altar written `altar`.
fn chapel(files: &mut ContentFiles, altar: &str) {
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
         character = { race = \"human\", gender = \"female\", class = \"warrior\" }\n",
    );
}

/// A world of `files` in [`ROOM`], a human female warrior of faith `faith` at Neutral with
/// `piety` with it, unhurt (nothing to pray for), no strain.
pub(super) fn world_of(mut files: ContentFiles, altar: &str, faith: &str, piety: i32) -> World {
    chapel(&mut files, altar);
    let content = Arc::new(Content::load(&files).expect("fixture content is valid"));
    let mut w = World::new(content, "test_chapel", None).expect("world");
    let faith = w.content.faiths().id(faith).expect("a faith");
    let me = w.player_mut();
    me.rare_mut().faith = Some(faith);
    me.rare_mut().alignment = Some(Score::new(0));
    me.hp_base = 1000;
    let max = w.state.player().max_hp(&w.content);
    w.player_mut().hp = max;
    w.state.progress.prayer = None;
    w.state.progress.piety.insert(faith, Piety::new(piety));
    w
}

pub(super) fn at(altar: &str, faith: &str, piety: i32) -> World {
    world_of(ContentFiles::builtin(), altar, faith, piety)
}

/// An altar of `side`, unnamed (`unaligned`: an old altar).
pub(super) fn side(side: &str) -> String {
    format!("{{ terrain = \"altar\", side = \"{side}\" }}")
}

/// An altar of faith `faith` (#2808: a prayer is answered only at one's own faith's).
pub(super) fn own(faith: &str) -> String {
    format!("{{ terrain = \"altar\", faith = \"{faith}\" }}")
}

pub(super) fn piety(w: &World) -> i32 {
    w.piety_score(w.state.player().rare().faith.expect("a faith"))
}

pub(super) fn stack(w: &World, id: &str, count: u32) -> Stack {
    Stack::new(w.content.object_id(id).expect(id), count)
}

/// Lays `stacks` on the altar, in place of what lay there.
pub(super) fn lay_stacks(w: &mut World, stacks: Vec<Stack>) {
    w.state.current_mut().set_pile(ALTAR, stacks);
}

/// Lays stacks of the objects `what` (id, count) on the altar.
pub(super) fn lay(w: &mut World, what: &[(&str, u32)]) {
    let stacks = (what.iter()).map(|&(id, n)| stack(w, id, n)).collect();
    lay_stacks(w, stacks);
}

/// The objects lying on the altar, by id.
pub(super) fn on_altar(w: &World) -> Vec<String> {
    (w.state.current().objects_at(ALTAR).iter())
        .map(|s| w.content.object(s.object).id.clone())
        .collect()
}

/// Prays once; returns the seconds it took.
pub(super) fn pray(w: &mut World) -> u64 {
    let before = w.state.time;
    w.apply(&Action::Pray);
    w.state.time.since(before).as_seconds()
}

pub(super) fn hurt(w: &mut World) {
    let max = w.state.player().max_hp(&w.content);
    w.player_mut().hp = max / 2;
}

pub(super) fn healed(w: &World) -> bool {
    let me = w.state.player();
    me.hp == me.max_hp(&w.content)
}

pub(super) fn rules(w: &World) -> crate::content::SacrificeRules {
    (w.content.piety())
        .and_then(|p| p.sacrifice.clone())
        .expect("[sacrifice]")
}

pub(super) fn strain(w: &mut World, value: u16) {
    w.state.progress.prayer = Some(super::pray::Strain {
        value,
        at: w.state.time,
        pace: None,
    });
}

#[test]
fn coin_on_your_altar_is_taken_and_buys_piety_at_face_value() {
    let mut w = at(&own("mynster"), "mynster", 0);
    let gold = rules(&w).gold as i32;
    assert_eq!(gold, 10, "from the file");
    lay(&mut w, &[("gold_coin", 500)]);
    assert!(pray(&mut w) > 0, "a prayer's time");
    assert!(on_altar(&w).is_empty(), "consumed");
    assert_eq!(piety(&w), 500 / gold);
    assert!(said(&w, "Your offering is taken, gladly."), "50 or more");
    assert!(!said(&w, "You worship."), "the offering, not the worship");
    assert_eq!(w.state.progress.worship, None);
    assert_eq!(w.state.progress.prayer, None, "no strain added");
    // A smaller one, in the dark's words: 49 gold buys 4.
    let mut w = at(&own("howl"), "howl", 0);
    lay(&mut w, &[("gold_coin", 49)]);
    pray(&mut w);
    assert!(said(&w, "The dark takes what you brought."));
    assert!(!said(&w, "The dark takes it, and wants more."));
    assert_eq!(piety(&w), 4, "rounded down");
}

#[test]
fn copper_counts_at_its_rate_not_its_shop_value() {
    let mut w = at(&own("mynster"), "mynster", 0);
    let copper = stack(&w, "copper_coin", 100);
    assert_eq!(copper.value(&w.content), 0, "worth nothing to a shop");
    let per = rules(&w).coins[&copper.object];
    assert_eq!(per, 10, "from the file");
    lay_stacks(&mut w, vec![copper]);
    pray(&mut w);
    assert!(on_altar(&w).is_empty());
    assert_eq!(piety(&w), 1, "100 copper is 10 gold, a point");
    // 99 copper and 1 gold: 10.9 gold, still a point.
    let mut w = at(&own("mynster"), "mynster", 0);
    lay(&mut w, &[("copper_coin", 99), ("gold_coin", 1)]);
    pray(&mut w);
    assert_eq!(piety(&w), 1);
}

#[test]
fn an_offering_comes_before_the_prayer_and_the_worship() {
    let mut w = at(&own("mynster"), "mynster", 0);
    hurt(&mut w);
    lay(&mut w, &[("gold_coin", 100)]);
    pray(&mut w);
    assert!(!healed(&w), "the offering, not the prayer");
    assert!(!said(&w, "You kneel and pray."));
    assert_eq!(piety(&w), 10);
    // Pray again to ask.
    pray(&mut w);
    assert!(healed(&w));
}

#[test]
fn a_thing_by_its_class_at_its_value_and_a_faiths_row_over_its_sides() {
    // The Spark takes worked steel: a long sword at its value.
    let mut w = at(&own("spark"), "spark", 0);
    let sword = stack(&w, "long_sword", 1);
    let value = sword.value(&w.content) as i32;
    lay_stacks(&mut w, vec![sword]);
    pray(&mut w);
    assert!(on_altar(&w).is_empty());
    assert_eq!(piety(&w), value / 10);
    // The Hearth takes food at 200 percent.
    let mut w = at(&own("hearth"), "hearth", 0);
    let apples = stack(&w, "apple", 50);
    let value = apples.value(&w.content) as i32;
    lay_stacks(&mut w, vec![apples]);
    pray(&mut w);
    assert_eq!(piety(&w), value * 2 / 10);
    // The Reckoner's coin row, 200, over the wicked base's 100.
    let mut w = at(&own("reckoner"), "reckoner", 0);
    lay(&mut w, &[("gold_coin", 100)]);
    pray(&mut w);
    assert_eq!(piety(&w), 20);
    let content = &w.content;
    let table = (content.piety())
        .and_then(|p| p.table(w.state.player().rare().faith?))
        .expect("a table");
    let coins = content.item_class_id("coins").expect("coins");
    assert_eq!(table.offerings.classes.get(&coins), Some(&200));
}

#[test]
fn what_your_god_does_not_want_stays_where_it_lies() {
    // Gold and a sword at the Mynster's: the gold taken, the sword left, with a line.
    let mut w = at(&own("mynster"), "mynster", 0);
    lay(&mut w, &[("long_sword", 1), ("gold_coin", 100)]);
    pray(&mut w);
    assert_eq!(on_altar(&w), ["long_sword"]);
    assert!(said(&w, "Some of it lies untouched."));
    assert_eq!(piety(&w), 10);
    // Only the sword: no offering, the worship goes ahead, the sword untouched.
    let mut w = at(&own("mynster"), "mynster", 0);
    lay(&mut w, &[("long_sword", 1)]);
    pray(&mut w);
    assert_eq!(on_altar(&w), ["long_sword"]);
    assert!(said(&w, "You worship."));
    assert!(!said(&w, "Your offering is taken."));
}

#[test]
fn a_unique_and_a_quests_thing_are_never_taken() {
    // A unique sword at the Spark's, beside gold.
    let mut w = at(&own("spark"), "spark", 0);
    let unique = w
        .content
        .unique("widowmaker")
        .expect("widowmaker")
        .stack
        .clone();
    let gold = stack(&w, "gold_coin", 100);
    lay_stacks(&mut w, vec![unique, gold]);
    pray(&mut w);
    assert_eq!(on_altar(&w).len(), 1, "the unique left");
    assert!(w.state.current().objects_at(ALTAR)[0].is_unique());
    assert_eq!(piety(&w), 10, "the gold alone");
    // A thing a quest asks for, at a god that takes its kind of thing.
    let probe = at(&own("mynster"), "mynster", 0);
    let quest = *probe
        .quest_objects()
        .iter()
        .next()
        .expect("a quest's object");
    let id = probe.content.object(quest).id.clone();
    let mut files = ContentFiles::builtin();
    files.replace_in_table(
        "faiths",
        "offerings = [{ class = \"potions\" }, { class = \"light_sources\" }]",
        &format!("offerings = [{{ object = \"{id}\" }}]"),
    );
    let mut w = world_of(files, &own("mynster"), "mynster", 0);
    assert!(w.quest_objects().contains(&quest));
    lay_stacks(&mut w, vec![Stack::new(quest, 1)]);
    pray(&mut w);
    assert_eq!(on_altar(&w), [id], "left");
    assert!(said(&w, "You worship."));
}

#[test]
fn an_offering_eases_the_strain_and_stops_at_the_ends() {
    // 1000 gold: 100 piety, 100 strain eased.
    let mut w = at(&own("mynster"), "mynster", 0);
    strain(&mut w, 300);
    lay(&mut w, &[("gold_coin", 1000)]);
    pray(&mut w);
    assert_eq!(piety(&w), 100);
    assert_eq!(w.strain_now(), 200);
    // Never below 0.
    let mut w = at(&own("mynster"), "mynster", 0);
    strain(&mut w, 50);
    lay(&mut w, &[("gold_coin", 1000)]);
    pray(&mut w);
    assert_eq!(w.strain_now(), 0);
    // Piety never past the play range.
    let mut w = at(&own("mynster"), "mynster", 4990);
    lay(&mut w, &[("gold_coin", 1000)]);
    pray(&mut w);
    assert_eq!(piety(&w), 5000);
}

#[test]
fn a_god_that_does_not_hear_you_still_takes_your_offering() {
    let mut w = at(&own("mynster"), "mynster", -150);
    lay(&mut w, &[("gold_coin", 200)]);
    pray(&mut w);
    assert!(on_altar(&w).is_empty());
    assert_eq!(piety(&w), -130);
    assert!(said(&w, "Your offering is taken."));
}

#[test]
fn nothing_is_taken_at_the_other_sides_altar_or_an_old_one() {
    let mut w = at(&own("dark"), "mynster", 400);
    lay(&mut w, &[("gold_coin", 100)]);
    pray(&mut w);
    assert!(said(&w, "Your god sees where you kneel."), "heresy");
    assert_eq!(on_altar(&w), ["gold_coin"]);
    let mut w = at(&side("unaligned"), "mynster", 0);
    lay(&mut w, &[("gold_coin", 100)]);
    pray(&mut w);
    assert!(!said(&w, "Your offering is taken."));
    assert_eq!(on_altar(&w), ["gold_coin"]);
}

#[test]
fn the_big_ones_take_coin_and_food_only_at_their_own_altar() {
    // Their own crude altar answers in its kind's face, the alien one (data/altars.toml, #2887;
    // it was the dark's before).
    let mut w = at(&own("big_ones"), "big_ones", 0);
    lay(&mut w, &[("gold_coin", 100), ("long_sword", 1)]);
    pray(&mut w);
    assert!(said(&w, "Your offering is gone. The air tastes of tin."));
    assert_eq!(piety(&w), 10);
    assert_eq!(on_altar(&w), ["long_sword"], "no base, no steel");
    // Any other faith's altar is not theirs (#2808): nothing taken.
    let mut w = at(&own("mynster"), "big_ones", 0);
    lay(&mut w, &[("gold_coin", 100)]);
    pray(&mut w);
    assert!(said(&w, "This is not your god's altar."));
    assert_eq!(piety(&w), 0);
    assert_eq!(on_altar(&w), ["gold_coin"]);
}

#[test]
fn pray_says_offerings_lie_on_the_altar() {
    let text = |w: &World| (w.perception().pray_place()).map(|m| english_of(w.content(), &m));
    let mut w = at(&own("mynster"), "mynster", -15);
    lay(&mut w, &[("gold_coin", 5)]);
    assert_eq!(text(&w).as_deref(), Some("Offerings lie on the altar."));
    // Only what it does not take: the clause as before.
    lay(&mut w, &[("long_sword", 1)]);
    assert_eq!(text(&w).as_deref(), Some("You may worship here."));
}

#[test]
fn a_run_that_offers_saves_and_loads_the_same() {
    let mut w = at(&own("mynster"), "mynster", 0);
    lay(&mut w, &[("gold_coin", 100), ("long_sword", 1)]);
    pray(&mut w);
    let json = serde_json::to_string(w.state()).expect("serializes");
    let state = serde_json::from_str(&json).expect("loads");
    let back = World::from_state(w.content.clone(), state).expect("restores");
    assert_eq!(back.state_hash(), w.state_hash());
    assert_eq!(on_altar(&back), ["long_sword"]);
}
