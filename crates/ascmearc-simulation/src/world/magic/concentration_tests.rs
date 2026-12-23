//! Concentration's hold on mana: the pace and the pool by value, nothing untrained, the
//! pool's fifth, the maximum falling with the skill, and the `mana` marks: a chance a point spent.

use crate::character::CharacterSpec;
use crate::skills::Skills;
use crate::stats::{PerStat, Stats};
use crate::test_support::{CONTENT as BUILTIN, run, scene, skill_marks, trained};
use crate::world::*;

/// An elf wizard in the showcase, every score 14, trained in nothing but Concentration at
/// `value` (untrained with `None`), with a pool of `base` before Concentration, full.
fn wizard(value: Option<u8>, base: i32) -> World {
    wizard_with(BUILTIN.clone(), value, base)
}

/// [`wizard`] in `content`.
fn wizard_with(content: Arc<Content>, value: Option<u8>, base: i32) -> World {
    let spec: CharacterSpec = "elf,wizard".parse().expect("a character");
    let mut w =
        World::with_character(content.clone(), "showcase", Some(7), Some(&spec)).expect("world");
    let player = w.player_mut();
    player.edit(&content).stats = Stats::new(PerStat::splat(14), PerStat::splat(40));
    player.edit(&content).skills = Skills::default();
    // Every score 14 gives the three mental modifiers +2 each.
    player.edit(&content).mana_base = base - 6;
    trained(&mut w, "concentration", value);
    let max = w.state.player().max_mana();
    w.player_mut().mana = max;
    w
}

fn max(w: &World) -> i32 {
    w.state.player().max_mana()
}

#[test]
fn untrained_or_at_zero_it_gives_nothing() {
    for value in [None, Some(0)] {
        let w = wizard(value, 20);
        assert_eq!(max(&w), 20, "{value:?}");
        assert_eq!(w.mana_rate(w.player_id()), 100, "{value:?}");
    }
}

/// The built-in content with Concentration's `line` starting with `from` made `to`.
fn with_line(from: &str, to: &str) -> Arc<Content> {
    let edit = |text: &str| {
        if !text.contains("id = \"concentration\"") {
            return text.to_string();
        }
        let line = |l: &str| {
            if l.starts_with(from) {
                to.into()
            } else {
                l.to_string()
            }
        };
        text.lines().map(line).collect::<Vec<_>>().join("\n")
    };
    scene("").rewrite("skills", edit).content()
}

#[test]
fn the_skills_percent_is_added_to_the_pace() {
    let row = "  { effect = \"mana_regen\", curve = [[0, 0], [100, 50]] },";
    let content = with_line("  { effect = \"mana_regen\"", row);
    for (value, rate) in [(20, 110), (50, 125), (100, 150)] {
        let w = wizard_with(content.clone(), Some(value), 20);
        assert_eq!(w.mana_rate(w.player_id()), rate, "at {value}");
    }
}

#[test]
fn the_skill_deepens_the_pool_by_a_fifth_at_most_the_lasting_one_too() {
    let row = "  { effect = \"max_mana\", curve = [[0, 0], [100, 4]] },";
    let content = with_line("  { effect = \"max_mana\"", row);
    // (value, the pool without the skill, with it)
    for (value, base, pool) in [(50, 30, 32), (100, 30, 34), (100, 10, 12), (100, 4, 4)] {
        let w = wizard_with(content.clone(), Some(value), base);
        assert_eq!(max(&w), pool, "{base} at {value}");
        assert_eq!(w.state.player().lasting_max_mana(&w.content), pool);
    }
}

#[test]
fn mana_follows_the_maximum_down_when_the_skill_goes() {
    let mut w = wizard(Some(100), 30);
    assert!(w.state.player().mana > 30);
    trained(&mut w, "concentration", None);
    run(&mut w, "wait");
    assert_eq!(w.state.player().mana, 30);
}

fn sure_marks() -> Arc<Content> {
    with_line("mark = ", "mark = [{ on = \"mana\", chance = 100 }]")
}

#[test]
fn a_point_spent_marks_the_skill_only_when_it_is_trained() {
    for value in [Some(10), None] {
        let mut w = wizard_with(sure_marks(), value, 40);
        let player = w.player_id();
        assert!(w.pay_mana(player, 3));
        let marks = value.map(|_| 3);
        assert_eq!(skill_marks(&w, "concentration"), marks, "{value:?}");
    }
}

/// The training-stream draws the player's spend of what costs `base` makes beyond an untrained
/// wizard's (the Willpower mark's), and the cost paid.
fn concentration_draws(base: i32) -> (u32, i32) {
    let mut trained = wizard(Some(10), 40);
    let mut untrained = wizard(None, 40);
    let cost = trained.state.player().mana_cost(&trained.content, base);
    for w in [&mut trained, &mut untrained] {
        let player = w.player_id();
        assert!(w.spend_mana(player, base));
    }
    let mut stream = untrained.state.training.clone();
    let mut draws = 0;
    while stream != trained.state.training {
        assert!(draws < 1000, "the streams never meet");
        stream.next_u32();
        draws += 1;
    }
    (draws, cost)
}

#[test]
fn every_point_spent_is_its_own_draw() {
    for base in [1, 5, 12, 30] {
        let (draws, cost) = concentration_draws(base);
        assert_eq!(
            draws,
            u32::try_from(cost).expect("a cost"),
            "spending {base}"
        );
    }
}

#[test]
fn a_spend_of_nothing_marks_nothing() {
    let mut w = wizard(Some(10), 40);
    let before = w.state.training.clone();
    let player = w.player_id();
    assert!(w.spend_mana(player, 0));
    assert_eq!(w.state.training, before);
    assert_eq!(skill_marks(&w, "concentration"), Some(0));
}

#[test]
fn another_actors_spend_trains_nothing() {
    let mut w = wizard(Some(10), 40);
    let player = w.player_id();
    let other = *(w.state.actors.keys())
        .find(|&&id| id != player)
        .expect("a creature in the showcase");
    w.state.actors.get_mut(&other).expect("the creature").mana = 50;
    let before = w.state.training.clone();
    assert!(w.spend_mana(other, 20));
    assert_eq!(w.state.actors[&other].mana, 30);
    assert_eq!(w.state.training, before);
    assert_eq!(skill_marks(&w, "concentration"), Some(0));
}

#[test]
fn a_level_fills_what_it_deepens_too() {
    let mut w = wizard(Some(100), 20);
    let before = max(&w);
    assert_eq!(w.state.player().mana, before);
    let content = w.content.clone();
    w.player_mut().grow_mana_base(&content, 10);
    // More than the ten of the level: Concentration deepens them too, and all are filled.
    assert!(max(&w) > before + 10);
    assert_eq!(w.state.player().mana, max(&w));
}
