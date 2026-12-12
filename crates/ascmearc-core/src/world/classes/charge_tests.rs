//! The warrior's Charge in the world (#1466, `world/classes/charge.rs`): the rush ends beside the
//! target with a blow, it moves at least a cell, it costs a point and 1, 2, 3, ... for the cells
//! (#2108), it
//! provokes no free blows, its refusals take no time and spend nothing, and a warrior holds
//! stamina from level 1; Whirling charge strikes the hostiles beside the way, and Battle rhythm
//! (parked, given here by hand) gives stamina back for melee hits and kills (#1467); each cell is entered as a step enters
//! it (#1615).

use crate::action::AttackKind;
use crate::content::{ContentFiles, STAMINA};
use crate::test_support::said;
use crate::world::*;

const CREATURES: &str = r##"
[[creature]]
id = "ch_post"
name = "post"
glyph = "p"
fg = "#806040"
weight = 60000
faction = "vermin"
speed = 100
base_hp = 1000

[[creature]]
id = "ch_ear"
name = "ear"
glyph = "e"
fg = "#806040"
weight = 60000
faction = "vermin"
speed = 100
base_hp = 1000
ears = 5

[[creature]]
id = "ch_friend"
name = "friend"
glyph = "f"
fg = "#806040"
weight = 60000
faction = "peaceful"
speed = 100
base_hp = 1000
"##;

fn level(map: &str) -> String {
    format!(
        r##"name = "Yard"
ambient = [255, 255, 255, 0]
map = '''
{map}'''
[legend]
"@" = {{ terrain = "floor", spawn = "player" }}
"p" = {{ terrain = "floor", creature = "ch_post" }}
"f" = {{ terrain = "floor", creature = "ch_friend" }}
"e" = {{ terrain = "floor", creature = "ch_ear" }}
"+" = {{ terrain = "door_closed" }}
"##
    )
}

/// A world on `map` where nobody but the player acts, the player has Charge and 40 stamina.
fn world(map: &str) -> World {
    world_with(map, "")
}

/// [`world`] with `more` after the level file's legend (`[[shop]]`, `[[pile]]` tables).
fn world_with(map: &str, more: &str) -> World {
    let mut files = ContentFiles::builtin();
    files.insert("data/creatures/zz_ch_test.toml", CREATURES);
    files.insert("levels/ch_yard.toml", &format!("{}{more}", level(map)));
    files.insert(
        "scenarios/ch_yard.toml",
        "name = \"Yard\"\nstart_level = \"ch_yard\"\nhp = 1000\nstats = { toughness = 14 }\n",
    );
    let content = Arc::new(Content::load(&files).expect("test content is valid"));
    let mut w = World::new(content, "ch_yard", None).expect("world");
    let player = w.player_id();
    for actor in w.state.actors.values_mut() {
        if actor.id != player {
            actor.energy = -1_000_000_000;
        }
    }
    w.player_mut().rare_mut().talents.take("charge", None);
    let stamina = w.content().resource_id(STAMINA).expect("stamina");
    w.grant_resource(player, stamina);
    set_stamina(&mut w, 40);
    w
}

fn set_stamina(w: &mut World, value: u16) {
    let id = w.content().resource_id(STAMINA).expect("stamina");
    (w.player_mut()
        .rare_held_mut()
        .and_then(|r| r.resources.get_mut(id))
        .expect("the pool"))
    .value = value;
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

fn at(w: &World, x: i32, y: i32) -> ActorId {
    let level = &w.state.current().record.id;
    w.state.actor_at(level, Pos::new(x, y)).expect("someone").id
}

fn use_(w: &mut World, text: &str) -> Outcome {
    w.apply(&text.parse::<Action>().expect("action text"))
}

fn blows_by(outcome: &Outcome, by: ActorId) -> usize {
    (outcome.events.iter())
        .filter(|e| {
            matches!(e, Event::Attacked { attacker, kind: AttackKind::Melee, .. } if *attacker == by)
        })
        .count()
}

#[test]
fn a_charge_ends_beside_the_target_with_a_blow_for_a_point_and_1_2_3_for_the_cells() {
    let mut w = world("##########\n#@.....p.#\n##########\n");
    let player = w.player_id();
    let post = at(&w, 7, 1);
    let outcome = use_(&mut w, "use:charge:7,1");
    assert!(outcome.took_turn, "{:#?}", said(&w));
    assert_eq!(w.state.player().pos, Pos::new(6, 1), "beside the post");
    assert!(blows_by(&outcome, player) >= 1, "{:#?}", said(&w));
    let target_struck = (outcome.events.iter())
        .any(|e| matches!(e, Event::Attacked { target, .. } if *target == post));
    assert!(target_struck);
    // Five steps' time, the blow free.
    let mut w = world("##########\n#@.....p.#\n##########\n");
    let floor = w.state.current().terrain[Pos::new(2, 1)];
    let step = w.step_price(player, &w.content().terrain(floor).clone(), false);
    let mut events = Vec::new();
    let spent = w.use_class_at(
        crate::content::ClassActive::Charge,
        Pos::new(7, 1),
        &mut events,
    );
    assert_eq!(spent, Spent::Turn(5 * step));
    assert_eq!(
        stamina(&w),
        40 - (1 + 1 + 2 + 3 + 4 + 5),
        "1, and 1, 2, 3, 4, 5 for the 5 cells"
    );
    assert_eq!(super::charge::charge_price(1, 1, 5), 16);
    assert_eq!(super::charge::charge_price(1, 1, 1), 2);
    assert_eq!(super::charge::charge_price(1, 2, 3), 13);
}

#[test]
fn a_charge_moves_at_least_a_cell_and_its_refusals_take_no_time() {
    for (map, target) in [
        // Beside it already: no cell to gain.
        ("#####\n#@p.#\n#####\n", "use:charge:2,1"),
        // A wall, a closed door, a friend in the way.
        ("#######\n#@.#.p#\n#######\n", "use:charge:5,1"),
        ("#######\n#@.+.p#\n#######\n", "use:charge:5,1"),
        ("#######\n#@.f.p#\n#######\n", "use:charge:5,1"),
        // Nobody there; a friend there.
        ("#######\n#@....#\n#######\n", "use:charge:5,1"),
        ("#######\n#@...f#\n#######\n", "use:charge:5,1"),
    ] {
        let mut w = world(map);
        // At the pool's maximum, which the turn holds it to.
        set_stamina(&mut w, 12);
        let before = (stamina(&w), w.state.player().pos, w.state.turn);
        let outcome = use_(&mut w, target);
        assert!(!outcome.took_turn, "{map}: {:#?}", said(&w));
        let after = (stamina(&w), w.state.player().pos, w.state.turn);
        assert_eq!(after, before, "{map}");
    }
    // Short of the distance's stamina (four cells: 1 + 1 + 2 + 3 + 4): refused, nothing spent.
    let mut w = world("##########\n#@....p..#\n##########\n");
    set_stamina(&mut w, 10);
    let outcome = use_(&mut w, "use:charge:6,1");
    assert!(!outcome.took_turn, "{:#?}", said(&w));
    assert_eq!(stamina(&w), 10);
    assert_eq!(w.state.player().pos, Pos::new(1, 1));
    // Exactly enough: it goes.
    set_stamina(&mut w, 11);
    let mut events = Vec::new();
    let spent = w.use_class_at(
        crate::content::ClassActive::Charge,
        Pos::new(6, 1),
        &mut events,
    );
    assert!(matches!(spent, Spent::Turn(_)));
    assert_eq!(stamina(&w), 0);
}

#[test]
fn a_charge_out_of_a_shop_owing_is_refused() {
    // A shop of four cells, its door open at (3, 2), a dagger at the player's feet (#1488).
    let map = "##########\n#.@#.....#\n#..'...p.#\n##########\n";
    let shop = "\"'\" = { terrain = \"door_open\" }\n[[pile]]\nat = [2, 1]\nobjects = [\"dagger\"]\n\
                [[shop]]\nkind = \"weaponsmith\"\nkeeper = \"Orvald\"\narea = [1, 1, 2, 2]\n\
                post = [1, 1]\n";
    let mut w = world_with(map, shop);
    assert_eq!(w.state.current().shops[0].exits, [Pos::new(3, 2)]);
    use_(&mut w, "pickup");
    use_(&mut w, "move:S");
    assert!(!w.state.current().shops[0].unpaid.is_empty(), "owing");
    let before = (stamina(&w), w.state.player().pos, w.state.turn);
    let outcome = use_(&mut w, "use:charge:7,2");
    assert!(!outcome.took_turn, "{:#?}", said(&w));
    assert_eq!((stamina(&w), w.state.player().pos, w.state.turn), before);
    assert!(
        said(&w)
            .iter()
            .any(|m| m == "Orvald steps into your way: you haven't paid.")
    );
    assert!(!w.state.current().shops[0].unpaid.is_empty(), "no theft");
}

#[test]
fn a_charge_provokes_no_free_blows() {
    // An opportunist beside the player, another passed on the way.
    let map = "##########\n#p.......#\n#@......p#\n#...p....#\n##########\n";
    let mut w = world(map);
    let behind = at(&w, 1, 1);
    let passed = at(&w, 4, 3);
    for id in [behind, passed] {
        (w.state.actors.get_mut(&id).unwrap().rare_mut().free_blows).opportunist = true;
        (w.state.actors.get_mut(&id).unwrap().rare_mut().free_blows).gatekeeper = true;
    }
    let outcome = use_(&mut w, "use:charge:8,2");
    assert!(outcome.took_turn, "{:#?}", said(&w));
    assert_eq!(w.state.player().pos, Pos::new(7, 2));
    assert_eq!(blows_by(&outcome, behind), 0);
    assert_eq!(blows_by(&outcome, passed), 0);
    // A plain step away from the same opportunist is struck at.
    let mut w = world(map);
    let behind = at(&w, 1, 1);
    (w.state
        .actors
        .get_mut(&behind)
        .unwrap()
        .rare_mut()
        .free_blows)
        .opportunist = true;
    let outcome = w.apply(&Action::Move(Dir::SE));
    assert_eq!(blows_by(&outcome, behind), 1, "{:#?}", said(&w));
}

#[test]
fn a_warrior_holds_stamina_from_level_1_and_charge_is_in_their_menu() {
    let w = super::class_active_tests::world("warrior");
    let content = w.content().clone();
    let id = content.resource_id(STAMINA).expect("stamina");
    assert!(
        w.state.player().rare().resources.get(id).is_some(),
        "the pool"
    );
    assert!(w.state.player().rare().talents.holds("charge", None));
    let ability = crate::ability::Ability::Class(crate::content::ClassActive::Charge);
    assert!(ability.had_by(w.state.player(), &content));
    assert_eq!(ability.aim(&content), crate::ability::Aim::Cell);
}

fn blows_at(outcome: &Outcome, by: ActorId, at: ActorId) -> usize {
    (outcome.events.iter())
        .filter(|e| {
            matches!(e, Event::Attacked { attacker, target, .. } if *attacker == by && *target == at)
        })
        .count()
}

/// Hostile posts above and below the way, a friend beside it, the target at its end.
const WHIRL: &str = "##########\n#..p.p...#\n#@......p#\n#...f.p..#\n##########\n";

#[test]
fn whirling_charge_strikes_each_hostile_beside_the_way_once_and_the_target_once() {
    let mut w = world(WHIRL);
    let player = w.player_id();
    w.player_mut()
        .rare_mut()
        .talents
        .take("whirling_charge", None);
    let passed = [at(&w, 3, 1), at(&w, 5, 1), at(&w, 6, 3)];
    let (friend, target) = (at(&w, 4, 3), at(&w, 8, 2));
    let outcome = use_(&mut w, "use:charge:8,2");
    assert!(outcome.took_turn, "{:#?}", said(&w));
    assert_eq!(w.state.player().pos, Pos::new(7, 2));
    for post in passed {
        assert_eq!(blows_at(&outcome, player, post), 1, "{:#?}", said(&w));
    }
    assert_eq!(blows_at(&outcome, player, friend), 0, "never a friend");
    assert_eq!(
        blows_at(&outcome, player, target),
        1,
        "the charge's own blow only"
    );
    // The blows come in the order the cells are passed, the target's last.
    let order: Vec<ActorId> = (outcome.events.iter())
        .filter_map(|e| match e {
            Event::Attacked {
                attacker, target, ..
            } if *attacker == player => Some(*target),
            _ => None,
        })
        .collect();
    assert_eq!(order, [passed[0], passed[1], passed[2], target]);
    // Without the talent nobody beside the way is struck; free blows, the charge costs the
    // same stamina and time with them.
    let mut plain = world(WHIRL);
    let without = use_(&mut plain, "use:charge:8,2");
    assert_eq!(blows_by(&without, player), 1, "{:#?}", said(&plain));
    assert_eq!(stamina(&w), stamina(&plain));
    assert_eq!(w.state.turn, plain.state.turn);
}

#[test]
fn a_foe_felled_on_the_way_does_not_stop_the_charge() {
    let mut w = world("##########\n#..p.....#\n#@......p#\n#........#\n##########\n");
    w.player_mut()
        .rare_mut()
        .talents
        .take("whirling_charge", None);
    let passed = at(&w, 3, 1);
    w.state.actors.get_mut(&passed).expect("the post").hp = 1;
    let outcome = use_(&mut w, "use:charge:8,2");
    assert!(outcome.took_turn, "{:#?}", said(&w));
    assert!(!w.state.actors.contains_key(&passed), "{:#?}", said(&w));
    assert_eq!(w.state.player().pos, Pos::new(7, 2), "on to the end");
}

/// Twin worlds, without and with Battle rhythm, the player out of breath beside a post of `hp`
/// hit points; each strikes it once.
fn rhythm_twins(hp: i32) -> [(World, Outcome); 2] {
    [false, true].map(|rhythm| {
        let mut w = world("######\n#@p..#\n######\n");
        if rhythm {
            w.player_mut()
                .rare_mut()
                .talents
                .take("battle_rhythm", None);
        }
        set_stamina(&mut w, 0);
        let post = at(&w, 2, 1);
        w.state.actors.get_mut(&post).expect("the post").hp = hp;
        let outcome = w.apply(&Action::Move(Dir::E));
        (w, outcome)
    })
}

fn hit(outcome: &Outcome) -> bool {
    (outcome.events.iter()).any(|e| {
        matches!(
            e,
            Event::Attacked {
                strike: Some(crate::combat::Strike::Hit { .. }),
                ..
            }
        )
    })
}

#[test]
fn battle_rhythm_gives_a_point_a_melee_hit_and_two_a_kill() {
    let [(plain, out), (rhythm, _)] = rhythm_twins(1000);
    assert!(hit(&out), "the fixture's first blow hits");
    assert_eq!(stamina(&rhythm), stamina(&plain) + 1, "{:#?}", said(&plain));
    let [(plain, out), (rhythm, _)] = rhythm_twins(1);
    assert!(hit(&out));
    assert_eq!(
        stamina(&rhythm),
        stamina(&plain) + 2,
        "a killing blow: two in all"
    );
    // Never past the pool's maximum.
    let mut w = world("######\n#@p..#\n######\n");
    let player = w.player_id();
    w.player_mut()
        .rare_mut()
        .talents
        .take("battle_rhythm", None);
    let id = w.content().resource_id(STAMINA).expect("stamina");
    let max = (w.state.player()).resource_max(w.content(), id, 1);
    set_stamina(&mut w, max - 1);
    w.gain_resource(player, crate::content::Build::MeleeKill);
    assert_eq!(stamina(&w), max);
    // A hit of another kind builds nothing.
    set_stamina(&mut w, 0);
    w.gain_resource(player, crate::content::Build::Hit);
    assert_eq!(stamina(&w), 0);
    w.gain_resource(player, crate::content::Build::MeleeHit);
    assert_eq!(stamina(&w), 1);
}

#[test]
fn a_warrior_takes_whirling_charge_at_50() {
    use super::class_active_tests::reach;
    let mut w = super::class_active_tests::world("warrior");
    reach(&mut w, 49);
    let holds = |w: &World, id: &str| w.state.player().rare().talents.holds(id, None);
    assert!(!holds(&w, "whirling_charge"));
    reach(&mut w, 50);
    assert!(holds(&w, "whirling_charge"));
    assert!(
        w.state
            .player()
            .talent_mods(w.content())
            .martial
            .whirling_charge
    );
}

#[test]
fn a_charge_enters_each_cell_as_a_step_does() {
    // A dagger on the way, at (3, 1): the charge tells of it as a step onto it does (#1615).
    let pile = "[[pile]]\nat = [3, 1]\nobjects = [\"dagger\"]\n";
    let map = "##########\n#@.....p.#\n##########\n";
    let seen = |w: &World| said(w).iter().any(|m| m == "You see here a dagger.");
    let mut w = world_with(map, pile);
    let outcome = use_(&mut w, "use:charge:7,1");
    assert!(outcome.took_turn, "{:#?}", said(&w));
    assert_eq!(w.state.player().pos, Pos::new(6, 1));
    assert!(seen(&w), "{:#?}", said(&w));
    // Two steps onto the same cell say the same.
    let mut w = world_with(map, pile);
    w.apply(&Action::Move(Dir::E));
    assert!(!seen(&w));
    w.apply(&Action::Move(Dir::E));
    assert!(seen(&w), "{:#?}", said(&w));
}

/// The player wears Onrǣs (#2123) on their feet, and carries nothing else.
fn wear_onraes(w: &mut World) {
    let content = w.content().clone();
    let boots = content.unique("onraes").expect("Onrǣs").stack.clone();
    let me = w.player_mut();
    me.inventory.set_stacks(vec![boots], &crate::test_support::CONTENT);
    me.inventory.set_equipment(Default::default(), &crate::test_support::CONTENT);
    me.inventory.put_on(&[content.slot_id("feet").expect("the feet slot")], 0, &crate::test_support::CONTENT);
}

#[test]
fn onraes_makes_a_charge_free_however_long() {
    let map = "##################\n#@..............p#\n##################\n";
    // Without it, fourteen cells cost 1 + 105: far past any warrior's breath.
    let mut w = world(map);
    let outcome = use_(&mut w, "use:charge:16,1");
    assert!(!outcome.took_turn);
    // With it, out of breath, the charge goes the whole way and costs nothing.
    let mut w = world(map);
    wear_onraes(&mut w);
    set_stamina(&mut w, 0);
    let charge = crate::ability::Ability::Class(crate::content::ClassActive::Charge);
    assert_eq!(charge.unavailable(w.state.player(), w.content()), None);
    let mut events = Vec::new();
    let spent = w.use_class_at(
        crate::content::ClassActive::Charge,
        Pos::new(16, 1),
        &mut events,
    );
    assert!(matches!(spent, Spent::Turn(_)), "{:#?}", said(&w));
    assert_eq!(w.state.player().pos, Pos::new(15, 1));
    assert_eq!(stamina(&w), 0);
    // Without it and out of breath, the menu says so.
    let mut w = world(map);
    set_stamina(&mut w, 0);
    assert!(charge.unavailable(w.state.player(), w.content()).is_some());
}

#[test]
fn the_onset_drives_the_foe_back_or_staggers_it_where_it_is_stopped() {
    let staggered = |w: &World, id: ActorId| {
        let status = w.content().ids().staggered.expect("staggered");
        w.state.actors[&id].effects.has(status)
    };
    // Room behind: a cell back, along the line, and not staggered.
    let mut w = world("#######\n#.@p..#\n#######\n");
    let post = at(&w, 3, 1);
    w.onset_drives(post, 1, &mut Vec::new());
    assert_eq!(w.state.actors[&post].pos, Pos::new(4, 1));
    assert!(!staggered(&w, post));
    // A wall behind: it stays, staggered.
    let mut w = world("#####\n#.@p#\n#####\n");
    let post = at(&w, 3, 1);
    w.onset_drives(post, 1, &mut Vec::new());
    assert_eq!(w.state.actors[&post].pos, Pos::new(3, 1));
    assert!(staggered(&w, post));
    // Another creature behind: the same.
    let mut w = world("#######\n#.@pp.#\n#######\n");
    let post = at(&w, 3, 1);
    w.onset_drives(post, 1, &mut Vec::new());
    assert_eq!(w.state.actors[&post].pos, Pos::new(3, 1));
    assert!(staggered(&w, post));
    // A whole charge: a blow that hits drives the post a cell on; one that misses, nowhere.
    let mut w = world("##########\n#@....p..#\n##########\n");
    wear_onraes(&mut w);
    let post = at(&w, 6, 1);
    let outcome = use_(&mut w, "use:charge:6,1");
    let player = w.player_id();
    let first_hit = (outcome.events.iter()).find_map(|e| match e {
        Event::Attacked {
            attacker, strike, ..
        } if *attacker == player => Some(strike.is_some_and(|s| s.is_hit())),
        _ => None,
    });
    let to = if first_hit.expect("a blow") { 7 } else { 6 };
    assert_eq!(w.state.actors[&post].pos, Pos::new(to, 1));
}

#[test]
fn an_iron_shod_charge_is_heard_louder() {
    // The ear stands 8 cells past the charge's last step: past a plain step's reach (60
    // loudness, 10 lost a cell), within twice that.
    let map = "####################\n#@....p......e.....#\n####################\n";
    let heard = |onraes: bool| {
        let mut w = world(map);
        if onraes {
            wear_onraes(&mut w);
        }
        let outcome = use_(&mut w, "use:charge:6,1");
        assert!(outcome.took_turn, "{:#?}", said(&w));
        let ear = at(&w, 13, 1);
        (w.state.actors[&ear].heard.iter())
            .filter(|h| h.kind == crate::noise::SoundKind::Footsteps)
            .map(|h| h.loudness)
            .max()
            .unwrap_or(0)
    };
    assert_eq!(heard(false), 0);
    assert!(heard(true) > 0);
}

/// The stat scores the talent `id` needs, from its `needs`.
fn stat_needs(w: &World, id: &str) -> Vec<(crate::stats::Stat, u8)> {
    let book = w.content().talents();
    let def = book.get(book.id(id).expect(id));
    (def.needs.iter())
        .filter_map(|need| match need {
            crate::content::Need::Stat(stat, score) => Some((stat, score)),
            _ => None,
        })
        .collect()
}

/// The player's scores: 10, but `scores` where named.
fn set_scores(w: &mut World, scores: &[(crate::stats::Stat, u8)]) {
    use crate::stats::{PerStat, Stats};
    let mut score = PerStat::splat(10);
    for &(stat, value) in scores {
        score[stat] = value;
    }
    w.player_mut().stats = Stats::new(score, PerStat::splat(40));
}

/// Whether the player of `w` may take the talent `id` now.
fn may(w: &World, id: &str) -> Result<(), crate::talent::Refusal> {
    let content = w.content();
    let book = content.talents();
    let def = book.get(book.id(id).expect(id));
    crate::talent::may_take(content, &w.candidate(), def, None)
}

/// Charge is a pick (#3008): taken at the scores its needs name, and not a point below any.
#[test]
fn charge_is_offered_at_the_strength_and_toughness_it_needs() {
    let mut w = super::class_active_tests::world("berserker");
    let needs = stat_needs(&w, "charge");
    assert!(!needs.is_empty(), "Charge asks for scores");
    set_scores(&mut w, &needs);
    assert_eq!(may(&w, "charge"), Ok(()));
    for (i, &(stat, score)) in needs.iter().enumerate() {
        let mut short = needs.clone();
        short[i] = (stat, score - 1);
        set_scores(&mut w, &short);
        assert!(
            matches!(may(&w, "charge"), Err(crate::talent::Refusal::Unmet(_))),
            "{stat:?} {}",
            score - 1
        );
    }
}

/// Whirling charge is a pick for a holder of Charge only (#3008).
#[test]
fn whirling_charge_is_offered_only_to_a_holder_of_charge() {
    let mut w = super::class_active_tests::world("berserker");
    assert!(matches!(
        may(&w, "whirling_charge"),
        Err(crate::talent::Refusal::Unmet(_))
    ));
    w.player_mut().rare_mut().talents.take("charge", None);
    assert_eq!(may(&w, "whirling_charge"), Ok(()));
}

/// The warrior's table gives Charge at level 1 whatever their scores: a grant skips the
/// needs a pick has (#3008).
#[test]
fn a_warrior_still_holds_charge_at_level_1() {
    let mut w = super::class_active_tests::world("warrior");
    let short: Vec<_> = (stat_needs(&w, "charge").into_iter())
        .map(|(stat, score)| (stat, score - 1))
        .collect();
    w.player_mut().rare_mut().talents.forget("charge");
    set_scores(&mut w, &short);
    let content = w.content().clone();
    let character = w.state.character.clone();
    super::class::grant(&content, (character.as_ref(), "human"), w.player_mut(), 1);
    assert!(w.state.player().rare().talents.holds("charge", None));
}
