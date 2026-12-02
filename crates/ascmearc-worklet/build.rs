//! The module's memory, for wasm32 (docs/design/audio.md §6.6): **imported**, so that each
//! script makes its own (a worklet's memory is made in the worklet and fixed there), with a
//! fixed first size that the scripts know: `BASE_PAGES` (`src/lib.rs`) pages of 64 KiB, the
//! stack's 1 MiB and the data's. `cargo xtask web` checks that the built module imports its
//! memory and nothing else, at that size.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_ARCH").as_deref() == Ok("wasm32") {
        for arg in [
            "--import-memory",
            "--initial-memory=2097152",
            "-zstack-size=1048576",
        ] {
            println!("cargo:rustc-link-arg-cdylib={arg}");
        }
    }
}
