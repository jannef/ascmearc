//! A frame's particle budget (docs/design/particles.md §4.4): how many emitter rows,
//! instances, and how much particle area a frame may hold, from the content's limits file
//! and the player's graphics quality, and what gives way when a list is over it.
//!
//! The cost of an emitter is estimated when the list is made, never each frame; what many
//! rows share (a kind's, a `where`'s cells) once a list.

use super::particles::Emitters;
use crate::frontend::particles::{
    EMITTER_DENSITY_SHIFT, EMITTER_FIELD, EMITTER_WHERE_SHIFT, EmitterRow,
};
use ascmearc_core::content::{GraphicsQuality, ParticleKindId, ParticleLimits, Particles};

/// What one frame may hold.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Budget {
    /// Emitter rows.
    pub emitters: usize,
    /// Instances, live or not.
    pub instances: u64,
    /// Particle area, in cells.
    pub fill: f32,
    /// The deepest level of a `then` chain drawn.
    pub chain_depth: u32,
}

impl Budget {
    /// The budget of a view of `view_cells` cells at the graphics quality `quality`: the limits
    /// file's frame numbers scaled by the quality, its `fill` (areas of the view) in cells.
    pub fn of(limits: &ParticleLimits, quality: GraphicsQuality, view_cells: u32) -> Self {
        let scale = f64::from(limits.quality(quality).scale);
        Self {
            emitters: (f64::from(limits.emitters) * scale) as usize,
            instances: (f64::from(limits.instances) * scale) as u64,
            fill: limits.fill * scale as f32 * view_cells as f32,
            chain_depth: limits.chain_depth_at(quality),
        }
    }
}

/// What one emitter costs a frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Cost {
    instances: u64,
    fill: f32,
}

/// The mean of `scale²` over a life that goes from `scale[0]` to `scale[1]`.
fn area(scale: [f32; 2]) -> f32 {
    let [a, b] = scale;
    (a * a + a * b + b * b) / 3.0
}

/// The costs of a list's rows, each share worked out once however many rows have it: a
/// kind's cost for one emitter (its chain walked once) and the cells of each `where` (the
/// mask counted once). The title's list has a thousand field rows of one kind and one
/// `where`, and a list is fitted again whenever it changes.
struct Costs<'a, F> {
    kinds: &'a Particles,
    depth: u32,
    cells: F,
    /// By kind: one emitter's cost at full density, once worked out.
    of_kind: Vec<Option<Cost>>,
    /// The cells of each `where` asked for so far.
    of_where: Vec<(u16, u64)>,
}

impl<'a, F: Fn(u16) -> u64> Costs<'a, F> {
    fn new(kinds: &'a Particles, depth: u32, cells: F) -> Self {
        Self {
            kinds,
            depth,
            cells,
            of_kind: vec![None; kinds.kinds().len()],
            of_where: Vec::new(),
        }
    }

    /// The cost of `row`: its instances at every level of its chain down to `depth` (a
    /// field's for each cell of its rectangle), and the area of the particles it is expected
    /// to have alive (`rate ×` the mean life, a burst its `count`, each follow-up level's
    /// times the counts along the chain to it; a field's times its cells that have its masks,
    /// `cells`), times its density.
    fn of(&mut self, row: &EmitterRow) -> Cost {
        let Some(base) = (u16::try_from(row.kind).ok())
            .filter(|&id| usize::from(id) < self.of_kind.len())
            .map(|id| self.kind(ParticleKindId(id)))
        else {
            return Cost::default();
        };
        let density = ((row.flags >> EMITTER_DENSITY_SHIFT) & 0xff) as f32 / 255.0;
        if row.flags & EMITTER_FIELD == 0 {
            return Cost {
                instances: base.instances,
                fill: base.fill * density,
            };
        }
        let rectangle = (row.field[0].max(0.0) as u64) * (row.field[1].max(0.0) as u64);
        let spawn = ((row.flags >> EMITTER_WHERE_SHIFT) & 0xffff) as u16;
        let cells = match self.of_where.iter().find(|(at, _)| *at == spawn) {
            Some(&(_, cells)) => cells,
            None => {
                let cells = (self.cells)(spawn);
                self.of_where.push((spawn, cells));
                cells
            }
        };
        Cost {
            instances: base.instances.saturating_mul(rectangle),
            fill: base.fill * density * cells as f32,
        }
    }

    /// One emitter of the kind `id` at full density (a field's: one cell of it).
    fn kind(&mut self, id: ParticleKindId) -> Cost {
        let (kinds, depth) = (self.kinds, self.depth);
        *self.of_kind[usize::from(id.0)].get_or_insert_with(|| {
            let root = kinds.kind(id);
            let levels = depth as usize + 1;
            let instances: u64 = kinds.chain_instances(id).iter().take(levels).sum();
            let (mut counts, mut fill) = (1.0, 0.0);
            for (level, id) in kinds.chain(id).into_iter().take(levels).enumerate() {
                let kind = kinds.kind(id);
                if level > 0 {
                    counts *= kind.count as f32;
                }
                let alive = if root.is_burst() {
                    root.count as f32 * counts
                } else {
                    root.rate * (kind.life[0] + kind.life[1]) * 0.5 * counts
                };
                fill += alive * area(kind.scale);
            }
            Cost { instances, fill }
        })
    }
}

/// The cost of `row` alone ([`Costs::of`]).
#[cfg(test)]
fn cost(kinds: &Particles, row: &EmitterRow, depth: u32, cells: impl Fn(u16) -> u64) -> Cost {
    Costs::new(kinds, depth, cells).of(row)
}

/// What [`fit`] left out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Dropped {
    /// Fields that do not fit the budget alone.
    pub fields: usize,
    /// Ambient terrain emitters, the farthest from the player.
    pub ambient: usize,
}

/// Fits `list` to `budget`: a field that alone does not fit is left out; then, while the rows,
/// the instances, or the fill pass the budget, the ambient terrain emitters give way, the
/// farthest from the player first. Bursts, trails, creatures, and fields are never left out
/// that way. `cells` is how many cells of the mask have a field's `where` bits.
pub fn fit(
    list: &mut Emitters,
    kinds: &Particles,
    budget: Budget,
    cells: impl Fn(u16) -> u64,
) -> Dropped {
    let mut dropped = Dropped::default();
    let mut each = Costs::new(kinds, budget.chain_depth, cells);
    let costs: Vec<Cost> = list.rows.iter().map(|row| each.of(row)).collect();
    let mut keep = vec![true; costs.len()];
    for (i, row) in list.rows.iter().enumerate() {
        let over = costs[i].instances > budget.instances || costs[i].fill > budget.fill;
        if row.flags & EMITTER_FIELD != 0 && over {
            keep[i] = false;
            dropped.fields += 1;
        }
    }
    let kept = || keep.iter().zip(&costs).filter(|(k, _)| **k);
    let mut rows = kept().count();
    let mut instances: u64 = kept().map(|(_, c)| c.instances).sum();
    let mut fill: f32 = kept().map(|(_, c)| c.fill).sum();
    let over = |rows: usize, instances: u64, fill: f32| {
        rows > budget.emitters || instances > budget.instances || fill > budget.fill
    };
    if over(rows, instances, fill) {
        // The farthest first; of two as far, the later placed.
        let mut ambient: Vec<(u32, usize)> = (list.far.iter().enumerate())
            .filter_map(|(i, far)| far.map(|far| (far, i)))
            .collect();
        ambient.sort_unstable();
        while over(rows, instances, fill) {
            let Some((_, i)) = ambient.pop() else {
                break;
            };
            keep[i] = false;
            dropped.ambient += 1;
            rows -= 1;
            instances -= costs[i].instances;
            fill -= costs[i].fill;
        }
    }
    if dropped != Dropped::default() {
        let mut at = keep.iter();
        list.rows.retain(|_| *at.next().expect("a flag a row"));
        let mut at = keep.iter();
        list.far.retain(|_| *at.next().expect("a flag a row"));
    }
    dropped
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::particles::{Placer, Row};
    use crate::settings::Palette;
    use glam::{IVec2, Vec2};

    fn content() -> ascmearc_core::content::Content {
        ascmearc_assets::content().expect("builtin content")
    }

    #[test]
    fn the_amount_scales_the_frames_numbers() {
        let limits = ParticleLimits::default();
        let medium = Budget::of(&limits, GraphicsQuality::Medium, 1000);
        assert_eq!((medium.emitters, medium.instances), (16_384, 2_000_000));
        assert_eq!((medium.fill, medium.chain_depth), (4000.0, 2));
        let low = Budget::of(&limits, GraphicsQuality::Low, 1000);
        assert_eq!((low.emitters, low.instances), (4096, 500_000));
        assert_eq!((low.fill, low.chain_depth), (1000.0, 1));
        let max = Budget::of(&limits, GraphicsQuality::Max, 1000);
        assert_eq!((max.instances, max.chain_depth), (8_000_000, 3));
    }

    // The drop order under a tiny budget: ambient terrain emitters give way, the farthest
    // first; a burst and a creature's emitter stay whatever the budget is.
    #[test]
    fn the_farthest_ambient_emitters_give_way_first() {
        let content = content();
        let kinds = content.particles();
        let placer = Placer {
            kinds,
            palette: Palette::Default,
        };
        let sparks = kinds.kind_id("sconce_sparks").expect("a sconce's sparks");
        let splash = kinds.kind_id("splash").expect("a splash");
        let row = |n: u32| placer.of_kind(sparks, false, [n, 0], Vec2::ZERO);
        let mut list = Emitters::default();
        for (n, far) in [(0, 9), (1, 100), (2, 1), (3, 49)] {
            list.push_ambient(row(n), far);
        }
        list.push(placer.of_kind(splash, false, [4, 0], Vec2::ZERO).burst(1.0));
        list.push(row(5));
        let none = |_| 0;
        let roomy = Budget::of(kinds.limits(), GraphicsQuality::Max, 4000);
        let mut all = list.clone();
        assert_eq!(fit(&mut all, kinds, roomy, none), Dropped::default());
        assert!(all.same(&list));

        // Room for four rows: the two farthest ambient ones go.
        let mut four = list.clone();
        let tight = Budget {
            emitters: 4,
            ..roomy
        };
        let dropped = fit(&mut four, kinds, tight, none);
        assert_eq!((dropped.ambient, dropped.fields), (2, 0));
        let keys = |list: &Emitters| list.rows.iter().map(|r| r.key[0]).collect::<Vec<_>>();
        assert_eq!(keys(&four), [0, 2, 4, 5]);
        assert_eq!(four.far, [Some(9), Some(1), None, None]);

        // Room for nothing: every ambient one goes, and the rest stay.
        let mut least = list.clone();
        let nothing = Budget {
            instances: 0,
            ..roomy
        };
        assert_eq!(fit(&mut least, kinds, nothing, none).ambient, 4);
        assert_eq!(keys(&least), [4, 5]);

        // The fill counts too: a budget of one and a half sconces' sparks keeps the nearest.
        let one = cost(kinds, &row(0), roomy.chain_depth, none);
        assert!(one.fill > 0.0 && one.instances > 0);
        let mut ambient = Emitters::default();
        for (n, far) in [(0, 9), (1, 100), (2, 1)] {
            ambient.push_ambient(row(n), far);
        }
        let narrow = Budget {
            fill: one.fill * 1.5,
            ..roomy
        };
        assert_eq!(fit(&mut ambient, kinds, narrow, none).ambient, 2);
        assert_eq!(keys(&ambient), [2]);
    }

    // A field costs its rectangle in instances and its masked cells in fill; one that alone
    // passes the budget is not drawn.
    #[test]
    fn a_field_that_does_not_fit_alone_is_left_out() {
        let content = content();
        let kinds = content.particles();
        let placer = Placer {
            kinds,
            palette: Palette::Default,
        };
        let drop = kinds.kind_id("heavy_rain_drop").expect("heavy rain's drop");
        let field = (placer.of_kind(drop, false, [0, 0], Vec2::ZERO)).field(
            IVec2::new(100, 50),
            2,
            [0.0, f32::MAX],
        );
        let roomy = Budget::of(kinds.limits(), GraphicsQuality::Max, 4000);
        let wet = |spawn: u16| if spawn == 2 { 3000 } else { 0 };
        let one = cost(kinds, &field, roomy.chain_depth, wet);
        let slots = kinds.chain_instances(drop)[0];
        assert_eq!(one.instances, 5000 * slots);
        // 0.9 a second for 0.119 s, at a scale of 0.7, on 3000 cells.
        let expected = 0.9 * 0.119 * 0.49 * 3000.0;
        assert!((one.fill - expected).abs() < 0.5, "{one:?}");
        let mut list = Emitters::default();
        list.push(field);
        assert_eq!(
            fit(&mut list.clone(), kinds, roomy, wet),
            Dropped::default()
        );
        let tight = Budget {
            instances: one.instances - 1,
            ..roomy
        };
        assert_eq!(fit(&mut list, kinds, tight, wet).fields, 1);
        assert!(list.is_empty());
    }

    // A list of many rows of one kind and one `where` (the title's ash in tiles) counts the
    // mask once for each `where`, and each row costs what it costs alone.
    #[test]
    fn the_mask_is_counted_once_a_where_however_many_rows_share_it() {
        let content = content();
        let kinds = content.particles();
        let placer = Placer {
            kinds,
            palette: Palette::Default,
        };
        let drop = kinds.kind_id("heavy_rain_drop").expect("heavy rain's drop");
        let tile = |n: u32, spawn: u16| {
            (placer.of_kind(drop, false, [n, 0], Vec2::ZERO)).field(
                IVec2::new(4, 2),
                spawn,
                [0.0, f32::MAX],
            )
        };
        let asked = std::cell::Cell::new(0);
        let cells = |spawn: u16| {
            asked.set(asked.get() + 1);
            u64::from(spawn) * 100
        };
        let depth = Budget::of(kinds.limits(), GraphicsQuality::Max, 4000).chain_depth;
        let mut each = Costs::new(kinds, depth, cells);
        for n in 0..1000 {
            let row = tile(n, 1 + (n % 2) as u16);
            let alone = cost(kinds, &row, depth, |spawn| u64::from(spawn) * 100);
            assert_eq!(each.of(&row), alone, "row {n}");
        }
        assert_eq!(asked.get(), 2, "once for each of the two `where`s");
    }
}
