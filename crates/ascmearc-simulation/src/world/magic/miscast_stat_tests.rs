//! Miscasts' stat losses (the miscasts design §5.2): `stat_damage` below 71, which mends
//! a point a day, and the drain's `times` from 71, each its own draw and check.

use super::miscast_tests::{self, does};
use crate::action::Rest;
use crate::content::MishapEffect;
use crate::stats::Stat;
use crate::test_support::{builtin, said, showcase_caster};
use crate::time::{DAY, Duration};
use crate::world::*;

/// The player miscasts Spark into `effect`.
fn befalls(w: &mut World, effect: MishapEffect) -> Vec<Event> {
    let player = w.state.player;
    miscast_tests::befalls(w, player, "spark", &does(effect, true))
}

/// A wizard whose miscast took two points of Strength, and the score they saw before.
fn weakened() -> (World, u8) {
    let mut w = showcase_caster(builtin(), "wizard");
    let before = strength(&w);
    let effect = MishapEffect::StatDamage {
        stat: Some(Stat::Strength),
        points: 2,
    };
    befalls(&mut w, effect);
    *w.perception = w.computed_perception();
    (w, before)
}

fn strength(w: &World) -> u8 {
    w.perception().own_scores()[Stat::Strength]
}

#[test]
fn stat_damage_takes_its_points_for_now_and_says_so() {
    let (w, _) = weakened();
    assert_eq!(w.state.player().rare().damage.get(Stat::Strength), 2);
    assert!(said(&w).contains(&"You feel weaker.".to_string()));
    assert_eq!(
        w.state.player().rare().drained[Stat::Strength],
        0,
        "not for good"
    );
}

#[test]
fn stat_damage_lowers_the_score() {
    let (w, before) = weakened();
    assert_eq!(strength(&w), before - 2);
}

#[test]
fn stat_damage_mends_a_point_a_day() {
    // No disease: it mends all the same.
    let (mut w, _) = weakened();
    w.apply(&Action::Rest(Rest::For(Duration::seconds(DAY))));
    assert_eq!(w.state.player().rare().damage.get(Stat::Strength), 1);
}

#[test]
fn stat_damage_of_two_is_all_mended_by_the_second_days_end() {
    let (mut w, before) = weakened();
    // Hunger may break a rest: rest on to the second day's end.
    let end = w.time() + Duration::seconds(2 * DAY);
    while w.time() < end {
        assert!(
            w.state.player().rare().damage.is_damaged(),
            "not before two days"
        );
        let left = end.seconds() - w.time().seconds();
        w.apply(&Action::Rest(Rest::For(Duration::seconds(left))));
    }
    assert!(w.state.player().rare().damage.is_none(), "all mended");
    assert_eq!(strength(&w), before);
}

#[test]
fn stat_damage_never_takes_a_score_below_one_nor_the_last_hit_point() {
    let mut w = showcase_caster(builtin(), "wizard");
    let toughness = w.state.player().stats.score(Stat::Toughness);
    w.edit_player()
        .stats
        .gift(Stat::Toughness, 3 - i32::from(toughness));
    w.player_mut().hp = 1;
    let effect = MishapEffect::StatDamage {
        stat: Some(Stat::Toughness),
        points: 9,
    };
    befalls(&mut w, effect);
    let me = w.state.player();
    assert_eq!(
        me.rare().damage.get(Stat::Toughness),
        2,
        "the score left at 1"
    );
    assert_eq!(me.hp, 1);
    assert!(w.state.death.is_none());
    // At 1 already, nothing more is taken and nothing is said.
    let lines = said(&w).len();
    befalls(&mut w, effect);
    assert_eq!(w.state.player().rare().damage.get(Stat::Toughness), 2);
    assert_eq!(said(&w).len(), lines + 1, "the entry's words only");
}

#[test]
fn a_drain_times_over_draws_and_checks_each_time() {
    let mut w = showcase_caster(builtin(), "wizard");
    let before = w.state.player().stats.score(Stat::Strength);
    let effect = MishapEffect::Drain {
        stat: Some(Stat::Strength),
        points: 1,
        difficulty: 1000,
        times: 2,
    };
    let events = befalls(&mut w, effect);
    let drained = (events.iter())
        .filter(|e| matches!(e, Event::Drained { .. }))
        .count();
    assert_eq!(drained, 2, "two checks");
    assert_eq!(w.state.player().rare().drained[Stat::Strength], 2);
    assert_eq!(w.state.player().stats.score(Stat::Strength), before - 2);
}
