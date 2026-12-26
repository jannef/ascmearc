# ascmearc-neural

Small neural networks for sound that is made as it is heard, and a voice that sings by them. The
weights are shared by any number of voices, and each voice keeps only its own past, so it can be
sung or played a few milliseconds at a time. The same weights and controls give the same bits on
every platform.

No trained weights come with it.

## Quick start

```toml
[dependencies]
ascmearc-neural = { git = "https://github.com/jannef/ascmearc" }
```

`Voice` in the crate's documentation (`cargo doc -p ascmearc-neural --open`) has a first song.

## Provenance and license

A crate of [Ascmearc](https://github.com/jannef/ascmearc), a roguelike in Rust.

Copyright © 2026 Janne Lê Forsell.

Licensed under either of the Apache License, Version 2.0 ([`LICENSE-APACHE`](LICENSE-APACHE))
or the MIT License ([`LICENSE-MIT`](LICENSE-MIT)), at your option. Unlike most of Ascmearc,
which is under the GNU General Public License, this crate may be used under these permissive
terms on its own. Keep the license files and [`NOTICE`](NOTICE), the attribution notice the
Apache License asks redistributions to carry, with the crate.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in
this crate by you, as defined in the Apache License, Version 2.0, shall be dual licensed as above,
without any additional terms or conditions.

## Without the standard library

The default `std` feature is the standard library. Without it (`default-features = false`) the
crate is `#![no_std]` and needs only `alloc`, for an embedded target or WebAssembly without
`std`.

## Rust version

The oldest Rust this crate builds on is the `rust-version` in its `Cargo.toml` (1.88).
