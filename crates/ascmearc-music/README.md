# ascmearc-music

A crate of [Ascmearc](https://github.com/jannef/ascmearc), a roguelike in Rust (what it does: the
`description` in `Cargo.toml`).

Copyright © 2026 Janne Lê Forsell.

Licensed under either of the Apache License, Version 2.0 ([`LICENSE-APACHE`](LICENSE-APACHE))
or the MIT License ([`LICENSE-MIT`](LICENSE-MIT)), at your option. Unlike most of Ascmearc,
which is under the GNU General Public License, this crate may be used under these permissive
terms on its own. Keep the license files and [`NOTICE`](NOTICE), the attribution notice the
Apache License asks redistributions to carry, with the crate.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in
this crate by you, as defined in the Apache License, Version 2.0, shall be dual licensed as above,
without any additional terms or conditions.

## Rust version

The oldest Rust this crate builds on is the `rust-version` in its `Cargo.toml`: measured, not
the game's pinned toolchain, and checked by `cargo xtask msrv`. Its code and tests build on Rust
1.88, but its manifest needs Cargo 1.99 (Ascmearc's `docs/dev/releases.md`, "Minimum Rust
versions").

## Test data

Some tests read the game's performance defaults and its two pieces (`assets/music/defaults.toml`,
`rheingold_vorspiel` and `wagner_death`, of the repository, outside this crate; the voice
count's), which are part of Ascmearc under the GNU General Public License, and the
tests use `ascmearc-engine` (GPL) as a dev-dependency. Neither is part of this crate or of what
uses it.
