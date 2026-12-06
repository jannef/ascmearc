//! The gods' gifts (`world/faith/gifts.rs`; the priest and paladin design §3): a band of piety
//! reached with the player's own faith gives its gifts, and nothing given is taken back.

use crate::alignment::Score;
use crate::character::CharacterSpec;
use crate::content::{FaithId, Standing};
use crate::piety::Piety;
use crate::test_support::{CONTENT as BUILTIN, run};
use crate::world::*;

/// A good human warrior of the Mynster, whose score is `score`.
fn warrior_of_the_mynster(score: i32) -> (World, FaithId) {
    let spec: CharacterSpec = "human,male,warrior".parse().expect("a character");
    let mut w =
        World::with_character(BUILTIN.clone(), "showcase", Some(7), Some(&spec)).expect("world");
    w.player_mut().alignment = Some(Score::new(500));
    let mynster = w.content().faiths().id("mynster").expect("the Mynster");
    w.player_mut().faith = Some(mynster);
    w.state.progress.piety.insert(mynster, Piety::new(score));
    (w, mynster)
}

/// The least score of `standing`.
fn from(w: &World, standing: Standing) -> i32 {
    w.content().piety().expect("piety").band(standing).from
}

fn holds(w: &World, talent: &str) -> bool {
    w.state.player().talents.holds(talent, None)
}

#[test]
fn rising_to_blessed_with_the_mynster_gives_smite() {
    let (mut w, mynster) = warrior_of_the_mynster(0);
    let below = from(&w, Standing::Blessed) - 1;
    w.state.progress.piety.insert(mynster, Piety::new(below));
    assert!(!holds(&w, "smite"));
    w.please_god(mynster, |_| 1, None);
    assert!(holds(&w, "smite"));
}

#[test]
fn piety_dev_gives_the_gifts_below_it() {
    let (mut w, mynster) = warrior_of_the_mynster(0);
    let blessed = from(&w, Standing::Blessed);
    run(&mut w, &format!("piety:{blessed}"));
    let gifts = w.content().faith(mynster).gifts.clone();
    assert!(!gifts.is_empty());
    for gift in gifts {
        let reached = !crate::content::PietyRules::rises(Standing::Blessed, gift.standing);
        assert_eq!(holds(&w, &gift.talent), reached, "{}", gift.talent);
    }
}

#[test]
fn a_gift_is_kept_when_piety_falls() {
    let (mut w, mynster) = warrior_of_the_mynster(0);
    let blessed = from(&w, Standing::Blessed);
    run(&mut w, &format!("piety:{blessed}"));
    assert!(holds(&w, "smite"));
    w.pay_piety(mynster, blessed + 100);
    assert!(holds(&w, "smite"));
}
