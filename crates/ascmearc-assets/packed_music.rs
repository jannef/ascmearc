//! The embedded content's music packed at build time, with the `packed-music` feature:
//! every piece under `assets/music/` compiled, joined, checked, and packed by ascmearc-sfx's
//! `files::music::prepack`, the code the game's load runs, so the packed bytes are the load's. Each
//! piece's bytes go to `OUT_DIR/music/<its place in the list>.packed` (a joined piece's id grows
//! past what a file name may hold), and `packed_music.rs` gives them with the
//! hash of the texts they were packed from (`Prepacked`); the load takes one only while its
//! texts are those (a mod's file is compiled at load). A piece's error fails the build with the
//! load's message, its file and line (docs/dev/music.md "Packed at build time").

use ascmearc_sfx::files::music::prepack;
use ascmearc_sfx::files::{Refused, Sounds};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

/// Packs the music of the content `files`, each `(path, path on disk)`, and writes the pieces and
/// `packed_music.rs` into `out_dir`.
pub fn write(files: &[(String, PathBuf)], out_dir: &Path) {
    let folder = |dir: &str| -> Vec<(&str, String)> {
        (files.iter().filter(|(rel, _)| rel.starts_with(dir)))
            .map(|(rel, path)| (rel.as_str(), std::fs::read_to_string(path).expect("read")))
            .collect()
    };
    let (sounds, music) = (folder("data/sounds/"), folder("music/"));
    let pack = || -> Result<_, Refused> {
        let sounds = Sounds::load(sounds.iter().map(|(path, text)| (*path, text.as_str())))?;
        prepack(
            music.iter().map(|(path, text)| (*path, text.as_str())),
            &sounds,
        )
    };
    let pieces = pack().unwrap_or_else(|e| {
        eprintln!("error: {e}");
        std::process::exit(1);
    });
    let dir = out_dir.join("music");
    std::fs::create_dir_all(&dir).expect("create OUT_DIR/music");
    let mut out = String::from(
        "pub fn packed_music() -> Vec<ascmearc_sfx::files::music::Prepacked> {\n    \
         vec![\n",
    );
    for (i, p) in pieces.iter().enumerate() {
        let path = dir.join(format!("{i}.packed"));
        std::fs::write(&path, &*p.piece.packed).expect("write a packed piece");
        // The web plays no networks (`ascmearc`'s `audio/music.rs`).
        let web = std::env::var("CARGO_CFG_TARGET_ARCH").is_ok_and(|arch| arch == "wasm32");
        let sung = p
            .piece
            .sung
            .as_ref()
            .filter(|_| !web)
            .map_or("None".into(), |sung| {
                let path = dir.join(format!("{i}.sung"));
                std::fs::write(&path, &**sung).expect("write a packed piece");
                let path = path.display().to_string();
                format!("Some(std::sync::Arc::from(&include_bytes!({path:?})[..]))")
            });
        let mut scenes = String::new();
        for scene in &p.piece.scenes {
            let voices: String = (scene.voices.iter())
                .map(|voice| format!("{voice:?}.to_string(), "))
                .collect();
            write!(
                scenes,
                "ascmearc_sfx::files::music::SceneOf {{ voices: vec![{voices}], length: {} }}, ",
                scene.length
            )
            .expect("writing to a String cannot fail");
        }
        writeln!(
            out,
            "        ascmearc_sfx::files::music::Prepacked {{\n            key: {:#x},\n            \
             piece: ascmearc_sfx::files::music::MusicPiece {{\n                id: {:?}.to_string(),\n                \
             packed: std::sync::Arc::from(&include_bytes!({:?})[..]),\n                \
             sung: {sung},\n                timed_size: {},\n                peak: {},\n                length: {:?},\n                scenes: vec![{scenes}],\n            }},\n            \
             warnings: vec![{}],\n        }},",
            p.key,
            p.piece.id,
            path.display().to_string(),
            p.piece.timed_size,
            p.piece.peak,
            p.piece.length,
            (p.warnings.iter())
                .map(|w| format!("{w:?}.to_string()"))
                .collect::<Vec<_>>()
                .join(", "),
        )
        .expect("writing to a String cannot fail");
    }
    out.push_str("    ]\n}\n");
    std::fs::write(out_dir.join("packed_music.rs"), out).expect("write packed_music.rs");
}
