//! Combat in the world: attacks hurt and kill, creatures drop what they
//! carry, hit points come back with time, and the player's death ends the run.

use super::fight::{End, Guard, Words, attack_message, death_message, word};
use crate::action::{AttackKind, parse_actions};
use crate::combat::{Category, Health, Strike};
use crate::content::Role;
use crate::lang::{Msg, Person, Phrase};
use crate::replay::Replay;
use crate::test_support::{Scene, builtin, english_of, run, said as messages, scene};
use crate::world::*;

#[test]
fn a_plural_noun_takes_a_plural_verb() {
    let flames = Words::test("flames", "burns");
    let glass = Words::test("soulglass", "cuts");
    let say = |a: End, t: End, words: &Words, strike| {
        let guard = Guard::default();
        text(attack_message(
            &a,
            &t,
            words,
            AttackKind::Spell,
            Some(strike),
            &guard,
        ))
    };
    let hit = Strike::Hit { critical: false };
    let haunt = || seen("stone haunt");
    for (text, expected) in [
        (
            say(trap("flames"), haunt(), &flames, hit),
            "The flames burn the stone haunt.",
        ),
        (
            say(trap("flames"), you(), &flames, hit),
            "The flames burn you.",
        ),
        (
            say(trap("flames"), haunt(), &flames, Strike::Resisted),
            "The flames do the stone haunt no harm.",
        ),
        (
            say(
                trap("flames"),
                haunt(),
                &flames,
                Strike::Missed { by: None },
            ),
            "The flames miss the stone haunt.",
        ),
        (
            say(trap("soulglass"), haunt(), &glass, hit),
            "The soulglass cuts the stone haunt.",
        ),
        (
            say(you(), haunt(), &flames, hit),
            "You burn the stone haunt.",
        ),
    ] {
        assert_eq!(text, expected);
    }
}

#[test]
fn messages_say_what_came_of_an_attack_without_numbers() {
    let spear = Words::test("spear", "hits");
    let bite = Words::test("bite", "bites");
    let shell = Guard {
        hide: Some(word("shell")),
        soak: Some(word("shell")),
    };
    let say = |a: End, t: End, words: &Words, strike| {
        text(attack_message(
            &a,
            &t,
            words,
            AttackKind::Melee,
            Some(strike),
            &shell,
        ))
    };
    let mail = Guard {
        hide: None,
        soak: Some(word("chain mail shirt")),
    };
    let soaked = |a: End, t: End, words: &Words| {
        text(attack_message(
            &a,
            &t,
            words,
            AttackKind::Melee,
            Some(Strike::Soaked),
            &mail,
        ))
    };
    let kobold = || seen("kobold");
    let rat = || seen("giant rat");
    let beetle = || seen("cave beetle");
    let hit = Strike::Hit { critical: false };
    let crit = Strike::Hit { critical: true };
    let by = |c| Strike::Missed { by: Some(c) };
    for (text, expected) in [
        (say(kobold(), you(), &spear, hit), "The kobold hits you."),
        (
            say(kobold(), you(), &spear, crit),
            "The kobold hits you hard!",
        ),
        (
            say(rat(), kobold(), &bite, hit),
            "The giant rat bites the kobold.",
        ),
        (
            say(you(), rat(), &spear, crit),
            "You hit the giant rat hard!",
        ),
        (
            say(kobold(), you(), &spear, Strike::Missed { by: None }),
            "The kobold misses you.",
        ),
        (
            say(kobold(), you(), &spear, by(Category::Dexterity)),
            "You dodge the kobold's spear.",
        ),
        (
            say(kobold(), you(), &spear, by(Category::Armour)),
            "The kobold's spear glances off your armour.",
        ),
        (
            say(kobold(), you(), &spear, by(Category::Shield)),
            "You block the kobold's spear with your shield.",
        ),
        (
            say(kobold(), you(), &spear, by(Category::Parry)),
            "You parry the kobold's spear.",
        ),
        (
            say(you(), beetle(), &spear, by(Category::Natural)),
            "Your spear glances off the cave beetle's shell.",
        ),
        (
            say(rat(), kobold(), &bite, by(Category::Shield)),
            "The kobold blocks the giant rat's bite with its shield.",
        ),
        (
            say(you(), rat(), &spear, by(Category::Dodge)),
            "The giant rat dodges your spear.",
        ),
        (
            say(kobold(), rat(), &spear, by(Category::Deflection)),
            "The kobold's spear turns aside before it reaches the giant rat.",
        ),
        // Why it missed needs both ends seen.
        (
            say(End::Unseen, you(), &spear, by(Category::Armour)),
            "Something misses you.",
        ),
        (
            say(you(), End::Unseen, &spear, by(Category::Natural)),
            "You miss something.",
        ),
        (
            say(End::Unseen, rat(), &bite, hit),
            "Something bites the giant rat.",
        ),
        (
            say(kobold(), End::Unseen, &spear, crit),
            "The kobold hits something hard!",
        ),
        // A hit Protection soaked to nothing glances off the hide, or the armour worn that
        // soaks the most; what it glanced off needs both ends seen.
        (
            say(you(), beetle(), &spear, Strike::Soaked),
            "Your spear glances off the cave beetle's shell.",
        ),
        (
            soaked(kobold(), you(), &spear),
            "The kobold's spear glances off your chain mail shirt.",
        ),
        (
            soaked(rat(), kobold(), &bite),
            "The giant rat's bite glances off the kobold's chain mail shirt.",
        ),
        (
            soaked(End::Unseen, you(), &spear),
            "Something hits you but does no harm.",
        ),
        (
            soaked(you(), End::Unseen, &spear),
            "You hit something but do no harm.",
        ),
        (
            text(attack_message(
                &trap("arrow"),
                &you(),
                &Words::test("arrow", "hits"),
                AttackKind::Melee,
                Some(Strike::Soaked),
                &mail,
            )),
            "The arrow glances off your chain mail shirt.",
        ),
    ] {
        assert_eq!(text, expected);
    }
    // Shots, and intents (a spell; a shot with no missile weapon).
    let arrow = Words::test("arrow", "shoots");
    let archer = || seen("kobold archer");
    let shot = |a: End, t: End, strike| {
        let guard = Guard::default();
        text(attack_message(
            &a,
            &t,
            &arrow,
            AttackKind::Ranged,
            strike,
            &guard,
        ))
    };
    assert_eq!(
        shot(archer(), rat(), Some(hit)),
        "The kobold archer shoots the giant rat."
    );
    assert_eq!(
        shot(archer(), you(), Some(by(Category::Dexterity))),
        "You dodge the kobold archer's arrow."
    );
    assert_eq!(
        shot(archer(), you(), None),
        "The kobold archer shoots at you."
    );
    let spell = Words::test("spell", "casts a spell at");
    assert_eq!(
        text(attack_message(
            &seen("kobold shaman"),
            &rat(),
            &spell,
            AttackKind::Spell,
            None,
            &Guard::default()
        )),
        "The kobold shaman casts a spell at the giant rat."
    );
    // The player sees neither end of it, and was not its target: nothing.
    assert_eq!(
        attack_message(
            &End::Unseen,
            &End::Unseen,
            &spear,
            AttackKind::Melee,
            Some(hit),
            &Guard::default()
        ),
        None
    );
    assert_eq!(
        text(Some(death_message(&rat(), crate::msg::combat::VERB_DIES))),
        "The giant rat dies."
    );
    assert_eq!(
        text(Some(death_message(&you(), crate::msg::combat::VERB_DIES))),
        "You die..."
    );
}

fn you() -> End {
    End::You(Phrase::literal("Hild").person(Person::You))
}

fn seen(name: &str) -> End {
    End::Seen(crate::lang::Phrase::id(format!("word:{name}")))
}

fn trap(name: &str) -> End {
    End::Trap(crate::lang::Phrase::id(format!("word:{name}")))
}

/// A message in English, or nothing.
fn text(msg: Option<Msg>) -> String {
    msg.map(|m| english_of(&builtin(), &m)).unwrap_or_default()
}

const FACTIONS: &str = r##"
[[faction]]
id = "fg_vermin"
name = "vermin"
hostile = ["player"]

[[faction]]
id = "fg_kobolds"
name = "kobolds"
hostile = ["player", "fg_vermin"]
"##;

// The rat is frail and slow to anger (and leaves no corpse); the brute hits hard and often; the turtle is all shell.
const CREATURES: &str = r##"
[[creature]]
grades = false
id = "fg_rat"
name = "giant rat"
glyph = "r"
fg = "#806040"
weight = 4000
faction = "fg_vermin"
stats = { toughness = 4 }
attack = { damage = "1d2", name = "bite", verb = "bites" }
traits = ["no-corpse"]

[[creature]]
grades = false
id = "fg_brute"
name = "kobold brute"
glyph = "k"
fg = "#60a040"
weight = 30000
faction = "fg_kobolds"
stats = { strength = 30, toughness = 20 }
base_hp = 20

[[creature]]
grades = false
id = "fg_turtle"
name = "turtle"
glyph = "t"
fg = "#60a040"
weight = 30000
faction = "fg_vermin"
natural = { defence = 15, name = "shell" }
base_hp = 1000

[[creature]]
grades = false
id = "fg_lurker"
name = "lurker"
glyph = "l"
fg = "#60a040"
weight = 30000
faction = "fg_kobolds"
vision = "darkvision"
stats = { strength = 30, toughness = 20 }
base_hp = 20
"##;

const OBJECTS: &str = r##"
[[object]]
id = "fg_sword"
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

[[object]]
id = "fg_mail"
name = "mail shirt"
glyph = "["
fg = "#c0c0c0"
class = "body_armour"
materials = ["steel"]
weight = 9000
value = 0
slot = "body"
armour_skill = "light_armour"
armour = 5
max_dex = 1

[[object]]
id = "fg_buckler"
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

[[object]]
id = "fg_staff"
name = "staff"
glyph = ")"
fg = "#c0c0c0"
class = "melee_weapons"
materials = ["steel"]
weight = 2000
value = 0
slot = "main_hand"
damage = "1d6"
parry = 3

[[object]]
id = "fg_bow"
name = "bow"
glyph = "}"
fg = "#c0c0c0"
class = "missile_weapons"
materials = ["steel"]
weight = 700
value = 0
slot = "missile_weapon"
launches = "arrow"
damage = "1d8+2"
crit = 3
strength = 14
range = 8

[[object]]
id = "fg_arrow"
name = "arrow"
glyph = "/"
fg = "#c0c0c0"
class = "missiles"
materials = ["steel"]
weight = 30
value = 0
stackable = true
slot = "missiles"
ammo = "arrow"

[[object]]
id = "fg_coin"
name = "coin"
glyph = "$"
fg = "#f0c040"
class = "coins"
materials = ["steel"]
weight = 10
value = 0
stackable = true
"##;

// Distinct numbers, so the tests do not follow the tuned file; and the martial stances the
// shipped styles are fought in, plain.
const STANCES: &str = r##"
[[stance]]
id = "aggressive"
name = "Aggressive"
to_hit = 1
damage = 2
dodge = -3
weapon_mark = 125

[[stance]]
id = "neutral"
name = "Neutral"

[[stance]]
id = "defensive"
name = "Defensive"
to_hit = -2
damage = -1
dodge = 2
parry = 1

[[stance]]
id = "coward"
name = "Coward"
to_hit = -4
damage = -3
dodge = 4
attack_cost = 125
flee_cost = 80
flee_noise = 50

[[stance]]
id = "frenzy"
name = "Frenzy"
to_hit = 2
damage = 4
dodge = -6

[[stance]]
id = "river"
name = "River stance"

[[stance]]
id = "serpent"
name = "Serpent stance"

[[stance]]
id = "stone"
name = "Stone stance"

[[stance]]
id = "wind"
name = "Wind stance"
"##;

/// The built-in content with the fixtures above, on `map` named "The Pit" with `level` header
/// lines, the scenario with `scenario` lines.
fn pit(map: &str, level: &str, scenario: &str) -> Scene {
    (scene(map.trim_end())
        .without_hunger()
        .without_noticing()
        .without_hearing_checks())
    .file("data/factions/zz_fg.toml", FACTIONS)
    .file("data/creatures/zz_fg.toml", CREATURES)
    .file("data/objects/zz_fg.toml", OBJECTS)
    .file("data/stances.toml", STANCES)
    .level("name = \"The Pit\"")
    .level(level)
    .legend(
        'r',
        "creature = \"fg_rat\", carry = [\"fg_coin*7\", \"fg_sword\"], wield = \"fg_sword\"",
    )
    .legend('k', "creature = \"fg_brute\"")
    .legend('t', "creature = \"fg_turtle\"")
    .legend('l', "creature = \"fg_lurker\"")
    .start(scenario)
}

/// A test world on `map`, fully lit; the scenario has `extra` lines (the player's `hp` beyond
/// their Toughness, their stats).
fn world_on(map: &str, extra: &str) -> World {
    pit(map, "ambient = [255, 255, 255, 0]", extra).world()
}

fn actor(world: &World, id: u32) -> Option<&Actor> {
    world.state().actors.get(&ActorId(id))
}

#[test]
fn hit_points_are_toughness_plus_race_and_class_or_the_creatures_base() {
    let w = world_on(
        "#####\n#@.r#\n#.k.#\n#####\n",
        "hp = 7\nstats = { toughness = 14 }",
    );
    let player = w.state().player();
    assert_eq!((player.hp, player.max_hp(), player.hp_base), (21, 21, 7));
    assert_eq!(w.perception().own_hp(), (21, 21));
    let rat = actor(&w, 1).expect("rat");
    assert_eq!((rat.hp, rat.max_hp()), (4, 4), "Toughness 4, no base");
    let brute = actor(&w, 2).expect("brute");
    assert_eq!((brute.hp, brute.max_hp()), (40, 40));
    assert_eq!(rat.health(), Health::Unhurt);
}

#[test]
fn the_players_hit_points_come_from_toughness_and_race() {
    let content = builtin();
    let hp = |spec: &str| {
        let spec: crate::character::CharacterSpec = spec.parse().expect("a character");
        let w =
            World::with_character(content.clone(), "showcase", None, Some(&spec)).expect("world");
        let player = w.state().player();
        let toughness = i32::from(player.stats.score(crate::stats::Stat::Toughness));
        assert_eq!(player.hp, player.max_hp(), "{spec}: full at the start");
        (player.hp_base, player.max_hp() - toughness)
    };
    // The race's alone (a class adds none).
    for (spec, race) in [("dwarf,berserker", "dwarf"), ("elf,wizard", "elf")] {
        let theirs = content.race(race).expect("a race").hp;
        assert_eq!(hp(spec), (theirs, theirs), "{spec}");
    }
}

#[test]
fn defence_stacks_by_category_and_armour_caps_dexterity() {
    let mut w = world_on(
        "#####\n#@..#\n#####\n",
        "stats = { dexterity = 18 }\nhp = 10",
    );
    let content = w.content().clone();
    let id = |name: &str| content.object_id(name).expect(name);
    // Dexterity 18: +4 on its own.
    assert_eq!(w.perception().own_defence(), 14);
    let player = w.state.player;
    let me = w.state.actors.get_mut(&player).expect("player");
    me.edit(&content).inventory.set_stacks(
        ["fg_mail", "fg_buckler", "fg_staff"]
            .iter()
            .map(|o| crate::object::Stack::one(id(o)))
            .collect(),
        &content,
    );
    let slot = |s: &str| content.slot_id(s).expect(s);
    me.edit(&content)
        .inventory
        .put_on(&[slot("body")], 0, &content);
    me.edit(&content)
        .inventory
        .put_on(&[slot("off_hand")], 1, &content);
    me.edit(&content)
        .inventory
        .put_on(&[slot("main_hand")], 2, &content);
    let dv = me.defence(&content, Burden::Unburdened, None);
    // The mail caps Dexterity at +1; armour 5, shield 2, parry 3.
    assert_eq!(dv.bonus(Category::Dexterity), 1);
    assert_eq!(dv.bonus(Category::Armour), 5);
    assert_eq!(dv.bonus(Category::Shield), 2);
    assert_eq!(dv.bonus(Category::Parry), 3);
    assert_eq!(dv.total(), 21);
    // A clumsy player keeps the whole penalty under armour (and a load).
    let mut clumsy = me.clone();
    clumsy.edit(&content).stats = crate::stats::Stats::from_data(
        &std::collections::BTreeMap::from([(crate::stats::Stat::Dexterity, 6)]),
        &Default::default(),
    )
    .expect("stats");
    assert_eq!(
        clumsy
            .defence(&content, Burden::Burdened, None)
            .bonus(Category::Dexterity),
        -2
    );
    // The turtle's shell is natural armour.
    let w = world_on("#####\n#@t.#\n#####\n", "hp = 10");
    let turtle = actor(&w, 1).expect("turtle");
    assert_eq!(
        turtle
            .defence(w.content(), Burden::Unburdened, None)
            .bonus(Category::Natural),
        15
    );
}

/// Rigs the next blow `attacker` strikes at `target`, `after` seconds from now (0: the player's
/// own action; a turn's 6: a creature's in the `wait` that passes it), to roll `natural`.
fn rig_blow(w: &mut World, (attacker, target): (ActorId, ActorId), after: u64, natural: i32) {
    let label = format!(
        "fight/strike/{}/{}",
        w.state.actors.key(attacker),
        w.state.actors.key(target)
    );
    let at = w.state.time.seconds() + after;
    crate::test_support::rig_all_at(w, at, [&label], |[mut r]| {
        crate::combat::roll_natural(&mut r) == natural
    });
}

/// A brute next to a rat of 1 hit point that wields a sword and carries coins; the player
/// across the room. The brute's next blow at the rat is a sure hit.
fn the_brute_and_the_rat() -> World {
    let mut w = world_on("######\n#@...#\n#..kr#\n######\n", "hp = 1000");
    let (brute, rat) = (ActorId(1), ActorId(2));
    w.state.actors.get_mut(&rat).expect("the rat").hp = 1;
    rig_blow(&mut w, (brute, rat), 6, 24);
    w
}

#[test]
fn a_creature_killed_drops_what_it_carried_and_is_gone() {
    let mut w = the_brute_and_the_rat();
    let (brute, rat) = (ActorId(1), ActorId(2));
    let out = w.apply(&Action::Wait);
    let at = out.events.iter().find_map(|e| match *e {
        Event::Died { actor, at, .. } if actor == rat => Some(at),
        _ => None,
    });
    assert_eq!(at, Some(Pos::new(4, 2)), "the brute killed the rat");
    let at = Pos::new(4, 2);
    assert!(actor(&w, rat.0).is_none(), "it is gone");
    assert!(actor(&w, brute.0).is_some());
    let content = w.content().clone();
    let pile: Vec<String> = (w.state().current().objects_at(at).iter())
        .map(|s| s.describe(&content))
        .collect();
    assert_eq!(pile, ["7 coins", "a sword"]);
    let shown = messages(&w);
    let i = shown.iter().position(|m| m == "The giant rat dies.");
    let i = i.expect("its death was said");
    assert!(
        shown[i - 1].starts_with("The kobold brute hits the giant rat"),
        "{shown:?}"
    );
    // The pile is seen, and remembered.
    assert_eq!(w.perception().objects(at).len(), 2);
}

#[test]
fn nothing_more_comes_from_a_dead_creature() {
    let mut w = the_brute_and_the_rat();
    let rat = ActorId(2);
    run(&mut w, "wait");
    assert!(actor(&w, rat.0).is_none());
    let later: Vec<Event> = run(&mut w, "wait*5")
        .into_iter()
        .flat_map(|out| out.events)
        .collect();
    assert!(
        later
            .iter()
            .all(|e| !matches!(e, Event::Attacked { attacker, .. } if *attacker == rat))
    );
}

#[test]
fn who_burns_to_death_is_told_once_and_only_if_seen() {
    // The player strikes the turtle as one rat burns behind it and one beyond a wall.
    let mut w = world_on("########\n#@tr#r.#\n########\n", "hp = 1000");
    let (seen, unseen) = (ActorId(2), ActorId(3));
    let grass = w.content.terrain_id("grass").expect("grass");
    for rat in [seen, unseen] {
        w.state.actors.get_mut(&rat).expect("a rat").hp = 1;
        let at = w.state.actors[&rat].pos;
        w.set_terrain(at, grass);
        w.ignite(w.content.damage_type_id("fire"), &[at]);
    }
    let out = w.apply(&Action::Move(Dir::E));
    assert!(
        actor(&w, 2).is_none() && actor(&w, 3).is_none(),
        "both died"
    );
    let died: Vec<ActorId> = (out.events.iter())
        .filter_map(|e| match *e {
            Event::Died { actor, .. } => Some(actor),
            _ => None,
        })
        .collect();
    assert_eq!(died, [seen]);
    let told = messages(&w);
    let count = told.iter().filter(|l| *l == "The giant rat dies.").count();
    assert_eq!(count, 1, "{told:?}");
}

/// The player beside a rat of 1 hit point that wields a sword and carries coins, their next
/// blow at it a sure hit.
fn beside_the_rat() -> World {
    let mut w = world_on("#####\n#@r.#\n#####\n", "hp = 1000");
    let (player, rat) = (w.state.player, ActorId(1));
    w.state.actors.get_mut(&rat).expect("the rat").hp = 1;
    rig_blow(&mut w, (player, rat), 0, 24);
    w
}

#[test]
fn the_player_kills_what_they_hit_and_hears_of_it_at_once() {
    let mut w = beside_the_rat();
    w.apply(&Action::Move(Dir::E));
    assert!(actor(&w, 1).is_none(), "the rat died");
    let shown = messages(&w);
    let i = shown.iter().position(|m| m == "The giant rat dies.");
    let i = i.expect("its death was said");
    assert!(
        shown[i - 1].starts_with("You hit the giant rat"),
        "{shown:?}"
    );
}

#[test]
fn stepping_onto_what_a_kill_left_tells_of_it() {
    let mut w = beside_the_rat();
    run(&mut w, "move:E move:E");
    assert_eq!(w.player_pos(), Pos::new(2, 1));
    assert_eq!(
        messages(&w).last().map(String::as_str),
        Some("There are several objects here.")
    );
}

#[test]
fn hit_points_come_back_with_time_by_toughness() {
    // Toughness 10: a hit point every 240 s of game time.
    let mut w = world_on("#####\n#@..#\n#####\n", "hp = 10");
    let player = w.state.player;
    w.state.actors.get_mut(&player).expect("player").hp = 5;
    // 39 turns of 6 s: 234 s, not yet (its progress counts hundredths of a second at the
    // normal pace); the 40th makes 240 s.
    run(&mut w, "wait*39");
    assert_eq!(w.state().player().hp, 5);
    assert_eq!(w.state().player().regen, 23_400);
    w.apply(&Action::Wait);
    assert_eq!(w.state().player().hp, 6);
    assert_eq!(w.state().player().regen, 0);
    // An hour's rest (twice as fast as waiting: 30) fills them up to the maximum of 20.
    w.apply(&Action::Rest(Rest::For(Duration::hours(1))));
    assert_eq!(w.state().player().hp, 20);
    assert_eq!(w.state().player().regen, 0, "nothing banked at full health");
    // Toughness 25: a minute each.
    let mut w = world_on(
        "#####\n#@..#\n#####\n",
        "hp = 10\nstats = { toughness = 25 }",
    );
    w.state.actors.get_mut(&player).expect("player").hp = 1;
    run(&mut w, "wait*10");
    assert_eq!(w.state().player().hp, 2);
    run(&mut w, "wait*20");
    assert_eq!(w.state().player().hp, 4);
}

/// The player, weak and with few hit points, next to the brute, whose next blow (in the turn a
/// `wait` passes) is a sure hit.
fn doomed() -> World {
    let mut w = world_on("#####\n#@k.#\n#####\n", "hp = 0\nstats = { toughness = 1 }");
    let player = w.state.player;
    rig_blow(&mut w, (ActorId(1), player), 6, 24);
    w
}

/// [`doomed`], killed by the brute: and the outcome of the turn it died in.
fn dead() -> (World, Outcome) {
    let mut w = doomed();
    let out = w.apply(&Action::Wait);
    assert!(w.death().is_some(), "the brute killed the player");
    (w, out)
}

#[test]
fn no_one_is_recorded_as_their_own_killer() {
    let mut w = doomed();
    let (player, now) = (w.player_id(), w.time());
    w.dies(player, Some(player), None, now, &mut Vec::new());
    assert_eq!(w.death().expect("dead").by, None);
}

#[test]
fn the_players_death_is_recorded_with_its_place_time_and_killer() {
    let (w, out) = dead();
    let death = w.death().expect("dead").clone();
    assert_eq!(crate::test_support::place_text(&w, &death.place), "The Pit");
    assert_eq!(death.turn, w.turn());
    assert_eq!(death.time, w.time());
    let brute = w.content().creature_id("fg_brute");
    assert_eq!(death.by, brute, "seen");
    assert!(out.events.contains(&Event::Died {
        actor: w.player_id(),
        at: Pos::new(1, 1),
        of: None
    }));
    assert_eq!(messages(&w).last().map(String::as_str), Some("You die..."));
    assert!(w.state().player().hp <= 0);
    assert_eq!(w.perception().own_hp().0, 0);
}

#[test]
fn after_death_every_action_is_refused_and_no_time_passes() {
    let (mut w, _) = dead();
    let (turn, time, hash) = (w.turn(), w.time(), w.state_hash());
    for action in parse_actions("wait move:E rest:1h skip:1h").expect("actions") {
        assert_eq!(w.apply(&action), Outcome::default());
    }
    assert_eq!((w.turn(), w.time(), w.state_hash()), (turn, time, hash));
}

#[test]
fn a_save_of_a_dead_run_loads_dead() {
    // A dev tool may keep one; the game deletes it.
    let (w, _) = dead();
    let bytes = crate::save::encode(&w);
    let loaded = crate::save::decode(&bytes, w.content().clone()).expect("loads");
    assert_eq!(loaded.death(), w.death());
}

#[test]
fn something_unseen_kills_the_player_in_the_dark() {
    // A lurker with darkvision next to the player in the dark: the death names no killer.
    let mut w = pit(
        "#####\n#@l.#\n#####\n",
        "ambient = [0, 0, 0, 0]",
        "hp = 0\nstats = { toughness = 1 }",
    )
    .world();
    let player = w.state.player;
    rig_blow(&mut w, (ActorId(1), player), 6, 24);
    let last = w.apply(&Action::Wait);
    assert_eq!(w.death().map(|d| d.by), Some(None));
    let shown = messages(&w);
    assert!(
        shown.iter().any(|m| m.starts_with("Something hits you")),
        "{shown:?}"
    );
    assert_eq!(shown.last().map(String::as_str), Some("You die..."));
    // The player's own death reaches presentation; the unseen blow does not.
    assert!(
        last.events
            .iter()
            .all(|e| !matches!(e, Event::Attacked { .. }))
    );
    assert!(last.events.iter().any(|e| matches!(e, Event::Died { .. })));
}

/// The brute-and-rat fight, `n` waits of it, with its replay.
fn a_fight(n: usize) -> (World, Replay) {
    let mut w = world_on("######\n#@...#\n#..kr#\n######\n", "hp = 1000");
    let mut replay = Replay::new(&w);
    for _ in 0..n {
        w.apply(&Action::Wait);
        replay.push(&Action::Wait, &w);
    }
    (w, replay)
}

#[test]
fn fights_replay_exactly() {
    let (a, replay) = a_fight(12);
    let (b, _) = a_fight(12);
    assert_eq!(a.state_hash(), b.state_hash());
    assert_eq!(a.messages(), b.messages());
    let verified = Replay::from_json(&replay.to_json())
        .expect("json")
        .run(a.content().clone())
        .expect("the replay verifies");
    assert_eq!(verified.state_hash(), a.state_hash());
}

#[test]
fn a_fight_saved_midway_goes_on_the_same() {
    // Hurt actors, banked regeneration.
    let (mut a, _) = a_fight(3);
    let bytes = crate::save::encode(&a);
    let mut loaded = crate::save::decode(&bytes, a.content().clone()).expect("loads");
    assert_eq!(loaded.state(), a.state());
    run(&mut a, "wait*8");
    run(&mut loaded, "wait*8");
    assert_eq!(loaded.state_hash(), a.state_hash());
}

/// The archer test world on `map` (`a`: a kobold archer with a bow and 9 arrows ready, `b`:
/// with the bow alone), the player with hit points to spare.
fn archery(map: &str) -> World {
    let archer = "[[creature]]\nid = \"fg_archer\"\nname = \"kobold archer\"\nglyph = \"k\"\n\
                  fg = \"#a0a040\"\nweight = 20000\nfaction = \"fg_kobolds\"\ncombat = \"ranged\"\n\
                  range = 6\nstats = { strength = 8, dexterity = 16 }\n";
    (pit(map, "ambient = [255, 255, 255, 0]", "hp = 1000"))
        .legend(
            'a',
            "creature = \"fg_archer\", carry = [\"fg_bow\", \"fg_arrow*9\"], \
             wield = [\"fg_bow\", \"fg_arrow\"]",
        )
        .legend(
            'b',
            "creature = \"fg_archer\", carry = [\"fg_bow\"], wield = \"fg_bow\"",
        )
        .file("data/creatures/zz_fg_archer.toml", archer)
        .world()
}

/// The archer across the room from the player, its next shot rigged to roll `natural`.
fn shot_at(natural: i32) -> World {
    let mut w = archery("#######\n#@...a#\n#######\n");
    let player = w.state.player;
    rig_blow(&mut w, (ActorId(1), player), 0, natural);
    w
}

/// The shots the archer loosed in `out`.
fn shots(w: &World, out: &Outcome) -> Vec<Option<Strike>> {
    let arrow = w.content().object_id("fg_arrow");
    (out.events.iter())
        .filter_map(|e| match *e {
            Event::Attacked {
                attacker: ActorId(1),
                kind: AttackKind::Ranged,
                strike,
                with,
                ..
            } => {
                assert_eq!(with, arrow, "an arrow flies");
                Some(strike)
            }
            _ => None,
        })
        .collect()
}

#[test]
fn a_creatures_bow_is_rolled_with_its_dexterity_and_its_strength_short() {
    // Dexterity 16 (+3), 6 Strength short of the bow's 14: −6 to hit and to damage.
    let w = archery("#######\n#@...a#\n#######\n");
    let profile = actor(&w, 1)
        .and_then(|a| a.ranged(w.content()))
        .expect("a bow");
    assert_eq!((profile.to_hit, profile.bonus, profile.crit), (-3, -6, 3));
}

#[test]
fn a_creature_with_a_bow_ready_shoots_and_its_arrow_comes_down_at_the_target() {
    // Hit or miss, the arrow falls where the player stands (the wall is behind them).
    for natural in [24, 2] {
        let mut w = shot_at(natural);
        let out = w.apply(&Action::Wait);
        let shot = shots(&w, &out);
        assert_eq!(shot.len(), 1, "one shot");
        assert_eq!(shot[0].is_some_and(Strike::is_hit), natural == 24);
        let arrow = w.content().object_id("fg_arrow").expect("arrow");
        let (level, _) = w.ground_truth();
        assert_eq!(level.objects_at(Pos::new(1, 1)), [Stack::new(arrow, 1)]);
    }
}

#[test]
fn an_arrow_that_hits_hurts_and_is_told() {
    let mut w = shot_at(24);
    w.apply(&Action::Wait);
    assert!(w.state().player().hp < w.state().player().max_hp());
    let shown = messages(&w);
    assert!(
        shown
            .iter()
            .any(|m| m.starts_with("The kobold archer shoots you.")
                || m.starts_with("The kobold archer shoots you hard!")),
        "{shown:?}"
    );
}

#[test]
fn a_creature_out_of_arrows_fights_in_melee() {
    let mut w = archery("#######\n#@b...#\n#######\n");
    let out = w.apply(&Action::Wait);
    assert!(
        out.events.iter().any(|e| matches!(
            e,
            Event::Attacked {
                attacker: ActorId(1),
                kind: AttackKind::Melee,
                ..
            }
        )),
        "{:?}",
        out.events
    );
}

fn take(world: &mut World, stance: CombatStance) {
    world.apply(&Action::SetStance(stance.to_string()));
}

#[test]
fn each_stance_changes_to_hit_damage_and_defence_as_its_data_says() {
    let mut w = world_on("#####\n#@..#\n#####\n", "");
    let content = w.content().clone();
    let neutral = w.state().player().melee(&content);
    let dv = w.perception().own_defence();
    for (stance, to_hit, damage, dodge) in [
        (CombatStance::Aggressive, 1, 2, -3),
        (CombatStance::Neutral, 0, 0, 0),
        (CombatStance::Defensive, -2, -1, 2),
        (CombatStance::Coward, -4, -3, 4),
    ] {
        take(&mut w, stance);
        assert_eq!(w.perception().own_stance(), stance);
        let profile = w.state().player().melee(&content);
        assert_eq!(profile.to_hit - neutral.to_hit, to_hit, "{stance}");
        assert_eq!(profile.bonus - neutral.bonus, damage, "{stance}");
        assert_eq!(profile.damage, neutral.damage);
        let shown = w.perception().own_defence();
        assert_eq!(shown, w.defence_of(ActorId(0)).total());
        // The Defence the attacks roll against: Dodge stacks, Parry only if it beats the weapon.
        let parry = i32::from(stance == CombatStance::Defensive);
        assert_eq!(shown - dv, dodge + parry, "{stance}");
    }
}

#[test]
fn stance_parry_counts_only_when_it_beats_the_weapons() {
    let mut w = world_on("#####\n#@..#\n#####\n", "");
    let content = w.content().clone();
    let staff = content.object_id("fg_staff").expect("staff");
    let slot = content.slot_id("main_hand").expect("slot");
    let me = w.state.actors.get_mut(&ActorId(0)).expect("player");
    me.edit(&content)
        .inventory
        .set_stacks(vec![crate::object::Stack::one(staff)], &content);
    me.edit(&content).inventory.put_on(&[slot], 0, &content);
    let dv = w.perception().own_defence();
    take(&mut w, CombatStance::Defensive);
    // Dodge +2; the staff's parry of 3 beats the stance's 1.
    assert_eq!(w.perception().own_defence() - dv, 2);
}

#[test]
fn creatures_stay_neutral_and_the_stance_is_the_players() {
    let mut w = world_on("######\n#@.kr#\n######\n", "");
    take(&mut w, CombatStance::Coward);
    for id in [1, 2] {
        assert_eq!(
            actor(&w, id).expect("creature").stance,
            CombatStance::Neutral
        );
    }
}

#[test]
fn a_coward_s_attacks_cost_more_and_other_actions_do_not() {
    let mut w = world_on("#####\n#@r.#\n#####\n", "");
    let me = ActorId(0);
    // Every attack: a blow, a kick, a shot, a throw (priced alike when nothing is wielded or
    // readied); then what is no attack: waiting, reloading, and kicking a door.
    let prices = |w: &World| {
        let attack = |kind, attack_kind| {
            let skills = w.skills_of(me, attack_kind, None);
            w.attack_price(me, kind, None, skills)
        };
        let unarmed = w.content().weapon_skills().of_role(Role::Unarmed);
        let shot = w.skills_of(me, AttackKind::Ranged, None);
        [
            attack(ActionKind::Melee, AttackKind::Melee),
            w.attack_price(me, ActionKind::Kick, None, AttackSkills::only(unarmed)),
            attack(ActionKind::Shoot, AttackKind::Ranged),
            attack(ActionKind::Throw, AttackKind::Thrown),
            w.price_of(me, ActionKind::Wait),
            w.reload_price(me, shot),
            w.price_of(me, ActionKind::Kick),
        ]
    };
    let base = prices(&w);
    for stance in [CombatStance::Aggressive, CombatStance::Defensive] {
        take(&mut w, stance);
        assert_eq!(prices(&w), base, "{stance}");
    }
    take(&mut w, CombatStance::Coward);
    let coward = prices(&w);
    for (i, (now, was)) in coward.iter().zip(base).enumerate() {
        let dearer = if i < 4 { was * 5 / 4 } else { was };
        assert_eq!(*now, dearer, "price {i}: attacks only");
    }
}

#[test]
fn a_cowards_flight_is_cheaper_and_quieter_only_away_from_adjacent_hostiles() {
    // The brute (hostile) stands east of the player; the rat in the corner is out of reach.
    let mut w = world_on("#######\n#.....#\n#..@k.#\n#.....#\n#######\n", "");
    let step_to = |w: &World, to: Pos| {
        let terrain = w.state.current().terrain.get(to).copied().expect("cell");
        let def = w.content.terrain(terrain);
        let fleeing = w.flees(ActorId(0), to);
        (fleeing, w.step_price(ActorId(0), def, fleeing))
    };
    let (west, north, south_west) = (Pos::new(2, 2), Pos::new(3, 1), Pos::new(2, 3));
    let (_, plain) = step_to(&w, west);
    // Neutral never flees, whatever stands next to it.
    assert_eq!(step_to(&w, west), (false, plain));
    take(&mut w, CombatStance::Coward);
    assert_eq!(step_to(&w, west), (true, plain * 4 / 5));
    assert_eq!(step_to(&w, south_west), (true, plain * 4 / 5));
    // Stepping to a cell still next to the brute is not a flight.
    assert_eq!(step_to(&w, north), (false, plain));
    // Nor is a step with no hostile beside the player.
    let mut alone = world_on("#######\n#.....#\n#..@..#\n#.....#\n#######\n", "");
    take(&mut alone, CombatStance::Coward);
    assert_eq!(step_to(&alone, west), (false, plain));
    // A defensive stance has no flight to speak of.
    take(&mut w, CombatStance::Defensive);
    assert_eq!(step_to(&w, west), (false, plain));
}

#[test]
fn a_cowards_flight_makes_half_the_noise() {
    let loudness = |stance, fleeing| {
        // The built-in player's footsteps, and ears for the brute.
        let creatures = CREATURES.replace("base_hp = 20\n", "base_hp = 20\nears = 1\n");
        let mut w = (pit(
            "#######\n#.....#\n#..@k.#\n#.....#\n#######\n",
            "ambient = [255, 255, 255, 0]",
            "",
        ))
        .file("data/creatures/zz_fg.toml", &creatures)
        .world();
        take(&mut w, stance);
        let to = Pos::new(2, 2);
        w.state.actors.get_mut(&ActorId(0)).expect("player").pos = to;
        w.state
            .actors
            .get_mut(&ActorId(1))
            .expect("brute")
            .heard
            .clear();
        w.make_step_noise(ActorId(0), to, fleeing);
        let heard = &w.state.actors[&ActorId(1)].heard;
        heard.first().map_or(0, |h| h.loudness)
    };
    let loud = loudness(CombatStance::Neutral, true);
    assert!(loud > 0);
    assert_eq!(loudness(CombatStance::Coward, false), loud, "not fleeing");
    let quiet = loudness(CombatStance::Coward, true);
    // Half as loud where it is made, so less where it is heard.
    assert!(quiet > 0 && quiet < loud, "{quiet} {loud}");
}

#[test]
fn taking_a_stance_takes_no_time_and_says_so() {
    let mut w = world_on("######\n#@.kr#\n######\n", "hp = 1000");
    let (turn, time, energy) = (w.state.turn, w.state.time, w.state().player().energy);
    let outcome = run(&mut w, "stance:aggressive").remove(0);
    assert_eq!(
        (w.state.turn, w.state.time, w.state().player().energy),
        (turn, time, energy)
    );
    assert!(outcome.events.is_empty());
    assert_eq!(
        messages(&w).last().map(String::as_str),
        Some("You take an aggressive stance.")
    );
    for (text, said) in [
        ("stance:neutral", "You take a neutral stance."),
        ("stance:defensive", "You take a defensive stance."),
        ("stance:coward", "You take a cowardly stance."),
    ] {
        run(&mut w, text);
        assert_eq!(messages(&w).last().map(String::as_str), Some(said));
    }
}

#[test]
fn a_stance_that_is_no_id_is_no_action() {
    // A plain id may be a martial stance's: the world refuses one no row has
    // (`martial_stance_tests.rs`).
    assert!("stance:bra-ve".parse::<Action>().is_err());
}

/// A run that takes two stances and waits after each, with its replay.
fn stances_taken() -> (World, Replay) {
    let mut w = world_on("######\n#@.kr#\n######\n", "hp = 1000");
    let mut replay = Replay::new(&w);
    for action in parse_actions("stance:aggressive wait stance:coward wait").expect("actions") {
        w.apply(&action);
        replay.push(&action, &w);
    }
    (w, replay)
}

#[test]
fn stances_are_recorded_in_a_replay() {
    let (w, replay) = stances_taken();
    let verified = Replay::from_json(&replay.to_json())
        .expect("json")
        .run(w.content().clone())
        .expect("the replay verifies");
    assert_eq!(verified.state_hash(), w.state_hash());
    assert_eq!(verified.state().player().stance, CombatStance::Coward);
}

#[test]
fn a_stance_survives_a_save() {
    let (w, _) = stances_taken();
    let loaded = crate::save::decode(&crate::save::encode(&w), w.content().clone()).expect("loads");
    assert_eq!(loaded.state(), w.state());
    assert_eq!(loaded.perception().own_stance(), CombatStance::Coward);
}

#[test]
fn the_stance_is_part_of_the_state_hash() {
    // The same actions without the stances differ.
    let (w, _) = stances_taken();
    let mut other = world_on("######\n#@.kr#\n######\n", "hp = 1000");
    run(&mut other, "wait wait");
    assert_ne!(other.state_hash(), w.state_hash());
}

#[test]
fn the_stances_to_hit_counts_in_the_attack_roll() {
    // Exhaustive over the attack roll at the rat: every roll that lands at neutral lands
    // aggressive, and one more does; every roll that lands defensive lands at neutral, and
    // neutral lands more. (A coward's blow is slower, so it is struck at another moment; its −4
    // is the stance's data, `each_stance_changes_to_hit_damage_and_defence_as_its_data_says`.)
    let lands = |stance| {
        let mut base = world_on(
            "#####\n#@r.#\n#####\n",
            "hp = 1000\nstats = { strength = 10 }",
        );
        take(&mut base, stance);
        let (player, rat) = (base.state.player, ActorId(1));
        (2..=24)
            .filter(|&natural| {
                let mut w = base.clone();
                rig_blow(&mut w, (player, rat), 0, natural);
                let out = run(&mut w, "move:E").remove(0);
                (out.events.iter())
                    .any(|e| matches!(e, Event::Attacked { strike: Some(s), .. } if s.is_hit()))
            })
            .collect::<Vec<i32>>()
    };
    let (aggressive, neutral, defensive) = (
        lands(CombatStance::Aggressive),
        lands(CombatStance::Neutral),
        lands(CombatStance::Defensive),
    );
    assert!(neutral.iter().all(|n| aggressive.contains(n)) && aggressive.len() > neutral.len());
    assert!(defensive.iter().all(|n| neutral.contains(n)) && neutral.len() > defensive.len());
}

#[test]
fn a_second_blow_never_falls_on_the_dead_player() {
    let mut w = scene("#####\n#@g.#\n#####")
        .legend(
            'g',
            "creature = \"goblin_chief\", carry = [\"club\", \"short_sword\"]",
        )
        .world();
    let content = w.content.clone();
    let (player, chief) = (w.state.player, ActorId(1));
    let mut them = w.edit_actor(chief).expect("the chief");
    for (id, slot) in [("club", "main_hand"), ("short_sword", "off_hand")] {
        let object = content.object_id(id).expect(id);
        let item = (them.inventory.iter()).position(|s| s.object == object);
        let slot = content.slot_id(slot).expect(slot);
        (them.inventory).put_on(&[slot], item.expect(id), &content);
    }
    drop(them);
    assert!(w.state.actors[&chief].off_hand(&content).is_some());
    w.player_mut().hp = 1;
    crate::test_support::rig_blow(&mut w, (chief, player), crate::test_support::Rolled::Hit);
    let mut events = Vec::new();
    w.attack(chief, player, &mut events);
    w.perceive(&mut events);
    let count = |f: fn(&Event) -> bool| events.iter().filter(|e| f(e)).count();
    assert_eq!(count(|e| matches!(e, Event::Died { .. })), 1);
    assert_eq!(count(|e| matches!(e, Event::Attacked { .. })), 1);
}

#[test]
fn a_player_in_a_form_with_two_natural_attacks_strikes_with_both() {
    let bite = "[[creature.attack]]\ndamage = \"1d2\"\ndamage_type = \"piercing\"\n\
                name = \"bite\"\nverb = \"bites\"\n\n[[creature.attack]]";
    let den = scene("#####\n#@k.#\n#####")
        .legend('k', "creature = \"kobold\"")
        .edit("data/creatures/sheep.toml", "[creature.attack]", bite);
    let mut w = den.world();
    let (player, kobold) = (w.state.player, ActorId(1));
    crate::world::test_actors::sheep(&mut w, player);
    w.state.actors.get_mut(&kobold).expect("a kobold").hp = 1000;
    let mut events = Vec::new();
    w.player_attacks(kobold, true, &mut events);
    let struck: Vec<Option<u8>> = (events.iter())
        .filter_map(|e| match e {
            Event::Attacked {
                attacker, natural, ..
            } if *attacker == player => Some(*natural),
            _ => None,
        })
        .collect();
    assert_eq!(struck, [None, Some(1)]);
    let said = messages(&w);
    assert!(said.iter().any(|m| m.contains("butt")), "{said:?}");
}
