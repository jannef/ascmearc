//! Checks every module repeats, as one call (#3669): a load refusal by its message, a run that
//! replays and survives a save, and both sides of a rigged chance.

use super::{rig, scene};
use crate::action::parse_actions;
use crate::content::Content;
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
        let err = Content::load(&scene("").file(path, text).files()).expect_err("refused");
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
