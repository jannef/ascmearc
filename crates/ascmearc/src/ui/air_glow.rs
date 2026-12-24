//! The air on the map (`data/looks/air_glow.toml`, `looks/air_glow.rs`; docs/dev/rendering.md
//! "The effects, one line each"): what the player perceives of the air on each cell, for the GPU
//! ([`of_view`]); the smoke of a fire out of sight drifts in through the cells not seen
//! (`PerceptionView::hidden_air`), shown only on those seen. The GPU does the rest (the engine's
//! solid field, `solid.wgsl`'s `spread`, and `console.wgsl`'s `through_air`): it spreads a
//! terrain's air round the walls, soft across cells, and the air dims what lies in it and glows
//! with the point lights' light that reaches it.

use super::particle_mask;
use crate::frontend::{AIR_WEATHER, air_word};
use crate::looks::{Looks, MaskSet};
use ascmearc_simulation::Pos;
use ascmearc_simulation::content::{TerrainId, ZoneKind};
use ascmearc_simulation::perception::{CellView, PerceptionView};
use glam::{IVec2, UVec2};

/// The air on the `size` cells from `origin`, row-major (`Solid::air` and `Solid::air_spread`):
/// each cell's own in sight, a byte (255 the thickest), the densest of its zone's (on the face of
/// smoke too) and the falling snow's on a cell under the open sky; and each cell's word
/// ([`air_word`]): the air its terrain gives (a burning cell's by the fire's clock, `fire`, as the
/// map draws it), whether air passes it (walkable or see-through, so a wall or a shut door stops
/// it), whether it is in sight, and whether its own air is the falling snow's alone.
/// Of the cells out of sight, only those the smoke of a fire out of sight comes through are
/// known; the rest are shut. Both empty when no cell holds or gives air.
pub(super) fn of_view(
    (view, looks): (&PerceptionView<'_>, &Looks),
    fire: &[(Pos, TerrainId)],
    origin: IVec2,
    size: UVec2,
) -> (Vec<u8>, Vec<u16>) {
    let (content, def) = (view.content(), &looks.air_glow);
    let snow = match view.weather() {
        Some(weather) if view.snows() => def.snow(weather),
        _ => 0.0,
    };
    let cell = |p: Pos| match view.cell(p) {
        CellView::Visible(t) => CellView::Visible(super::shown_terrain(fire, p).unwrap_or(t)),
        seen => seen,
    };
    let mut gives = false;
    let mut word = |terrain, open, seen| {
        let air = def.terrain(terrain);
        gives |= air.is_some();
        air_word(
            air.map_or(0.0, |a| a.density),
            air.map_or(0, |a| a.reach),
            open,
            seen,
        )
    };
    let (w, h) = (size.x as i32, size.y as i32);
    let mut own = vec![0; (w * h) as usize];
    let mut words = vec![0; own.len()];
    for (i, (own, at)) in (0..).zip(own.iter_mut().zip(&mut words)) {
        let p = Pos::new(origin.x + i % w, origin.y + i / w);
        let CellView::Visible(terrain) = cell(p) else {
            if view.smoke_face(p) {
                *own = (def.zone(ZoneKind::Smoke) * 255.0).round() as u8;
                *at = air_word(0.0, 0, true, true);
            }
            continue;
        };
        let t = content.terrain(terrain);
        *at = word(terrain, t.walkable || t.transparent, true);
        let sky = snow > 0.0 && particle_mask::masks(view, looks, &cell, p).contains(MaskSet::SKY);
        let zone = view.zone_at(p).map_or(0.0, |k| def.zone(k));
        if sky && zone == 0.0 {
            *at |= AIR_WEATHER;
        }
        *own = (zone.max(if sky { snow } else { 0.0 }) * 255.0).round() as u8;
    }
    for a in view.hidden_air(def.reach(), |t| def.terrain(t).is_some()) {
        let (x, y) = (a.pos.x - origin.x, a.pos.y - origin.y);
        if (0..w).contains(&x) && (0..h).contains(&y) {
            words[(y * w + x) as usize] = word(a.terrain, a.open, false);
        }
    }
    if !gives && own.iter().all(|&a| a == 0) {
        return (Vec::new(), Vec::new());
    }
    (own, words)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::LOOKS;

    #[test]
    fn the_smoke_of_a_fire_out_of_sight_is_sent_with_the_cells_it_drifts_through() {
        let mut files = ascmearc_assets::files();
        files.insert(
            "levels/bend.toml",
            "name = \"Bend\"\nambient = [255, 255, 255, 0]\nmap = '''\n\
             ######\n#@..##\n###.##\n##F.##\n######\n'''\n[legend]\n\".\" = \"floor\"\n\
             \"#\" = \"wall\"\n\"F\" = \"burning_wood\"\n\
             \"@\" = { terrain = \"floor\", spawn = \"player\" }\n",
        );
        files.insert(
            "scenarios/bend.toml",
            "name = \"B\"\nstart_level = \"bend\"\n",
        );
        let content = std::sync::Arc::new(
            ascmearc_simulation::content::Content::load(&files).expect("content"),
        );
        let mut world = ascmearc_simulation::World::new(content, "bend", None).expect("world");
        let view = world.perception();
        let (own, words) = of_view((&view, &LOOKS), &[], IVec2::ZERO, UVec2::new(6, 5));
        let (fire, seen) = (Pos::new(2, 3), Pos::new(3, 2));
        assert!(!view.is_visible(fire) && view.is_visible(seen));
        let air = &LOOKS.air_glow;
        let burning = view
            .content()
            .terrain_id("burning_wood")
            .expect("a burning terrain");
        let smoke = air.terrain(burning).expect("a fire gives air");
        let at = |p: Pos| (p.y * 6 + p.x) as usize;
        assert_eq!(
            words[at(fire)],
            air_word(smoke.density, smoke.reach, true, false)
        );
        assert_eq!(
            words[at(Pos::new(3, 3))],
            air_word(0.0, 0, true, false),
            "passes, unseen"
        );
        assert_eq!(words[at(seen)], air_word(0.0, 0, true, true));
        assert_eq!(
            words[at(Pos::new(0, 1))],
            air_word(0.0, 0, false, true),
            "a wall: shut"
        );
        assert!(own.iter().all(|&a| a == 0), "no zone, no snow");
        // A zone's air lies on its own cells in sight, smoke's on its face, and nowhere else.
        let spot = Pos::new(3, 1);
        for kind in [ZoneKind::Fire, ZoneKind::Smoke] {
            let lay = format!("zone:{}@{},{},0", kind.id(), spot.x, spot.y);
            world.apply(&lay.parse().expect("parses"));
            let view = world.perception();
            let (own, _) = of_view((&view, &LOOKS), &[], IVec2::ZERO, UVec2::new(6, 5));
            let byte = (LOOKS.air_glow.zone(kind) * 255.0).round() as u8;
            assert!(byte > 0 && view.smoke_face(spot) == (kind == ZoneKind::Smoke));
            for (i, &a) in own.iter().enumerate() {
                assert_eq!(a, if i == at(spot) { byte } else { 0 }, "{kind:?} {i}");
            }
        }
    }

    #[test]
    fn falling_snow_is_told_from_the_gas_in_it() {
        let content = crate::test_support::CONTENT.clone();
        let mut world = ascmearc_simulation::World::new(content, "winter", None).expect("world");
        let gas = world
            .perception()
            .viewer()
            .step(ascmearc_simulation::Dir::E);
        let lay = format!("skip:5h weather:heavy zone:fouled@{},{},0", gas.x, gas.y);
        for action in ascmearc_simulation::action::parse_actions(&lay).expect("parses") {
            world.apply(&action);
        }
        let (origin, size) = (IVec2::new(gas.x - 1, gas.y), UVec2::new(2, 1));
        let (own, words) = of_view((&world.perception(), &LOOKS), &[], origin, size);
        assert!(own.iter().all(|&a| a > 0), "{own:?}");
        let weather = words.iter().map(|w| w & AIR_WEATHER != 0);
        assert_eq!(weather.collect::<Vec<_>>(), [true, false]);
    }
}
