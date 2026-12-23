//! The snow the player perceives (the model is [`crate::snow`]):
//! under the open sky only, as the weather is, whether it snows, the pack's depth, and each seen
//! cell's snow with its mark counted. A remembered cell shows today's pack on its remembered
//! terrain, without marks: the pack is the same everywhere, so nothing leaks. Seen blood the
//! snow has buried is left out ([`crate::snow::buries`]). How damp the open ground is after rain or a
//! thaw is perceived with it, the same everywhere too ([`weather::damp`]).

use super::{Seeing, Sight, Viewing};
use crate::geom::Pos;
use crate::snow::Cover;
use crate::weather;

/// What the player perceives of the snow, under the open sky.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct SeenSnow {
    /// Whether it snows where the player is.
    pub snows: bool,
    /// The pack's depth on open ground, in µm: a cell's share is taken of it as the rules take
    /// it (`snow::on_cell`), so look mode names the band a step is priced by.
    pub pack: u32,
    /// How damp the open ground is, 0 to 255 ([`weather::damp`]).
    pub damp: u8,
    /// The seen cells with a mark, in position order, each with its snow in mm and how far it
    /// is packed ([`Cover::packed_share`]).
    pub marked: Vec<(Pos, u32, u8)>,
}

impl SeenSnow {
    /// The snow of seen cell `p` with a mark, in mm, and how far it is packed, if it has one.
    pub fn marked_at(&self, p: Pos) -> Option<(u32, u8)> {
        let i = self.marked.binary_search_by_key(&p, |&(q, ..)| q).ok()?;
        let (_, mm, packed) = self.marked[i];
        Some((mm, packed))
    }
}

/// The snow the player perceives through `seeing` under `cover`; `None` where they are not
/// under the open sky.
pub(super) fn seen(v: &Viewing<'_>, seeing: &Seeing, cover: &Cover<'_>) -> Option<SeenSnow> {
    v.sky.as_ref()?;
    let (state, content) = (v.state, v.content);
    let over = state.weather_over(content, &state.here().id);
    let (seed, now, climate) = (state.seed, state.time, state.climate(content));
    let snows = weather::snows(seed, now, climate, over.as_ref());
    let set = [over.as_ref(), state.past_weather.as_ref()];
    let damp = weather::damp(seed, now, climate, set, cover);
    let marks = &v.level.snow_marks;
    let seen = |p: &Pos| seeing.sight.get(*p) == Some(&Sight::Seen);
    // Whichever is fewer, the marks or the cells in view, is walked.
    let mut cells: Vec<Pos> = if marks.len() <= seeing.visible_cells.len() {
        marks.keys().copied().filter(seen).collect()
    } else {
        let mut cells: Vec<Pos> = (seeing.visible_cells.iter().copied())
            .filter(|p| seen(p) && marks.contains_key(p))
            .collect();
        cells.sort_unstable();
        cells
    };
    cells.dedup();
    let def = content.climate().snow();
    let marked = (cells.into_iter())
        .map(|p| {
            let mm = crate::snow::on_cell(v.level, content, cover, p) / 1000;
            let packed = def.map_or(0, |d| cover.packed_share(v.level.snow_marks.get(&p), d));
            (p, mm, packed)
        })
        .collect();
    Some(SeenSnow {
        snows,
        pack: cover.pack.depth(),
        damp,
        marked,
    })
}

/// `blood`, the cells whose blood the player sees, without those the snow has buried.
pub(super) fn unburied(v: &Viewing<'_>, cover: &Cover<'_>, mut blood: Vec<Pos>) -> Vec<Pos> {
    if v.sky.is_none() || cover.total == 0 {
        return blood;
    }
    blood.retain(|p| {
        (v.level.blood.get(p))
            .is_none_or(|stain| !crate::snow::buries(v.level, v.content, cover, *p, stain.spilled))
    });
    blood
}
