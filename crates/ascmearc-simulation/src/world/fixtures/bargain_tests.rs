//! The bargains of the old altars (`world/fixtures/boons.rs`; what each does is its talent's
//! effects, `data/talents/trees/195-bargain.toml`): how one is struck, and the good and the bad of
//! each. That a run can be won under any is `world/campaigns/ascmearc_tests.rs`.

use crate::action::{Action, Meal};
use crate::content::{OutcomeKind, TalentId};
use crate::geom::{Dir, Pos};
use crate::object::Stack;
use crate::test_support::{
    Noticed, carried, creature_at, gives, hp_lost, rig, rig_all_at, rig_hits, run, scene,
    set_nutrition, spawn_at, terrain_at, times_said,
};
use crate::world::combat::fight::Harm;
use crate::world::{Cause, World};

const ALTAR: Pos = Pos::new(5, 2);
const EAST: Pos = Pos::new(5, 3);

/// The player beside an old altar, no one else about.
fn chapel() -> World {
    let room = "###########\n#.........#\n#....A....#\n#...@.....#\n#.........#\n###########\n";
    (scene(room).level("ambient = [120, 120, 120, 0]"))
        .level("[[room]]\neffect = \"altar\"\narea = [0, 0, 10, 5]\nside = \"neutral\"")
        .legend('A', "terrain = \"altar\"")
        .character("human,warrior")
        .world()
}

/// [`chapel`], and the same with `bargain` struck.
fn without_and_with(bargain: &str) -> (World, World) {
    let plain = chapel();
    let mut struck = plain.clone();
    run(&mut struck, &format!("gift:{bargain}"));
    (plain, struck)
}

/// Every bargain an old altar may strike.
fn bargains(w: &World) -> Vec<TalentId> {
    let table = w.content.outcomes().get("dead_altar").expect("the altar");
    (table.of(OutcomeKind::Bargain))
        .map(|o| o.effect.bargain.expect("a bargain of its kind"))
        .collect()
}

fn holds(w: &World, bargain: TalentId) -> bool {
    (w.state.player().rare().talents).has(&w.content.talents().get(bargain).id)
}

/// The player loses `damage` hit points to `harm`.
fn harm(w: &mut World, damage: i32, harm: Harm) {
    w.hurt(w.state.player, damage, harm, &mut Vec::new());
}

#[test]
fn a_prayer_strikes_a_bargain_for_life_and_spends_the_altar() {
    let fresh = chapel();
    let table = (fresh.content.outcomes().get("dead_altar")).expect("the altar");
    let end = fresh.state.time.seconds() + u64::from(table.seconds);
    let total: u32 = table.kinds.iter().sum();
    let all = bargains(&fresh);
    for (i, &bargain) in all.iter().enumerate() {
        let mut w = fresh.clone();
        rig_all_at(
            &mut w,
            end,
            ["outcome/kind/player", "outcome/in/player"],
            |[mut kind, mut which]| {
                kind.below(total) == total - 1 && which.below(all.len() as u32) == i as u32
            },
        );
        run(&mut w, "pray");
        assert!(holds(&w, bargain));
        assert_eq!(terrain_at(&w, ALTAR), "spent_altar");
        let name = &w.content.talents().get(bargain).name;
        assert_eq!(
            times_said(&w, &format!("The bargain is struck: {name}.")),
            1
        );
        let rows = crate::dump::layer_rows(&w, crate::dump::Layer::Talents);
        assert!(rows.contains(&format!("{name} (altar)")), "{rows:?}");
        let loaded = World::from_state(w.content.clone(), w.state().clone()).expect("loaded");
        assert!(holds(&loaded, bargain));
        assert_eq!(loaded.state_hash(), w.state_hash());
    }
}

#[test]
fn a_bargain_struck_is_drawn_no_more() {
    let mut w = chapel();
    let content = w.content.clone();
    let table = content.outcomes().get("dead_altar").expect("the altar");
    let all = bargains(&w);
    let total: u32 = table.kinds.iter().sum();
    let mut struck = Vec::new();
    for _ in &all {
        rig(&mut w, "outcome/kind/player", |r| {
            r.below(total) == total - 1
        });
        let drawn = w.draw_outcome(table).expect("an outcome").effect.bargain;
        let drawn = drawn.expect("the last kind is the bargain");
        assert!(!struck.contains(&drawn));
        w.strike_bargain(drawn);
        struck.push(drawn);
    }
    // With none left the altar answers in the other kinds alone.
    let others = total - table.weight(OutcomeKind::Bargain);
    rig(&mut w, "outcome/kind/player", |r| {
        r.below(others) == others - 1
    });
    let last = w.draw_outcome(table).expect("an outcome");
    assert_eq!(last.kind, OutcomeKind::Bane);
}

#[test]
fn a_glass_saint_deals_twice_the_harm() {
    let mut plain = chapel();
    let foe = spawn_at(&mut plain, "kobold", EAST, 1000, Noticed::ByPlayer);
    rig_hits(&mut plain, "move:E");
    let mut struck = plain.clone();
    run(&mut struck, "gift:glass_saint");
    let hp = |w: &World| w.state.actors[&foe].hp;
    // A blow, then the wounds they left.
    let harms = |w: &mut World| {
        let whole = hp(w);
        run(w, "move:E");
        let (hit, when) = (hp(w), w.state.time);
        let (of, by) = (w.content.status_id("bleeding"), Some(w.state.player));
        w.hurt(foe, 3, Harm::Status { of, by, when }, &mut Vec::new());
        [whole - hit, hit - hp(w)]
    };
    let [blow, wound] = harms(&mut plain);
    assert!(blow > 0 && wound == 3);
    assert_eq!(harms(&mut struck), [2 * blow, 2 * wound]);
    let whole = hp(&struck);
    let barbs = Harm::Barbs(struck.state.player);
    struck.hurt(foe, 1, barbs, &mut Vec::new());
    assert_eq!(whole - hp(&struck), 2);
}

#[test]
fn a_glass_saint_suffers_twice_the_harm_but_pays_the_usual_price() {
    let (mut plain, mut struck) = without_and_with("glass_saint");
    let foe = creature_at(&mut struck, "kobold", EAST, Vec::new());
    let now = struck.state.time;
    let of = struck.content.status_id("poisoned");
    let status = Harm::Status {
        of,
        by: None,
        when: now,
    };
    let harms = [
        Harm::Actor(foe),
        Harm::Place,
        Harm::Fire,
        status,
        Harm::Starving(now),
    ];
    for (kind, times) in harms.map(|h| (h, 2)).into_iter().chain([(Harm::Price, 1)]) {
        let lost = [(&mut plain, 1), (&mut struck, times)].map(|(w, times)| {
            let max = w.state.player().max_hp();
            w.player_mut().hp = max;
            harm(w, 2, kind);
            (hp_lost(w, w.state.player), 2 * times)
        });
        assert!(
            lost.iter().all(|(lost, due)| lost == due),
            "{kind:?}: {lost:?}"
        );
    }
}

#[test]
fn never_hungry_ends_starvation_and_every_later_hunger() {
    let (_, mut w) = without_and_with("glass_saint");
    set_nutrition(&mut w, 0);
    run(&mut w, "gift:never_hungry");
    assert_eq!(w.player_hunger(), None);
    run(&mut w, "rest*24");
    assert_eq!((w.player_hunger(), hp_lost(&w, w.state.player)), (None, 0));
}

/// What a corpse does besides feeding is still done.
#[test]
fn never_hungry_may_still_eat() {
    let (_, mut w) = without_and_with("never_hungry");
    let corpse = w.content.object_id("kobold_corpse").expect("a corpse");
    let (here, now) = (w.player_pos(), w.state.time);
    (w.state.current_mut()).set_pile(here, vec![Stack::corpse(corpse, now)]);
    w.apply(&Action::Eat(Meal::Floor(0)));
    assert_eq!(w.laws_broken().eaten(), 1, "eaten, and held against them");
}

#[test]
fn never_hungry_drinks_potions_for_nothing() {
    let (_, mut w) = without_and_with("never_hungry");
    let at = gives(&mut w, "potion_of_healing", 2);
    w.player_mut().hp = 1;
    let potion = w.content.object_id("potion_of_healing").expect("a potion");
    assert!(!w.state.known_scrolls.contains(&potion));
    w.apply(&Action::Eat(Meal::Pack(at)));
    assert_eq!(w.state.player().hp, 1);
    assert_eq!(
        carried(&w, "potion_of_healing"),
        1,
        "it is drunk all the same"
    );
    assert!(
        !w.state.known_scrolls.contains(&potion),
        "and tells nothing"
    );
    assert_eq!(
        times_said(&w, "It runs through you like water, and does nothing."),
        1
    );
}

#[test]
fn deaths_debtor_rises_at_half_the_health_until_there_is_nothing_to_halve() {
    let (_, mut w) = without_and_with("deaths_debtor");
    let mut max = w.state.player().max_hp();
    let mut deaths = 0;
    while max > 1 {
        harm(&mut w, 1000, Harm::Place);
        assert!(w.death().is_none());
        max /= 2;
        let me = w.state.player();
        assert_eq!((me.max_hp(), me.hp), (max, max));
        deaths += 1;
    }
    assert!(deaths > 1);
    harm(&mut w, 1000, Harm::Place);
    assert_eq!(w.death().and_then(|d| d.cause), Some(Cause::Altar));
}

#[test]
fn deaths_debtor_owes_for_life() {
    let (_, mut w) = without_and_with("deaths_debtor");
    let whole = w.state.player().max_hp();
    // Starved, too, unlike the Phoenix.
    let now = w.state.time;
    harm(&mut w, 1000, Harm::Starving(now));
    assert_eq!(w.state.player().max_hp(), whole / 2);
    // What they gain later counts at the same half, through a save.
    w.edit_player().hp_base += 10;
    let loaded = World::from_state(w.content.clone(), w.state().clone()).expect("loaded");
    assert_eq!(loaded.state.player().max_hp(), (whole + 10) / 2);
    // Nor does a level gained leave them more hit points than that.
    let level = w.player_level();
    w.player_mut().hp = w.state.player().max_hp();
    run(&mut w, "xp:1000");
    let me = w.state.player();
    assert!(w.player_level() > level);
    assert!(me.hp <= me.max_hp());
}

/// A hall and a closet walled off to the east, brightly lit, the player the blind prophet.
fn blind_hall() -> World {
    let room = "################\n#.........#....#\n#...@.....#....#\n#.........#....#\n################\n";
    let mut w = (scene(room).level("ambient = [255, 255, 255, 0]"))
        .character("drow,warrior")
        .world();
    run(&mut w, "gift:blind_prophet");
    w
}

#[test]
fn a_blind_prophet_senses_the_living_through_walls_and_nothing_else() {
    let mut w = blind_hall();
    let kobold = creature_at(&mut w, "kobold", Pos::new(12, 2), Vec::new());
    let skeleton = creature_at(&mut w, "skeleton", Pos::new(9, 2), Vec::new());
    run(&mut w, "wait");
    assert!(w.perception.shows(kobold), "noticed with no check, through the wall");
    assert!(!w.perception.shows(skeleton));
    assert!(w.state.player().noticed.contains_key(&w.state.actors[&kobold].key));
    // Lit as the hall is, only the cells beside them are felt.
    let here = w.player_pos();
    let felt = (0..5).flat_map(|y| (0..16).map(move |x| Pos::new(x, y)));
    for p in felt.filter(|&p| p != w.state.actors[&kobold].pos) {
        assert_eq!(w.perception.in_sight(p), p.chebyshev(here) <= 1, "{p:?}");
    }
    assert!(!w.perception.dazzled(), "a drow's eyes no longer mind the light");
}

#[test]
fn the_undead_show_to_a_blind_prophet_only_as_they_touch_them() {
    let mut w = blind_hall();
    let beside = w.player_pos().step(Dir::E);
    let skeleton = creature_at(&mut w, "skeleton", beside, Vec::new());
    w.perceive(&mut Vec::new());
    assert!(!w.perception.shows(skeleton), "beside them, and not there");
    w.glimpse(skeleton, w.state.player, false);
    w.perceive(&mut Vec::new());
    assert!(!w.perception.shows(skeleton), "a miss tells nothing");
    w.glimpse(skeleton, w.state.player, true);
    w.perceive(&mut Vec::new());
    assert!(w.perception.shows(skeleton));
}
