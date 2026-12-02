//! Gathering mana (docs/design/fx-eye-candy.md 4.15, #2258): as a caster the player sees casts,
//! the content's `cast` placements (`data/particles/mana.toml`: a few specks) burst round it and
//! are drawn in, tinted by the spell's school (`data/spell_glow.toml`). A brief flourish as the
//! spell's own effect begins (`ui/spells.rs` times it), never a lasting mark; with the
//! `particles` switch (and so off with reduced effects).
//!
//! A perceived [`Event::Spell`] says what it looks like and where it comes from, not who cast it
//! nor which spell it was, so a cast is read from what the player sees: someone the snapshot shows
//! stands on its origin, the origin is not among its own cells (a trap's blast, a flask's splash,
//! and an effect whose origin the player did not see, which perception moves into its cells,
//! are), and no trap went off there this outcome (a trap's bolt). The school is the first spell's
//! in content order that looks like the effect; an effect no spell has (a creature's own breath)
//! gathers nothing.

use super::particle_when::{holds_at, holds_here};
use crate::render::particles::{Emitters, Placer, Row, key, lasts, linear};
use crate::settings::Role;
use ascmearc_core::content::{Content, ParticleTrigger, School};
use ascmearc_core::perception::PerceptionView;
use ascmearc_core::{Event, Pos};
use glam::Vec2;

/// Seed bit that keeps the specks' randomness apart from the spell effect's own.
const GATHER_KEY: u64 = 1 << 59;

/// For each of `events`, the school a caster the player sees gathers at it, if it is a cast.
pub(super) fn schools(view: &PerceptionView<'_>, events: &[Event]) -> Vec<Option<School>> {
    let traps: Vec<Pos> = (events.iter())
        .filter_map(|e| match e {
            Event::TrapSprung { at, .. } => Some(*at),
            _ => None,
        })
        .collect();
    let seen_on = |p: Pos| view.is_visible(p) && view.actors().iter().any(|a| a.pos == p);
    (events.iter())
        .map(|e| {
            let Event::Spell {
                effect,
                origin,
                cells,
                ..
            } = e
            else {
                return None;
            };
            let cast = !traps.contains(origin) && !cells.contains(origin) && seen_on(*origin);
            cast.then(|| school_of(view.content(), effect)).flatten()
        })
        .collect()
}

/// The school of the first spell that looks like `effect`.
fn school_of(content: &Content, effect: &str) -> Option<School> {
    (content.spells().iter())
        .find(|s| s.look.effect.as_deref() == Some(effect))
        .map(|s| s.school)
}

/// How long after a cast its specks may still show.
pub(super) fn life(content: &Content) -> f32 {
    (cast_placements(content))
        .map(|(_, p)| lasts(content.particles(), p.kind))
        .fold(0.0, f32::max)
}

fn cast_placements(
    content: &Content,
) -> impl Iterator<Item = (usize, &ascmearc_core::content::Placement)> {
    (content.particles().placements().iter().enumerate())
        .filter(|(_, p)| p.on == ParticleTrigger::Cast)
}

/// Places the `cast` bursts of a cast of `school` from `origin` that began at `start` (visual
/// time), seeded by the cast's `seed`.
pub(super) fn emit(
    view: &PerceptionView<'_>,
    placer: Placer,
    (school, origin): (School, Pos),
    start: f32,
    seed: u64,
    out: &mut Emitters,
) {
    let content = view.content();
    let color = linear(
        placer
            .palette
            .apply(content.spell_glow().color(school), Role::Fg),
    );
    let at = Vec2::new(origin.x as f32, origin.y as f32);
    for (i, p) in cast_placements(content) {
        if !holds_here(&p.when, view) || !holds_at(&p.when, view, origin) {
            continue;
        }
        let mut row = placer.row(p, key(GATHER_KEY | seed, i), at).burst(start);
        row.tint = [color.red, color.green, color.blue, 0.0];
        out.push(row);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ascmearc_core::World;
    use std::sync::Arc;

    fn arena() -> World {
        let content = Arc::new(ascmearc_assets::content().expect("builtin content"));
        World::new(content, "arena", None).expect("arena")
    }

    fn placer(content: &Content) -> Placer<'_> {
        Placer {
            kinds: content.particles(),
            palette: crate::settings::Palette::Default,
        }
    }

    #[test]
    fn the_players_fireball_gathers_in_evocations_colour() {
        let mut world = arena();
        let me = world.player_pos();
        let to = format!(
            "effect:fireball@{},{}>{},{}",
            me.x,
            me.y,
            me.x + 10,
            me.y - 4
        );
        let out = world.apply(&to.parse().expect("parses"));
        let view = world.perception();
        assert_eq!(schools(&view, &out.events), vec![Some(School::Evocation)]);
    }

    #[test]
    fn the_built_in_cast_placement_is_a_brief_burst() {
        let world = arena();
        let content = world.content();
        let placed: Vec<_> = cast_placements(content).collect();
        assert_eq!(placed.len(), 1, "one `cast` placement: mana.toml's");
        let kind = content.particles().kind(placed[0].1.kind);
        assert!(
            kind.life[1] <= 0.2,
            "each speck lives about a seventh of a second"
        );
        assert!(
            life(content) <= 0.3,
            "and the whole flourish is gone in a quarter second"
        );
    }

    #[test]
    fn a_seen_casters_spell_gathers_in_its_schools_colour() {
        let world = arena();
        let view = world.perception();
        let me = view.viewer();
        let content = world.content();
        let bolt = |origin: Pos, cells: Vec<Pos>| Event::Spell {
            effect: "lightning_bolt".into(),
            origin,
            shape: ascmearc_core::SpellShape::Bolt {
                path: cells.clone(),
            },
            cells,
        };
        let ahead = vec![Pos::new(me.x + 1, me.y), Pos::new(me.x + 2, me.y)];
        let events = [bolt(me, ahead.clone())];
        let school = school_of(content, "lightning_bolt");
        assert!(school.is_some(), "Lightning bolt is a spell's look");
        assert_eq!(schools(&view, &events), vec![school]);

        // Its school's colour, through the palette.
        let mut out = Emitters::default();
        emit(
            &view,
            placer(content),
            (school.unwrap(), me),
            2.0,
            7,
            &mut out,
        );
        let rows = out.rows();
        assert_eq!(rows.len(), 1);
        let c = linear(
            (crate::settings::Palette::Default)
                .apply(content.spell_glow().color(school.unwrap()), Role::Fg),
        );
        assert_eq!(rows[0].tint, [c.red, c.green, c.blue, 0.0]);
        assert_eq!(rows[0].span, [2.0, 2.0], "a burst as the cast begins");
        assert_eq!(rows[0].origin, [me.x as f32, me.y as f32]);
    }

    #[test]
    fn traps_splashes_unseen_origins_and_unknown_effects_gather_nothing() {
        let world = arena();
        let view = world.perception();
        let me = view.viewer();
        let burst = |effect: &str, origin: Pos, center: Pos| Event::Spell {
            effect: effect.into(),
            origin,
            shape: ascmearc_core::SpellShape::Burst { center, radius: 1 },
            cells: vec![center],
        };
        let far = Pos::new(me.x + 3, me.y);
        let events = [
            // A splash on the caster's own cell: its origin is among its cells.
            burst("fireball", me, me),
            // Nobody stands where it came from.
            burst("fireball", Pos::new(me.x - 2, me.y), far),
            // No spell looks like it.
            burst("no_such_effect", me, far),
            // A trap's bolt from under someone's feet.
            Event::TrapSprung {
                trap: ascmearc_core::content::TrapId(0),
                at: me,
                victim: world.player_id(),
            },
            burst("fireball", me, far),
        ];
        assert_eq!(schools(&view, &events), vec![None; events.len()]);
    }
}
