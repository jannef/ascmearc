//! Creature gear: the tables, the rolls, where they are made, and
//! what falls where a creature dies.

use crate::content::{Keep, LevelTemplate, ObjectId, Rarity};
use crate::gear;
use crate::kit::Pack;
use crate::magic::LootGrade;
use crate::rng::Rng;
use crate::test_support::{Scene, draws, scene};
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

/// A kobold beside the player, with a fixed kit, and past it a creature of the `plain` type, whose
/// gear is a dagger.
fn place() -> Scene {
    scene("######\n#@kp.#\n######")
        .level("ambient = [200, 200, 200, 0]")
        .legend('k', "creature = \"kobold\", carry = [\"dagger\"]")
        .legend('p', "creature = \"plain\"")
        .file("data/creatures/zz_fixtures.toml", FIXTURES)
}

static CONTENT: LazyLock<Arc<Content>> = LazyLock::new(|| place().content());

fn creature(name: &str) -> crate::content::CreatureId {
    CONTENT.creature_id(name).expect(name)
}

fn object(name: &str) -> ObjectId {
    CONTENT.object_id(name).expect(name)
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

/// A line's `magic` chance: 0 never makes its piece magic, 100 always does, unidentified as loot
/// is, and worn or wielded all the same.
#[test]
fn a_piece_is_magic_by_its_lines_chance() {
    let plain = rolled_where("plain", 5, |_| true);
    assert_eq!(plain.items[0].rarity(), Rarity::Normal);
    let charmed = rolled_where("charmed", 5, |_| true);
    let [stack] = charmed.items.as_slice() else {
        panic!("{charmed:?}");
    };
    assert!(stack.rarity() >= Rarity::Magic && !stack.is_identified());
    assert!(charmed.equipment.holds(0));
}

#[test]
fn a_piece_is_made_of_what_its_creatures_faction_favours() {
    let kobolds = "gear = { bone = 15, copper = 10, flint = 15 }";
    let place = place().edit("factions", kobolds, "gear = { copper = 100 }");
    let content = place.content();
    let plain = content.creature_id("plain").expect("plain");
    let pack = gear::roll(&content, &mut Rng::gear(1, "test"), plain, 1);
    let dagger = pack.items[0].parts(&content)[0].material;
    assert_eq!(Some(dagger), content.material_id("copper"));
}

/// What a template adds to its scores counts towards what it carries.
#[test]
fn a_creature_carries_by_its_born_scores() {
    let mighty = "[[template]]\nid = \"mighty\"\nlayer = \"blood\"\nname = \"Mighty\"\n\
        description = \"Strong.\"\nneeds = []\n\
        effects = [{ kind = \"stat\", stat = \"strength\", value = 10 }]\n\
        [template.creature]\nname = \"mighty {}\"\n";
    let content = place().file("data/templates/mighty.toml", mighty).content();
    let wears = |name| {
        let id = content.creature_id(name).expect(name);
        let pack = gear::roll(&content, &mut Rng::gear(1, "test"), id, 1);
        let plate = content.object_id("plate_armour");
        pack.items.iter().any(|s| Some(s.object) == plate)
    };
    assert!(!wears("weakling") && wears("weakling+mighty"));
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
        CONTENT.size(CONTENT.size_of(def)).carry,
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
fn gear_names_known_objects_and_draws_from_a_list() {
    for (line, why) in [
        ("racial_weapon = \"spork\"", "unknown object `spork`"),
        ("[[creature.gear]]\nchance = 5\none_of = []", "at least one"),
    ] {
        let creature = format!(
            "[[creature]]\nid = \"gremlin\"\nname = \"gremlin\"\nglyph = \"g\"\n\
             fg = \"#ffffff\"\nweight = 30000\nfaction = \"kobolds\"\n{line}\n"
        );
        let err = (place().file("data/creatures/zz_gremlin.toml", &creature)).refusal();
        assert!(err.contains(why), "{line}: {err}");
    }
}

/// `text` without its gear: the `racial_weapon` line and each `[[creature.gear]]` block (up to the
/// next blank line or block) but the gems that spells use up, without which no caster of them loads.
pub(in crate::world) fn without_gear(text: &str) -> String {
    let mut out = String::new();
    let mut gear: Option<String> = None;
    for line in text.lines().chain([""]) {
        if (line.trim().is_empty() || line.starts_with("[["))
            && let Some(block) = gear.take().filter(|b| b.contains("[\"gem:"))
        {
            out.push_str(&block);
        }
        if line == "[[creature.gear]]" {
            gear = Some(String::new());
        }
        if !line.starts_with("racial_weapon") {
            let to = gear.as_mut().unwrap_or(&mut out);
            to.push_str(line);
            to.push('\n');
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
/// carries something: the two floors.
fn armed_floor() -> (LevelTemplate, LevelTemplate) {
    let plain = scene("").rewrite("creatures", without_gear).content();
    let builtin = crate::test_support::builtin();
    let id = "depths:1";
    let (seed, with) = crate::test_support::rig_level(&builtin, ("showcase", id), None, |_, l| {
        l.creatures.iter().any(|c| !c.carry.is_empty())
    });
    let without = crate::mapgen::generate(&plain, ("showcase", seed), id, None).expect("level");
    (with, without)
}

#[test]
fn a_generated_level_is_the_same_with_or_without_creature_gear_but_the_kits() {
    // The map, its traps, secrets, loot, and creatures; a vault's fixed kit (the guard post's
    // key) stays as it is.
    let (with, without) = armed_floor();
    assert_eq!(bare(&with), bare(&without));
    let mut rolled = 0;
    for (spawn, plain) in with.creatures.iter().zip(&without.creatures) {
        assert!(!spawn.rolls_gear);
        match plain.carry.is_empty() {
            true => rolled += spawn.carry.len(),
            false => assert_eq!(spawn.carry, plain.carry),
        }
    }
    assert!(rolled > 0);
}

/// What the actor at (`x`, 1) of the place carries.
fn carries(w: &World, x: i32) -> Vec<String> {
    let id = crate::test_support::actor_at(w, x, 1);
    let pack = w.state.actors[&id].inventory.iter();
    pack.map(|s| CONTENT.object(s.object).id.clone()).collect()
}

#[test]
fn a_hand_made_levels_creatures_roll_their_gear_unless_given_a_kit() {
    let w = place().world();
    assert_eq!(carries(&w, 3), ["dagger"]);
    assert_eq!(carries(&w, 2), ["dagger"], "the kobold's kit, no spear");
}

#[test]
fn a_hand_made_levels_gear_takes_no_draw_of_the_game() {
    let bare = place()
        .file("data/creatures/zz_fixtures.toml", &without_gear(FIXTURES))
        .world();
    assert!(carries(&bare, 3).is_empty());
    assert_eq!(draws(&bare), draws(&place().world()));
}

/// The den after its kobold, given a magic dagger, died by the player's hand.
fn kill_in_the_place() -> World {
    let mut w = place().world();
    let content = w.content.clone();
    let id = w
        .state
        .actor_at("scene", Pos::new(2, 1))
        .expect("kobold")
        .id;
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
    let w = kill_in_the_place();
    let pile = w.state.current().objects_at(Pos::new(2, 1));
    let stack = pile
        .iter()
        .find(|s| s.object == dagger)
        .expect("the dagger");
    assert!(!stack.is_identified());
}
