//! The utility affixes' hooks (docs/design/affixes-systems.md §6): a
//! worn `door_kick` joins the kick's Strength, `dig_percent` the work a turn, `hunger` the pace
//! of hunger, `trap_damage` the cut of a trap's blow (with Trap sense at most 75 % off), and
//! `disease_check` every disease check. Each applies unidentified, stops when taken off, and
//! works on a creature's gear where the rules read a creature at all. The affixes here are
//! fixtures (in the shipped files' categories, with values of their own), beside the shipped
//! Hobnailed, Delving, of Sustenance, of Wariness, and of Health. The pick-axe is a base item
//! (`tool`): loot rolls it magic from item level 3, while the hand-placed ones stay normal.

use crate::action::parse_actions;
use crate::character::CharacterSpec;
use crate::content::{ContentFiles, ItemKind};
use crate::damage::Damage;
use crate::magic::describe;
use crate::magic::{Affix, LootGrade, Magic, Numbers, Rarity, may_roll};
use crate::rng::Rng;
use crate::stats::Stat;
use crate::world::creatures::fixture_factions::make_peace;
use crate::world::*;

// A lit cellar: the player beside packed earth (E) to dig, a kobold standing by.
const CELLAR: &str = r##"
name = "Cellar"
ambient = [255, 255, 255, 0]
map = '''
#######
#@E...#
#.....#
#k....#
#######
'''
[legend]
"@" = { terrain = "floor", spawn = "player" }
"E" = "packed_earth"
"k" = { terrain = "floor", creature = "kobold" }
"##;

/// One fixture affix file: `id` with `effect` on `bases`, a single tier of `value`, in the
/// shipped affix's `category` (every affix of one effect names one).
fn affix(kind: &str, id: &str, effect: &str, category: &str, bases: &str, value: i32) -> String {
    format!(
        "[[{kind}]]\nid = \"{id}\"\nname = \"{id}\"\neffect = \"{effect}\"\n\
         category = \"{category}\"\nbases = [{bases}]\n\
         tiers = [{{ level = 1, min = {value}, max = {value} }}]\n"
    )
}

fn files() -> ContentFiles {
    let mut files = ContentFiles::builtin();
    make_peace(&mut files);
    let fixtures = [
        (
            "prefix",
            "zz_hobnailed",
            "door_kick",
            "kick",
            "\"boots\"",
            4,
        ),
        (
            "prefix",
            "zz_delving",
            "dig_percent",
            "digging",
            "\"tool\"",
            50,
        ),
        (
            "suffix",
            "zz_sustenance",
            "hunger",
            "hunger",
            "\"ring\"",
            30,
        ),
        (
            "suffix",
            "zz_wariness",
            "trap_damage",
            "traps",
            "\"boots\"",
            40,
        ),
        (
            "suffix",
            "zz_health",
            "disease_check",
            "disease",
            "\"ring\"",
            3,
        ),
    ];
    for (kind, id, effect, category, bases, value) in fixtures {
        let text = affix(kind, id, effect, category, bases, value);
        files.insert(&format!("data/affixes/{id}.toml"), &text);
    }
    files.insert("levels/affix_cellar.toml", CELLAR);
    files.insert(
        "scenarios/affix_cellar.toml",
        "name = \"Cellar\"\nstart_level = \"affix_cellar\"\nhp = 100\n\
         stats = { strength = 10 }\n",
    );
    files
}

static CONTENT: std::sync::LazyLock<Arc<Content>> =
    std::sync::LazyLock::new(|| Arc::new(Content::load(&files()).expect("test content is valid")));

/// A human warrior in the cellar.
fn world() -> World {
    let spec: CharacterSpec = "human,male,warrior".parse().expect("a character");
    World::with_character(CONTENT.clone(), "affix_cellar", Some(7), Some(&spec)).expect("world")
}

fn run(w: &mut World, actions: &str) -> Outcome {
    let mut last = Outcome::default();
    for action in parse_actions(actions).expect("actions parse") {
        last = w.apply(&action);
    }
    last
}

/// One `object` of magic with affix `id` (tier 1, `value`), identified or not.
fn magic(object: &str, id: &str, value: i32, identified: bool) -> Stack {
    let magic = Magic {
        rarity: Rarity::Magic,
        level: 1,
        affixes: vec![Affix {
            id: id.into(),
            tier: 1,
            value,
        }],
        name: None,
        identified,
        carried: 0,
        curse_known: false,
        unique: None,
    };
    Stack::with_magic(CONTENT.object_id(object).expect("object"), 1, magic)
}

/// Actor `who` puts `stack` on in `slot` (as the dev tests do: no time).
fn wear(w: &mut World, who: ActorId, slot: &str, stack: Stack) {
    let content = w.content().clone();
    let actor = w.state.actors.get_mut(&who).expect("actor");
    actor.edit(&content).inventory.push(stack, &content);
    let item = actor.inventory.len() - 1;
    let slot = content.slot_id(slot).expect("slot");
    let taken = crate::equipment::slots_taken(&content, actor.inventory[item].object, slot);
    for &s in &taken {
        if let Some(other) = actor.equipment().get(s) {
            actor.edit(&content).inventory.take_off(other, &content);
        }
    }
    actor
        .edit(&content)
        .inventory
        .put_on(&taken, item, &content);
}

fn kobold(w: &World) -> ActorId {
    // The one actor here besides the player.
    let id = (w.state.actors.keys().copied()).find(|&id| id != w.state.player);
    id.expect("the kobold")
}

#[test]
fn hobnailed_boots_kick_as_if_stronger_and_stop_when_taken_off() {
    let mut w = world();
    let me = w.state.player;
    let bare = w.kick_force();
    wear(
        &mut w,
        me,
        "feet",
        magic("leather_boots", "zz_hobnailed", 4, false),
    );
    assert_eq!(
        w.kick_force(),
        bare + 4,
        "unidentified, it works all the same"
    );
    w.player_takes("lockbreaker", None);
    assert_eq!(w.kick_force(), bare + 4 + 6, "with Lockbreaker's term");
    run(&mut w, "remove:feet");
    assert_eq!(w.kick_force(), bare + 6, "taken off, it stops");
}

#[test]
fn a_delving_pick_axe_digs_faster() {
    let dig = |pick: Stack| {
        let mut w = world();
        w.learn_mining();
        let me = w.state.player;
        wear(&mut w, me, "tool", pick);
        run(&mut w, "dig:E").elapsed.as_seconds()
    };
    let plain = dig(Stack::one(CONTENT.object_id("pick_axe").expect("pick")));
    let delving = dig(magic("pick_axe", "zz_delving", 50, false));
    assert!(plain > 0);
    assert_eq!(
        delving,
        plain * 2 / 3,
        "half again the work a turn: two thirds the time"
    );
}

#[test]
fn a_ring_of_sustenance_slows_hunger_and_keeps_the_pace_above_zero() {
    let mut w = world();
    let me = w.state.player;
    let before = w.hunger_percent();
    wear(
        &mut w,
        me,
        "left_ring",
        magic("gold_ring", "zz_sustenance", 30, false),
    );
    assert_eq!(w.hunger_percent(), before * 70 / 100);
    let mut w = world();
    wear(
        &mut w,
        me,
        "left_ring",
        magic("gold_ring", "zz_sustenance", 100, true),
    );
    wear(
        &mut w,
        me,
        "right_ring",
        magic("gold_ring", "zz_sustenance", 100, true),
    );
    assert_eq!(w.hunger_percent(), 1, "the pace stays at least 1");
}

/// What a trap's 20 piercing damage takes from `who`, given hit points enough that nothing of it
/// is cut short by dying (a human's own are fewer since #2807).
fn trapped(w: &mut World, who: ActorId) -> i32 {
    let content = w.content.clone();
    let trap = w.content().trap_id("arrow").expect("a trap");
    let kind = w.content().damage_type_id("piercing");
    if let Some(actor) = w.state.actors.get_mut(&who) {
        actor.edit(&content).hp_base += 100;
        actor.hp += 100;
    }
    let hp = w.state.actors[&who].hp;
    let at = w.state.actors[&who].pos;
    w.trap_hurts(
        trap,
        who,
        (at, false),
        Damage::new(20, kind),
        &mut Vec::new(),
    );
    hp - w.state.actors[&who].hp
}

#[test]
fn boots_of_wariness_soften_traps_capped_with_trap_sense() {
    let mut w = world();
    let me = w.state.player;
    assert_eq!(trapped(&mut w, me), 20);
    let mut w = world();
    wear(
        &mut w,
        me,
        "feet",
        magic("leather_boots", "zz_wariness", 40, false),
    );
    assert_eq!(trapped(&mut w, me), 12, "40 % less");
    let mut w = world();
    w.player_takes("trap_sense", None);
    assert_eq!(trapped(&mut w, me), 10, "Trap sense alone: half");
    wear(
        &mut w,
        me,
        "feet",
        magic("leather_boots", "zz_wariness", 40, false),
    );
    assert_eq!(
        trapped(&mut w, me),
        5,
        "90 % off capped at 75: a trap always hurts"
    );
}

#[test]
fn a_kobold_in_boots_of_wariness_is_hurt_less_by_traps() {
    let mut w = world();
    let k = kobold(&w);
    w.state.actors.get_mut(&k).expect("kobold").hp = 100;
    assert_eq!(trapped(&mut w, k), 20);
    let mut w = world();
    w.state.actors.get_mut(&k).expect("kobold").hp = 100;
    wear(
        &mut w,
        k,
        "feet",
        magic("leather_boots", "zz_wariness", 40, true),
    );
    assert_eq!(trapped(&mut w, k), 12);
}

#[test]
fn a_ring_of_health_adds_to_every_disease_check() {
    let mut w = world();
    let me = w.state.player;
    let check = |w: &World, stat| w.disease_modifier(w.state.player(), stat);
    let (toughness, strength) = (check(&w, Stat::Toughness), check(&w, Stat::Strength));
    wear(
        &mut w,
        me,
        "left_ring",
        magic("gold_ring", "zz_health", 3, false),
    );
    assert_eq!(check(&w, Stat::Toughness), toughness + 3);
    assert_eq!(check(&w, Stat::Strength), strength + 3);
    let k = kobold(&w);
    let before = w.disease_modifier(&w.state.actors[&k], Stat::Toughness);
    wear(
        &mut w,
        k,
        "left_ring",
        magic("gold_ring", "zz_health", 3, true),
    );
    let after = w.disease_modifier(&w.state.actors[&k], Stat::Toughness);
    assert_eq!(after, before + 3, "a creature's ring counts too");
}

/// A pick-axe that digs faster (one with a `dig_percent` affix: Delving or the fixture) as loot
/// finds one at item level 3, on a stream rigged to find one.
fn delving_pick() -> Stack {
    let pick = CONTENT.object_id("pick_axe").expect("pick");
    let digs = |s: &Stack| {
        s.object == pick
            && (s.magic().expect("magic").rolled(&CONTENT).iter())
                .any(|r| r.def.effect == crate::content::Effect::DigPercent)
    };
    let found = |rng: &mut Rng| crate::test_support::found(&CONTENT, rng, 3, LootGrade::Magic);
    let mut rng =
        crate::test_support::rigged_stream("affix_utility", |r| found(r).is_some_and(|s| digs(&s)));
    found(&mut rng).expect("a Delving pick-axe")
}

#[test]
fn a_magic_pick_axe_rolls_only_what_a_tool_may() {
    let found = delving_pick();
    let pick = CONTENT.object(found.object);
    let magic = found.magic().expect("magic");
    assert!((magic.rolled(&CONTENT).iter()).all(|r| may_roll(
        &CONTENT,
        r.def,
        ItemKind::Tool,
        pick
    )));
}

#[test]
fn a_magic_pick_axe_shows_no_numbers() {
    assert!(Numbers::of(&delving_pick(), &CONTENT).is_empty());
}

#[test]
fn a_magic_pick_axes_description_gives_its_power() {
    let lines: Vec<String> = (describe::lines(&delving_pick(), &CONTENT).into_iter())
        .map(|l| l.english(&CONTENT))
        .collect();
    assert!(lines.contains(&"Digs at 10".to_string()), "{lines:?}");
}

#[test]
fn a_pick_axe_that_digs_faster_digs_faster_worn() {
    let found = delving_pick();
    let dig = |pick: Stack| {
        let mut w = world();
        w.learn_mining();
        let me = w.state.player;
        wear(&mut w, me, "tool", pick);
        run(&mut w, "dig:E").elapsed.as_seconds()
    };
    let plain = Stack::one(found.object);
    assert!(dig(found) < dig(plain));
}

#[test]
fn hand_placed_and_kit_pick_axes_stay_normal() {
    let content = crate::test_support::builtin();
    let w = World::new(content.clone(), "quarry", None).expect("the quarry");
    let pick = content.object_id("pick_axe").expect("pick");
    let (level, _) = w.ground_truth();
    let placed: Vec<&Stack> = (level.objects.values().flatten())
        .filter(|s| s.object == pick)
        .collect();
    assert!(!placed.is_empty(), "the quarry's pick-axe");
    assert!(placed.iter().all(|s| s.rarity() == Rarity::Normal));
    let spec: CharacterSpec = "dwarf,male,warrior".parse().expect("a character");
    let w = World::start_run(content, "quarry", Some(7), Some(&spec), None, true).expect("world");
    let kit: Vec<&Stack> = (w.state.player().inventory.iter())
        .filter(|s| s.object == pick)
        .collect();
    assert!(!kit.is_empty(), "a dwarf's kit holds one");
    assert!(kit.iter().all(|s| s.rarity() == Rarity::Normal));
}

/// The shipped tool affixes (Delving, Featherweight, of the Bear) make the pick-axe a magic
/// find too, as plain loot finds it plain (#635): a stream whose find at item level 3 is a
/// pick-axe of `grade` and is `wanted` is there to be found.
fn loot_finds_a_pick_axe(grade: LootGrade, wanted: impl Fn(&Stack) -> bool) -> Stack {
    let builtin = crate::test_support::builtin();
    let pick = builtin.object_id("pick_axe").expect("pick");
    let found = |rng: &mut Rng| crate::test_support::found(&builtin, rng, 3, grade);
    let mut rng = crate::test_support::rigged_stream("affix_utility", |r| {
        found(r).is_some_and(|s| s.object == pick && wanted(&s))
    });
    found(&mut rng).expect("a pick-axe")
}

#[test]
fn loot_may_find_a_plain_pick_axe() {
    let found = loot_finds_a_pick_axe(LootGrade::Any, |s| s.rarity() == Rarity::Normal);
    let pick = crate::test_support::builtin().object_id("pick_axe");
    assert_eq!((Some(found.object), found.rarity()), (pick, Rarity::Normal));
}

#[test]
fn loot_may_find_a_magic_pick_axe() {
    let found = loot_finds_a_pick_axe(LootGrade::Magic, |_| true);
    let pick = crate::test_support::builtin().object_id("pick_axe");
    assert_eq!(Some(found.object), pick);
    assert!(found.magic().is_some());
}
