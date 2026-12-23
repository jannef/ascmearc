//! Races' growth (`potential_percent`, `marks_percent` in
//! `data/races.toml`): a human's and a half-orc's training marks of a stat count
//! twice one time in four, other races' once; and potentials are multiplied at creation.

use super::stat_training::counted_marks;
use crate::content::StatUse;
use crate::rng::Rng;
use crate::stats::Stat;
use crate::test_support::{CONTENT, Scene, drawing, rigged_stream, scene};
use crate::world::*;

fn warrior(content: Scene, race: &str) -> World {
    content.character(&format!("{race},warrior")).world()
}

#[test]
fn a_mark_counts_once_a_whole_hundred_and_once_more_on_a_draw_under_the_rest() {
    for (percent, count, draws, marks) in [
        (125, 1, [(100, 24)].as_slice(), 2),
        (125, 1, [(100, 25)].as_slice(), 1),
        (125, 3, [(100, 0), (100, 99), (100, 24)].as_slice(), 5),
        (250, 2, [(100, 49), (100, 50)].as_slice(), 5),
    ] {
        let got = counted_marks(percent, count, &mut drawing("count", draws));
        assert_eq!(got, marks, "{count} at {percent} %, drawing {draws:?}");
    }
    // At whole hundreds, a plain race's, nothing is drawn.
    let still = Rng::stream(1, "count");
    for (percent, count, marks) in [(100, 50, 50), (200, 3, 6)] {
        let mut stream = still.clone();
        assert_eq!(counted_marks(percent, count, &mut stream), marks);
        assert_eq!(stream, still, "{percent} %");
    }
}

/// A stat, and one way a mark of it is gained.
type Way = (Stat, fn(&mut World));

/// The marks of `stat` that `gain` gives the player, the draw for a second count of the mark
/// rigged to `twice`.
fn gained(race: &str, (stat, gain): Way, twice: bool) -> i32 {
    let mut w = warrior(scene("###\n#@#\n###"), race);
    let before = w.state.player().rare().stat_marks[stat];
    w.state.training = rigged_stream("training", |r| r.chance(25) == twice);
    gain(&mut w);
    w.state.player().rare().stat_marks[stat] - before
}

#[test]
fn a_mark_counts_the_races_way_however_it_is_gained() {
    let ways: [Way; 3] = [
        (Stat::Intelligence, |w| w.train_stat(StatUse::Identified)),
        (Stat::Strength, |w| {
            w.train_stat_times(StatUse::Drank, Some(Stat::Strength), 1);
        }),
        // A corpse's, a craving's, a mishap's.
        (Stat::Presence, |w| w.gain_stat_marks(Stat::Presence, 1)),
    ];
    for way in ways {
        for race in ["human", "half_orc"] {
            assert_eq!(gained(race, way, true), 2, "{race}, {:?}", way.0);
            assert_eq!(gained(race, way, false), 1, "{race}, {:?}", way.0);
        }
        assert_eq!(gained("dwarf", way, true), 1, "a dwarf, {:?}", way.0);
    }
}

#[test]
fn a_new_characters_potentials_grow_by_their_races_percents() {
    let ungrown = || {
        scene("###\n#@#\n###").rewrite("races", |text| {
            let plain = text.lines().filter(|l| !l.starts_with("potential_percent"));
            plain.map(|l| format!("{l}\n")).collect()
        })
    };
    for race in ["human", "half_orc", "half_elf", "dwarf"] {
        let grown = warrior(scene("###\n#@#\n###"), race);
        let plain = warrior(ungrown(), race);
        let percent = CONTENT.race(race).expect("a race").potential_percent;
        for stat in Stat::ALL {
            let [grown, plain] = [&grown, &plain].map(|w| w.state.player().stats.potential(stat));
            assert_eq!(grown > plain, percent[stat] > 100, "{race} {stat:?}");
            assert!(grown >= plain, "{race} {stat:?}");
        }
    }
}
