//! Creatures' weapon actives (`technique.rs`): with the weapon and the skill, for their own
//! stamina, when the moment suits the ability's tags.

use crate::ability::{Ability, Fit, Unavailable};
use crate::action::Event;
use crate::content::ClassActive;
use crate::geom::Dir;
use crate::object::Stack;
use crate::stats::Stat;
use crate::test_support::{
    Noticed, Rolled, Wanted, beside, blow_label, english_of, lull, noticed, object, outfit,
    replays_and_saves, rig, rig_blow, rig_check, rig_each, run, said, said_in_order, scene,
    spawn_at, times_said_part, weapon_values,
};
use crate::world::classes::war_cry::threat;
use crate::world::combat::weapon_active::Aimed;
use crate::world::turn::plan::Plan;
use crate::world::*;

const HALL: &str = "\
############
#..........#
#..........#
#...@......#
#..........#
#..........#
############
";

/// A goblin of 400 hit points east of the player, with `values` and carrying `gear`.
fn armed(values: &[(&str, u16)], gear: &[&str]) -> (World, ActorId) {
    let mut w = scene(HALL)
        .level("ambient = [200, 200, 200, 0]")
        .start("hp = 400")
        .world();
    let id = beside(&mut w, "goblin", Dir::E, 400, Noticed::Each);
    arm(&mut w, id, values, gear);
    (w, id)
}

fn arm(w: &mut World, id: ActorId, values: &[(&str, u16)], gear: &[&str]) {
    weapon_values(w, id, values);
    let gear: Vec<Stack> = (gear.iter()).map(|g| Stack::one(object(w, g))).collect();
    outfit(w, id, gear);
}

/// Weapon active `id` as `skill` teaches it.
fn ability(w: &World, skill: &str, id: &str) -> Ability {
    let skill = w.content.weapon_skills().id(skill).expect("it");
    Ability::Weapon(skill, w.content.weapon_ability_id(id).expect("it"))
}

fn stamina(w: &World, id: ActorId) -> u16 {
    let stamina = w.content.everyone_resource().expect("stamina");
    w.state.actors[&id]
        .held(&w.content, stamina)
        .expect("everyone's")
}

/// The abilities, by id, creature `id` chose in a hundred turns of fighting the player from
/// where it stands, each once.
fn chosen(w: &mut World, id: ActorId) -> Vec<String> {
    let (player, at) = (w.state.player, w.player_pos());
    let mut found: Vec<String> = (0..100)
        .filter_map(|_| match w.fight(id, player, at) {
            Plan::Use { ability, .. } => Some(ability.id(&w.content).to_string()),
            _ => None,
        })
        .collect();
    found.sort();
    found.dedup();
    found
}

#[test]
fn a_creature_uses_the_weapon_active_its_skill_teaches() {
    let (mut w, goblin) = armed(&[("great_weapon", 70)], &["great_sword"]);
    let full = stamina(&w, goblin);
    let label = format!("technique/{}", w.state.actors[&goblin].key);
    let chance = w.content.tuning().creature_ability.percent;
    rig(&mut w, &label, |rng| rng.chance(chance));
    run(&mut w, "wait");
    assert_eq!(times_said_part(&w, "The goblin uses mighty swing."), 1);
    assert_eq!(stamina(&w, goblin), full - 5);
}

#[test]
fn a_creature_whose_skill_teaches_none_strikes_plainly() {
    let (mut w, goblin) = armed(&[("great_weapon", 60)], &["great_sword"]);
    assert_eq!(chosen(&mut w, goblin), [""; 0]);
    // Nor with the skill and another weapon in hand.
    arm(&mut w, goblin, &[("great_weapon", 70)], &["dagger"]);
    assert_eq!(chosen(&mut w, goblin), [""; 0]);
}

#[test]
fn a_creature_s_stamina_is_spent_refused_and_comes_back() {
    let (mut w, goblin) = armed(&[("great_weapon", 70)], &["great_sword"]);
    let content = w.content.clone();
    let id = content.weapon_ability_id("mighty_swing").expect("it");
    let style = content.weapon_skills().id("great_weapon").expect("it");
    let full = stamina(&w, goblin);
    let swing = Plan::Use {
        ability: Ability::Weapon(style, id),
        aim: Aimed::Dir(Dir::W),
    };
    let base = w.blow_price(goblin);
    let price = w.carry_out(goblin, swing, &mut Vec::new());
    assert_eq!(price, w.active_price(goblin, id, base));
    let mut left = full - 5;
    while left >= 5 {
        w.carry_out(goblin, swing, &mut Vec::new());
        left -= 5;
    }
    let fit = Ability::Weapon(style, id).fit(&w.state.actors[&goblin], &content);
    let short = Unavailable::Short(content.everyone_resource().expect("stamina"));
    assert_eq!(fit, Fit::Blocked(short));
    assert_eq!(chosen(&mut w, goblin), [""; 0]);
    // Full again, nothing of it is written down.
    lull(&mut w, goblin);
    run(&mut w, "wait*200");
    assert_eq!(stamina(&w, goblin), full);
    assert!(w.state.actors[&goblin].rare().resources.is_empty());
}

/// Told in the order it happened: the rush, its blow, and the drive.
#[test]
fn a_shield_rush_drives_the_player_back() {
    let (mut w, goblin) = armed(&[("sword_and_board", 70)], &["short_sword", "small_shield"]);
    let from = w.player_pos();
    let technique = format!("technique/{}", w.state.actors[&goblin].key);
    let blow = blow_label(&w, goblin, w.state.player);
    let chance = w.content.tuning().creature_ability.percent;
    let wanted: [Wanted<'_>; 2] = [
        (&technique, &|rng| rng.chance(chance)),
        (&blow, &|rng| Rolled::Hit.rolls(rng)),
    ];
    rig_each(&mut w, &wanted);
    run(&mut w, "wait");
    assert_eq!(w.player_pos(), from.step(Dir::W));
    let staggered = crate::test_support::status(&w, "staggered");
    assert!(w.state.player().effects.has(staggered));
    said_in_order(&w, "The goblin uses shield rush.", "The goblin bashes you");
    said_in_order(&w, "The goblin bashes you", "You are driven back.");
}

/// What the player is told of `events`.
fn told(w: &World, events: &[Event]) -> Vec<String> {
    let (reports, _) = w.perceive_events(&mut events.to_vec());
    (reports.iter())
        .map(|(line, _)| english_of(&w.content, line))
        .collect()
}

#[test]
fn one_unseen_is_not_named_for_its_technique_wherever_it_stood() {
    let (mut w, goblin) = armed(&[], &[]);
    let at = Pos::new(8, 3);
    let ability = ability(&w, "spears", "lunge");
    let uses = [Event::Used {
        by: goblin,
        at,
        ability,
    }];
    assert_eq!(told(&w, &uses), ["The goblin uses lunge."]);
    let invisible = crate::test_support::status(&w, "invisible");
    w.afflict(goblin, invisible, 1, None, &mut Vec::new());
    w.look_again();
    assert!(w.perception.sees_actors_at(at));
    assert_eq!(told(&w, &uses), [""; 0]);
}

#[test]
fn a_player_in_the_dark_knows_they_are_driven_back_and_slammed() {
    let w = scene(HALL).level("ambient = [0, 0, 0, 0]").world();
    let (actor, far) = (w.state.player, Pos::new(10, 5));
    assert!(!w.perception.sees_actors_at(far));
    let events = [
        Event::Driven { actor, from: far },
        Event::Slammed { actor, at: far },
    ];
    let lines = ["You are driven back.", "You crash to a halt."];
    assert_eq!(told(&w, &events), lines);
}

/// Fire cloak answers the blow, and the one who struck it dies in the middle of its own active.
#[test]
fn a_creature_may_die_of_its_own_technique() {
    for (values, gear, active) in [
        (("great_weapon", 70), &["great_sword"][..], "mighty_swing"),
        (("staff_fighter", 70), &["quarterstaff"], "staff_sweep"),
        (
            ("sword_and_board", 70),
            &["short_sword", "small_shield"],
            "shield_rush",
        ),
    ] {
        let (mut w, goblin) = armed(&[values], gear);
        let player = w.state.player;
        // Its back to the wall: a rush would slam it there.
        w.move_actor(player, Pos::new(1, 3));
        w.move_actor(goblin, Pos::new(2, 3));
        let cloak = crate::test_support::status(&w, "fire_cloaked");
        w.afflict(player, cloak, 50, None, &mut Vec::new());
        w.state_mut().actors.get_mut(&goblin).expect("it").hp = 1;
        rig_blow(&mut w, (goblin, player), Rolled::Hit);
        let ability = ability(&w, values.0, active);
        let aim = Aimed::Dir(Dir::W);
        let price = w.carry_out(goblin, Plan::Use { ability, aim }, &mut Vec::new());
        assert!(!w.state.actors.contains_key(&goblin), "{active}: burnt");
        assert!(price > 0, "{active}");
    }
}

#[test]
fn a_sweep_waits_for_two_foes() {
    let (mut w, goblin) = armed(&[("staff_fighter", 70)], &["quarterstaff"]);
    assert_eq!(chosen(&mut w, goblin), [""; 0]);
    let at = w.state.actors[&goblin].pos;
    let wolf = w.content.creature_id("wolf").expect("wolf");
    let source = crate::world::allies::ally::AllySource::Summoned { spell: None };
    let wolf = w.make_ally(wolf, at.step(Dir::E), source, None);
    noticed(&mut w);
    // It counts only those it has noticed.
    assert_eq!(chosen(&mut w, goblin), [""; 0]);
    let key = w.state.actors[&wolf].key;
    let goblin_now = w.state_mut().actors.get_mut(&goblin).expect("it");
    goblin_now.noticed.insert(key, 0);
    assert_eq!(chosen(&mut w, goblin), ["staff_sweep"]);
}

#[test]
fn a_shield_wall_is_for_the_hurt() {
    let (mut w, goblin) = armed(&[("sword_and_board", 90)], &["short_sword", "small_shield"]);
    assert_eq!(chosen(&mut w, goblin), ["shield_rush"]);
    w.state_mut().actors.get_mut(&goblin).expect("it").hp = 100;
    assert_eq!(chosen(&mut w, goblin), ["shield_rush", "shield_wall"]);
}

#[test]
fn a_lunge_reaches_from_two_cells_off() {
    let (mut w, goblin) = armed(&[("spears", 90)], &["spear"]);
    let at = w.player_pos();
    w.move_actor(goblin, Pos::new(at.x + 2, at.y));
    assert_eq!(chosen(&mut w, goblin), ["lunge"]);
    // Off the straight line it closes in.
    w.move_actor(goblin, Pos::new(at.x + 2, at.y + 1));
    assert_eq!(chosen(&mut w, goblin), [""; 0]);
}

#[test]
fn an_archer_s_shots_spare_its_friends() {
    let (mut w, goblin) = armed(&[("great_weapon", 10)], &[]);
    let at = w.player_pos();
    let archer = spawn_at(
        &mut w,
        "skeleton_archer",
        Pos::new(at.x + 5, at.y),
        50,
        Noticed::Each,
    );
    arm(
        &mut w,
        archer,
        &[("marksman", 80), ("bows", 90)],
        &["short_bow", "arrow"],
    );
    w.move_actor(goblin, Pos::new(1, 1));
    let shots = ["gap_shot", "piercing_shot", "volley"];
    assert_eq!(chosen(&mut w, archer), shots);
    // A friend behind the player, on the line of a shot that flies on.
    w.move_actor(goblin, at.step(Dir::W));
    assert!(w.stance(archer, goblin) != crate::content::Stance::Hostile);
    assert_eq!(chosen(&mut w, archer), [""; 0]);
}

#[test]
fn one_for_the_player_alone_is_never_considered() {
    let (mut w, goblin) = armed(&[("wind_style", 40)], &[]);
    let id = w.content.weapon_ability_id("wind_step").expect("it");
    assert!(w.content.weapon_ability(id).purpose.player_only.is_some());
    assert_eq!(chosen(&mut w, goblin), [""; 0]);
}

/// A run in which a creature uses one replays, and goes on the same from a save with its stamina
/// partly spent.
#[test]
fn techniques_replay_and_survive_saves() {
    let hall = HALL.replacen("@.", "@w", 1);
    let begun = |seed| {
        scene(&hall)
            .level("ambient = [200, 200, 200, 0]")
            .legend('w', "creature = \"orc+warlord\"")
            .start("hp = 400")
            .seed(seed)
            .world()
    };
    let used = |w: &World| times_said_part(w, "The orc warlord uses sunder.") > 0;
    let w = (0..200).map(begun).find(|w| {
        let mut w = w.clone();
        run(&mut w, "wait*3");
        used(&w)
    });
    let (w, loaded) = replays_and_saves(w.expect("one uses it"), "wait*3");
    assert!(used(&w));
    let pool = w.content.everyone_resource().expect("stamina");
    let warlord = (loaded.state.actors.values()).find(|a| a.id != w.state.player);
    let warlord = warlord.expect("it").id;
    assert!(stamina(&loaded, warlord) < loaded.resource_max(warlord, pool));
}

const CHARGE: Ability = Ability::Class(ClassActive::Charge);

/// [`armed`]'s goblin with Charge, four cells east of the player.
fn charger() -> (World, ActorId) {
    let (mut w, goblin) = armed(&[], &[]);
    let content = w.content.clone();
    let me = w.state_mut().actors.get_mut(&goblin).expect("it");
    me.take_talent(&content, "charge", None);
    let at = w.player_pos();
    w.move_actor(goblin, Pos::new(at.x + 4, at.y));
    noticed(&mut w);
    (w, goblin)
}

/// `id` charges the player; the events and the price.
fn charges(w: &mut World, id: ActorId) -> (Vec<Event>, i64) {
    let aim = Aimed::Cell(w.player_pos());
    let mut events = Vec::new();
    let ability = CHARGE;
    let price = w.carry_out(id, Plan::Use { ability, aim }, &mut events);
    (events, price)
}

fn strikes(events: &[Event], id: ActorId) -> bool {
    (events.iter()).any(|e| matches!(e, Event::Attacked { attacker, .. } if *attacker == id))
}

#[test]
fn a_creature_charges_as_the_player_does() {
    let (mut w, goblin) = charger();
    let (at, full) = (w.player_pos(), stamina(&w, goblin));
    let step = w.step_price_at(goblin, Pos::new(at.x + 3, at.y), false);
    let (events, price) = charges(&mut w, goblin);
    assert_eq!(w.state.actors[&goblin].pos, at.step(Dir::E));
    assert!(strikes(&events, goblin));
    // A point, and 1, 2, 3 for the cells; three steps' time, the blow free.
    assert_eq!((full - stamina(&w, goblin), price), (7, 3 * step));
    assert_eq!(told(&w, &events)[0], "The goblin charges!");
}

#[test]
fn a_charge_is_chosen_from_afar_on_an_open_way() {
    let (mut w, goblin) = charger();
    assert_eq!(chosen(&mut w, goblin), ["charge"]);
    let at = w.player_pos();
    let between = Pos::new(at.x + 2, at.y);
    let fire = {
        let mut w = w.clone();
        let grass = w.content.terrain_id("grass").expect("grass");
        w.set_terrain(between, grass);
        w.ignite(w.content.damage_type_id("fire"), &[between]);
        assert!(w.state.current().is_burning(between));
        chosen(&mut w, goblin)
    };
    assert_eq!(fire, [""; 0]);
    let friend = spawn_at(&mut w, "goblin", between, 10, Noticed::Each);
    assert_eq!(chosen(&mut w, goblin), [""; 0]);
    w.move_actor(friend, Pos::new(1, 1));
    w.move_actor(goblin, at.step(Dir::E));
    assert_eq!(chosen(&mut w, goblin), [""; 0]);
}

#[test]
fn a_charge_ends_at_one_the_charger_does_not_see() {
    let (mut w, goblin) = charger();
    let between = w.player_pos().step(Dir::E);
    let wolf = w.content.creature_id("wolf").expect("wolf");
    let source = crate::world::allies::ally::AllySource::Summoned { spell: None };
    let wolf = w.make_ally(wolf, between, source, None);
    let invisible = crate::test_support::status(&w, "invisible");
    w.afflict(wolf, invisible, 1, None, &mut Vec::new());
    assert_eq!(chosen(&mut w, goblin), ["charge"]);
    let (events, _) = charges(&mut w, goblin);
    assert_eq!(w.state.actors[&goblin].pos, between.step(Dir::E));
    assert!(!strikes(&events, goblin));
}

/// Its own turn, through the player's wait: the bump is told after the charge.
#[test]
fn a_charge_is_told_before_the_bump_that_ends_it() {
    let (mut w, goblin) = charger();
    let (player, at) = (w.state.player, w.player_pos());
    w.move_actor(goblin, Pos::new(at.x + 3, at.y));
    let wolf = w.content.creature_id("wolf").expect("wolf");
    let source = crate::world::allies::ally::AllySource::Summoned { spell: None };
    let wolf = w.make_ally(wolf, at.step(Dir::W), source, None);
    noticed(&mut w);
    lull(&mut w, wolf);
    // The wolf is whom it sees, the player who stands in its way.
    let invisible = crate::test_support::status(&w, "invisible");
    w.afflict(player, invisible, 1, None, &mut Vec::new());
    let label = format!("technique/{}", w.state.actors[&goblin].key);
    let chance = w.content.tuning().creature_ability.percent;
    rig(&mut w, &label, |rng| rng.chance(chance));
    run(&mut w, "wait");
    assert_eq!(w.state.actors[&goblin].pos, w.player_pos().step(Dir::E));
    said_in_order(&w, "The goblin charges!", "The goblin bumps into you.");
}

#[test]
fn the_oath_pays_a_creature_s_charge_in_blood() {
    let (mut w, goblin) = charger();
    let oath = w.content.unique("oath").expect("the Oath").stack.clone();
    outfit(&mut w, goblin, vec![oath]);
    let (of, all) = (
        w.content.everyone_resource().expect("stamina"),
        stamina(&w, goblin),
    );
    w.spend_resource(goblin, of, all - 1, &mut Vec::new());
    let hp = w.state.actors[&goblin].hp;
    let (events, _) = charges(&mut w, goblin);
    assert!(strikes(&events, goblin));
    assert!(w.state.actors[&goblin].hp < hp);
    // The Oath's blow may give a point back.
    assert!(stamina(&w, goblin) <= 1);
}

#[test]
fn onraes_makes_a_creature_s_charge_free() {
    let (mut w, goblin) = charger();
    let boots = w.content.unique("onraes").expect("Onrǣs").stack.clone();
    outfit(&mut w, goblin, vec![boots]);
    let full = stamina(&w, goblin);
    let (events, _) = charges(&mut w, goblin);
    assert!(strikes(&events, goblin));
    assert_eq!(stamina(&w, goblin), full);
}

/// A creature that strikes, with trait `kind`.
fn bound(kind: &str) -> String {
    format!(
        r##"
[[creature]]
id = "te_bound"
name = "bound"
glyph = "b"
fg = "#806040"
weight = 60000
faction = "vermin"
speed = 100
base_hp = 100
traits = ["{kind}"]
[[creature.attack]]
damage = "1d4"
damage_type = "slashing"
name = "knob"
verb = "knocks"
"##
    )
}

#[test]
fn neither_the_rooted_nor_an_unharmed_lurker_charges() {
    for (kind, wounded, does) in [
        ("breathing", 0, &["charge"][..]),
        ("rooted", 1, &[]),
        ("lurker", 0, &[]),
        ("lurker", 1, &["charge"]),
    ] {
        let mut w = scene(HALL)
            .level("ambient = [200, 200, 200, 0]")
            .file("data/creatures/zz_te_test.toml", &bound(kind))
            .world();
        let id = spawn_at(&mut w, "te_bound", Pos::new(7, 3), 100, Noticed::Each);
        let content = w.content.clone();
        let me = w.state_mut().actors.get_mut(&id).expect("it");
        me.take_talent(&content, "charge", None);
        me.hp = me.max_hp() - wounded;
        assert_eq!(chosen(&mut w, id), does, "{kind}, {wounded} down");
    }
}

#[test]
fn an_orc_berserker_has_learnt_to_charge() {
    let mut w = scene(HALL)
        .level("ambient = [200, 200, 200, 0]")
        .start("hp = 400")
        .world();
    let far = Pos::new(8, 3);
    let orc = spawn_at(&mut w, "orc+berserker", far, 50, Noticed::Each);
    assert!(chosen(&mut w, orc).contains(&"charge".to_string()));
}

/// Whether the player is frightened.
fn cowed(w: &World) -> bool {
    let fear = crate::test_support::status(w, "frightened");
    w.state.player().effects.has(fear)
}

/// The player's nerve against the next `source` of `id`'s of difficulty `base`, rigged to fail.
fn faint(w: &mut World, id: ActorId, source: &str, base: i32) {
    let difficulty = threat(&w.state.actors[&id], &w.content, base);
    let player = w.state.player();
    let nerve = player.check_modifier(&w.content, Stat::Willpower);
    let label = format!("fear/{source}/{}", player.key);
    rig_check(w, &label, nerve, difficulty, false);
}

#[test]
fn a_raging_creature_roars_its_war_cry() {
    let (mut w, goblin) = armed(&[], &[]);
    let content = w.content.clone();
    let me = w.state_mut().actors.get_mut(&goblin).expect("it");
    for talent in ["rage", "war_cry"] {
        me.take_talent(&content, talent, None);
    }
    let pool = content.resource_id("rage").expect("rage");
    let rage = |w: &World| w.state.actors[&goblin].held(&content, pool);
    // Not before it rages.
    assert_eq!(chosen(&mut w, goblin), ["rage"]);
    w.grant_resource_with_status(goblin, pool, Some(goblin), &mut Vec::new());
    assert_eq!(chosen(&mut w, goblin), ["war_cry"]);
    let before = rage(&w).expect("held");
    faint(&mut w, goblin, "war_cry", 10);
    let (ability, aim) = (Ability::Class(ClassActive::WarCry), Aimed::Nothing);
    let log = said(&w).len();
    let mut events = Vec::new();
    w.carry_out(goblin, Plan::Use { ability, aim }, &mut events);
    assert_eq!(rage(&w), Some(before - 4));
    assert!(cowed(&w));
    // All of it is told in its place, none at once.
    assert_eq!(said(&w).len(), log);
    let lines = ["The goblin roars in fury!", "You are frightened."];
    assert_eq!(told(&w, &events), lines);
    // Not again at one who quails already.
    assert_eq!(chosen(&mut w, goblin), [""; 0]);
}

/// [`armed`]'s goblin, raging, with War cry.
fn crier() -> (World, ActorId) {
    let (mut w, goblin) = armed(&[], &[]);
    let content = w.content.clone();
    let me = w.state_mut().actors.get_mut(&goblin).expect("it");
    for talent in ["rage", "war_cry"] {
        me.take_talent(&content, talent, None);
    }
    let pool = content.resource_id("rage").expect("rage");
    w.grant_resource_with_status(goblin, pool, Some(goblin), &mut Vec::new());
    (w, goblin)
}

/// Creature `id` uses an ability in its own turn, through the player's wait.
fn uses_one(w: &mut World, id: ActorId) {
    let label = format!("technique/{}", w.state.actors[&id].key);
    let chance = w.content.tuning().creature_ability.percent;
    rig(w, &label, |rng| rng.chance(chance));
    run(w, "wait");
}

/// It learns of the ward by its cry alone, and forgets it with the fight.
#[test]
fn a_cry_warded_off_is_told_before_the_ward_and_not_made_again() {
    let (mut w, goblin) = crier();
    let turncoat = w.content.unique("turncoat").expect("it").stack.clone();
    let player = w.state.player;
    outfit(&mut w, player, vec![turncoat]);
    assert_eq!(chosen(&mut w, goblin), ["war_cry"]);
    uses_one(&mut w, goblin);
    said_in_order(
        &w,
        "The goblin roars in fury!",
        "Fear finds no hold on you.",
    );
    assert!(!cowed(&w));
    assert_eq!(chosen(&mut w, goblin), [""; 0]);
    let it = w.state_mut().actors.get_mut(&goblin).expect("it");
    it.forget_fight();
    assert_eq!(chosen(&mut w, goblin), ["war_cry"]);
}

#[test]
fn a_cry_frightens_foes_and_tells_of_them_but_spares_the_criers_own() {
    let (mut w, goblin) = crier();
    let at = w.player_pos();
    let friend = spawn_at(&mut w, "goblin", Pos::new(9, 3), 10, Noticed::Each);
    let wolf = w.content.creature_id("wolf").expect("wolf");
    let source = crate::world::allies::ally::AllySource::Summoned { spell: None };
    let wolf = w.make_ally(wolf, at.step(Dir::W), source, None);
    noticed(&mut w);
    let (crier, turn) = (w.state.actors[&goblin].key, w.state.turn);
    let it = w.state_mut().actors.get_mut(&wolf).expect("it");
    it.noticed.insert(crier, turn);
    let label = format!("fear/war_cry/{}", w.state.actors[&wolf].key);
    let technique = format!("technique/{}", w.state.actors[&goblin].key);
    let chance = w.content.tuning().creature_ability.percent;
    let faints =
        |rng: &mut crate::rng::Rng| crate::combat::roll_natural(rng) == crate::combat::FUMBLE;
    let wanted: [Wanted<'_>; 2] = [(&technique, &|rng| rng.chance(chance)), (&label, &faints)];
    rig_each(&mut w, &wanted);
    run(&mut w, "wait");
    let fear = crate::test_support::status(&w, "frightened");
    assert!(w.state.actors[&wolf].effects.has(fear));
    assert!(!w.state.actors[&friend].effects.has(fear));
    said_in_order(&w, "The goblin roars in fury!", "quails and flees.");
}

#[test]
fn no_threat_is_chosen_at_the_mindless_nor_by_a_lurker() {
    let (mut w, goblin) = crier();
    let content = w.content.clone();
    let threat = |w: &mut World, target: ActorId| {
        let at = w.state.actors[&target].pos;
        (0..100).any(|_| matches!(w.fight(goblin, target, at), Plan::Use { .. }))
    };
    let player = w.state.player;
    assert!(threat(&mut w, player));
    let skeleton = content.creature_id("skeleton").expect("it");
    let source = crate::world::allies::ally::AllySource::Summoned { spell: None };
    let at = w.state.actors[&goblin].pos.step(Dir::E);
    let skeleton = w.make_ally(skeleton, at, source, None);
    noticed(&mut w);
    assert!(!threat(&mut w, skeleton));

    let mut w = scene(HALL)
        .level("ambient = [200, 200, 200, 0]")
        .file("data/creatures/zz_te_test.toml", &bound("lurker"))
        .world();
    let id = spawn_at(&mut w, "te_bound", Pos::new(7, 3), 100, Noticed::Each);
    let skill = w.content.skill_id("intimidate").expect("intimidate");
    w.edit_actor(id).expect("it").skills.add(skill, 40);
    let me = w.state_mut().actors.get_mut(&id).expect("it");
    me.hp = me.max_hp();
    assert_eq!(chosen(&mut w, id), [""; 0]);
    w.state_mut().actors.get_mut(&id).expect("it").hp -= 1;
    assert_eq!(chosen(&mut w, id), ["intimidate"]);
}

#[test]
fn a_creature_flies_into_a_rage_with_its_foe_beside_it() {
    let (mut w, goblin) = armed(&[], &[]);
    let content = w.content.clone();
    let me = w.state_mut().actors.get_mut(&goblin).expect("it");
    me.take_talent(&content, "rage", None);
    assert_eq!(chosen(&mut w, goblin), ["rage"]);
    let far = {
        let mut w = w.clone();
        let at = w.player_pos();
        w.move_actor(goblin, Pos::new(at.x + 3, at.y));
        chosen(&mut w, goblin)
    };
    assert_eq!(far, [""; 0]);
    let (ability, aim) = (Ability::Class(ClassActive::Rage), Aimed::Nothing);
    let mut events = Vec::new();
    w.carry_out(goblin, Plan::Use { ability, aim }, &mut events);
    let raging = crate::test_support::status(&w, "raging");
    assert!(w.state.actors[&goblin].effects.has(raging));
    assert_eq!(told(&w, &events), ["The goblin flies into a rage!"]);
    // Not again while it rages.
    assert_eq!(chosen(&mut w, goblin), [""; 0]);
}

/// In its own turn; then, the rage run out, it is exhausted and does not rage again.
#[test]
fn a_creature_s_rage_ends_in_exhaustion() {
    let (mut w, goblin) = armed(&[], &[]);
    let content = w.content.clone();
    let me = w.state_mut().actors.get_mut(&goblin).expect("it");
    me.take_talent(&content, "rage", None);
    uses_one(&mut w, goblin);
    assert_eq!(times_said_part(&w, "The goblin flies into a rage!"), 1);
    let suffers = |w: &World, id: &str| {
        let status = crate::test_support::status(w, id);
        w.state.actors[&goblin].effects.has(status)
    };
    assert!(suffers(&w, "raging"));
    let pool = content.resource_id("rage").expect("rage");
    let left = w.state.actors[&goblin].held(&content, pool).expect("held");
    w.spend_resource(goblin, pool, left, &mut Vec::new());
    assert!(!suffers(&w, "raging") && suffers(&w, "exhausted"));
    assert_eq!(chosen(&mut w, goblin), [""; 0]);
}

#[test]
fn a_creature_gets_its_second_wind_in_its_own_turn() {
    let (mut w, goblin) = armed(&[], &[]);
    let content = w.content.clone();
    let me = w.state_mut().actors.get_mut(&goblin).expect("it");
    me.take_talent(&content, "vigour", None);
    me.hp = 100;
    uses_one(&mut w, goblin);
    assert_eq!(times_said_part(&w, "The goblin gets a second wind."), 1);
    assert_eq!(w.state.actors[&goblin].hp, 108);
}

#[test]
fn a_wounded_creature_gets_its_second_wind_once() {
    let (mut w, goblin) = armed(&[], &[]);
    let content = w.content.clone();
    let me = w.state_mut().actors.get_mut(&goblin).expect("it");
    me.take_talent(&content, "vigour", None);
    assert_eq!(chosen(&mut w, goblin), [""; 0]);
    w.state_mut().actors.get_mut(&goblin).expect("it").hp = 100;
    assert_eq!(chosen(&mut w, goblin), ["vigour"]);
    let (ability, aim) = (Ability::Vigour, Aimed::Nothing);
    let mut events = Vec::new();
    w.carry_out(goblin, Plan::Use { ability, aim }, &mut events);
    // One a level, at least 8.
    assert_eq!(w.state.actors[&goblin].hp, 108);
    assert_eq!(told(&w, &events), ["The goblin gets a second wind."]);
    // Winded.
    assert_eq!(chosen(&mut w, goblin), [""; 0]);
}

#[test]
fn a_creature_trained_in_it_threatens() {
    let (mut w, goblin) = armed(&[], &[]);
    let skill = w.content.skill_id("intimidate").expect("intimidate");
    w.edit_actor(goblin).expect("it").skills.add(skill, 40);
    assert_eq!(chosen(&mut w, goblin), ["intimidate"]);
    let base = w.content.intimidate().difficulty;
    faint(&mut w, goblin, "war_cry", base);
    let (ability, aim) = (Ability::Intimidate, Aimed::Cell(w.player_pos()));
    let log = said(&w).len();
    let mut events = Vec::new();
    w.carry_out(goblin, Plan::Use { ability, aim }, &mut events);
    assert!(cowed(&w));
    // All of it is told in its place, none at once.
    assert_eq!(said(&w).len(), log);
    assert_eq!(told(&w, &events)[0], "The goblin utters a threat.");
}

#[test]
fn a_creature_threatens_in_its_own_turn() {
    let (mut w, goblin) = armed(&[], &[]);
    let skill = w.content.skill_id("intimidate").expect("intimidate");
    w.edit_actor(goblin).expect("it").skills.add(skill, 40);
    uses_one(&mut w, goblin);
    assert_eq!(times_said_part(&w, "The goblin utters a threat."), 1);
}
