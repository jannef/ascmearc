//! Fighting styles in the world: each style's configuration, marks
//! earned only while fighting in it, its benefits on attacks, Defence, and prices, two-weapon
//! fighting (both hands strike, at penalties a style eases; the off hand only takes a light
//! weapon and draws on its own skill), the shield bash that may follow a blow, starting ranks
//! from classes, and all of it saved and replayed.

use crate::action::{AttackKind, parse_actions};
use crate::character::CharacterSpec;
use crate::combat::Category;
use crate::content::{ContentFiles, Grip, ObjectId, WeaponSkillId};
use crate::equipment;
use crate::replay::Replay;
use crate::test_support::CONTENT as BUILTIN;
use crate::test_support::{Rolled, rig_each};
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
"##;

// The dummy fights back with its bare hands (the player has hit points to spare): something to
// hit for as long as it takes.
// The duellist kobold fights with a blade in each hand.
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
id = "kobold"
name = "kobold"
glyph = "k"
fg = "#c08040"
weight = 25000
faction = "vermin"
base_hp = 1000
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
light_weapon = true
damage = "1d4"
category = "daggers"
range = 5

[[object]]
id = "knife"
name = "knife"
glyph = ")"
fg = "#c0c0c0"
class = "melee_weapons"
materials = ["steel"]
weight = 300
value = 0
slot = "main_hand"
light_weapon = true
damage = "1d3"
category = "daggers"

[[object]]
id = "greatsword"
name = "greatsword"
glyph = ")"
fg = "#c0c0c0"
class = "melee_weapons"
materials = ["steel"]
weight = 3000
value = 0
slot = "main_hand"
two_handed = true
damage = "2d6"
category = "great_blades"

[[object]]
id = "staff"
name = "staff"
glyph = ")"
fg = "#c0c0c0"
class = "melee_weapons"
materials = ["steel"]
weight = 2000
value = 0
slot = "main_hand"
two_handed = true
damage = "1d6"
category = "staves"
spell_hand = true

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

[[object]]
id = "rock"
name = "rock"
glyph = "*"
fg = "#c0c0c0"
class = "miscellaneous"
materials = ["steel"]
weight = 800
value = 0
stackable = true
slot = "missiles"
damage = "1d3"
category = "thrown"
range = 6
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
"k" = { terrain = "floor", creature = "kobold", carry = ["sword", "dagger"], wield = ["sword", "dagger"] }
"##;

const WEAPON_SKILLS: &str = include_str!("../../../../../assets/data/weapon_skills.toml");
/// The stances the martial styles above are fought in.
const STANCES: &str = include_str!("../../../../../assets/data/stances.toml");

/// The test content with a fully lit level on `map` and `tables` after it (`[[pile]]`s); the
/// scenario gives the player a thousand hit points.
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
        ("data/stances.toml", STANCES),
        (
            "data/materials.toml",
            "[[material]]\nid = \"steel\"\nname = \"steel\"\n",
        ),
        ("data/legend.toml", LEGEND),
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

/// The player beside a dummy (east), with room around.
const YARD: &str = "######\n#....#\n#.@d.#\n#....#\n######\n";

fn yard() -> World {
    World::new(content_with(YARD, ""), "yard", None).expect("world")
}

/// The player carries `objects` and wields or readies each in the first free slot it fits
/// (bolts and rocks come twenty to a stack): a second light weapon goes in the off hand.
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

fn id(w: &World, name: &str) -> WeaponSkillId {
    w.content().weapon_skills().id(name).expect(name)
}

fn training(w: &World, name: &str) -> Trained {
    w.state.player().weapon_skills.get(id(w, name))
}

/// Sets the player's value in skill or style `name`.
fn set(w: &mut World, name: &str, value: u16) {
    let skill = id(w, name);
    let player = w.state.player;
    let me = w.state.actors.get_mut(&player).expect("the player");
    me.weapon_skills.raise(skill, value);
}

/// The style the player fights in for a blow, by its id.
fn melee_style(w: &World) -> Option<String> {
    let me = w.state.player();
    (me.style(w.content(), AttackKind::Melee, None))
        .map(|s| w.content().weapon_skills().skill(s).id.clone())
}

/// The player's attacks in `outcome`: what each was made with.
fn players_attacks(w: &World, outcome: &Outcome) -> Vec<Option<ObjectId>> {
    (outcome.events.iter())
        .filter_map(|e| match e {
            Event::Attacked { attacker, with, .. } if *attacker == w.player_id() => Some(*with),
            _ => None,
        })
        .collect()
}

fn object(w: &World, name: &str) -> ObjectId {
    w.content().object_id(name).expect(name)
}

#[test]
fn each_style_has_its_configuration() {
    let cases: [(&[&str], Option<&str>); 9] = [
        // Bare hands are no grip's style: only a martial stance's (stance_style_tests.rs).
        (&[], None),
        (&["sword"], Some("duelist")),
        (&["dagger"], Some("duelist")),
        (&["sword", "dagger"], Some("twin_blades")),
        (&["dagger", "knife"], Some("twin_blades")),
        (&["greatsword"], Some("great_weapon")),
        (&["staff"], Some("staff_fighter")),
        (&["sword", "buckler"], Some("sword_and_board")),
        // A shield alone is no configuration of any style.
        (&["buckler"], None),
    ];
    for (held, style) in cases {
        let mut w = yard();
        arm(&mut w, held);
        assert_eq!(melee_style(&w).as_deref(), style, "{held:?}");
    }
    // The grips themselves.
    let mut w = yard();
    arm(&mut w, &["sword", "dagger"]);
    let grip = w.state.player().grip(w.content());
    let (long, daggers) = (id(&w, "long_blades"), id(&w, "daggers"));
    assert_eq!(grip, Some((Grip::TwoWeapons, vec![long, daggers])));
    // A shot is a marksman's, a throw a skirmisher's, whatever the hands hold; and the styles
    // in use are the hands', the readied launcher's, and throwing's when something is ready.
    let mut w = yard();
    arm(&mut w, &["sword", "crossbow", "bolt"]);
    let me = w.state.player();
    let content = w.content();
    let name = |s: Option<WeaponSkillId>| s.map(|s| content.weapon_skills().skill(s).id.clone());
    assert_eq!(
        name(me.style(content, AttackKind::Ranged, None)).as_deref(),
        Some("marksman")
    );
    let rock = object(&w, "rock");
    assert_eq!(
        name(me.style(content, AttackKind::Thrown, Some(rock))).as_deref(),
        Some("skirmisher")
    );
    assert_eq!(me.style(content, AttackKind::Spell, None), None);
    let in_use: Vec<String> = (w.perception().own_styles_in_use().into_iter())
        .map(|s| name(Some(s)).expect("a style"))
        .collect();
    assert_eq!(in_use, ["duelist", "marksman"]);
    let mut w = yard();
    arm(&mut w, &["rock"]);
    let in_use: Vec<String> = (w.perception().own_styles_in_use().into_iter())
        .map(|s| w.content().weapon_skills().skill(s).id.clone())
        .collect();
    assert_eq!(in_use, ["skirmisher"]);
}

#[test]
fn styles_train_only_in_their_configuration() {
    // A sword alone: duelist trains, sword and board does not.
    let mut w = yard();
    arm(&mut w, &["sword"]);
    for _ in 0..5 {
        w.apply(&Action::Move(Dir::E));
    }
    assert!(training(&w, "duelist") != Trained::default());
    assert!(training(&w, "long_blades") != Trained::default());
    assert_eq!(training(&w, "sword_and_board"), Trained::default());
    // Its marks are the weapon's: the same rules, the same curve.
    assert_eq!(training(&w, "duelist"), training(&w, "long_blades"));
    // With a buckler beside it: sword and board, not duelist; a bash trains it too.
    let mut w = yard();
    arm(&mut w, &["sword", "buckler"]);
    for action in ["move:E", "move:E", "bash:E", "bash:E"] {
        w.apply(&parse_actions(action).expect("an action")[0]);
    }
    assert!(training(&w, "sword_and_board") != Trained::default());
    assert_eq!(training(&w, "duelist"), Trained::default());
    // A buckler alone is no style: bashing trains shield bashing only.
    let mut w = yard();
    arm(&mut w, &["buckler"]);
    for _ in 0..4 {
        w.apply(&parse_actions("bash:E").expect("a bash")[0]);
    }
    assert!(training(&w, "shield_bash") != Trained::default());
    let styles: Vec<_> = (w.state.player().weapon_skills.trained())
        .filter(|(s, _)| w.content().weapon_skills().skill(*s).is_style())
        .collect();
    assert!(styles.is_empty(), "{styles:?}");
    // Bare fists outside a martial stance train no style; shots the marksman.
    let mut w = yard();
    for _ in 0..3 {
        w.apply(&Action::Move(Dir::E));
    }
    assert!(training(&w, "unarmed") != Trained::default());
    let styles: Vec<_> = (w.state.player().weapon_skills.trained())
        .filter(|(s, _)| w.content().weapon_skills().skill(*s).is_style())
        .collect();
    assert!(styles.is_empty(), "{styles:?}");
    let mut w = yard();
    arm(&mut w, &["crossbow", "bolt"]);
    w.apply(&parse_actions("fire:3,2").expect("a shot")[0]);
    assert!(training(&w, "marksman") != Trained::default());
    // A style's automatic roll is said after the blow, like a weapon's.
    let mut w = yard();
    arm(&mut w, &["staff"]);
    let staff = id(&w, "staff_fighter");
    let auto_at = w.content().weapon_skills().auto_at(staff, 10);
    let player = w.state.player;
    let me = w.state.actors.get_mut(&player).expect("the player");
    me.weapon_skills.set(
        staff,
        Trained {
            value: 10,
            marks: auto_at - 1,
        },
    );
    w.apply(&Action::Move(Dir::E));
    assert!(training(&w, "staff_fighter").value > 10);
    let said: Vec<String> = w.messages().iter().map(|m| m.display()).collect();
    assert!(
        said.contains(&"You feel more skilled at fighting with a staff.".to_string()),
        "{said:#?}"
    );
}

#[test]
fn style_ranks_add_to_attacks_defence_and_prices() {
    let player = |w: &World| w.state.player().clone();
    // Duelist 10: +5 to hit and +7 parry with a sword alone.
    let mut w = yard();
    arm(&mut w, &["sword"]);
    let content = w.content().clone();
    let (blow, dv) = (player(&w).melee(&content), w.perception().own_defence());
    set(&mut w, "duelist", 100);
    let trained = player(&w).melee(&content);
    assert_eq!(trained.to_hit, blow.to_hit + 5);
    assert_eq!(w.perception().own_defence(), dv + 7);
    let parry = w.defence_of(w.player_id()).bonus(Category::Parry);
    assert_eq!(parry, 7);
    // Sword and Board 10: +6 to the buckler's Shield; Duelist's parry is gone with it.
    let mut w = yard();
    arm(&mut w, &["sword", "buckler"]);
    set(&mut w, "duelist", 100);
    set(&mut w, "sword_and_board", 100);
    let dv = w.defence_of(w.player_id());
    assert_eq!(
        (dv.bonus(Category::Shield), dv.bonus(Category::Parry)),
        (8, 0)
    );
    // Great Weapon 10: +10 damage, a critical two more times (×4), and blows quicker by its
    // speed at 100.
    let mut w = yard();
    arm(&mut w, &["greatsword"]);
    let plain = player(&w).melee(&content);
    let me = w.player_id();
    let blow = player(&w).attack_skills(&content, AttackKind::Melee, None);
    let sword = player(&w).weapon_item(&content);
    let price = w.attack_price(me, ActionKind::Melee, sword, blow);
    set(&mut w, "great_weapon", 100);
    let great = player(&w).melee(&content);
    assert_eq!(
        (great.bonus, great.crit),
        (plain.bonus + 10, plain.crit + 2)
    );
    let quicker = w.attack_price(me, ActionKind::Melee, sword, blow);
    let style = content
        .weapon_skills()
        .id("great_weapon")
        .expect("great_weapon");
    let speed = i64::from(content.weapon_skills().benefit(style, 100).speed);
    assert_eq!(quicker, price / 6 * (100 - speed) / 100 * 6);
    // Staff Fighter 10 with the staff: +5 to hit, +7 parry. Great Weapon 10 gives it nothing
    // (no damage, no critical, and no Staff Fighter rank).
    let mut w = yard();
    arm(&mut w, &["staff"]);
    let plain = player(&w).melee(&content);
    set(&mut w, "great_weapon", 100);
    assert_eq!(training(&w, "staff_fighter").value, 0);
    let great = player(&w).melee(&content);
    assert_eq!(
        (great.to_hit, great.bonus, great.crit),
        (plain.to_hit, plain.bonus, plain.crit),
        "the staff is no great weapon"
    );
    set(&mut w, "staff_fighter", 100);
    assert_eq!(player(&w).melee(&content).to_hit, plain.to_hit + 5);
    assert_eq!(w.defence_of(w.player_id()).bonus(Category::Parry), 7);
    // Marksman 10: +6 to hit, shots quicker by its speed at 100, reloading 40 % quicker.
    let speed_at_100 = |style: &str| {
        let table = content.weapon_skills();
        i64::from(table.benefit(table.id(style).expect(style), 100).speed)
    };
    let mut w = yard();
    arm(&mut w, &["crossbow", "bolt"]);
    let shot = player(&w).ranged(&content).expect("a crossbow");
    let shoot = player(&w).attack_skills(&content, AttackKind::Ranged, None);
    let crossbow = player(&w).launcher_item(&content);
    let untrained = w.attack_price(me, ActionKind::Shoot, crossbow, shoot);
    set(&mut w, "marksman", 100);
    let aimed = player(&w).ranged(&content).expect("a crossbow");
    assert_eq!(aimed.to_hit, shot.to_hit + 6);
    let shoot = player(&w).attack_skills(&content, AttackKind::Ranged, None);
    let crossbow = player(&w).launcher_item(&content);
    assert_eq!(
        w.attack_price(me, ActionKind::Shoot, crossbow, shoot),
        untrained / 6 * (100 - speed_at_100("marksman")) / 100 * 6
    );
    assert_eq!(w.reload_price(me, shoot), 3600);
    // Skirmisher 10: +4 to hit and +5 damage on throws, quicker by its speed at 100.
    let mut w = yard();
    arm(&mut w, &["rock"]);
    let rock = object(&w, "rock");
    let item = (player(&w).inventory.iter())
        .position(|s| s.object == rock)
        .expect("the rocks");
    let throw = player(&w)
        .thrown(item, &content)
        .expect("a throwing weapon");
    let thrown = player(&w).attack_skills(&content, AttackKind::Thrown, Some(rock));
    // Twenty rocks are a burden: a throw takes 7.5 s.
    assert_eq!(w.attack_price(me, ActionKind::Throw, None, thrown), 7500);
    set(&mut w, "skirmisher", 100);
    let skirmish = player(&w)
        .thrown(item, &content)
        .expect("a throwing weapon");
    assert_eq!(
        (skirmish.to_hit, skirmish.bonus),
        (throw.to_hit + 4, throw.bonus + 5)
    );
    assert_eq!(
        w.attack_price(me, ActionKind::Throw, None, thrown),
        7500 * (100 - speed_at_100("skirmisher")) / 100
    );
    // A style's rank never helps another configuration: Duelist 10 with nothing in hand.
    let mut w = yard();
    let plain = player(&w).melee(&content);
    set(&mut w, "duelist", 100);
    assert_eq!(player(&w).melee(&content), plain);
}

#[test]
fn two_weapons_strike_twice_at_penalties_twin_blades_eases() {
    let mut w = yard();
    arm(&mut w, &["sword", "dagger"]);
    let content = w.content().clone();
    let dagger = object(&w, "dagger");
    let me = w.state.player().clone();
    // The sword alone, for comparison.
    let mut alone = yard();
    arm(&mut alone, &["sword"]);
    let single = alone.state.player().melee(&content);
    // Main hand −4, off hand −8, each with its own weapon's dice.
    let main = me.melee(&content);
    let (off, off_blow) = me.off_hand_blow(&content).expect("an off hand");
    assert_eq!(off, dagger);
    assert_eq!(main.to_hit, single.to_hit - 4);
    let dagger_alone = {
        let mut w = yard();
        arm(&mut w, &["dagger"]);
        w.state.player().melee(&content)
    };
    assert_eq!(off_blow.to_hit, dagger_alone.to_hit - 8);
    assert_eq!(off_blow.damage, dagger_alone.damage);
    // Twin Blades eases them: rank 4 by 2 and 3, rank 10 to nothing at all, and adds +2 to hit.
    set(&mut w, "twin_blades", 40);
    let me = w.state.player().clone();
    assert_eq!(me.melee(&content).to_hit, single.to_hit - 2);
    let (_, eased) = me.off_hand_blow(&content).expect("an off hand");
    assert_eq!(eased.to_hit, dagger_alone.to_hit - 5);
    set(&mut w, "twin_blades", 100);
    let me = w.state.player().clone();
    assert_eq!(me.melee(&content).to_hit, single.to_hit + 2);
    let (_, full) = me.off_hand_blow(&content).expect("an off hand");
    assert_eq!(full.to_hit, dagger_alone.to_hit + 2);
    // Every attack is two blows, the main hand's first; one action's time.
    let outcome = w.apply(&Action::Move(Dir::E));
    assert_eq!(players_attacks(&w, &outcome), [None, Some(dagger)]);
    assert_eq!(outcome.elapsed, Duration::seconds(6));
    // Each blow is said ("You hit the dummy. (×2)" when both hit).
    let blows: u32 = (w.messages().iter())
        .filter(|m| m.display().starts_with("You") && m.display().contains("the dummy"))
        .map(|m| m.count)
        .sum();
    assert_eq!(blows, 2);
    // The off hand trains its own weapon's skill, the main hand the sword's, and both the
    // style.
    let mut w = yard();
    arm(&mut w, &["sword", "dagger"]);
    for _ in 0..4 {
        w.apply(&Action::Move(Dir::E));
    }
    for skill in ["long_blades", "daggers", "twin_blades"] {
        assert!(training(&w, skill) != Trained::default(), "{skill}");
    }
    assert_eq!(training(&w, "duelist"), Trained::default());
    // The off hand's blow is made with the dagger, and worded so ("parries your dagger").
    let me = w.state.player();
    let words = super::fight::Words::of(me, AttackKind::Melee, Some(dagger), None, &content);
    assert_eq!(words.noun(), &crate::lang::Phrase::id("object:dagger"));
}

#[test]
fn the_off_hand_takes_only_light_weapons() {
    // The dagger and the sword lie at the player's feet.
    let pile = "[[pile]]\nat = [2, 2]\nobjects = [\"sword\", \"dagger\", \"buckler\"]\n";
    let content = content_with(YARD, pile);
    let mut w = World::new(content.clone(), "yard", None).expect("world");
    for action in parse_actions("pickup equip:main_hand:a").expect("actions") {
        w.apply(&action);
    }
    // The sword is not light: it does not go in the off hand.
    w.apply(&parse_actions("equip:off_hand:a").expect("an action")[0]);
    let said: Vec<String> = w.messages().iter().map(|m| m.display()).collect();
    assert!(
        said.iter().any(|m| m.contains("does not go there")),
        "{said:#?}"
    );
    // The dagger does, beside the sword: two weapons.
    w.apply(&parse_actions("equip:off_hand:b").expect("an action")[0]);
    let main = content.slot_id("main_hand").expect("main hand");
    let off = content.slot_id("off_hand").expect("off hand");
    let me = w.state.player();
    assert_eq!(
        (me.equipment.get(main), me.equipment.get(off)),
        (Some(0), Some(1))
    );
    assert_eq!(melee_style(&w).as_deref(), Some("twin_blades"));
    // A buckler in its place: weapon and shield.
    w.apply(&parse_actions("equip:off_hand:c").expect("an action")[0]);
    assert_eq!(melee_style(&w).as_deref(), Some("sword_and_board"));
    // A light weapon fits either hand; the main hand's things only the main hand.
    let (dagger, sword) = (object(&w, "dagger"), object(&w, "sword"));
    assert!(content.fits(dagger, main) && content.fits(dagger, off));
    assert!(content.fits(sword, main) && !content.fits(sword, off));
}

#[test]
fn creatures_fight_with_two_weapons_too() {
    // The kobold wields a sword and a dagger from its spawn; the player stands beside it.
    let mut w = World::new(content_with("#####\n#.@k#\n#####\n", ""), "yard", None).expect("world");
    let content = w.content().clone();
    let kobold = ActorId(1);
    let dagger = object(&w, "dagger");
    assert!(w.state.actors[&kobold].off_hand(&content).is_some());
    let mut offs = 0;
    for _ in 0..5 {
        let outcome = w.apply(&Action::Wait);
        let attacks: Vec<Option<ObjectId>> = (outcome.events.iter())
            .filter_map(|e| match e {
                Event::Attacked { attacker, with, .. } if *attacker == kobold => Some(*with),
                _ => None,
            })
            .collect();
        if !attacks.is_empty() {
            assert_eq!(attacks, [None, Some(dagger)]);
            offs += 1;
        }
    }
    assert!(offs > 0);
    // Creatures do not train.
    assert!(w.state.actors[&kobold].weapon_skills.is_empty());
}

/// The player (a sword and a buckler, Sword and Board at `value`) bumps the dummy, the blow
/// rigged to `rolled` and the follow-up bash's chance (`fight/bash/player`) to be made or not:
/// the world and what each of the player's attacks was made with.
fn bump(value: u16, rolled: Rolled, bashes: bool) -> (World, Vec<Option<ObjectId>>) {
    let mut w = yard();
    arm(&mut w, &["sword", "buckler"]);
    set(&mut w, "sword_and_board", value);
    let player = w.player_id();
    let dummy = w
        .state
        .actor_at(&w.state.current().record.id, Pos::new(3, 2))
        .expect("dummy")
        .id;
    let blow = crate::test_support::blow_label(&w, player, dummy);
    let rolls = |rng: &mut crate::rng::Rng| rolled.rolls(rng);
    let odds = (w
        .state
        .player()
        .attack_benefit(w.content(), AttackKind::Melee, None))
    .bash;
    let chance = |rng: &mut crate::rng::Rng| rng.chance(u32::from(odds)) == bashes;
    rig_each(&mut w, &[(&blow, &rolls), ("fight/bash/player", &chance)]);
    let outcome = w.apply(&Action::Move(Dir::E));
    let attacks = players_attacks(&w, &outcome);
    (w, attacks)
}

#[test]
fn untrained_sword_and_board_never_bashes() {
    // No chance, so no draw: what the rig asks of it does not matter.
    let (_, attacks) = bump(0, Rolled::Hit, false);
    assert_eq!(attacks, [None]);
}

#[test]
fn sword_and_board_follows_a_hit_with_a_shield_bash_by_its_chance() {
    let (w, attacks) = bump(100, Rolled::Hit, true);
    assert_eq!(attacks, [None, Some(object(&w, "buckler"))]);
}

#[test]
fn sword_and_board_bashes_not_when_its_chance_is_missed() {
    let (_, attacks) = bump(100, Rolled::Hit, false);
    assert_eq!(attacks, [None]);
}

#[test]
fn sword_and_board_never_follows_a_miss() {
    let (_, attacks) = bump(100, Rolled::Miss, true);
    assert_eq!(attacks, [None]);
}

#[test]
fn sword_and_boards_bash_trains_shield_bashing() {
    let (w, _) = bump(100, Rolled::Hit, true);
    assert!(training(&w, "shield_bash") != Trained::default());
}

/// Character `character`'s starting value in style `style` in a run with `seed`.
fn rank(character: &str, seed: u64, style: &str) -> u16 {
    let table = BUILTIN.weapon_skills();
    let spec: CharacterSpec = character.parse().expect("a character");
    let start = BUILTIN.scenario("showcase").expect("showcase").start;
    let skills = spec
        .start(&BUILTIN, seed, start)
        .expect("starts")
        .weapon_skills;
    skills.value(table.id(style).expect(style))
}

#[test]
fn starting_styles_come_from_the_class() {
    assert_eq!(rank("human,male,warrior", 7, "sword_and_board"), 10);
    assert_eq!(rank("half_orc,male,berserker", 3, "great_weapon"), 10);
    assert_eq!(rank("elf,female,ranger", 3, "marksman"), 10);
    assert_eq!(rank("human,male,wizard", 3, "staff_fighter"), 0);
}

#[test]
fn a_thief_starts_a_twin_blade_or_a_duelist_by_the_draw_never_both() {
    // The thief's styles are the choice alone: the first draw of their stream picks.
    let c = "human,female,thief";
    for (picked, want) in [(0, (10, 0)), (1, (0, 10))] {
        let seed = (0..1000u64)
            .find(|&seed| {
                let mut rng = crate::rng::Rng::stream(seed, &format!("character/styles/{c}"));
                rng.index(2) == picked
            })
            .expect("a seed");
        let got = (rank(c, seed, "twin_blades"), rank(c, seed, "duelist"));
        assert_eq!(got, want, "pick {picked}, seed {seed}");
    }
}

#[test]
fn the_same_seed_gives_the_same_starting_style() {
    assert_eq!(
        rank("human,female,thief", 5, "duelist"),
        rank("human,female,thief", 5, "duelist")
    );
}

#[test]
fn starting_styles_roll_from_their_own_stream_and_move_no_other_roll() {
    // Without them the stats and the weapon skills are the same.
    let table = BUILTIN.weapon_skills();
    let mut files = ContentFiles::builtin();
    files.edit_table("classes", |text| {
        // Kit lines that go with what a class trains go too (some would name a style the class
        // no longer trains).
        (text.lines())
            .filter(|l| !l.starts_with("style") && !l.contains("trained ="))
            .map(|l| format!("{l}\n"))
            .collect()
    });
    let without = Content::load(&files).expect("valid");
    let start = BUILTIN.scenario("showcase").expect("showcase").start;
    for character in [
        "human,female,thief",
        "human,male,ascetic",
        "half_orc,male,berserker",
    ] {
        let spec: CharacterSpec = character.parse().expect("a character");
        for seed in 0..10 {
            let with = spec.start(&BUILTIN, seed, start).expect("starts");
            let plain = spec.start(&without, seed, start).expect("starts");
            assert_eq!(with.stats, plain.stats, "{character} {seed}");
            assert_eq!(with.skills, plain.skills);
            let weapons = |s: &WeaponSkills| -> Vec<(WeaponSkillId, Trained)> {
                (s.trained())
                    .filter(|(id, _)| !table.skill(*id).is_style())
                    .collect()
            };
            assert_eq!(weapons(&with.weapon_skills), weapons(&plain.weapon_skills));
            assert!(
                with.weapon_skills
                    .trained()
                    .any(|(id, _)| table.skill(id).is_style())
            );
        }
    }
}

/// A sword and a dagger picked up and wielded, two bumps at the dummy with both: the content,
/// the world, and its replay.
fn twin_blades() -> (Arc<Content>, World, Replay) {
    let pile = "[[pile]]\nat = [2, 2]\nobjects = [\"sword\", \"dagger\"]\n";
    let content = content_with(YARD, pile);
    let mut w = World::new(content.clone(), "yard", None).expect("world");
    let mut replay = Replay::new(&w);
    let actions = "pickup equip:main_hand:a equip:off_hand:b move:E*2";
    for action in parse_actions(actions).expect("actions") {
        w.apply(&action);
        replay.push(&action, &w);
    }
    // Every blow earns marks, hit or miss.
    assert!(training(&w, "twin_blades") != Trained::default());
    (content, w, replay)
}

#[test]
fn a_fight_with_two_weapons_replays_exactly() {
    let (content, w, replay) = twin_blades();
    let replayed = Replay::from_json(&replay.to_json())
        .expect("json")
        .run(content)
        .expect("the replay verifies");
    assert_eq!(replayed.state_hash(), w.state_hash());
}

#[test]
fn the_hash_covers_a_styles_rank() {
    let (_, w, _) = twin_blades();
    let mut other = w.clone();
    set(&mut other, "twin_blades", 50);
    assert_ne!(other.state_hash(), w.state_hash());
}

#[test]
fn a_save_keeps_the_styles_and_the_off_hands_weapon() {
    let (content, w, _) = twin_blades();
    let bytes = crate::save::encode(&w);
    let loaded = crate::save::decode(&bytes, content.clone()).expect("loads");
    assert_eq!(loaded.state(), w.state());
    assert_eq!(loaded.state_hash(), w.state_hash());
    assert!(loaded.state().player().off_hand(&content).is_some());
}
