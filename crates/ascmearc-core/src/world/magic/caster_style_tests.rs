//! The caster's ladder (#571, #1251): the caster
//! style a spell is cast in (Sniper for a ray or a bolt that rolls to hit, Toucher for a touch
//! that does, Battle caster in hindering armour, none for the rest) and the marks every spell
//! paid in mana earns in it, Sniper's cells and Toucher's bonus, a touch's fixed reach, what the
//! ranks do to a rolling spell's roll, the critical held by nothing, Battle caster's armour and
//! Spell guard, the style marked in use, and the classes' starting ranks.

use super::caster_tests::{kobold, reach, sp, world_with};
use crate::action::Event;
use crate::combat::Strike;
use crate::content::{Role, WeaponSkillId};
use crate::test_support::{run, said};
use crate::weapon_skills::WeaponSkills;
use crate::world::*;

/// The built-in content with the wizard's Arcane bolt (level 6) as `body` says: its shape,
/// resolution, and dice (as `cast_tests` tries the spells the casters do not have).
fn content_with_bolt(body: &str) -> Arc<Content> {
    let mut files = super::caster_tests::files();
    let text = format!(
        "[[spell]]\ncomponents = [\"verbal\", \"somatic\"]\nid = \"arcane_bolt\"\nname = \"Arcane bolt\"\ndescription = \"x\"\n\
         difficulty = 14\nschool = \"evocation\"\nkind = \"damage\"\ndamage_type = \"force\"\n{body}\n"
    );
    files.insert("data/spells/arcane_bolt.toml", &text);
    Arc::new(Content::load(&files).expect("the spell loads"))
}

/// A level-18 wizard whose Arcane bolt is a ray (an attack roll, 3d6, up to 8 cells).
fn ray_wizard() -> World {
    let content =
        content_with_bolt("shape = \"ray\"\nresolution = \"attack\"\nrange = 8\ndamage = \"3d6\"");
    let mut w = world_with(content, "wizard");
    reach(&mut w, 18);
    crate::world::magic::caster_tests::learn(&mut w, "arcane_bolt");
    w
}

/// A level-18 wizard whose Arcane bolt is a touch (an attack roll beside the caster, 3d6).
fn touch_wizard() -> World {
    let content = content_with_bolt("shape = \"touch\"\nresolution = \"touch\"\ndamage = \"3d6\"");
    let mut w = world_with(content, "wizard");
    reach(&mut w, 18);
    crate::world::magic::caster_tests::learn(&mut w, "arcane_bolt");
    w
}

fn skill(w: &World, name: &str) -> WeaponSkillId {
    w.content().weapon_skills().id(name).expect(name)
}

/// The player's values set to exactly `values` (everything else untrained).
fn values(w: &mut World, values: &[(&str, u16)]) {
    let content = w.content().clone();
    let table = content.weapon_skills();
    let ids: Vec<(WeaponSkillId, u16)> = (values.iter())
        .map(|&(name, value)| (table.id(name).expect(name), value))
        .collect();
    w.player_mut().weapon_skills = WeaponSkills::from_values(ids);
}

/// The player casts Arcane bolt at `target`, `(tx, ty)` from them, `n` times, their ranks and
/// mana put back before each cast and the target's hit points high; what each blow on it was,
/// and the most damage one did.
fn casts(w: &mut World, target: ActorId, (tx, ty): (i32, i32), n: usize) -> (Vec<Strike>, i32) {
    let content = w.content.clone();
    let here = w.player_pos();
    let skills = w.state.player().weapon_skills.clone();
    let mut strikes = Vec::new();
    let mut most = 0;
    for _ in 0..n {
        w.player_mut().weapon_skills = skills.clone();
        w.player_mut().mana = 40;
        let max = w.state.player().max_hp();
        w.player_mut().hp = max;
        let them = w.state.actors.get_mut(&target).expect("the kobold");
        them.pos = Pos::new(here.x + tx, here.y + ty);
        them.hp = 10_000;
        them.edit(&content).effects = Default::default();
        *w.perception = crate::perception::Perception::compute(&w.state, &w.content, &mut w.lights);
        let at = Pos::new(here.x + tx, here.y + ty);
        let out = w.apply(&Action::Cast("arcane_bolt".into(), Some(at)));
        for e in &out.events {
            if let Event::Attacked {
                target: t,
                strike: Some(strike),
                ..
            } = e
                && *t == target
            {
                strikes.push(*strike);
            }
        }
        most = most.max(10_000 - w.state.actors[&target].hp);
    }
    (strikes, most)
}

fn hits(strikes: &[Strike]) -> usize {
    strikes.iter().filter(|s| s.is_hit()).count()
}

#[test]
fn the_classes_that_cast_start_on_the_ladder_and_warriors_do_not() {
    let content = Arc::new(super::caster_tests::quiet());
    // A character of `class` with their creation picks drawn at random.
    let start = |class: &str| {
        let spec: crate::character::CharacterSpec = format!("human,female,{class}")
            .parse()
            .expect("a character");
        World::start_run(
            content.clone(),
            "showcase",
            Some(7),
            Some(&spec),
            None,
            true,
        )
        .expect("world")
    };
    for (class, expect) in [
        ("wizard", [("sniper", 10)]),
        ("witch", [("toucher", 10)]),
        ("priest", [("toucher", 10)]),
        ("druid", [("sniper", 10)]),
        ("paladin", [("battle_caster", 10)]),
        ("bard", [("sniper", 0)]),
        ("ranger", [("sniper", 0)]),
        ("warrior", [("battle_caster", 0)]),
    ] {
        let w = start(class);
        for (name, value) in expect {
            let id = skill(&w, name);
            assert_eq!(
                w.state.player().weapon_skills.value(id),
                value,
                "{class} {name}"
            );
        }
    }
}

/// The marks the player holds in `name` toward its next rank.
fn marks(w: &World, name: &str) -> u32 {
    u32::from(w.state.player().weapon_skills.get(skill(w, name)).marks)
}

/// The marks a cast earns in a caster style at `value`: a `success` or an attempt, against
/// `level`, with the player's talents.
fn style_earned(w: &World, success: bool, level: u32, value: u16) -> u32 {
    let rules = w.content().weapon_skills().marks().expect("marks");
    let talents = w.state.player().talent_mods(w.content());
    talents
        .offence
        .marks(Role::Style, rules.earned(success, level, value))
}

fn level_of(w: &World, id: ActorId) -> u32 {
    let creature = w.state.actors[&id].creature;
    u32::from(w.content().creature(creature).level)
}

/// The player casts `name` (learnt now if need be) at the cell `(dx, dy)` from them (`None`: on
/// themselves), mana topped up; what the cast's events were.
fn cast(w: &mut World, name: &str, at: Option<(i32, i32)>) -> Vec<Event> {
    let spell = w.content().spell_id(name).expect(name);
    w.player_mut()
        .spells
        .insert(spell, crate::skills::Trained::at(10));
    w.player_mut().mana = 60;
    let here = w.player_pos();
    *w.perception = crate::perception::Perception::compute(&w.state, &w.content, &mut w.lights);
    let at = at.map(|(dx, dy)| Pos::new(here.x + dx, here.y + dy));
    let out = w.apply(&Action::Cast(name.into(), at));
    assert!(out.took_turn, "{name} went off: {:?}", said(w).last());
    out.events
}

/// The player in plate (armour that hinders casting).
fn in_plate(w: &mut World) {
    let content = w.content.clone();
    let plate = w.content().object_id("plate_armour").expect("plate");
    let me = w.player_mut();
    me.edit(&content)
        .inventory
        .push(crate::object::Stack::new(plate, 1), &content);
    let item = me.inventory.len() - 1;
    run(w, &format!("equip:body:{item}"));
    assert!(w.state.player().worn_spell_cost(w.content()) > 0);
}

/// The caster styles that hold marks.
fn trained_styles(w: &World) -> Vec<&'static str> {
    (["sniper", "toucher", "battle_caster"].into_iter())
        .filter(|s| marks(w, s) > 0)
        .collect()
}

#[test]
fn a_ray_trains_sniper_wherever_it_is_aimed_and_an_area_no_style() {
    let mut w = ray_wizard();
    let target = kobold(&mut w, 5, 10_000);
    // A burst rolls no attack: no style trains.
    values(&mut w, &[("sniper", 10)]);
    cast(&mut w, "fireball", Some((5, 0)));
    assert!(trained_styles(&w).is_empty());
    // Nor does a bolt that never misses.
    cast(&mut w, "magic_missile", Some((5, 0)));
    assert!(trained_styles(&w).is_empty());
    // The ray at the kobold beside the caster: a Sniper's all the same, landed or not. Its marks'
    // worth at value 10 is a chance of each; the training stream is rigged so each comes up.
    values(&mut w, &[("sniper", 10)]);
    let worth = w.content().weapon_skills().worth(skill(&w, "sniper"), 10);
    crate::test_support::rig_training(
        &mut w,
        |w| {
            casts(w, target, (1, 0), 1);
        },
        |d| d < worth,
    );
    let (strikes, _) = casts(&mut w, target, (1, 0), 1);
    assert_eq!(strikes.len(), 1);
    assert_eq!(trained_styles(&w), ["sniper"]);
    let level = level_of(&w, target);
    let landed = strikes[0].is_hit();
    assert_eq!(marks(&w, "sniper"), style_earned(&w, landed, level, 10));
    // At an empty cell it is an attempt against one's own level.
    w.state.actors.remove(&target);
    values(&mut w, &[("sniper", 10)]);
    crate::test_support::rig_training(
        &mut w,
        |w| {
            cast(w, "arcane_bolt", Some((3, 0)));
        },
        |d| d < worth,
    );
    cast(&mut w, "arcane_bolt", Some((3, 0)));
    let own = u32::from(w.player_level());
    assert_eq!(trained_styles(&w), ["sniper"]);
    assert_eq!(marks(&w, "sniper"), style_earned(&w, false, own, 10));
}

#[test]
fn a_spell_on_oneself_out_of_armour_trains_no_style() {
    let mut w = ray_wizard();
    values(&mut w, &[("sniper", 10), ("toucher", 10)]);
    cast(&mut w, "blessing", None);
    assert!(trained_styles(&w).is_empty());
    // A heal laid on oneself is on oneself, a touch or not.
    w.player_mut().hp = 1;
    cast(&mut w, "mend", Some((0, 0)));
    assert!(trained_styles(&w).is_empty());
}

#[test]
fn a_touch_that_rolls_to_hit_trains_toucher_and_a_touch_heal_no_style() {
    let mut w = touch_wizard();
    let target = kobold(&mut w, 1, 10_000);
    // A heal laid on the creature beside: a touch, but no attack roll.
    w.state.actors.get_mut(&target).expect("there").hp = 1;
    values(&mut w, &[]);
    cast(&mut w, "cure_wounds", Some((1, 0)));
    assert!(trained_styles(&w).is_empty());
    // The touch that rolls to hit: a Toucher's, landed or not.
    values(&mut w, &[]);
    let (strikes, _) = casts(&mut w, target, (1, 0), 1);
    assert_eq!(strikes.len(), 1);
    assert_eq!(trained_styles(&w), ["toucher"]);
    let level = level_of(&w, target);
    let landed = strikes[0].is_hit();
    assert_eq!(marks(&w, "toucher"), style_earned(&w, landed, level, 0));
    let content = w.content().clone();
    let me = w.state.player();
    let touch = me.spell_skills(&content, content.spell(sp("arcane_bolt")));
    assert_eq!(touch.style, Some(skill(&w, "toucher")));
    assert_eq!(touch.skill, None, "no school's skill");
}

#[test]
fn in_hindering_armour_every_spell_trains_battle_caster_with_full_marks() {
    let mut w = ray_wizard();
    in_plate(&mut w);
    let own = u32::from(w.player_level());
    // A buff on oneself: a success against one's own level.
    values(&mut w, &[("battle_caster", 10)]);
    cast(&mut w, "blessing", None);
    assert_eq!(trained_styles(&w), ["battle_caster"]);
    assert_eq!(marks(&w, "battle_caster"), style_earned(&w, true, own, 10));
    // A spell that never rolls to hit, from afar: a success against the one it struck.
    let target = kobold(&mut w, 3, 10_000);
    values(&mut w, &[("battle_caster", 10)]);
    cast(&mut w, "magic_missile", Some((3, 0)));
    assert_eq!(trained_styles(&w), ["battle_caster"]);
    let level = level_of(&w, target);
    assert_eq!(
        marks(&w, "battle_caster"),
        style_earned(&w, true, level, 10)
    );
    // And at the one beside: Battle caster still, wherever it is aimed.
    values(&mut w, &[("battle_caster", 10)]);
    let here = w.player_pos();
    w.state.actors.get_mut(&target).expect("there").pos = Pos::new(here.x + 1, here.y);
    cast(&mut w, "magic_missile", Some((1, 0)));
    assert_eq!(trained_styles(&w), ["battle_caster"]);
}

#[test]
fn snipers_reach_a_cell_farther_from_rank_five() {
    let mut w = ray_wizard();
    let content = w.content().clone();
    let ray = content.spell(sp("arcane_bolt"));
    let missile = content.spell(sp("magic_missile"));
    let range = |w: &mut World, spell, value: u16| {
        values(w, &[("sniper", value)]);
        (w.state.player().spell_reach(&content, spell).range).expect("a range")
    };
    let base = range(&mut w, ray, 0);
    assert_eq!(range(&mut w, ray, 40), base);
    assert_eq!(range(&mut w, ray, 50), base + 1);
    assert_eq!(range(&mut w, ray, 90), base + 2);
    // A bolt that never misses is no Sniper's: no cell.
    let bare = range(&mut w, missile, 0);
    assert_eq!(range(&mut w, missile, 100), bare);
    // The cast reaches it: a cell one past the base range is refused at rank 4 and goes off at
    // rank 5 (an open row of floor east of the showcase's start).
    let at = Some(Pos::new(w.player_pos().x + base + 1, w.player_pos().y));
    w.player_mut()
        .spells
        .insert(sp("arcane_bolt"), crate::skills::Trained::at(10));
    w.player_mut().mana = 60;
    values(&mut w, &[("sniper", 40)]);
    assert!(!w.apply(&Action::Cast("arcane_bolt".into(), at)).took_turn);
    values(&mut w, &[("sniper", 50)]);
    assert!(
        w.apply(&Action::Cast("arcane_bolt".into(), at)).took_turn,
        "{:?}",
        said(&w).last()
    );
    // In armour that hinders casting a spell is a Battle caster's: no Sniper's cell.
    in_plate(&mut w);
    assert_eq!(range(&mut w, ray, 100), base);
}

#[test]
fn a_touch_reaches_the_cell_beside_and_no_farther() {
    let mut w = touch_wizard();
    let content = w.content().clone();
    for school in ["evocation", "necromancy", "conjuration"] {
        w.player_takes("school_focus", Some(school));
    }
    values(&mut w, &[("toucher", 100), ("sniper", 100)]);
    let me = w.state.player();
    for id in [
        "arcane_bolt",
        "cause_wounds",
        "grave_feast",
        "cure_wounds",
        "mend",
    ] {
        let reach = me.spell_reach(&content, content.spell(sp(id)));
        assert_eq!((reach.range, reach.radius), (Some(1), None), "{id}");
    }
}

#[test]
fn touchers_bonus_reaches_a_touch_that_rolls_to_hit_from_rank_four() {
    let mut w = touch_wizard();
    let content = w.content().clone();
    // The roll of `id` as the menu shows it, with Toucher at `value`.
    let shown = |w: &mut World, id: &str, value: u16| {
        values(w, &[("toucher", value)]);
        let spell = content.spell(sp(id));
        let roll = w.state.player().spell_roll(&content, spell, CastBy::Own);
        roll.expect("a roll").to_string()
    };
    let bare = shown(&mut w, "arcane_bolt", 0);
    assert_eq!(shown(&mut w, "arcane_bolt", 30), bare);
    assert_ne!(shown(&mut w, "arcane_bolt", 40), bare);
    // A touch heal rolls no attack: no Toucher's point.
    assert_eq!(
        shown(&mut w, "cure_wounds", 100),
        shown(&mut w, "cure_wounds", 0)
    );
}

#[test]
fn battle_caster_is_marked_in_use_in_hindering_armour_only() {
    let mut w = ray_wizard();
    let battle = skill(&w, "battle_caster");
    let casters = [skill(&w, "sniper"), skill(&w, "toucher")];
    let in_use = |w: &World| w.perception().own_styles_in_use();
    assert!(!in_use(&w).contains(&battle));
    assert!(casters.iter().all(|s| !in_use(&w).contains(s)));
    in_plate(&mut w);
    assert!(in_use(&w).contains(&battle));
    assert!(casters.iter().all(|s| !in_use(&w).contains(s)));
}

/// The attack benefit the player's Arcane bolt meets at a target `distance` cells away, as the
/// cast takes it (`World::spell_attack`: the skills' benefit, then the far benefits).
fn bolt_benefit(w: &World, distance: i32) -> crate::content::Benefit {
    let content = w.content();
    let me = w.state.player();
    let skills = me.spell_skills(content, content.spell(sp("arcane_bolt")));
    let spells = content.weapon_skills().spell_attacks();
    me.benefit_of(content, skills).at_distance(distance, spells)
}

#[test]
fn toucher_ranks_raise_a_touchs_to_hit() {
    let mut w = touch_wizard();
    values(&mut w, &[]);
    let untrained = bolt_benefit(&w, 1);
    values(&mut w, &[("toucher", 100)]);
    assert!(bolt_benefit(&w, 1).to_hit > untrained.to_hit);
}

#[test]
fn toucher_ranks_widen_a_touchs_critical_range() {
    let mut w = touch_wizard();
    values(&mut w, &[]);
    let untrained = bolt_benefit(&w, 1);
    values(&mut w, &[("toucher", 100)]);
    assert!(bolt_benefit(&w, 1).threat > untrained.threat);
}

#[test]
fn sniper_aims_no_better_short_of_five_cells() {
    let mut w = ray_wizard();
    values(&mut w, &[("sniper", 100)]);
    let base = bolt_benefit(&w, 0);
    assert_eq!(bolt_benefit(&w, 4), base);
}

#[test]
fn sniper_aims_better_and_widens_its_critical_range_at_five_cells_and_more() {
    let mut w = ray_wizard();
    values(&mut w, &[("sniper", 100)]);
    let (near, far) = (bolt_benefit(&w, 4), bolt_benefit(&w, 5));
    assert_eq!(far, bolt_benefit(&w, 6));
    assert!(far.far_to_hit > 0 && far.far_threat > 0, "{far:?}");
    assert_eq!(far.to_hit, near.to_hit + near.far_to_hit);
    assert_eq!(far.threat, near.threat + near.far_threat);
}

/// A Toucher-100 wizard and a kobold beside them, the kobold's key.
fn touching() -> (World, ActorId, String) {
    let mut w = touch_wizard();
    let target = kobold(&mut w, 1, 10_000);
    values(&mut w, &[("toucher", 100)]);
    let label = format!("cast/strike/player/{}", w.state.actors.key(target));
    (w, target, label)
}

#[test]
fn a_touch_critical_is_said() {
    let (mut w, target, label) = touching();
    let critical = crate::test_support::Rolled::Critical;
    crate::test_support::rig_each(&mut w, &[(&label, &|rng| critical.rolls(rng))]);
    let (strikes, _) = casts(&mut w, target, (1, 0), 1);
    assert_eq!(strikes, [Strike::Hit { critical: true }]);
    let lines: Vec<String> = said(&w).iter().rev().take(6).cloned().collect();
    assert!(
        lines.iter().any(|l| l.contains("the kobold hard!")),
        "a critical says so: {lines:?}"
    );
}

#[test]
fn a_touch_critical_passes_the_old_touch_cap() {
    // A critical (x4 at Toucher 10) is held by nothing (decision 16): a seed under which one does
    // more than the old touch cap of 21 is there to be found.
    let (mut w, target, _) = touching();
    crate::test_support::rig_trial(
        &mut w,
        |w| casts(w, target, (1, 0), 1),
        |_, (strikes, hurt)| strikes == [Strike::Hit { critical: true }] && hurt > 21,
    );
    let (_, hurt) = casts(&mut w, target, (1, 0), 1);
    assert!(hurt > 21, "{hurt}");
}

#[test]
fn sniper_and_toucher_teach_no_ability() {
    let content = super::caster_tests::quiet();
    let table = content.weapon_skills();
    let styles = [table.id("sniper"), table.id("toucher")];
    assert!(styles.iter().all(Option::is_some));
    assert!(
        (content.weapon_abilities().iter())
            .all(|a| !a.skills.iter().any(|&s| styles.contains(&Some(s)))),
        "of the caster styles only Battle caster teaches one (Spell guard)"
    );
}

#[test]
fn in_armour_battle_caster_is_the_style() {
    let mut w = ray_wizard();
    let content = w.content().clone();
    let me = w.state.player();
    let spell = |id: &str| content.spell(content.spell_id(id).expect(id));
    let (ray, touch) = (spell("ray_of_frost"), spell("cause_wounds"));
    let standing = |me: &Actor, spell| me.spell_skills(&content, spell);
    let free = standing(me, ray);
    assert_eq!(free.style, Some(skill(&w, "sniper")));
    assert_eq!(standing(me, touch).style, Some(skill(&w, "toucher")));
    assert_eq!((free.skill, standing(me, touch).skill), (None, None));
    let blessing = spell("blessing");
    assert_eq!(
        standing(me, blessing).style,
        None,
        "no attack roll: no style"
    );
    for id in ["fireball", "magic_missile", "cure_wounds"] {
        assert_eq!(standing(me, spell(id)).style, None, "{id}");
    }
    let plate = content.object_id("plate_armour").expect("plate");
    let me = w.player_mut();
    me.edit(&content)
        .inventory
        .push(crate::object::Stack::new(plate, 1), &content);
    let item = me.inventory.len() - 1;
    run(&mut w, &format!("equip:body:{item}"));
    let me = w.state.player();
    assert_eq!(standing(me, ray).style, Some(skill(&w, "battle_caster")));
    assert_eq!(
        standing(me, blessing).style,
        Some(skill(&w, "battle_caster"))
    );
    // Plate armour, 22 kg at 2 % a kilogram (#2820).
    assert_eq!(me.armour_spell_cost(&content), 44);
}

/// A plate-armoured wizard with Battle caster 40 whose Arcane bolt has just landed on a kobold
/// three cells off (the first seed under which it lands), and their Defence before it.
fn landed_in_plate() -> (World, i32) {
    let mut w = ray_wizard();
    in_plate(&mut w);
    let target = kobold(&mut w, 3, 10_000);
    values(&mut w, &[("battle_caster", 40)]);
    let bare = w.defence_of(w.state.player).total();
    crate::test_support::rig_trial(
        &mut w,
        |w| casts(w, target, (3, 0), 1).0,
        |_, strikes| hits(&strikes) == 1,
    );
    let (strikes, _) = casts(&mut w, target, (3, 0), 1);
    assert_eq!(hits(&strikes), 1);
    (w, bare)
}

fn ward(w: &World) -> crate::content::StatusId {
    w.content().status_id("spell_ward").expect("a status")
}

#[test]
fn spell_guard_wards_a_battle_caster_whose_spell_lands() {
    let (w, _) = landed_in_plate();
    assert!(w.state.player().effects.has(ward(&w)));
}

#[test]
fn spell_guards_ward_is_a_defence_point() {
    let (w, bare) = landed_in_plate();
    assert_eq!(w.defence_of(w.state.player).total(), bare + 1);
}

#[test]
fn spell_guards_ward_goes_with_the_casters_next_action() {
    let (mut w, _) = landed_in_plate();
    run(&mut w, "wait");
    assert!(!w.state.player().effects.has(ward(&w)));
}

#[test]
fn a_cast_sequence_replays_exactly() {
    let mut w = ray_wizard();
    kobold(&mut w, 3, 10_000);
    let here = w.player_pos();
    let at = format!("{},{}", here.x + 3, here.y);
    let script = format!("use:arcane_bolt:{at} use:arcane_bolt:{at} use:arcane_bolt:{at}");
    let mut again = w.clone();
    run(&mut w, &script);
    run(&mut again, &script);
    assert_eq!(w.state_hash(), again.state_hash());
    assert!(marks(&w, "sniper") > 0);
}
