//! Snow on the levels (the model is [`crate::snow`]): how much a cell
//! holds, the marks steps, heat, and digging leave in it, and the snow cover kept up with the
//! clock.
//!
//! **A cell's snow** ([`crate::snow::on_cell`]): none where it is not under the open sky (a place that is not
//! sky-exposed, a dungeon, a rock chunk, a tunnel; terrain `roofed`); there, the pack's depth,
//! or its mark's, times its terrain's `snow` percent. The rules read it so ([`World::snow_at`]):
//! a step is dearer by its depth band ([`World::snow_step`], `world/turn/schedule.rs`).
//!
//! **Marks** (`LevelState::snow_marks`, [`crate::snow::Mark`]): a step onto a cell with snow
//! (any creature's, the player's too; none of one that flies or is incorporeal,
//! [`World::tread_snow`]) packs it, so its depth falls with each step and never reaches zero.
//! Fire or heat (a cell that catches fire, a heat burst), digging, and ice forming on water,
//! which held none ([`crate::world::LevelState::ice_formed`]), clear it: the cell holds only the
//! snow fallen since. A mark is dropped once fresh snow has filled it (at once when the pack has
//! melted), as the clock moves ([`World::update_snow`]); a square stored keeps none
//! (`world/turn/stored.rs`).

use crate::content::{Content, Trait};
use crate::geom::Pos;
use crate::snow::{Cover, Mark};
use crate::time::GameTime;
use crate::world::{ActorId, World, WorldState};

/// Brings the snow cover of `curves` up to the clock of `state`, when the climate has snow;
/// `true` if it moved. Below ground too: on the way up the land is loaded and stepped on before
/// the clock moves again.
pub(in crate::world) fn bring_cover(
    curves: &mut super::ice_curve::IceCurves,
    state: &WorldState,
    content: &Content,
) -> bool {
    if content.climate().snow().is_none() {
        return false;
    }
    let k = state.time.seconds() / crate::ice::TICK;
    if curves.snow_tick() == Some(k) {
        return false;
    }
    curves.snow_to(state.climate(content), state.seed, k);
    true
}

impl crate::world::LevelState {
    /// Drops the marks fresh snow has filled under `cover`: where the snow fallen since a mark
    /// reaches the pack's (all of them when the pack has melted).
    pub(in crate::world) fn drop_filled_marks(&mut self, cover: &Cover<'_>) {
        let water = u64::from(cover.pack.water);
        self.snow_marks
            .retain(|_, mark| cover.fallen_since(mark.since) < water);
    }

    /// Ice formed at `p` at the middle of tick `k`: the snow there lies from then on, a mark,
    /// unless a later one is there (module docs). None out of the sky, where no snow lies and
    /// nothing would drop it.
    pub(crate) fn ice_formed(&mut self, p: Pos, k: u64) {
        if !self.record_at(p).kind.is_sky_exposed() {
            return;
        }
        let time = GameTime::from_seconds(crate::ice::tick_moment(k));
        let mark = self.snow_marks.entry(p).or_insert(Mark::cleared(time));
        if mark.since < time {
            *mark = Mark::cleared(time);
        }
    }
}

impl World {
    /// The snow at `p` on the player's level, in µm (module docs).
    pub(in crate::world) fn snow_at(&self, p: Pos) -> u32 {
        let cover = self.ice_curves.cover().unwrap_or(Cover::NONE);
        crate::snow::on_cell(self.state.current(), &self.content, &cover, p)
    }

    /// How much dearer a step onto `p` is for its snow, in percent: its depth band's `step`
    /// (`[snow]` in `data/weather.toml`); 0 without snow.
    pub(in crate::world) fn snow_step(&self, p: Pos) -> u32 {
        let Some(def) = self.content.climate().snow() else {
            return 0;
        };
        def.band(self.snow_at(p) / 1000)
            .map_or(0, |band| u32::from(band.step))
    }

    /// Actor `id` has stepped onto `at`: it packs the snow there (module docs), unless it
    /// flies, floats, or is incorporeal (`CreatureDef::flies`; nothing of an incorporeal one
    /// presses down, as on ice).
    pub(in crate::world) fn tread_snow(&mut self, id: ActorId, at: Pos) {
        let Some(def) = self.content.climate().snow() else {
            return;
        };
        if self.has_trait(id, Trait::Weightless) || self.snow_at(at) == 0 {
            return;
        }
        let (cover, now) = (
            self.ice_curves.cover().unwrap_or(Cover::NONE),
            self.state.time,
        );
        let marks = &mut self.state.current_mut().snow_marks;
        let mark = cover.trodden(marks.get(&at), now, def);
        marks.insert(at, mark);
    }

    /// Clears the snow at `p` on the player's level now, if it holds any (module docs).
    pub(in crate::world) fn clear_snow(&mut self, p: Pos) {
        if self.snow_at(p) > 0 {
            let now = self.state.time;
            (self.state.current_mut().snow_marks).insert(p, Mark::cleared(now));
        }
    }

    /// Brings the snow cover up to the clock, and drops the marks on the player's level fresh
    /// snow has filled (module docs).
    pub(in crate::world) fn update_snow(&mut self) {
        if !bring_cover(&mut self.ice_curves, &self.state, &self.content) {
            return;
        }
        let cover = self.ice_curves.cover().unwrap_or(Cover::NONE);
        let level = self.state.current_mut();
        if !level.snow_marks.is_empty() {
            level.drop_filled_marks(&cover);
        }
    }
}
