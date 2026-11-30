//! The seam between the client and whatever hosts it: what a host hands the client each frame
//! ([`InputEvent`]) and what the client hands back ([`Frame`]). `docs/dev/client.md` has the
//! whole picture and the plan (#2227).
//!
//! **Nothing here may name Bevy, `ascmearc-core`, or the rest of this crate** (the test below
//! reads the sources): the module moves as it is into the engine crate (`ascmearc-engine`, winit
//! and wgpu, with no dependency on core or on the client), and until then both hosts, Bevy's
//! (`crate::host`) and the engine's, name these types and nothing else of the client's.

pub mod frame;
pub mod input;

pub use frame::{CaptureRequest, Frame, Post, Rect, Tint};
pub use input::{ButtonState, InputEvent, Key, KeyCode, KeyInput};

#[cfg(test)]
mod tests {
    /// The seam's sources import nothing but `std` and each other.
    #[test]
    fn the_seam_names_no_bevy_no_core_and_no_client() {
        let sources = [
            ("mod.rs", include_str!("mod.rs")),
            ("frame.rs", include_str!("frame.rs")),
            ("input.rs", include_str!("input.rs")),
        ];
        for (file, source) in sources {
            // This test's own words are in a test module, which is not checked.
            let code = source.split("#[cfg(test)]").next().unwrap();
            for line in code.lines().map(str::trim) {
                if line.starts_with("//") {
                    continue;
                }
                for banned in ["bevy", "ascmearc_", "crate::", "super::super"] {
                    assert!(
                        !line.contains(banned),
                        "frontend/{file} names `{banned}`: {line}"
                    );
                }
            }
        }
    }
}
