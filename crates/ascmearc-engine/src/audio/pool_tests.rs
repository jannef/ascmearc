//! The pool's rule, case by case (docs/design/audio.md §6.1), and the pool around it.

use super::pool::{Head, Newcomer, Pool, Sounding, Verdict, decide};
use proptest::prelude::*;

fn voice(group: u32, priority: u8, gain: f32, serial: u64) -> Sounding {
    Sounding {
        group,
        priority,
        gain,
        serial,
    }
}

fn newcomer(group: u32, instances: u8, priority: u8) -> Newcomer {
    Newcomer {
        group,
        instances,
        priority,
    }
}

/// The verdict among `voices`, named by their places in the slice.
fn verdict(voices: &[Sounding], limit: usize, newcomer: Newcomer) -> Verdict {
    decide(voices.iter().copied().enumerate(), limit, newcomer)
}

#[test]
fn there_is_room_under_the_limit_and_under_the_groups_instances() {
    let voices = [
        voice(1, 5, 1.0, 1),
        voice(1, 5, 1.0, 2),
        voice(2, 5, 1.0, 3),
    ];
    assert_eq!(verdict(&[], 1, newcomer(1, 1, 0)), Verdict::Room);
    assert_eq!(verdict(&voices, 4, newcomer(1, 3, 0)), Verdict::Room);
    assert_eq!(verdict(&voices, 4, newcomer(3, 1, 0)), Verdict::Room);
}

#[test]
fn a_group_at_its_instances_gives_up_one_of_its_own() {
    // The pool has room; the group has not. The other group's voice is weaker than all, and
    // is left alone.
    let voices = [
        voice(1, 5, 1.0, 1),
        voice(2, 0, 0.1, 2),
        voice(1, 5, 1.0, 3),
    ];
    assert_eq!(verdict(&voices, 24, newcomer(1, 2, 5)), Verdict::GiveWay(0));
}

#[test]
fn a_full_pool_gives_up_one_of_all() {
    let voices = [
        voice(1, 5, 1.0, 1),
        voice(2, 3, 1.0, 2),
        voice(3, 5, 1.0, 3),
    ];
    assert_eq!(verdict(&voices, 3, newcomer(4, 8, 5)), Verdict::GiveWay(1));
}

#[test]
fn the_lowest_priority_goes_then_the_quietest_then_the_oldest() {
    // Priority before everything.
    let voices = [
        voice(1, 4, 0.1, 1),
        voice(1, 3, 1.0, 9),
        voice(1, 4, 0.1, 2),
    ];
    assert_eq!(verdict(&voices, 3, newcomer(2, 8, 9)), Verdict::GiveWay(1));
    // Then the quietest.
    let voices = [
        voice(1, 3, 0.5, 1),
        voice(1, 3, 0.2, 9),
        voice(1, 3, 0.5, 2),
    ];
    assert_eq!(verdict(&voices, 3, newcomer(2, 8, 9)), Verdict::GiveWay(1));
    // Then the oldest, wherever it stands.
    let voices = [
        voice(1, 3, 0.5, 7),
        voice(1, 3, 0.5, 4),
        voice(1, 3, 0.5, 9),
    ];
    assert_eq!(verdict(&voices, 3, newcomer(2, 8, 9)), Verdict::GiveWay(1));
}

#[test]
fn a_newcomer_under_every_candidate_is_dropped_and_an_equal_one_is_not() {
    let voices = [voice(1, 5, 1.0, 1), voice(1, 6, 1.0, 2)];
    assert_eq!(verdict(&voices, 2, newcomer(2, 8, 4)), Verdict::Dropped);
    assert_eq!(verdict(&voices, 2, newcomer(2, 8, 5)), Verdict::GiveWay(0));
    assert_eq!(verdict(&voices, 2, newcomer(2, 8, 9)), Verdict::GiveWay(0));
    // The candidates are the group's alone when the group is full: a weaker voice elsewhere
    // does not save the newcomer.
    let voices = [voice(1, 5, 1.0, 1), voice(2, 0, 1.0, 2)];
    assert_eq!(verdict(&voices, 24, newcomer(1, 1, 4)), Verdict::Dropped);
}

#[test]
fn nothing_plays_with_no_instances_or_no_places() {
    assert_eq!(verdict(&[], 24, newcomer(1, 0, 9)), Verdict::Dropped);
    assert_eq!(verdict(&[], 0, newcomer(1, 1, 9)), Verdict::Dropped);
}

proptest! {
    /// The verdict is a function of the voices, not of the order they are looked at in: the
    /// same voice gives way however the caller's storage is arranged.
    #[test]
    fn the_verdict_does_not_depend_on_the_order(
        voices in prop::collection::vec((0u32..4, 0u8..4, 0u8..4), 0..12),
        limit in 0usize..12,
        group in 0u32..4,
        instances in 0u8..5,
        priority in 0u8..4,
        turn in 0usize..12,
    ) {
        // Serials are distinct, as a pool's are.
        let named = |voices: &[(u32, u8, u8)]| -> Vec<(usize, Sounding)> {
            voices.iter().enumerate()
                .map(|(serial, &(group, priority, gain))| {
                    (serial, voice(group, priority, f32::from(gain) * 0.25, serial as u64))
                })
                .collect()
        };
        let mut forward = named(&voices);
        let asked = newcomer(group, instances, priority);
        let first = decide(forward.iter().copied(), limit, asked);
        let turn = turn.min(forward.len());
        forward.rotate_left(turn);
        prop_assert_eq!(decide(forward.iter().copied(), limit, asked), first);
        forward.reverse();
        prop_assert_eq!(decide(forward.iter().copied(), limit, asked), first);
        // And it is the design's sentence, written out the slow way.
        let mut candidates: Vec<(usize, Sounding)> = named(&voices);
        let of_group = candidates.iter().filter(|(_, other)| other.group == group).count();
        let expected = if instances == 0 || limit == 0 {
            Verdict::Dropped
        } else if of_group < usize::from(instances) && candidates.len() < limit {
            Verdict::Room
        } else {
            if of_group >= usize::from(instances) {
                candidates.retain(|(_, other)| other.group == group);
            }
            if candidates.iter().all(|(_, other)| priority < other.priority) {
                Verdict::Dropped
            } else {
                let lowest = candidates.iter().map(|(_, other)| other.priority).min();
                candidates.retain(|(_, other)| Some(other.priority) == lowest);
                let quietest = candidates.iter().map(|(_, other)| other.gain).fold(9.0, f32::min);
                candidates.retain(|(_, other)| other.gain == quietest);
                let oldest = candidates.iter().map(|(_, other)| other.serial).min();
                candidates.retain(|(_, other)| Some(other.serial) == oldest);
                Verdict::GiveWay(candidates[0].0)
            }
        };
        prop_assert_eq!(first, expected);
    }
}

fn head(group: u32, priority: u8, gain: f32) -> Head {
    Head {
        group,
        priority,
        gain,
        bus: 0,
        left: 1.0,
        right: 0.0,
    }
}

#[test]
fn a_pool_sounds_nothing_until_it_has_a_limit_and_never_more_than_its_ceiling() {
    let mut pool: Pool<u32> = Pool::new(4);
    assert!(pool.admit(head(1, 5, 1.0), 8, 0, 10).is_none());
    pool.set_limit(100);
    assert_eq!(pool.limit(), 4);
}

#[test]
fn the_voice_that_gives_way_fades_and_keeps_its_place_until_it_has() {
    let mut pool: Pool<u32> = Pool::new(2);
    pool.set_limit(2);
    assert!(pool.admit(head(1, 5, 1.0), 8, 10, 4).is_some());
    assert!(pool.admit(head(2, 5, 0.5), 8, 20, 4).is_some());
    // Full: the quieter one gives way to the third, and all three hold a place.
    assert!(pool.admit(head(3, 5, 1.0), 8, 30, 4).is_some());
    assert_eq!(pool.voices().count(), 3);
    let leaving: Vec<u32> = (pool.voices().filter(|voice| voice.leaving()))
        .map(|voice| voice.body)
        .collect();
    assert_eq!(leaving, [20]);

    // Its fade is four frames, down a quarter each, and then it is gone.
    let voice = (pool.voices_mut().find(|voice| voice.leaving())).expect("the one leaving");
    assert!(!voice.gone());
    let fade: Vec<f32> = (0..4).map(|_| voice.fade()).collect();
    assert_eq!(fade, [0.75, 0.5, 0.25, 0.0]);
    assert!(voice.gone());
    // Told again, it keeps the fade it had.
    voice.leave(1000);
    assert!(voice.gone());
}

#[test]
fn a_voice_that_is_leaving_cannot_give_way_again() {
    let mut pool: Pool<u32> = Pool::new(2);
    pool.set_limit(2);
    pool.admit(head(1, 1, 1.0), 8, 10, 100);
    pool.admit(head(2, 5, 1.0), 8, 20, 100);
    // The weak one gives way to the third.
    pool.admit(head(3, 5, 1.0), 8, 30, 100);
    // The fourth finds two sounding (20 and 30): the older of those two goes, not 10 again.
    pool.admit(head(4, 5, 1.0), 8, 40, 100);
    let mut leaving: Vec<u32> = (pool.voices().filter(|voice| voice.leaving()))
        .map(|voice| voice.body)
        .collect();
    leaving.sort_unstable();
    assert_eq!(leaving, [10, 20]);
    // Four places, all held: a fifth has nowhere to go and is dropped, and nobody else is
    // told to go for it.
    assert!(pool.admit(head(5, 9, 1.0), 8, 50, 100).is_none());
    assert_eq!(pool.voices().filter(|voice| voice.leaving()).count(), 2);
}

#[test]
fn a_dropped_newcomer_disturbs_nobody() {
    let mut pool: Pool<u32> = Pool::new(2);
    pool.set_limit(1);
    pool.admit(head(1, 5, 1.0), 8, 10, 4);
    assert!(pool.admit(head(2, 4, 1.0), 8, 20, 4).is_none());
    assert_eq!(pool.voices().count(), 1);
    assert!(pool.voices().all(|voice| !voice.leaving()));
}

#[test]
fn a_lowered_limit_lets_the_voices_play_on_and_go_one_for_one() {
    let mut pool: Pool<u32> = Pool::new(4);
    pool.set_limit(4);
    for body in 0..4 {
        pool.admit(head(body, 5, 1.0), 8, body, 4);
    }
    pool.set_limit(2);
    assert!(pool.voices().all(|voice| !voice.leaving()));
    pool.admit(head(9, 5, 1.0), 8, 9, 4);
    assert_eq!(pool.voices().filter(|voice| voice.leaving()).count(), 1);
}

#[test]
fn the_places_are_filled_from_the_first_free_one() {
    let mut pool: Pool<u32> = Pool::new(2);
    pool.set_limit(2);
    pool.admit(head(1, 5, 1.0), 8, 10, 4);
    pool.admit(head(2, 5, 1.0), 8, 20, 4);
    pool.places()[0] = None;
    pool.admit(head(3, 5, 1.0), 8, 30, 4);
    let bodies: Vec<Option<u32>> = (pool.places().iter())
        .map(|place| place.as_ref().map(|voice| voice.body))
        .collect();
    assert_eq!(bodies, [Some(30), Some(20), None, None]);
}
