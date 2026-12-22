//! The crafts' checks rigged for their tests: a craft draws its check at the end of its
//! work (`work.rs`), not as it starts, so its natural roll is rigged at that second
//! ([`crate::test_support::rig_all_at`]), and a test names the margin it wants, not a roll.

use crate::combat::roll_natural;
use crate::stats::{PerStat, Stats};
use crate::test_support::{Scene, outfit, rig_all_at};
use crate::world::World;

/// The player carries nothing and has 1000 hit points.
pub(super) fn bare(w: &mut World) {
    w.player_mut().hp = 1000;
    w.edit_player().hp_base = 1000;
    outfit(w, w.state.player, []);
}

/// A run of `bench` on `seed`, at `k` a kobold in sight or no one: the player a human commoner
/// with 1000 hit points and every score 10 (a modifier of 0), carrying nothing.
pub(super) fn at_bench(bench: Scene, kobold: bool, seed: u64) -> World {
    let k = if kobold { "creature = \"kobold\"" } else { "" };
    let bench = bench.legend('k', k).character("human,commoner").seed(seed);
    let mut w = bench.world();
    bare(&mut w);
    w.edit_player().stats = Stats::new(PerStat::splat(10), PerStat::splat(10));
    // Lower scores lower the maximums, which the next action would cut these to.
    w.keep_hp_within_max(w.state.player);
    w.keep_mana_within_max(w.state.player);
    w.keep_resources_within_max(w.state.player);
    w
}

/// The natural roll a check with `modifier` against `against` comes to `margin` on
/// (`check::margin`). Panics when no roll of two dice does.
pub(super) fn natural_for(margin: i32, modifier: i32, against: i32) -> i32 {
    let natural = margin + against - modifier;
    assert!(
        (2..=24).contains(&natural),
        "no natural roll comes to margin {margin} with {modifier} against {against}: {natural}"
    );
    natural
}

/// Rigs the next draws of `label`, made `after` seconds from now (a work's end), to roll the
/// natural rolls `naturals` in turn: a check each.
pub(super) fn rig_naturals<const N: usize>(
    w: &mut World,
    after: u64,
    label: &str,
    naturals: [i32; N],
) {
    let at = w.state.time.seconds() + after;
    rig_all_at(w, at, [label; N], |rngs| {
        (rngs.into_iter().zip(naturals)).all(|(mut r, n)| roll_natural(&mut r) == n)
    });
}

/// Rigs the next attempt of `craft` (Temper or Whittle) on the pack's stack at `item` to be
/// made at its check's edge (`made`) or failed by one: drawn as its ten minutes are up.
pub(super) fn rig_temper(w: &mut World, craft: super::temper::Craft, item: usize, made: bool) {
    let stack = w.state.player().inventory[item].clone();
    let (modifier, against) = w.temper_check(craft, &stack);
    let natural = natural_for(if made { 0 } else { -1 }, modifier, against);
    let seconds = w.craft_seconds(w.content.temper().seconds);
    rig_naturals(w, u64::from(seconds), "temper/check/player", [natural]);
}

/// The natural roll the check of recipe `recipe` made with `picks` comes to `margin` on, as the
/// player and the pack stand now (`craft_make::recipe_check_for_test`).
pub(super) fn recipe_natural(w: &World, recipe: &str, picks: &[Option<usize>], margin: i32) -> i32 {
    let (modifier, against) = super::craft_make::recipe_check_for_test(w, recipe, picks);
    natural_for(margin, modifier, against)
}

/// The seconds the work of recipe `recipe` takes the player (`fletch::fletcher_seconds`).
pub(super) fn recipe_seconds(w: &World, recipe: &str) -> u64 {
    let def = w
        .content
        .recipe(w.content.recipes().id(recipe).expect("recipe"));
    u64::from(super::fletch::fletcher_seconds(
        &w.content,
        w.state.player(),
        def,
    ))
}

/// Rigs the check of recipe `recipe` made with `picks`, drawn as its time is up, to come to
/// `margin`.
pub(super) fn rig_recipe(w: &mut World, recipe: &str, picks: &[Option<usize>], margin: i32) {
    let natural = recipe_natural(w, recipe, picks, margin);
    let after = recipe_seconds(w, recipe);
    rig_naturals(w, after, "craft/check/player", [natural]);
}
