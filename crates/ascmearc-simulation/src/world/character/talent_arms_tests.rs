//! The Weaponcraft and Guard talents in the world: each changes the
//! one rule it names — a weapon skill's or a role's benefits, ranges,
//! Deflection, Protection while a shield is held, a stance's to-hit penalty and
//! fleeing steps, hits after the soak, a chosen element's resistance — and their prerequisites
//! are checked and said in words.

use crate::character::CharacterSpec;
use crate::combat::Category;
use crate::content::Role;
use crate::content::{Benefit, CombatStance, WeaponSkillId};
use crate::object::Stack;
use crate::stats::{PerStat, Stats};
use crate::test_support::{CONTENT as BUILTIN, last, level_to, object, refuses, run, wear};
use crate::world::combat::fight::Harm;
use crate::world::*;

/// A human warrior in the showcase, every score 14.
fn world() -> World {
    let spec: CharacterSpec = "human,warrior".parse().expect("a character");
    let mut w =
        World::with_character(BUILTIN.clone(), "showcase", Some(7), Some(&spec)).expect("world");
    w.edit_player().stats = Stats::new(PerStat::splat(14), PerStat::splat(14));
    w
}

/// Gives the player talent `id` (one rank more), for `choice`.
fn give(w: &mut World, id: &str, choice: Option<&str>) {
    w.player_takes(id, choice);
}

fn skill(w: &World, name: &str) -> WeaponSkillId {
    w.content().weapon_skills().id(name).expect(name)
}

/// Sets the player's value in weapon skill or style `name`.
fn set_rank(w: &mut World, name: &str, value: u16) {
    let id = skill(w, name);
    w.player_mut().weapon_skills.raise(id, value);
}

/// What the player's ranks (and talents) in `name` give.
fn benefit(w: &World, name: &str) -> Benefit {
    w.state.player().benefit(w.content(), Some(skill(w, name)))
}

/// The player wears or wields each of `objects` in the first free slot it fits.
fn arm(w: &mut World, objects: &[&str]) {
    for name in objects {
        let stack = Stack::one(object(w, name));
        wear(w, w.state.player, stack);
    }
}

fn defence(w: &World) -> crate::combat::Defence {
    w.state
        .player()
        .defence(w.content(), Burden::Unburdened, None)
}

fn protection(w: &World) -> i32 {
    w.state.player().protection(w.content(), None).against(None)
}

#[test]
fn weapon_focus_and_its_kind_sharpen_only_the_chosen_skill() {
    let mut w = world();
    arm(&mut w, &["long_sword"]);
    let content = w.content().clone();
    let melee = |w: &World| w.state.player().melee(&content);
    let plain = melee(&w);
    give(&mut w, "weapon_focus", Some("axes"));
    assert_eq!(melee(&w).to_hit, plain.to_hit, "another skill's focus");
    give(&mut w, "weapon_focus", Some("long_blades"));
    give(&mut w, "improved_critical", Some("long_blades"));
    let sharp = melee(&w);
    assert_eq!(sharp.to_hit, plain.to_hit + 1);
    assert_eq!(
        sharp.threat,
        plain.threat - 1,
        "threatens from one roll lower"
    );
}

#[test]
fn weapon_specialization_reads_the_chosen_skill_a_rank_higher_but_never_past_the_top() {
    let mut w = world();
    let table = w.content().weapon_skills().clone();
    let blades = skill(&w, "long_blades");
    let axes = skill(&w, "axes");
    set_rank(&mut w, "long_blades", 50);
    set_rank(&mut w, "axes", 50);
    give(&mut w, "weapon_specialization", Some("long_blades"));
    assert_eq!(benefit(&w, "long_blades"), table.benefit(blades, 60));
    assert_eq!(
        benefit(&w, "axes"),
        table.benefit(axes, 50),
        "another skill"
    );
    set_rank(&mut w, "long_blades", 100);
    assert_eq!(benefit(&w, "long_blades"), table.benefit(blades, 100));
}

#[test]
fn weapon_specialization_asks_for_weapon_focus_in_the_same_skill() {
    let mut w = world();
    level_to(&mut w, 3);
    set_rank(&mut w, "long_blades", 50);
    give(&mut w, "weapon_focus", Some("axes"));
    refuses(
        &mut w,
        "talent:weapon_specialization:long_blades",
        "You cannot take Weapon specialization (long blades): you need Weapon focus.",
    );
    give(&mut w, "weapon_focus", Some("long_blades"));
    run(&mut w, "talent:weapon_specialization:long_blades");
    assert_eq!(last(&w), "You learn Weapon specialization (long blades).");
}

#[test]
fn stylist_reads_a_style_one_rank_higher_but_never_past_the_top() {
    let mut w = world();
    let table = w.content().weapon_skills().clone();
    // An untrained style stays untrained.
    let duelist = skill(&w, "duelist");
    give(&mut w, "stylist", Some("duelist"));
    assert_eq!(benefit(&w, "duelist"), table.benefit(duelist, 0));
    let style = skill(&w, "sword_and_board");
    set_rank(&mut w, "sword_and_board", 30);
    give(&mut w, "stylist", Some("sword_and_board"));
    assert_eq!(benefit(&w, "sword_and_board"), table.benefit(style, 40));
    set_rank(&mut w, "sword_and_board", 100);
    assert_eq!(benefit(&w, "sword_and_board"), table.benefit(style, 100));
}

#[test]
fn a_role_talent_adds_to_every_skill_of_its_role_and_to_no_other() {
    /// A talent, its role, and what it adds to the skill's own.
    type Row = (&'static str, Role, fn(&mut Benefit));
    let rows: [Row; 4] = [
        ("deadly_aim", Role::Launcher, |b| b.damage += 2),
        ("rapid_reload", Role::Launcher, |b| b.reload += 25),
        ("thrower", Role::Thrown, |b| {
            b.damage += 1;
            b.speed += 10;
        }),
        ("two_weapon_training", Role::Style, |b| {
            b.ease_main += 2;
            b.ease_off += 2;
        }),
    ];
    let plain = world();
    for (talent, role, adds) in rows {
        let mut w = world();
        give(&mut w, talent, None);
        for (id, def) in BUILTIN.weapon_skills().ids() {
            let of = |w: &World| w.state.player().benefit(w.content(), Some(id));
            let mut expected = of(&plain);
            if def.role == role {
                adds(&mut expected);
            }
            assert_eq!(of(&w), expected, "{talent}: {}", def.id);
        }
    }
}

#[test]
fn shield_expert_makes_the_free_bash_likelier_only_where_there_is_one() {
    let mut w = world();
    let bash = |w: &mut World, value| {
        set_rank(w, "sword_and_board", value);
        benefit(w, "sword_and_board").bash
    };
    let plain = [10, 30].map(|value| bash(&mut w, value));
    assert_eq!(plain[0], 0);
    let mut w = world();
    give(&mut w, "shield_expert", None);
    assert_eq!(
        [10, 30].map(|value| bash(&mut w, value)),
        [0, plain[1] + 10]
    );
}

#[test]
fn shield_expert_turns_more_blows_with_a_shield_held() {
    let mut w = world();
    let shield = |w: &World| defence(w).bonus(Category::Shield);
    arm(&mut w, &["long_sword", "small_shield"]);
    let plain = shield(&w);
    give(&mut w, "shield_expert", None);
    assert_eq!(shield(&w), plain + 1);
    let mut bare = world();
    give(&mut bare, "shield_expert", None);
    assert_eq!(shield(&bare), 0);
}

#[test]
fn far_shot_reaches_farther() {
    let mut w = world();
    arm(&mut w, &["short_bow"]);
    let content = w.content().clone();
    let me = |w: &World| w.state.player().clone();
    let dagger = content.object_id("dagger").expect("dagger");
    w.edit_player()
        .inventory
        .push(Stack::new(dagger, 1), &content);
    let item = me(&w).inventory.len() - 1;
    let (shot, throw) = (
        me(&w).launcher_range(&content).expect("a bow"),
        me(&w).throw_range(item, &content).expect("a dagger"),
    );
    give(&mut w, "far_shot", None);
    assert_eq!(me(&w).launcher_range(&content), Some(shot + 2));
    assert_eq!(me(&w).throw_range(item, &content), Some(throw + 1));
}

#[test]
fn guard_talents_change_defence_and_protection() {
    let mut w = world();
    w.edit_player().stats = Stats::new(PerStat::splat(20), PerStat::splat(20));
    arm(&mut w, &["plate_armour"]);

    // Deflection +1.
    let deflection = defence(&w).bonus(Category::Deflection);
    give(&mut w, "deflection", None);
    assert_eq!(defence(&w).bonus(Category::Deflection), deflection + 1);

    // Shield wall +1 while a shield is held.
    let worn = protection(&w);
    give(&mut w, "shield_wall", None);
    assert_eq!(protection(&w), worn, "no shield yet");
    arm(&mut w, &["small_shield"]);
    assert_eq!(protection(&w), worn + 1);
}

#[test]
fn stalwart_softens_its_stance() {
    let mut w = world();
    let content = w.content().clone();
    let to_hit = |w: &World| w.state.player().melee(&content).to_hit;
    let neutral = to_hit(&w);
    w.player_mut().stance = CombatStance::Defensive;
    let defensive = to_hit(&w);
    assert!(defensive < neutral);
    give(&mut w, "stalwart", None);
    assert_eq!(to_hit(&w), neutral, "no to-hit lost");
}

#[test]
fn immune_to_pain_eases_every_hit_but_never_to_nothing() {
    let mut w = world();
    let me = w.state.player;
    give(&mut w, "immune_to_pain", None);
    let hp = |w: &World| w.state.player().hp;
    let mut events = Vec::new();
    let start = hp(&w);
    w.hurt(me, 5, Harm::Actor(ActorId(99)), &mut events);
    assert_eq!(hp(&w), start - 4);
    w.hurt(me, 1, Harm::Actor(ActorId(99)), &mut events);
    assert_eq!(hp(&w), start - 5, "never below 1");
    w.hurt(me, 0, Harm::Actor(ActorId(99)), &mut events);
    assert_eq!(hp(&w), start - 5, "a hit soaked to nothing stays nothing");
    let when = w.state.time;
    w.hurt(
        me,
        3,
        Harm::Status {
            of: None,
            by: None,
            when,
        },
        &mut events,
    );
    assert_eq!(hp(&w), start - 8, "a status is no hit");
}

#[test]
fn elemental_ward_resists_the_chosen_element() {
    let mut w = world();
    let content = w.content().clone();
    let fire = content.damage_type_id("fire");
    let cold = content.damage_type_id("cold");
    let resists = |w: &World, kind| w.state.player().resistances(&content, None).get(kind);
    give(&mut w, "elemental_ward", Some("fire"));
    assert_eq!(resists(&w, fire), 25);
    assert_eq!(resists(&w, cold), 0);
}

#[test]
fn prerequisites_of_the_trees_are_said_in_words() {
    let mut w = world();
    w.edit_player().stats = Stats::new(PerStat::splat(10), PerStat::splat(10));
    level_to(&mut w, 3);
    run(&mut w, "talent:deadly_aim");
    assert_eq!(
        last(&w),
        "You cannot take Deadly aim: you need Dexterity 13 and a missile weapon skill 30."
    );
    // Weapon specialization asks for more of the chosen skill than Weapon focus.
    w.player_takes("weapon_focus", Some("long_blades"));
    run(&mut w, "talent:weapon_specialization:long_blades");
    assert_eq!(
        last(&w),
        "You cannot take Weapon specialization (long blades): you need the chosen one at 50.",
    );
    w.player_forgets("weapon_focus");
    // A launcher at 30 meets "a missile weapon skill 30".
    w.edit_player().stats = Stats::new(PerStat::splat(13), PerStat::splat(13));
    set_rank(&mut w, "slings", 30);
    run(&mut w, "talent:deadly_aim");
    assert_eq!(last(&w), "You learn Deadly aim.");
}
