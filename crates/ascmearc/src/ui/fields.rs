//! The content's own fields: each `[[placement]]` with `on = "field"` in `data/particles/` (the
//! ash falling on the overworld, `ash.toml`) whose conditions hold is one emitter row over what
//! is in sight, as a weather's are (`ui/rain.rs`): the engine spawns its kind on every cell of
//! the rectangle that has the placement's `where` masks, and only cells the player sees have
//! any mask bit (`ui/particle_mask.rs`).
//!
//! The conditions (`when`) are read from the perception snapshot: the level's kind, the sun, the
//! weather the player knows, and the air where they stand; `light` goes to the engine, which tests
//! it cell by cell. `within` is a source's distance from the player, so a field (whose sources
//! are every cell) ignores it. Off with the `particles` switch.

use crate::client::watch::Tracked;
use crate::game::Game;
use crate::render::Effects;
use crate::render::particles::{Emitters, Placer, Row, key};
use ascmearc_core::content::{ParticleTrigger, Placement, PlacementWhen, Sun};
use ascmearc_core::perception::PerceptionView;
use glam::IVec2;

/// The seed salt that keeps these fields apart from the weather's and from a cell's own
/// particles.
const FIELDS: u64 = 0x6669_656c_6400_0000;

/// Whether `when`'s conditions that a field reads hold in what the player perceives.
fn holds(when: &PlacementWhen, view: &PerceptionView<'_>) -> bool {
    let sun = when
        .sun
        .is_none_or(|want| (view.sun()).is_some_and(|sun| sun.is_up() == (want == Sun::Up)));
    let weather = (when.weather.as_ref())
        .is_none_or(|list| view.weather().is_some_and(|w| list.contains(&w)));
    let level = (when.level.as_ref()).is_none_or(|list| list.contains(&view.level_kind()));
    let air = (when.temperature.as_ref())
        .is_none_or(|span| span.holds(view.temperature().tenths() as f32 / 10.0));
    sun && weather && level && air
}

/// The rows of the `placements` that are fields and hold in `view`, over the `size` cells from
/// `origin`.
fn fields(
    placer: Placer,
    view: &PerceptionView<'_>,
    placements: &[Placement],
    (origin, size): (IVec2, IVec2),
    out: &mut Emitters,
) {
    for (i, field) in placements.iter().enumerate() {
        if field.on != ParticleTrigger::Field || !holds(&field.when, view) {
            continue;
        }
        let light = field.when.light.unwrap_or_default();
        let light = [light.min.unwrap_or(0.0), light.max.unwrap_or(f32::MAX)];
        let row = placer.row(field, key(FIELDS, i), origin.as_vec2());
        out.push(row.field(size, field.spawn.bits(), light));
    }
}

/// Places the content's fields over `sight`, the rectangle of the mask's cells in sight
/// (`particle_mask::Mask::sight`).
pub(super) fn emit(
    game: &Tracked<Game>,
    effects: &Effects,
    placer: Placer,
    sight: Option<(IVec2, IVec2)>,
    out: &mut Emitters,
) {
    let Some(sight) = sight.filter(|_| effects.particles) else {
        return;
    };
    let view = game.world.perception();
    fields(placer, &view, placer.kinds.placements(), sight, out);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frontend::particles as seam;
    use crate::settings::Palette;
    use ascmearc_core::World;
    use ascmearc_core::action::parse_actions;
    use ascmearc_core::content::MaskSet;
    use std::sync::Arc;

    fn rows(scenario: &str, actions: &str) -> Vec<seam::EmitterRow> {
        let content = Arc::new(ascmearc_assets::content().expect("builtin content"));
        let mut world = World::new(content.clone(), scenario, None).expect("world");
        for action in parse_actions(actions).expect("actions") {
            world.apply(&action);
        }
        let placer = Placer {
            kinds: content.particles(),
            palette: Palette::Default,
        };
        let mut out = Emitters::default();
        let sight = (IVec2::new(-4, 3), IVec2::new(20, 10));
        let view = world.perception();
        fields(
            placer,
            &view,
            content.particles().placements(),
            sight,
            &mut out,
        );
        out.rows().to_vec()
    }

    #[test]
    fn ash_falls_on_the_overworld_only() {
        let content = ascmearc_assets::content().expect("builtin content");
        let kinds = content.particles();
        for weather in ["clear", "rain"] {
            let rows = rows("world", &format!("weather:{weather}"));
            let ash: Vec<_> = (rows.iter())
                .filter(|r| kinds.kinds()[r.kind as usize].id == "ash_fall")
                .collect();
            assert_eq!(ash.len(), 1, "{weather}");
            let row = ash[0];
            assert!(row.flags & seam::EMITTER_FIELD != 0);
            let bits = (row.flags >> seam::EMITTER_WHERE_SHIFT) & 0xffff;
            assert_eq!(bits, u32::from(MaskSet::SKY.bits()));
            assert_eq!(row.origin, [-4.0, 3.0]);
            assert_eq!(row.field[..2], [20.0, 10.0]);
        }
        // Not in a dungeon, nor in a local area of the overworld.
        let ash = |scenario| {
            (rows(scenario, "").iter()).any(|r| kinds.kinds()[r.kind as usize].id == "ash_fall")
        };
        assert!(!ash("showcase"));
        assert!(!ash("forest"));
    }

    #[test]
    fn motes_drift_only_in_strong_light_under_a_roof() {
        // fx-eye-candy 4.11: each field row's spawn masks and light range.
        let content = ascmearc_assets::content().expect("builtin content");
        let kinds = content.particles();
        let motes = |scenario: &str| -> Vec<(u32, [f32; 2])> {
            (rows(scenario, "").iter())
                .filter(|r| kinds.kinds()[r.kind as usize].id == "light_motes")
                .map(|r| {
                    let bits = (r.flags >> seam::EMITTER_WHERE_SHIFT) & 0xffff;
                    (bits, [r.field[2], r.field[3]])
                })
                .collect()
        };
        let roofed = u32::from(MaskSet::ROOFED.union(MaskSet::GROUND).bits());
        let ground = u32::from(MaskSet::GROUND.bits());
        // A town: only its buildings' floors, where lamps or the sun through a door light them.
        assert_eq!(motes("ceaptun"), [(roofed, [1.1, f32::MAX])]);
        // A dungeon has no roof of its own, so its floor's motes ask for a brazier's light.
        assert_eq!(
            motes("showcase"),
            [(roofed, [1.1, f32::MAX]), (ground, [2.1, f32::MAX])]
        );
        // The overworld has no roofed cell, so the row spawns nowhere there.
        assert_eq!(motes("world"), [(roofed, [1.1, f32::MAX])]);
    }

    #[test]
    fn drips_fall_into_still_water_in_a_dungeon_only() {
        let content = ascmearc_assets::content().expect("builtin content");
        let kinds = content.particles();
        let drips = |scenario: &str| -> Vec<seam::EmitterRow> {
            (rows(scenario, "").into_iter())
                .filter(|r| kinds.kinds()[r.kind as usize].id == "drip")
                .collect()
        };
        let [row] = drips("showcase")[..] else {
            panic!("one field of drips in the hub");
        };
        assert!(row.flags & seam::EMITTER_FIELD != 0);
        let bits = (row.flags >> seam::EMITTER_WHERE_SHIFT) & 0xffff;
        assert_eq!(bits, u32::from(MaskSet::STILL_WATER.bits()));
        // Its ring follows each drop: the kind row names it.
        let drip = kinds.kind_id("drip").expect("drip");
        let ring = kinds.kind_id("drip_ring").expect("drip_ring");
        assert_eq!(kinds.kind(drip).then, Some(ring));
        // Not under the sky: the overworld, the forest, the courtyard.
        for scenario in ["world", "forest", "courtyard"] {
            assert!(drips(scenario).is_empty(), "{scenario}");
        }
    }

    #[test]
    fn fireflies_need_a_clear_mild_night_outdoors() {
        let content = ascmearc_assets::content().expect("builtin content");
        let kinds = content.particles();
        let fireflies = |actions: &str| {
            (rows("forest", actions).iter())
                .filter(|r| kinds.kinds()[r.kind as usize].id == "firefly")
                .count()
        };
        // 1445-07-12 22:30 in the forest: a clear summer night at about 21 °C.
        let night = "skip:5800h weather:clear";
        assert_eq!(fireflies(night), 1);
        // Not by day, nor under rain, nor on a cold night (November, about 2 °C).
        assert_eq!(fireflies("skip:5792h weather:clear"), 0);
        assert_eq!(fireflies("skip:5800h weather:rain"), 0);
        assert_eq!(fireflies("weather:clear skip:15h"), 0);
        // Not in a dungeon or on the overworld.
        assert_eq!(fireflies_in("showcase"), 0);
        assert_eq!(fireflies_in("world"), 0);
        // Over grass and bushes under the sky, and only where there is some light.
        let row = rows("forest", night)
            .into_iter()
            .find(|r| kinds.kinds()[r.kind as usize].id == "firefly")
            .expect("a firefly field");
        let bits = (row.flags >> seam::EMITTER_WHERE_SHIFT) & 0xffff;
        let meadow = (kinds.masks().iter().position(|m| m.id == "meadow")).expect("meadow");
        let want = MaskSet::SKY.union(MaskSet::content(meadow));
        assert_eq!(bits, u32::from(want.bits()));
        assert!(row.field[2] > 0.0, "a light floor: {:?}", row.field);
    }

    fn fireflies_in(scenario: &str) -> usize {
        let content = ascmearc_assets::content().expect("builtin content");
        let kinds = content.particles();
        (rows(scenario, "skip:5800h weather:clear").iter())
            .filter(|r| kinds.kinds()[r.kind as usize].id == "firefly")
            .count()
    }

    #[test]
    fn conditions_are_read_from_perception() {
        let content = Arc::new(ascmearc_assets::content().expect("builtin content"));
        let mut world = World::new(content, "world", None).expect("world");
        for action in parse_actions("skip:2h weather:rain").expect("actions") {
            world.apply(&action);
        }
        let view = world.perception();
        let when = |text: &str| -> PlacementWhen { toml::from_str(text).expect("when") };
        assert!(holds(&PlacementWhen::default(), &view));
        assert!(holds(&when("level = [\"overworld\"]"), &view));
        assert!(!holds(&when("level = [\"dungeon\", \"outdoor\"]"), &view));
        // 10:00: the sun is up (it rose about 08:05).
        assert!(holds(&when("sun = \"up\""), &view));
        assert!(!holds(&when("sun = \"down\""), &view));
        assert!(holds(&when("weather = [\"rain\", \"heavy_rain\"]"), &view));
        assert!(!holds(&when("weather = [\"clear\"]"), &view));
        let air = view.temperature().tenths() as f32 / 10.0;
        let span = |min: f32, max: f32| format!("temperature = {{ min = {min}, max = {max} }}");
        assert!(holds(&when(&span(air - 1.0, air + 1.0)), &view));
        assert!(!holds(&when(&span(air + 1.0, air + 2.0)), &view));
    }
}
