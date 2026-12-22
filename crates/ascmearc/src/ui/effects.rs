//! Visual effects from the perception snapshot: the particles' emitters, per-cell glow in
//! the map grid, and the screen fade on level change. Missiles in flight are
//! [`super::missiles`].
//!
//! Only perceived things produce effects. Ambient emitters run on visible cells, seen creatures,
//! and objects in sight on top of their piles (a burning arrow's sparks); obstacle emitters
//! (foam) on visible running water whose flow runs into a known cell that is not running water.
//! Bursts come from the turn's events (`Outcome.events`, already filtered by perception) at
//! visible cells: a splash where a creature steps into water, dust where a door opens or closes,
//! a creature's `attack` emitters (a spell's sparkle) where its attack lands. Each is a row of
//! the frame's emitter list ([`emit`]); the engine draws the particles, and none over a cell
//! that is not visible (the cell mask, `ui/particle_mask.rs`). Remembered cells never glow
//! or emit. What a missile still in flight lands as neither glows nor emits until it
//! arrives. Each part runs only with its effect on (sparkles with particles).

use super::creature_particles;
use super::held;
use super::missiles::Missiles;
use super::moments;
use super::motion::Motion;
use crate::client::watch::{Seen, Tracked};
use crate::game::Game;
use crate::looks::{Looks, ParticleTrigger, Particles, Placement, Source};
use crate::render::color::LinearRgba;
use crate::render::grid::MapGrid;
use crate::render::particles::{self, Emitters, Placer, Row, key};
use crate::render::post::ScreenTints;
use crate::render::rng::cell_key;
use crate::render::{Effects, VisualTime};
use crate::settings::Palette;
use ascmearc_core::content::{CreatureId, ObjectId, TerrainId};
use ascmearc_core::perception::{CellView, PerceptionView};
use ascmearc_core::{Event, Pos};
use glam::{IVec2, UVec2, Vec2};

/// How long the map takes to fade in from black after a level change, in seconds.
pub const FADE_SECONDS: f32 = 0.25;

/// With frozen visual time (`--freeze-time`), bursts are shown this long after they went off, so
/// captures show them in flight.
const FROZEN_BURST_AGE: f32 = 0.15;

/// Seed bit that keeps creature particle keys apart from cell keys.
const CREATURE_KEY: u64 = 1 << 63;
/// Seed bit that keeps the particle keys of objects lying on cells apart from terrain's.
const OBJECT_KEY: u64 = 1 << 61;

/// A burst of particles set off by a perceived event.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Burst {
    source: Source,
    /// Index into the source's emitters.
    emitter: usize,
    pos: Pos,
    seed: u64,
    start: f32,
}

/// Running particle bursts.
#[derive(Debug, Default)]
pub struct Bursts {
    list: Vec<Burst>,
    /// The turn whose events were read last.
    turn: Option<u64>,
}

impl Bursts {
    /// Sets off the `trigger` emitters of the terrain seen at `pos`, if it is visible.
    fn trigger(
        &mut self,
        (view, kinds): (&PerceptionView<'_>, &Particles),
        pos: Pos,
        trigger: ParticleTrigger,
        seed: u64,
        start: f32,
    ) {
        let CellView::Visible(terrain) = view.cell(pos) else {
            return;
        };
        self.start(
            (view, kinds),
            Source::Terrain(terrain),
            pos,
            trigger,
            seed,
            start,
        );
    }

    /// Sets off the `trigger` emitters of `source` at `pos`, if it is visible.
    fn start(
        &mut self,
        (view, kinds): (&PerceptionView<'_>, &Particles),
        source: Source,
        pos: Pos,
        trigger: ParticleTrigger,
        seed: u64,
        start: f32,
    ) {
        if !view.is_visible(pos) {
            return;
        }
        for (emitter, e) in kinds.on(source).iter().enumerate() {
            if e.on == trigger {
                self.list.push(Burst {
                    source,
                    emitter,
                    pos,
                    seed: seed ^ emitter as u64,
                    start,
                });
            }
        }
    }

    /// A perceived attack by a creature of type `attacker` (if still seen) on `to`: its
    /// `attack` emitters where the attack lands.
    fn attack(
        &mut self,
        (view, kinds): (&PerceptionView<'_>, &Particles),
        attacker: Option<CreatureId>,
        to: Pos,
        seed: u64,
        start: f32,
    ) {
        if let Some(creature) = attacker {
            let source = Source::Creature(creature);
            self.start(
                (view, kinds),
                source,
                to,
                ParticleTrigger::Attack,
                seed,
                start,
            );
        }
    }
}

/// Reads a new turn's perceived events: bursts for steps, doors, and attacks, and a fade on level
/// change.
pub(super) fn track(
    game: &Tracked<Game>,
    looks: &Looks,
    visual: &VisualTime,
    effects: &Effects,
    bursts: &mut Bursts,
    tints: &mut ScreenTints,
    watch: &mut Seen,
) {
    let run_changed = watch.changed(game.revision());
    let now = visual.seconds;
    let kinds = &looks.particles;
    // A burst's row is kept until its kind's whole chain has lived out.
    let life = |b: &Burst| {
        (kinds.on(b.source).get(b.emitter)).map_or(0.0, |e| particles::lasts(kinds, e.kind))
    };
    if bursts.list.iter().any(|b| now - b.start >= life(b)) {
        bursts.list.retain(|b| now - b.start < life(b));
    }
    if !run_changed {
        return;
    }
    let turn = game.world.turn();
    if bursts.turn.replace(turn) == Some(turn) || !effects.particles {
        return;
    }
    let view = game.world.perception();
    let start = if visual.frozen {
        now - FROZEN_BURST_AGE
    } else {
        now
    };
    let events = &game.last_outcome.events;
    let moments = moments::moments(looks, events, true);
    for (i, (event, moment)) in events.iter().zip(moments).enumerate() {
        // What waits for its strike does with the `motion` effect alone; frozen, all are in flight.
        let lands = match effects.motion && !visual.frozen {
            true => start + moment.lands,
            false => start,
        };
        let seed = turn.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ ((i as u64) << 40);
        match event {
            Event::ActorMoved { to, .. } => {
                bursts.trigger((&view, kinds), *to, ParticleTrigger::Step, seed, start);
            }
            // A door's dust as it swings, a wall's as it gives way: the toggle burst of the
            // terrain the cell turned into. A kick that holds shakes dust off the closed door. A
            // chest kicked open or blown apart throws the smashed chest's.
            Event::DoorOpened { pos }
            | Event::DoorClosed { pos }
            | Event::DoorKicked { pos } => {
                bursts.trigger((&view, kinds), *pos, ParticleTrigger::Toggle, seed, start);
            }
            Event::ChestBroken { pos } | Event::WallBroken { pos, .. } => {
                bursts.trigger((&view, kinds), *pos, ParticleTrigger::Toggle, seed, lands);
            }
            // A door that breaks is gone: it throws its own splinters over the ground it leaves.
            &Event::DoorBroken { pos, door } => {
                let door = Source::Terrain(door);
                bursts.start((&view, kinds), door, pos, ParticleTrigger::Break, seed, lands);
            }
            &Event::Attacked { attacker, to, .. } => {
                let creature = view.actors().iter().find(|a| a.id == attacker);
                bursts.attack((&view, kinds), creature.map(|a| a.creature), to, seed, lands);
            }
            // A death shows as the creature's glyph morphing into its corpse (`dying`), what it
            // dropped, and the message line;
            // a missile flies in `missiles`, a spell effect plays in `spells`; a status effect or
            // a disease shows in the status bar; talk is in the message line (and the dialogue
            // screen). A fall through the ice splashes as the step into the water there (the ice
            // is gone). A trap shows as itself once known, and in the message line. A thrown
            // voice shows as a sound marker where it sounded (`sounds`).
            Event::ActionEnds
            | Event::Died { .. }
            | Event::Missile { .. }
            | Event::Spell { .. }
            | Event::Status { .. }
            | Event::ResourceEnded { .. }
            | Event::Disease { .. }
            | Event::Drained { .. }
            | Event::Talked(_)
            | Event::Identified { .. }
            | Event::FellThroughIce { .. }
            | Event::FellBelow { .. }
            | Event::TrapSprung { .. }
            | Event::TrapStruck { .. }
            | Event::VoiceThrown { .. }
            // An order and an ally's departure: the A3 slice gives them looks.
            | Event::Ordered { .. }
            | Event::Departed { .. } => {}
            Event::LevelChanged { .. } => {
                bursts.list.clear();
                tints.clear();
                if !visual.frozen && effects.screen_fades {
                    tints.flash(LinearRgba::BLACK, FADE_SECONDS, now);
                }
            }
        }
    }
}

/// What gives off particles in the map grid, kept until the view, the run, or the palette
/// changes, or the particles are off.
#[derive(Debug, Default)]
pub(super) struct Sources {
    key: Option<(IVec2, UVec2, Palette, usize)>,
    /// The rows of the visible terrain: its ambient emitters, and the foam where running water
    /// runs into something else. They give way when a frame is over its budget.
    terrain: Emitters,
    /// Objects in sight on top of their piles with ambient emitters (a burning arrow).
    objects: Vec<(Pos, ObjectId)>,
    /// The `creatures` placements' answers (breath in the cold).
    creatures: creature_particles::Creatures,
}

/// Places this frame's emitters, drawn below the creatures unless their kind says otherwise:
/// the terrain's, the objects', the creatures', and the running bursts.
pub(super) fn emit(
    game: &Tracked<Game>,
    grid: &MapGrid,
    motion: &Motion,
    visual: &VisualTime,
    effects: &Effects,
    bursts: &Bursts,
    missiles: &Missiles,
    placer: Placer,
    out: &mut Emitters,
    sources: &mut Sources,
    watch: &mut Seen,
) {
    let run_changed = watch.changed(game.revision());
    if !effects.particles {
        // The change just looked at is not read: all of it is when they are on again.
        sources.key = None;
        return;
    }
    let view = game.world.perception();
    let size = UVec2::new(grid.console.cols(), grid.console.rows());
    let view_key = (grid.level_origin, size, placer.palette, grid.held.count());
    if run_changed || sources.key != Some(view_key) {
        sources.key = Some(view_key);
        sources.terrain.clear();
        let shown = |p| !held::waits(&grid.held.cells, p);
        let cells = (grid.level_origin, size);
        terrain_rows(&view, placer, cells, shown, &mut sources.terrain);
        sources.objects = ambient_objects(&view, placer.kinds(), grid.level_origin, size);
        // What an effect still on its way changes gives off nothing yet.
        (sources.objects).retain(|&(p, _)| shown(p));
    }
    out.extend(&sources.terrain);

    let ambient = |(_, e): &(usize, &Placement)| e.on == ParticleTrigger::Ambient;
    // What lies in sight and gives off particles, once it has landed.
    let arriving = missiles.arriving(visual.seconds);
    for &(p, object) in &sources.objects {
        if arriving.contains(&(p, object)) {
            continue;
        }
        let placements = placer.kinds().on(Source::Object(object)).iter().enumerate();
        for (i, e) in placements.filter(ambient) {
            let seed = OBJECT_KEY | cell_key(p.x, p.y);
            out.push(placer.row(e, key(seed, i), cell(p)));
        }
    }
    for (actor, stands) in motion.standing(&view, visual.seconds) {
        let placements = placer.kinds().on(Source::Creature(actor.creature));
        // A creature's particles move with it while it slides: the row carries the move, and
        // the engine eases them along it.
        let slide = motion.slide(actor.id, stands);
        for (i, e) in placements.iter().enumerate().filter(ambient) {
            let seed = CREATURE_KEY | u64::from(actor.id.0);
            let row = placer.row(e, key(seed, i), cell(stands));
            out.push(match slide {
                Some((from, began, ended)) => row.slid(from, began, ended),
                None => row,
            });
        }
    }
    creature_particles::emit(
        game,
        motion,
        visual.seconds,
        placer,
        out,
        &mut sources.creatures,
    );
    for b in &bursts.list {
        if let Some(e) = placer.kinds().on(b.source).get(b.emitter) {
            out.push(placer.row(e, key(b.seed, 0), cell(b.pos)).burst(b.start));
        }
    }
}

fn cell(p: Pos) -> Vec2 {
    Vec2::new(p.x as f32, p.y as f32)
}

/// The rows of the visible terrain among the `size` cells from `origin`, those `shown`: each
/// cell's `ambient` placements, and the `obstacle` ones (foam) where running water runs into
/// something, turned downstream. Each with how far it is from the player: the farthest give way
/// first.
fn terrain_rows(
    view: &PerceptionView<'_>,
    placer: Placer,
    (origin, size): (IVec2, UVec2),
    shown: impl Fn(Pos) -> bool,
    out: &mut Emitters,
) {
    let viewer = view.viewer();
    let far = |p: Pos| p.dist2(viewer).max(0) as u32;
    let ambient = ambient_sources(view, placer.kinds(), origin, size).into_iter();
    for (p, terrain) in ambient.filter(|c| shown(c.0)) {
        for (i, e) in placer
            .kinds()
            .on(Source::Terrain(terrain))
            .iter()
            .enumerate()
        {
            if e.on == ParticleTrigger::Ambient {
                let row = placer.row(e, key(cell_key(p.x, p.y), i), cell(p));
                out.push_ambient(row, far(p));
            }
        }
    }
    for (p, terrain, down) in blocked_flows(view, placer.kinds(), origin, size) {
        for (i, e) in placer
            .kinds()
            .on(Source::Terrain(terrain))
            .iter()
            .enumerate()
        {
            if e.on == ParticleTrigger::Obstacle {
                let row = placer.row(e, key(cell_key(p.x, p.y), i), cell(p));
                out.push_ambient(row.turned(down), far(p));
            }
        }
    }
}

/// Visible cells of the `size` cells from `origin` whose terrain has ambient emitters.
fn ambient_sources(
    view: &PerceptionView<'_>,
    kinds: &Particles,
    origin: IVec2,
    size: UVec2,
) -> Vec<(Pos, TerrainId)> {
    let mut cells = Vec::new();
    for y in origin.y..origin.y + size.y as i32 {
        for x in origin.x..origin.x + size.x as i32 {
            let p = Pos::new(x, y);
            if let CellView::Visible(t) = view.cell(p)
                && (kinds.on(Source::Terrain(t)).iter()).any(|e| e.on == ParticleTrigger::Ambient)
            {
                cells.push((p, t));
            }
        }
    }
    cells
}

/// Objects in sight among the `size` cells from `origin`, on top of their piles, that have
/// ambient emitters.
fn ambient_objects(
    view: &PerceptionView<'_>,
    kinds: &Particles,
    origin: IVec2,
    size: UVec2,
) -> Vec<(Pos, ObjectId)> {
    let mut objects = Vec::new();
    for y in origin.y..origin.y + size.y as i32 {
        for x in origin.x..origin.x + size.x as i32 {
            let p = Pos::new(x, y);
            if !view.sees_objects_at(p) {
                continue;
            }
            if let Some(top) = view.objects(p).first()
                && (kinds.on(Source::Object(top.object)).iter())
                    .any(|e| e.on == ParticleTrigger::Ambient)
            {
                objects.push((p, top.object));
            }
        }
    }
    objects
}

/// Visible running water among the `size` cells from `origin` whose flow runs into a known cell
/// that is not running water (a bank, a rock, a pool), with the unit vector it flows along: where
/// `obstacle` emitters foam. Cells the player has never seen do not count, so foam never gives
/// them away.
fn blocked_flows(
    view: &PerceptionView<'_>,
    kinds: &Particles,
    origin: IVec2,
    size: UVec2,
) -> Vec<(Pos, TerrainId, Vec2)> {
    let content = view.content();
    let mut cells = Vec::new();
    for y in origin.y..origin.y + size.y as i32 {
        for x in origin.x..origin.x + size.x as i32 {
            let p = Pos::new(x, y);
            let (CellView::Visible(t), Some(flow)) = (view.cell(p), view.flow(p)) else {
                continue;
            };
            let foams = |e: &Placement| e.on == ParticleTrigger::Obstacle;
            if !kinds.on(Source::Terrain(t)).iter().any(foams) {
                continue;
            }
            let blocked = match view.cell(p.step(flow.dir)) {
                CellView::Visible(n) | CellView::Remembered(n) => !content.terrain(n).flows(),
                CellView::Unknown => false,
            };
            if blocked {
                let (dx, dy) = flow.dir.delta();
                cells.push((p, t, Vec2::new(dx as f32, dy as f32).normalize()));
            }
        }
    }
    cells
}

/// An effect strength in `[0, 1]` as a byte.
pub(super) fn byte(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// Writes the glow of visible terrain into the map grid (after the map is drawn), and of a
/// glowing object on top of a pile in sight (a burning arrow; not one still `arriving` on
/// screen). A burning cell is the terrain the fire's clock draws it as (`fire`, `MapKey::fire`).
pub(super) fn draw_glow(
    grid: &mut MapGrid,
    view: &PerceptionView<'_>,
    arriving: &[(Pos, ObjectId)],
    fire: &[(Pos, TerrainId)],
) {
    let content = view.content();
    let origin = grid.level_origin;
    for y in 0..grid.console.rows() as i32 {
        for x in 0..grid.console.cols() as i32 {
            let p = Pos::new(origin.x + x, origin.y + y);
            let CellView::Visible(t) = view.cell(p) else {
                continue;
            };
            let def = content.terrain(super::shown_terrain(fire, p).unwrap_or(t));
            // An object lying on glowing terrain hides its glyph; it glows if it glows itself.
            let glow = match view.objects(p).first() {
                Some(top) if !arriving.contains(&(p, top.object)) => {
                    content.object(top.object).glow
                }
                Some(_) => 0.0,
                None => def.glow,
            };
            grid.console.set_glow(x, y, byte(glow));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::LOOKS;
    use ascmearc_core::content::Content;
    use ascmearc_core::{Action, Dir, World};
    use std::sync::Arc;

    /// A lit room with a brazier and water, and a door to a side room with the same.
    fn room() -> World {
        let mut files = ascmearc_assets::files();
        files.insert(
            "levels/fx.toml",
            "name = \"Fx\"\nambient = [255, 255, 255, 0]\nmap = '''\n\
             #########\n#...#.~.#\n#.B.+.B.#\n#.~@#...#\n#########\n'''\n\
             [legend]\n\"@\" = { terrain = \"floor\", spawn = \"player\" }\n\"B\" = \"brazier\"\n",
        );
        files.insert("scenarios/fx.toml", "name = \"Fx\"\nstart_level = \"fx\"\n");
        let content = Content::load(&files).expect("test content loads");
        World::new(Arc::new(content), "fx", None).expect("scenario starts")
    }

    fn grid_for(world: &World) -> MapGrid {
        let view = world.perception();
        let mut grid = MapGrid::default();
        grid.console
            .resize(view.width() as u32, view.height() as u32);
        grid
    }

    #[test]
    fn glow_marks_visible_braziers_only() {
        let world = room();
        let view = world.perception();
        let mut grid = grid_for(&world);
        draw_glow(&mut grid, &view, &[], &[]);
        let glow = |x: i32, y: i32| grid.console.glow()[(y * 9 + x) as usize];
        assert!(glow(2, 2) > 0, "the visible brazier");
        assert_eq!(glow(6, 2), 0, "the brazier behind the closed door");
        assert_eq!(glow(3, 3), 0, "far from any brazier");
    }

    #[test]
    fn running_water_foams_where_its_flow_runs_into_something_else() {
        let mut files = ascmearc_assets::files();
        files.insert(
            "levels/foam.toml",
            "name = \"Foam\"\nambient = [255, 255, 255, 0]\nmap = '''\n\
             ########\n#→→~~@.#\n#↓.....#\n########\n'''\n\
             [legend]\n\"@\" = { terrain = \"floor\", spawn = \"player\" }\n",
        );
        files.insert(
            "scenarios/foam.toml",
            "name = \"F\"\nstart_level = \"foam\"\n",
        );
        let content = Content::load(&files).expect("test content loads");
        let running = content.terrain_id("running_water").expect("running water");
        let world = World::new(Arc::new(content), "foam", None).expect("scenario starts");
        let view = world.perception();
        let blocked = blocked_flows(&view, &LOOKS.particles, IVec2::ZERO, UVec2::new(8, 4));
        // Into the pool (turned east) and into the wall (south); not where it runs on.
        assert_eq!(
            blocked,
            vec![
                (Pos::new(2, 1), running, Vec2::new(1.0, 0.0)),
                (Pos::new(1, 2), running, Vec2::new(0.0, 1.0)),
            ]
        );
    }

    #[test]
    fn only_visible_cells_emit() {
        let world = room();
        let view = world.perception();
        let content = view.content();
        let brazier = content.terrain_id("brazier").expect("brazier exists");
        let sources = ambient_sources(&view, &LOOKS.particles, IVec2::ZERO, UVec2::new(9, 5));
        assert_eq!(sources, vec![(Pos::new(2, 2), brazier)]);
    }

    #[test]
    fn perceived_events_set_off_bursts() {
        let mut world = room();
        // Step into the water (W), then open the door (E of the start).
        let splash = world.apply(&Action::Move(Dir::W));
        assert!(!splash.events.is_empty());
        let view = world.perception();
        let mut bursts = Bursts::default();
        for event in &splash.events {
            if let Event::ActorMoved { to, .. } = event {
                bursts.trigger(
                    (&view, &LOOKS.particles),
                    *to,
                    ParticleTrigger::Step,
                    1,
                    0.0,
                );
            }
        }
        assert!(!bursts.list.is_empty(), "water splashes");
        assert!(bursts.list.iter().all(|b| b.pos == Pos::new(2, 3)));

        let mut bursts = Bursts::default();
        bursts.trigger(
            (&view, &LOOKS.particles),
            Pos::new(4, 2),
            ParticleTrigger::Toggle,
            1,
            0.0,
        );
        assert!(!bursts.list.is_empty(), "the visible door puffs dust");
        let mut hidden = Bursts::default();
        hidden.trigger(
            (&view, &LOOKS.particles),
            Pos::new(6, 1),
            ParticleTrigger::Step,
            1,
            0.0,
        );
        assert!(
            hidden.list.is_empty(),
            "no splash in water that is not visible"
        );
    }

    #[test]
    fn perceived_attacks_set_off_sparkles_and_shots_fly_as_missiles() {
        let content = crate::test_support::CONTENT.clone();
        let mut world = World::new(content, "arena", None).expect("arena");
        let mut struck = Vec::new();
        let mut missiles = 0;
        for _ in 0..20 {
            let out = world.apply(&Action::Wait);
            for event in out.events {
                match event {
                    Event::Attacked { to, .. } => struck.push(to),
                    Event::Missile { .. } => missiles += 1,
                    _ => {}
                }
            }
            if missiles > 0 && !struck.is_empty() {
                break;
            }
        }
        assert!(
            missiles > 0,
            "the archer's arrows fly where the player sees them"
        );
        let view = world.perception();
        // The shaman's sparkle where an attack lands, if that cell is in view. Its spell is not
        // waited for: whether the arena's rats live long enough for it to cast is the fight's
        // timing, not this.
        let shaman = view.content().creature_id("kobold_shaman");
        let to = *struck.first().expect("an attack");
        let mut bursts = Bursts::default();
        bursts.attack((&view, &LOOKS.particles), shaman, to, 1, 0.0);
        assert_eq!(bursts.list.len(), usize::from(view.is_visible(to)));
        assert!(
            bursts
                .list
                .iter()
                .all(|b| b.pos == to && matches!(b.source, Source::Creature(_)))
        );
    }

    /// Particles switched off, a turn played, and switched on again: what gives them off is what
    /// is in sight now, not what was before.
    #[test]
    fn particles_switched_on_again_come_from_what_is_in_sight_now() {
        let mut game = Tracked::new(Game::from_world(room(), "effects-1".into()));
        let grid = grid_for(&game.world);
        let placed = |game: &Tracked<Game>, particles, sources: &mut Sources, watch: &mut Seen| {
            let effects = Effects {
                particles,
                ..crate::settings::Settings::default().effective_effects(false)
            };
            let placer = Placer {
                looks: &LOOKS,
                palette: Palette::Default,
            };
            let mut out = Emitters::default();
            emit(
                game,
                &grid,
                &Motion::default(),
                &VisualTime::default(),
                &effects,
                &Bursts::default(),
                &Missiles::default(),
                placer,
                &mut out,
                sources,
                watch,
            );
            out
        };
        let (mut sources, mut watch) = (Sources::default(), Seen::default());
        let before = placed(&game, true, &mut sources, &mut watch);
        // Through the door, the brazier behind it in sight.
        for step in [Action::Move(Dir::N), Action::Open(Dir::E)] {
            game.world.apply(&step);
        }
        placed(&game, false, &mut sources, &mut watch);
        let after = placed(&game, true, &mut sources, &mut watch);
        let fresh = placed(&game, true, &mut Sources::default(), &mut Seen::default());
        assert_ne!(before, fresh, "another brazier in sight");
        assert_eq!(after, fresh);
    }

    // The terrain's rows: one for each ambient placement of each visible cell, warm, keyed
    // apart, each with its distance from the player; foam turned downstream.
    #[test]
    fn visible_terrain_places_its_emitters() {
        let world = room();
        let view = world.perception();
        let content = view.content();
        let placer = Placer {
            looks: &LOOKS,
            palette: Palette::Default,
        };
        let mut out = Emitters::default();
        terrain_rows(
            &view,
            placer,
            (IVec2::ZERO, UVec2::new(9, 5)),
            |_| true,
            &mut out,
        );
        let brazier = content.terrain_id("brazier").expect("brazier exists");
        let placed = LOOKS.particles.on(Source::Terrain(brazier));
        let ambient = placed.iter().filter(|e| e.on == ParticleTrigger::Ambient);
        let kinds: Vec<u32> = ambient.map(|e| u32::from(e.kind.0)).collect();
        assert!(!kinds.is_empty());
        // Only the brazier in sight, not the one behind the closed door.
        let rows = out.rows();
        assert_eq!(rows.iter().map(|r| r.kind).collect::<Vec<_>>(), kinds);
        for (i, row) in rows.iter().enumerate() {
            assert_eq!(row.origin, [2.0, 2.0]);
            assert_eq!(
                row.span,
                [f32::NEG_INFINITY, f32::INFINITY],
                "already burning"
            );
            assert_eq!(row.down, [0.0, 1.0]);
            assert!(rows[..i].iter().all(|other| other.key != row.key));
        }
        // The player stands at (3, 3): one cell across and one down from the brazier.
        assert!(out.far().iter().all(|far| *far == Some(2)));
    }
}
