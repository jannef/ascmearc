//! Checks every module repeats, as one call: a load refusal by its message, a run that
//! replays and survives a save, and both sides of a rigged chance.

use super::{last_text, rig, run, scene, times_said};
use crate::action::parse_actions;
use crate::replay::Replay;
use crate::world::World;

/// Each row `(table, from, to, message)`: the built-in content with `from` replaced by `to` in
/// `table` (a table's name, or one file's path) is refused, and the loader
/// says `message`.
pub(crate) fn refused(rows: &[(&str, &str, &str, &str)]) {
    for (table, from, to, message) in rows {
        let said = scene("").edit(table, from, to).refusal();
        assert!(
            said.contains(message),
            "{table}: {from:?} to {to:?}: {said}"
        );
    }
}

/// Each row `(path, text, message)`: the built-in content with the file at `path` set to `text`
/// is refused, blaming that file, and the loader says `message`.
pub(crate) fn refused_files(rows: &[(&str, impl AsRef<str>, &str)]) {
    for (path, text, message) in rows {
        let text = text.as_ref();
        let err = scene("").file(path, text).load().expect_err("refused");
        assert_eq!(err.file, *path, "{text:?}");
        assert!(err.to_string().contains(message), "{path}: {text:?}: {err}");
    }
}

/// `actions` applied to `world`, a run just begun: it replays to the same state, and played
/// with a save and load after every action it reaches the same state at every step
/// ([`Replay::save_divergence`]). Returns the run and its save loaded.
pub(crate) fn replays_and_saves(mut world: World, actions: &str) -> (World, World) {
    let start = world.clone();
    let mut replay = Replay::new(&world);
    for action in parse_actions(actions).expect("actions") {
        world.apply(&action);
        replay.push(&action, &world);
    }
    let content = world.content().clone();
    let replay = Replay::from_json(&replay.to_json()).expect("the replay parses");
    let (_, divergence) = replay.play(content.clone()).expect("plays");
    assert_eq!(divergence, None, "{actions}");
    assert_eq!(replay.save_divergence(start), None, "{actions}: saved");
    let loaded = crate::save::decode(&crate::save::encode(&world), content).expect("loads");
    assert_eq!(loaded.state_hash(), world.state_hash(), "{actions}: loaded");
    (world, loaded)
}

/// Both sides of a chance of `percent` in a hundred drawn from stream `label` (`below(100)`):
/// what `act` gives on a twin of `world` with the draw one under `percent` is `does`, and with
/// the draw on it `does_not`.
pub(crate) fn at_the_edge<T: PartialEq + std::fmt::Debug>(
    world: &World,
    label: &str,
    percent: u32,
    act: impl Fn(&mut World) -> T,
    (does, does_not): (T, T),
) {
    for (draw, want) in [(percent - 1, does), (percent, does_not)] {
        let mut twin = world.clone();
        rig(&mut twin, label, |r| r.below(100) == draw);
        assert_eq!(
            act(&mut twin),
            want,
            "{label}: a draw of {draw} under {percent} %"
        );
    }
}

/// Each row `(text, message)`: `parse` refuses `text`, and its error says `message`.
pub(crate) fn refused_by<T, E: std::fmt::Display>(
    parse: impl Fn(&str) -> Result<T, E>,
    rows: &[(impl AsRef<str>, &str)],
) {
    for (text, message) in rows {
        let text = text.as_ref();
        let Err(err) = parse(text) else {
            panic!("{text:?} is taken, not refused: {message}");
        };
        let said = err.to_string();
        assert!(said.contains(message), "{text:?}: {said}");
    }
}

/// `action` (one, as text) is refused: it says `line`, whole, once and last, and nothing else has
/// changed: no time or turn has passed, the pack is as it was, and so is the state's hash with
/// the message left out. Any action cuts hit points and pools to their maximum: a fixture that
/// leaves them over it is settled first (`World::keep_hp_within_max`).
pub(crate) fn refuses(world: &mut World, action: impl std::fmt::Display, line: &str) {
    let action = action.to_string();
    let before = world.clone();
    let outcomes = run(world, &action);
    assert_eq!(outcomes.len(), 1, "{action}: one action");
    assert_eq!(last_text(world), line, "{action}");
    let said = |w: &World| times_said(w, line);
    assert_eq!(said(world), said(&before) + 1, "{action}: says so once");
    let seen = |w: &World| {
        let state = w.state();
        let pack = state.player().inventory.stacks().to_vec();
        (state.time, state.turn, pack)
    };
    assert_eq!(seen(world), seen(&before), "{action}: refused");
    assert!(!outcomes[0].took_turn, "{action}: took a turn");
    let mut silent = world.clone();
    silent.state_mut().messages = before.state().messages.clone();
    assert_eq!(
        silent.state_hash(),
        before.state_hash(),
        "{action}: changed"
    );
}
