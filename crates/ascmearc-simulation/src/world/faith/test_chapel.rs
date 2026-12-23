//! The faith tests' chapel: one altar, a believer beside it, and what a prayer there comes to.

use super::pray::Strain;
use crate::alignment::Score;
use crate::content::{FaithId, OutcomeDef, OutcomeTier};
use crate::piety::Piety;
use crate::test_support::{Scene, english_of, peek, profess, said, scene};
use crate::world::*;

/// The [`chapel`]'s altar.
pub(in crate::world) const ALTAR: Pos = Pos::new(5, 2);

/// A chapel with one altar at [`ALTAR`], written `altar` (a legend entry's fields), the player
/// beside it at (4, 3).
pub(in crate::world) fn chapel(altar: &str) -> Scene {
    scene(
        "
###########
#.........#
#....A....#
#...@.....#
#.........#
###########",
    )
    .legend('A', altar)
}

/// An altar of `side`, unnamed (`unaligned`: an old altar).
pub(super) fn side(side: &str) -> String {
    format!("terrain = \"altar\", side = \"{side}\"")
}

/// An altar of faith `faith` (a prayer is answered only at one's own faith's).
pub(super) fn own(faith: &str) -> String {
    format!("terrain = \"altar\", faith = \"{faith}\"")
}

/// The [`chapel`] with its altar written `altar`, and a human `class` of `faith` beside it, as
/// [`believer_in`] makes them.
pub(super) fn believer(altar: &str, class: &str, faith: &str, piety: i32) -> World {
    believer_in(chapel(altar), class, faith, piety)
}

/// A human `class` of faith `faith` in `chapel`, at Neutral with `piety` with it, hard to kill,
/// with nothing to pray for and no strain.
pub(super) fn believer_in(chapel: Scene, class: &str, faith: &str, piety: i32) -> World {
    let mut w = chapel.character(&format!("human,{class}")).world();
    profess(&mut w, faith);
    let content = w.content.clone();
    let me = w.player_mut();
    me.rare_mut().alignment = Some(Score::new(0));
    me.edit(&content).hp_base = 1000;
    (me.hp, me.mana) = (me.max_hp(), me.max_mana());
    w.state.progress.prayer = None;
    devout(&mut w, piety);
    w
}

pub(super) fn faith(w: &World, id: &str) -> FaithId {
    w.content.faiths().id(id).expect("a faith")
}

/// The id of the player's faith.
pub(super) fn faith_of(w: &World) -> Option<&str> {
    let own = w.state.player().rare().faith;
    own.map(|f| w.content.faith(f).id.as_str())
}

/// The player's piety with their own faith set to `value`.
pub(super) fn devout(w: &mut World, value: i32) {
    let faith = w.state.player().rare().faith.expect("a faith");
    w.state.progress.piety.insert(faith, Piety::new(value));
}

/// The player's piety with their own faith now.
pub(super) fn piety(w: &World) -> i32 {
    w.piety_score(w.state.player().rare().faith.expect("a faith"))
}

/// Prays once; returns the seconds it took.
pub(super) fn pray(w: &mut World) -> u64 {
    let before = w.state.time;
    w.apply(&Action::Pray);
    w.state.time.since(before).as_seconds()
}

/// The player hurt to half their hit points: something to pray for.
pub(super) fn hurt(w: &mut World) {
    let max = w.state.player().max_hp();
    w.player_mut().hp = max / 2;
}

pub(super) fn healed(w: &World) -> bool {
    let me = w.state.player();
    me.hp == me.max_hp()
}

/// The player's strain set to `value` now.
pub(super) fn strained(w: &mut World, value: u16) {
    w.state.progress.prayer = Some(Strain {
        value,
        at: w.state.time,
        pace: None,
    });
}

/// What Pray says of the altar beside the player.
pub(super) fn place_text(w: &World) -> Option<String> {
    (w.perception().pray_place()).map(|m| english_of(w.content(), &m))
}

/// The outcome of `tier` the next wrath of `trigger` (its stream's word) draws, mirrored.
pub(super) fn next_wrath(w: &World, trigger: &str, tier: OutcomeTier) -> OutcomeDef {
    let table = w.content().divine_wrath().expect("the wrath table");
    let rows: Vec<&OutcomeDef> = (table.outcomes.iter()).filter(|o| o.tier == tier).collect();
    let n = w.state.progress.wrath;
    let mut mirror = peek(w, &format!("wrath/{trigger}/{n}"));
    (*mirror.weighted(&rows, |o| o.weight).expect("a row")).clone()
}

/// Whether the log says a line of `outcome` (its message, or what it says when it found nothing).
pub(super) fn befell(w: &World, outcome: &OutcomeDef) -> bool {
    let lines = said(w);
    (outcome.messages.iter().chain(&outcome.otherwise)).any(|m| lines.contains(m))
}
