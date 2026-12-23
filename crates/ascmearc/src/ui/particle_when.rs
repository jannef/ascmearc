//! A placement's conditions (`when`, docs/design/particles.md §3.2), read against the perception
//! snapshot: the sun, the weather, the air's temperature where the player stands, the kind of
//! level, and how near the source is to the player. Each is something the player knows: the sun
//! and the weather only under the open sky, the temperature where they stand (which is why
//! `within` exists: what the player feels is known only near them).
//!
//! `light` is not read here: a field's is tested by the engine cell by cell (`ui/rain.rs`), and
//! a point emitter's arrives with the first placement that needs it (the design's §10, PR 9).

use crate::looks::{PlacementWhen, Sun};
use ascmearc_simulation::Pos;
use ascmearc_simulation::perception::PerceptionView;

/// Whether every condition of `when` that is about the level, its sky, and its air holds now:
/// the same for every source on the level.
pub(super) fn holds_here(when: &PlacementWhen, view: &PerceptionView<'_>) -> bool {
    let sun = when.sun.is_none_or(|want| {
        view.sun().is_some_and(|sun| {
            let up = sun.elevation > 0;
            up == (want == Sun::Up)
        })
    });
    let weather = (when.weather.as_ref())
        .is_none_or(|list| view.weather().is_some_and(|w| list.contains(&w)));
    let temperature = (when.temperature.as_ref())
        .is_none_or(|span| span.holds(view.temperature().tenths() as f32 / 10.0));
    let level = (when.level.as_ref()).is_none_or(|kinds| kinds.contains(&view.level_kind()));
    sun && weather && temperature && level
}

/// Whether `when`'s conditions about one source hold for a source at `at`: its `within`.
pub(super) fn holds_at(when: &PlacementWhen, view: &PerceptionView<'_>, at: Pos) -> bool {
    (when.within).is_none_or(|cells| i64::from(at.chebyshev(view.viewer())) <= i64::from(cells))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::looks::particles::Span;
    use ascmearc_simulation::content::LevelKind;

    #[test]
    fn no_condition_always_holds() {
        let world = crate::ui::creature_particles::tests::room(-3);
        let view = world.perception();
        let when = PlacementWhen::default();
        assert!(holds_here(&when, &view));
        assert!(holds_at(&when, &view, Pos::new(-1000, 1000)));
    }

    #[test]
    fn temperature_and_within_are_read_from_the_snapshot() {
        let world = crate::ui::creature_particles::tests::room(-3);
        let view = world.perception();
        let t = view.temperature().tenths() as f32 / 10.0;
        let range = |min: Option<f32>, max: Option<f32>| PlacementWhen {
            temperature: Some(Span { min, max }),
            ..PlacementWhen::default()
        };
        assert!(holds_here(&range(Some(t), Some(t)), &view));
        assert!(holds_here(&range(None, Some(t + 0.5)), &view));
        assert!(!holds_here(&range(None, Some(t - 0.5)), &view));
        assert!(!holds_here(&range(Some(t + 0.5), None), &view));

        let near = PlacementWhen {
            within: Some(4),
            ..PlacementWhen::default()
        };
        let me = view.viewer();
        assert!(holds_at(&near, &view, me));
        assert!(holds_at(&near, &view, Pos::new(me.x + 4, me.y - 4)));
        assert!(!holds_at(&near, &view, Pos::new(me.x + 5, me.y)));
    }

    #[test]
    fn the_level_kind_and_an_unknown_weather() {
        let world = crate::ui::creature_particles::tests::room(-3);
        let view = world.perception();
        let kind = view.level_kind();
        let on = |level: Vec<LevelKind>| PlacementWhen {
            level: Some(level),
            ..PlacementWhen::default()
        };
        assert!(holds_here(&on(vec![kind]), &view));
        let other = [LevelKind::Dungeon, LevelKind::Outdoor, LevelKind::Overworld]
            .into_iter()
            .find(|k| *k != kind)
            .unwrap();
        assert!(!holds_here(&on(vec![other]), &view));
        // A weather the player does not know never holds.
        if view.weather().is_none() {
            let rain = PlacementWhen {
                weather: Some(vec![ascmearc_simulation::weather::Weather::Rain]),
                ..PlacementWhen::default()
            };
            assert!(!holds_here(&rain, &view));
        }
    }
}
