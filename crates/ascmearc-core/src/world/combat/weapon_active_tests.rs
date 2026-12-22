//! Active weapon abilities in the world (the combat progression design §4.5, §4.6, §6):
//! each of the twelve on a hand-made fight, their costs (stamina spent after the refusals, time
//! at the energy percent), the rows greyed short of stamina or not so held, Practised technique
//! and Armour-breaker, and the pool granted with the first active a rank teaches.

use super::weapon_active::Aimed;
use crate::ability::{Ability, Unavailable};
use crate::action::AttackKind;
use crate::combat::{Attack, Category, Defence, Profile, Strike};
use crate::content::{STAMINA, WeaponDoes};
use crate::dice::Dice;
use crate::equipment;
use crate::test_support::{Rolled, rig_blow, said, scene};
use crate::weapon_skills::WeaponSkills;
use crate::world::*;

// Sure weapons of every kind the actives ask for, a shield, a tower of a shield, and a bow.
const OBJECTS: &str = r##"
[[object]]
id = "wt_knife"
name = "test knife"
glyph = ")"
fg = "#c0c0c0"
class = "melee_weapons"
materials = ["steel"]
weight = 300
value = 0
slot = "main_hand"
light_weapon = true
damage = "1d2"
to_hit = 20
category = "long_blades"
damage_type = "slashing"

[[object]]
id = "wt_spear"
name = "test spear"
glyph = "/"
fg = "#c0c0c0"
class = "melee_weapons"
materials = ["steel"]
weight = 1000
value = 0
slot = "main_hand"
damage = "1d2"
to_hit = 20
category = "spears"
damage_type = "piercing"

[[object]]
id = "wt_axe"
name = "test axe"
glyph = ")"
fg = "#c0c0c0"
class = "melee_weapons"
materials = ["steel"]
weight = 1000
value = 0
slot = "main_hand"
damage = "1d2+19"
to_hit = 20
category = "axes"
damage_type = "slashing"

[[object]]
id = "wt_greatsword"
name = "test greatsword"
glyph = ")"
fg = "#c0c0c0"
class = "melee_weapons"
materials = ["steel"]
weight = 3000
value = 0
slot = "main_hand"
two_handed = true
damage = "20d2"
to_hit = 20
category = "great_blades"
damage_type = "slashing"

[[object]]
id = "wt_staff"
name = "test staff"
glyph = "/"
fg = "#c0c0c0"
class = "melee_weapons"
materials = ["wood"]
weight = 1500
value = 0
slot = "main_hand"
two_handed = true
damage = "1d2"
to_hit = 20
category = "staves"
spell_hand = true
damage_type = "bludgeoning"

[[object]]
id = "wt_shield"
name = "test shield"
glyph = "["
fg = "#c0c0c0"
class = "shields"
armour_skill = "light_armour"
materials = ["wood"]
weight = 2500
value = 0
slot = "off_hand"
shield = 2
bash = "1d2"

[[object]]
id = "wt_tower"
name = "test tower"
glyph = "["
fg = "#c0c0c0"
class = "shields"
armour_skill = "light_armour"
materials = ["wood"]
weight = 2500
value = 0
slot = "off_hand"
shield = 20

[[object]]
id = "wt_bow"
name = "test bow"
glyph = "}"
fg = "#c0c0c0"
class = "missile_weapons"
materials = ["wood"]
weight = 500
value = 0
slot = "missile_weapon"
launches = "arrow"
damage = "1d2+19"
to_hit = 20
category = "bows"
damage_type = "piercing"
range = 10
"##;

// Posts that only stand: plain, armoured, behind a tower of a shield; and a peaceful one.
const CREATURES: &str = r##"
[[creature]]
id = "wt_post"
name = "post"
glyph = "p"
fg = "#806040"
weight = 60000
faction = "vermin"
speed = 100
base_hp = 1000

[[creature]]
id = "wt_plate"
name = "plated post"
glyph = "P"
fg = "#806040"
weight = 60000
faction = "vermin"
speed = 100
base_hp = 1000
natural = { defence = 0, protection = 8, name = "iron plates" }

[[creature]]
id = "wt_bones"
name = "bone post"
glyph = "b"
fg = "#806040"
weight = 60000
faction = "vermin"
speed = 100
base_hp = 1000
traits = ["no-vitals"]

[[creature]]
id = "wt_guard"
name = "guard"
glyph = "g"
fg = "#806040"
weight = 60000
faction = "vermin"
speed = 100
base_hp = 1000

[[creature]]
id = "wt_friend"
name = "friend"
glyph = "f"
fg = "#806040"
weight = 60000
faction = "peaceful"
speed = 100
base_hp = 1000
"##;
/// A world on `map` where nobody but the player acts, and the player holds stamina.
fn world(map: &str) -> World {
    let yard = (scene(map.trim_end()).file("data/objects/zz_wt_test.toml", OBJECTS))
        .file("data/creatures/zz_wt_test.toml", CREATURES)
        .legend('p', "creature = \"wt_post\"")
        .legend('P', "creature = \"wt_plate\"")
        .legend('b', "creature = \"wt_bones\"")
        .legend(
            'g',
            "creature = \"wt_guard\", carry = [\"wt_tower\"], wield = \"wt_tower\"",
        )
        .legend('f', "creature = \"wt_friend\"")
        .legend('+', "terrain = \"door_closed\"");
    // Toughness 14: a pool of 12, so a refill to 12 is within the maximum (the pool is kept
    // within it after every action, `keep_resources_within_max`).
    let mut w = yard.start("stats = { toughness = 14 }").still().world();
    let player = w.player_id();
    let stamina = w.content().resource_id(STAMINA).expect("stamina");
    w.grant_resource(player, stamina);
    refill(&mut w);
    w
}

/// The player's stamina is 12 again.
fn refill(w: &mut World) {
    let stamina = w.content().resource_id(STAMINA).expect("stamina");
    w.player_mut()
        .rare_mut()
        .resources
        .get_mut(stamina)
        .expect("the pool")
        .value = 12;
}

/// The player holds `object` in a free slot it fits.
fn give(w: &mut World, object: &str) {
    let content = w.content().clone();
    let me = w.player_mut();
    let object = content.object_id(object).expect("an object");
    me.edit(&content)
        .inventory
        .push(crate::object::Stack::new(object, 1), &content);
    let item = me.inventory.len() - 1;
    let slot = equipment::free_slot(&content, me.equipment(), object).expect("a free slot");
    me.edit(&content).inventory.put_on(
        &equipment::slots_taken(&content, object, slot),
        item,
        &content,
    );
}

/// The player carries `count` arrows, readied.
fn arrows(w: &mut World, count: u32) {
    let content = w.content().clone();
    let arrow = content.object_id("arrow").expect("arrow");
    let me = w.player_mut();
    me.edit(&content)
        .inventory
        .push(crate::object::Stack::new(arrow, count), &content);
    let item = me.inventory.len() - 1;
    let slot = equipment::free_slot(&content, me.equipment(), arrow).expect("a quiver");
    me.edit(&content).inventory.put_on(
        &equipment::slots_taken(&content, arrow, slot),
        item,
        &content,
    );
}

/// The player's values are exactly `values`.
fn values(w: &mut World, values: &[(&str, u16)]) {
    let content = w.content().clone();
    let table = content.weapon_skills();
    let values = values.iter().map(|&(s, v)| (table.id(s).expect(s), v));
    w.player_mut().weapon_skills = WeaponSkills::from_values(values);
}

fn at(w: &World, x: i32, y: i32) -> ActorId {
    let level = &w.state.current().record.id;
    w.state.actor_at(level, Pos::new(x, y)).expect("someone").id
}

/// The hit points actor `id` has lost.
fn lost_hp(w: &World, id: ActorId) -> i32 {
    let actor = &w.state.actors[&id];
    actor.max_hp() - actor.hp
}

fn stamina(w: &World) -> u16 {
    let id = w.content().resource_id(STAMINA).expect("stamina");
    w.state
        .player()
        .rare()
        .resources
        .get(id)
        .map_or(0, |p| p.value)
}

fn use_(w: &mut World, text: &str) -> Outcome {
    w.apply(&text.parse::<Action>().expect("action text"))
}

/// The player uses `name` aimed `aim` straight through the rules: what it cost.
fn spent(w: &mut World, name: &str, aim: Aimed) -> Spent {
    let mut events = Vec::new();
    w.use_weapon(name, aim, &mut events)
}

/// What a plain blow with what the player holds costs them now.
fn blow_price(w: &World) -> i64 {
    let me = w.state.player();
    let skills = me.attack_skills(w.content(), AttackKind::Melee, None);
    let with = me.weapon_item(w.content());
    w.attack_price(w.player_id(), ActionKind::Melee, with, skills)
}

fn strikes(outcome: &Outcome, kind: AttackKind) -> Vec<Option<Strike>> {
    (outcome.events.iter())
        .filter_map(|e| match e {
            Event::Attacked {
                kind: k, strike, ..
            } if *k == kind => Some(*strike),
            _ => None,
        })
        .collect()
}

#[test]
fn lunge_reaches_over_an_empty_pace_and_is_refused_over_a_door_or_a_friend() {
    let mut w = world("######\n#@.p.#\n######\n");
    give(&mut w, "wt_spear");
    values(&mut w, &[("spears", 90)]);
    let post = at(&w, 3, 1);
    let price = w.active_price(
        w.content().weapon_ability_id("lunge").unwrap(),
        blow_price(&w),
    );
    assert_eq!(price, blow_price(&w), "a lunge at 100 % is a blow's time");
    assert_eq!(
        spent(&mut w, "lunge", Aimed::Dir(Dir::E)),
        Spent::Turn(price)
    );
    assert_eq!(stamina(&w), 12 - 3, "{}", stamina(&w));
    assert!(lost_hp(&w, post) > 0, "{:#?}", said(&w));
    // Refused, costing nothing, over a closed door, a friend, and with nobody in reach.
    for map in [
        "######\n#@+p.#\n######\n",
        "######\n#@fp.#\n######\n",
        "######\n#@..p#\n######\n",
    ] {
        let mut w = world(map);
        give(&mut w, "wt_spear");
        values(&mut w, &[("spears", 90)]);
        let before = (stamina(&w), w.state_hash());
        let outcome = use_(&mut w, "use:lunge:E");
        assert!(!outcome.took_turn, "{map}: {:#?}", said(&w));
        assert_eq!(stamina(&w), before.0, "{map}");
    }
    // A foe right beside is struck as any blow.
    let mut w = world("######\n#@p..#\n######\n");
    give(&mut w, "wt_spear");
    values(&mut w, &[("spears", 90)]);
    let outcome = use_(&mut w, "use:lunge:E");
    assert_eq!(strikes(&outcome, AttackKind::Melee).len(), 1);
}

#[test]
fn piercing_shot_flies_on_to_the_next() {
    let mut pierced = false;
    for _ in 0..8 {
        let mut w = world("#########\n#@.p.p..#\n#########\n");
        give(&mut w, "wt_bow");
        arrows(&mut w, 5);
        values(&mut w, &[("bows", 90)]);
        let outcome = use_(&mut w, "use:piercing_shot:3,1");
        assert!(outcome.took_turn, "{:#?}", said(&w));
        assert_eq!(stamina(&w), 12 - 4);
        let shots = strikes(&outcome, AttackKind::Ranged);
        if shots.first().is_some_and(|s| s.is_some_and(|s| s.is_hit())) {
            assert_eq!(shots.len(), 2, "on to the second: {:#?}", said(&w));
            pierced = true;
            break;
        }
    }
    assert!(pierced);
}

#[test]
fn sunder_and_gap_shot_are_not_soaked() {
    // The axe does 20 a hit; the plates soak 4 to 8 of it, but not of a sunder.
    let mut w = world("#####\n#@P.#\n#####\n");
    give(&mut w, "wt_axe");
    values(&mut w, &[("axes", 90)]);
    let plate = at(&w, 2, 1);
    let outcome = use_(&mut w, "use:sunder:E");
    let hit = strikes(&outcome, AttackKind::Melee)[0].expect("a roll");
    if hit.is_hit() {
        assert!(lost_hp(&w, plate) >= 20, "{}", lost_hp(&w, plate));
    }
    let lost = |sunder: bool| {
        let mut w = world("#####\n#@P.#\n#####\n");
        give(&mut w, "wt_axe");
        values(&mut w, &[("axes", 90)]);
        let plate = at(&w, 2, 1);
        if sunder {
            use_(&mut w, "use:sunder:E");
        } else {
            use_(&mut w, "move:E");
        }
        lost_hp(&w, plate)
    };
    assert!(lost(true) > lost(false), "{} {}", lost(true), lost(false));
    // Gap shot: the bow's 20 unsoaked.
    let mut w = world("#######\n#@.P..#\n#######\n");
    give(&mut w, "wt_bow");
    arrows(&mut w, 5);
    values(&mut w, &[("bows", 10), ("marksman", 70)]);
    let plate = at(&w, 3, 1);
    let outcome = use_(&mut w, "use:gap_shot:3,1");
    assert_eq!(stamina(&w), 12 - 4);
    if strikes(&outcome, AttackKind::Ranged)[0].is_some_and(|s| s.is_hit()) {
        assert!(lost_hp(&w, plate) >= 20);
    }
}

/// A world where a commoner (no class, no talent) holds a bow, five arrows, and Marksman 80.
fn marksman() -> World {
    let mut w = world("#######\n#@.p..#\n#######\n");
    give(&mut w, "wt_bow");
    arrows(&mut w, 5);
    values(&mut w, &[("bows", 10), ("marksman", 80)]);
    w
}

#[test]
fn a_commoner_with_marksman_80_looses_a_volley() {
    let mut w = marksman();
    let outcome = use_(&mut w, "use:volley:3,1");
    assert!(outcome.took_turn, "{:#?}", said(&w));
    let id = w.content().weapon_ability_id("volley").expect("Volley");
    let WeaponDoes::Volley { shots } = w.content().weapon_ability(id).effect else {
        panic!("Volley looses a volley");
    };
    let loosed = strikes(&outcome, AttackKind::Ranged).len();
    assert_eq!(loosed, usize::from(shots), "{:#?}", said(&w));
}

#[test]
fn a_volley_spends_stamina() {
    let mut w = marksman();
    let id = w.content().weapon_ability_id("volley").expect("Volley");
    let cost = w.state.player().weapon_stamina(w.content(), id);
    use_(&mut w, "use:volley:3,1");
    assert_eq!(stamina(&w), 12 - cost, "{:#?}", said(&w));
}

#[test]
fn a_volley_takes_the_time_of_one_shot() {
    let mut w = marksman();
    let id = w.content().weapon_ability_id("volley").expect("Volley");
    let (launcher, _) = w.state.player().launcher(w.content()).expect("a bow");
    let base = w.shot_price(w.player_id(), launcher);
    let spent = spent(&mut w, "volley", Aimed::Cell(Pos::new(3, 1)));
    assert_eq!(
        spent,
        Spent::Turn(w.active_price(id, base)),
        "{:#?}",
        said(&w)
    );
}

#[test]
fn a_volley_stops_when_the_arrows_run_out() {
    let mut w = world("#######\n#@.p..#\n#######\n");
    give(&mut w, "wt_bow");
    arrows(&mut w, 1);
    values(&mut w, &[("bows", 10), ("marksman", 80)]);
    let outcome = use_(&mut w, "use:volley:3,1");
    assert!(outcome.took_turn, "{:#?}", said(&w));
    assert_eq!(strikes(&outcome, AttackKind::Ranged).len(), 1);
}

#[test]
fn shield_wall_costs_a_wait_and_walls() {
    let mut w = world("#####\n#@p.#\n#####\n");
    give(&mut w, "wt_knife");
    give(&mut w, "wt_shield");
    values(&mut w, &[("long_blades", 10), ("sword_and_board", 90)]);
    let player = w.player_id();
    let before = w.defence_of(player).bonus(Category::Shield);
    let attack = blow_price(&w);
    let wait = w.price_of(player, ActionKind::Wait);
    assert_eq!(
        spent(&mut w, "shield_wall", Aimed::Nothing),
        Spent::Turn(wait)
    );
    assert_eq!(stamina(&w), 12 - 5);
    let walled = w.content().status_id("walled").expect("walled");
    assert_eq!(
        w.state.player().effects.get(walled).map(|e| e.severity),
        Some(5)
    );
    assert_eq!(w.defence_of(player).bonus(Category::Shield), before + 3);
    assert_eq!(
        blow_price(&w),
        (attack * 125 + 99) / 100,
        "attacks a quarter slower"
    );
    // Without a shield it is not so held.
    let mut w = world("#####\n#@p.#\n#####\n");
    give(&mut w, "wt_knife");
    values(&mut w, &[("long_blades", 10), ("sword_and_board", 90)]);
    let outcome = use_(&mut w, "use:shield_wall");
    assert!(!outcome.took_turn);
    assert!(
        said(&w).iter().any(|m| m == "Your hands are not so held."),
        "{:#?}",
        said(&w)
    );
}

#[test]
fn whirl_and_staff_sweep_strike_all_around() {
    let map = "#####\n#ppp#\n#p@p#\n#ppp#\n#####\n";
    let mut w = world(map);
    give(&mut w, "wt_knife");
    give(&mut w, "wt_knife");
    values(&mut w, &[("long_blades", 10), ("twin_blades", 70)]);
    let base = blow_price(&w);
    let id = w.content().weapon_ability_id("whirl").unwrap();
    let mut events = Vec::new();
    let spent = w.use_weapon("whirl", Aimed::Nothing, &mut events);
    assert_eq!(spent, Spent::Turn(w.active_price(id, base)));
    assert_eq!(w.active_price(id, base), base * 3 / 2);
    let blows = (events.iter())
        .filter(|e| {
            matches!(
                e,
                Event::Attacked {
                    kind: AttackKind::Melee,
                    ..
                }
            )
        })
        .count();
    assert!(
        blows >= 8,
        "a blow at each of the eight, with what they bring: {blows}"
    );
    assert_eq!(stamina(&w), 12 - 6);
    // Staff sweep.
    let mut w = world(map);
    give(&mut w, "wt_staff");
    values(&mut w, &[("staves", 10), ("staff_fighter", 70)]);
    let outcome = use_(&mut w, "use:staff_sweep");
    assert!(strikes(&outcome, AttackKind::Melee).len() >= 8);
    assert_eq!(stamina(&w), 12 - 5);
    // Nobody beside: refused.
    let mut w = world("#####\n#.@.#\n#####\n");
    give(&mut w, "wt_staff");
    values(&mut w, &[("staves", 10), ("staff_fighter", 70)]);
    assert!(!use_(&mut w, "use:staff_sweep").took_turn);
    assert_eq!(stamina(&w), 12);
}

/// Rigs the player's next blow at actor `target` to `rolled`.
fn rig_at(w: &mut World, target: ActorId, rolled: Rolled) {
    let player = w.player_id();
    rig_blow(w, (player, target), rolled);
}

/// The player shield-rushes (a knife and a shield, Sword and Board 7), or hip-throws when `hip`
/// (bare hands in the river stance, River style 70), the post east of them on `map`, the blow
/// rigged to hit: where the post ends up, and whether it is Staggered.
fn rush(map: &str, hip: bool) -> (i32, bool) {
    let mut w = world(map);
    if hip {
        values(&mut w, &[("unarmed", 10), ("river_style", 70)]);
        let river = w
            .content()
            .stances()
            .find("river")
            .expect("the river stance");
        w.player_mut().stance = river;
    } else {
        give(&mut w, "wt_knife");
        give(&mut w, "wt_shield");
        values(&mut w, &[("long_blades", 10), ("sword_and_board", 70)]);
    }
    let post = at(&w, 2, 1);
    rig_at(&mut w, post, Rolled::Hit);
    let outcome = use_(
        &mut w,
        if hip {
            "use:hip_throw:E"
        } else {
            "use:shield_rush:E"
        },
    );
    assert!(strikes(&outcome, AttackKind::Melee)[0].is_some_and(|s| s.is_hit()));
    let staggered = w.content().status_id("staggered").expect("staggered");
    let post = &w.state.actors[&post];
    (post.pos.x, post.effects.has(staggered))
}

const OPEN: &str = "######\n#@p..#\n######\n";
const WALLED: &str = "####\n#@p#\n####\n";

#[test]
fn shield_rush_knocks_back_and_staggers() {
    assert_eq!(rush(OPEN, false), (3, true));
}

#[test]
fn hip_throw_knocks_back_and_staggers() {
    assert_eq!(rush(OPEN, true), (3, true));
}

#[test]
fn shield_rush_knocks_nothing_into_a_wall() {
    assert_eq!(rush(WALLED, false), (2, false));
}

#[test]
fn hip_throw_knocks_nothing_into_a_wall() {
    assert_eq!(rush(WALLED, true), (2, false));
}

/// Kicks the post east of the player, the kick rigged to hit: where the post ends up.
fn kick_post(w: &mut World) -> i32 {
    let post = at(w, 2, 1);
    rig_at(w, post, Rolled::Hit);
    let outcome = use_(w, "kick:E");
    assert!(strikes(&outcome, AttackKind::Melee)[0].is_some_and(|s| s.is_hit()));
    w.state.actors[&post].pos.x
}

fn breaker(map: &str) -> World {
    let mut w = world(map);
    w.player_takes("breaker", None);
    w
}

#[test]
fn breakers_kick_drives_a_foe_back_where_the_cell_is_free() {
    assert_eq!(kick_post(&mut breaker(OPEN)), 3);
}

#[test]
fn mighty_kick_alone_drives_nobody_back() {
    let mut plain = world(OPEN);
    plain.player_takes("mighty_kick", None);
    assert_eq!(kick_post(&mut plain), 2);
}

#[test]
fn breakers_kick_drives_nobody_back_where_the_cell_is_not_free() {
    // A wall, another creature, a trap, and ice behind it: the blow lands, the foe stays.
    assert_eq!(kick_post(&mut breaker(WALLED)), 2, "a wall");
    assert_eq!(
        kick_post(&mut breaker("#####\n#@pp#\n#####\n")),
        2,
        "another creature"
    );
    let mut trapped = breaker(OPEN);
    let content = trapped.content().clone();
    let kind = content.trap_id("pit").expect("a trap");
    let trap = crate::content::Trap::new(kind, content.trap(kind), false, None);
    (trapped.state.current_mut().traps).insert(Pos::new(3, 1), trap);
    assert_eq!(kick_post(&mut trapped), 2, "a trap");
    let mut iced = breaker(OPEN);
    let water = content.terrain_id("water").expect("water");
    iced.state
        .current_mut()
        .set_ice((&content, &mut iced.lights), Pos::new(3, 1), water, 200_000);
    assert_eq!(kick_post(&mut iced), 2, "ice");
}

#[test]
fn a_breakers_kick_that_misses_drives_nobody_back() {
    let mut w = breaker("######\n#@g..#\n######\n");
    let guard = at(&w, 2, 1);
    rig_at(&mut w, guard, Rolled::Miss);
    let outcome = use_(&mut w, "kick:E");
    assert!(strikes(&outcome, AttackKind::Melee)[0].is_some_and(|s| !s.is_hit()));
    assert_eq!(w.state.actors[&guard].pos.x, 2, "a miss drives nobody back");
}

#[test]
fn a_breakers_kick_that_kills_drives_nothing_back_and_says_nothing_of_it() {
    let mut w = breaker(OPEN);
    let post = at(&w, 2, 1);
    w.state.actors.get_mut(&post).expect("the post").hp = 1;
    rig_at(&mut w, post, Rolled::Hit);
    use_(&mut w, "kick:E");
    assert!(
        !w.state.actors.get(&post).is_some_and(|a| a.hp > 0),
        "killed"
    );
    assert!(!said(&w).iter().any(|m| m.contains("driven back")));
}

#[test]
fn false_lead_rolls_without_parry_and_shield_for_one_attack() {
    let mut w = world("#####\n#@g.#\n#####\n");
    let guard = at(&w, 2, 1);
    let mut target = w.target_of(guard);
    target.defence = Defence::from_bonuses([
        (Category::Shield, 20),
        (Category::Parry, 5),
        (Category::Armour, 3),
    ]);
    w.action.technique.ignores = crate::content::Categories::default()
        .with(Category::Parry)
        .with(Category::Shield);
    let player = w.player_id();
    let misled = w.take_false_lead(player, target.clone());
    assert_eq!(misled.defence.bonus(Category::Shield), 0);
    assert_eq!(misled.defence.bonus(Category::Parry), 0);
    assert_eq!(misled.defence.bonus(Category::Armour), 3);
    // Taken by that one attack.
    assert_eq!(w.take_false_lead(player, target.clone()), target);
}

/// The player (a knife, Duelist 7) beside the guard and its tower, which has noticed them,
/// takes `action` at it, the natural roll rigged to the one that misses its full Defence and
/// hits it without Parry and Shield: whether the blow hit.
fn against_the_tower(action: &str) -> bool {
    let mut w = world("#####\n#@g.#\n#####\n");
    crate::test_support::noticed(&mut w);
    give(&mut w, "wt_knife");
    values(&mut w, &[("long_blades", 10), ("duelist", 70)]);
    let (player, guard) = (w.player_id(), at(&w, 2, 1));
    let defence = w.target_of(guard).defence;
    let full = defence.total();
    let bare =
        full - defence.bonus(Category::Parry).max(0) - defence.bonus(Category::Shield).max(0);
    let to_hit = w.state.player().melee(w.content()).to_hit;
    let natural = (3..crate::combat::SURE_HIT)
        .find(|&n| crate::combat::hits(n, to_hit, bare) && !crate::combat::hits(n, to_hit, full))
        .expect("a roll the tower turns");
    let label = crate::test_support::blow_label(&w, player, guard);
    crate::test_support::rig(&mut w, &label, |r| {
        crate::combat::roll_natural(r) == natural
    });
    let outcome = use_(&mut w, action);
    (strikes(&outcome, AttackKind::Melee).first()).is_some_and(|s| s.is_some_and(|s| s.is_hit()))
}

#[test]
fn a_false_lead_lands_on_the_roll_the_guards_tower_turns() {
    assert!(!against_the_tower("move:E"), "a plain blow is turned");
    assert!(against_the_tower("use:false_lead:E"));
}

/// The player (a knife, long blades 9) uses Vital strike at the post at (2, 1) on `map`, the
/// blow rigged to hit: the world and what came of it.
fn vital_strike(map: &str) -> (World, Strike) {
    let mut w = world(map);
    give(&mut w, "wt_knife");
    values(&mut w, &[("long_blades", 90)]);
    let post = at(&w, 2, 1);
    rig_at(&mut w, post, Rolled::Hit);
    let outcome = use_(&mut w, "use:vital_strike:E");
    let strike = strikes(&outcome, AttackKind::Melee)[0].expect("rolled");
    (w, strike)
}

#[test]
fn vital_strike_on_a_thing_without_vitals_is_a_plain_blow() {
    let (_, strike) = vital_strike("#####\n#@b.#\n#####\n");
    assert_eq!(strike, Strike::Hit { critical: false });
}

#[test]
fn vital_strike_on_a_thing_without_vitals_says_so() {
    let (w, _) = vital_strike("#####\n#@b.#\n#####\n");
    assert!(
        said(&w).iter().any(|l| l.contains("It has no vital spot.")),
        "{:?}",
        said(&w)
    );
}

#[test]
fn a_vital_strike_that_hits_is_a_critical() {
    let (_, strike) = vital_strike("#####\n#@p.#\n#####\n");
    assert_eq!(strike, Strike::Hit { critical: true });
}

#[test]
fn a_technique_changes_the_plain_blow_it_is_struck_as() {
    use crate::world::combat::weapon_active::{ALL_PROTECTION, technique_profile};
    let mut plain = Profile::bare(&Attack::unarmed(None));
    (plain.damage, plain.to_hit) = (Dice::of(2, 6).into(), 5);
    let swung = Profile {
        damage: Dice::of(4, 6).into(),
        to_hit: 3,
        ..plain.clone()
    };
    let sure = Profile {
        sure_critical: true,
        ..plain.clone()
    };
    let sundered = Profile {
        penetration: ALL_PROTECTION,
        ..plain.clone()
    };
    for (effect, struck) in [
        (WeaponDoes::DoubleDice { to_hit: -2 }, swung),
        (WeaponDoes::SureCritical, sure),
        (WeaponDoes::IgnoreProtection, sundered),
        (WeaponDoes::ReachBlow { reach: 2 }, plain.clone()),
    ] {
        assert_eq!(
            technique_profile(effect, plain.clone()),
            struck,
            "{effect:?}"
        );
    }
}

/// Struck as [`a_technique_changes_the_plain_blow_it_is_struck_as`] says: rigged alike, the
/// greatsword's 20d2 are the plain blow's, and twenty dice more come on top.
#[test]
fn a_mighty_swing_does_the_technique_s_harm() {
    let lost = |action: &str| {
        let mut w = world("#####\n#@p.#\n#####\n");
        give(&mut w, "wt_greatsword");
        values(&mut w, &[("great_blades", 10), ("great_weapon", 70)]);
        let post = at(&w, 2, 1);
        rig_at(&mut w, post, Rolled::Hit);
        let outcome = use_(&mut w, action);
        assert_eq!(
            strikes(&outcome, AttackKind::Melee).first(),
            Some(&Some(Strike::Hit { critical: false }))
        );
        lost_hp(&w, post)
    };
    let (plain, mighty) = (lost("move:E"), lost("use:mighty_swing:E"));
    assert!(mighty >= plain + 20, "{mighty} {plain}");
}

#[test]
fn a_short_pool_and_the_wrong_grip_grey_the_row_and_refuse() {
    let mut w = world("######\n#@.p.#\n######\n");
    give(&mut w, "wt_spear");
    values(&mut w, &[("spears", 90)]);
    let content = w.content().clone();
    let lunge = content.weapon_ability_id("lunge").unwrap();
    let row = |w: &World| {
        (w.perception().abilities().into_iter())
            .find(|a| matches!(a.ability, Ability::Weapon(_, id) if id == lunge))
            .expect("the lunge's row")
    };
    assert_eq!(row(&w).unavailable, None);
    let stamina_id = content.resource_id(STAMINA).unwrap();
    w.player_mut()
        .rare_held_mut()
        .and_then(|r| r.resources.get_mut(stamina_id))
        .unwrap()
        .value = 2;
    assert_eq!(row(&w).unavailable, Some(Unavailable::Short(stamina_id)));
    assert_eq!(
        crate::test_support::english_of(&content, &Unavailable::Short(stamina_id).reason(&content)),
        "you are short of breath"
    );
    let outcome = use_(&mut w, "use:lunge:E");
    assert!(!outcome.took_turn);
    assert_eq!(stamina(&w), 2, "a refused use costs nothing");
    // The reason nested in the refusal, a line of data, capitalized where it begins it.
    assert_eq!(
        crate::test_support::last_text(&w),
        "You are short of breath."
    );
    // A knife is no spear: not so held.
    let mut w = world("######\n#@.p.#\n######\n");
    give(&mut w, "wt_knife");
    values(&mut w, &[("spears", 90), ("long_blades", 10)]);
    assert_eq!(row(&w).unavailable, Some(Unavailable::NotSoHeld));
    assert!(!use_(&mut w, "use:lunge:E").took_turn);
    assert_eq!(
        crate::test_support::last_text(&w),
        "Your hands are not so held."
    );
    // Its row asks for a direction and acts with it.
    let ability = row(&w).ability;
    assert_eq!(
        ability.action(&content, Some(Dir::E)),
        Some(Action::Act("lunge".into(), Dir::E))
    );
}

#[test]
fn practised_technique_cuts_the_time() {
    let mut w = world("######\n#@.p.#\n######\n");
    give(&mut w, "wt_spear");
    values(&mut w, &[("spears", 90)]);
    let lunge = w.content().weapon_ability_id("lunge").unwrap();
    let base = blow_price(&w);
    w.player_takes("practised_technique", None);
    assert_eq!(w.active_price(lunge, base), base * 3 / 4);
}

#[test]
fn armour_breaker_takes_two_off_sunder() {
    let mut w = world("######\n#@.p.#\n######\n");
    let sunder = w.content().weapon_ability_id("sunder").unwrap();
    let before = w.state.player().weapon_stamina(w.content(), sunder);
    w.player_takes("armour_breaker", None);
    assert_eq!(
        w.state.player().weapon_stamina(w.content(), sunder),
        before - 2
    );
}

#[test]
fn every_active_parses_and_round_trips() {
    for text in [
        "use:lunge:E",
        "use:lunge:ne",
        "use:shield_wall",
        "use:piercing_shot:12,5",
    ] {
        let action: Action = text.parse().expect(text);
        let back: Action = action.to_string().parse().expect("again");
        assert_eq!(action, back, "{text}");
    }
    assert_eq!(
        "use:lunge:ne".parse::<Action>(),
        Ok(Action::Act("lunge".into(), Dir::NE))
    );
    // A lower-case letter is a stack, as for Identify.
    assert_eq!(
        "use:identify:e".parse::<Action>(),
        Ok(Action::CastOn("identify".into(), 4))
    );
}
