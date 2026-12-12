//! The gods' gifts (`world/faith/gifts.rs`; the priest and paladin design §3): a band of piety
//! reached with the player's own faith gives its gifts, and nothing given is taken back.

use crate::alignment::Alignment;
use crate::alignment::Score;
use crate::character::CharacterSpec;
use crate::content::{Altar, FaithId, Standing};
use crate::piety::Piety;
use crate::test_support::{CONTENT as BUILTIN, run};
use crate::world::*;

/// A good human warrior of the Mynster, whose score is `score`.
fn warrior_of_the_mynster(score: i32) -> (World, FaithId) {
    let spec: CharacterSpec = "human,male,warrior".parse().expect("a character");
    let mut w =
        World::with_character(BUILTIN.clone(), "showcase", Some(7), Some(&spec)).expect("world");
    w.player_mut().rare_mut().alignment = Some(Score::new(500));
    let mynster = w.content().faiths().id("mynster").expect("the Mynster");
    w.player_mut().rare_mut().faith = Some(mynster);
    w.state.progress.piety.insert(mynster, Piety::new(score));
    (w, mynster)
}

/// The least score of `standing`.
fn from(w: &World, standing: Standing) -> i32 {
    w.content().piety().expect("piety").band(standing).from
}

fn holds(w: &World, talent: &str) -> bool {
    w.state.player().rare().talents.holds(talent, None)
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

// The Howl (the stages design §3.1, #3214): Rage when taken up, then a stage of it at favoured,
// blessed and exalted; open to every race.

/// A faithless `race` warrior, as they start.
fn faithless(race: &str) -> World {
    let spec: CharacterSpec = format!("{race},male,warrior").parse().expect("a character");
    World::with_character(BUILTIN.clone(), "showcase", Some(7), Some(&spec)).expect("world")
}

fn howl(w: &World) -> FaithId {
    w.content().faiths().id("howl").expect("the Howl")
}

/// The Howl's altar.
fn howls_altar(w: &World) -> Altar {
    Altar {
        faith: Some(howl(w)),
        ..Altar::of(Alignment::Evil)
    }
}

/// The player's stages of the rage.
fn stages(w: &World) -> u16 {
    let rage = w.content().resource_id("rage").expect("rage");
    w.state.player().rage_stages(w.content(), rage)
}

#[test]
fn taking_up_the_howl_gives_rage() {
    let mut w = faithless("half_orc");
    assert!(!holds(&w, "rage"));
    let altar = howls_altar(&w);
    w.convert(howl(&w), &altar);
    assert!(holds(&w, "rage"));
}

#[test]
fn the_howls_favoured_gift_adds_a_stage() {
    let mut w = faithless("half_orc");
    let (howl, altar) = (howl(&w), howls_altar(&w));
    w.convert(howl, &altar);
    assert_eq!(stages(&w), 1);
    let below = from(&w, Standing::Favoured) - 1;
    w.state.progress.piety.insert(howl, Piety::new(below));
    w.please_god(howl, |_| 1, None);
    assert_eq!(stages(&w), 2);
}

#[test]
fn the_howl_takes_an_elf() {
    let mut w = faithless("elf");
    let altar = howls_altar(&w);
    w.take_up(altar);
    assert_eq!(w.state.player().rare().faith, Some(howl(&w)));
}

#[test]
fn the_rage_ability_is_rages_own_talent() {
    // The Howl's stages carry the Rage effect too; the ability's name, words and cost stay Rage's.
    let active = BUILTIN.class_active(crate::content::ClassActive::Rage);
    assert_eq!(active.map(|d| d.id.as_str()), Some("rage"));
}
