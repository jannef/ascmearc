//! Class abilities in the world, the warrior's, berserker's, paladin's, and ascetic's: each
//! passive changes the rule it names, and each active is used from the abilities menu.

use crate::ability::{Ability, Unavailable};
use crate::character::CharacterSpec;
use crate::content::{Build, ClassActive, StatusId};
use crate::stats::{PerStat, Stat, Stats};
use crate::test_support::{
    CONTENT, Noticed, Rolled, Scene, beside, gives, last, level_to_spent, replays_and_saves,
    rig_blow, run, said, scene,
};
use crate::world::*;
use std::sync::Arc;

/// A lit hall with nobody else in it.
pub(super) fn hall() -> Scene {
    let wall = "#".repeat(25);
    let floor = format!("#{}#", ".".repeat(23));
    let middle = format!("#{}@{}#", ".".repeat(11), ".".repeat(11));
    let (above, below) = ([floor.as_str(); 5], [floor.as_str(); 5]);
    let rows = [&[wall.as_str()], &above[..], &[&middle], &below, &[&wall]].concat();
    scene(&rows.join("\n")).seed(7)
}

/// A human of `class` in the showcase, with their kit, every score 14, born under no sign, so a
/// sign's gifts (Rise from the ashes among them) leave the class's rules as the tests rig them,
/// professing the Mynster (as if taken up at its altar: everyone starts faithless, and a god's
/// gifts wait for a faith).
pub(in crate::world) fn world(class: &str) -> World {
    set_up(CONTENT.clone(), "showcase", class)
}

/// [`world`] in [`hall`].
pub(super) fn in_hall(class: &str) -> World {
    world_in(&hall(), class)
}

/// [`world`] in `place`.
pub(super) fn world_in(place: &Scene, class: &str) -> World {
    set_up(place.content(), "scene", class)
}

fn set_up(content: Arc<Content>, scenario: &str, class: &str) -> World {
    let spec: CharacterSpec = format!("human,{class}").parse().expect("a character");
    // Creation picks that no test here reads (a human's three: Versatile adds one).
    let spec = spec.with_talents(vec!["keen_ears".into(), "lean".into(), "pious".into()]);
    let mut w =
        World::start_run(content, scenario, Some(7), Some(&spec), None, true).expect("world");
    crate::test_support::born_under(&mut w, None);
    w.edit_player().stats = Stats::new(PerStat::splat(14), PerStat::splat(40));
    let max = w.state.player().max_hp();
    w.player_mut().hp = max;
    crate::test_support::profess(&mut w, "mynster");
    if class == "paladin" {
        // Smite, Lay on hands, and Holy wrath are the Mynster's gifts now, no longer
        // the paladin's table's: these tests' paladin holds them all, said nothing.
        let mynster = w.content().faiths().id("mynster").expect("the Mynster");
        w.give_gifts(mynster, crate::content::Standing::Chosen);
        w.action.notes.clear();
    }
    w
}

/// The stamina pool, which pays for the ascetic's tricks.
pub(in crate::world) fn stamina(world: &World) -> crate::content::ResourceId {
    world.content().resource_id("stamina").expect("stamina")
}

/// How much stamina the player holds.
pub(in crate::world) fn held_stamina(world: &World) -> Option<u16> {
    (world.state.player().rare().resources.get(stamina(world))).map(|p| p.value)
}

/// Sets the player's stamina to `value`.
pub(in crate::world) fn set_stamina(world: &mut World, value: u16) {
    let id = stamina(world);
    world.player_mut().rare_mut().resources.set(id, value);
}

/// What using `talent`'s class active costs, by its data, and in which pool.
pub(in crate::world) fn active_cost(world: &World, talent: &str) -> crate::content::ResourceCost {
    let talents = world.content().talents();
    let id = talents.id(talent).expect(talent);
    talents.get(id).resource.expect("a cost")
}

/// Grants the XP that takes the player to `level` and spends every choice it brings.
pub(in crate::world) fn reach(world: &mut World, level: u8) {
    level_to_spent(world, level);
    // The picks may have taken Battle trance: these tests are of the rage's own course.
    world.player_forgets("battle_trance");
}

/// The player untrained in athletics: `levelup:auto` spends the skill rolls on the first trained
/// skill, athletics, whose speed would quicken them, and these tests time actions at
/// normal speed.
pub(in crate::world) fn at_normal_speed(world: &mut World) {
    let content = world.content.clone();
    let athletics = world.content().skill_id("athletics").expect("athletics");
    let player = world.player_mut();
    player.edit(&content).skills = (player.skills.iter())
        .filter(|(id, _)| *id != athletics)
        .collect();
}

fn status(world: &World, id: &str) -> StatusId {
    world.content().status_id(id).expect("a status")
}

pub(in crate::world) fn suffers(world: &World, who: ActorId, id: &str) -> bool {
    world.state.actors[&who].effects.has(status(world, id))
}

fn own(world: &World, active: ClassActive) -> Option<Option<Unavailable>> {
    (world.perception().abilities().into_iter())
        .find(|a| a.ability == Ability::Class(active))
        .map(|a| a.unavailable)
}

/// The level table is all a class gives: at 60 the warrior holds no class-tree talent its table
/// does not name, so a parked one (granted, on no table: Champion, Battle rhythm, Weapon
/// mastery) never comes.
#[test]
fn a_warrior_at_60_holds_no_class_talent_off_its_table() {
    let mut w = in_hall("warrior");
    reach(&mut w, 60);
    let content = w.content().clone();
    let book = content.talents();
    let table = &content.class("warrior").expect("warrior").abilities;
    let off: Vec<&str> = (w.state.player().rare().talents.iter())
        .filter(|t| (book.id(&t.id)).is_some_and(|id| book.tree(book.get(id).tree).class))
        .filter(|t| !table.iter().any(|(_, a)| *a == t.id))
        .map(|t| t.id.as_str())
        .collect();
    assert!(off.is_empty(), "{off:?}");
}

/// The player's effective Strength.
fn strength(w: &World) -> i32 {
    i32::from((w.state.player().effective_stats()).score(Stat::Strength))
}

/// A berserker at `level` who has just flown into a rage, and their Strength before it.
fn raged(level: u8) -> (World, i32) {
    let mut w = in_hall("berserker");
    if level > 1 {
        reach(&mut w, level);
    }
    let calm = strength(&w);
    run(&mut w, "use:rage");
    (w, calm)
}

#[test]
fn rage_is_the_berserkers_from_level_one() {
    let w = in_hall("berserker");
    assert_eq!(own(&w, ClassActive::Rage), Some(None));
}

#[test]
fn a_rage_is_told() {
    let (w, _) = raged(1);
    assert!(said(&w).contains(&"You fly into a rage!".to_string()));
}

#[test]
fn a_rage_makes_the_berserker_raging() {
    let (w, _) = raged(1);
    assert!(suffers(&w, w.state.player, "raging"));
}

#[test]
fn a_rage_raises_strength() {
    let (w, calm) = raged(1);
    assert_eq!(strength(&w), calm + 2);
}

#[test]
fn rage_is_refused_while_raging() {
    let (mut w, _) = raged(1);
    let raging = status(&w, "raging");
    assert_eq!(
        own(&w, ClassActive::Rage),
        Some(Some(Unavailable::While(raging)))
    );
    run(&mut w, "use:rage");
    assert_eq!(last(&w), "You are still raging.");
}

#[test]
fn raging_lasts_while_the_rage_does_a_point_lost_a_turn() {
    // The rage's start, a point lost a base turn (the first in the rage's own turn).
    let (mut w, _) = raged(1);
    let start = rage_def(&w).start;
    assert_eq!(rage(&w), Some(start - 1));
    run(&mut w, &format!("wait*{}", start - 2));
    assert_eq!(rage(&w), Some(1));
    assert!(suffers(&w, w.state.player, "raging"));
}

#[test]
fn at_zero_the_rage_ends_and_exhaustion_follows() {
    let (mut w, _) = raged(1);
    let player = w.state.player;
    set_rage(&mut w, 1);
    run(&mut w, "wait");
    assert_eq!(rage(&w), None);
    assert!(!suffers(&w, player, "raging"));
    assert!(suffers(&w, player, "exhausted"));
}

#[test]
fn exhaustion_refuses_a_rage() {
    let (mut w, _) = raged(1);
    set_rage(&mut w, 1);
    run(&mut w, "wait use:rage");
    assert_eq!(last(&w), "You are still exhausted.");
}

/// The player's rage (the Rage resource), if they hold it.
fn rage(w: &World) -> Option<u16> {
    let rage = w.content().resource_id("rage").expect("rage");
    w.state.player().rare().resources.get(rage).map(|p| p.value)
}

/// The Rage resource's data.
fn rage_def(w: &World) -> &crate::content::ResourceDef {
    let content = w.content();
    content.resource(content.resource_id("rage").expect("rage"))
}

/// The rage a kill builds by the resource's own data.
fn rage_per_kill(w: &World) -> u16 {
    let builds = rage_def(w).builds.iter();
    let mut kills = builds.filter(|(on, _)| matches!(on, Build::Kill));
    kills.next().expect("a kill builds rage").1
}

/// The player's most rage.
fn rage_max(w: &World) -> u16 {
    let rage = w.content().resource_id("rage").expect("rage");
    w.state
        .player()
        .resource_max(w.content(), rage, w.player_level())
}

/// A talent's own effects (the picks levelup:auto made may touch the same numbers).
fn own_mods(content: &Content, id: &str) -> crate::talent::TalentMods {
    let book = content.talents();
    let talent = book.get(book.id(id).expect("a talent"));
    crate::talent::TalentMods::of(content, talent.effects.iter().cloned())
}

/// Sets the player's rage, which they hold.
fn set_rage(w: &mut World, value: u16) {
    let rage = w.content().resource_id("rage").expect("rage");
    w.player_mut()
        .rare_mut()
        .resources
        .get_mut(rage)
        .expect("raging")
        .value = value;
}

#[test]
fn raging_ended_otherwise_takes_the_rage_with_it() {
    let mut w = in_hall("berserker");
    let player = w.state.player;
    run(&mut w, "use:rage");
    let raging = status(&w, "raging");
    let effect = *w.state.player().effects.get(raging).expect("raging");
    w.edit_player().effects.remove(raging);
    let mut events = Vec::new();
    w.ended(player, &[effect], &mut events);
    assert_eq!(rage(&w), None, "no Raging, no rage");
    assert!(suffers(&w, player, "exhausted"));
}

#[test]
fn a_rage_spends_no_mana() {
    let mut w = in_hall("berserker");
    let player = w.state.player;
    w.player_mut().mana = 5;
    run(&mut w, "use:rage");
    assert!(!w.spend_mana(player, 1), "raging: no mana is spent");
    run(&mut w, "drain:1");
    assert_eq!(w.state.player().mana, 5);
}

/// What the player's Protection, a step on the floor, and a blow with the wielded weapon come
/// to now, each as the rules read it (no burden: the tests set the scores to carry plate).
fn soak_step_blow(w: &World) -> (i32, i64, i64) {
    let content = w.content();
    let player = w.state.player;
    assert_eq!(
        w.load_of(player).penalty(),
        crate::burden::Burden::Unburdened
    );
    let me = w.state.player();
    let floor = content.terrain(content.terrain_id("floor").expect("floor"));
    let with = me.weapon_item(content);
    let weapon = with.map(|i| me.inventory[i].object);
    let skills = me.attack_skills(content, crate::action::AttackKind::Melee, weapon);
    (
        me.protection(content, None).against(None),
        w.step_price(player, floor, false),
        w.attack_price(player, crate::content::ActionKind::Melee, with, skills),
    )
}

/// The talents that read the rage through their `while`.
const RAGE_TALENTS: [&str; 3] = ["wild_guard", "headlong", "blood_frenzy"];

/// A level-40 berserker holding [`RAGE_TALENTS`], strong enough that plate is no burden, in plate
/// or in no armour, raging or calm.
fn talented(plate: bool, raging: bool) -> World {
    let mut w = in_hall("berserker");
    reach(&mut w, 40);
    for id in RAGE_TALENTS {
        w.player_takes(id, None);
    }
    at_normal_speed(&mut w);
    w.edit_player().stats = Stats::new(PerStat::splat(25), PerStat::splat(40));
    if plate {
        let at = gives(&mut w, "plate_armour", 1);
        run(&mut w, &format!("equip:body:{at}"));
    }
    assert_eq!(w.state.player().wears_body_armour(w.content()), plate);
    if raging {
        run(&mut w, "use:rage");
    }
    w
}

/// `w` without [`RAGE_TALENTS`].
fn untalented(w: &World) -> World {
    let mut plain = w.clone();
    for id in RAGE_TALENTS {
        plain.player_forgets(id);
    }
    plain
}

#[test]
fn the_rage_talents_give_nothing_to_the_calm() {
    for plate in [false, true] {
        let w = talented(plate, false);
        let without = soak_step_blow(&untalented(&w));
        assert_eq!(soak_step_blow(&w), without, "plate {plate}");
    }
}

#[test]
fn raging_in_any_armour_wild_guard_protects() {
    for plate in [false, true] {
        let w = talented(plate, true);
        let ((soak, ..), (soak0, ..)) = (soak_step_blow(&w), soak_step_blow(&untalented(&w)));
        assert!(soak > soak0, "plate {plate}: {soak} and {soak0}");
        // The character screen's Pv shows it.
        let shown = |raging| talented(plate, raging).perception().own_protection();
        assert_eq!(shown(true) - shown(false), soak - soak0, "plate {plate}");
    }
}

#[test]
fn raging_in_any_armour_headlong_and_blood_frenzy_quicken() {
    for plate in [false, true] {
        let w = talented(plate, true);
        let ((_, step, blow), (_, step0, blow0)) =
            (soak_step_blow(&w), soak_step_blow(&untalented(&w)));
        assert!(step < step0, "Headlong, plate {plate}: {step} and {step0}");
        assert!(
            blow < blow0,
            "Blood frenzy, plate {plate}: {blow} and {blow0}"
        );
    }
}

#[test]
fn a_kill_builds_the_rage_pools_own_amount() {
    let mut w = in_hall("berserker");
    let player = w.state.player;
    run(&mut w, "use:rage");
    let before = rage(&w).expect("raging");
    w.gain_resource(player, Build::Kill);
    assert_eq!(rage(&w), Some(before + rage_per_kill(&w)));
}

/// A level-60 berserker (Blood frenzy, Unstoppable) who has flown into a rage.
fn frenzied() -> World {
    let mut w = in_hall("berserker");
    reach(&mut w, 60);
    at_normal_speed(&mut w);
    run(&mut w, "use:rage");
    w
}

#[test]
fn blood_frenzy_builds_more_rage_a_kill() {
    let mut w = frenzied();
    let player = w.state.player;
    let frenzy = own_mods(w.content(), "blood_frenzy")
        .resource
        .resource_builds;
    let frenzy = (frenzy.iter().find(|(_, on, _)| matches!(on, Build::Kill)))
        .expect("Blood frenzy builds on a kill")
        .2;
    let before = rage(&w).expect("raging");
    w.gain_resource(player, Build::Kill);
    assert_eq!(rage(&w), Some(before + rage_per_kill(&w) + frenzy));
}

#[test]
fn a_kill_never_builds_the_rage_past_its_maximum() {
    let mut w = frenzied();
    let player = w.state.player;
    let max = rage_max(&w);
    set_rage(&mut w, max - 1);
    w.gain_resource(player, Build::Kill);
    assert_eq!(rage(&w), Some(max));
}

#[test]
fn while_raging_bleeding_ticks_nothing() {
    let mut w = frenzied();
    let hp = w.state.player().hp;
    run(&mut w, "afflict:bleeding wait*4");
    assert_eq!(w.state.player().hp, hp);
}

/// [`frenzied`] with `rage` rage, felled by a blow of 999 from a kobold beside: the world after,
/// and whether the blow killed them.
fn felled(rage: u16) -> (World, bool) {
    let mut w = frenzied();
    let player = w.state.player;
    set_rage(&mut w, rage);
    let kobold = beside(&mut w, "kobold", Dir::E, 5, Noticed::ByPlayer);
    let harm = crate::world::combat::fight::Harm::Actor(kobold);
    let died = w.hurt(player, 999, harm, &mut Vec::new());
    (w, died)
}

/// The rage Unstoppable spends to hold a felled berserker on their feet.
fn unstoppable_cost(content: &Content) -> u16 {
    let held = own_mods(content, "unstoppable").martial.unstoppable;
    held.expect("Unstoppable").cost
}

#[test]
fn unstoppable_leaves_one_hit_point_for_its_rage() {
    let cost = unstoppable_cost(&CONTENT);
    let (w, died) = felled(2 * cost + 5);
    assert!(!died);
    assert_eq!(w.state.player().hp, 1);
    assert_eq!(rage(&w), Some(cost + 5));
}

#[test]
fn unstoppable_keeps_the_rage_going() {
    let (w, _) = felled(2 * unstoppable_cost(&CONTENT) + 5);
    assert!(suffers(&w, w.state.player, "raging"));
}

#[test]
fn with_too_little_rage_left_the_blow_kills() {
    let mut w = frenzied();
    let player = w.state.player;
    set_rage(&mut w, unstoppable_cost(&CONTENT) - 1);
    let kobold = beside(&mut w, "kobold", Dir::E, 5, Noticed::ByPlayer);
    let harm = crate::world::combat::fight::Harm::Actor(kobold);
    assert!(w.hurt(player, 999, harm, &mut Vec::new()));
}

#[test]
fn unstoppable_spending_the_last_rage_ends_it_and_exhaustion_follows() {
    let (w, died) = felled(unstoppable_cost(&CONTENT));
    let player = w.state.player;
    assert!(!died);
    assert_eq!((w.state.player().hp, rage(&w)), (1, None));
    assert!(!suffers(&w, player, "raging"));
    assert!(suffers(&w, player, "exhausted"));
}

/// A paladin at `level` exposed to filth fever, the check against it rigged to fail by one
/// (`disease/expose/<player>`), with Purity of body if `pure`: whether they caught it, and the
/// draws the exposure made.
fn exposed(level: u8, pure: bool) -> (bool, u64) {
    let mut w = in_hall("paladin");
    let content = w.content().clone();
    let player = w.state.player;
    reach(&mut w, level);
    if !pure {
        w.player_forgets("purity_of_body");
    }
    let fever = content.disease_id("filth_fever").expect("a disease");
    let def = content.disease(fever);
    let me = w.state.player().clone();
    let modifier = w.disease_modifier(&me, def.check) + w.resisting(player, None);
    let label = format!("disease/expose/{}", w.state.actors.key(player));
    crate::test_support::rig_check(&mut w, &label, modifier, def.difficulty, false);
    let before = crate::test_support::draws(&w);
    let caught = w.expose(player, fever, None);
    (caught, crate::test_support::draws(&w) - before)
}

#[test]
fn purity_of_body_never_catches_a_disease_a_failed_check_would_give() {
    assert_eq!(exposed(18, true), (false, 0), "caught, draws");
}

#[test]
fn without_purity_of_body_the_failed_check_gives_it() {
    assert!(exposed(18, false).0);
}

/// An ascetic with nothing in hand (their kit's gloves or staff put away), at `level`.
fn bare_ascetic(level: u8) -> World {
    let mut w = in_hall("ascetic");
    let content = w.content.clone();
    if level > 1 {
        reach(&mut w, level);
    }
    w.edit_player()
        .inventory
        .set_equipment(Default::default(), &content);
    w
}

#[test]
fn flurrys_second_blow_is_two_worse_to_hit() {
    let mut w = bare_ascetic(18);
    let content = w.content().clone();
    let kobold = beside(&mut w, "kobold", Dir::E, 500, Noticed::ByPlayer);
    let player = w.state.player;
    let flurry = (w.flurry(player, kobold, &mut Vec::new())).expect("a second blow");
    assert_eq!(
        flurry.profile.to_hit,
        w.state.player().melee(&content).to_hit - 2
    );
}

/// Still mind's own effects (the picks levelup:auto made may touch statuses too).
fn still_mind(content: &Content) -> crate::talent::TalentMods {
    own_mods(content, "still_mind")
}

#[test]
fn still_mind_keeps_a_status_from_lowering_intelligence() {
    let w = bare_ascetic(1);
    let mods = still_mind(w.content());
    let poisoned = status(&w, "poisoned");
    assert_eq!(mods.vigour.penalty(poisoned, Stat::Intelligence, -2), 0);
}

#[test]
fn still_mind_leaves_a_statuss_lowering_of_other_stats() {
    let w = bare_ascetic(1);
    let mods = still_mind(w.content());
    let poisoned = status(&w, "poisoned");
    assert_eq!(mods.vigour.penalty(poisoned, Stat::Strength, -2), -2);
}

#[test]
fn still_mind_raises_willpower_and_not_its_checks() {
    let w = bare_ascetic(1);
    let mods = still_mind(w.content());
    assert!(mods.vigour.stats[Stat::Willpower] > 0);
    assert_eq!(mods.vigour.check(Stat::Willpower), 0, "no bonus to checks");
}

/// A level-50 ascetic's Quivering palm at a kobold of 500 hit points beside, its blow rigged to
/// come to `rolled`: the kobold's bleeding after, if any.
fn palmed(rolled: Rolled) -> Option<u16> {
    let mut w = bare_ascetic(50);
    let kobold = beside(&mut w, "kobold", Dir::E, 500, Noticed::ByPlayer);
    let player = w.state.player;
    rig_blow(&mut w, (player, kobold), rolled);
    run(&mut w, "use:quivering_palm:E");
    let them = &w.state.actors[&kobold];
    assert_eq!(
        them.hp < 500,
        rolled == Rolled::Hit,
        "wounded by a hit alone"
    );
    them.effects.get(status(&w, "bleeding")).map(|e| e.severity)
}

#[test]
fn quivering_palm_leaves_a_wounded_foe_bleeding_three_degrees() {
    assert!(palmed(Rolled::Hit) >= Some(3));
}

#[test]
fn quivering_palm_that_misses_leaves_no_bleeding() {
    assert_eq!(palmed(Rolled::Miss), None);
}

/// A berserker who rages, waits, rises a level, and waits again, still raging.
#[test]
fn a_rage_replays_and_is_saved() {
    let w = hall().character("human,berserker").kit().world();
    let actions = "use:rage wait*3 xp:800 levelup:auto wait";
    let (_, loaded) = replays_and_saves(w, actions);
    assert!(rage(&loaded).is_some());
    assert!(suffers(&loaded, loaded.state.player, "raging"));
}

#[test]
fn a_class_active_with_a_direction_is_written_as_its_action_text() {
    let action = Action::Use(ClassActive::Smite, Some(Dir::E));
    assert_eq!(action.to_string(), "use:smite:E");
}
