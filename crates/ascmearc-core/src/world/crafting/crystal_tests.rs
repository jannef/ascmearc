//! Magic crystals in play (docs/design/enchanting.md §5, §10; `world/crafting/crystal.rs`): consuming one
//! through `eat` (the mana capped at the maximum, `[consume] marks` Willpower marks a crystal,
//! the step toward evil diminishing, from the floor too, the rare materials refused with no
//! time, a replay), and salvage's affix checks (a crystal of the affix's colour by the check,
//! unidentified magic's too, unnamed, Enchanting's mark, a rare material now and then from a
//! deep rare).

use crate::action::{Meal, parse_actions};
use crate::alignment::Score;
use crate::content::{ContentFiles, ObjectId, Rarity};
use crate::magic::{Affix, Magic};
use crate::object::Stack;
use crate::replay::Replay;
use crate::skills::{SkillId, Trained};
use crate::stats::{PerStat, Stat, Stats};
use crate::test_support::plain_marks;
use crate::test_support::{said_text as said, texts};
use crate::world::crafting::rigged::{natural_for, rig_naturals};
use crate::world::*;
use std::sync::LazyLock;

const ROOM: &str = "\
#######
#.....#
#.@c..#
#.....#
#######
";

static FIXTURE: LazyLock<Arc<Content>> = LazyLock::new(|| {
    let mut files = ContentFiles::builtin();
    files.insert(
        "levels/test_crystal.toml",
        &format!(
            "name = \"Test\"\nambient = [120, 120, 120, 0]\nmap = '''\n{ROOM}'''\n\
             [legend]\n\"@\" = {{ terrain = \"floor\", spawn = \"player\" }}\n\
             \"c\" = {{ terrain = \"floor\", objects = [\"crystal_blue\", \"crystal_blue\"] }}\n"
        ),
    );
    files.insert(
        "scenarios/test_crystal.toml",
        "name = \"T\"\nstart_level = \"test_crystal\"\n\
         character = { race = \"human\", gender = \"female\", class = \"commoner\" }\n",
    );
    Arc::new(Content::load(&files).expect("fixture content is valid"))
});

/// A human commoner alone in a room, carrying nothing, every score 10, `seed` their fate.
fn world(seed: u64) -> World {
    let mut w = World::new(FIXTURE.clone(), "test_crystal", Some(seed)).expect("world");
    let content = w.content.clone();
    let me = w.player_mut();
    me.edit(&content).hp_base = 1000;
    me.hp = 1000;
    me.edit(&content).inventory.set_stacks(Vec::new(), &content);
    me.edit(&content)
        .inventory
        .set_equipment(Default::default(), &content);
    me.edit(&content).stats = Stats::new(PerStat::splat(10), PerStat::splat(10));
    me.rare_mut().alignment = Some(Score::new(0));
    w
}

fn object(w: &World, id: &str) -> ObjectId {
    w.content.object_id(id).expect(id)
}

fn give(w: &mut World, id: &str, count: u32) {
    let content = w.content.clone();
    let stack = Stack::new(object(w, id), count);
    w.edit_player().inventory.push(stack, &content);
}

fn count(w: &World, id: &str) -> u32 {
    let o = object(w, id);
    (w.state.player().inventory.iter())
        .filter(|s| s.object == o)
        .map(|s| s.count)
        .sum()
}

fn enchanting(w: &World) -> SkillId {
    w.content.skill_id("enchanting").expect("enchanting")
}

fn eat(w: &mut World, at: usize) {
    w.apply(&Action::Eat(Meal::Pack(at)));
}

#[test]
fn a_crystal_consumed_gives_mana_to_the_maximum_willpower_marks_and_a_step_toward_evil() {
    let mut w = world(1);
    plain_marks(&mut w);
    give(&mut w, "crystal_red", 2);
    w.edit_player().mana_base = 10;
    let max = w.state.player().max_mana();
    assert!(max > 6, "room for the crystal's mana: {max}");
    w.player_mut().mana = 0;
    let marks = w.state.player().rare().stat_marks[Stat::Willpower];
    let per = (w.content.crystals()).expect("crystals").consume_marks;
    assert!(per > 1, "more than one mark a crystal: {per}");
    let before = w.state.time;
    eat(&mut w, 0);
    assert!(
        said(
            &w,
            "You crush the red crystal and drink what is in it. Something of it stays."
        ),
        "{:?}",
        texts(&w)
    );
    assert!(w.state.time > before, "a turn");
    assert_eq!(w.state.player().mana, 6);
    assert_eq!(
        w.state.player().rare().stat_marks[Stat::Willpower],
        marks + i32::from(per)
    );
    assert_eq!(w.state.player().rare().alignment, Some(Score::new(-20)));
    assert_eq!(count(&w, "crystal_red"), 1);
    // Never past the maximum, never refused for a full pool; the last one leaves the pack.
    w.player_mut().mana = max - 2;
    eat(&mut w, 0);
    assert_eq!(w.state.player().mana, max);
    assert_eq!(count(&w, "crystal_red"), 0);
    assert!(w.state.player().inventory.is_empty());
}

#[test]
fn a_crystal_is_consumed_from_the_floor_too() {
    let mut w = world(6);
    w.apply(&Action::Move(Dir::E));
    let here = w.player_pos();
    let blue = object(&w, "crystal_blue");
    let on_floor = |w: &World| -> u32 {
        (w.state.current().objects_at(here).iter())
            .filter(|s| s.object == blue)
            .map(|s| s.count)
            .sum()
    };
    assert_eq!(on_floor(&w), 2);
    w.apply(&Action::Eat(Meal::Floor(0)));
    assert!(
        said(
            &w,
            "You crush the blue crystal and drink what is in it. Something of it stays."
        ),
        "{:?}",
        texts(&w)
    );
    assert_eq!(on_floor(&w), 1);
}

#[test]
fn the_step_toward_evil_diminishes_for_the_wicked() {
    let mut w = world(2);
    give(&mut w, "crystal_black", 1);
    w.player_mut().rare_mut().alignment = Some(Score::new(-900));
    eat(&mut w, 0);
    let after = w.state.player().rare().alignment.expect("score").value();
    assert!((-920..-900).contains(&after), "{after}");
}

#[test]
fn the_rare_materials_are_no_crystals_and_are_not_consumed() {
    let mut w = world(3);
    give(&mut w, "heart_crystal", 1);
    give(&mut w, "soul_fetter", 1);
    give(&mut w, "crystal_gold", 1);
    let crystal: Vec<bool> = {
        let view = w.perception();
        (view.inventory().iter())
            .map(|s| view.is_crystal(s))
            .collect()
    };
    assert_eq!(
        crystal,
        [false, false, true],
        "the Consume list offers the gold alone"
    );
    let before = w.state.time;
    eat(&mut w, 0);
    eat(&mut w, 1);
    eat(&mut w, 7);
    assert_eq!(w.state.time, before);
    assert!(said(&w, "You carry no such thing."), "{:?}", texts(&w));
    let refused = (texts(&w).iter())
        .filter(|t| t.starts_with("You cannot consume"))
        .count();
    assert_eq!(refused, 2, "{:?}", texts(&w));
    assert_eq!(w.state.player().rare().alignment, Some(Score::new(0)));
}

#[test]
fn eating_a_crystal_replays() {
    // As the scenario starts: two blue crystals lie east of the player.
    let mut w = World::new(FIXTURE.clone(), "test_crystal", Some(5)).expect("world");
    let mut replay = Replay::new(&w);
    let start = w.state.player().inventory.len();
    for action in parse_actions("move:E pickup").expect("actions") {
        w.apply(&action);
        replay.push(&action, &w);
    }
    let at = (w.state.player().inventory.iter())
        .position(|s| s.object == object(&w, "crystal_blue"))
        .expect("picked up");
    assert_eq!(count(&w, "crystal_blue"), 2, "{start}");
    let text = crate::action::position_text(at);
    for action in parse_actions(&format!("eat:{text} wait eat:{text}")).expect("actions") {
        w.apply(&action);
        replay.push(&action, &w);
    }
    assert_eq!(count(&w, "crystal_blue"), 0, "{:?}", texts(&w));
    let (verified, divergence) = replay.play(FIXTURE.clone()).expect("replays");
    assert_eq!(divergence, None);
    assert_eq!(verified.state_hash(), w.state_hash());
}

/// A steel long sword of `rarity` at item level `level` with these affixes (id, tier).
fn sword(w: &World, rarity: Rarity, level: u8, affixes: &[(&str, u8)], known: bool) -> Stack {
    let magic = Magic {
        rarity,
        level,
        affixes: (affixes.iter())
            .map(|&(id, tier)| Affix {
                id: id.into(),
                tier,
                value: 1,
            })
            .collect(),
        name: (rarity == Rarity::Rare).then(|| "Grim Bite".into()),
        identified: known,
        carried: 0,
        curse_known: false,
        unique: None,
    };
    Stack::with_magic(object(w, "long_sword"), 1, magic)
}

/// Salvages what `make` makes with fate `seed`, Enchanting at `skill`, and `rig` rigging the
/// draws it makes (handed the stack): the world after, done.
fn salvage(
    seed: u64,
    skill: Option<u16>,
    make: impl Fn(&World) -> Stack,
    rig: impl FnOnce(&mut World, &Stack),
) -> World {
    let mut w = world(seed);
    let content = w.content.clone();
    plain_marks(&mut w);
    if let Some(value) = skill {
        let s = enchanting(&w);
        let mut all: Vec<(SkillId, Trained)> = w.state.player().skills.iter().collect();
        all.push((
            s,
            Trained {
                value: u8::try_from(value).unwrap_or(u8::MAX),
                marks: 0,
            },
        ));
        w.edit_player().skills = all.into_iter().collect();
    }
    let stack = make(&w);
    w.edit_player().inventory.push(stack.clone(), &content);
    rig(&mut w, &stack);
    w.apply(&Action::Salvage { item: 0 });
    w
}

/// The seconds a salvage takes: its draws are made as they are up.
fn salvage_seconds(w: &World) -> u64 {
    u64::from(w.craft_seconds(w.content.salvage().expect("salvage").seconds))
}

/// Rigs salvage's affix checks on `stack`'s affixes to come to `margins`, in affix order.
fn rig_affixes<const N: usize>(w: &mut World, stack: &Stack, margins: [i32; N]) {
    let c = w.content.clone();
    let rules = c.enchanting().expect("enchanting");
    let modifier = w.craft_check(rules.stat, rules.skill);
    let affixes = &stack.magic().expect("magic").affixes;
    let naturals: [i32; N] = std::array::from_fn(|i| {
        natural_for(margins[i], modifier, rules.salvage_against(&affixes[i]))
    });
    let seconds = salvage_seconds(w);
    rig_naturals(w, seconds, "crystal/salvage/player", naturals);
}

/// A Flaming long sword of the Bear, of item level 5, `known` or not, salvaged untrained with its
/// two affix checks rigged to `margins`.
fn salvage_flaming_bear(known: bool, margins: [i32; 2]) -> World {
    let affixes = [("flaming", 2), ("of_the_bear", 1)];
    salvage(
        0,
        None,
        |w| sword(w, Rarity::Magic, 5, &affixes, known),
        |w, s| rig_affixes(w, s, margins),
    )
}

#[test]
fn an_affix_whose_check_is_made_is_a_crystal_of_its_colour() {
    let w = salvage_flaming_bear(true, [0, -1]);
    let all = texts(&w);
    assert!(
        said(&w, "You take the Flaming long sword of the Bear apart."),
        "{all:?}"
    );
    assert!(
        said(&w, "You catch its Flaming magic in a red crystal."),
        "{all:?}"
    );
    assert!(
        said(&w, "Its magic of the Bear goes out unread."),
        "{all:?}"
    );
    assert_eq!(count(&w, "crystal_red"), 1);
}

#[test]
fn an_affix_whose_check_fails_goes_out_unread() {
    let w = salvage_flaming_bear(true, [-1, 0]);
    let all = texts(&w);
    assert!(said(&w, "Its Flaming magic goes out unread."), "{all:?}");
    assert!(
        said(&w, "You catch its magic of the Bear in a red crystal."),
        "{all:?}"
    );
    assert_eq!(count(&w, "crystal_red"), 1);
}

/// Unidentified, the same checks catch the same crystals, and the lines name nothing.
#[test]
fn unidentified_magic_caught_gives_its_crystals_unnamed() {
    let w = salvage_flaming_bear(false, [0, 0]);
    let all = texts(&w);
    assert!(
        said(&w, "You catch some of its magic in a red crystal."),
        "{all:?}"
    );
    assert!(!said(&w, "Some of its magic goes out unread."), "{all:?}");
    assert!(
        !all.iter()
            .any(|t| t.contains("Flaming") || t.contains("Bear")),
        "nothing named: {all:?}"
    );
    assert_eq!(count(&w, "crystal_red"), 2);
}

#[test]
fn unidentified_magic_lost_goes_out_unnamed() {
    let w = salvage_flaming_bear(false, [-1, -1]);
    let all = texts(&w);
    assert!(said(&w, "Some of its magic goes out unread."), "{all:?}");
    assert!(
        !said(&w, "You catch some of its magic in a red crystal."),
        "{all:?}"
    );
    assert!(
        !all.iter()
            .any(|t| t.contains("Flaming") || t.contains("Bear")),
        "nothing named: {all:?}"
    );
    assert_eq!(count(&w, "crystal_red"), 0);
}

#[test]
fn a_salvage_with_affix_checks_marks_the_trained_enchanter() {
    let w = salvage(
        9,
        Some(10),
        |w| sword(w, Rarity::Magic, 5, &[("flaming", 2)], true),
        |_, _| {},
    );
    let s = enchanting(&w);
    assert_eq!(w.state.player().skills.get(s).map(|t| t.marks), Some(1));
}

/// A Rare long sword of item level `level`, salvaged untrained, its rare material's chance
/// draw rigged to come up (`comes`) or not, and its pick to name the first material.
fn salvage_rare(level: u8, comes: bool) -> World {
    let affixes = [("flaming", 2), ("of_the_bear", 1)];
    salvage(
        0,
        None,
        |w| sword(w, Rarity::Rare, level, &affixes, true),
        |w, _| {
            let rare = w.content.crystals().expect("crystals").rare.clone();
            let label = "crystal/rare_salvage/player";
            let at = w.state.time.seconds() + salvage_seconds(w);
            crate::test_support::rig_all_at(w, at, [label, label], |[mut c, mut pick]| {
                c.chance(u32::from(rare.salvage_chance)) == comes
                    && pick.index(rare.materials.len()) == 0
            });
        },
    )
}

/// The rare materials left, counted.
fn rare_left(w: &World) -> u32 {
    count(w, "heart_crystal") + count(w, "soul_fetter")
}

#[test]
fn a_rare_of_the_salvage_level_leaves_a_rare_material_when_its_chance_comes_up() {
    let level = FIXTURE.crystals().expect("crystals").rare.salvage_level;
    assert_eq!(level, 20);
    let w = salvage_rare(level, true);
    let first = FIXTURE.crystals().expect("crystals").rare.materials[0];
    assert_eq!(count(&w, &FIXTURE.object(first).id), 1);
    assert_eq!(rare_left(&w), 1);
}

#[test]
fn a_rare_whose_chance_fails_leaves_no_rare_material() {
    let w = salvage_rare(20, false);
    assert_eq!(rare_left(&w), 0);
}

#[test]
fn below_the_salvage_level_a_rare_never_leaves_a_rare_material() {
    let w = salvage_rare(19, true);
    assert_eq!(rare_left(&w), 0);
}
