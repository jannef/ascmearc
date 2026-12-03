# ascmearc-score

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
the game's pinned toolchain, and checked by `cargo xtask msrv`. Its tests need Rust 1.88 too
(Ascmearc's `docs/dev/releases.md`, "Minimum Rust versions").

## Test data

`corpus/`, the conformance corpus the tests read, quotes the examples and rules of *The abc
music standard 2.1* (Chris Walshaw, <https://abcnotation.com/wiki/abc:standard:v2.1>), whose
text is not under this crate's licenses (`corpus/README.md`). It is test data only: the crate's
package leaves it out (`exclude` in `Cargo.toml`), so the packaged crate's corpus tests fail
without it. The code cites the standard by section (`ABC 2.1 §4.13`) in its own words.

Some tests also read the game's own scores and its `defaults.toml` (`assets/music/` of the
repository, outside this crate), which are part of Ascmearc under the GNU General Public
License; the snapshot of the *Vorspiel*'s timeline is left out of the package with the
corpus's.
