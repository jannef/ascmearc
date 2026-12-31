//! Weapon skills in the world: attacks earn marks (more for a hit,
//! fewer as the rank rises), a rank gained is said and raises no other skill, a
//! shield bash is a blow of its own, ranks change
//! to-hit, damage, threat, Defence, and cost, starting ranks come from race and class, and all of
//! it is saved and replayed.

use crate::action::AttackKind;
use crate::character::CharacterSpec;
use crate::combat::Strike;
use crate::content::WeaponSkillId;
use crate::object::Stack;
use crate::test_support::{
    CONTENT as BUILTIN, Rolled, Scene, actor_at, object, replays_and_saves, rig_blow, rig_seed,
    said as messages, scene, started_to_hit, wear,
};
use crate::weapon_skills::{Trained, WeaponSkills};
use crate::world::*;

/// The test creatures name no level: level 1.
const UNLEVELLED: u32 = 1;

const FACTIONS: &str = r##"
[[faction]]
id = "ws_wildlife"
name = "wildlife"
"##;

// The dummy fights back with its bare hands (the player has hit points to spare): something to
// hit for as long as it takes.
// The rat bites, weakly. The deer is nobody's enemy.
const CREATURES: &str = r##"
[[creature]]
id = "ws_dummy"
name = "dummy"
glyph = "d"
fg = "#806040"
weight = 4000
faction = "vermin"
base_hp = 1000

[[creature]]
id = "ws_golem"
name = "stone golem"
glyph = "g"
fg = "#808080"
weight = 400000
faction = "vermin"
base_hp = 1000
level = 6

[[creature]]
id = "ws_rat"
name = "giant rat"
glyph = "r"
fg = "#806040"
weight = 4000
faction = "vermin"
base_hp = 1000
attack = { damage = "1d2", name = "bite", verb = "bites" }
weapon_skills = { unarmed = 30 }

[[creature]]
id = "ws_deer"
name = "deer"
glyph = "d"
fg = "#c89a64"
weight = 80000
faction = "ws_wildlife"
"##;

const OBJECTS: &str = r##"
[[object]]
id = "ws_sword"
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
id = "ws_dagger"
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
id = "ws_buckler"
name = "buckler"
glyph = "["
fg = "#c0c0c0"
class = "shields"
materials = ["steel"]
weight = 2000
value = 0
slot = "off_hand"
armour_skill = "light_armour"
shield = 2
bash = "1d3"

[[object]]
id = "ws_crossbow"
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
id = "ws_bolt"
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

/// A fully lit level on `map` with the fixtures above, every weapon skill's marks worth whole
/// (so a blow's marks are its earned marks); the player has a thousand hit points.
fn yard(map: &str) -> Scene {
    (scene(map.trim_end()).without_hunger().whole_weapon_marks())
        .without_noticing()
        .without_hearing_checks()
        .legend('d', "creature = \"ws_dummy\"")
        .legend('r', "creature = \"ws_rat\"")
        .legend('D', "creature = \"ws_deer\"")
        .legend('g', "creature = \"ws_golem\"")
        .file("data/factions/zz_ws.toml", FACTIONS)
        .file("data/creatures/zz_ws.toml", CREATURES)
        .file("data/objects/zz_ws.toml", OBJECTS)
}

/// The player beside a dummy (east), a deer (south), with room around.
const YARD: &str = "######\n#....#\n#.@d.#\n#.D..#\n######\n";

fn world_on(map: &str) -> World {
    yard(map).world()
}

/// The player carries and wields or readies `objects` one by one.
fn arm(w: &mut World, objects: &[&str]) {
    let player = w.state.player;
    for name in objects {
        wear(w, player, Stack::one(object(w, name)));
    }
}

fn skill(w: &World, name: &str) -> WeaponSkillId {
    w.content().weapon_skills().id(name).expect(name)
}

fn training(w: &World, name: &str) -> Trained {
    w.state.player().weapon_skills.get(skill(w, name))
}

/// Sets the player's value and marks in skill `name`.
fn set(w: &mut World, name: &str, value: u8, marks: u8) {
    let id = skill(w, name);
    let player = w.state.player;
    let me = w.state.actors.get_mut(&player).expect("the player");
    me.weapon_skills.set(id, Trained { value, marks });
}

/// `earned` marks as a skill holds them.
fn held(earned: u32) -> u8 {
    u8::try_from(earned).expect("a few marks")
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
    let level = w.state.current().id();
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
    arm(&mut w, &["ws_sword"]);
    rig_at_dummy(&mut w, rolled);
    w
}

#[test]
fn a_blow_that_hits_marks_the_weapon_skill_and_the_style() {
    let mut w = swordsman(Rolled::Hit);
    let rules = *w.content().weapon_skills().marks().expect("marks");
    let outcome = w.apply(&Action::Move(Dir::E));
    assert!(players_strike(&w, &outcome).is_some_and(|s| s.is_hit()));
    // The first mark adds the skill at value 1.
    let earned = rules.earned(true, UNLEVELLED, 0);
    for skill in ["long_blades", "duelist"] {
        assert_eq!(
            training(&w, skill),
            Trained {
                value: 1,
                marks: held(earned)
            }
        );
    }
}

#[test]
fn a_blow_that_misses_teaches_nothing() {
    let mut w = swordsman(Rolled::Miss);
    let outcome = w.apply(&Action::Move(Dir::E));
    assert!(players_strike(&w, &outcome).is_some_and(|s| !s.is_hit()));
    for skill in ["long_blades", "duelist"] {
        assert_eq!(training(&w, skill), Trained::default());
    }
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
    arm(&mut w, &["ws_sword"]);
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
fn a_stances_marks_are_rounded_to_the_nearest() {
    let aggressive = crate::content::CombatStance::Aggressive;
    let mut stance = BUILTIN.stance_def(aggressive).clone();
    stance.weapon_mark = 125;
    assert_eq!([1, 2, 3].map(|marks| stance.marks(marks)), [1, 3, 4]);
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
    assert_eq!(u32::from(training(&w, "long_blades").marks), earned);
}

#[test]
fn stronger_opponents_teach_no_more_than_the_full_marks() {
    // A level-6 golem against long blades 1: five levels above, still the plain marks.
    let mut w = world_on("#####\n#.@g#\n#####\n");
    arm(&mut w, &["ws_sword"]);
    set(&mut w, "long_blades", 10, 0);
    let golem = actor_at(&w, 3, 1);
    let player = w.player_id();
    rig_blow(&mut w, (player, golem), Rolled::Hit);
    w.apply(&Action::Move(Dir::E));
    let rules = w.content().weapon_skills().marks().expect("marks");
    assert_eq!(
        training(&w, "long_blades"),
        Trained {
            value: 10,
            marks: held(rules.attempt + rules.hit)
        }
    );
}

#[test]
fn a_roll_is_said_and_raises_no_other_skill() {
    let mut w = world_on(YARD);
    arm(&mut w, &["ws_sword"]);
    // A level's roll spent on long blades; short blades has marks of its own.
    set(&mut w, "long_blades", 20, 100);
    set(&mut w, "short_blades", 10, 5);
    w.state.progress.due.push(crate::world::Due {
        level: 2,
        talents: 0,
        rolls: 1,
        free: 0,
        passed: false,
    });
    w.advance_skill("long_blades");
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
    assert!(
        said.iter()
            .any(|m| m == "You feel more skilled with long blades.")
    );
    assert!(
        !said
            .iter()
            .any(|m| m.contains("short blades") || m.contains("great blades"))
    );
    // No numbers.
    assert!(
        !said
            .iter()
            .any(|m| m.contains("skilled") && m.contains(char::is_numeric))
    );
}

#[test]
fn a_bash_rolls_the_shields_dice() {
    let mut w = world_on(YARD);
    arm(&mut w, &["ws_sword", "ws_buckler"]);
    let content = w.content().clone();
    let buckler = content.object_id("ws_buckler").expect("buckler");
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

/// The player (a buckler on each arm, so every blow is a bash) bashes the dummy, the bash rigged
/// to `rolled`: what came of it, and the first line said of the dummy after it.
fn bashed(rolled: Rolled) -> (Strike, String) {
    let mut w = world_on(YARD);
    arm(&mut w, &["ws_buckler", "ws_buckler"]);
    rig_at_dummy(&mut w, rolled);
    let outcome = w.apply(&Action::Move(Dir::E));
    let buckler = w.content().object_id("ws_buckler").expect("buckler");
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
    (strike.expect("rolled"), text)
}

#[test]
fn a_bash_that_hits_is_said() {
    let (strike, text) = bashed(Rolled::Hit);
    assert_eq!(strike, Strike::Hit { critical: false });
    assert_eq!(text, "You bash the dummy.");
}

#[test]
fn a_critical_bash_is_said_hard() {
    let (strike, text) = bashed(Rolled::Critical);
    assert_eq!(strike, Strike::Hit { critical: true });
    assert_eq!(text, "You bash the dummy hard!");
}

#[test]
fn a_bash_that_misses_is_said() {
    let (strike, text) = bashed(Rolled::Miss);
    assert!(matches!(strike, Strike::Missed { .. }));
    assert_eq!(text, "You miss the dummy.");
}

/// What a rank adds is `style_tests.rs`'s table.
#[test]
fn a_dagger_thrown_draws_on_throwing_not_on_daggers() {
    let mut w = world_on(YARD);
    arm(&mut w, &["ws_dagger"]);
    let thrown = |w: &World| (w.state.player().thrown(0, w.content())).expect("a thrown weapon");
    let untrained = thrown(&w);
    set(&mut w, "daggers", 100, 0);
    assert_eq!(thrown(&w), untrained);
    set(&mut w, "thrown", 100, 0);
    assert!(thrown(&w).to_hit > untrained.to_hit);
}

#[test]
fn a_blow_takes_the_time_its_rank_leaves() {
    let mut w = world_on(YARD);
    arm(&mut w, &["ws_dagger"]);
    set(&mut w, "daggers", 100, 0);
    let me = w.state.player();
    let skills = me.attack_skills(w.content(), AttackKind::Melee, None);
    let price = w.attack_price(
        w.player_id(),
        ActionKind::Melee,
        me.weapon_item(w.content()),
        skills,
    );
    assert!(price < 6000);
    // Five blows: the clock counts whole seconds, what is left over carried to the next.
    let mut elapsed = Duration::ZERO;
    for _ in 0..5 {
        elapsed = elapsed + w.apply(&Action::Move(Dir::E)).elapsed;
    }
    assert_eq!(elapsed.as_seconds() as i64, (price * 5 + 999) / 1000);
}

#[test]
fn creatures_fight_with_the_ranks_their_type_gives() {
    // The rat's unarmed 30 is its fixture's.
    let w = world_on("#####\n#.@r#\n#####\n");
    let content = w.content().clone();
    let rat = &w.state.actors[&ActorId(1)];
    let unarmed = skill(&w, "unarmed");
    assert_eq!(rat.weapon_skills.value(unarmed), 30);
    let bite = (content.creature(rat.creature).attack.as_ref()).expect("a bite");
    let plain = crate::combat::Profile::melee(&bite.attack, &rat.stats);
    let gives = content.weapon_skills().benefit(unarmed, 30);
    assert!(gives.to_hit > 0 && gives.damage > 0);
    let bite = rat.melee(&content);
    let more = (bite.to_hit - plain.to_hit, bite.bonus - plain.bonus);
    assert_eq!(more, (gives.to_hit, gives.damage));
}

fn ranks_of(character: &str, seed: u64) -> WeaponSkills {
    let spec: CharacterSpec = character.parse().expect("a character");
    let showcase = BUILTIN.scenario("showcase").expect("showcase");
    spec.start(&BUILTIN, seed, showcase.start)
        .expect("starts")
        .weapon_skills
}

#[test]
fn a_berserker_takes_axes_or_great_blades_by_the_draw_never_both() {
    let id = |name| BUILTIN.weapon_skills().id(name).expect(name);
    let c = "half_orc,berserker";
    let (race, class) = (
        BUILTIN.race("half_orc").expect("half-orcs"),
        BUILTIN.class("berserker").expect("berserkers"),
    );
    // The race's values and the class's come first on the stream, then the choice.
    let picked = |pick: usize| {
        let seed = rig_seed(&format!("character/weapon-skills/{c}"), |rng| {
            let mut values = Vec::new();
            crate::weapon_skills::roll_values(&race.weapon_skills, rng, &mut values);
            crate::weapon_skills::roll_values(&class.weapon_skills, rng, &mut values);
            rng.index(class.weapon_skill_choice.len()) == pick
        });
        let ranks = ranks_of(c, seed);
        ["axes", "great_blades"].map(|skill| ranks.value(id(skill)))
    };
    // Half-orcs have axes of their own.
    let (axes, blades) = (picked(0), picked(1));
    assert!(axes[0] > blades[0] && axes[1] == 0, "{axes:?} {blades:?}");
    assert!(blades[1] > 0, "{blades:?}");
}

#[test]
fn starting_ranks_roll_from_their_own_stream_and_move_no_stat() {
    // Without them the stats are the same.
    let untrained = |text: &str| {
        (text.lines())
            // Kit lines that go with a weapon skill or style go too (they would name what
            // the class no longer trains).
            .filter(|l| !l.starts_with("weapon_skill") && !l.starts_with("style"))
            .filter(|l| !l.contains("trained ="))
            .map(|l| format!("{l}\n"))
            .collect()
    };
    let without = scene("")
        .rewrite("races", untrained)
        .rewrite("classes", untrained)
        .content();
    let showcase = BUILTIN.scenario("showcase").expect("showcase");
    for character in [
        "human,warrior",
        "half_orc,berserker",
        "elf,ranger",
        "half_elf,bard",
    ] {
        let spec: CharacterSpec = character.parse().expect("a character");
        let with = spec.start(&BUILTIN, 3, showcase.start).expect("starts");
        let plain = spec.start(&without, 3, showcase.start).expect("starts");
        assert_eq!(with.stats, plain.stats, "{character}");
        assert_eq!(with.character, plain.character);
        assert!(plain.weapon_skills.is_empty() && !with.weapon_skills.is_empty());
    }
}

#[test]
fn the_run_starts_with_the_starting_ranks() {
    let w = World::with_character(
        BUILTIN.clone(),
        "showcase",
        Some(7),
        Some(&"human,warrior".parse().expect("a character")),
    )
    .expect("world");
    let warrior = ranks_of("human,warrior", 7);
    assert_eq!(w.state.player().weapon_skills, warrior);
    assert_eq!(w.perception().own_weapon_skills(), &warrior);
}

/// The sword and the buckler picked up from the player's feet and wielded, a blow at the
/// dummy, then a second buckler in the sword's place, and a bash.
#[test]
fn a_fight_with_weapon_skills_and_bashes_replays_and_saves() {
    let pile = "[[pile]]\nat = [2, 2]\nobjects = [\"ws_sword\", \"ws_buckler\", \"ws_buckler\"]";
    let actions = "pickup equip:main_hand:a equip:off_hand:b move:E equip:main_hand:c move:E";
    let w = started_to_hit(&yard(YARD).level(pile).world(), actions);
    let (_, w) = replays_and_saves(w, actions);
    for skill in ["long_blades", "shield_bash"] {
        assert!(training(&w, skill) != Trained::default(), "{skill}");
    }
}
