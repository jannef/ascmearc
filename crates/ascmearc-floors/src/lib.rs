// Copyright © 2026 Janne Lê Forsell. Part of Ascmearc: https://github.com/jannef/ascmearc
// SPDX-License-Identifier: MIT OR Apache-2.0
// See LICENSE-MIT, LICENSE-APACHE, and NOTICE in this crate's directory.
//! Floors of rooms for a roguelike, from numbers and a source of chance.
//!
//! Give a floor's size, the cells its stairs stand on, and the rooms it should have.
//! [`regions::settle`] pushes the rooms apart until every one has a place, and [`links::plan`] says
//! which of their sides a corridor joins. [`search::cheapest_path`] finds the corridor's way, and
//! [`loops::best`] a wall worth opening afterwards, where it saves a long walk. What a cell looks
//! like, and what stands on it, is the caller's.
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
//! use ascmearc_floors::{CARDINALS, Dir, Grid, Pos, RoomShape, links, search};
//!
//! // Any source of random numbers will do; this one is small.
//! let mut state = 7_u64;
//! let mut draw = |n: u32| {
//!     state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
//!     ((state >> 32) * u64::from(n) >> 32) as u32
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
//! // A doorway in the middle of each side of a room, named by the cell before it and the way out.
//! let doorway = |room: usize, out: Dir| {
//!     let r = settled.rooms[room].1;
//!     match out {
//!         Dir::N => Pos::new(r.middle().x, r.y),
//!         Dir::S => Pos::new(r.middle().x, r.y + r.h - 1),
//!         Dir::W => Pos::new(r.x, r.middle().y),
//!         _ => Pos::new(r.x + r.w - 1, r.middle().y),
//!     }
//! };
//! let fronts: Vec<Vec<(Pos, Dir)>> = (0..settled.rooms.len())
//!     .map(|room| CARDINALS.map(|out| (doorway(room, out).step(out), out)).to_vec())
//!     .collect();
//!
//! // The corridors: a cell dug already costs less than rock, a room's own cells cannot be dug.
//! let rooms = links::Rooms { fronts: &fronts, boxes: 0, last: None };
//! for [(a, from), (b, to)] in links::plan(&rooms, &settled.owner, 3).expect("all joined") {
//!     let [start, goal] = [(a, from), (b, to)].map(|(room, out)| doorway(room, out));
//!     let cost = |p: Pos| {
//!         let edge = p.x == 0 || p.y == 0 || p.x == w - 1 || p.y == h - 1;
//!         let shut = edge || settled.rooms.iter().any(|(_, r)| r.contains(p));
//!         (!shut).then(|| if floor[p] { 1 } else { 3 })
//!     };
//!     let ends = [(start.step(from), 0)];
//!     let way = search::cheapest_path(w, h, &ends, cost, |p| p == goal.step(to), 3);
//!     for p in way.expect("a way").into_iter().chain([start, goal]) {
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
//! and writes [`Pos`], [`Dir`], and [`Grid`], and reads [`loops::Loops`].

#![cfg_attr(not(feature = "std"), no_std)]
#![deny(clippy::float_arithmetic)]

extern crate alloc;

mod geom;
mod grid;
pub mod links;
pub mod loops;
mod rect;
pub mod regions;
pub mod search;

pub use geom::{CARDINALS, Dir, Pos};
pub use grid::Grid;
pub use rect::{Rect, RoomShape};
