//! Those who sing by networks, from their file: the shipped ones go with the shipped networks, and
//! what is refused.

use super::tests::{Files, insert, load, shipped_files};
use super::*;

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
    let artists = load(files)?.artists(&networks.collect::<Vec<_>>())?;
    Ok(artists.into_keys().collect())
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
    // Every file is some lessons', and no more than 5 MB are.
    let files = shipped_files("data/sounds");
    let text = &files[&(false, FILE.to_string())];
    for (name, _) in &networks {
        let lessons = name.split('_').next().expect("a name");
        assert!(text.contains(&format!("[lessons.{lessons}]")), "{name}");
    }
    assert!(networks.iter().map(|(_, bytes)| bytes.len()).sum::<usize>() < 5_000_000);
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
        (
            "lessons = \"singers\"",
            "lessons = \"x\"",
            "\"woglinde\": no lessons \"x\"",
        ),
        (
            "performer = [",
            "performer = [0.5, ",
            "the numbers of \"woglinde\" do not fit",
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
    // A campaign has none of its own.
    let mut files = files;
    insert(&mut files, "campaigns/x/data/sounds/artists.toml", "");
    assert!(refused(&files, &networks).1.contains("alone"));
}
