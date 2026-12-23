//! The ratfolk craving's rows from 50 to 400 (`world/character/craving.rs`): each at
//! its exact count; the stance floor (refused, settled) and the shift (`Actor::fought_as`);
//! hunger's harm doubled from 100; the softeners stripped there for good, and Sustenance doing
//! nothing; never Bloated and immune to disease from 200; immune to poison from 400; the loader's
//! refusals.

use super::craving_tests::*;
use crate::content::{CombatStance, Sign};
use crate::hunger::Hunger;
use crate::magic::{Affix, Magic, Rarity};
use crate::stats::Stat;
use crate::test_support::{
    Scene, draws, pace_with, refused_files, refuses, rig, run, said, set_nutrition,
};
use crate::world::*;

/// Crosses the row at `count`: the count one short, then one kobold eaten.
pub(super) fn cross(w: &mut World, count: u32) {
    set_eaten(w, count - 1);
    eat(w, "kobold");
}

fn hunger(w: &World) -> Hunger {
    w.perception().own_hunger().expect("the player hungers")
}

/// A ratfolk who has crossed every row up to `count`, in order.
pub(super) fn ratfolk_at(count: u32) -> World {
    crossed(ratfolk(), count)
}

/// `w`'s ratfolk carried across every row up to `count`, in order.
fn crossed(mut w: World, count: u32) -> World {
    for row in [10, 25, 50, 100, 200, 300, 400]
        .into_iter()
        .filter(|&r| r <= count)
    {
        cross(&mut w, row);
    }
    w
}

/// A ring of `affix` (`value`), identified, worn by the player.
fn wear_ring(w: &mut World, affix: &str, value: i32) {
    let content = w.content().clone();
    let magic = Magic {
        rarity: Rarity::Magic,
        level: 1,
        affixes: vec![Affix {
            id: affix.into(),
            tier: 1,
            value,
        }],
        name: None,
        identified: true,
        carried: 0,
        curse_known: false,
        unique: None,
    };
    let ring = content.object_id("gold_ring").expect("a ring");
    let me = w.player_mut();
    me.edit(&content)
        .inventory
        .push(Stack::with_magic(ring, 1, magic), &content);
    let item = me.inventory.len() - 1;
    let slot = content.slot_id("left_ring").expect("a ring slot");
    let taken = crate::equipment::slots_taken(&content, me.inventory[item].object, slot);
    me.edit(&content).inventory.put_on(&taken, item, &content);
}

/// The stance held settles on the row's floor, said once.
#[test]
fn a_rows_floor_settles_the_stance_held_below_it() {
    use CombatStance::*;
    for (count, held, settled, line) in [
        (50, Coward, Defensive, "You cannot bring yourself to cower."),
        (
            200,
            Defensive,
            Neutral,
            "You cannot bring yourself to hold back.",
        ),
        (
            300,
            Neutral,
            Aggressive,
            "Your hands know only one way now.",
        ),
    ] {
        let mut w = ratfolk();
        w.player_mut().stance = held;
        cross(&mut w, count);
        assert_eq!(w.state.player().stance, settled, "{count}");
        assert_eq!(times_said(&w, line), 1, "{count}");
        // One held at or above the floor stays as it is.
        let mut bold = ratfolk();
        bold.player_mut().stance = Aggressive;
        cross(&mut bold, count);
        assert_eq!(bold.state.player().stance, Aggressive);
        assert_eq!(times_said(&bold, line), 0, "{count}");
    }
}

#[test]
fn a_stance_below_the_floor_is_refused_and_one_on_it_is_not() {
    let cower = "The craving will not let you cower.";
    let hold_back = "The craving will not let you hold back.";
    let one_way = "You know only one way to fight now.";
    for (count, refused, allowed) in [
        (50, vec![("coward", cower)], Some("defensive")),
        (
            200,
            vec![("coward", cower), ("defensive", hold_back)],
            Some("neutral"),
        ),
        (
            300,
            vec![("neutral", one_way), ("aggressive", one_way)],
            None,
        ),
    ] {
        let mut w = ratfolk_at(count);
        for (stance, line) in refused {
            refuses(&mut w, format!("stance:{stance}"), line);
        }
        if let Some(stance) = allowed {
            run(&mut w, &format!("stance:aggressive stance:{stance}"));
            assert_eq!(w.state.player().stance.to_string(), stance, "at {count}");
        }
    }
    let mut h = human();
    run(&mut h, "stance:coward");
    assert_eq!(h.state.player().stance, CombatStance::Coward);
}

#[test]
fn from_fifty_every_stance_fights_as_the_next_more_aggressive() {
    use CombatStance::*;
    let mut w = ratfolk_at(25);
    let content = w.content().clone();
    let fought = |w: &mut World, held| {
        w.player_mut().stance = held;
        w.state.player().fought_as(&content)
    };
    for held in [Coward, Defensive, Neutral, Aggressive, Frenzy] {
        assert_eq!(fought(&mut w, held), held, "before 50");
    }
    cross(&mut w, 50);
    let shifted = [
        (Coward, Defensive),
        (Defensive, Neutral),
        (Neutral, Aggressive),
        (Aggressive, Aggressive),
        (Frenzy, Frenzy),
    ];
    for (held, read) in shifted {
        assert_eq!(fought(&mut w, held), read, "{held:?}");
    }
    // A Defensive ratfolk gets no defence from it: their Defence is the one they would have
    // holding Neutral without the shift.
    w.player_mut().stance = Defensive;
    let defensive = w.perception().own_defence();
    w.player_forgets("craving_unleashed");
    w.player_mut().stance = Neutral;
    assert_eq!(defensive, w.perception().own_defence());
    w.player_mut().stance = Defensive;
    assert_ne!(
        defensive,
        w.perception().own_defence(),
        "a stance's Defence is a real one"
    );
    w.player_takes("craving_unleashed", None);
    // What the player sees stays the stance held.
    w.player_mut().stance = Defensive;
    assert_eq!(w.perception().own_stance(), Defensive);
}

/// How much Weak takes off `who`'s Strength and Dexterity (and Toughness, which it spares).
fn weak_takes(mut who: World) -> (i32, i32, i32) {
    set_nutrition(&mut who, 3000);
    let fed = who.perception().own_scores();
    set_nutrition(&mut who, 500);
    assert_eq!(hunger(&who), Hunger::Weak);
    let weak = who.perception().own_scores();
    let lost = |s: Stat| i32::from(fed[s]) - i32::from(weak[s]);
    (
        lost(Stat::Strength),
        lost(Stat::Dexterity),
        lost(Stat::Toughness),
    )
}

#[test]
fn from_a_hundred_weak_takes_two_strength_and_dexterity() {
    let w = crossed(world_of(&pantry(), "ratfolk,thief"), 100);
    assert_eq!(weak_takes(w), (2, 2, 0));
}

#[test]
fn before_a_hundred_and_for_a_human_weak_takes_one() {
    let before = crossed(world_of(&pantry(), "ratfolk,thief"), 50);
    assert_eq!(weak_takes(before), (1, 1, 0));
    assert_eq!(weak_takes(world_of(&pantry(), "human,thief")), (1, 1, 0));
}

#[test]
fn from_a_hundred_fainting_at_half_is_fainting_every_turn() {
    // Each turn, whatever the draw: the chance's own is never below 100.
    let files = pantry().edit("hunger", "chance = 5", "chance = 50");
    let mut w = crossed(world_of(&files, "ratfolk,thief"), 100);
    let mut h = world_of(&files, "human,thief");
    for who in [&mut w, &mut h] {
        set_nutrition(who, 200);
        assert_eq!(hunger(who), Hunger::Fainting);
        rig(who, "hunger/faint/player", |r| r.below(100) == 99);
        who.apply(&Action::Wait);
    }
    assert_eq!(times_said(&w, "You faint from hunger."), 1);
    assert_eq!(times_said(&h, "You faint from hunger."), 0);
}

#[test]
fn from_a_hundred_starving_takes_two_hit_points_a_tick() {
    let starved = |mut w: World| {
        set_nutrition(&mut w, -1);
        let tick = u64::from(w.content().hunger().starve.seconds);
        w.digest(w.state.player, tick).0
    };
    assert_eq!(starved(ratfolk_at(100)), 2);
    assert_eq!(starved(human()), 1);
}

#[test]
fn from_a_hundred_bloated_is_unchanged() {
    // Bloated's slowness is overeating, not hunger.
    let mut w = ratfolk_at(100);
    set_nutrition(&mut w, 6000);
    assert_eq!(hunger(&w), Hunger::Bloated);
    assert_eq!(w.bloated(w.state.player, 100), 125);
}

/// A ratfolk thief born under the wood (Evergreen, a sign's gift) holding Lean and Long fast,
/// at 99 sapients eaten.
fn softened() -> World {
    let mut w = ratfolk_at(50);
    crate::test_support::born_under(
        &mut w,
        Some(Sign {
            animal: "salamander".into(),
            element: "wood".into(),
        }),
    );
    w.player_takes("lean", None);
    w.player_takes("long_fast", None);
    w
}

#[test]
fn a_ratfolk_with_no_softener_hears_only_the_row() {
    let mut w = ratfolk_at(50);
    cross(&mut w, 100);
    assert_eq!(
        times_said(&w, "Nothing shields you from hunger any more."),
        0
    );
    assert!(w.state.progress.stripped.is_empty());
    // One who wears Sustenance hears that nothing shields them.
    let mut worn = ratfolk_at(50);
    wear_ring(&mut worn, "of_sustenance", 10);
    cross(&mut worn, 100);
    assert_eq!(
        times_said(&worn, "Nothing shields you from hunger any more."),
        1
    );
}

#[test]
fn from_two_hundred_never_bloated_and_never_diseased() {
    let mut w = ratfolk_at(200);
    set_nutrition(&mut w, 5400);
    let corpse = (w.content().object_id("kobold_corpse")).expect("a corpse");
    let (here, now) = (w.player_pos(), w.time());
    w.state
        .current_mut()
        .set_pile(here, vec![Stack::corpse(corpse, now)]);
    w.apply(&Action::Eat(crate::action::Meal::Floor(0)));
    assert_ne!(hunger(&w), Hunger::Bloated);
    assert!(w.state.player().rare().satiation.expect("fed").nutrition < 5500);
    // A disease exposure: no check, nothing caught.
    let disease = w.content().disease_ids().next().expect("a disease").0;
    let player = w.state.player;
    let rng = draws(&w);
    assert!(!w.expose(player, disease, None));
    assert_eq!(draws(&w), rng, "nothing rolled");
}

#[test]
fn from_four_hundred_poison_does_nothing() {
    let mut w = ratfolk_at(400);
    let mut h = human();
    let content = w.content().clone();
    let poison = content.damage_type_id("poison");
    let poisoned = content.status_id("poisoned").expect("poisoned");
    let resist = |w: &World| w.state.player().resistances(&content, None).get(poison);
    assert_eq!(resist(&w), crate::damage::IMMUNE);
    assert!(resist(&h) < crate::damage::IMMUNE);
    for who in [&mut w, &mut h] {
        let player = who.state.player;
        who.afflict(player, poisoned, 3, None, &mut Vec::new());
    }
    assert!(!w.state.player().effects.has(poisoned), "refused");
    assert!(h.state.player().effects.has(poisoned));
}

#[test]
fn hunger_harm_scales_and_keeps_at_least_the_data() {
    let mods = |more| crate::talent::HungerMods {
        hunger_harm: more,
        ..Default::default()
    };
    assert_eq!(mods(100).harm(-1), -2);
    assert_eq!(mods(100).harm(5), 10);
    assert_eq!(mods(0).harm(5), 5);
    assert_eq!(mods(-60).harm(1), 1, "never below the data's own 1");
    assert_eq!(mods(100).harm(0), 0);
    assert!(mods(-1).softens() && !mods(100).softens());
}

#[test]
fn the_floor_is_a_reason_the_stance_menu_gives() {
    let at = |count: u32, stance: CombatStance| {
        let w = ratfolk_at(count);
        w.state.player().stance_refusal(w.content(), stance)
    };
    assert_eq!(at(50, CombatStance::Coward), Some(StanceRefusal::Craving));
    assert_eq!(
        at(200, CombatStance::Defensive),
        Some(StanceRefusal::Craving)
    );
    assert_eq!(at(200, CombatStance::Neutral), None);
    assert_eq!(at(300, CombatStance::Neutral), Some(StanceRefusal::OneWay));
}

/// The craving's files with a martial stance (`zephyr`) and the talent that teaches it.
fn with_zephyr() -> Scene {
    let stances = crate::content::ContentFiles::builtin().table_text("stances");
    let stance = "\n[[stance]]\nid = \"zephyr\"\nname = \"Zephyr stance\"\n";
    pantry()
        .file("data/stances.toml", &format!("{stances}{stance}"))
        .file(
            "data/talents/zephyr_stance.toml",
            "[[talent]]\nid = \"zephyr_stance\"\nname = \"Zephyr stance\"\ntree = \"finesse\"\n\
         description = \"You know the zephyr stance.\"\n\
         effects = [{ kind = \"stance\", stance = \"zephyr\" }]\nsystems = [\"stances\"]\n",
        )
}

#[test]
fn the_floor_ranks_a_martial_stance_as_neutral() {
    let mut w = crossed(world_of(&with_zephyr(), "ratfolk,thief"), 200);
    w.player_takes("zephyr_stance", None);
    let zephyr = w.content().stances().find("zephyr").expect("zephyr");
    let refusal = w.state.player().stance_refusal(w.content(), zephyr);
    assert_eq!(refusal, None, "a Neutral floor allows it");
    w.player_mut().stance = zephyr;
    cross(&mut w, 300);
    assert_eq!(w.state.player().stance, CombatStance::Aggressive);
}

/// The softeners a ratfolk may hold, the sign's among them.
const SOFTENERS: [&str; 3] = ["evergreen", "lean", "long_fast"];

#[test]
fn at_a_hundred_the_softeners_are_stripped_each_by_name() {
    let mut w = softened();
    assert!(SOFTENERS.iter().all(|id| holds(&w, id)));
    // The body's pace at +30 % −15 % −15 %.
    assert_eq!(w.hunger_percent(), pace_with(&w, 0));
    cross(&mut w, 100);
    let lines = said(&w);
    let at = (lines.iter())
        .position(|l| l.starts_with("Hunger has you by the throat"))
        .expect("the row's message");
    assert_eq!(
        lines[at + 1..at + 5],
        [
            "The craving takes Evergreen from you.",
            "The craving takes Lean from you.",
            "The craving takes Long fast from you.",
            "Nothing shields you from hunger any more.",
        ]
    );
    assert!(!SOFTENERS.iter().any(|id| holds(&w, id)));
    assert_eq!(w.hunger_percent(), pace_with(&w, 40));
    let rows = crate::dump::layer_rows(&w, crate::dump::Layer::Progress);
    let row = "laws broken: ate 100 sapient, summoned 0 fiend; craving 4 thresholds, stripped \
               evergreen, lean, long_fast";
    assert!(rows.iter().any(|r| r == row), "{rows:?}");
}

#[test]
fn what_the_craving_stripped_is_never_had_again() {
    let mut w = softened();
    cross(&mut w, 100);
    // Never picked.
    let content = w.content().clone();
    let lean = content.talents().id("lean").expect("lean");
    let lean = content.talents().get(lean);
    let why = crate::talent::may_take(&content, &w.candidate(), lean, None).expect_err("refused");
    assert_eq!(why, crate::talent::Refusal::Stripped);
    let words = why.words(&content, crate::lang::Arg::text("Lean"));
    assert_eq!(
        crate::test_support::english_of(&content, &words),
        "The craving has taken this from you."
    );
    // Never given, nor granted back by the sign as a save is loaded.
    w.bestow(w.state.player, "lean", None);
    assert!(!holds(&w, "lean"));
    let saved = crate::save::encode(&w);
    let loaded = crate::save::decode(&saved, content).expect("loads");
    assert_eq!(loaded.state.progress.stripped, w.state.progress.stripped);
    assert!(!holds(&loaded, "evergreen"));
}

#[test]
fn from_a_hundred_a_ring_of_sustenance_does_nothing_and_one_of_hunger_bites() {
    // Against a human's, by the affix.
    for (affix, value, theirs, humans) in
        [("of_sustenance", 10, 40, -10), ("of_hunger", 20, 60, 20)]
    {
        for (mut w, percent) in [(ratfolk_at(100), theirs), (human(), humans)] {
            wear_ring(&mut w, affix, value);
            assert_eq!(w.hunger_percent(), pace_with(&w, percent), "{affix}");
        }
    }
}

#[test]
fn the_loader_refuses_an_immune_gift() {
    let text = r#"[[gift]]
id = "zz_immune"
name = "Immune"
kind = "boon"
tier = "lesser"
weight = 1
description = "x"
line = "x"
effects = [{ kind = "immune", to = "poison" }]
"#;
    refused_files(&[("data/profane/zz_immune.toml", text, "may not carry")]);
}
