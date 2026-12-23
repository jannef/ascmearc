// Copyright © 2026 Janne Lê Forsell. Part of Ascmearc: https://github.com/jannef/ascmearc
// SPDX-License-Identifier: MIT OR Apache-2.0
// See LICENSE-MIT, LICENSE-APACHE, and NOTICE in this crate's directory.
//! Floors of rooms and of caves for a roguelike, from numbers and a source of chance.
//!
//! Give a floor's size, the cells its stairs stand on, and the rooms it should have.
//! [`regions::settle`] pushes the rooms apart until every one has a place, and [`links::plan`] says
//! which of their sides a corridor joins. [`corridor::dig`] finds the corridor's way, and
//! [`loops::best`] a wall worth opening afterwards, where it saves a long walk. What a cell looks
//! like, and what stands on it, is the caller's.
//!
//! [`rock::Rock`] makes a floor of caves instead: they grow towards each other through rock that
//! [`noise`] makes hard and soft, and [`wear`] gives them a style. [`growth`] makes smaller things,
//! a pool or a thin branching cave.
//!
//! Chance is a closure: `draw(n)` returns a number in `0..n`, each as likely. The same draws give
//! the same floor on every platform: the crate counts in whole numbers, and nothing in it depends
//! on the order of a hash.
//!
//! # Quick start
//!
//! A floor with two stairs, dug into a grid of rock (`false`) and floor (`true`) and printed:
//!
//! ```
//! use ascmearc_floors::regions::{Wish, settle};
//! use ascmearc_floors::corridor::{self, Ground};
//! use ascmearc_floors::{CARDINALS, Dir, Grid, Pos, RoomShape, links, search};
//!
//! // Any source of random numbers will do; this one is small.
//! let mut state = 7_u64;
//! let mut draw = |n: u32| {
//!     state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
//!     (((state >> 32) * u64::from(n)) >> 32) as u32
//! };
//!
//! // The rooms asked for: one round each stair, and ten more anywhere.
//! let (w, h) = (72, 22);
//! let wish = |shape, w, h| Wish { shape, w, h };
//! let stairs = [(8, 5), (62, 16)]
//!     .map(|(x, y)| (Pos::new(x, y), wish(RoomShape::Rectangle, 7, 3)));
//! let others: Vec<Wish> = (0..10)
//!     .map(|i| wish([RoomShape::Oval, RoomShape::Rectangle][i % 2], 9, 5))
//!     .collect();
//! let settled = settle((w, h), &mut draw, (&stairs, &[], &others), 1);
//!
//! // The floor of each room; its walls stay rock.
//! let mut floor = Grid::new(w, h, false);
//! for (shape, room) in &settled.rooms {
//!     for p in room.cells() {
//!         let inside = (p.x - room.x - 1, p.y - room.y - 1);
//!         floor[p] = shape.holds((room.w - 2, room.h - 2), inside);
//!     }
//! }
//!
//! // A door in the middle of each side of a room, with the way out.
//! let door = |room: usize, out: Dir| {
//!     let r = settled.rooms[room].1;
//!     let at = match out {
//!         Dir::N => Pos::new(r.middle().x, r.y),
//!         Dir::S => Pos::new(r.middle().x, r.y + r.h - 1),
//!         Dir::W => Pos::new(r.x, r.middle().y),
//!         _ => Pos::new(r.x + r.w - 1, r.middle().y),
//!     };
//!     (at, out)
//! };
//! let front = |room, out| (door(room, out).0.step(out), out);
//! let fronts: Vec<Vec<(Pos, Dir)>> = (0..settled.rooms.len())
//!     .map(|room| CARDINALS.map(|out| front(room, out)).to_vec())
//!     .collect();
//!
//! // The corridors: a cell dug already costs less than rock, a room's own cells cannot be dug.
//! let rooms = links::Rooms { fronts: &fronts, boxes: 0, last: None };
//! for [(a, from), (b, to)] in links::plan(&rooms, &settled.owner, 3).expect("all joined") {
//!     let ground = |p: Pos| {
//!         let edge = p.x == 0 || p.y == 0 || p.x == w - 1 || p.y == h - 1;
//!         match edge || settled.rooms.iter().any(|(_, r)| r.contains(p)) {
//!             true => Ground::Shut,
//!             false if floor[p] => Ground::Floor,
//!             false => Ground::Rock(3),
//!         }
//!     };
//!     let doors = [door(a, from), door(b, to)];
//!     let way = corridor::dig((w, h), &[(doors[0], 0)], (&doors[1..], &[]), ground, 3);
//!     for p in way.expect("a way").cells.into_iter().chain(doors.map(|d| d.0)) {
//!         floor[p] = true;
//!     }
//! }
//!
//! for row in floor.cells().chunks(w as usize) {
//!     println!("{}", row.iter().map(|open| if *open { '.' } else { '#' }).collect::<String>());
//! }
//! let reached = search::flood(w, h, [stairs[0].0], |p| floor[p]);
//! assert!(reached == floor, "every cell of floor is reached from the first stair");
//! ```
//!
//! # Features
//!
//! `std` (default) is the standard library; without it the crate needs only `alloc`. `serde` reads
//! and writes [`Pos`], [`Dir`], and [`Grid`], and reads [`loops::Loops`], [`Strip`], and
//! [`wear::Net`].

#![cfg_attr(not(feature = "std"), no_std)]
#![deny(clippy::float_arithmetic)]

extern crate alloc;

pub mod corridor;
mod geom;
mod grid;
pub mod growth;
pub mod links;
pub mod loops;
pub mod noise;
mod rect;
pub mod regions;
pub mod rock;
pub mod search;
mod strip;
#[cfg(test)]
mod test_chance;
pub mod wear;

pub use geom::{CARDINALS, Dir, Pos};
pub use grid::Grid;
pub use rect::{Rect, RoomShape};
pub use strip::Strip;
