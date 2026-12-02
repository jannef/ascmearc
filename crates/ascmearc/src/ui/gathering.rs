//! Gathering mana (docs/design/fx-eye-candy.md 4.15, #2258): as a caster the player sees casts,
//! the content's `cast` placements (`data/particles/mana.toml`: a few specks) burst round it and
//! are drawn in, tinted by the spell's school (`data/spell_glow.toml`). A brief flourish as the
//! spell's own effect begins (`ui/spells.rs` times it), never a lasting mark; with the
//! `particles` switch (and so off with reduced effects).
//!
//! A cast is what the perceived [`Event::Spell`] says it is: its `cast` (core,
//! `world/magic/spell.rs`) names the caster and the spell's school for a spell cast with the
//! caster's own mana, the player's or a creature's, and only when the player sees the caster
//! cast it. A trap's, a scroll's, a wand's, a flask's, an item power's, and a breath's effects
//! gather nothing; the effect starts at the caster's cell, its origin.

use super::particle_when::{holds_at, holds_here};
use crate::render::particles::{Emitters, Placer, Row, key, lasts, linear};
use crate::settings::Role;
use ascmearc_core::content::{Content, ParticleTrigger, School};
use ascmearc_core::perception::PerceptionView;
use ascmearc_core::{Event, Pos};
use glam::Vec2;

/// Seed bit that keeps the specks' randomness apart from the spell effect's own.
const GATHER_KEY: u64 = 1 << 59;

/// The school a caster the player sees gathers mana in at `event`, if it is such a cast.
pub(super) fn school(event: &Event) -> Option<School> {
    match event {
        Event::Spell { cast, .. } => cast.map(|c| c.school),
        _ => None,
    }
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
    use ascmearc_core::{SpellCast, World};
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

    fn bolt(origin: Pos, cast: Option<SpellCast>) -> Event {
        let cells = vec![Pos::new(origin.x + 1, origin.y)];
        Event::Spell {
            effect: "lightning_bolt".into(),
            origin,
            shape: ascmearc_core::SpellShape::Bolt {
                path: cells.clone(),
            },
            cells,
            cast,
        }
    }

    #[test]
    fn only_a_cast_the_core_names_gathers() {
        let world = arena();
        let me = world.player_pos();
        let by = world.player_id();
        let school = School::Evocation;
        let cast = SpellCast { by, school };
        assert_eq!(super::school(&bolt(me, Some(cast))), Some(school));
        // A trap's, a breath's, a dev effect's, or an unseen caster's: none.
        assert_eq!(super::school(&bolt(me, None)), None);
        let trap = Event::TrapSprung {
            trap: ascmearc_core::content::TrapId(0),
            at: me,
            victim: by,
        };
        assert_eq!(super::school(&trap), None);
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
    fn a_cast_gathers_in_its_schools_colour_as_it_begins() {
        let world = arena();
        let view = world.perception();
        let me = view.viewer();
        let content = world.content();
        let school = School::Evocation;
        let mut out = Emitters::default();
        emit(&view, placer(content), (school, me), 2.0, 7, &mut out);
        let rows = out.rows();
        assert_eq!(rows.len(), 1);
        let c = linear(
            (crate::settings::Palette::Default).apply(content.spell_glow().color(school), Role::Fg),
        );
        assert_eq!(rows[0].tint, [c.red, c.green, c.blue, 0.0]);
        assert_eq!(rows[0].span, [2.0, 2.0], "a burst as the cast begins");
        assert_eq!(rows[0].origin, [me.x as f32, me.y as f32]);
    }
}
