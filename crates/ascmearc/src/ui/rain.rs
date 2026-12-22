//! Rain, and any weather's particles: faint drops falling on every visible cell under the open
//! sky, small splashes on open ground, and rings on still water, while it rains where the
//! player is.
//!
//! The weather comes from the perception snapshot ([`PerceptionView::weather`], known only under
//! the open sky). Its particles are the weather's placements (`data/weather.toml`), each a
//! `field` of a kind (`data/looks/particles/weather.toml`): one emitter row over what is in sight of the view and
//! of the mask's margin round it, which the engine spawns on every cell that has the placement's
//! `where` masks (`ui/particle_mask.rs`: `sky` is the rain rule), keyed by the cell's level
//! position, so the rain stays put while the camera scrolls. A drop's kind shows only `over`
//! the `sky` and is cut pixel by pixel at a roof's or a wall's edge (`clip`), so rain never
//! falls under a roof, over a building's walls, or where the player does not see. Drops are
//! lit like other particles: faint in the dark, catching a lantern's light. While it snows
//! ([`PerceptionView::snows`]) the weather's `snow` placements fall instead: slow faint flakes
//! under the open sky, no splashes, no rings. Off with the `weather` effect switch; the darker
//! light of a rainy day is gameplay light and stays.
//!
//! [`PerceptionView::weather`]: ascmearc_core::perception::PerceptionView::weather
//! [`PerceptionView::snows`]: ascmearc_core::perception::PerceptionView::snows

use crate::client::watch::Tracked;
use crate::game::Game;
use crate::looks::{MaskSet, ParticleTrigger, Placement, Source};
use crate::render::Effects;
use crate::render::particles::{Emitters, Placer, Row, key};
use glam::IVec2;

/// Seed salts that keep the rain's emitters apart from each other and from a cell's own
/// particles.
const DROPS: u64 = 0x7261_696e_0000_0001;
const SPLASH: u64 = 0x7261_696e_0000_0002;
const RIPPLES: u64 = 0x7261_696e_0000_0003;

/// The seed salt of a field that spawns on the cells with the masks `spawn`: the rings', the
/// splashes', or the drops'.
fn salt(spawn: MaskSet) -> u64 {
    if spawn.contains(MaskSet::STILL_WATER) {
        RIPPLES
    } else if spawn.contains(MaskSet::GROUND) {
        SPLASH
    } else {
        DROPS
    }
}

/// The rows of a weather's `fields` over the `size` cells from `origin`: one each, two on the
/// same cells kept apart by their keys.
fn fields(placer: Placer, fields: &[Placement], origin: IVec2, size: IVec2, out: &mut Emitters) {
    for (i, field) in fields.iter().enumerate() {
        if field.on != ParticleTrigger::Field {
            continue;
        }
        let same = fields[..i].iter().filter(|f| f.spawn == field.spawn);
        let light = field.when.light.unwrap_or_default();
        let light = [light.min.unwrap_or(0.0), light.max.unwrap_or(f32::MAX)];
        let row = placer.row(
            field,
            key(salt(field.spawn), same.count()),
            origin.as_vec2(),
        );
        out.push(row.field(size, field.spawn.bits(), light));
    }
}

/// Places the weather's particles over `sight`, the rectangle of the mask's cells in sight
/// (`particle_mask::Mask::sight`: the map grid's and its margin's, since a drop is born above
/// its cell and falls into the view from below its edge). A field spawns nowhere else, so it
/// is no larger: the engine walks every cell of a field's rectangle each frame.
pub(super) fn emit(
    game: &Tracked<Game>,
    effects: &Effects,
    placer: Placer,
    sight: Option<(IVec2, IVec2)>,
    out: &mut Emitters,
) {
    if !effects.weather {
        return;
    }
    let view = game.world.perception();
    let (Some(weather), Some((origin, size))) = (view.weather(), sight) else {
        return;
    };
    let source = match view.snows() {
        true => Source::Snow(weather),
        false => Source::Weather(weather),
    };
    fields(placer, placer.kinds().on(source), origin, size, out);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::LOOKS;

    /// How fast the first of `rows`'s kinds falls, in cells a second.
    fn drops_speed(
        rows: &[crate::frontend::particles::EmitterRow],
        kinds: &crate::looks::Particles,
    ) -> f32 {
        kinds.kinds()[rows[0].kind as usize].velocity[1]
    }
    use crate::frontend::particles::{self as seam, EmitterRow};
    use crate::settings::Palette;
    use ascmearc_core::weather::Weather;

    #[test]
    fn rain_is_fields_while_it_rains_and_heavier_rain_is_denser() {
        let kinds = &LOOKS.particles;
        let placer = Placer {
            looks: &LOOKS,
            palette: Palette::Default,
        };
        let rows = |weather: Weather| {
            let mut out = Emitters::default();
            let (origin, size) = (IVec2::new(-4, 3), IVec2::new(20, 10));
            fields(
                placer,
                kinds.on(Source::Weather(weather)),
                origin,
                size,
                &mut out,
            );
            out.rows().to_vec()
        };
        assert!(rows(Weather::Clear).is_empty() && rows(Weather::Overcast).is_empty());
        let (light, heavy) = (rows(Weather::Rain), rows(Weather::HeavyRain));
        assert_eq!((light.len(), heavy.len()), (3, 3));
        let sky = MaskSet::SKY;
        let wheres = [
            sky,
            sky.union(MaskSet::GROUND),
            sky.union(MaskSet::STILL_WATER),
        ];
        let rate = |row: &EmitterRow| kinds.kinds()[row.kind as usize].rate;
        for ((light, heavy), spawn) in light.iter().zip(&heavy).zip(wheres) {
            for row in [light, heavy] {
                assert!(row.flags & seam::EMITTER_FIELD != 0);
                assert_eq!(row.flags & seam::EMITTER_OVER, 0, "under the creatures");
                let bits = (row.flags >> seam::EMITTER_WHERE_SHIFT) & 0xffff;
                assert_eq!(bits, u32::from(spawn.bits()));
                assert_eq!(row.origin, [-4.0, 3.0]);
                assert_eq!(row.field, [20.0, 10.0, 0.0, f32::MAX]);
                assert_eq!(
                    row.span,
                    [f32::NEG_INFINITY, f32::INFINITY],
                    "already falling"
                );
            }
            assert!(rate(heavy) > rate(light) * 2.0);
        }
        // The three fields are kept apart.
        assert!(light[0].key != light[1].key && light[1].key != light[2].key);
        // While it snows, flakes only: one field under the open sky, slow, faint, never glowing.
        for weather in [Weather::Rain, Weather::HeavyRain] {
            let mut out = Emitters::default();
            fields(
                placer,
                kinds.on(Source::Snow(weather)),
                IVec2::ZERO,
                IVec2::new(4, 4),
                &mut out,
            );
            let [row] = out.rows() else {
                panic!("one field of flakes in {weather}");
            };
            let bits = (row.flags >> seam::EMITTER_WHERE_SHIFT) & 0xffff;
            assert_eq!(bits, u32::from(MaskSet::SKY.bits()));
            let flake = &kinds.kinds()[row.kind as usize];
            assert!(flake.velocity[1] > 0.0 && flake.velocity[1] < drops_speed(&light, kinds));
            assert!(flake.alpha.iter().all(|p| p.a < 0.6) && flake.glow == 0.0);
            assert!(flake.over.contains(MaskSet::SKY) && flake.clip);
        }
        // Drops fall down and to the left, lean that way, are faint, and never glow.
        let drops = &kinds.kinds()[light[0].kind as usize];
        assert_eq!(drops.id, "rain_drop");
        assert!(drops.velocity[0] < 0.0 && drops.velocity[1] > 0.0);
        assert!(drops.alpha.iter().all(|p| p.a < 0.6) && drops.glow == 0.0);
        assert!(drops.over.contains(MaskSet::SKY) && drops.clip);
    }
}
