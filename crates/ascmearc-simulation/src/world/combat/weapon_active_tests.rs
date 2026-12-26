//! Active weapon abilities in the world (the combat progression design §4.5, §4.6, §6):
//! each of the twelve on a hand-made fight, their costs (stamina spent after the refusals, time
//! at the energy percent), the rows greyed short of stamina or not so held, Practised technique
//! and Armour-breaker, and the pool granted with the first active a rank teaches.

use super::weapon_active::Aimed;
use crate::ability::{Ability, Unavailable};
use crate::action::AttackKind;
use crate::combat::{Attack, Category, Defence, Profile, Strike};
use crate::content::{STAMINA, WeaponAbilityId, WeaponDoes};
use crate::dice::Dice;
use crate::object::Stack;
use crate::test_support::{
    Rolled, actor_at, blow_label, english_of, held, hp_lost, last, last_text, noticed, object, rig,
    rig_blow, said, scene, weapon_values, wear,
};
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

/// The player holds `id` in a free slot it fits.
fn give(w: &mut World, id: &str) {
    let (player, stack) = (w.player_id(), Stack::one(object(w, id)));
    wear(w, player, stack);
}

/// The player carries `count` arrows, readied.
fn arrows(w: &mut World, count: u32) {
    let (player, stack) = (w.player_id(), Stack::new(object(w, "arrow"), count));
    wear(w, player, stack);
}

/// The player's values are exactly `values`.
fn values(w: &mut World, values: &[(&str, u16)]) {
    let player = w.player_id();
    weapon_values(w, player, values);
}

fn stamina(w: &World) -> u16 {
    held(w, STAMINA).unwrap_or(0)
}

/// The stamina of a full pool ([`refill`]) once the player has paid for ability `id`.
fn paid(w: &World, id: &str) -> u16 {
    12 - w.state.player().weapon_stamina(w.content(), ability(w, id))
}

fn ability(w: &World, id: &str) -> WeaponAbilityId {
    w.content().weapon_ability_id(id).expect(id)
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

/// The player with the spear and the rank for a lunge, on `map`.
fn lancer(map: &str) -> World {
    let mut w = world(map);
    give(&mut w, "wt_spear");
    values(&mut w, &[("spears", 90)]);
    w
}

#[test]
fn lunge_reaches_over_an_empty_pace_for_its_time_and_stamina() {
    let mut w = lancer("######\n#@.p.#\n######\n");
    let post = actor_at(&w, 3, 1);
    rig_at(&mut w, post, Rolled::Hit);
    let price = w.active_price(w.state.player, ability(&w, "lunge"), blow_price(&w));
    let lunge = spent(&mut w, "lunge", Aimed::Dir(Dir::E));
    assert_eq!(lunge, Spent::Turn(price));
    assert_eq!(stamina(&w), paid(&w, "lunge"));
    assert!(hp_lost(&w, post) > 0, "{:#?}", said(&w));
}

#[test]
fn lunge_is_refused_free_over_a_door_or_a_friend_and_with_nobody_in_reach() {
    for map in [
        "######\n#@+p.#\n######\n",
        "######\n#@fp.#\n######\n",
        "######\n#@..p#\n######\n",
    ] {
        let mut w = lancer(map);
        let before = stamina(&w);
        let outcome = use_(&mut w, "use:lunge:E");
        assert!(!outcome.took_turn, "{map}: {:#?}", said(&w));
        assert_eq!(stamina(&w), before, "{map}");
    }
}

#[test]
fn lunge_strikes_a_foe_right_beside_as_any_blow() {
    let mut w = lancer("######\n#@p..#\n######\n");
    let outcome = use_(&mut w, "use:lunge:E");
    assert_eq!(strikes(&outcome, AttackKind::Melee).len(), 1);
}

#[test]
fn piercing_shot_flies_on_to_the_next_after_a_hit() {
    let mut w = world("#########\n#@.p.p..#\n#########\n");
    give(&mut w, "wt_bow");
    arrows(&mut w, 5);
    values(&mut w, &[("bows", 90)]);
    let first = actor_at(&w, 3, 1);
    rig_at(&mut w, first, Rolled::Hit);
    let outcome = use_(&mut w, "use:piercing_shot:3,1");
    assert_eq!(stamina(&w), paid(&w, "piercing_shot"));
    let shots = strikes(&outcome, AttackKind::Ranged);
    assert_eq!(shots.len(), 2, "on to the second: {:#?}", said(&w));
}

#[test]
fn sunder_and_gap_shot_are_not_soaked() {
    // The axe and the bow do 20 a hit or more; the plates soak some, but not of these.
    let lost = |map: &str, held: &str, ranks: &[(&str, u16)], action: &str| {
        let mut w = world(map);
        give(&mut w, held);
        if held == "wt_bow" {
            arrows(&mut w, 5);
        }
        values(&mut w, ranks);
        let x = if held == "wt_bow" { 3 } else { 2 };
        let plate = actor_at(&w, x, 1);
        rig_at(&mut w, plate, Rolled::Hit);
        use_(&mut w, action);
        (hp_lost(&w, plate), stamina(&w))
    };
    let (beside, afar) = ("#####\n#@P.#\n#####\n", "#######\n#@.P..#\n#######\n");
    let paid = |id| paid(&world(beside), id);
    for (map, held, ranks, id, plain, special) in [
        (
            beside,
            "wt_axe",
            &[("axes", 90)][..],
            "sunder",
            "move:E",
            "use:sunder:E",
        ),
        (
            afar,
            "wt_bow",
            &[("bows", 10), ("marksman", 70)],
            "gap_shot",
            "fire:3,1",
            "use:gap_shot:3,1",
        ),
    ] {
        let soaked = lost(map, held, ranks, plain).0;
        let (harm, left) = lost(map, held, ranks, special);
        assert!(harm >= 20, "{special}: {harm}");
        assert!(soaked < harm, "{plain} is soaked: {soaked}");
        assert_eq!(left, paid(id), "{special}");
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
        Spent::Turn(w.active_price(w.state.player, id, base)),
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
    let wall = spent(&mut w, "shield_wall", Aimed::Nothing);
    assert_eq!(wall, Spent::Turn(wait));
    assert_eq!(stamina(&w), paid(&w, "shield_wall"));
    let WeaponDoes::Buff { status, severity } = w
        .content()
        .weapon_ability(ability(&w, "shield_wall"))
        .effect
    else {
        panic!("Shield wall gives a status");
    };
    let held = w.state.player().effects.get(status).map(|e| e.severity);
    assert_eq!(held, Some(severity));
    assert!(w.defence_of(player).bonus(Category::Shield) > before);
    assert!(blow_price(&w) > attack, "attacks slower");
}

#[test]
fn without_a_shield_no_shield_wall() {
    let mut w = world("#####\n#@p.#\n#####\n");
    give(&mut w, "wt_knife");
    values(&mut w, &[("long_blades", 10), ("sword_and_board", 90)]);
    assert!(!use_(&mut w, "use:shield_wall").took_turn);
    assert_eq!(last(&w), "Your hands are not so held.");
}

/// The player (a knife in each hand, or the staff) with the rank for Whirl and Staff sweep.
fn whirler(map: &str, held: &[&str]) -> World {
    let mut w = world(map);
    for object in held {
        give(&mut w, object);
    }
    let blades = [("long_blades", 10), ("twin_blades", 70)];
    values(
        &mut w,
        &[&blades[..], &[("staves", 10), ("staff_fighter", 70)]].concat(),
    );
    w
}

#[test]
fn whirl_and_staff_sweep_strike_all_around() {
    let map = "#####\n#ppp#\n#p@p#\n#ppp#\n#####\n";
    for (id, held) in [
        ("whirl", &["wt_knife", "wt_knife"][..]),
        ("staff_sweep", &["wt_staff"]),
    ] {
        let mut w = whirler(map, held);
        let active = w.content().weapon_ability(ability(&w, id)).active;
        let percent = i64::from(active.expect("an active").percent);
        assert!(percent > 100, "{id}");
        let price = blow_price(&w) * percent / 100;
        let (player, mut events) = (w.player_id(), Vec::new());
        let spent = w.use_weapon(id, Aimed::Nothing, &mut events);
        assert_eq!(spent, Spent::Turn(price), "{id}");
        assert_eq!(stamina(&w), paid(&w, id), "{id}");
        // One at each of the eight, whatever more a blow may bring.
        let struck: std::collections::BTreeSet<ActorId> = (events.iter())
            .filter_map(|e| match e {
                Event::Attacked { target, .. } if *target != player => Some(*target),
                _ => None,
            })
            .collect();
        assert_eq!(struck.len(), 8, "{id}");
    }
}

#[test]
fn a_sweep_at_nobody_is_refused_free() {
    let mut w = whirler("#####\n#.@.#\n#####\n", &["wt_staff"]);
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
    let post = actor_at(&w, 2, 1);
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
    let post = actor_at(w, 2, 1);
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
    let guard = actor_at(&w, 2, 1);
    rig_at(&mut w, guard, Rolled::Miss);
    let outcome = use_(&mut w, "kick:E");
    assert!(strikes(&outcome, AttackKind::Melee)[0].is_some_and(|s| !s.is_hit()));
    assert_eq!(w.state.actors[&guard].pos.x, 2, "a miss drives nobody back");
}

#[test]
fn a_breakers_kick_that_kills_drives_nothing_back_and_says_nothing_of_it() {
    let mut w = breaker(OPEN);
    let post = actor_at(&w, 2, 1);
    w.state.actors.get_mut(&post).expect("the post").hp = 1;
    rig_at(&mut w, post, Rolled::Hit);
    use_(&mut w, "kick:E");
    assert!(
        !w.state.actors.get(&post).is_some_and(|a| a.hp > 0),
        "killed"
    );
    assert!(!said(&w).iter().any(|m| m.contains("driven back")));
}

/// The player (a knife, Duelist 7) beside the guard and its tower, which has noticed them,
/// takes `action` at it, the natural roll rigged to the one that misses its full Defence and
/// hits it without Parry and Shield: whether the blow hit.
fn against_the_tower(action: &str) -> bool {
    let mut w = world("#####\n#@g.#\n#####\n");
    noticed(&mut w);
    give(&mut w, "wt_knife");
    values(&mut w, &[("long_blades", 10), ("duelist", 70)]);
    let (player, guard) = (w.player_id(), actor_at(&w, 2, 1));
    let defence = w.target_of(guard).defence;
    let full = defence.total();
    let bare =
        full - defence.bonus(Category::Parry).max(0) - defence.bonus(Category::Shield).max(0);
    let to_hit = w.state.player().melee(w.content()).to_hit;
    let natural = (3..crate::combat::SURE_HIT)
        .find(|&n| crate::combat::hits(n, to_hit, bare) && !crate::combat::hits(n, to_hit, full))
        .expect("a roll the tower turns");
    let label = blow_label(&w, player, guard);
    rig(&mut w, &label, |r| {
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

#[test]
fn a_false_lead_is_spent_by_one_attack() {
    let mut w = world("#####\n#@g.#\n#####\n");
    let (player, guard) = (w.player_id(), actor_at(&w, 2, 1));
    let mut target = w.target_of(guard);
    target.defence = Defence::from_bonuses([
        (Category::Shield, 20),
        (Category::Parry, 5),
        (Category::Armour, 3),
    ]);
    w.action.technique.by = Some(player);
    w.action.technique.ignores = (crate::content::Categories::default())
        .with(Category::Parry)
        .with(Category::Shield);
    let misled = w.take_false_lead(player, target.clone());
    let armour = Defence::from_bonuses([(Category::Armour, 3)]);
    assert_eq!(misled.defence.total(), armour.total(), "the armour stays");
    assert_eq!(w.take_false_lead(player, target.clone()), target);
}

/// The player (a knife, long blades 9) uses Vital strike at the post at (2, 1) on `map`, the
/// blow rigged to hit: the world and what came of it.
fn vital_strike(map: &str) -> (World, Strike) {
    let mut w = world(map);
    give(&mut w, "wt_knife");
    values(&mut w, &[("long_blades", 90)]);
    let post = actor_at(&w, 2, 1);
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
        let post = actor_at(&w, 2, 1);
        rig_at(&mut w, post, Rolled::Hit);
        let outcome = use_(&mut w, action);
        assert_eq!(
            strikes(&outcome, AttackKind::Melee).first(),
            Some(&Some(Strike::Hit { critical: false }))
        );
        hp_lost(&w, post)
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
        english_of(&content, &Unavailable::Short(stamina_id).reason(&content)),
        "you are short of breath"
    );
    let outcome = use_(&mut w, "use:lunge:E");
    assert!(!outcome.took_turn);
    assert_eq!(stamina(&w), 2, "a refused use costs nothing");
    // The reason nested in the refusal, a line of data, capitalized where it begins it.
    assert_eq!(last_text(&w), "You are short of breath.");
    // A knife is no spear: not so held.
    let mut w = world("######\n#@.p.#\n######\n");
    give(&mut w, "wt_knife");
    values(&mut w, &[("spears", 90), ("long_blades", 10)]);
    assert_eq!(row(&w).unavailable, Some(Unavailable::NotSoHeld));
    assert!(!use_(&mut w, "use:lunge:E").took_turn);
    assert_eq!(last_text(&w), "Your hands are not so held.");
    // Its row asks for a direction and acts with it.
    let ability = row(&w).ability;
    assert_eq!(
        ability.action(&content, Some(Dir::E)),
        Some(Action::Act("lunge".into(), Dir::E))
    );
}

#[test]
fn practised_technique_cuts_the_time() {
    let mut w = lancer("######\n#@.p.#\n######\n");
    let (lunge, base) = (ability(&w, "lunge"), blow_price(&w));
    let before = w.active_price(w.state.player, lunge, base);
    w.player_takes("practised_technique", None);
    let mods = w.state.player().talent_mods(w.content());
    let cut = i64::from(mods.offence.weapon_energy_percent);
    assert!(cut < 0);
    assert_eq!(
        w.active_price(w.state.player, lunge, base),
        before * (100 + cut) / 100
    );
}

#[test]
fn armour_breaker_eases_sunder_and_gap_shot_alone() {
    let mut w = world("######\n#@.p.#\n######\n");
    let costs = |w: &World| ["sunder", "gap_shot", "lunge"].map(|id| paid(w, id));
    let before = costs(&w);
    w.player_takes("armour_breaker", None);
    let after = costs(&w);
    assert!(after[0] > before[0] && after[1] > before[1], "more is left");
    assert_eq!(after[2], before[2]);
}
