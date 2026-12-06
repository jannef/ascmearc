//! Weapon skills in the world: attacks earn marks (more for a hit,
//! fewer as the rank rises), a rank gained is said and raises no other skill, a
//! shield bash is a blow of its own, ranks change
//! to-hit, damage, threat, Defence, and cost, starting ranks come from race and class, and all of
//! it is saved and replayed.

use crate::test_support::{CONTENT as BUILTIN, Rolled, builtin, rig_blow, said as messages};
/// The test creatures name no level: level 1.
const UNLEVELLED: u32 = 1;
use crate::action::{AttackKind, parse_actions};
use crate::character::CharacterSpec;
use crate::combat::{Category, Strike};
use crate::content::{ContentFiles, WeaponSkillId};
use crate::equipment;
use crate::replay::Replay;
use crate::weapon_skills::{Trained, WeaponSkills};
use crate::world::*;

const TERRAIN: &str = r##"
[[terrain]]
id = "floor"
name = "floor"
glyph = "."
fg = "#808080"

[[terrain]]
id = "wall"
name = "wall"
glyph = "#"
fg = "#a0a0a0"
walkable = false
transparent = false
"##;

const FACTIONS: &str = r##"
[[faction]]
id = "player"
name = "you"

[[faction]]
id = "vermin"
name = "vermin"
hostile = ["player"]

[[faction]]
id = "wildlife"
name = "wildlife"
"##;

// The dummy fights back with its bare hands (the player has hit points to spare): something to
// hit for as long as it takes.
// The rat bites, weakly. The deer is nobody's enemy.
const CREATURES: &str = r##"
[[creature]]
id = "player"
name = "you"
glyph = "@"
fg = "#ffffff"
weight = 70000

[[creature]]
id = "dummy"
name = "dummy"
glyph = "d"
fg = "#806040"
weight = 4000
faction = "vermin"
base_hp = 1000

[[creature]]
id = "golem"
name = "stone golem"
glyph = "g"
fg = "#808080"
weight = 400000
faction = "vermin"
base_hp = 1000
level = 6

[[creature]]
id = "rat"
name = "giant rat"
glyph = "r"
fg = "#806040"
weight = 4000
faction = "vermin"
base_hp = 1000
attack = { damage = "1d2", name = "bite", verb = "bites" }
weapon_skills = { unarmed = 30 }

[[creature]]
id = "deer"
name = "deer"
glyph = "d"
fg = "#c89a64"
weight = 80000
faction = "wildlife"
"##;

const OBJECTS: &str = r##"
[[object]]
id = "sword"
name = "sword"
glyph = ")"
fg = "#c0c0c0"
class = "melee_weapons"
materials = ["steel"]
weight = 1000
value = 0
slot = "main_hand"
damage = "1d8"
threat = 20
category = "long_blades"

[[object]]
id = "dagger"
name = "dagger"
glyph = ")"
fg = "#c0c0c0"
class = "melee_weapons"
materials = ["steel"]
weight = 450
value = 0
slot = "main_hand"
damage = "1d4"
category = "daggers"
range = 5

[[object]]
id = "buckler"
name = "buckler"
glyph = "["
fg = "#c0c0c0"
class = "shields"
materials = ["steel"]
weight = 2000
value = 0
slot = "off_hand"
shield = 2
bash = "1d3"

[[object]]
id = "crossbow"
name = "crossbow"
glyph = "}"
fg = "#c0c0c0"
class = "missile_weapons"
materials = ["steel"]
weight = 3000
value = 0
slot = "missile_weapon"
launches = "bolt"
damage = "1d10"
category = "crossbows"
range = 10
reloads = true

[[object]]
id = "bolt"
name = "bolt"
glyph = "/"
fg = "#c0c0c0"
class = "missiles"
materials = ["steel"]
weight = 50
value = 0
stackable = true
slot = "missiles"
ammo = "bolt"
"##;

const SLOTS: &str = r##"
[[slot]]
id = "main_hand"
name = "Main hand"
action = "wield"
mark = "wielded"
hand = true

[[slot]]
id = "off_hand"
name = "Off hand"
action = "wield"
mark = "in off hand"
hand = true

[[slot]]
id = "missile_weapon"
name = "Missile weapon"
action = "ready"
mark = "readied"

[[slot]]
id = "missiles"
name = "Missiles"
action = "ready"
mark = "quivered"
"##;

const LEGEND: &str = r##"
[legend]
"." = "floor"
"#" = "wall"
"@" = { terrain = "floor", spawn = "player" }
"d" = { terrain = "floor", creature = "dummy" }
"r" = { terrain = "floor", creature = "rat" }
"D" = { terrain = "floor", creature = "deer" }
"g" = { terrain = "floor", creature = "golem" }
"##;

const WEAPON_SKILLS: &str = include_str!("../../../../../assets/data/weapon_skills.toml");

/// The test content with a fully lit level on `map`; the scenario gives the player a thousand
/// hit points.
fn content_on(map: &str) -> Arc<Content> {
    content_with(map, "")
}

/// [`content_on`] with `tables` after the level's map (`[[pile]]`s).
fn content_with(map: &str, tables: &str) -> Arc<Content> {
    let mut files = ContentFiles::default();
    files.insert(
        "data/item_classes.toml",
        crate::content::BUILTIN_ITEM_CLASSES,
    );
    for (path, text) in [
        ("data/terrain.toml", TERRAIN),
        ("data/factions.toml", FACTIONS),
        ("data/creatures.toml", CREATURES),
        ("data/objects.toml", OBJECTS),
        ("data/slots.toml", SLOTS),
        ("data/weapon_skills.toml", WEAPON_SKILLS),
        (
            "data/materials.toml",
            "[[material]]\nid = \"steel\"\nname = \"steel\"\n",
        ),
        ("data/legend.toml", LEGEND),
        // Marks only, so the stance moves nothing else a test here counts; and the martial
        // stances the shipped styles are fought in, plain.
        (
            "data/stances.toml",
            "[[stance]]\nid = \"aggressive\"\nname = \"Aggressive\"\nweapon_mark = 125\n\
             [[stance]]\nid = \"river\"\nname = \"River stance\"\n\
             [[stance]]\nid = \"serpent\"\nname = \"Serpent stance\"\n\
             [[stance]]\nid = \"stone\"\nname = \"Stone stance\"\n\
             [[stance]]\nid = \"wind\"\nname = \"Wind stance\"\n",
        ),
    ] {
        files.insert(path, text);
    }
    files.insert(
        "levels/yard.toml",
        &format!(
            "name = \"The Yard\"\nambient = [255, 255, 255, 0]\nmap = '''\n{map}'''\n{tables}"
        ),
    );
    files.insert(
        "scenarios/yard.toml",
        "name = \"Yard\"\nstart_level = \"yard\"\nhp = 1000\n",
    );
    Arc::new(Content::load(&files).expect("test content is valid"))
}

/// The player beside a dummy (east), a deer (south), with room around.
const YARD: &str = "######\n#....#\n#.@d.#\n#.D..#\n######\n";

fn world_on(map: &str) -> World {
    World::new(content_on(map), "yard", None).expect("world")
}

/// The player carries and wields or readies `objects` (bolts come twenty to a stack).
fn arm(w: &mut World, objects: &[&str]) {
    let content = w.content().clone();
    let player = w.state.player;
    let me = w.state.actors.get_mut(&player).expect("the player");
    for name in objects {
        let object = content.object_id(name).expect(name);
        let count = if content.object(object).stackable {
            20
        } else {
            1
        };
        me.inventory.push(crate::object::Stack::new(object, count));
        let item = me.inventory.len() - 1;
        let slot = equipment::free_slot(&content, &me.equipment, object).expect("a free slot");
        let slots = equipment::slots_taken(&content, object, slot);
        me.equipment.put(&slots, item);
    }
}

fn skill(w: &World, name: &str) -> WeaponSkillId {
    w.content().weapon_skills().id(name).expect(name)
}

fn training(w: &World, name: &str) -> Trained {
    w.state.player().weapon_skills.get(skill(w, name))
}

/// Sets the player's value and marks in skill `name`.
fn set(w: &mut World, name: &str, value: u16, marks: u32) {
    let id = skill(w, name);
    let player = w.state.player;
    let me = w.state.actors.get_mut(&player).expect("the player");
    me.weapon_skills.set(id, Trained { value, marks });
}

/// What came of the player's attack in `outcome`.
fn players_strike(w: &World, outcome: &Outcome) -> Option<Strike> {
    outcome.events.iter().find_map(|e| match e {
        Event::Attacked {
            attacker, strike, ..
        } if *attacker == w.player_id() => *strike,
        _ => None,
    })
}

/// The dummy east of the player.
fn dummy(w: &World) -> ActorId {
    let level = &w.state.current().record.id;
    w.state
        .actor_at(level, Pos::new(3, 2))
        .expect("the dummy")
        .id
}

/// Rigs the player's next blow at the dummy to `rolled`.
fn rig_at_dummy(w: &mut World, rolled: Rolled) {
    let (player, dummy) = (w.player_id(), dummy(w));
    rig_blow(w, (player, dummy), rolled);
}

/// A sword in hand in the yard, the next blow at the dummy rigged to `rolled`.
fn swordsman(rolled: Rolled) -> World {
    let mut w = world_on(YARD);
    arm(&mut w, &["sword"]);
    rig_at_dummy(&mut w, rolled);
    w
}

#[test]
fn a_miss_earns_one_mark_a_hit_three_and_never_above_the_full_marks() {
    let w = world_on(YARD);
    let rules = *w.content().weapon_skills().marks().expect("marks");
    // At rank 0 against level 1 no more (never above 100 %).
    assert_eq!(rules.earned(false, UNLEVELLED, 0), 1);
    assert_eq!(rules.earned(true, UNLEVELLED, 0), 3);
    assert_eq!(rules.earned(true, UNLEVELLED, 10), 3);
}

#[test]
fn a_blow_that_hits_earns_a_hits_marks() {
    let mut w = swordsman(Rolled::Hit);
    let rules = *w.content().weapon_skills().marks().expect("marks");
    let outcome = w.apply(&Action::Move(Dir::E));
    assert!(players_strike(&w, &outcome).is_some_and(|s| s.is_hit()));
    // The first mark adds the skill at value 1 (#2840).
    let earned = rules.earned(true, UNLEVELLED, 0);
    assert_eq!(
        training(&w, "long_blades"),
        Trained {
            value: 1,
            marks: earned
        }
    );
}

#[test]
fn a_blow_that_misses_earns_a_misses_marks() {
    let mut w = swordsman(Rolled::Miss);
    let rules = *w.content().weapon_skills().marks().expect("marks");
    let outcome = w.apply(&Action::Move(Dir::E));
    assert!(players_strike(&w, &outcome).is_some_and(|s| !s.is_hit()));
    let earned = rules.earned(false, UNLEVELLED, 0);
    assert_eq!(
        training(&w, "long_blades"),
        Trained {
            value: 1,
            marks: earned
        }
    );
}

#[test]
fn marks_reaching_auto_at_roll_by_themselves_and_spend_half() {
    let mut w = swordsman(Rolled::Hit);
    let rules = *w.content().weapon_skills().marks().expect("marks");
    let auto_at = (w.content().weapon_skills()).auto_at(skill(&w, "long_blades"), 10);
    set(&mut w, "long_blades", 10, auto_at - 1);
    w.apply(&Action::Move(Dir::E));
    let total = auto_at - 1 + rules.earned(true, UNLEVELLED, 10);
    let spent = w.content().skill_rolls().spent(total);
    let after = training(&w, "long_blades");
    assert!(after.value > 10, "rolled: {after:?}");
    assert_eq!(after.marks, total - spent);
}

#[test]
fn against_level_one_foes_a_value_60_sword_learns_nothing_more() {
    let mut w = swordsman(Rolled::Hit);
    set(&mut w, "long_blades", 60, 0);
    w.apply(&Action::Move(Dir::E));
    assert_eq!(
        training(&w, "long_blades"),
        Trained {
            value: 60,
            marks: 0
        }
    );
}

#[test]
fn a_creature_that_fights_trains_no_weapon_skill() {
    let mut w = world_on(YARD);
    arm(&mut w, &["sword"]);
    let dummy = dummy(&w);
    // The dummy fights back with its bare hands: a seed under which it strikes in this turn.
    crate::test_support::rig_trial(
        &mut w,
        |w| w.apply(&Action::Move(Dir::E)),
        |_, out| {
            (out.events.iter())
                .any(|e| matches!(e, Event::Attacked { attacker, .. } if *attacker == dummy))
        },
    );
    w.apply(&Action::Move(Dir::E));
    assert!(w.state.actors[&dummy].weapon_skills.is_empty());
}

#[test]
fn an_aggressive_stance_counts_a_hits_three_marks_four_and_a_misses_one_still_one() {
    let w = world_on(YARD);
    let stance = w
        .content()
        .stance_def(crate::content::CombatStance::Aggressive)
        .clone();
    assert_eq!(stance.weapon_mark, 125);
    // Rounded to the nearest.
    assert_eq!(stance.marks(3), 4);
    assert_eq!(stance.marks(1), 1);
}

#[test]
fn in_an_aggressive_stance_a_hit_earns_the_stances_marks() {
    let mut w = swordsman(Rolled::Hit);
    w.player_mut().stance = crate::content::CombatStance::Aggressive;
    let rules = *w.content().weapon_skills().marks().expect("marks");
    let stance = w
        .content()
        .stance_def(crate::content::CombatStance::Aggressive)
        .clone();
    w.apply(&Action::Move(Dir::E));
    let earned = stance.marks(rules.earned(true, UNLEVELLED, 0));
    assert_eq!(training(&w, "long_blades").marks, earned);
}

#[test]
fn stronger_opponents_teach_no_more_than_the_full_marks() {
    // A level-6 golem against long blades 1: five levels above, still the plain marks (#1095).
    let mut w = world_on("#####\n#.@g#\n#####\n");
    arm(&mut w, &["sword"]);
    set(&mut w, "long_blades", 10, 0);
    let rules = *w.content().weapon_skills().marks().expect("marks");
    assert_eq!(rules.percent(6, 10), 100);
    let outcome = w.apply(&Action::Move(Dir::E));
    let strike = players_strike(&w, &outcome).expect("the player struck");
    let earned = rules.earned(strike.is_hit(), 6, 10);
    assert_eq!(earned, if strike.is_hit() { 3 } else { 1 });
    assert_eq!(
        training(&w, "long_blades"),
        Trained {
            value: 10,
            marks: earned
        }
    );
    // A level-1 dummy at value 10 teaches the plain marks.
    assert_eq!(rules.earned(true, UNLEVELLED, 10), 3);
}

#[test]
fn a_roll_is_said_and_raises_no_other_skill() {
    let mut w = world_on(YARD);
    arm(&mut w, &["sword"]);
    // One mark short of long blades' automatic roll at 20; short blades has marks of its own.
    let auto_at = (w.content().weapon_skills()).auto_at(skill(&w, "long_blades"), 20);
    set(&mut w, "long_blades", 20, auto_at - 1);
    set(&mut w, "short_blades", 10, 5);
    w.apply(&Action::Move(Dir::E));
    assert!(training(&w, "long_blades").value > 20);
    // Related skills stay as they were: short blades keeps its marks, great blades not held.
    assert_eq!(
        training(&w, "short_blades"),
        Trained {
            value: 10,
            marks: 5
        }
    );
    assert_eq!(training(&w, "great_blades"), Trained::default());
    let said = messages(&w);
    let long = (said.iter())
        .position(|m| m == "You feel more skilled with long blades.")
        .expect("said");
    assert!(
        !said
            .iter()
            .any(|m| m.contains("short blades") || m.contains("great blades"))
    );
    // After the blow that earned it.
    let blow = (said.iter())
        .position(|m| m.starts_with("You hit") || m.starts_with("You miss"))
        .expect("the blow");
    assert!(blow < long, "{said:#?}");
    // No numbers.
    assert!(
        !said
            .iter()
            .any(|m| m.contains("skilled") && m.contains(char::is_numeric))
    );
}

/// Shield bashing as the abilities menu (#156) lists it: greyed out with why, or not.
fn listed_bash(w: &World) -> Vec<crate::ability::OwnAbility> {
    use crate::ability::Ability;
    (w.perception().abilities().into_iter())
        .filter(|a| a.ability == Ability::ShieldBash)
        .collect()
}

fn bash_row(unavailable: Option<crate::ability::Unavailable>) -> crate::ability::OwnAbility {
    crate::ability::OwnAbility {
        ability: crate::ability::Ability::ShieldBash,
        source: crate::ability::Source::WeaponSkill,
        unavailable,
    }
}

#[test]
fn without_a_shield_a_bash_is_refused_and_listed_greyed_out() {
    let mut w = world_on(YARD);
    assert_eq!(
        listed_bash(&w),
        [bash_row(Some(crate::ability::Unavailable::NoShield))]
    );
    let outcome = w.apply(&Action::Bash(Dir::E));
    assert!(!outcome.took_turn);
    assert_eq!(
        messages(&w).last().map(String::as_str),
        Some("You have no shield to bash with.")
    );
}

#[test]
fn with_a_shield_the_bash_is_listed_and_asks_for_a_direction() {
    use crate::ability::Ability;
    let mut w = world_on(YARD);
    arm(&mut w, &["sword", "buckler"]);
    assert_eq!(listed_bash(&w), [bash_row(None)]);
    assert_eq!(
        Ability::ShieldBash.aim(w.content()),
        crate::ability::Aim::Direction
    );
    assert_eq!(
        Ability::ShieldBash.action(w.content(), Some(Dir::E)),
        Some(Action::Bash(Dir::E))
    );
}

#[test]
fn a_bash_at_nothing_or_at_a_friend_is_refused() {
    let mut w = world_on(YARD);
    arm(&mut w, &["sword", "buckler"]);
    for (dir, said) in [
        (Dir::W, "There is nothing there to bash."),
        (Dir::SW, "There is nothing there to bash."),
        (Dir::S, "You have no quarrel with the deer."),
    ] {
        let outcome = w.apply(&Action::Bash(dir));
        assert!(!outcome.took_turn, "{dir:?}");
        let last = messages(&w).last().cloned().unwrap_or_default();
        assert!(last.starts_with(said), "{last}");
    }
}

#[test]
fn a_bash_rolls_the_shields_dice() {
    let mut w = world_on(YARD);
    arm(&mut w, &["sword", "buckler"]);
    let content = w.content().clone();
    let buckler = content.object_id("buckler").expect("buckler");
    let (shield, profile) = w
        .state
        .player()
        .bash(&content)
        .expect("a shield to bash with");
    assert_eq!(
        (shield, profile.damage.to_string()),
        (buckler, "1d3".into())
    );
}

/// The player (a sword and a buckler) bashes the dummy, the bash rigged to `rolled`: the
/// outcome, what came of the bash, and the first line said of the dummy after it.
fn bashed(rolled: Rolled) -> (World, Outcome, Strike, String) {
    let mut w = world_on(YARD);
    arm(&mut w, &["sword", "buckler"]);
    rig_at_dummy(&mut w, rolled);
    let outcome = w.apply(&Action::Bash(Dir::E));
    let buckler = w.content().object_id("buckler").expect("buckler");
    let event = outcome.events.iter().find_map(|e| match e {
        Event::Attacked {
            kind, with, strike, ..
        } => Some((*kind, *with, *strike)),
        _ => None,
    });
    let (kind, with, strike) = event.expect("the bash is seen");
    assert_eq!((kind, with), (AttackKind::Melee, Some(buckler)));
    // The bash is said first, before the dummy answers.
    let said = messages(&w);
    let text = (said.iter().find(|m| m.contains("dummy")).cloned()).expect("said");
    (w, outcome, strike.expect("rolled"), text)
}

#[test]
fn a_bash_takes_a_melee_blows_time() {
    let (_, outcome, _, _) = bashed(Rolled::Hit);
    assert!(outcome.took_turn);
    assert_eq!(outcome.elapsed, Duration::seconds(6));
}

#[test]
fn a_bash_that_hits_is_said() {
    let (_, _, strike, text) = bashed(Rolled::Hit);
    assert_eq!(strike, Strike::Hit { critical: false });
    assert_eq!(text, "You bash the dummy.");
}

#[test]
fn a_critical_bash_is_said_hard() {
    let (_, _, strike, text) = bashed(Rolled::Critical);
    assert_eq!(strike, Strike::Hit { critical: true });
    assert_eq!(text, "You bash the dummy hard!");
}

#[test]
fn a_bash_that_misses_is_said() {
    let (_, _, strike, text) = bashed(Rolled::Miss);
    assert!(matches!(strike, Strike::Missed { .. }));
    assert_eq!(text, "You miss the dummy.");
}

#[test]
fn a_bash_trains_shield_bashing_and_nothing_of_the_sword() {
    let (w, _, _, _) = bashed(Rolled::Miss);
    assert!(training(&w, "shield_bash") != Trained::default());
    assert_eq!(training(&w, "long_blades"), Trained::default());
}

#[test]
fn ranks_change_to_hit_damage_threat_defence_and_cost() {
    let mut w = world_on(YARD);
    arm(&mut w, &["sword", "buckler", "crossbow", "bolt"]);
    let content = w.content().clone();
    let me = |w: &World| w.state.player().clone();
    let untrained = me(&w).melee(&content);
    let defence = w.perception().own_defence();
    // Long blades 8: +5 to hit, +5 damage, threat 20 → 19, and +4 parry with the sword.
    set(&mut w, "long_blades", 80, 0);
    let trained = me(&w).melee(&content);
    assert_eq!(trained.to_hit, untrained.to_hit + 5);
    assert_eq!(trained.bonus, untrained.bonus + 5);
    assert_eq!((untrained.threat, trained.threat), (20, 19));
    assert_eq!(
        trained.damage, untrained.damage,
        "the dice are the weapon's"
    );
    assert_eq!(w.perception().own_defence(), defence + 4);
    // Sword and Board 2 adds 1 to the buckler's Shield bonus.
    set(&mut w, "sword_and_board", 20, 0);
    assert_eq!(w.perception().own_defence(), defence + 5);
    let dv = w.defence_of(w.player_id());
    assert_eq!(
        (dv.bonus(Category::Shield), dv.bonus(Category::Parry)),
        (3, 4)
    );
    // Crossbows 2: shots hit better and reloading takes a tenth less.
    let shot = me(&w).ranged(&content).expect("a crossbow");
    set(&mut w, "crossbows", 20, 0);
    let trained_shot = me(&w).ranged(&content).expect("a crossbow");
    assert_eq!(trained_shot.to_hit, shot.to_hit + 1);
    let player = w.player_id();
    let shot = me(&w).attack_skills(&content, AttackKind::Ranged, None);
    let crossbow = me(&w).launcher_item(&content);
    assert_eq!(
        w.attack_price(player, ActionKind::Shoot, crossbow, shot),
        6000
    );
    assert_eq!(w.reload_price(player, shot), 5400);
    // Daggers 7: a blow takes a tenth less time.
    let mut w = world_on(YARD);
    arm(&mut w, &["dagger"]);
    let blow = me(&w).attack_skills(&content, AttackKind::Melee, None);
    let dagger = me(&w).weapon_item(&content);
    assert_eq!(
        w.attack_price(player, ActionKind::Melee, dagger, blow),
        6000
    );
    set(&mut w, "daggers", 70, 0);
    assert_eq!(
        w.attack_price(player, ActionKind::Melee, dagger, blow),
        5400
    );
    let mut elapsed = Duration::ZERO;
    for _ in 0..5 {
        elapsed = elapsed + w.apply(&Action::Move(Dir::E)).elapsed;
    }
    assert_eq!(elapsed, Duration::seconds(27), "five blows of 5.4 s");
    // Throwing with the dagger draws on throwing, not on daggers.
    let dagger = content.object_id("dagger").expect("dagger");
    let thrown_with = |w: &World| {
        let item = (me(w).inventory.iter())
            .position(|s| s.object == dagger)
            .expect("the dagger");
        me(w).thrown(item, &content).expect("a throwing weapon")
    };
    let thrown = thrown_with(&w);
    let mut fresh = world_on(YARD);
    arm(&mut fresh, &["dagger"]);
    let untrained = thrown_with(&fresh);
    assert_eq!(
        thrown.to_hit, untrained.to_hit,
        "daggers 7 gives throwing nothing"
    );
}

#[test]
fn an_attack_is_priced_as_it_begins_so_a_rank_it_earns_quickens_only_the_next() {
    // The clock keeps whole seconds and leftover energy carries: what is left of the player's
    // energy after an action tells what it cost.
    let energy = |w: &World| w.state.player().energy;
    let after = |energy: i64, price: i64| (energy - price).rem_euclid(1000);
    let player = ActorId(0);
    // Daggers 7 makes a blow quicker; the stone golem (level 6) teaches a rank-6 fighter
    // something with every blow.
    let mut w = world_on("######\n#.@g.#\n######\n");
    arm(&mut w, &["dagger"]);
    let content = w.content().clone();
    let blow_price = |w: &World| {
        let me = w.state.player();
        let skills = me.attack_skills(&content, AttackKind::Melee, None);
        w.attack_price(player, ActionKind::Melee, me.weapon_item(&content), skills)
    };
    let auto_at = content.weapon_skills().auto_at(skill(&w, "daggers"), 65);
    set(&mut w, "daggers", 65, auto_at - 1);
    let (was, start) = (blow_price(&w), energy(&w));
    w.apply(&Action::Move(Dir::E));
    // A roll at 65 adds at least 2 (3d4 at a full reservoir, halved): the straight speed line
    // (#2834 §6) crosses a whole percent by 67.
    assert!(
        training(&w, "daggers").value >= 67,
        "the blow made the value"
    );
    let now = blow_price(&w);
    assert!(now < was, "rank 7 is quicker");
    assert_eq!(
        energy(&w),
        after(start, was),
        "the blow cost what it began at"
    );
    let start = energy(&w);
    w.apply(&Action::Move(Dir::E));
    assert_eq!(energy(&w), after(start, now), "the next blow is quicker");
    // Crossbows 2 makes reloading quicker: the shot that earns it still costs what it began at.
    let mut w = world_on(YARD);
    arm(&mut w, &["crossbow", "bolt"]);
    let shot_price = |w: &World| {
        let me = w.state.player();
        let skills = me.attack_skills(&content, AttackKind::Ranged, None);
        let shoot = w.attack_price(
            player,
            ActionKind::Shoot,
            me.launcher_item(&content),
            skills,
        );
        shoot + w.reload_price(player, skills)
    };
    let auto_at = content.weapon_skills().auto_at(skill(&w, "crossbows"), 10);
    set(&mut w, "crossbows", 10, auto_at - 1);
    let dummy = Pos::new(3, 2);
    let (was, start) = (shot_price(&w), energy(&w));
    w.apply(&Action::Fire(dummy));
    assert!(
        training(&w, "crossbows").value >= 13,
        "the shot made the value"
    );
    let now = shot_price(&w);
    assert!(now < was, "rank 2 reloads quicker");
    assert_eq!(
        energy(&w),
        after(start, was),
        "the shot cost what it began at"
    );
    let start = energy(&w);
    w.apply(&Action::Fire(dummy));
    assert_eq!(energy(&w), after(start, now), "the next shot is quicker");
}

#[test]
fn creatures_fight_with_the_ranks_their_type_gives() {
    let w = world_on("#####\n#.@r#\n#####\n");
    let content = w.content().clone();
    let rat = &w.state.actors[&ActorId(1)];
    assert_eq!(rat.weapon_skills.value(skill(&w, "unarmed")), 30);
    // Unarmed 30: +2 to hit and +1 damage on its bite.
    let bite = content
        .creature(rat.creature)
        .attack
        .as_ref()
        .expect("a bite");
    let plain = crate::combat::Profile::melee(&bite.attack, &rat.stats);
    let profile = rat.melee(&content);
    assert_eq!(
        (profile.to_hit, profile.bonus),
        (plain.to_hit + 2, plain.bonus + 1)
    );
    // The built-in kobolds: spears 10, and the archer bows 10.
    let builtin = builtin();
    let kobold = builtin.creature_id("kobold").expect("kobold");
    let spears = builtin.weapon_skills().id("spears").expect("spears");
    assert_eq!(builtin.creature(kobold).weapon_skills.value(spears), 10);
}

fn ranks_of(character: &str, seed: u64) -> WeaponSkills {
    let spec: CharacterSpec = character.parse().expect("a character");
    let showcase = BUILTIN.scenario("showcase").expect("showcase");
    spec.start(&BUILTIN, seed, showcase.start)
        .expect("starts")
        .weapon_skills
}

#[test]
fn a_human_warrior_starts_with_long_blades_two_the_same_for_the_same_seed() {
    let id = |name| BUILTIN.weapon_skills().id(name).expect(name);
    let warrior = ranks_of("human,male,warrior", 7);
    assert_eq!(warrior, ranks_of("human,male,warrior", 7));
    assert_eq!(warrior.value(id("long_blades")), 20);
}

#[test]
fn an_elf_ranger_starts_with_the_races_ranks_and_the_classes() {
    // Bows 1 + 2, long blades 1 from the race, short blades 1 from the class and nothing more.
    let id = |name| BUILTIN.weapon_skills().id(name).expect(name);
    let ranger = ranks_of("elf,female,ranger", 3);
    assert_eq!(ranger.value(id("bows")), 30);
    assert_eq!(ranger.value(id("long_blades")), 10);
    assert_eq!(ranger.value(id("short_blades")), 10);
    assert_eq!(ranger.value(id("crossbows")), 0);
}

#[test]
fn a_thief_starts_with_daggers_two_and_thrown_one() {
    let id = |name| BUILTIN.weapon_skills().id(name).expect(name);
    let thief = ranks_of("human,female,thief", 1);
    assert_eq!(thief.value(id("daggers")), 20);
    assert_eq!(thief.value(id("thrown")), 10);
}

#[test]
fn a_berserker_takes_axes_two_or_great_blades_two_by_the_draw_never_both() {
    // Half-orcs have axes 10 of their own: 30 with the choice, else 10 (and great blades 20).
    let id = |name| BUILTIN.weapon_skills().id(name).expect(name);
    let c = "half_orc,male,berserker";
    let (race, class) = (
        BUILTIN.race("half_orc").expect("half-orcs"),
        BUILTIN.class("berserker").expect("berserkers"),
    );
    // The race's values and the class's come first on the stream, then the choice.
    let pick = |seed: u64| {
        let mut rng = crate::rng::Rng::stream(seed, &format!("character/weapon-skills/{c}"));
        let mut values = Vec::new();
        crate::weapon_skills::roll_values(&race.weapon_skills, &mut rng, &mut values);
        crate::weapon_skills::roll_values(&class.weapon_skills, &mut rng, &mut values);
        rng.index(class.weapon_skill_choice.len())
    };
    for (picked, want) in [(0, (30, 0)), (1, (10, 20))] {
        let seed = (0..1000u64).find(|&s| pick(s) == picked).expect("a seed");
        let ranks = ranks_of(c, seed);
        let got = (ranks.value(id("axes")), ranks.value(id("great_blades")));
        assert_eq!(got, want, "pick {picked}, seed {seed}");
    }
}

#[test]
fn starting_ranks_roll_from_their_own_stream_and_move_no_stat() {
    // Without them the stats are the same.
    let mut files = ContentFiles::builtin();
    for table in ["races", "classes"] {
        files.edit_table(table, |text| {
            (text.lines())
                // Kit lines that go with a weapon skill or style go too (they would name what
                // the class no longer trains).
                .filter(|l| !l.starts_with("weapon_skill") && !l.starts_with("style"))
                .filter(|l| !l.contains("trained ="))
                .map(|l| format!("{l}\n"))
                .collect()
        });
    }
    let without = Content::load(&files).expect("valid");
    let showcase = BUILTIN.scenario("showcase").expect("showcase");
    for character in [
        "human,male,warrior",
        "half_orc,other,berserker",
        "elf,female,ranger",
        "half_elf,male,bard",
    ] {
        let spec: CharacterSpec = character.parse().expect("a character");
        for seed in 0..10 {
            let with = spec.start(&BUILTIN, seed, showcase.start).expect("starts");
            let plain = spec.start(&without, seed, showcase.start).expect("starts");
            assert_eq!(with.stats, plain.stats, "{character} {seed}");
            assert_eq!(with.character, plain.character);
            assert!(plain.weapon_skills.is_empty());
        }
    }
}

#[test]
fn the_run_starts_with_the_starting_ranks() {
    let w = World::with_character(
        BUILTIN.clone(),
        "showcase",
        Some(7),
        Some(&"human,male,warrior".parse().expect("a character")),
    )
    .expect("world");
    let warrior = ranks_of("human,male,warrior", 7);
    assert_eq!(w.state.player().weapon_skills, warrior);
    assert_eq!(w.perception().own_weapon_skills(), &warrior);
}

/// The sword and the buckler picked up from the player's feet and wielded, a blow and a bash
/// at the dummy: the content, the world, and its replay.
fn sword_and_buckler() -> (Arc<Content>, World, Replay) {
    let pile = "[[pile]]\nat = [2, 2]\nobjects = [\"sword\", \"buckler\"]\n";
    let content = content_with(YARD, pile);
    let mut w = World::new(content.clone(), "yard", None).expect("world");
    let mut replay = Replay::new(&w);
    let actions = "pickup equip:main_hand:a equip:off_hand:b move:E bash:E";
    for action in parse_actions(actions).expect("actions") {
        w.apply(&action);
        replay.push(&action, &w);
    }
    // Every blow earns marks, hit or miss.
    assert!(training(&w, "long_blades") != Trained::default());
    assert!(training(&w, "shield_bash") != Trained::default());
    (content, w, replay)
}

#[test]
fn a_fight_with_weapon_skills_and_bashes_replays_exactly() {
    let (content, w, replay) = sword_and_buckler();
    let replayed = Replay::from_json(&replay.to_json())
        .expect("json")
        .run(content)
        .expect("the replay verifies");
    assert_eq!(replayed.state_hash(), w.state_hash());
}

#[test]
fn the_hash_covers_ranks_and_marks() {
    let (_, w, _) = sword_and_buckler();
    let mut other = w.clone();
    let player = other.player_id();
    let me = other.state.actors.get_mut(&player).expect("the player");
    me.weapon_skills = WeaponSkills::default();
    assert_ne!(other.state_hash(), w.state_hash());
}

#[test]
fn a_save_keeps_the_weapon_skills() {
    let (content, w, _) = sword_and_buckler();
    let bytes = crate::save::encode(&w);
    let loaded = crate::save::decode(&bytes, content).expect("loads");
    assert_eq!(loaded.state(), w.state());
    assert_eq!(loaded.state_hash(), w.state_hash());
}

#[test]
fn a_save_with_values_past_999_is_refused() {
    let (content, w, _) = sword_and_buckler();
    let player = w.player_id();
    let mut broken = w.state().clone();
    let me = broken.actors.get_mut(&player).expect("the player");
    me.weapon_skills = serde_json::from_str("[{\"value\":1000}]").expect("parses");
    assert!(World::from_state(content, broken).is_err());
}
