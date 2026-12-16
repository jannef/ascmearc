//! Creature gear: the tables, the rolls, where they are made, and
//! what falls where a creature dies.

use crate::content::{ContentFiles, Keep, LevelTemplate, ObjectId, Rarity};
use crate::gear;
use crate::kit::Pack;
use crate::magic::LootGrade;
use crate::object::weight_of;
use crate::rng::Rng;
use crate::test_support::draws;
use crate::world::*;
use std::sync::{Arc, LazyLock};

/// Fixture creature types: a raider with a racial spear and lines of every kind, one that never
/// draws, plain and charmed daggers, a weakling offered plate, and a type that writes its racial
/// weapon's line itself.
const FIXTURES: &str = r##"
[[creature]]
id = "raider"
name = "raider"
glyph = "R"
fg = "#ffffff"
weight = 60000
faction = "kobolds"
stats = { strength = 14, toughness = 12 }
weapon_skills = { spears = 10 }
racial_weapon = "spear"

[[creature.gear]]
chance = 60
one_of = ["padded_coat", "leather_jerkin", "leather_cap"]

[[creature.gear]]
chance = 60
one_of = ["short_sword", "arrow*12", "dagger*2"]

[[creature.gear]]
chance = 0
one_of = ["plate_armour"]

[[creature]]
id = "plain"
name = "plain"
glyph = "P"
fg = "#ffffff"
weight = 60000
faction = "kobolds"

[[creature.gear]]
chance = 100
one_of = ["dagger"]

[[creature]]
id = "charmed"
name = "charmed"
glyph = "C"
fg = "#ffffff"
weight = 60000
faction = "kobolds"

[[creature.gear]]
chance = 100
one_of = ["dagger", "leather_cap"]
magic = 100

[[creature]]
id = "weakling"
name = "weakling"
glyph = "W"
fg = "#ffffff"
weight = 60000
faction = "kobolds"
stats = { strength = 3, toughness = 3 }

[[creature.gear]]
chance = 100
one_of = ["plate_armour"]

[[creature.gear]]
chance = 100
one_of = ["leather_cap"]

[[creature]]
id = "spearman"
name = "spearman"
glyph = "S"
fg = "#ffffff"
weight = 60000
faction = "kobolds"
weapon_skills = { spears = 10 }
racial_weapon = "spear"

[[creature.gear]]
chance = 100
one_of = ["spear"]
"##;

/// A kobold beside the player, with a fixed kit.
const DEN: &str = r##"
name = "Den"
ambient = [200, 200, 200, 0]
map = '''
######
#@k..#
######
'''
[legend]
"@" = { terrain = "floor", spawn = "player" }
"k" = { terrain = "floor", creature = "kobold", carry = ["dagger"] }
"##;

fn files() -> ContentFiles {
    let mut files = ContentFiles::builtin();
    files.insert("data/creatures/zz_fixtures.toml", FIXTURES);
    files.insert("levels/den.toml", DEN);
    files.insert(
        "scenarios/den.toml",
        "name = \"den\"\nstart_level = \"den\"\nhp = 1000\n",
    );
    files
}

static CONTENT: LazyLock<Arc<Content>> =
    LazyLock::new(|| Arc::new(Content::load(&files()).expect("valid fixtures")));

fn creature(name: &str) -> crate::content::CreatureId {
    CONTENT.creature_id(name).expect(name)
}

fn object(name: &str) -> ObjectId {
    CONTENT.object_id(name).expect(name)
}

fn roll(name: &str, seed: u64, item_level: u8) -> Pack {
    gear::roll(
        &CONTENT,
        &mut Rng::gear(seed, "test"),
        creature(name),
        item_level,
    )
}

/// The id of each stack of `pack`, with whether it is worn or wielded.
fn held(pack: &Pack) -> Vec<(String, bool)> {
    (pack.items.iter().enumerate())
        .map(|(i, s)| (CONTENT.object(s.object).id.clone(), pack.equipment.holds(i)))
        .collect()
}

#[test]
fn the_racial_weapon_is_the_first_line_unless_written() {
    let raider = &CONTENT.creature(creature("raider")).gear;
    assert_eq!(raider.racial_weapon, Some(object("spear")));
    assert_eq!(raider.lines.len(), 4);
    let first = &raider.lines[0];
    assert_eq!(
        (first.chance, first.magic),
        (crate::content::RACIAL_CHANCE, 0)
    );
    assert_eq!(first.one_of[0].0[0].object, object("spear"));
    assert_eq!(first.one_of[0].1, Keep::Wield);
    // Defaults by the object: armour worn, weapons and missiles wielded, two of what does not
    // stack carried.
    let keeps: Vec<Keep> = raider.lines[2].one_of.iter().map(|(_, k)| *k).collect();
    assert_eq!(keeps, [Keep::Wield, Keep::Wield, Keep::Carry]);
    assert!(raider.lines[1].one_of.iter().all(|(_, k)| *k == Keep::Wear));
    // A type that writes the line itself keeps its own chance.
    let spearman = &CONTENT.creature(creature("spearman")).gear;
    assert_eq!(spearman.lines.len(), 1);
    assert_eq!(spearman.lines[0].chance, 100);
}

/// `name`'s gear at item level `level` on a gear stream rigged so that the roll shows
/// `premise`.
fn rolled_where(name: &str, level: u8, premise: impl Fn(&Pack) -> bool) -> Pack {
    let mut rng = crate::test_support::rigged_stream("gear/test", |r| {
        premise(&gear::roll(&CONTENT, r, creature(name), level))
    });
    gear::roll(&CONTENT, &mut rng, creature(name), level)
}

/// Whether `pack` holds a stack of `id`.
fn holds(pack: &Pack, id: &str) -> bool {
    held(pack).iter().any(|(i, _)| i == id)
}

/// Whether the stack of `id` in `pack` is worn or wielded.
fn worn(pack: &Pack, id: &str) -> bool {
    held(pack).iter().any(|(i, on)| i == id && *on)
}

#[test]
fn the_same_gear_stream_rolls_the_same_gear() {
    assert_eq!(roll("raider", 3, 1), roll("raider", 3, 1));
}

#[test]
fn the_racial_weapon_comes_when_its_lines_chance_comes_up() {
    // Its line first: the first draw, its chance.
    let chance = u32::from(crate::content::RACIAL_CHANCE);
    let mut rng = crate::test_support::rigged_stream("gear/test", |r| r.below(100) == chance - 1);
    let pack = gear::roll(&CONTENT, &mut rng, creature("raider"), 1);
    assert!(holds(&pack, "spear"), "{:?}", held(&pack));
}

#[test]
fn no_racial_weapon_comes_when_its_lines_chance_fails() {
    let chance = u32::from(crate::content::RACIAL_CHANCE);
    let mut rng = crate::test_support::rigged_stream("gear/test", |r| r.below(100) == chance);
    let pack = gear::roll(&CONTENT, &mut rng, creature("raider"), 1);
    assert!(!holds(&pack, "spear"), "{:?}", held(&pack));
}

#[test]
fn the_racial_weapon_is_wielded() {
    let pack = rolled_where("raider", 1, |p| holds(p, "spear"));
    assert!(worn(&pack, "spear"));
}

#[test]
fn armour_rolled_is_worn() {
    for armour in ["padded_coat", "leather_jerkin", "leather_cap"] {
        let pack = rolled_where("raider", 1, |p| holds(p, armour));
        assert!(worn(&pack, armour), "{armour}");
    }
}

#[test]
fn arrows_rolled_are_wielded() {
    let pack = rolled_where("raider", 1, |p| holds(p, "arrow"));
    assert!(worn(&pack, "arrow"));
}

#[test]
fn a_second_weapon_goes_to_the_off_hand_beside_the_spear() {
    let pack = rolled_where("raider", 1, |p| {
        holds(p, "spear") && holds(p, "short_sword")
    });
    assert!(worn(&pack, "short_sword"));
}

#[test]
fn two_of_what_does_not_stack_are_carried() {
    let pack = rolled_where("raider", 1, |p| holds(p, "dagger"));
    assert!(!worn(&pack, "dagger"));
}

#[test]
fn a_line_of_chance_0_never_draws_its_piece() {
    // Whatever the stream: the line is drawn, and never comes.
    for seed in 0..20 {
        assert!(!holds(&roll("raider", seed, 1), "plate_armour"), "{seed}");
    }
}

#[test]
fn magic_comes_by_its_chance_at_the_floors_item_level() {
    for seed in 0..60 {
        let plain = roll("plain", seed, 5);
        assert!(plain.items.iter().all(|s| s.rarity() == Rarity::Normal));
        for level in [1, 8] {
            let charmed = roll("charmed", seed, level);
            let [stack] = charmed.items.as_slice() else {
                panic!("{charmed:?}");
            };
            assert!(stack.rarity() >= Rarity::Magic, "{seed} {level}: {stack:?}");
            // Unidentified, as loot is; worn or wielded all the same.
            assert!(!stack.is_identified());
            assert!(charmed.equipment.holds(0));
        }
    }
}

/// The weakling's gear on a gear stream rigged so that its plate (its first line, a sure one)
/// is drawn of its own material when `own`, else of another.
fn weakling_with_plate(own: bool) -> Pack {
    let def = CONTENT.creature(creature("weakling"));
    let plate = CONTENT.object(object("plate_armour"));
    let source = crate::variant::Source::Gear {
        level: def.level,
        faction: def.faction,
    };
    let mut rng = crate::test_support::rigged_stream("gear/test", |r| {
        r.chance(100);
        crate::variant::draw(&CONTENT, r, plate, source, 1).is_none() == own
    });
    gear::roll(&CONTENT, &mut rng, creature("weakling"), 1)
}

/// The weakling's carrying limit.
fn weaklings_limit() -> u64 {
    let def = CONTENT.creature(creature("weakling"));
    crate::burden::limit(
        def.stats.score(crate::stats::Stat::Strength),
        def.stats.score(crate::stats::Stat::Toughness),
        CONTENT.size(def.size).carry,
    )
}

#[test]
fn a_piece_that_would_overload_its_creature_is_left_out() {
    // Steel plate weighs more than the weakling can carry.
    let steel = crate::object::Stack::one(object("plate_armour"));
    assert!(steel.weight(&CONTENT) > weaklings_limit());
    let pack = weakling_with_plate(true);
    assert!(!holds(&pack, "plate_armour"), "{:?}", held(&pack));
}

#[test]
fn a_piece_left_out_takes_nothing_else_with_it() {
    let pack = weakling_with_plate(true);
    assert!(worn(&pack, "leather_cap"), "{:?}", held(&pack));
}

#[test]
fn no_roll_carries_over_its_creatures_limit() {
    // For each stream: a property of every roll.
    for name in [
        "weakling",
        "raider",
        "kobold",
        "kobold_archer",
        "kobold_shaman",
    ] {
        let def = CONTENT.creature(creature(name));
        let limit = crate::burden::limit(
            def.stats.score(crate::stats::Stat::Strength),
            def.stats.score(crate::stats::Stat::Toughness),
            CONTENT.size(def.size).carry,
        );
        for seed in 0..20 {
            let pack = roll(name, seed, 3);
            assert!(weight_of(&pack.items, &CONTENT) <= limit, "{name} {seed}");
        }
    }
}

#[test]
fn gear_names_known_objects_and_draws_from_a_list() {
    for (line, why) in [
        ("racial_weapon = \"spork\"", "unknown object `spork`"),
        ("[[creature.gear]]\nchance = 5\none_of = []", "at least one"),
    ] {
        let mut files = self::files();
        files.insert(
            "data/creatures/zz_gremlin.toml",
            &format!(
                "[[creature]]\nid = \"gremlin\"\nname = \"gremlin\"\nglyph = \"g\"\n\
                 fg = \"#ffffff\"\nweight = 30000\nfaction = \"kobolds\"\n{line}\n"
            ),
        );
        let err = Content::load(&files).expect_err(line).to_string();
        assert!(err.contains(why), "{line}: {err}");
    }
}

/// `text` without its gear: the `racial_weapon` line and each `[[creature.gear]]` block (up to
/// the next blank line).
pub(in crate::world) fn without_gear(text: &str) -> String {
    let mut out = String::new();
    let mut in_gear = false;
    for line in text.lines() {
        if in_gear {
            in_gear = !line.trim().is_empty();
            continue;
        }
        if line == "[[creature.gear]]" {
            in_gear = true;
            continue;
        }
        if !line.starts_with("racial_weapon") {
            out.push_str(line);
            out.push('\n');
        }
    }
    out
}

/// A generated level with its creatures' kits left out.
fn bare(template: &LevelTemplate) -> LevelTemplate {
    let mut bare = template.clone();
    for spawn in &mut bare.creatures {
        spawn.carry.clear();
        spawn.equipment = Default::default();
        spawn.rolls_gear = false;
    }
    bare
}

/// The Depths' first floor of the showcase's run made with the built-in content and with it
/// stripped of creature gear, on the first seed whose floor has a creature that rolls gear and
/// carries something: the seed, and the two floors.
fn armed_floor() -> (u64, LevelTemplate, LevelTemplate) {
    let mut plain = ContentFiles::builtin();
    plain.edit_table("creatures", without_gear);
    let plain = Content::load(&plain).expect("valid without gear");
    let builtin = crate::test_support::builtin();
    let id = "depths:1";
    let (seed, with) = crate::test_support::rig_level(&builtin, ("showcase", id), None, |_, l| {
        l.creatures.iter().any(|c| !c.carry.is_empty())
    });
    let without = crate::mapgen::generate(&plain, ("showcase", seed), id, None).expect("level");
    (seed, with, without)
}

#[test]
fn a_generated_level_is_the_same_with_or_without_creature_gear_but_the_kits() {
    // The map, its traps, secrets, loot, and creatures.
    let (_, with, without) = armed_floor();
    assert_eq!(bare(&with), bare(&without));
}

#[test]
fn a_generated_levels_kits_are_its_gear_stream_in_spawn_order() {
    // A vault's fixed kit (the guard post's key) stays as it is.
    let builtin = crate::test_support::builtin();
    let (seed, with, without) = armed_floor();
    let id = "depths:1";
    let mut rng = Rng::gear(seed, id);
    let mut condition = crate::gear::condition::stream(seed, id);
    for (spawn, plain) in with.creatures.iter().zip(&without.creatures) {
        assert!(!spawn.rolls_gear);
        if !plain.carry.is_empty() {
            assert_eq!(spawn.carry, plain.carry);
            continue;
        }
        let mut pack = gear::roll(&builtin, &mut rng, spawn.creature, with.item_level);
        crate::gear::condition::apply(
            &builtin,
            &mut condition,
            (spawn.creature, with.item_level, ""),
            &mut pack,
        );
        assert_eq!(
            (&pack.items, &pack.equipment),
            (&spawn.carry, &spawn.equipment)
        );
    }
}

#[test]
fn a_hand_made_levels_creatures_roll_from_their_own_stream_unless_given_a_kit() {
    let builtin = crate::test_support::builtin();
    let traps = World::new(builtin.clone(), "traps", None).expect("traps");
    let level = traps.state.current_level.clone();
    let item_level = builtin.item_level(&level);
    let kobold = builtin.creature_id("kobold").expect("kobold");
    let mut kobolds = 0;
    for actor in traps.state.actors.values() {
        if actor.creature != kobold {
            continue;
        }
        kobolds += 1;
        let key = actor.key.to_string();
        let mut rng = Rng::gear(traps.state.seed, &key);
        let mut pack = gear::roll(&builtin, &mut rng, kobold, item_level);
        let mut condition = crate::gear::condition::stream(traps.state.seed, &key);
        crate::gear::condition::apply(
            &builtin,
            &mut condition,
            (kobold, item_level, ""),
            &mut pack,
        );
        assert_eq!(
            (&pack.items, &pack.equipment),
            (&actor.inventory.to_vec(), actor.equipment())
        );
    }
    assert!(kobolds > 0);
    // The gameplay stream is the same without the tables.
    let mut plain = ContentFiles::builtin();
    plain.edit_table("creatures", without_gear);
    let plain = Arc::new(Content::load(&plain).expect("valid"));
    let bare = World::new(plain, "traps", None).expect("traps");
    assert_eq!(draws(&bare), draws(&traps));
    // A legend entry with a fixed kit keeps it: the arena's spearman, the den's dagger.
    let arena = World::new(builtin.clone(), "arena", None).expect("arena");
    for actor in arena.state.actors.values() {
        if actor.creature == kobold {
            let objects: Vec<_> = actor.inventory.iter().map(|s| s.object).collect();
            assert_eq!(objects, [builtin.object_id("spear").unwrap()]);
        }
    }
    let den = World::new(CONTENT.clone(), "den", None).expect("den");
    let k = den.state.actor_at("den", Pos::new(2, 1)).expect("kobold");
    assert_eq!(
        *k.inventory,
        [crate::object::Stack::new(object("dagger"), 1)]
    );
}

/// The den after its kobold, given a magic dagger, died by the player's hand.
fn kill_in_the_den() -> World {
    let mut w = World::new(CONTENT.clone(), "den", None).expect("den");
    let content = w.content.clone();
    let id = w.state.actor_at("den", Pos::new(2, 1)).expect("kobold").id;
    let mut rng = Rng::stream(1, "test");
    let dagger =
        crate::test_support::made(&CONTENT, &mut rng, object("dagger"), 1, 3, LootGrade::Magic);
    assert!(dagger.rarity() >= Rarity::Magic && !dagger.is_identified());
    w.edit_actor(id)
        .expect("kobold")
        .inventory
        .set_stacks(vec![dagger], &content);
    let (player, time) = (w.state.player, w.state.time);
    w.dies(id, Some(player), None, time, &mut Vec::new());
    w
}

#[test]
fn what_a_kill_drops_falls_unidentified() {
    let dagger = object("dagger");
    let w = kill_in_the_den();
    let pile = w.state.current().objects_at(Pos::new(2, 1));
    let stack = pile
        .iter()
        .find(|s| s.object == dagger)
        .expect("the dagger");
    assert!(!stack.is_identified());
}

#[test]
fn an_armed_kobold_aims_by_its_spear_and_its_rank() {
    let content = crate::test_support::builtin();
    // #1169: no flat to-hit; the spear's skill rank brings the blow to `L/4` (to `L/4 + 1`).
    let arena = World::new(content.clone(), "arena", None).expect("arena");
    let kobold = content.creature_id("kobold").expect("kobold");
    let k = (arena.state.actors.values())
        .find(|a| a.creature == kobold)
        .expect("an arena kobold");
    assert!(k.weapon_item(&content).is_some(), "it wields its spear");
    let spears = content.weapon_skills().id("spears").expect("spears");
    assert!(k.weapon_skills.value(spears) >= 1, "a rank in spears");
    let strength = k.effective_stats().modifier(crate::stats::Stat::Strength);
    let aim = k.melee(&content).to_hit - strength;
    let level = content.creature(kobold).level;
    let mark = i32::from(level / 4);
    assert!(
        (mark..=mark + 1).contains(&aim),
        "to-hit {aim} at level {level}"
    );
}
