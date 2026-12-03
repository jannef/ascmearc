# ascmearc-fi

A crate of [Ascmearc](https://github.com/jannef/ascmearc), a roguelike in Rust: Finnish nominal
inflection by Kotus class, with a typed API (`Word`, `Case`, `Number`, `Possessive`) and no
dependency (what it does: the `description` in `Cargo.toml` and the crate's documentation).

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
the game's pinned toolchain, and checked by `cargo xtask msrv`. Its tests need Rust 1.88
(Ascmearc's `docs/dev/releases.md`, "Minimum Rust versions").

## Test data

`tests/oracle.toml`, the Finnish declension tables the tests compare against, is taken from the
English Wiktionary and is licensed under CC BY-SA 4.0
(<https://creativecommons.org/licenses/by-sa/4.0/>), not under this crate's licenses; each entry
names its page and revision. It is test data only: the crate's package leaves it out, with
`tests/oracle.rs`, the test that reads it (`exclude` in `Cargo.toml`).
