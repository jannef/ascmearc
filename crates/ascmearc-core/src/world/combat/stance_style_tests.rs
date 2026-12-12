//! Stance styles (#3014; `docs/design/martial-arts.md` N3): a fighting style that names a
//! martial stance and the weapon skills it is fought with, counting for an attack of one of them
//! made in its stance, ahead of the grip styles. Built on a fixture stance, style, and ability,
//! so that the shipped styles' numbers stay data.

use crate::action::AttackKind;
use crate::character::CharacterSpec;
use crate::content::CombatStance::{self, *};
use crate::content::{Content, ContentFiles, WeaponSkillId};
use crate::equipment;
use crate::geom::Dir;
use crate::test_support::run;
use crate::weapon_skills::Trained;
use crate::world::*;
use std::sync::{Arc, LazyLock};

/// A martial stance, its style fought with bare hands and staves, an ability the style teaches
/// at its first value, and the talent that teaches the stance.
const STANCE: &str = "\n[[stance]]\nid = \"zephyr\"\nname = \"Zephyr stance\"\ndodge = 2\n";
const STYLE: &str = "\n[[skill]]\nid = \"zephyr_style\"\nname = \"Zephyr style\"\n\
                     phrase = \"at the zephyr style\"\nrole = \"style\"\nstance = \"zephyr\"\n\
                     weapons = [\"unarmed\", \"staves\"]\ncurve = \"melee\"\n\
                     to_hit = [0, 1, 1, 1, 2, 2, 2, 3, 3, 4, 5]\n";
const ABILITY: &str = "[[weapon_ability]]\nid = \"gust\"\nname = \"Gust\"\n\
                       description = \"A blow like a gust.\"\nskills = [\"zephyr_style\"]\n\
                       value = 1\nkind = \"active\"\naim = \"direction\"\nstamina = 2\n\
                       energy = { action = \"melee\", percent = 100 }\n\
                       systems = [\"weapon_abilities\", \"styles\", \"stamina\"]\n\
                       [weapon_ability.effect]\nkind = \"knockback\"\ncells = 1\n";
/// The style's flurry (#3015, N5): a free blow that strikes twice with bare hands.
const FLURRY: &str = "[[weapon_ability]]\nid = \"gale\"\nname = \"Gale\"\n\
                      description = \"Blows like a gale.\"\nskills = [\"zephyr_style\"]\n\
                      value = 1\nkind = \"triggered\"\n\
                      systems = [\"weapon_abilities\", \"styles\", \"free_blows\"]\n\
                      [weapon_ability.effect]\nkind = \"free_blow\"\ntrigger = \"flurry\"\n";
const TALENT: &str = "[[talent]]\nid = \"zephyr_stance\"\nname = \"Zephyr stance\"\ntree = \"finesse\"\n\
                      description = \"You know the zephyr stance.\"\n\
                      effects = [{ kind = \"stance\", stance = \"zephyr\" }]\n\
                      systems = [\"stances\"]\n";

fn files() -> ContentFiles {
    let mut files = ContentFiles::builtin();
    files.edit_table("stances", |text| format!("{text}{STANCE}"));
    files.edit_table("weapon_skills", |text| format!("{text}{STYLE}"));
    files.insert("data/weapon_abilities/gust.toml", ABILITY);
    files.insert("data/weapon_abilities/gale.toml", FLURRY);
    files.insert("data/talents/zephyr_stance.toml", TALENT);
    files
}

static CONTENT: LazyLock<Arc<Content>> =
    LazyLock::new(|| Arc::new(Content::load(&files()).expect("test content is valid")));

fn zephyr() -> CombatStance {
    CONTENT.stances().find("zephyr").expect("the zephyr stance")
}

fn skill(name: &str) -> WeaponSkillId {
    CONTENT.weapon_skills().id(name).expect(name)
}

/// A human warrior in the showcase who knows the zephyr stance, with nothing in hand, in
/// `stance`.
fn bare(stance: CombatStance) -> World {
    let spec: CharacterSpec = "human,male,warrior".parse().expect("a character");
    let spec = spec.with_talents(vec!["keen_ears".into(), "lean".into(), "pious".into()]);
    let mut w = World::start_run(
        CONTENT.clone(),
        "showcase",
        Some(7),
        Some(&spec),
        None,
        true,
    )
    .expect("world");
    w.player_mut()
        .rare_mut()
        .talents
        .take("zephyr_stance", None);
    run(&mut w, "remove:main_hand remove:off_hand");
    w.player_mut().stance = stance;
    w
}

/// `bare(stance)` with `object` in hand.
fn holding(stance: CombatStance, object: &str) -> World {
    let mut w = bare(stance);
    let content = w.content().clone();
    let me = w.player_mut();
    let object = content.object_id(object).expect(object);
    me.inventory.push(crate::object::Stack::new(object, 1));
    let item = me.inventory.len() - 1;
    let slot = equipment::free_slot(&content, me.equipment(), object).expect("a free slot");
    let slots = equipment::slots_taken(&content, object, slot);
    me.inventory.put_on(&slots, item, &crate::test_support::CONTENT);
    w
}

/// The style the player's blows are fought in now.
fn blows_style(w: &World) -> Option<WeaponSkillId> {
    (w.state().player()).style(w.content(), AttackKind::Melee, None)
}

#[test]
fn the_style_counts_in_its_stance_with_its_weapons() {
    assert_eq!(blows_style(&bare(zephyr())), Some(skill("zephyr_style")));
}

#[test]
fn the_style_does_not_count_outside_its_stance() {
    assert_eq!(
        blows_style(&bare(Neutral)),
        None,
        "bare hands are no grip's style"
    );
}

#[test]
fn the_style_does_not_count_with_a_weapon_it_does_not_list() {
    let w = holding(zephyr(), "long_sword");
    assert_eq!(blows_style(&w), Some(skill("duelist")));
}

#[test]
fn a_staff_in_its_stance_is_the_stance_styles_not_staff_fighters() {
    let w = holding(zephyr(), "quarterstaff");
    assert_eq!(blows_style(&w), Some(skill("zephyr_style")));
}

/// The player's training in the zephyr style after one blow at a kobold beside them.
fn trained_after_a_blow(mut w: World) -> Trained {
    let pos = w.state().player().pos;
    let at = pos.step(Dir::E);
    run(&mut w, &format!("summon:kobold@{},{}", at.x, at.y));
    run(&mut w, "move:E");
    w.state().player().weapon_skills.get(skill("zephyr_style"))
}

#[test]
fn the_style_trains_in_its_stance() {
    assert!(trained_after_a_blow(bare(zephyr())) != Trained::default());
}

#[test]
fn the_style_trains_not_outside_its_stance() {
    assert_eq!(trained_after_a_blow(bare(Neutral)), Trained::default());
}

/// Whether the gust (the style's ability at value 1) is held for, with the style at 1.
fn holds_the_gust(mut w: World) -> bool {
    let gust = CONTENT.weapon_ability_id("gust").expect("the gust");
    let trained = Trained { value: 1, marks: 0 };
    w.player_mut()
        .weapon_skills
        .set(skill("zephyr_style"), trained);
    w.state().player().holds_for(w.content(), gust)
}

#[test]
fn its_abilities_hold_in_its_stance() {
    assert!(holds_the_gust(bare(zephyr())));
}

#[test]
fn its_abilities_hold_not_outside_its_stance() {
    assert!(!holds_the_gust(bare(Neutral)));
}

#[test]
fn the_stance_trades_as_neutral_with_a_weapon_its_style_does_not_list() {
    let w = holding(zephyr(), "long_sword");
    assert_eq!(w.state().player().fought_as(w.content()), Neutral);
}

#[test]
fn the_stance_trades_as_itself_with_its_styles_weapons() {
    let w = bare(zephyr());
    assert_eq!(w.state().player().fought_as(w.content()), zephyr());
}

/// Whether the player's blow at a kobold beside them brings a second (the flurry's), with the
/// zephyr style at 1 (its flurry held).
fn strikes_twice(mut w: World) -> bool {
    let trained = Trained { value: 1, marks: 0 };
    w.player_mut()
        .weapon_skills
        .set(skill("zephyr_style"), trained);
    let at = w.state().player().pos.step(Dir::E);
    run(&mut w, &format!("summon:kobold@{},{}", at.x, at.y));
    let level = &w.state().current().record.id;
    let kobold = w.state().actor_at(level, at).expect("the kobold").id;
    let player = w.player_id();
    w.flurry(player, kobold, &mut Vec::new()).is_some()
}

#[test]
fn the_flurry_strikes_twice_in_its_style() {
    assert!(strikes_twice(bare(zephyr())));
}

#[test]
fn the_flurry_strikes_once_outside_its_style() {
    assert!(!strikes_twice(bare(Neutral)));
}

#[test]
fn the_loader_refuses_a_style_of_no_martial_stance() {
    for stance in ["gale", "aggressive"] {
        let mut files = files();
        let bad = STYLE.replace("stance = \"zephyr\"", &format!("stance = \"{stance}\""));
        files.edit_table("weapon_skills", |text| text.replace(STYLE, &bad));
        let e = Content::load(&files).expect_err("refused");
        assert!(
            e.message.contains(&format!("no martial stance `{stance}`")),
            "{}",
            e.message
        );
    }
}

#[test]
fn the_loader_refuses_a_style_with_both_a_grip_and_a_stance() {
    let mut files = files();
    let bad = STYLE.replace(
        "stance = \"zephyr\"",
        "stance = \"zephyr\"\ngrip = \"unarmed\"",
    );
    files.edit_table("weapon_skills", |text| text.replace(STYLE, &bad));
    let e = Content::load(&files).expect_err("refused");
    assert!(
        e.message
            .contains("a style is fought in a `grip` or a `stance`"),
        "{}",
        e.message
    );
}
