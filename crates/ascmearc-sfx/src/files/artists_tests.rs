//! Those who sing by networks, from their file: the shipped ones go with the shipped networks, and
//! what is refused.

use super::tests::{Files, insert, load, shipped_files};
use super::*;
use crate::files::music::Orchestra;
use ascmearc_score::perform::file::Spanned;

const FILE: &str = "data/sounds/artists.toml";

/// The shipped networks' files, by their names.
fn networks() -> Vec<(String, Vec<u8>)> {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/music/networks");
    (std::fs::read_dir(folder).expect("the folder"))
        .map(|file| {
            let file = file.expect("a file");
            let bytes = std::fs::read(file.path()).expect("reads");
            (file.file_name().into_string().expect("a name"), bytes)
        })
        .collect()
}

/// Who sings, of these files and these networks.
fn artists(files: &Files, networks: &[(String, Vec<u8>)]) -> Result<Vec<String>, Refused> {
    let networks = networks.iter().map(|(name, bytes)| (&**name, &**bytes));
    let cast = load(files)?.cast(&networks.collect::<Vec<_>>(), 0)?;
    Ok(cast.artists().keys().cloned().collect())
}

/// The shipped files with `from` replaced by `to`, once, in the artists'.
fn with(from: &str, to: &str) -> Files {
    let mut files = shipped_files("data/sounds");
    let text = files[&(false, FILE.to_string())].clone();
    assert!(text.contains(from), "{from}");
    insert(&mut files, FILE, &text.replacen(from, to, 1));
    files
}

#[test]
fn the_shipped_artists_fit_their_networks() {
    let networks = networks();
    let all = artists(&shipped_files("data/sounds"), &networks).expect("they load");
    assert!(all.iter().any(|name| name == "woglinde"), "{all:?}");
    // One more player of a voice comes right after the first.
    let second = with(
        "[[artist]]\nid = \"wellgunde\"",
        "[[artist]]\nid = \"woglinde\"",
    );
    let sounds = load(&second).expect("it loads");
    let files: Vec<_> = networks
        .iter()
        .map(|(name, bytes)| (&**name, &**bytes))
        .collect();
    let cast = sounds.cast(&files, 1).expect("they fit");
    assert_eq!(
        (cast.artists().len(), cast.artists()["woglinde"].len()),
        (28, 2)
    );
    for (strings, players) in [
        ("violins", 11),
        ("violas", 10),
        ("cellos", 11),
        ("basses", 11),
    ] {
        assert_eq!(cast.artists()[strings].len(), players);
    }
    for winds in [
        "clarinets",
        "flutes",
        "oboes",
        "bassoons",
        "horns",
        "trumpets",
        "trombones",
        "tubas",
    ] {
        assert_eq!(cast.artists()[winds].len(), 4);
    }
    assert_eq!(cast.artists()["piccolos"].len(), 2);
    assert_eq!(cast.artists()["cors_anglais"].len(), 1);
    assert_eq!(cast.artists()["bass_clarinets"].len(), 1);
    // A file that two lessons name is read once.
    let [violas, cellos] = ["violas", "cellos"].map(|id| &cast.artists()[id][0].voice);
    assert!(std::sync::Arc::ptr_eq(violas, cellos));
    let [flutes, piccolos] = ["flutes", "piccolos"].map(|id| &cast.artists()[id][0].voice);
    assert!(std::sync::Arc::ptr_eq(flutes, piccolos));
    assert_eq!(cast.section.players, 3);
    // Every file is needed.
    for k in 0..networks.len() {
        let mut fewer = networks.clone();
        let (name, _) = fewer.remove(k);
        let refused = artists(&shipped_files("data/sounds"), &fewer).expect_err("refused");
        assert_eq!(refused.message, format!("there is no {name}"));
    }
    // They lie in the program, so all who download it download them: a new one is worth its bytes, or
    // shares a relative's file (`voice`). Then the limit goes up with it, on purpose.
    assert!(networks.iter().map(|(_, bytes)| bytes.len()).sum::<usize>() < 21_100_000);
}

#[test]
fn what_does_not_fit_is_refused() {
    let networks = networks();
    let refused = |files: &Files, networks: &[(String, Vec<u8>)]| {
        let Refused { file, message } = artists(files, networks).expect_err("refused");
        (file, message)
    };
    for (from, to, expected) in [
        (
            "id = \"wotan\"",
            "id = \"woglinde\"",
            "a second artist \"woglinde\"",
        ),
        ("\ncopies = 2", "", ""),
        (
            "players = [2",
            "players = [0",
            "all: `players` is 0: it goes from 1 to 64",
        ),
        (
            "late = [0.018",
            "late = [0.001",
            "all: `late` is 0.001: it goes from 0.0023 to ",
        ),
        (
            "lessons = \"singers\"",
            "lessons = \"x\"",
            "\"woglinde\": no lessons \"x\"",
        ),
        (
            "performer = [",
            "performer = [0.5, ",
            "\"woglinde\": its networks take more or fewer numbers",
        ),
        (
            "breath = [[46.0, -9.0], [54.0, 0.0]]",
            "breath = [[54.0, 0.0], [46.0, -9.0]]",
            "lessons \"singers\": `breath`: the lower key comes first",
        ),
        (
            "calm = [[45.0",
            "calm = [[nan",
            "lessons \"singers\": `calm` is NaN: it goes from 0 to 127",
        ),
        (
            "rest = [0.4488",
            "rest = [inf",
            "lessons \"singers\": `rest` is inf",
        ),
        (
            "throat = 0.9907",
            "throat = 0.0",
            "\"woglinde\": `throat` is 0: it goes from 0.5 to 2",
        ),
        ("size = 0.96", "size = nan", "\"woglinde\": `size` is NaN"),
        (
            "voice = [",
            "voice = [nan, ",
            "\"woglinde\": `voice` is NaN",
        ),
        (
            "[lessons.singers]",
            "[lessons.x]\nrest = 1\n[lessons.singers]",
            "",
        ),
    ] {
        let (file, message) = refused(&with(from, to), &networks);
        assert_eq!(file, FILE, "{to}");
        assert!(message.starts_with(expected), "{to}: {message}");
    }
    // A network that is missing, and one that was damaged.
    let files = shipped_files("data/sounds");
    let (file, message) = refused(&files, &networks[..0]);
    assert_eq!((&*file, &*message), (FILE, "there is no singers_mouth.net"));
    let mut hurt = networks.clone();
    let mouth = hurt
        .iter_mut()
        .find(|(name, _)| name == "singers_mouth.net");
    mouth.expect("a mouth").1[1000] ^= 1;
    assert_eq!(refused(&files, &hurt).0, "singers_mouth.net");
}

/// A patch that plays by a network in one piece does so in all: a voice that forgets its `network`
/// would play by the patch, and nothing else would say so.
#[test]
fn no_voice_forgets_its_network() {
    let files: Vec<_> = (["music", "music/sung"].iter())
        .flat_map(|d| shipped_files(d))
        .filter(|((_, path), _)| path.ends_with(".toml"))
        .collect();
    let orchestra = files
        .iter()
        .find(|((_, path), _)| path.ends_with("orchestra.toml"));
    let orchestra = Orchestra::read(&orchestra.expect("an orchestra").1).expect("orchestra.toml");
    let mut voices = Vec::new();
    for ((_, path), text) in &files {
        let table: toml::Table = text.parse().expect("toml");
        if table.contains_key("play") {
            let piece = orchestra.perform(text).expect("a performance");
            let own = piece.play.get_ref().voice.iter().map(|v| v.get_ref());
            for voice in own.chain(&piece.known) {
                let word = |w: &Option<Spanned<String>>| w.as_ref().map(|w| w.get_ref().clone());
                let told = format!("{path}: {}", voice.id.get_ref());
                voices.push((word(&voice.patch), word(&voice.network), told));
            }
        }
    }
    let networked: std::collections::BTreeSet<_> = (voices.iter())
        .filter_map(|(patch, network, _)| network.as_ref().and(patch.as_ref()))
        .collect();
    assert!(networked.len() > 15);
    for (patch, network, voice) in &voices {
        let forgot = network.is_none() && patch.as_ref().is_some_and(|p| networked.contains(p));
        assert!(
            !forgot,
            "no `network`, which this patch has elsewhere: {voice}"
        );
    }
}
