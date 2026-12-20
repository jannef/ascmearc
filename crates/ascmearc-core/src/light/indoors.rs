//! The sky's light indoors (#3483): daylight and moonlight come into roofed rooms through open
//! doors, windows, and gaps in a roof. A roofed cell that lets light through, `n` steps from the
//! nearest cell under the open sky (each step to one of the eight neighbours, through roofed cells
//! that let light through), gets the light of open ground ([`super::Sky::open_ground`]) less a
//! share at each step, up to a reach ([`IndoorLight`], `data/sky.toml`). Walls stop it, and so
//! does a shut door.
//!
//! It is found each turn over the cells read and the reach around them, from the terrain as it is
//! then: a cell's light depends only on the cells within the reach of it, so the player's view
//! and a creature's look at one cell find the same light, and nothing is kept that could go
//! stale.

use super::{Area, Light, Sky};
use crate::content::{Content, IndoorLight};
use crate::geom::{Dir, Pos};
use crate::world::LevelState;
use std::collections::VecDeque;

/// Steps from the open sky of a cell the light does not reach.
const NONE: u8 = u8::MAX;

/// The sky's light on the roofed cells of an area this turn (module docs).
pub(crate) struct SkyView {
    area: Area,
    /// Row-major over `area`: steps from the open sky ([`NONE`] under it and beyond the reach).
    steps: Vec<u8>,
    /// The light at each step, the first (0) open ground's.
    light: Vec<Light>,
}

impl SkyView {
    /// The sky's light indoors on the cells of `read` (and those beside them) on `level` under
    /// `sky`; `None` where none comes in: no reach, no light outside, or no roofed cell among
    /// them that lets light through (the common case outdoors, which costs one look at each).
    pub fn of(level: &LevelState, content: &Content, sky: &Sky, read: &[Pos]) -> Option<Self> {
        let IndoorLight { keep, reach } = content.sky().indoors;
        let outside = sky.open_ground();
        if reach == 0 || outside.is_dark() {
            return None;
        }
        let terrain = |p: Pos| level.terrain.get(p).map(|t| content.terrain(*t));
        let clear = |p: Pos| terrain(p).is_some_and(|t| t.transparent);
        let open = |p: Pos| clear(p) && !level.roofed_at(content, p);
        let passes = |p: Pos| clear(p) && level.roofed_at(content, p);
        if !read.iter().any(|&p| passes(p)) {
            return None;
        }
        // The cells beside those read are read too (a wall face takes its neighbours' light).
        let margin = i32::from(reach) + 1;
        let area = Area::around(read.iter().copied(), margin, level.width(), level.height())?;
        let mut steps = vec![NONE; area.len()];
        // The first step in: the roofed cells that let light through beside open ground in the
        // area. Only they start the flood, not every open cell (most of an outdoor view).
        let mut next = VecDeque::new();
        for (i, p) in area.cells().enumerate() {
            let beside_open = || {
                (Dir::ALL.map(|d| p.step(d)))
                    .into_iter()
                    .any(|q| area.index(q).is_some() && open(q))
            };
            if passes(p) && beside_open() {
                steps[i] = 1;
                next.push_back((i, p));
            }
        }
        while let Some((i, p)) = next.pop_front() {
            let step = steps[i] + 1;
            if step > reach {
                continue;
            }
            for q in Dir::ALL.map(|d| p.step(d)) {
                if let Some(j) = area.index(q)
                    && steps[j] == NONE
                    && passes(q)
                {
                    steps[j] = step;
                    next.push_back((j, q));
                }
            }
        }
        let light = (0..=reach)
            .scan(100u32, |kept, _| {
                let now = *kept;
                *kept = *kept * u32::from(keep) / 100;
                Some(outside.percent(now as u16))
            })
            .collect();
        Some(Self { area, steps, light })
    }

    /// The sky's light on roofed cell `p`; dark beyond its reach, outside the area, and on cells
    /// under the open sky (which take the sky's light themselves).
    pub fn at(&self, p: Pos) -> Light {
        match self.area.index(p).map(|i| self.steps[i]) {
            Some(step) if step != 0 && step != NONE => self.light[usize::from(step)],
            _ => Light::DARK,
        }
    }
}
