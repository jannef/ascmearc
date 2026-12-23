# ascmearc-floors

Floors of rooms and of caves for roguelikes, from numbers and a source of chance: rooms push each
other apart until every one has a place, corridors join the sides that face each other, and a wall
is opened where it saves a long walk. Caves grow towards each other through uneven rock, and a
small neural net wears them into a style. Whole numbers only, no dependency, no I/O: the same draws give the same
floor on every platform.

```text
########################################################################
####.....#######......######......####......#####....###################
####.....#######......######......####......#........###################
####.....#######..............................###....###################
######.#########......######......####......############################
######.########################.#########.##############################
######.########################.#####.....#######################....###
######.########################.#####.########################.......###
######.########################.#####.########################.##....###
######.################......##.#####.########################.#########
###......##############......##.#####.########################.#########
###......##############.........#####.########################.#########
###.........#......####......########.########################.#########
###......##.#......#######.#######......####......###########...########
###########................#######......####......#.............########
#############......###############..................#########...########
##################################......####......######################
########################################################################
```

It decides where rooms and corridors go. What a cell looks like, the doors, the light, and what
stands there are yours.

## Quick start

```toml
[dependencies]
ascmearc-floors = { git = "https://github.com/jannef/ascmearc" }
```

The first page of the crate's documentation (`cargo doc -p ascmearc-floors --open`) is the whole
program that prints the floor above. Its parts:

| Module | What it does |
|---|---|
| `regions` | settles the rooms you ask for, those round stairs and hand-made ones first |
| `links` | says which rooms a corridor joins, and at which of their sides |
| `corridor` | digs a corridor from one room's doors to another's, or into a corridor it has |
| `loops` | finds the wall whose opening saves the longest walk |
| `search` | flood fills, walking distances, and the cheapest path, on any grid |
| `rock` | grows caves in their regions, and joins them |
| `wear` | wears caves into a style, the weights of a small net |
| `growth` | thin branching passages, and patches |
| `noise` | smooth noise, on one map or across a whole world |

Chance is a closure that returns a number in `0..n`, so any generator of random numbers will do.
The `serde` feature reads and writes positions and grids.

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
