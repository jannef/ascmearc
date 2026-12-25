//! Whose music plays over the place's (`bosses.rs`), turn by turn of what the player perceives.

use super::bosses::{Boss, Bosses};
use super::levels::{List, Piece};
use crate::test_support::GAME;
use ascmearc_simulation::world::ActorId;

/// Turns out of sight that end a fight here.
const LOST: u32 = 5;

fn list(number: u32) -> List {
    let (lead, pass) = (0.0, 60.0);
    List {
        pieces: vec![Piece { number, lead, pass }],
        repeats: 1,
        silence: 0.0,
        pause: 0.0,
    }
}

/// Actor `id`, of level `id`: its piece is `id` while fought, and `10 * id` once defeated.
fn boss(id: u32, engaged: bool) -> (ActorId, Option<Boss>) {
    let boss = Boss {
        level: id as u8,
        engaged,
        when_engaged: Some(list(id)),
        when_defeated: Some(list(10 * id)),
    };
    (ActorId(id), Some(boss))
}

/// Turns, each with its number: the bosses seen, whoever fell, and the piece that is to play over
/// the place's then (0: none).
type Turns<'a> = &'a [(u64, Vec<(ActorId, Option<Boss>)>, &'a [u32], u32)];

#[track_caller]
fn plays(bosses: &mut Bosses, turns: Turns) {
    for (turn, seen, fallen, piece) in turns {
        let fallen: Vec<ActorId> = fallen.iter().map(|&id| ActorId(id)).collect();
        bosses.turn(*turn, seen.clone(), &fallen, LOST);
        let playing = bosses.list().map_or(0, |list| list.pieces[0].number);
        assert_eq!(playing, *piece, "turn {turn}");
    }
}

#[test]
fn a_boss_is_fought_from_when_it_knows_of_the_player_until_it_is_lost_for_some_turns() {
    // Seen and not yet set on them: only its pieces are asked for.
    let mut bosses = Bosses::default();
    plays(&mut bosses, &[(1, vec![boss(2, false)], &[], 0)]);
    assert_eq!(bosses.pieces().collect::<Vec<_>>(), [2, 20]);
    plays(
        &mut bosses,
        &[
            (2, vec![boss(2, true)], &[], 2),
            // It lost them, in plain sight; then out of sight (round a corner, or up the stairs:
            // no level is asked), and back in time.
            (3, vec![boss(2, false)], &[], 2),
            (7, vec![], &[], 2),
            (8, vec![boss(2, false)], &[], 2),
            (12, vec![], &[], 2),
            (13, vec![], &[], 0),
            // Lost: it begins again when it is set on them again.
            (14, vec![boss(2, false)], &[], 0),
            (15, vec![boss(2, true)], &[], 2),
            // A rest is one action of many turns.
            (99, vec![], &[], 0),
            // Charmed, it is fought no more, and its death is no defeat.
            (100, vec![boss(2, true)], &[], 2),
            (101, vec![(ActorId(2), None)], &[], 0),
            (102, vec![], &[2], 0),
            // A snapshot of long before loaded.
            (103, vec![boss(2, true)], &[], 2),
            (50, vec![], &[], 0),
        ],
    );
}

#[test]
fn a_boss_seen_to_die_is_defeated_and_its_piece_plays_until_it_is_over() {
    let mut bosses = Bosses::default();
    plays(
        &mut bosses,
        &[
            (1, vec![boss(2, true)], &[], 2),
            (2, vec![], &[2], 20),
            (90, vec![], &[], 20),
        ],
    );
    bosses.over();
    plays(
        &mut bosses,
        &[
            (91, vec![], &[], 0),
            // Killed in its sleep.
            (92, vec![boss(3, false)], &[], 0),
            (93, vec![], &[3], 30),
        ],
    );
    // One the player never knew for a foe (peaceful, disguised, or unseen) is not among the seen.
    let mut bosses = Bosses::default();
    plays(&mut bosses, &[(1, vec![], &[2], 0)]);
}

#[test]
fn of_two_the_higher_in_level_is_heard_and_a_fight_that_goes_on_is_over_a_defeat() {
    let both = || vec![boss(2, true), boss(3, true)];
    plays(
        &mut Bosses::default(),
        &[
            (1, vec![boss(2, true)], &[], 2),
            (2, both(), &[], 3),
            // The worse one falls: the other fights on.
            (3, vec![boss(2, true)], &[3], 2),
            (4, vec![], &[2], 20),
            // The next one cuts the fanfare short, for good.
            (5, vec![boss(4, true)], &[], 4),
            (10, vec![], &[], 0),
            // Two at one blow.
            (11, both(), &[], 3),
            (12, vec![], &[2, 3], 30),
        ],
    );
}

#[test]
fn only_a_hostile_creature_that_names_music_is_a_boss() {
    for (comes, bosses) in [
        ("summon:fire_drake", 1),
        ("ally:fire_drake", 0),
        ("summon:rat", 0),
    ] {
        let world = ascmearc_simulation::World::new(GAME.0.clone(), "drake", None).expect("a run");
        let mut game = crate::game::Game::from_world(world, "pip-1".into());
        let before = game.world.perception().actors().len();
        let foes = |game: &crate::game::Game| {
            let seen = super::bosses::seen(game, &GAME.2);
            seen.iter().filter(|(_, boss)| boss.is_some()).count()
        };
        let there = foes(&game);
        for action in ascmearc_simulation::action::parse_actions(comes).expect("an action") {
            game.apply(&action);
        }
        assert_eq!(game.world.perception().actors().len(), before + 1);
        assert_eq!(foes(&game), there + bosses, "{comes}");
    }
}
