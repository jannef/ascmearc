//! Cloud shadows under the open sky (`docs/design/fx-eye-candy.md` 4.3): by day in clear
//! weather, wide soft patches where the sunlight is a little dimmer drift slowly east over the
//! map, on the overworld and on every outdoor level. Visual only: the rules never read them, and
//! they only ever take light away.
//!
//! [`shadows`] says whether they show and at which scale, from the perception snapshot (the
//! level's kind, the sun, the weather) and the `weather` switch. The GPU draws them
//! (`compose_light.wgsl`'s `cloud`): the share of the sky's light a cell keeps is a pure
//! function of its level position and the frame's visual time, two octaves of value noise
//! carried by the wind. Only the sky's light is scaled (`render/lighting.rs` packs the sun's
//! apart), so the patches show only where the sun lights a cell the player sees, never on
//! remembered cells or in the shade.

use super::Effects;
use crate::frontend::CloudShadows;
use ascmearc_simulation::content::LevelKind;
use ascmearc_simulation::perception::PerceptionView;
use ascmearc_simulation::weather::Weather;

/// The most of the sun's direct light a patch takes away, at its heart. The sky's and the
/// lamps' light stays, so a cell darkens by less.
pub(crate) const DEPTH: f32 = 0.25;
/// The noise below which there is no cloud: about half the map is under some cloud, its
/// thinner edges included.
const THRESHOLD: f32 = 0.5;
/// How far above the threshold the noise rises to the patch's full depth: its soft edge.
const EDGE: f32 = 0.22;
/// The overworld's patches: a cell there is a journey, so a cloud's shadow is about twelve
/// cells across and drifts about a cell every three seconds, east and a little south (the title
/// scene's clouds drift east).
const OVERWORLD: (f32, [f32; 2]) = (12.0, [0.33, 0.08]);
/// An outdoor level's patches: a cell there is a few paces, so one cloud's shadow is wider than
/// much of the view and drifts faster across it, its soft edge passing in a quarter of a minute.
const OUTDOOR: (f32, [f32; 2]) = (36.0, [0.7, 0.17]);

/// The cloud shadows now, or `None` when there are none: on a level not under the open sky
/// (a dungeon), with the sun down, in any weather but clear (overcast light is flat), or with the
/// `weather` switch off. With `motion` off they stand where they are at time 0.
pub fn shadows(view: &PerceptionView<'_>, effects: &Effects) -> Option<CloudShadows> {
    let (size, wind) = match view.level_kind() {
        LevelKind::Overworld => OVERWORLD,
        LevelKind::Outdoor => OUTDOOR,
        LevelKind::Dungeon => return None,
    };
    let shows = effects.weather
        && view.sun().is_some_and(|sun| sun.is_up())
        && view.weather() == Some(Weather::Clear);
    shows.then_some(CloudShadows {
        size,
        wind,
        moves: effects.motion,
        depth: DEPTH,
        threshold: THRESHOLD,
        edge: EDGE,
    })
}
