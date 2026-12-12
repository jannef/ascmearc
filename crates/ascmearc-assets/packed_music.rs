//! The embedded content's music packed at build time (#3370), with the `packed-music` feature:
//! every piece under `assets/music/` compiled, joined, checked, and packed by ascmearc-core's
//! `music::prepack`, the code `Content::load` runs, so the packed bytes are the load's. Each
//! piece's bytes go to `OUT_DIR/music/<id>.packed`, and `packed_music.rs` gives them with the
//! hash of the texts they were packed from (`Prepacked`); the load takes one only while its
//! texts are those (a mod's file is compiled at load). A piece's error fails the build with the
//! load's message, its file and line (docs/dev/music.md "Packed at build time").

use ascmearc_core::content::ContentFiles;
use ascmearc_core::content::music::prepack;
use std::fmt::Write as _;
use std::path::Path;

/// Packs the music of `assets` (the test world's with `showcase`) and writes the pieces and
/// `packed_music.rs` into `out_dir`.
pub fn write(assets: &Path, showcase: bool, out_dir: &Path) {
    let files = ContentFiles::from_dir(assets, showcase).expect("read assets/");
    let pieces = prepack(&files).unwrap_or_else(|e| {
        eprintln!("error: {e}");
        std::process::exit(1);
    });
    let dir = out_dir.join("music");
    std::fs::create_dir_all(&dir).expect("create OUT_DIR/music");
    let mut out = String::from(
        "pub(crate) fn packed_music() -> Vec<ascmearc_core::content::music::Prepacked> {\n    \
         vec![\n",
    );
    for p in &pieces {
        let path = dir.join(format!("{}.packed", p.piece.id));
        std::fs::write(&path, &*p.piece.packed).expect("write a packed piece");
        writeln!(
            out,
            "        ascmearc_core::content::music::Prepacked {{\n            key: {:#x},\n            \
             piece: ascmearc_core::content::MusicPiece {{\n                id: {:?}.to_string(),\n                \
             packed: std::sync::Arc::from(&include_bytes!({:?})[..]),\n                \
             timed_size: {},\n                peak: {},\n            }},\n            \
             warnings: vec![{}],\n        }},",
            p.key,
            p.piece.id,
            path.display().to_string(),
            p.piece.timed_size,
            p.piece.peak,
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
