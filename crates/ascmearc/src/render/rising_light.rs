//! Light that eases (design `fx-eye-candy` 4.2): where the perceived light of a cell in view
//! grows, the map shows it growing over [`EASE_SECONDS`] instead of at once. A door opens and
//! the room's light spills into the corridor; a lamp is lit and its pool fills.
//!
//! Only rising light eases. Each channel of a cell's light that falls takes its new value at
//! once (the owner, design §9), so easing only ever draws a cell darker than its light, never
//! lighter: a cell the game calls dark never looks lit. A cell that was not lit in the last
//! composite (it has only now come into view) shows its light at once, and so does every cell
//! after a level change.
//!
//! [`Easing`] keeps, per cell of the last composite, the steady light it eases from and to: the
//! snapshot's base light and its sources' contributions, without flicker, creature shadows,
//! spells' flashes, or the client's own lights ([`super::lighting::VisualLight::composite_with`]
//! adds those around it, unchanged). It is kept by level position, since the light grid moves
//! with the camera. Visual only: gameplay never reads it. Behind the `motion` effect: off, light
//! takes its value at once. With frozen visual time (`--freeze-time T`) an ease begins at visual
//! time 0, so a capture shows its moment `T` (past [`EASE_SECONDS`], the light in full).

use super::VisualTime;
use glam::{IVec2, UVec2, Vec4};

/// How long rising light takes to reach its new value, in seconds of visual time: at the edge
/// of notice, so it reads as softness rather than as an animation.
pub const EASE_SECONDS: f32 = 0.12;

/// Ease-out quadratic over `[0, 1]`: the light spills fast, then settles.
fn ease_out(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    1.0 - (1.0 - x) * (1.0 - x)
}

/// The steady light of the last composite's cells, and where each is easing from.
#[derive(Debug, Default)]
pub struct Easing {
    /// The level the cells are on; another level starts over.
    level: String,
    /// Level position of the first cell, and the grid's size in cells.
    origin: IVec2,
    size: UVec2,
    /// Row-major: the light each lit cell eases from and to (red, green, blue, UV); `from` is
    /// never above `to`. `None` where the cell was not lit.
    cells: Vec<Option<(Vec4, Vec4)>>,
    /// The visual time the running ease began.
    start: f32,
}

impl Easing {
    /// The share of the way from `from` to `to` at visual time `now`.
    fn share(&self, now: f32) -> f32 {
        ease_out((now - self.start) / EASE_SECONDS)
    }

    /// Whether some cell is still easing at visual time `now`.
    pub fn runs(&self, now: f32) -> bool {
        now - self.start < EASE_SECONDS
            && (self.cells.iter().flatten()).any(|(from, to)| from != to)
    }

    /// Forgets every cell: the next composite shows its light at once.
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// Takes the steady light of a new composite of `level`'s `size` cells from `origin` on
    /// (`None` where a cell is not lit) at visual time `clock` (`None`: the `motion` effect is
    /// off, and nothing eases), and returns, per cell, the share of that light to draw now, per
    /// channel, at most 1; `None` when every cell is drawn in full.
    pub fn update(
        &mut self,
        level: &str,
        origin: IVec2,
        size: UVec2,
        steady: &[Option<Vec4>],
        clock: Option<&VisualTime>,
    ) -> Option<Vec<Vec4>> {
        let Some(clock) = clock else {
            self.clear();
            return None;
        };
        let now = clock.seconds;
        let fresh = level != self.level;
        let share = self.share(now);
        let last: Vec<_> = (0..steady.len() as u32)
            .map(|i| origin + IVec2::new((i % size.x) as i32, (i / size.x) as i32))
            .map(|p| self.at(p).filter(|_| !fresh))
            .collect();
        // A cell lit then and now whose light changed starts a new ease.
        let changed = (steady.iter().zip(&last))
            .any(|(to, last)| matches!((to, last), (Some(to), Some((_, was))) if to != was));
        let cells = steady.iter().zip(last).map(|(&to, last)| {
            let to = to?;
            Some(match last {
                // A new ease: a channel that falls takes its value at once; one that grows,
                // and a cell still easing, goes on from where it is shown now.
                Some((from, was)) if changed => ((from + (was - from) * share).min(to), to),
                Some(last) => last,
                // Only now in view (or a new level): at once.
                None => (to, to),
            })
        });
        self.cells = cells.collect();
        if changed {
            self.start = if clock.frozen { 0.0 } else { now };
        }
        if fresh {
            self.level = level.to_owned();
        }
        (self.origin, self.size) = (origin, size);
        let share = self.share(now);
        self.runs(now).then(|| {
            (self.cells.iter())
                .map(|c| match *c {
                    Some((from, to)) => {
                        let drawn = from + (to - from) * share;
                        Vec4::select(to.cmpgt(Vec4::ZERO), drawn / to, Vec4::ONE)
                    }
                    None => Vec4::ONE,
                })
                .collect()
        })
    }

    /// The cell at level position `p` in the last composite, if it was lit.
    fn at(&self, p: IVec2) -> Option<(Vec4, Vec4)> {
        let d = p - self.origin;
        if d.x < 0 || d.y < 0 || d.x as u32 >= self.size.x || d.y as u32 >= self.size.y {
            return None;
        }
        self.cells[(d.y as u32 * self.size.x + d.x as u32) as usize]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clock(seconds: f32) -> VisualTime {
        VisualTime {
            seconds,
            frozen: false,
        }
    }

    const LEVEL: &str = "here";

    /// One row of two cells from the origin.
    fn step(easing: &mut Easing, cells: [Option<Vec4>; 2], at: f32) -> Option<Vec<Vec4>> {
        easing.update(
            LEVEL,
            IVec2::ZERO,
            UVec2::new(2, 1),
            &cells,
            Some(&clock(at)),
        )
    }

    #[test]
    fn the_curve_starts_fast_and_lands_exactly() {
        assert_eq!(ease_out(0.0), 0.0);
        assert_eq!(ease_out(1.0), 1.0);
        assert_eq!(ease_out(2.0), 1.0);
        assert!(ease_out(0.5) > 0.5);
    }

    #[test]
    fn growing_light_eases_up_and_falling_light_drops_at_once() {
        let mut easing = Easing::default();
        let dim = Vec4::new(0.2, 0.4, 0.2, 0.0);
        let bright = Vec4::new(0.8, 0.4, 0.1, 0.0);
        let full = Vec4::new(0.9, 0.9, 0.9, 0.0);
        assert_eq!(step(&mut easing, [Some(dim), Some(full)], 1.0), None);
        // The first cell grows in red, keeps green, falls in blue; the second falls.
        let shares = step(&mut easing, [Some(bright), Some(dim)], 1.0).expect("easing");
        assert!(easing.runs(1.0));
        assert_eq!(
            shares[0],
            Vec4::new(0.25, 1.0, 1.0, 1.0),
            "from where it was"
        );
        assert_eq!(shares[1], Vec4::ONE, "falling light is at once");
        let half = step(&mut easing, [Some(bright), Some(dim)], 1.06).expect("easing");
        assert!(half[0].x > 0.25 && half[0].x < 1.0);
        assert_eq!((half[0].y, half[0].z, half[0].w), (1.0, 1.0, 1.0));
        assert_eq!(step(&mut easing, [Some(bright), Some(dim)], 1.12), None);
        assert!(!easing.runs(1.12));
        // A drop in the middle of an ease is at once too, and never shows more than the light.
        step(&mut easing, [Some(dim), Some(dim)], 2.0);
        assert!(step(&mut easing, [Some(full), Some(dim)], 2.0).is_some());
        let shares = step(&mut easing, [Some(dim), Some(dim)], 2.05);
        assert_eq!(shares, None, "{easing:?}");
    }

    #[test]
    fn new_cells_new_levels_and_motion_off_show_light_at_once() {
        let mut easing = Easing::default();
        let (dim, bright) = (Vec4::splat(0.1), Vec4::splat(0.9));
        step(&mut easing, [None, Some(dim)], 0.0);
        // The first cell came into view: at once; the second grew.
        let shares = step(&mut easing, [Some(bright), Some(bright)], 0.0).expect("easing");
        assert_eq!(shares[0], Vec4::ONE);
        assert!(shares[1].x < 1.0);
        // Another level: at once.
        let cells = [Some(dim), Some(dim)];
        easing.update(
            "there",
            IVec2::ZERO,
            UVec2::new(2, 1),
            &cells,
            Some(&clock(0.0)),
        );
        let cells = [Some(bright), Some(bright)];
        let at = easing.update(
            "elsewhere",
            IVec2::ZERO,
            UVec2::new(2, 1),
            &cells,
            Some(&clock(0.0)),
        );
        assert_eq!(at, None);
        // Motion off: at once, and nothing is kept.
        step(&mut easing, [Some(dim), Some(dim)], 0.0);
        let off = easing.update(LEVEL, IVec2::ZERO, UVec2::new(2, 1), &cells, None);
        assert_eq!(off, None);
        assert!(!easing.runs(0.0));
    }

    #[test]
    fn easing_follows_cells_as_the_grid_moves() {
        let mut easing = Easing::default();
        let (dim, bright) = (Vec4::splat(0.1), Vec4::splat(0.9));
        step(&mut easing, [Some(dim), Some(dim)], 0.0);
        // The grid moved one cell right: its first cell is the old second one.
        let cells = [Some(bright), Some(bright)];
        let shares = easing.update(LEVEL, IVec2::X, UVec2::new(2, 1), &cells, Some(&clock(0.0)));
        let shares = shares.expect("easing");
        assert!(shares[0].x < 1.0, "it grew");
        assert_eq!(shares[1], Vec4::ONE, "only now in the grid");
    }

    #[test]
    fn frozen_time_shows_the_moment_it_names() {
        let mut easing = Easing::default();
        let (dim, bright) = (Vec4::splat(0.1), Vec4::splat(0.9));
        let frozen = |seconds| VisualTime {
            seconds,
            frozen: true,
        };
        let size = UVec2::new(2, 1);
        easing.update(
            LEVEL,
            IVec2::ZERO,
            size,
            &[Some(dim); 2],
            Some(&frozen(0.06)),
        );
        let at = easing.update(
            LEVEL,
            IVec2::ZERO,
            size,
            &[Some(bright); 2],
            Some(&frozen(0.06)),
        );
        let at = at.expect("halfway at 0.06 s");
        assert!(at[0].x > 0.1 && at[0].x < 1.0);
        let mut easing = Easing::default();
        easing.update(
            LEVEL,
            IVec2::ZERO,
            size,
            &[Some(dim); 2],
            Some(&frozen(1.0)),
        );
        let at = easing.update(
            LEVEL,
            IVec2::ZERO,
            size,
            &[Some(bright); 2],
            Some(&frozen(1.0)),
        );
        assert_eq!(at, None, "at 1 s the light is in full");
    }
}
