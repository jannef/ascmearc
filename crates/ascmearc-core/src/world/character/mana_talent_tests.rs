//! The mana talents of the Scholar tree (#242): Deep well's mana by level,
//! Clear mind's and Meditation's paces, Frugal caster's cut of what abilities cost, Blood magic's
//! trade of hit points for mana, and spending mana as the `cast` use that trains Willpower.

use super::talent::Due;
use crate::ability::{Ability, Source};
use crate::character::CharacterSpec;
use crate::stats::{PerStat, Stat, Stats};
use crate::talent::TalentMods;
use crate::test_support::{CONTENT as BUILTIN, last, run};
use crate::world::turn::scratch::Long;
use crate::world::*;

/// An elf wizard in the showcase, every score 14.
fn world() -> World {
    let spec: CharacterSpec = "elf,wizard".parse().expect("a character");
    let mut w =
        World::with_character(BUILTIN.clone(), "showcase", Some(7), Some(&spec)).expect("world");
    w.edit_player().stats = Stats::new(PerStat::splat(14), PerStat::splat(40));
    w
}

/// The player gains experience until they are at character `level`.
fn reach(w: &mut World, level: u8) {
    let step = (w.content().experience().threshold(level) / 200).max(1);
    while w.player_level() < level {
        w.grant_xp(step);
    }
    assert_eq!(w.player_level(), level);
}

/// The player is at character `level` with one talent pick due and nothing else.
fn at_level_with_a_pick(w: &mut World, level: u8) {
    reach(w, level);
    w.state.progress.due.clear();
    w.state.progress.due.push(Due {
        level,
        talents: 1,
        rolls: 0,
        bonus: 0,
        free: 0,
    });
}

/// The player takes talent `id`, without a level to pick it at.
fn give(w: &mut World, id: &str) {
    w.player_takes(id, None);
}

fn mana(w: &World) -> (i32, i32) {
    let me = w.state.player();
    (me.mana_base, me.mana)
}

#[test]
fn deep_well_hands_out_mana_at_the_pick_and_as_levels_come() {
    let mut w = world();
    at_level_with_a_pick(&mut w, 9);
    let (base, now) = mana(&w);
    run(&mut w, "talent:deep_well");
    assert!(w.state.player().rare().talents.holds("deep_well", None));
    // Level 9: 9 / 1 = 9.
    assert_eq!(mana(&w), (base + 9, now + 9));

    // A twin without it gains only the levels' own mana from 9 to 12; the well adds 3 more
    // (one a level).
    let mut twin = world();
    at_level_with_a_pick(&mut twin, 9);
    let (twin_base, _) = mana(&twin);
    reach(&mut w, 12);
    reach(&mut twin, 12);
    assert_eq!(mana(&w).0 - (base + 9), mana(&twin).0 - twin_base + 3);
}

#[test]
fn deep_well_asks_intelligence_or_willpower_then_levels() {
    let mut w = world();
    w.edit_player().stats = Stats::new(PerStat::splat(10), PerStat::splat(40));
    at_level_with_a_pick(&mut w, 3);
    run(&mut w, "talent:deep_well");
    assert!(!w.state.player().rare().talents.holds("deep_well", None));
    // Willpower 12 alone will do.
    let mut stats = PerStat::splat(10);
    stats[Stat::Willpower] = 12;
    w.edit_player().stats = Stats::new(stats, PerStat::splat(40));
    run(&mut w, "talent:deep_well");
    assert!(w.state.player().rare().talents.holds("deep_well", None));
}

#[test]
fn clear_mind_and_meditation_quicken_the_pace() {
    let mut w = world();
    let id = w.state.player;
    // Without Concentration, whose percent adds to Clear mind's (`concentration_tests.rs`).
    w.edit_player().skills = Default::default();
    let awake = w.mana_rate(id);
    w.action.long = Long::Rest;
    let resting = w.mana_rate(id);
    give(&mut w, "clear_mind");
    assert_eq!(w.mana_rate(id), resting * 125 / 100);
    give(&mut w, "meditation");
    assert_eq!(
        w.mana_rate(id),
        resting * 3 / 2 * 125 / 100,
        "resting half again"
    );
    w.action.long = Long::None;
    assert_eq!(
        w.mana_rate(id),
        awake * 125 / 100,
        "awake, Meditation does nothing"
    );
}

#[test]
fn frugal_caster_costs_a_fifth_less_never_below_one() {
    let frugal = TalentMods {
        magic: crate::talent::MagicMods {
            mana_cost_percent: -20,
            ..Default::default()
        },
        ..TalentMods::default()
    };
    let costs: Vec<i32> = [0, 1, 2, 3, 5, 6, 10, 12]
        .map(|c| frugal.magic.mana_cost(c, 0))
        .into();
    assert_eq!(costs, [0, 1, 2, 2, 4, 5, 8, 10]);
    assert_eq!(TalentMods::default().magic.mana_cost(6, 0), 6);

    // Spending goes through it: the dev drain stands in for an ability's cost.
    let mut w = world();
    let max = w.state.player().max_mana();
    w.player_mut().mana = max;
    give(&mut w, "frugal_caster");
    run(&mut w, "drain:10");
    assert_eq!(last(&w), "You spend 8 mana (dev).");
    assert_eq!(w.state.player().mana, max - 8);
}

/// The elf wizard with 1000 mana, the training stream's next 30 % draw (the `cast` use's
/// Willpower mark, the first a spend draws) rigged to `wins`.
fn spender(wins: bool) -> World {
    let mut w = world();
    w.player_mut().mana = 1000;
    w.state.training = crate::test_support::rigged_stream("training", |r| r.chance(30) == wins);
    w
}

fn willpower_marks(w: &World) -> i32 {
    w.state.player().rare().stat_marks[Stat::Willpower]
}

#[test]
fn spending_mana_whose_draw_wins_marks_willpower() {
    let mut w = spender(true);
    assert!(w.spend_mana(w.state.player, 1));
    assert_eq!(willpower_marks(&w), 1);
}

#[test]
fn spending_mana_marks_no_other_stat() {
    let mut w = spender(true);
    assert!(w.spend_mana(w.state.player, 1));
    let others = (Stat::ALL.iter()).filter(|&&s| s != Stat::Willpower);
    assert!(
        others
            .clone()
            .all(|&s| w.state.player().rare().stat_marks[s] == 0)
    );
}

#[test]
fn spending_mana_whose_draw_loses_marks_nothing() {
    let mut w = spender(false);
    assert!(w.spend_mana(w.state.player, 1));
    assert_eq!(willpower_marks(&w), 0);
}

#[test]
fn spending_no_mana_trains_nothing() {
    let mut w = spender(true);
    let training = w.state.training.clone();
    assert!(w.spend_mana(w.state.player, 0));
    assert_eq!(willpower_marks(&w), 0);
    assert_eq!(w.state.training, training, "nothing drawn");
}

#[test]
fn blood_magic_trades_hit_points_for_mana() {
    let mut w = world();
    let listed = |w: &World| {
        (w.perception().abilities().into_iter()).find(|a| a.ability == Ability::BloodMagic)
    };
    run(&mut w, "use:blood_magic");
    assert_eq!(last(&w), "You know no blood magic.");
    assert!(listed(&w).is_none());

    give(&mut w, "blood_magic");
    let own = listed(&w).expect("listed");
    assert_eq!(
        (own.ability.source(), own.unavailable),
        (Source::Talent, None)
    );
    let max = w.state.player().max_mana();
    w.player_mut().hp = 20;
    w.player_mut().mana = max - 5;
    let turn = w.state.turn;
    run(&mut w, "use:blood_magic");
    assert_eq!(last(&w), "You give your blood, and power wells up in you.");
    assert_eq!((w.state.player().hp, w.state.player().mana), (15, max - 2));
    assert_eq!(w.state.turn, turn + 1, "it takes a turn");
    // Never above the maximum, and not at all while full.
    run(&mut w, "use:blood_magic");
    assert_eq!((w.state.player().hp, w.state.player().mana), (10, max));
    run(&mut w, "use:blood_magic");
    assert_eq!(last(&w), "Your mana is already full.");
    assert_eq!(w.state.player().hp, 10);
    // Not a wound: a shield soaks none of it (else Lay on hands' overheal and this would mint
    // mana).
    let until = w.state.time + crate::time::Duration::seconds(1000);
    w.grant_shield(w.state.player, 50, until);
    w.player_mut().mana = 0;
    run(&mut w, "use:blood_magic");
    assert_eq!(w.state.player().hp, 5);
    assert_eq!(
        w.state.player().shield_at(w.state.time).map(|s| s.hp),
        Some(50)
    );
    // Never the last hit point.
    w.player_mut().mana = 0;
    w.player_mut().hp = 5;
    let turn = w.state.turn;
    run(&mut w, "use:blood_magic");
    assert_eq!(last(&w), "You have too little blood left to give.");
    assert_eq!((w.state.player().hp, w.state.player().mana), (5, 0));
    assert_eq!(w.state.turn, turn, "refused: no time");
}
