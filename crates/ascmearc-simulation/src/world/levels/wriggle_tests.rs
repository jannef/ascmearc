//! Wriggling past (`wriggle.rs`): a step into a creature that keeps its post is a refusal
//! untrained and an automatic Escape artist check trained.

use crate::geom::{Dir, Pos};
use crate::stats::{PerStat, Stat, Stats};
use crate::test_support::{actor_at, refuses, rig_check, scene, skill_marks, times_said, trained};
use crate::world::people::talk::Refusal;
use crate::world::*;

const POST: Pos = Pos::new(3, 1);

/// The player at Dexterity 14, trained in Escape artist at `skill`, and a shopkeeper keeping its
/// post east of them.
fn world(skill: Option<u8>) -> (World, ActorId) {
    let mut w = scene("#########\n#.@s....#\n#.......#\n#########\n")
        .legend('s', "creature = \"shopkeeper\"")
        .world();
    let mut scores = PerStat::splat(10);
    scores[Stat::Dexterity] = 14;
    w.edit_player().stats = Stats::new(scores, PerStat::splat(40));
    trained(&mut w, "escape_artist", skill);
    let keeper = actor_at(&w, POST.x, POST.y);
    (w, keeper)
}

#[test]
fn untrained_the_refusal_stands_and_takes_no_time() {
    let (mut w, _) = world(None);
    refuses(&mut w, "move:E", "The shopkeeper doesn't budge.");
}

#[test]
fn the_other_refusals_stand_for_the_trained() {
    let (mut w, keeper) = world(Some(200));
    assert_eq!(w.refusal(keeper), Some(Refusal::Budge));
    assert!(matches!(
        w.wriggle(keeper, Refusal::Water, POST, true),
        super::wriggle::Wriggled::No
    ));
}

#[test]
fn a_try_is_dexterity_and_escape_artist_against_the_tuning_and_the_creatures_nerve() {
    let start = Pos::new(2, 1);
    for (made, line) in [
        (true, "You wriggle past the shopkeeper."),
        (
            false,
            "You try to wriggle past the shopkeeper, but it is in the way.",
        ),
    ] {
        let (mut w, keeper) = world(Some(100));
        let content = w.content().clone();
        let me = w.state.player();
        let points = me.skill_effect(&content, crate::skills::Effect::Escape);
        let modifier = me.check_modifier(&content, Stat::Dexterity) + points;
        let nerve = w.state.actors[&keeper].check_modifier(&content, Stat::Willpower);
        let against = content.tuning().wriggle.difficulty + nerve;
        let label = format!("wriggle/{}", w.state.actors.key(keeper));
        rig_check(&mut w, &label, modifier, against, made);
        let price = w.step_price_at(w.state.player, POST, false);
        let out = w.apply(&Action::Move(Dir::E));
        let (me, them) = if made { (POST, start) } else { (start, POST) };
        assert_eq!(w.player_pos(), me, "made: {made}");
        assert_eq!(w.state.actors[&keeper].pos, them, "made: {made}");
        let took = u64::try_from(price / 1000).expect("a price");
        assert_eq!(out.elapsed, Duration::seconds(took), "a step's price");
        assert_eq!(times_said(&w, line), 1, "{line}");
    }
}

#[test]
fn a_try_marks_escape_artist() {
    // Not as an action: a turn's end would spend the marks on a skill roll.
    let (mut w, keeper) = world(Some(100));
    w.wriggle(keeper, Refusal::Budge, POST, true);
    assert!(skill_marks(&w, "escape_artist") > Some(0));
}
