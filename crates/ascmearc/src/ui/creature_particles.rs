//! The `creatures` trigger (docs/design/particles.md §3.2): a `[[placement]]` of its own that
//! emits continuously from every creature in sight that shows the placement's `tag`
//! (`SeenActor::is`: a reflection in a hall of mirrors does not breathe),
//! while its `when` holds (`ui/particle_when.rs`): breath in the cold (`data/particles/
//! breath.toml`, the player included).
//!
//! Only creatures in the perception snapshot emit, so nothing hidden is shown: a creature out of
//! sight has no row, and the cell mask keeps its particles off cells the player does not see.
//!
//! Over time (the design's §9.4), read again each time the run changes:
//! - a source whose conditions held on the turn before keeps its row as it was;
//! - one the turn before saw, on the same level, whose conditions did not hold then and do now
//!   (the frost comes, a creature walks near) starts **now**: its particles appear one at a time;
//! - one with no answer from the turn before (first seen, a new level) starts **warm**, as if it
//!   always had;
//! - one whose conditions stop holding stops emitting now, and its row is kept until the last of
//!   its particles has lived out, so nothing pops. A creature that leaves sight simply has no row.

use super::motion::Motion;
use super::particle_when::{holds_at, holds_here};
use crate::client::watch::{Seen, Tracked};
use crate::frontend::particles::EmitterRow;
use crate::game::Game;
use crate::render::particles::{self, Emitters, Placer, Row, key};
use ascmearc_core::Pos;
use ascmearc_core::content::{ParticleTrigger, Placement};
use ascmearc_core::perception::{PerceptionView, SeenActor};
use ascmearc_core::world::ActorId;
use glam::Vec2;
use std::collections::BTreeMap;

/// Seed bits that keep these rows apart from a creature's own placements and from cells'.
const CREATURES_KEY: u64 = 0b11 << 62;

/// What the `creatures` placements did on the turn before.
#[derive(Debug, Default)]
pub(super) struct Creatures {
    seen: Seen,
    /// The level the answers are about.
    level: Option<String>,
    /// For each `creatures` placement (its index among the content's `[[placement]]`s) and each
    /// creature it was read for: since when its row emits, or `None` if its conditions did not
    /// hold.
    answers: BTreeMap<(usize, ActorId), Option<f32>>,
    /// Rows whose conditions stopped holding, the creature each is on, and the moment its last
    /// particle is gone.
    ending: Vec<(ActorId, EmitterRow, f32)>,
}

/// Places the rows of the content's `creatures` placements at `now` (visual time).
pub(super) fn emit(
    game: &Tracked<Game>,
    motion: &Motion,
    now: f32,
    placer: Placer,
    out: &mut Emitters,
    state: &mut Creatures,
) {
    let view = game.world.perception();
    if state.seen.changed(game.revision()) {
        state.read(&view, placer, now);
    }
    state.ending.retain(|(_, _, gone)| now < *gone);
    for (id, row, _) in &state.ending {
        // A creature that stepped out of the conditions slides there like any other: its row,
        // placed at the cell it stepped onto, carries the move.
        let at = Pos::new(row.origin[0] as i32, row.origin[1] as i32);
        out.push(slid(*row, motion, *id, at));
    }
    let placements = view.content().particles().placements();
    for actor in view.actors() {
        for (i, placement) in placements.iter().enumerate() {
            let Some(Some(start)) = state.answers.get(&(i, actor.id)) else {
                continue;
            };
            let row = row(placer, placement, i, actor, *start);
            out.push(slid(row, motion, actor.id, actor.pos));
        }
    }
}

/// `row`, carrying the slide of `actor` into `pos` if it has one.
fn slid(row: EmitterRow, motion: &Motion, actor: ActorId, pos: Pos) -> EmitterRow {
    match motion.slide(actor, pos) {
        Some((from, began, ended)) => row.slid(from, began, ended),
        None => row,
    }
}

/// The row of `placement` (the `i`th) on `actor`, emitting since `start`.
fn row(
    placer: Placer,
    placement: &Placement,
    i: usize,
    actor: &SeenActor,
    start: f32,
) -> EmitterRow {
    let seed = CREATURES_KEY | u64::from(actor.id.0);
    let mut row = placer.row(placement, key(seed, i), cell(actor.pos));
    row.span[0] = start;
    row
}

fn cell(p: Pos) -> Vec2 {
    Vec2::new(p.x as f32, p.y as f32)
}

impl Creatures {
    /// Reads every `creatures` placement's conditions for every creature in sight with its tag.
    fn read(&mut self, view: &PerceptionView<'_>, placer: Placer, now: f32) {
        if self.level.as_deref() != Some(view.level_id()) {
            self.level = Some(view.level_id().to_string());
            self.answers.clear();
            self.ending.clear();
        }
        let content = view.content();
        let placements = content.particles().placements();
        let mut answers = BTreeMap::new();
        for (i, placement) in placements.iter().enumerate() {
            let tag = placement.tag.as_deref().and_then(|t| content.trait_id(t));
            let (ParticleTrigger::Creatures, Some(tag)) = (placement.on, tag) else {
                continue;
            };
            let here = holds_here(&placement.when, view);
            let tagged = (view.actors().iter()).filter(|a| a.is(content, tag));
            for actor in tagged {
                let holds = here && holds_at(&placement.when, view, actor.pos);
                let start = match (holds, self.answers.get(&(i, actor.id))) {
                    (true, Some(Some(start))) => Some(*start),
                    (true, Some(None)) => Some(now),
                    (true, None) => Some(f32::NEG_INFINITY),
                    (false, Some(Some(start))) => {
                        let mut ending = row(placer, placement, i, actor, *start);
                        ending.span[1] = now;
                        let gone = now + particles::lasts(content.particles(), placement.kind);
                        self.ending.push((actor.id, ending, gone));
                        None
                    }
                    (false, _) => None,
                };
                answers.insert((i, actor.id), start);
            }
        }
        self.answers = answers;
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::settings::Palette;
    use ascmearc_core::World;
    use ascmearc_core::content::Content;
    use std::sync::Arc;

    /// A room at `celsius` with the player, a goblin beside them, a skeleton beside them, and a
    /// goblin across the room, out of `within`'s reach.
    pub(in crate::ui) fn room(celsius: i32) -> World {
        let mut files = ascmearc_assets::files();
        let level = format!(
            "name = \"Cold\"\nambient = [255, 255, 255, 0]\ntemperature = {celsius}\n\
             map = '''\n############\n#@gs......g#\n#..........#\n############\n'''\n\
             [legend]\n\"@\" = {{ terrain = \"floor\", spawn = \"player\" }}\n\
             \"g\" = {{ terrain = \"floor\", creature = \"goblin\" }}\n\
             \"s\" = {{ terrain = \"floor\", creature = \"skeleton\" }}\n"
        );
        files.insert("levels/cold.toml", &level);
        files.insert(
            "scenarios/cold.toml",
            "name = \"Cold\"\nstart_level = \"cold\"\n",
        );
        let content = Content::load(&files).expect("test content loads");
        World::new(Arc::new(content), "cold", None).expect("scenario starts")
    }

    fn breath_rows(world: World, now: f32, state: &mut Creatures) -> Vec<EmitterRow> {
        breath_rows_in(world, &Motion::default(), now, state)
    }

    fn breath_rows_in(
        world: World,
        motion: &Motion,
        now: f32,
        state: &mut Creatures,
    ) -> Vec<EmitterRow> {
        let game = Tracked::new(Game::from_world(world, "test".into()));
        let content = game.world.content();
        let placer = Placer {
            kinds: content.particles(),
            palette: Palette::Default,
        };
        let mut out = Emitters::default();
        emit(&game, motion, now, placer, &mut out, state);
        out.rows().to_vec()
    }

    #[test]
    fn the_living_near_the_player_breathe_in_the_freezing_air_and_start_warm() {
        let world = room(-5);
        let view = world.perception();
        let breath = view
            .content()
            .particles()
            .kind_id("breath")
            .expect("breath");
        let living: Vec<Pos> = (view.actors().iter())
            .filter(|a| view.content().creature(a.creature).id != "skeleton")
            .filter(|a| a.pos.chebyshev(view.viewer()) <= 4)
            .map(|a| a.pos)
            .collect();
        assert_eq!(living.len(), 2, "the player and the goblin beside them");
        let rows = breath_rows(world, 10.0, &mut Creatures::default());
        assert_eq!(rows.len(), 2, "not the skeleton, not the far goblin");
        for (row, at) in rows.iter().zip(&living) {
            assert_eq!(row.kind, u32::from(breath.0));
            assert_eq!(row.origin, [at.x as f32, at.y as f32]);
            assert_eq!(row.span, [f32::NEG_INFINITY, f32::INFINITY], "warm");
        }
        assert_ne!(rows[0].key, rows[1].key, "each on its own beat");
    }

    #[test]
    fn no_breath_above_freezing() {
        assert!(breath_rows(room(1), 10.0, &mut Creatures::default()).is_empty());
    }

    #[test]
    fn the_frost_coming_starts_now_and_its_going_lets_the_breath_live_out() {
        let mut state = Creatures::default();
        // Warm: read, nothing breathes.
        assert!(breath_rows(room(5), 1.0, &mut state).is_empty());
        // The same level turns freezing: the breath starts now, not warm.
        let rows = breath_rows(room(-5), 2.0, &mut state);
        assert_eq!(rows.len(), 2);
        assert!(rows.iter().all(|r| r.span == [2.0, f32::INFINITY]));
        // It stays as it began.
        let again = breath_rows(room(-5), 3.0, &mut state);
        assert_eq!(
            again.iter().map(|r| r.span).collect::<Vec<_>>(),
            [[2.0, f32::INFINITY]; 2]
        );
        // Warm again: the rows stop emitting now and are kept while their particles live.
        let ending = breath_rows(room(5), 4.0, &mut state);
        assert_eq!(ending.len(), 2);
        assert!(ending.iter().all(|r| r.span == [2.0, 4.0]));
        let world = room(5);
        let kinds = world.content().particles();
        let lasts = particles::lasts(kinds, kinds.kind_id("breath").expect("breath"));
        assert!(lasts > 0.5);
        assert_eq!(
            breath_rows(room(5), 4.0 + lasts - 0.01, &mut state).len(),
            2
        );
        // Then gone.
        assert!(breath_rows(world, 4.0 + lasts, &mut state).is_empty());
    }

    #[test]
    fn an_ending_row_slides_with_its_creature() {
        let mut state = Creatures::default();
        let world = room(-5);
        let goblin = (world.perception().actors().iter())
            .find(|a| a.pos == Pos::new(2, 1))
            .map(|a| a.id)
            .expect("the goblin beside the player");
        assert_eq!(breath_rows(world, 1.0, &mut state).len(), 2);
        // It steps into (2, 1) from (3, 1) on the turn its breath stops.
        let motion = Motion::sliding(goblin, Pos::new(3, 1), Pos::new(2, 1), 2.0);
        let (from, began, ended) = motion.slide(goblin, Pos::new(2, 1)).expect("a slide");
        let ending = breath_rows_in(room(5), &motion, 2.0, &mut state);
        assert_eq!(ending.len(), 2);
        let slid = (ending.iter())
            .find(|r| r.origin == [2.0, 1.0])
            .expect("the goblin's row");
        assert_eq!(slid.field, [from.x, from.y, began, ended]);
        assert_eq!(slid.span, [f32::NEG_INFINITY, 2.0]);
        // The player stood still: no slide.
        let still = (ending.iter())
            .find(|r| r.origin == [1.0, 1.0])
            .expect("the player's row");
        assert_eq!(still.field[2..], [0.0, 0.0], "no slide began");
    }

    #[test]
    fn a_reflection_in_a_hall_of_mirrors_does_not_breathe() {
        let mut files = ascmearc_assets::files();
        files.insert(
            "levels/mirrors.toml",
            "name = \"Mirrors\"\nambient = [255, 255, 255, 0]\ntemperature = -5\n\
             map = '''\n#########\n#.......#\n#...@...#\n#.......#\n#########\n'''\n\
             [[room]]\neffect = \"mirrors\"\narea = [0, 0, 8, 4]\n[legend]\n\
             \"@\" = { terrain = \"floor\", spawn = \"player\" }\n",
        );
        files.insert(
            "scenarios/mirrors.toml",
            "name = \"Mirrors\"\nstart_level = \"mirrors\"\n",
        );
        let content = Content::load(&files).expect("test content loads");
        let world = World::new(Arc::new(content), "mirrors", None).expect("scenario starts");
        let view = world.perception();
        let player = view.viewer();
        let real = *(view.actors().iter())
            .find(|a| a.pos == player)
            .expect("the player");
        let reflections: Vec<SeenActor> = (view.actors().iter())
            .filter(|a| a.pos != player)
            .copied()
            .collect();
        assert_eq!(reflections.len(), 2, "the player's two reflections");
        for image in &reflections {
            assert_eq!(image.creature, real.creature, "it looks like the player");
            assert!(image.pos.chebyshev(player) <= 4, "near enough to breathe");
        }
        let rows = breath_rows(world, 1.0, &mut Creatures::default());
        assert_eq!(rows.len(), 1, "only the player breathes");
        assert_eq!(rows[0].origin, [player.x as f32, player.y as f32]);
    }
}
