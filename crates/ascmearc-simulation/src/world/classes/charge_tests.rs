//! The warrior's Charge in the world (`world/classes/charge.rs`): the rush ends beside the
//! target with a blow, it moves at least a cell, it costs a point and 1, 2, 3, ... for the
//! cells, it
//! provokes no free blows, its refusals take no time and spend nothing, and a warrior holds
//! stamina from level 1; Whirling charge strikes the hostiles beside the way, and Battle rhythm
//! (parked, given here by hand) gives stamina back for melee hits and kills; each cell is entered
//! as a step enters
//! it.

use crate::action::AttackKind;
use crate::content::STAMINA;
use crate::test_support::{Rolled, Scene, refuses, rig_blow, said, scene};
use crate::world::combat::weapon_active::Aimed;
use crate::world::turn::plan::Plan;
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

/// A world on `map` where nobody but the player acts, the player has Charge and 40 stamina.
fn world(map: &str) -> World {
    world_in(scene(map))
}

/// [`world`] of `yard`.
fn world_in(yard: Scene) -> World {
    let mut w = (yard.legend('p', "creature = \"ch_post\""))
        .legend('f', "creature = \"ch_friend\"")
        .legend('e', "creature = \"ch_ear\"")
        .legend('+', "terrain = \"door_closed\"")
        .file("data/creatures/zz_ch_test.toml", CREATURES)
        .start("stats = { toughness = 14 }")
        .still()
        .world();
    let player = w.player_id();
    w.player_takes("charge", None);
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
    let level = w.state.current().id();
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
fn the_oath_pays_a_charges_distance_in_blood() {
    let mut w = world("##########\n#@....p..#\n##########\n");
    let price = super::charge::charge_price(1, 1, 4);
    let short = super::oath_paid_tests::short_at(
        &mut w,
        crate::content::ClassActive::Charge,
        Pos::new(6, 1),
        1,
    );
    assert_eq!(w.state.player().pos, Pos::new(5, 1));
    assert_eq!(short, i32::from(price) - 1);
}

#[test]
fn a_charge_moves_at_least_a_cell_and_its_refusals_take_no_time() {
    for (map, target, why) in [
        // No cell to gain.
        (
            "#####\n#@p.#\n#####\n",
            "use:charge:2,1",
            "You are beside it already.",
        ),
        (
            "#######\n#@.#.p#\n#######\n",
            "use:charge:5,1",
            "There is nobody there you see to charge.",
        ),
        (
            "#######\n#@.+.p#\n#######\n",
            "use:charge:5,1",
            "There is nobody there you see to charge.",
        ),
        (
            "#######\n#@.f.p#\n#######\n",
            "use:charge:5,1",
            "Something stands in the way of a charge.",
        ),
        (
            "#######\n#@....#\n#######\n",
            "use:charge:5,1",
            "There is nobody there you see to charge.",
        ),
        (
            "#######\n#@...f#\n#######\n",
            "use:charge:5,1",
            "You have no quarrel there.",
        ),
    ] {
        let mut w = world(map);
        // At the pool's maximum, which the turn holds it to.
        set_stamina(&mut w, 12);
        let before = (stamina(&w), w.state.player().pos);
        refuses(&mut w, target, why);
        assert_eq!((stamina(&w), w.state.player().pos), before, "{map}");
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
    w.player_takes("whirling_charge", None);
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
    w.player_takes("whirling_charge", None);
    let passed = at(&w, 3, 1);
    w.state.actors.get_mut(&passed).expect("the post").hp = 1;
    let player = w.state.player;
    rig_blow(&mut w, (player, passed), Rolled::Hit);
    let outcome = use_(&mut w, "use:charge:8,2");
    assert!(outcome.took_turn, "{:#?}", said(&w));
    assert!(!w.state.actors.contains_key(&passed), "{:#?}", said(&w));
    assert_eq!(w.state.player().pos, Pos::new(7, 2), "on to the end");
}

/// Twin worlds, without and with Battle rhythm, the player out of breath beside a post of `hp`
/// hit points; each strikes it once, a sure hit.
fn rhythm_twins(hp: i32) -> [World; 2] {
    [false, true].map(|rhythm| {
        let mut w = world("######\n#@p..#\n######\n");
        if rhythm {
            w.player_takes("battle_rhythm", None);
        }
        set_stamina(&mut w, 0);
        let post = at(&w, 2, 1);
        w.state.actors.get_mut(&post).expect("the post").hp = hp;
        let player = w.state.player;
        rig_blow(&mut w, (player, post), Rolled::Hit);
        w.apply(&Action::Move(Dir::E));
        w
    })
}

#[test]
fn battle_rhythm_gives_a_point_a_melee_hit_and_two_a_kill() {
    for (hp, more) in [(1000, 1), (1, 2)] {
        let [plain, rhythm] = rhythm_twins(hp);
        assert_eq!(
            stamina(&rhythm),
            stamina(&plain) + more,
            "{:#?}",
            said(&plain)
        );
    }
}

#[test]
fn a_charge_enters_each_cell_as_a_step_does() {
    // A dagger on the way, at (3, 1): the charge tells of it as a step onto it does.
    let pile = "[[pile]]\nat = [3, 1]\nobjects = [\"dagger\"]\n";
    let map = "##########\n#@.....p.#\n##########\n";
    let seen = |w: &World| said(w).iter().any(|m| m == "You see here a dagger.");
    let mut w = world_in(scene(map).level(pile));
    let outcome = use_(&mut w, "use:charge:7,1");
    assert!(outcome.took_turn, "{:#?}", said(&w));
    assert_eq!(w.state.player().pos, Pos::new(6, 1));
    assert!(seen(&w), "{:#?}", said(&w));
    // Two steps onto the same cell say the same.
    let mut w = world_in(scene(map).level(pile));
    w.apply(&Action::Move(Dir::E));
    assert!(!seen(&w));
    w.apply(&Action::Move(Dir::E));
    assert!(seen(&w), "{:#?}", said(&w));
}

/// On `map` made ready by `lay`, the player and the post `p` each charge the other: where each
/// ended, the blows it struck, and what the player was told.
fn both_charge(map: &str, lay: impl Fn(&mut World)) -> [(Pos, usize, Vec<String>); 2] {
    [true, false].map(|players| {
        let mut w = world(map);
        let player = w.player_id();
        let kind = w.content().creature_id("ch_post").expect("posts");
        let post = (w.state.actors.values().find(|a| a.creature == kind).expect("it")).id;
        let content = w.content().clone();
        let me = w.state_mut().actors.get_mut(&post).expect("it");
        me.take_talent(&content, "charge", None);
        crate::test_support::noticed(&mut w);
        lay(&mut w);
        let (by, target) = match players {
            true => (player, post),
            false => (post, player),
        };
        let charge = Plan::Use {
            ability: crate::ability::Ability::Class(crate::content::ClassActive::Charge),
            aim: Aimed::Cell(w.state.actors[&target].pos),
        };
        let before = said(&w).len();
        let mut events = Vec::new();
        w.carry_out(by, charge, &mut events);
        let blows = (events.iter())
            .filter(|e| matches!(e, Event::Attacked { attacker, kind: AttackKind::Melee, .. } if *attacker == by))
            .count();
        w.perceive(&mut events);
        (w.state.actors[&by].pos, blows, said(&w).split_off(before))
    })
}

const WAY: &str = "#######\n#@...p#\n#######\n";

fn hide_trap(w: &mut World, id: &str, at: Pos) {
    let content = w.content().clone();
    let kind = content.trap_id(id).expect("a trap");
    let trap = crate::content::Trap::new(kind, content.trap(kind), false, None);
    w.state.current_mut().traps.insert(at, trap);
}

/// A trap of one charge is gone when the charge asks what stopped it.
#[test]
fn a_trap_that_goes_off_on_the_way_stops_a_charge() {
    let middle = Pos::new(3, 1);
    for (at, blows, said) in both_charge(WAY, |w| hide_trap(w, "frost", middle)) {
        assert_eq!((at, blows), (middle, 0), "{said:#?}");
    }
}

#[test]
fn a_trap_that_does_not_go_off_stops_no_charge() {
    let ends = [Pos::new(4, 1), Pos::new(2, 1)];
    let open_door = |w: &mut World| {
        let door = w.content().terrain_id("door_open").expect("a door");
        w.set_terrain(Pos::new(3, 1), door);
        hide_trap(w, "frost", Pos::new(3, 1));
    };
    for ((at, blows, said), end) in both_charge(WAY, open_door).into_iter().zip(ends) {
        assert_eq!((at, blows), (end, 1), "{said:#?}");
    }
}

/// Told after the charge it ends.
#[test]
fn a_web_that_catches_the_charger_stops_a_charge() {
    let middle = Pos::new(3, 1);
    let ends = both_charge(WAY, |w| {
        crate::test_support::lay_terrain(w, middle, "web");
        let post = w.state.actors[&at(w, 5, 1)].key;
        let caught =
            |rng: &mut crate::rng::Rng| crate::combat::roll_natural(rng) == crate::combat::FUMBLE;
        let posts = format!("web/catch/{post}");
        crate::test_support::rig_each(w, &[("web/catch/player", &caught), (&posts, &caught)]);
    });
    let lines = [
        ("You charge", "Sticky strands hold you fast."),
        ("The post charges!", "The post is "),
    ];
    for ((at, blows, said), (first, then)) in ends.into_iter().zip(lines) {
        assert_eq!((at, blows), (middle, 0), "{said:#?}");
        let line = |text: &str| said.iter().position(|m| m.contains(text));
        assert!(
            line(first).is_some() && line(first) < line(then),
            "{said:#?}"
        );
    }
}

/// Actor `id` wears Onrǣs on their feet, and carries nothing else.
fn wear_onraes(w: &mut World, id: ActorId) {
    let content = w.content().clone();
    let boots = content.unique("onraes").expect("Onrǣs").stack.clone();
    let me = w.state_mut().actors.get_mut(&id).expect("them");
    me.edit(&content)
        .inventory
        .set_stacks(vec![boots], &content);
    me.edit(&content)
        .inventory
        .set_equipment(Default::default(), &content);
    me.edit(&content).inventory.put_on(
        &[content.slot_id("feet").expect("the feet slot")],
        0,
        &content,
    );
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
    let player = w.player_id();
    wear_onraes(&mut w, player);
    set_stamina(&mut w, 0);
    let charge = crate::ability::Ability::Class(crate::content::ClassActive::Charge);
    let fit = |w: &World| charge.fit(w.state.player(), w.content());
    assert_eq!(fit(&w), crate::ability::Fit::Ready);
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
    assert!(matches!(fit(&w), crate::ability::Fit::Blocked(_)));
}

#[test]
fn the_onset_drives_the_foe_back_or_staggers_it_where_it_is_stopped() {
    let staggered = |w: &World, id: ActorId| {
        let status = w.content().ids().staggered.expect("staggered");
        w.state.actors[&id].effects.has(status)
    };
    // Room behind: a cell back, along the line, and not staggered.
    let mut w = world("#######\n#.@p..#\n#######\n");
    let (player, post) = (w.state.player, at(&w, 3, 1));
    w.onset_drives(player, post, 1, &mut Vec::new());
    assert_eq!(w.state.actors[&post].pos, Pos::new(4, 1));
    assert!(!staggered(&w, post));
    // A wall behind: it stays, staggered.
    let mut w = world("#####\n#.@p#\n#####\n");
    let (player, post) = (w.state.player, at(&w, 3, 1));
    w.onset_drives(player, post, 1, &mut Vec::new());
    assert_eq!(w.state.actors[&post].pos, Pos::new(3, 1));
    assert!(staggered(&w, post));
    // Another creature behind: the same.
    let mut w = world("#######\n#.@pp.#\n#######\n");
    let (player, post) = (w.state.player, at(&w, 3, 1));
    w.onset_drives(player, post, 1, &mut Vec::new());
    assert_eq!(w.state.actors[&post].pos, Pos::new(3, 1));
    assert!(staggered(&w, post));
}

/// A whole charge by the wearer of Onrǣs at a post with room behind, the blow at its end rigged:
/// where the post stands after.
fn driven(rolled: Rolled) -> Pos {
    let mut w = world("##########\n#@....p..#\n##########\n");
    let player = w.player_id();
    wear_onraes(&mut w, player);
    let (player, post) = (w.state.player, at(&w, 6, 1));
    rig_blow(&mut w, (player, post), rolled);
    use_(&mut w, "use:charge:6,1");
    w.state.actors[&post].pos
}

#[test]
fn a_charges_blow_drives_the_foe_back_if_it_hits() {
    assert_eq!(driven(Rolled::Hit), Pos::new(7, 1));
    assert_eq!(driven(Rolled::Miss), Pos::new(6, 1));
}

#[test]
fn an_iron_shod_charge_is_heard_louder() {
    // The ear stands 8 cells past the charge's last step: past a plain step's reach (60
    // loudness, 10 lost a cell), within twice that.
    let map = "####################\n#@....p......e.....#\n####################\n";
    let heard = |onraes: bool| {
        let mut w = world(map);
        if onraes {
            let player = w.player_id();
            wear_onraes(&mut w, player);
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
    w.edit_player().stats = Stats::new(score, PerStat::splat(40));
}

/// Whether the player of `w` may take the talent `id` now.
fn may(w: &World, id: &str) -> Result<(), crate::talent::Refusal> {
    let content = w.content();
    let book = content.talents();
    let def = book.get(book.id(id).expect(id));
    crate::talent::may_take(content, &w.candidate(), def, None)
}

/// Charge is a pick: taken at the scores its needs name, and not a point below any.
#[test]
fn charge_is_offered_at_the_strength_and_toughness_it_needs() {
    let mut w = super::class_active_tests::in_hall("berserker");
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

/// Whirling charge is a pick for a holder of Charge only.
#[test]
fn whirling_charge_is_offered_only_to_a_holder_of_charge() {
    let mut w = super::class_active_tests::in_hall("berserker");
    assert!(matches!(
        may(&w, "whirling_charge"),
        Err(crate::talent::Refusal::Unmet(_))
    ));
    w.player_takes("charge", None);
    assert_eq!(may(&w, "whirling_charge"), Ok(()));
}

/// The warrior's table gives Charge at level 1 whatever their scores: a grant skips the
/// needs a pick has.
#[test]
fn a_warrior_still_holds_charge_at_level_1() {
    let mut w = super::class_active_tests::in_hall("warrior");
    let short: Vec<_> = (stat_needs(&w, "charge").into_iter())
        .map(|(stat, score)| (stat, score - 1))
        .collect();
    w.player_forgets("charge");
    set_scores(&mut w, &short);
    let content = w.content().clone();
    let class = content.class("warrior");
    super::class::grant(&content, (class, "human"), w.player_mut(), 1);
    assert!(w.state.player().rare().talents.holds("charge", None));
}
