//! Stealing in a shop that trades (`shoplift.rs`): goods off its floor, out of a glass case and
//! out of its keeper's pack, the steps with them, and being caught.

use crate::content::{ShopTheft, Theft};
use crate::geom::{Dir, Pos};
use crate::object::Stack;
use crate::skills::Effect;
use crate::test_support::{
    Scene, act, builtin, carried, last_text, lull, refuses, replays_and_saves, rig_check, rig_each,
    scene, stand_at, times_said, times_said_part, trained,
};
use crate::world::classes::war_cry_tests::foe_at;
use crate::world::*;

const THIEF: &str = "human,thief";

/// A store: its keeper Orvald at their post by the door in the west, a dagger on the floor and a
/// glass case with a long sword beside the player, a thief.
fn store_scene() -> Scene {
    scene("###########\n.#...^....#\n.'...@....#\n.#...¤....#\n###########")
        .level("[[shop]]\nkind = \"general_store\"\nkeeper = \"Orvald\"")
        .level("area = [2, 1, 9, 3]\npost = [2, 1]")
        .legend('^', "objects = [\"dagger\"]")
        .legend('¤', "terrain = \"glass_case\", objects = [\"long_sword\"]")
        .legend('\'', "terrain = \"door_open\"")
        .character(THIEF)
}

/// [`store_scene`]'s thief, one who can pick locks.
fn store() -> World {
    let mut w = store_scene().world();
    crate::test_support::born_under(&mut w, None);
    trained(&mut w, "open_lock", Some(100));
    w.perceive(&mut Vec::new());
    w
}

fn status(w: &World) -> ShopStatus {
    w.state.current().shops[0].status
}

/// Rigs Orvald's next check of `theft` to notice it at its edge, or to miss it by one.
fn rig(w: &mut World, theft: Theft, noticed: bool) {
    let (modifier, needed) = w.theft_check(0, theft).expect("Orvald sees the player");
    rig_check(w, &label(w), modifier, needed, noticed);
}

/// [`rig`] for the check of a step to `to`, made as they stand there.
fn rig_step(w: &mut World, to: Pos, noticed: bool) {
    let here = w.player_pos();
    stand_at(w, to);
    let (modifier, needed) = w
        .theft_check(0, Theft::Step)
        .expect("Orvald sees the player");
    stand_at(w, here);
    rig_check(w, &label(w), modifier, needed, noticed);
}

fn label(w: &World) -> String {
    let keeper = w.state.current().shops[0].keeper;
    format!("shoplift/{}", w.state.actors.key(keeper))
}

/// The player has a dagger of Orvald's.
fn with_dagger() -> World {
    let mut w = store();
    rig(&mut w, Theft::Display, false);
    act(&mut w, "steal:N");
    assert_eq!(times_said(&w, "You steal a dagger from Orvald."), 1);
    w
}

fn dagger(w: &World) -> Stack {
    let pack = &w.state.player().inventory;
    let dagger = w.content().object_id("dagger").expect("a dagger");
    let found = pack.iter().find(|s| s.object == dagger);
    found.expect("carried").clone()
}

#[test]
fn each_place_is_harder_to_steal_from_and_skill_counts_for_the_hand_alone() {
    let rules = builtin().steal().shop;
    let needed = |theft, hidden, hand| rules.needed(theft, hidden, hand);
    for hand in [0, 8, 12] {
        let [floor, case, pack] =
            [Theft::Display, Theft::Case, Theft::Keeper].map(|theft| needed(theft, 5, hand));
        assert!(floor > case && case > pack, "{floor} {case} {pack}");
        assert!(needed(Theft::Step, 5, 0) > floor - hand, "a step is safer");
    }
    let rules: ShopTheft =
        toml::from_str("display = 9\ncase = 6\nkeeper = 3\nstep = 12\nlock = 16").expect("it");
    for (theft, hidden, hand, needed) in [
        (Theft::Display, 4, 0, 13),
        (Theft::Display, 4, 8, 21),
        (Theft::Case, 4, 8, 18),
        (Theft::Keeper, 4, 8, 15),
        (Theft::Step, 4, 0, 16),
        (Theft::Step, 4, 8, 16),
        (Theft::Step, -3, 0, 9),
    ] {
        let got = rules.needed(theft, hidden, hand);
        assert_eq!(got, needed, "{theft:?} {hidden} {hand}");
    }
}

#[test]
fn a_good_off_the_floor_is_the_thiefs_and_marked() {
    let w = with_dagger();
    let stolen = dagger(&w);
    assert!(!stolen.is_for_sale());
    assert_eq!(
        stolen.describe(w.content()),
        "a dagger (stolen from Orvald)"
    );
    assert_eq!(status(&w), ShopStatus::Open);
    // It is no longer among the goods, and joins no honest dagger.
    assert!(w.state.current().objects_at(Pos::new(5, 1)).is_empty());
    let honest = Stack::one(stolen.object);
    assert!(!stolen.same_item(&honest) && stolen.same_item(&stolen.clone()));
}

#[test]
fn whoever_is_seen_at_it_gets_nothing_and_the_keeper_turns() {
    for (theft, action) in [
        (Theft::Display, "steal:N"),
        (Theft::Case, "steal:S"),
        (Theft::Case, "pick:S"),
    ] {
        let mut w = store();
        let had = w.state.player().inventory.len();
        rig(&mut w, theft, true);
        assert!(act(&mut w, action).took_turn);
        let caught = "Orvald catches you stealing. \"Stop, thief!\"";
        assert_eq!(times_said(&w, caught), 1, "{action}: {}", last_text(&w));
        assert_eq!(status(&w), ShopStatus::Outraged);
        assert_eq!(w.state.player().inventory.len(), had, "{action}");
    }
}

#[test]
fn a_case_gives_what_it_holds_to_who_picks_its_lock_and_stands() {
    let case = Pos::new(5, 3);
    for (action, picked) in [("steal:S", true), ("pick:S", true), ("steal:S", false)] {
        let mut w = store();
        let (modifier, needed) = w.theft_check(0, Theft::Case).expect("seen");
        let me = w.state.player();
        let hand = me.check_modifier(w.content(), crate::stats::Stat::Dexterity)
            + me.skill_effect(w.content(), Effect::Pick);
        let lock = w.content().steal().shop.lock;
        let label = label(&w);
        let roll = crate::combat::roll_natural;
        rig_each(
            &mut w,
            &[
                (&label, &|rng| roll(rng) + modifier < needed),
                ("lockpick/player", &|rng| {
                    (roll(rng) + hand >= lock) == picked
                }),
            ],
        );
        act(&mut w, action);
        assert_eq!(carried(&w, "long_sword"), u32::from(picked), "{action}");
        assert_eq!(w.state.current().objects_at(case).is_empty(), picked);
        assert_eq!(
            times_said(&w, "You fail to pick the lock."),
            usize::from(!picked)
        );
        let terrain = *w.state.current().terrain.get(case).expect("a cell");
        assert!(w.content().terrain(terrain).case, "it stands");
        assert_eq!(status(&w), ShopStatus::Open);
    }
    let mut w = store();
    trained(&mut w, "open_lock", None);
    refuses(&mut w, "steal:S", "You do not know how to pick locks.");
}

#[test]
fn every_step_with_their_goods_is_one_more_check() {
    // Unseen, the goods are carried on; seen, the keeper turns.
    for noticed in [false, true] {
        let mut w = with_dagger();
        rig_step(&mut w, Pos::new(4, 2), noticed);
        act(&mut w, "move:W");
        let known = "Orvald sees what you stole. \"Stop, thief!\"";
        assert_eq!(
            times_said(&w, known),
            usize::from(noticed),
            "{}",
            last_text(&w)
        );
        assert_eq!(status(&w) == ShopStatus::Outraged, noticed);
        assert_eq!(carried(&w, "dagger"), 1);
    }
    // With nothing of theirs, there is nothing to notice; nor in a move that is no step.
    let mut honest = store();
    act(&mut honest, "move:E");
    assert_eq!(honest.state.draws, store().state.draws);
    let mut w = with_dagger();
    rig(&mut w, Theft::Step, true);
    w.carry_past(Pos::new(8, 2), Pos::new(5, 2));
    assert_eq!(status(&w), ShopStatus::Open);
}

#[test]
fn stolen_goods_are_known_when_the_thief_comes_back() {
    let mut w = with_dagger();
    // Out by the door, a while, and in again.
    stand_at(&mut w, Pos::new(0, 2));
    w.perceive(&mut Vec::new());
    act(&mut w, "wait");
    assert_eq!(status(&w), ShopStatus::Open);
    stand_at(&mut w, Pos::new(1, 2));
    w.perceive(&mut Vec::new());
    rig_step(&mut w, Pos::new(2, 2), true);
    act(&mut w, "move:E");
    assert_eq!(status(&w), ShopStatus::Outraged, "{}", last_text(&w));
}

#[test]
fn a_keeper_who_does_not_see_the_thief_notices_nothing() {
    let mut w = store();
    let keeper = w.state.current().shops[0].keeper;
    // Outside, with the door walled up.
    let wall = w.content().terrain_id("wall").expect("a wall");
    w.set_terrain(Pos::new(1, 2), wall);
    w.state.actors.set_pos(keeper, Pos::new(0, 1));
    stand_at(&mut w, Pos::new(8, 3));
    for theft in [Theft::Display, Theft::Case, Theft::Keeper, Theft::Step] {
        assert_eq!(w.theft_check(0, theft), None, "{theft:?}");
    }
}

#[test]
fn offering_them_what_was_theirs_is_being_caught() {
    let mut w = with_dagger();
    let pack = &w.state.player().inventory;
    let at = pack.iter().position(|s| s.stolen().is_some()).expect("it");
    let offered = crate::action::position_text(at);
    act(&mut w, &format!("deal:{offered}:"));
    let known = times_said_part(&w, "Orvald sees what you stole.");
    assert_eq!(known, 1, "{}", last_text(&w));
    assert_eq!(status(&w), ShopStatus::Outraged);
    assert_eq!(carried(&w, "dagger"), 1, "no deal was made");
}

#[test]
fn what_another_keeper_buys_is_stolen_no_more() {
    let mut w = store();
    let mut dagger = Stack::one(w.content().object_id("dagger").expect("a dagger"));
    dagger.set_stolen(Some(crate::object::Stolen {
        keeper: "someone_else".into(),
        name: "Hild".into(),
    }));
    let content = w.content.clone();
    let at = w.edit_player().inventory.add(dagger, &content);
    w.perceive(&mut Vec::new());
    act(
        &mut w,
        &format!("deal:{}:", crate::action::position_text(at)),
    );
    assert_eq!(status(&w), ShopStatus::Open, "{}", last_text(&w));
    assert_eq!(carried(&w, "dagger"), 0);
    let id = w.state.current().id().to_string();
    assert!((w.goods_of(&id, 0).iter()).all(|(_, s)| s.stolen().is_none()));
}

#[test]
fn in_a_dungeon_those_of_their_side_who_see_it_turn_too() {
    // Caught at a theft, or a glass case broken.
    for action in ["steal:N", "kick:S"] {
        let mut w = store();
        let merchant = foe_at(&mut w, "shopkeeper", Pos::new(6, 3), 10);
        let gardener = foe_at(&mut w, "gardener", Pos::new(7, 3), 10);
        let sleeper = foe_at(&mut w, "shopkeeper", Pos::new(8, 3), 10);
        lull(&mut w, sleeper);
        let keeper = w.state.current().shops[0].keeper;
        w.perceive(&mut Vec::new());
        rig(&mut w, Theft::Display, true);
        act(&mut w, action);
        let me = w.player_id();
        for (id, stance) in [
            (keeper, Stance::Hostile),
            (merchant, Stance::Hostile),
            (gardener, Stance::Neutral),
        ] {
            assert_eq!(w.stance(me, id), stance, "{action}");
        }
        // The kick's noise may wake them first.
        if action == "steal:N" {
            assert_eq!(w.stance(me, sleeper), Stance::Neutral);
        }
    }
}

#[test]
fn a_town_turns_on_a_caught_thief() {
    let mut w = World::new(builtin(), "ceaptun", None).expect("Cēaptūn");
    let i = 0;
    let folk = {
        let town = w.content().town_at("ceaptun").expect("the town");
        w.content().factions().id(&town.faction).expect("its folk")
    };
    w.caught_in_shop(i, crate::msg::people::CATCHES_STEALING);
    assert!(w.state.progress.turned_factions.contains(&folk));
    let shops = &w.state.current().shops;
    assert!(shops.len() > 1 && shops.iter().all(|s| !s.is_open()));
}

#[test]
fn the_menu_offers_what_can_be_stolen_beside_the_player() {
    use crate::ability::Ability;
    use crate::beside::Beside;
    let w = store();
    let ways = |ability| w.perception().ways(Beside::Use(ability)).expect("beside");
    assert_eq!(ways(Ability::Steal), [Dir::N, Dir::S]);
    assert_eq!(ways(Ability::PickLock), [Dir::S]);
}

#[test]
fn thefts_in_a_shop_replay_and_save() {
    let (w, _) = replays_and_saves(
        store_scene().world(),
        "steal:N move:E move:W steal:S pick:S move:E",
    );
    assert!(crate::test_support::skill_marks(&w, "steal") > Some(0));
}
