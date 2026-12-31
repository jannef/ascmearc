//! Fighting styles in the world: each style's configuration, marks
//! earned only while fighting in it, its benefits on attacks, Defence, and prices, two-weapon
//! fighting (both hands strike, at penalties a style eases; the off hand only takes a light
//! weapon and draws on its own skill), the shield bash that may follow a blow, starting ranks
//! from classes, and all of it saved and replayed.

use crate::action::{AttackKind, parse_actions};
use crate::character::CharacterSpec;
use crate::combat::{Category, Defence, Profile};
use crate::content::{Grip, ObjectId, WeaponSkillId};
use crate::object::Stack;
use crate::test_support::{
    CONTENT as BUILTIN, Rolled, Scene, object, replays_and_saves, rig_each, rig_hits, rig_seed,
    scene, started_to_hit, wear,
};
use crate::weapon_skills::{Trained, WeaponSkills};
use crate::world::*;

// The dummy fights back with its bare hands (the player has hit points to spare): something to
// hit for as long as it takes.
// The duellist kobold fights with a blade in each hand.
const CREATURES: &str = r##"
[[creature]]
id = "st_dummy"
name = "dummy"
glyph = "d"
fg = "#806040"
weight = 4000
faction = "vermin"
base_hp = 1000

[[creature]]
id = "st_kobold"
name = "kobold"
glyph = "k"
fg = "#c08040"
weight = 25000
faction = "vermin"
base_hp = 1000
"##;

const OBJECTS: &str = r##"
[[object]]
id = "st_sword"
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
id = "st_dagger"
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
id = "st_knife"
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
id = "st_greatsword"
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
id = "st_staff"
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
id = "st_buckler"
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
id = "st_crossbow"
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
id = "st_bolt"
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
id = "st_rock"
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

/// A fully lit level on `map` with the fixtures above, every weapon skill's marks worth whole
/// (so a blow's marks are its earned marks); the player has a thousand hit points.
fn ground(map: &str) -> Scene {
    (scene(map.trim_end()).without_hunger().whole_weapon_marks())
        .without_noticing()
        .without_hearing_checks()
        .legend('d', "creature = \"st_dummy\"")
        .legend(
            'k',
            "creature = \"st_kobold\", carry = [\"st_sword\", \"st_dagger\"], \
             wield = [\"st_sword\", \"st_dagger\"]",
        )
        .file("data/creatures/zz_st.toml", CREATURES)
        .file("data/objects/zz_st.toml", OBJECTS)
}

/// The player beside a dummy (east), with room around.
const YARD: &str = "######\n#....#\n#.@d.#\n#....#\n######\n";

fn yard() -> World {
    ground(YARD).world()
}

/// The player carries `objects` and wields or readies each in the first free slot it fits
/// (bolts and rocks come twenty to a stack): a second light weapon goes in the off hand.
fn arm(w: &mut World, objects: &[&str]) {
    let player = w.state.player;
    for name in objects {
        let object = object(w, name);
        let count = if w.content().object(object).stackable {
            20
        } else {
            1
        };
        wear(w, player, Stack::new(object, count));
    }
}

fn id(w: &World, name: &str) -> WeaponSkillId {
    w.content().weapon_skills().id(name).expect(name)
}

fn training(w: &World, name: &str) -> Trained {
    w.state.player().weapon_skills.get(id(w, name))
}

/// Sets the player's value in skill or style `name`.
fn set(w: &mut World, name: &str, value: u8) {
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

#[test]
fn each_style_has_its_configuration() {
    let cases: [(&[&str], Option<&str>); 9] = [
        // Bare hands are no grip's style: only a martial stance's (stance_style_tests.rs).
        (&[], None),
        (&["st_sword"], Some("duelist")),
        (&["st_dagger"], Some("duelist")),
        (&["st_sword", "st_dagger"], Some("twin_blades")),
        (&["st_dagger", "st_knife"], Some("twin_blades")),
        (&["st_greatsword"], Some("great_weapon")),
        (&["st_staff"], Some("staff_fighter")),
        (&["st_sword", "st_buckler"], Some("sword_and_board")),
        // A shield alone is no configuration of any style.
        (&["st_buckler"], None),
    ];
    for (held, style) in cases {
        let mut w = yard();
        arm(&mut w, held);
        assert_eq!(melee_style(&w).as_deref(), style, "{held:?}");
    }
    // The grips themselves.
    let mut w = yard();
    arm(&mut w, &["st_sword", "st_dagger"]);
    let grip = w.state.player().grip(w.content());
    let (long, daggers) = (id(&w, "long_blades"), id(&w, "daggers"));
    assert_eq!(grip, Some((Grip::TwoWeapons, vec![long, daggers])));
    // A shot is a marksman's, a throw a skirmisher's, whatever the hands hold; and the styles
    // in use are the hands', the readied launcher's, and throwing's when something is ready.
    let mut w = yard();
    arm(&mut w, &["st_sword", "st_crossbow", "st_bolt"]);
    let me = w.state.player();
    let content = w.content();
    let name = |s: Option<WeaponSkillId>| s.map(|s| content.weapon_skills().skill(s).id.clone());
    assert_eq!(
        name(me.style(content, AttackKind::Ranged, None)).as_deref(),
        Some("marksman")
    );
    let rock = object(&w, "st_rock");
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
    arm(&mut w, &["st_rock"]);
    let in_use: Vec<String> = (w.perception().own_styles_in_use().into_iter())
        .map(|s| w.content().weapon_skills().skill(s).id.clone())
        .collect();
    assert_eq!(in_use, ["skirmisher"]);
}

#[test]
fn styles_train_only_in_their_configuration() {
    // A sword alone: duelist trains, sword and board does not.
    let mut w = yard();
    arm(&mut w, &["st_sword"]);
    rig_hits(&mut w, "move:E");
    w.apply(&Action::Move(Dir::E));
    assert!(training(&w, "duelist") != Trained::default());
    assert!(training(&w, "long_blades") != Trained::default());
    assert_eq!(training(&w, "sword_and_board"), Trained::default());
    // Its marks are the weapon's: the same rules, the same curve.
    assert_eq!(training(&w, "duelist"), training(&w, "long_blades"));
    // With a buckler beside it: sword and board, not duelist.
    let mut w = yard();
    arm(&mut w, &["st_sword", "st_buckler"]);
    rig_hits(&mut w, "move:E");
    w.apply(&Action::Move(Dir::E));
    assert!(training(&w, "sword_and_board") != Trained::default());
    assert_eq!(training(&w, "duelist"), Trained::default());
    // A buckler alone is no style: the bare hand strikes, and trains unarmed only.
    let mut w = yard();
    arm(&mut w, &["st_buckler"]);
    rig_hits(&mut w, "move:E");
    w.apply(&Action::Move(Dir::E));
    assert!(training(&w, "unarmed") != Trained::default());
    let styles: Vec<_> = (w.state.player().weapon_skills.trained())
        .filter(|(s, _)| w.content().weapon_skills().skill(*s).is_style())
        .collect();
    assert!(styles.is_empty(), "{styles:?}");
    // Bare fists outside a martial stance train no style; shots the marksman.
    let mut w = yard();
    rig_hits(&mut w, "move:E");
    w.apply(&Action::Move(Dir::E));
    assert!(training(&w, "unarmed") != Trained::default());
    let styles: Vec<_> = (w.state.player().weapon_skills.trained())
        .filter(|(s, _)| w.content().weapon_skills().skill(*s).is_style())
        .collect();
    assert!(styles.is_empty(), "{styles:?}");
    let mut w = yard();
    arm(&mut w, &["st_crossbow", "st_bolt"]);
    rig_hits(&mut w, "fire:3,2");
    w.apply(&parse_actions("fire:3,2").expect("a shot")[0]);
    assert!(training(&w, "marksman") != Trained::default());
}

/// What a style may better of the player's attack of `kind`: its profile, their Defence, and its
/// price and a reload's.
fn worth(w: &World, kind: AttackKind) -> (Profile, Defence, [i64; 2]) {
    let (me, content, id) = (w.state.player(), w.content(), w.player_id());
    let (profile, act, with, thrown) = match kind {
        AttackKind::Ranged => {
            let shot = me.ranged(content).expect("a launcher");
            (shot, ActionKind::Shoot, me.launcher_item(content), None)
        }
        AttackKind::Thrown => {
            let object = me.inventory[0].object;
            let throw = me.thrown(0, content).expect("a throwing weapon");
            (throw, ActionKind::Throw, None, Some(object))
        }
        _ => {
            let blow = me.melee(content);
            (blow, ActionKind::Melee, me.weapon_item(content), None)
        }
    };
    let skills = me.attack_skills(content, kind, thrown);
    let prices = [
        w.attack_price(id, act, with, skills),
        w.reload_price(id, skills),
    ];
    (profile, w.defence_of(id), prices)
}

#[test]
fn a_styles_or_a_skills_rank_adds_its_benefit_where_it_is_used() {
    use AttackKind::{Melee, Ranged, Thrown};
    for (style, held, kind) in [
        ("duelist", &["st_sword"][..], Melee),
        ("sword_and_board", &["st_sword", "st_buckler"], Melee),
        ("great_weapon", &["st_greatsword"], Melee),
        ("staff_fighter", &["st_staff"], Melee),
        ("marksman", &["st_crossbow", "st_bolt"], Ranged),
        ("skirmisher", &["st_rock"], Thrown),
        ("long_blades", &["st_sword"], Melee),
        ("daggers", &["st_dagger"], Melee),
        ("crossbows", &["st_crossbow", "st_bolt"], Ranged),
    ] {
        let mut w = yard();
        arm(&mut w, held);
        let (plain, guard, prices) = worth(&w, kind);
        set(&mut w, style, 100);
        let gives = w.content().weapon_skills().benefit(id(&w, style), 100);
        let (trained, guarded, cheaper) = worth(&w, kind);
        let more = (trained.to_hit - plain.to_hit, trained.bonus - plain.bonus);
        assert_eq!(more, (gives.to_hit, gives.damage), "{style}");
        assert_eq!(trained.damage, plain.damage, "{style}: the weapon's dice");
        assert_eq!(trained.crit, plain.crit + gives.crit, "{style}");
        assert_eq!(trained.threat, plain.threat - gives.threat, "{style}");
        for (category, gives) in [
            (Category::Parry, gives.parry),
            (Category::Shield, gives.shield),
        ] {
            let more = guarded.bonus(category) - guard.bonus(category);
            assert_eq!(more, gives, "{style}'s {category:?}");
        }
        for (i, off) in [gives.speed, gives.reload].into_iter().enumerate() {
            // Sword and Board eases its shield's slowness besides.
            if off > 0 {
                let price = prices[i] * (100 - i64::from(off)) / 100;
                // Within the point of cost (6 ms) a price is rounded to.
                assert!((cheaper[i] - price).abs() < 6, "{style}'s price {i}");
            }
        }
        assert_ne!((&trained, &guarded), (&plain, &guard), "{style}: something");
    }
}

#[test]
fn a_styles_rank_adds_nothing_in_another_configuration() {
    for (style, held) in [
        ("duelist", &["st_sword", "st_buckler"][..]),
        ("duelist", &[]),
        ("great_weapon", &["st_staff"]),
    ] {
        let mut w = yard();
        arm(&mut w, held);
        let plain = worth(&w, AttackKind::Melee);
        set(&mut w, style, 100);
        assert_eq!(worth(&w, AttackKind::Melee), plain, "{style}, {held:?}");
    }
}

#[test]
fn two_weapons_strike_at_penalties_twin_blades_eases() {
    let alone = |held: &str| {
        let mut w = yard();
        arm(&mut w, &[held]);
        w.state.player().melee(w.content())
    };
    let (sword, dagger) = (alone("st_sword"), alone("st_dagger"));
    let mut w = yard();
    arm(&mut w, &["st_sword", "st_dagger"]);
    let content = w.content().clone();
    let penalty = content.weapon_skills().two_weapons();
    assert!(penalty.main < 0 && penalty.off < penalty.main);
    for value in [0, 40, 100] {
        set(&mut w, "twin_blades", value);
        let gives = (content.weapon_skills()).benefit(id(&w, "twin_blades"), value.into());
        let eased = |penalty: i32, ease: u8| (penalty + i32::from(ease)).min(0) + gives.to_hit;
        let me = w.state.player();
        let main = me.melee(&content).to_hit;
        assert_eq!(
            main,
            sword.to_hit + eased(penalty.main, gives.ease_main),
            "{value}"
        );
        let (with, off) = me.off_hand_blow(&content).expect("an off hand");
        assert_eq!(with, object(&w, "st_dagger"));
        assert_eq!(
            off.to_hit,
            dagger.to_hit + eased(penalty.off, gives.ease_off),
            "{value}"
        );
        assert_eq!(off.damage, dagger.damage, "its own weapon's dice");
    }
}

#[test]
fn an_attack_with_two_weapons_is_two_blows_in_one_actions_time() {
    let mut w = yard();
    arm(&mut w, &["st_sword", "st_dagger"]);
    let dagger = object(&w, "st_dagger");
    rig_hits(&mut w, "move:E");
    let price = worth(&w, AttackKind::Melee).2[0];
    let outcome = w.apply(&Action::Move(Dir::E));
    // The main hand's first.
    assert_eq!(players_attacks(&w, &outcome), [None, Some(dagger)]);
    assert_eq!(
        outcome.elapsed.as_seconds() as i64,
        (price + 999) / 1000,
        "paid once"
    );
    // Each blow is said ("You hit the dummy. (×2)" when both hit).
    let blows: u32 = (w.messages().iter())
        .filter(|m| m.display().starts_with("You ") && m.display().contains("the dummy"))
        .map(|m| m.count)
        .sum();
    assert_eq!(blows, 2);
    // The off hand trains its own weapon's skill, the main hand the sword's, and both the
    // style.
    for skill in ["long_blades", "daggers", "twin_blades"] {
        assert!(training(&w, skill) != Trained::default(), "{skill}");
    }
    assert_eq!(training(&w, "duelist"), Trained::default());
    // The off hand's blow is made with the dagger, and worded so ("parries your dagger").
    let (me, content) = (w.state.player(), w.content());
    let words = super::fight::Words::of(me, AttackKind::Melee, Some(dagger), None, content);
    assert_eq!(words.noun(), &crate::lang::Phrase::id("object:st_dagger"));
}

#[test]
fn the_off_hand_takes_only_light_weapons() {
    // The dagger and the sword lie at the player's feet.
    let pile = "[[pile]]\nat = [2, 2]\nobjects = [\"st_sword\", \"st_dagger\", \"st_buckler\"]\n";
    let mut w = ground(YARD).level(pile).world();
    let content = w.content().clone();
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
        (me.equipment().get(main), me.equipment().get(off)),
        (Some(0), Some(1))
    );
    assert_eq!(melee_style(&w).as_deref(), Some("twin_blades"));
    // A buckler in its place: weapon and shield.
    w.apply(&parse_actions("equip:off_hand:c").expect("an action")[0]);
    assert_eq!(melee_style(&w).as_deref(), Some("sword_and_board"));
    // A light weapon fits either hand; the main hand's things only the main hand.
    let (dagger, sword) = (object(&w, "st_dagger"), object(&w, "st_sword"));
    assert!(content.fits(dagger, main) && content.fits(dagger, off));
    assert!(content.fits(sword, main) && !content.fits(sword, off));
}

#[test]
fn creatures_fight_with_two_weapons_too() {
    // The kobold wields a sword and a dagger from its spawn; the player stands beside it.
    let mut w = ground("#####\n#.@k#\n#####\n").world();
    let content = w.content().clone();
    let kobold = ActorId(1);
    let dagger = object(&w, "st_dagger");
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

/// The player (a sword and a buckler, Sword and Board at 100) bumps the dummy, the blow rigged to
/// hit and the draw of the bash that may follow (`fight/bash/player`) under its chance or on it:
/// the world and what each of the player's attacks was made with.
fn bump(follows: bool) -> (World, Vec<Option<ObjectId>>) {
    let mut w = yard();
    arm(&mut w, &["st_sword", "st_buckler"]);
    set(&mut w, "sword_and_board", 100);
    let here = w.state.current().id();
    let dummy = (w.state.actor_at(here, Pos::new(3, 2)).expect("dummy")).id;
    let blow = crate::test_support::blow_label(&w, w.player_id(), dummy);
    let me = w.state.player();
    let odds = me.attack_benefit(w.content(), AttackKind::Melee, None).bash;
    let edge = u32::from(odds) - u32::from(follows);
    rig_each(
        &mut w,
        &[
            (&blow, &|r| Rolled::Hit.rolls(r)),
            ("fight/bash/player", &|r| r.below(100) == edge),
        ],
    );
    let outcome = w.apply(&Action::Move(Dir::E));
    let attacks = players_attacks(&w, &outcome);
    (w, attacks)
}

/// The rule itself is `free_blow_tests.rs`'s table.
#[test]
fn sword_and_board_follows_a_hit_with_a_shield_bash_by_its_chance() {
    let (w, attacks) = bump(true);
    assert_eq!(attacks, [None, Some(object(&w, "st_buckler"))]);
    assert_eq!(bump(false).1, [None]);
}

#[test]
fn sword_and_boards_bash_trains_shield_bashing() {
    let (w, _) = bump(true);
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
    for (character, style, trained) in [
        ("human,warrior", "sword_and_board", true),
        ("half_orc,berserker", "great_weapon", true),
        ("elf,ranger", "marksman", true),
        ("human,wizard", "staff_fighter", false),
    ] {
        assert_eq!(rank(character, 3, style) > 0, trained, "{character}");
    }
}

#[test]
fn a_thief_starts_a_twin_blade_or_a_duelist_by_the_draw_never_both() {
    // The thief's styles are the choice alone: the first draw of their stream picks.
    for (picked, want) in [(0, [true, false]), (1, [false, true])] {
        let seed = rig_seed("character/styles/human,thief", |r| r.index(2) == picked);
        let got = ["twin_blades", "duelist"].map(|style| rank("human,thief", seed, style) > 0);
        assert_eq!(got, want, "pick {picked}, seed {seed}");
    }
}

#[test]
fn starting_styles_roll_from_their_own_stream_and_move_no_other_roll() {
    // Without them the stats and the weapon skills are the same.
    let table = BUILTIN.weapon_skills();
    let without = scene("")
        .rewrite("classes", |text| {
            // Kit lines that go with what a class trains go too (some would name a style the class
            // no longer trains).
            (text.lines())
                .filter(|l| !l.starts_with("style") && !l.contains("trained ="))
                .map(|l| format!("{l}\n"))
                .collect()
        })
        .content();
    let start = BUILTIN.scenario("showcase").expect("showcase").start;
    for character in ["human,thief", "human,ascetic", "half_orc,berserker"] {
        let spec: CharacterSpec = character.parse().expect("a character");
        let with = spec.start(&BUILTIN, 3, start).expect("starts");
        let plain = spec.start(&without, 3, start).expect("starts");
        assert_eq!(with.stats, plain.stats, "{character}");
        assert_eq!(with.skills, plain.skills, "{character}");
        let split = |s: &WeaponSkills| -> (Vec<_>, Vec<_>) {
            (s.trained()).partition(|(id, _)| table.skill(*id).is_style())
        };
        let ((styles, weapons), (_, plain)) =
            (split(&with.weapon_skills), split(&plain.weapon_skills));
        assert_eq!(weapons, plain, "{character}");
        assert!(!styles.is_empty(), "{character}");
    }
}

#[test]
fn a_fight_with_two_weapons_replays_and_saves() {
    // A sword and a dagger picked up and wielded, two bumps at the dummy with both.
    let pile = "[[pile]]\nat = [2, 2]\nobjects = [\"st_sword\", \"st_dagger\"]\n";
    let actions = "pickup equip:main_hand:a equip:off_hand:b move:E*2";
    let w = started_to_hit(&ground(YARD).level(pile).world(), actions);
    let (_, w) = replays_and_saves(w, actions);
    assert!(training(&w, "twin_blades") != Trained::default());
    assert!(w.state().player().off_hand(w.content()).is_some());
}
