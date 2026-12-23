//! Glyph UI: the map viewport, message line, status bar, and the modal screens.
//!
//! Everything shown about the world comes from `World::perception()`. Terrain and the top object
//! of each pile go into the map grid layer, creatures and glyphs that outgrow their cell into the
//! free-glyph layer ([`glyphs`]), and text and panels into the UI console on top. [`motion`]
//! moves the camera and slides creatures between cells; [`effects`] adds particles, glow, heat
//! haze, and fades; [`spell_glow`] makes the buffed and hexed glow; [`missiles`] flies shots and throws; [`rain`] lets it rain under the open
//! sky; [`sounds`] marks where unseen sounds were heard; [`target`] aims shots and throws (the
//! line of fire and its cursor); [`blood`] stains the cells blood lies on. Terrain and objects are
//! drawn in their base colors: the map grid's shader lights them with the visual light
//! (`render::lighting`), composited after the map is placed and before free glyphs are lit.
//! [`dev`] adds the developer overlays (reveal mode is the one exception that reads ground truth).
//!
//! The message line shows this turn's messages, a page at a time at `--more--` ([`more`]).
//!
//! Menus, character creation ([`chargen_screen`]), settings, controls, the `?` help, the
//! inventory, choosing what to pick up or drop ([`object_screen`]), the equipment screen and its
//! choice of what goes in a slot ([`equipment_screen`]), the character screen
//! ([`character_screen`]), the Skills screen ([`skills_screen`]), the message
//! history ([`messages_screen`]), the dialogue screen ([`dialogue_screen`]), and the death screen
//! ([`death_screen`]) are screens on one stack
//! ([`screens`]): opened by [`Screens::open`], fed key presses by `input::route_keys`, and drawn
//! by [`draw`], the one step that writes the UI console.

mod abilities_screen;
mod affinity_lines;
mod afterimage;
mod air_glow;
mod almanac;
mod altar_halo;
mod blood;
pub(crate) mod cell_colour;
mod character_screen;
mod characters_screen;
mod chargen_screen;
mod chargen_talents_screen;
#[cfg(test)]
mod chunked_tests;
pub(crate) mod controls_screen;
mod craft_pick_screen;
mod creature_particles;
mod credits_screen;
mod cursor;
mod death_scene;
mod death_screen;
mod describe_screen;
mod dev;
mod dialog_screen;
mod dialogue_screen;
mod dying;
mod effects;
mod embers;
pub(crate) mod encounter;
mod ending_screen;
mod equipment_screen;
mod fields;
mod files_screen;
mod fire_burn;
mod flames;
mod flinch;
pub(crate) mod frosted;
mod gathering;
mod glow_fades;
mod glyphs;
pub(crate) mod graveyard_screen;
#[cfg(test)]
mod grimoire_tests;
mod ground_noise;
pub(crate) mod held;
mod info_tabs;
mod level_up_screen;
mod look;
mod magic_screen;
mod menu;
mod messages_screen;
mod missiles;
mod modal;
mod mods_screen;
pub(crate) mod moments;
pub(crate) mod more;
mod motion;
mod name_screen;
mod new_run_screen;
mod object_screen;
mod paged_list;
mod particle_mask;
mod particle_when;
pub(crate) mod parting;
pub(crate) mod presentation;
mod profession_screen;
mod quest_screen;
mod rain;
mod rig_screen;
#[cfg(test)]
mod screen_snapshots;
pub(crate) mod screens;
mod scribe_screen;
mod scroll;
mod sensed;
pub(crate) mod settings_screen;
#[cfg(test)]
pub(crate) use settings_screen::master_row;
pub(crate) use title_scene::frame_rate as title_frame_rate;
mod settle;
mod shine;
mod sign_screen;
mod skill_rows;
mod skills_screen;
mod slow_eyes;
mod snow;
mod sounds;
mod spell_glow;
mod spells;
#[cfg(test)]
mod stale_list_tests;
mod stance_screen;
pub(crate) mod step_dialogs;
mod story_screen;
mod sway;
mod talents_screen;
mod target;
pub(crate) mod text;
mod text_field;
mod title_scene;
mod vignette;
mod zone_tint;

pub use dialog_screen::Dialog;
pub use menu::{Edit, Nav, Press, quit_dialog};
pub use object_screen::{IdentifyBy, ObjectList};
pub use screens::{MenuChoice, ScreenAction, ScreenName, ScreenStack, Screens};

pub use dev::DevOverlays;
pub use target::{Aim, AimKind, LastTarget};

use crate::client::watch::{Seen, Tracked};
use crate::game::Game;
use crate::input::{Bindings, InputMode, KeyCommand};
use crate::looks::{Looks, ParticleLimits};
use crate::render::Rect;
use crate::render::anim::{AnimTable, TerrainAnim};
use crate::render::atlas::GlyphAtlas;
use crate::render::console::{Cell, Console};
use crate::render::grid::{MapGrid, point};
use crate::render::{ConsoleLayout, Effects, VisualTime};
use crate::settings::{Clock, Settings};
use ascmearc_simulation::Pos;
use ascmearc_simulation::blood::Stain;
use ascmearc_simulation::burden::Burden;
use ascmearc_simulation::color::Rgb;
use ascmearc_simulation::content::{Content, LevelKind, ObjectId, TerrainId, ZoneKind, data_line};
use ascmearc_simulation::hunger::Hunger;
use ascmearc_simulation::lang::{Arg, Entry};
use ascmearc_simulation::perception::{BelowView, CellView, OwnGathered, PerceptionView};
use glam::{IVec2, UVec2, Vec2};
use motion::Motion;
use spells::Spells;
use text::{label, label_in, r#mod as T, ui, ui_with, word};

const MESSAGE_ROWS: i32 = 2;
const STATUS_ROWS: i32 = 1;

const TEXT: Rgb = Rgb::new(0xd8, 0xd4, 0xc8);
/// Secondary text. Every UI text color keeps at least 4.5:1 contrast on the panel and on black.
const TEXT_DIM: Rgb = Rgb::new(0x8e, 0x8a, 0x82);
const ACCENT: Rgb = Rgb::new(0xe0, 0xb0, 0x50);
const PANEL_BG: Rgb = Rgb::new(0x12, 0x12, 0x18);
/// The names of magic items: a soft blue, as in Path of Exile...
const MAGIC: Rgb = Rgb::new(0x96, 0xaa, 0xe6);
/// ...and of rare ones, a pale yellow (paler than the accent, so a selection still stands out).
const RARE: Rgb = Rgb::new(0xe6, 0xd8, 0x8c);
/// ...and of uniques, a deep golden orange: warmer and more saturated than the rare's
/// pale yellow, the accent, and the gold coin's yellow.
const UNIQUE: Rgb = Rgb::new(0xff, 0x99, 0x10);

/// ...and of cursed ones the player knows of, whatever their rarity, a dull red.
const CURSED: Rgb = Rgb::new(0xd0, 0x68, 0x60);

/// The color of an item's name by its rarity, which the player always sees, or its curse once
/// they know of it (`cursed`, `Stack::known_cursed`): `normal` for a normal one. The object's
/// glyph keeps its own color.
fn rarity_color(rarity: ascmearc_simulation::content::Rarity, cursed: bool, normal: Rgb) -> Rgb {
    match rarity {
        _ if cursed => CURSED,
        ascmearc_simulation::content::Rarity::Normal => normal,
        ascmearc_simulation::content::Rarity::Magic => MAGIC,
        ascmearc_simulation::content::Rarity::Rare => RARE,
        ascmearc_simulation::content::Rarity::Unique => UNIQUE,
    }
}
/// The status bar's hunger word as it worsens: Hungry a mild yellow, Weak a
/// strong orange, Fainting and Starving alarming reds. Colour only, no flashing.
const HUNGRY: Rgb = Rgb::new(0xe8, 0xc8, 0x70);
const WEAK: Rgb = Rgb::new(0xf0, 0x98, 0x40);
const FAINTING: Rgb = Rgb::new(0xf0, 0x60, 0x48);
const STARVING: Rgb = Rgb::new(0xff, 0x48, 0x38);

/// The one draw pass of the UI console: clears it, draws the gameplay UI when a run exists, then
/// the top screen of the stack over it. It redraws only when something it draws changed, and
/// nothing else writes the console, so nothing drawn here can be wiped by another step. Every
/// frame, its last step eases the colour of new text settling (`settle.rs`). A step
/// of `Client::frame` (`Client::draw`), after the map's presentation, which places the map.
pub(crate) fn draw(shown: &Shown, drawn: &mut Drawn, console: &mut Console) {
    let Shown {
        game,
        stack,
        limits,
        mode,
        settings,
        bindings,
        overlays,
        ..
    } = *shown;
    let watch = &mut drawn.watch;
    let run_changed = game.is_some_and(|game| watch[0].changed(game.revision()));
    let settings_changed = watch[1].changed(settings.revision());
    let bindings_changed = watch[2].changed(bindings.revision());
    let stack_changed = watch[3].changed(stack.revision());
    let mode_changed = watch[4].changed(mode.revision());
    let overlays_changed = watch[5].changed(overlays.revision());
    // Whether a run exists; in look mode (or aiming) the map origin the cursor is drawn
    // relative to (the map grid is rewritten every frame, so only that origin is watched);
    // and the layout the console was last fitted by.
    let look = (cursor(**mode).is_some()).then_some(shown.level_origin);
    let key = (game.is_some(), look, shown.layout);
    let changed = drawn.key.replace(key) != Some(key)
        || run_changed
        || stack_changed
        || mode_changed
        || settings_changed
        || bindings_changed
        || overlays_changed;
    if changed {
        console.clear();
        // Behind the death screen the world is the death scene's, and behind the end screen
        // the world as the player left it: no message line, no status.
        if let Some(game) = game.filter(|_| !stack.shows_end()) {
            draw_game(
                console,
                game,
                **mode,
                shown.level_origin,
                **overlays,
                bindings,
                settings,
                shown.dev,
            );
        }
        stack.draw(console, settings, bindings, limits);
    }
    // New text settles from a touch brighter (`settle.rs`), every frame it runs.
    let covered = !stack.is_empty();
    let settling = settle::Shown {
        game: game.map(|g| &**g),
        messages: !covered && matches!(**mode, InputMode::Normal | InputMode::More(_)),
        covered,
        redrew: changed,
        now: shown.visual.seconds,
        frozen: shown.visual.frozen,
        motion: shown.motion,
    };
    settle::track(&settling, &mut drawn.settle, console);
}

/// What the UI's draw reads: the client's state, and what it needs of the frame's layout and
/// of the map's presentation.
pub(crate) struct Shown<'a> {
    pub game: Option<&'a Tracked<Game>>,
    pub stack: &'a Tracked<ScreenStack>,
    /// What each graphics quality draws (the Settings screen's rows say what it leaves out).
    pub limits: &'a ParticleLimits,
    pub mode: &'a Tracked<InputMode>,
    pub settings: &'a Tracked<Settings>,
    pub bindings: &'a Tracked<Bindings>,
    pub overlays: &'a Tracked<DevOverlays>,
    /// The level position at the map's top-left this frame (`MapGrid::level_origin`).
    pub level_origin: IVec2,
    /// The layout the console is fitted by, by its number (`ConsoleLayout::generation`).
    pub layout: u32,
    /// Whether the developer keys are on (`input::dev_keys`).
    pub dev: bool,
    /// Visual time, and the `motion` switch as in effect (new text settling, `settle.rs`).
    pub visual: &'a VisualTime,
    pub motion: bool,
}

/// What the UI's draw remembers between frames: what it last drew for (whether a run exists,
/// the map origin under a cursor, the layout), and the run, the settings, the keys, the screen
/// stack, the input mode, and the developer overlays as it last saw them (`client/watch.rs`).
#[derive(Debug, Default)]
pub(crate) struct Drawn {
    key: Option<(bool, Option<IVec2>, u32)>,
    watch: [Seen; 6],
    /// The text settling from a touch brighter (`settle.rs`).
    settle: settle::Settle,
}

/// The gameplay UI: message line (or the current prompt), status bar (the time on the
/// settings' clock; the developer segments only where the dev keys are on, `dev`), dev indicator, and the look cursor.
#[allow(clippy::too_many_arguments)]
fn draw_game(
    console: &mut Console,
    game: &Game,
    mode: InputMode,
    level_origin: IVec2,
    overlays: DevOverlays,
    bindings: &Bindings,
    settings: &Settings,
    dev: bool,
) {
    let rows = console.rows() as i32;
    draw_messages(console, game, mode, bindings, settings.effects.blood);
    let hint = controls_hint(bindings);
    draw_status(console, game, rows - 1, (settings.clock, dev), &hint);
    dev::draw_indicator(console, overlays);
    if let Some(p) = cursor(mode)
        && let Some(area) = map_area(console.cols() as i32, console.rows() as i32)
    {
        let (x, y) = (p.x - level_origin.x, p.y - level_origin.y);
        if (0..area.w).contains(&x) && (0..area.h).contains(&y) {
            let view = game.world.perception();
            let at = (area.x + x, area.y + y);
            match mode {
                InputMode::Aim(aim) => {
                    let line = aim.line(&view);
                    target::draw_cursor(console, at, &view, p, &line);
                }
                _ => look::draw_cursor(console, at.0, at.1, &view, p),
            }
        }
    }
}

/// The level cell the input mode's cursor is on, in a mode with one.
fn cursor(mode: InputMode) -> Option<Pos> {
    match mode {
        InputMode::Look(p) => Some(p),
        InputMode::Aim(aim) => Some(aim.at),
        InputMode::Go(place) => place.map(|place| place.at),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Rect2 {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}

/// The map viewport in UI console cells: everything between the message line and the status bar.
fn map_area(cols: i32, rows: i32) -> Option<Rect2> {
    let h = rows - MESSAGE_ROWS - STATUS_ROWS;
    (h > 0 && cols > 0).then_some(Rect2 {
        x: 0,
        y: MESSAGE_ROWS,
        w: cols,
        h,
    })
}

/// What the map grid was last drawn for.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct MapKey {
    level_origin: IVec2,
    area: Rect2,
    /// What lies there but is not drawn yet ([`held::Held::things`]).
    things: Vec<(Pos, ObjectId)>,
    /// Burning cells drawn other than as the game has them now, by the fire's own clock
    /// (`fire_burn.rs`): sorted, with the terrain each is drawn as.
    fire: Vec<(Pos, TerrainId)>,
    /// Whether what glows does (the `glow` switch).
    glow: bool,
    /// Whether the light's effects are drawn: the fog (`air_glow.rs`) and the
    /// painted highlights on shiny things (their shine, [`Console::set_shine`]): the `glow`
    /// switch, in light that is not flat.
    light_fx: bool,
    /// Whether the heat haze is drawn (the `distortion` switch): the heat of the cells in sight
    /// goes with the solid cells.
    haze: bool,
    /// The cells drawn as they were until an effect strikes (`held.rs`), sorted.
    held: Vec<Pos>,
}

/// Places the map grid under the camera and redraws it when the view did, or what else it is
/// drawn from (`changed`).
fn draw_map_layer(
    game: &Tracked<Game>,
    console: &Console,
    layout: &ConsoleLayout,
    motion: &Motion,
    spells: &Spells,
    dying: &dying::Dying,
    path: &[Pos],
    visual: &VisualTime,
    (anims, atlas, looks): (&AnimTable, &GlyphAtlas, &Looks),
    overlays: &Tracked<DevOverlays>,
    (effects, corner_shadows): (&Effects, bool),
    fire: &[(Pos, TerrainId)],
    light_fx: bool,
    grid: &mut MapGrid,
    drawn: &mut Option<MapKey>,
    changed: bool,
) {
    let Some(area) = map_area(console.cols() as i32, console.rows() as i32) else {
        grid.clip = Rect::default();
        return;
    };
    let cell = layout.cell.as_vec2();
    // A spell effect landing near the player shakes the camera by whole pixels.
    let shake = spells.shake(effects, visual.seconds, layout.scale);
    let camera = motion.camera(visual.seconds) + shake / cell;
    let (level_origin, offset) = motion::camera_split(camera, cell);
    let top_left = layout.origin + Vec2::new(area.x as f32, area.y as f32) * cell;
    grid.cell = cell;
    grid.clip = Rect::from_corners(
        top_left,
        top_left + Vec2::new(area.w as f32, area.h as f32) * cell,
    );
    grid.origin = top_left - offset;
    grid.level_origin = level_origin;

    let view = game.world.perception();
    let key = MapKey {
        level_origin,
        area,
        things: grid.held.things.clone(),
        fire: fire.to_vec(),
        glow: effects.glow,
        light_fx,
        haze: effects.distortion,
        held: grid.held.cells.iter().map(|c| c.at).collect(),
    };
    let over = (motion.passed())
        .chain(dying.cells(visual.seconds))
        .chain(path.iter().copied());
    let standing = motion.standing(&view, visual.seconds).map(|(_, p)| p);
    let gives_way = gives_way(&view, &grid.held, over, standing);
    if changed || drawn.as_ref() != Some(&key) {
        // One margin cell right and below, so a sub-cell offset never shows a gap.
        grid.console.resize(area.w as u32 + 1, area.h as u32 + 1);
        grid.console.clear();
        draw_map(
            grid,
            (&view, looks),
            anims,
            &key,
            effects.blood,
            corner_shadows,
        );
        held::put_back(grid);
        dev::draw_map_overlays(grid, &game.world, **overlays);
        *drawn = Some(key);
    }
    grid.hide(gives_way);
    place_creature_shadows(grid, &view, motion, visual.seconds, atlas);
}

/// World position shown at the viewport's top-left. Levels smaller than the viewport are
/// centered; larger ones scroll to keep the viewer in view.
fn camera_origin(view: i32, level: i32, viewer: i32) -> i32 {
    if level <= view {
        -(view - level) / 2
    } else {
        (viewer - view / 2).clamp(0, level - view)
    }
}

/// [`camera_origin`] while a cursor is at `cursor`: where the camera is (`now`) while that shows
/// the cursor, else centered on it.
fn camera_origin_showing(view: i32, level: i32, now: i32, cursor: i32) -> i32 {
    let now = now.clamp(0, (level - view).max(0));
    match level > view && (now..now + view).contains(&cursor) {
        true => now,
        false => camera_origin(view, level, cursor),
    }
}

/// Draws terrain into the map grid, with each known trap, else the top object of each known
/// pile, in place of the terrain's glyph (over its background, lit like terrain): a known trap
/// is a danger, so it shows over what lies on it. A feature (an altar, a sconce, an open door)
/// draws over the background of the ground it stands on ([`cell_colour::bg`]). An air cell of a floor above the ground draws
/// the ground below it instead ([`below_facts`], docs/dev/world.md). Creatures are on the free-glyph
/// layer, and the glyphs under them are drawn here all the same, then hidden ([`gives_way`]).
/// What is not there yet is not drawn ([`held::Held::top`]).
/// Only visible terrain without objects or traps animates. Visible cells keep
/// their base colors (the shader lights them); remembered ones, objects and traps included, are
/// dimmed here. An object's cell (an item, a trap, a chest, a feature) is marked for shape
/// light ([`Console::tilt`]); a surface's is not. The snow the player knows of goes to the
/// shader (`snow.rs`), then char and then blood ([`blood::laid`]),
/// unless `show_blood` is off. The solid cells go to the shader's shadowed corners
/// ([`MapGrid::solid`], with `corner_shadows`; never on the overworld, where a cell is a journey), with
/// what the glyphs cast for the drop shadows and the sky's ([`crate::render::casts`]), and with them
/// the air on the cells in sight, where it holds smoke, dust, or falling snow, for the shader's
/// fog, when `key.light_fx` says so ([`air_glow`], [`MapGrid::air`]; not on the overworld
/// either), and the heat of the cells in sight, where one is hot, for the heat haze when
/// `key.haze` says so (on the overworld too); so, too, a visible thing's shine is written, the
/// top object's, a known trap's none, the terrain's ([`shine`]), for the painted highlights.
fn draw_map(
    grid: &mut MapGrid,
    (view, looks): (&PerceptionView<'_>, &Looks),
    anims: &AnimTable,
    key: &MapKey,
    show_blood: bool,
    corner_shadows: bool,
) {
    let content = view.content();
    let snow_def = content.climate().snow();
    grid.ground = ground_noise::rows(content, view.ground_noise());
    let (ox, oy) = (grid.level_origin.x, grid.level_origin.y);
    // How far below the ground lies: the depth blur of the cells drawn from it.
    let storey = view.below_level().map_or(0, |(_, storey)| storey);
    grid.free_terrain.clear();
    let emitters = if key.light_fx {
        shine::emitters(view)
    } else {
        Vec::new()
    };
    // A burning cell by the fire's clock: what it was, burning, or what it left.
    let shown = |p: Pos| match view.cell(p) {
        CellView::Visible(t) => CellView::Visible(shown_terrain(&key.fire, p).unwrap_or(t)),
        seen => seen,
    };
    let (cols, rows) = (grid.console.cols() as usize, grid.console.rows() as usize);
    let overworld = view.level_kind() == LevelKind::Overworld;
    grid.shadows = corner_shadows && !overworld;
    let fog = key.light_fx && !overworld;
    // What cells not seen give the cells seen, read once a draw (`perception/casters.rs`).
    let hidden_casters = if grid.shadows {
        view.hidden_casters()
    } else {
        Vec::new()
    };
    // The cells round the grid whose shadows may fall on it.
    let reach = if grid.shadows {
        crate::render::lighting::sky_reach(view)
    } else {
        IVec2::ZERO
    };
    let around =
        |past: IVec2| past.max(IVec2::ZERO).as_uvec2() + crate::render::lighting::MARGIN as u32;
    let before = around(reach);
    let size = (UVec2::new(cols as u32, rows as u32) + before + around(-reach)).to_array();
    let corner = grid.level_origin - before.as_ivec2();
    let at = |i: u32| {
        let (x, y) = ((i % size[0]) as i32, (i / size[0]) as i32);
        Pos::new(corner.x + x, corner.y + y)
    };
    // Which cells are solid, and how hot the terrain in sight is, which the GPU raises into the
    // heat haze.
    let (cells, mut heat): (Vec<u8>, Vec<u8>) = if grid.shadows || fog || key.haze {
        let near_solid = view.near_solid();
        // An object standing in the open (a solid feature in no wall: a standing stone, a
        // boulder) shows its ground, which is shaded as the open ground about it.
        let solid = |p, t| {
            let def = content.terrain(t);
            let object = def.stands_up() && cell_colour::wall_of(view, p, t).is_none();
            !def.walkable && !def.transparent && !object
        };
        // A wall not seen beside the floor seen shades it too (`near_solid`).
        let near = |p| near_solid.binary_search(&p).is_ok();
        let facts = (0..size[0] * size[1]).map(at).map(|p| match shown(p) {
            CellView::Visible(t) => (solid(p, t), effects::byte(content.terrain(t).haze)),
            CellView::Remembered(t) => (solid(p, t) || near(p), 0),
            CellView::Unknown => (near(p), 0),
        });
        facts.map(|(solid, heat)| (u8::from(solid), heat)).unzip()
    } else {
        Default::default()
    };
    if !key.haze || heat.iter().all(|&h| h == 0) {
        heat = Vec::new();
    }
    let solid = (grid.shadows || fog || !heat.is_empty()).then(|| {
        let (air, air_spread) = if fog {
            air_glow::of_view((view, looks), &key.fire, corner, size.into())
        } else {
            Default::default()
        };
        // What the glyphs cast (`casts::cast`), with the corner shadows; the creatures' are
        // placed each frame (`place_creature_shadows`).
        let (casts, height_noise) = if grid.shadows {
            (0..size[0] * size[1])
                .map(|i| {
                    let top = grid.held.top(view, at(i));
                    crate::render::casts::cast(view, &hidden_casters, at(i), top)
                })
                .unzip()
        } else {
            Default::default()
        };
        let creatures = grid
            .solid
            .as_ref()
            .map(|s| (&s.creatures, &s.creature_glyphs));
        crate::frontend::Solid {
            size,
            before: before.to_array(),
            cells,
            air,
            air_spread,
            casts,
            height_noise,
            creatures: creatures.map_or_else(Vec::new, |c| c.0.clone()),
            creature_glyphs: creatures.map_or_else(Vec::new, |c| c.1.clone()),
            heat,
        }
    });
    let air = &looks.air_glow;
    let hazy = solid.as_ref().is_some_and(|s| !s.air.is_empty());
    grid.air = Default::default();
    if hazy {
        let c = crate::render::particles::linear(air.color);
        grid.air = ([air.dim, air.glow], [c.red, c.green, c.blue]);
    }
    grid.snow = snow_def.map_or([[0.0; 3]; 2], |def| {
        [def.color, def.shade].map(|c| {
            let c = crate::render::particles::linear(c);
            [c.red, c.green, c.blue]
        })
    });
    if grid.solid != solid {
        (grid.solid, grid.solid_sent) = (solid, false);
    }
    grid.hidden_casters = hidden_casters;
    let drawn = |p: Pos| {
        let c = grid.to_console(p);
        (0..cols as i32).contains(&c.x) && (0..rows as i32).contains(&c.y)
    };
    // Out of sight the hidden caster's glyph, as on the grid, else what the map would draw.
    let glyph = |p: Pos| {
        let hidden = &grid.hidden_casters;
        if let Ok(i) = hidden.binary_search_by_key(&p, |c| c.pos) {
            return Some(hidden[i].glyph);
        }
        match shown(p) {
            CellView::Visible(t) | CellView::Remembered(t)
                if crate::render::casts::shaped(view, p) =>
            {
                Some(content.terrain(t).glyph_at(p))
            }
            _ => None,
        }
    };
    grid.off_grid = (0..size[0] * size[1])
        .map(at)
        .filter(|&p| grid.shadows && !drawn(p))
        .filter_map(|p| Some((p, glyph(p)?)))
        .collect();
    let cols = grid.console.cols() as usize;
    let mut grounds = vec![None; cols * grid.console.rows() as usize];
    for sy in 0..grid.console.rows() as i32 {
        for sx in 0..grid.console.cols() as i32 {
            let p = Pos::new(ox + sx, oy + sy);
            let seen = shown(p);
            let top_stack = grid.held.top(view, p);
            let top = top_stack.map(|s| (content.object(s.object).glyph, view.lore().fg(s)));
            // A chest takes its band's colour, and keeps its glyph over a known trap.
            let chest = view.chest_at(p);
            let band = chest.and_then(|c| content.chests().bands.get(c.band));
            let trap = (view.trap(p).filter(|_| chest.is_none())).map(|t| content.trap(t));
            let below = view.below(p);
            // The face of smoke is seen, lit, over what the player remembers there, if anything.
            let smoke = view.smoke_face(p);
            let smoke_over = |bg| zone_tint::tinted(bg, ZoneKind::Smoke);
            let facts = match (below, seen) {
                (Some(below), _) => below_facts(view, p, below),
                (None, CellView::Unknown) => {
                    if smoke {
                        let (ch, fg) = (' ', Rgb::BLACK);
                        let bg = smoke_over(Rgb::BLACK);
                        grid.console.put(sx, sy, Cell { ch, fg, bg });
                    }
                    continue;
                }
                (None, CellView::Visible(t) | CellView::Remembered(t)) => Facts {
                    terrain: t,
                    remembered: matches!(seen, CellView::Remembered(_)),
                    over: trap.map(|trap| (trap.glyph, trap.fg)),
                    top,
                    // A seal gate or stone in its mark's colour (`content/seal.rs`).
                    own: band.map(|b| b.fg).or(view.seal_mark(p).map(|m| m.fg)),
                    ground: view.ground(p),
                    wall: cell_colour::wall_of(view, p, t),
                    snow: view.snow(p),
                    trodden: view.trodden(p),
                    damp: if overworld { 0 } else { view.damp(p) },
                    char: view.scorch(p).filter(|_| show_blood),
                    stain: view.blood(p).filter(|_| show_blood),
                    zone: view.zone_at(p).filter(|_| !smoke),
                },
            };
            let (mut cell, mut ground) = compose(view, p, &facts);
            if smoke {
                cell.bg = smoke_over(cell.bg);
                (ground[0], ground[1], ground[6], ground[11]) = (0, 0, 0, 0);
            }
            grid.console.put(sx, sy, cell);
            grid.console.set_ground(sx, sy, ground);
            // The ground below, blurred by its depth (`Console::set_blur`), never animated.
            if below.is_some() {
                grid.console.set_blur(sx, sy, storey);
                continue;
            }
            let g = cell_colour::shown(content, facts.terrain, facts.ground, facts.wall);
            grounds[sy as usize * cols + sx as usize] = (ground_noise::blending(content, g))
                .filter(|_| !smoke && !ground_noise::built(view, p, facts.terrain));
            // A thing on glowing terrain hides its glyph: it glows if it glows itself.
            if key.glow
                && let CellView::Visible(t) = seen
            {
                let glow =
                    top_stack.map_or(content.terrain(t).glow, |s| content.object(s.object).glow);
                grid.console.set_glow(sx, sy, effects::byte(glow));
            }
            if key.light_fx
                && let CellView::Visible(t) = seen
            {
                let shine = match (trap, top_stack) {
                    _ if emitters.binary_search(&p).is_ok() => shine::MATTE,
                    (Some(_), _) => shine::MATTE,
                    (None, Some(stack)) => shine::of_stack(content, stack),
                    (None, None) => shine::of_terrain(content, t),
                };
                grid.console.set_shine(sx, sy, shine);
            }
            // Shape light lights an object's glyph (an item, a trap, a chest, a feature on its
            // ground), never a surface's (walls, floors, water), whose tiles would each be lit
            // apart (`Console::tilt`).
            if let CellView::Visible(t) | CellView::Remembered(t) = seen
                && (top.is_some()
                    || trap.is_some()
                    || chest.is_some()
                    || content.terrain(t).ground.is_some())
            {
                grid.console.tilt(sx, sy);
            }
            if let CellView::Visible(t) = seen
                && top.is_none()
                && trap.is_none()
            {
                match anims.terrain(t) {
                    Some(TerrainAnim::Grid { .. }) => {
                        grid.console.animate(sx, sy, anims.cell(t, p, view.flow(p)))
                    }
                    Some(TerrainAnim::Free) => grid.free_terrain.push((p, t)),
                    None => {}
                }
            }
        }
    }
    for (i, quarters) in ground_noise::meetings(&grounds, cols) {
        let mut ground = grid.console.ground()[i];
        ground[5] = quarters;
        (grid.console).set_ground((i % cols) as i32, (i / cols) as i32, ground);
    }
}

/// The cells whose glyph is hidden under one on the free-glyph layer, sorted: where a creature is
/// drawn `standing`, whatever lies there; and of the cells other glyphs are drawn `over` (those a
/// running slide starts from or passes, those a dying glyph is still on, the line of fire's while
/// aiming), the ones where the map draws nothing but bare terrain: no object, trap, chest, or
/// stairs.
fn gives_way(
    view: &PerceptionView<'_>,
    held: &held::Held,
    over: impl Iterator<Item = Pos>,
    standing: impl Iterator<Item = Pos>,
) -> Vec<Pos> {
    let stairs = |p| match view.cell(p) {
        CellView::Visible(t) | CellView::Remembered(t) => {
            view.content().terrain(t).stairs.is_some()
        }
        CellView::Unknown => false,
    };
    let bare = |&p: &Pos| {
        held.top(view, p).is_none()
            && view.trap(p).is_none()
            && view.chest_at(p).is_none()
            && !stairs(p)
    };
    let mut cells: Vec<Pos> = over.filter(bare).chain(standing).collect();
    cells.sort();
    cells.dedup();
    cells
}

/// The creatures' shadows: each creature seen casts its drop shadow where its
/// glyph is drawn at `time` (sliding, lunging), shaped by the glyph, into [`MapGrid::solid`]'s
/// creature bytes and glyphs, marked changed only when they moved; one not shown
/// (`PerceptionView::unseen_casters`) where it stands. A caster out of sight
/// ([`MapGrid::hidden_casters`]) or off the grid ([`MapGrid::off_grid`]), which the grid does not
/// draw, gives its glyph there too, for its shadow's shape. None without the corner shadows.
fn place_creature_shadows(
    grid: &mut MapGrid,
    view: &PerceptionView<'_>,
    motion: &Motion,
    time: f32,
    atlas: &GlyphAtlas,
) {
    let (shadows, Some(solid)) = (grid.shadows, grid.solid.as_mut()) else {
        return;
    };
    let (mut creatures, mut glyphs) = (Vec::new(), Vec::new());
    if shadows {
        creatures.resize(solid.cells.len(), 0);
        glyphs.resize(solid.cells.len(), 0);
        let corner = grid.level_origin - UVec2::from(solid.before).as_ivec2();
        let [w, h] = solid.size.map(|side| side as i32);
        let index = |at: IVec2| {
            let [x, y] = (at - corner).to_array();
            ((0..w).contains(&x) && (0..h).contains(&y)).then_some((y * w + x) as usize)
        };
        for c in &grid.hidden_casters {
            if let Some(i) = index(IVec2::new(c.pos.x, c.pos.y)) {
                glyphs[i] = atlas.glyph(c.glyph);
            }
        }
        let content = view.content();
        let seen = (motion.standing(view, time))
            .map(|(a, p)| (motion.actor_pos(a.id, p, time), a.glyph(content)));
        // The ground in smoke is not seen, nor a shadow on it.
        let unseen = (view.unseen_casters().iter())
            .filter(|c| !view.smoke_face(c.pos))
            .map(|c| (point(c.pos), c.glyph));
        for (at, glyph) in seen.chain(unseen) {
            let home = at.round();
            if let Some(i) = index(home.as_ivec2()) {
                let offset = (at - home).to_array();
                creatures[i] = crate::frontend::creature_byte(offset);
                glyphs[i] = atlas.glyph(glyph);
            }
        }
        // Off the grid no creature's shadow shows, so what it stands in keeps its glyph.
        for &(p, glyph) in &grid.off_grid {
            if let Some(i) = index(IVec2::new(p.x, p.y)) {
                (creatures[i], glyphs[i]) = (0, atlas.glyph(glyph));
            }
        }
    }
    if solid.creatures != creatures || solid.creature_glyphs != glyphs {
        (solid.creatures, solid.creature_glyphs) = (creatures, glyphs);
        grid.solid_sent = false;
    }
}

/// The terrain `fire` (`MapKey::fire`, sorted) draws the cell at `p` as, if any.
fn shown_terrain(fire: &[(Pos, TerrainId)], p: Pos) -> Option<TerrainId> {
    (fire.binary_search_by_key(&p, |&(q, _)| q).ok()).map(|i| fire[i].1)
}

/// What the map draws one cell from ([`compose`]): a cell here, or the ground far below an air
/// cell ([`below_facts`]), so both are drawn alike.
struct Facts<'a> {
    terrain: TerrainId,
    /// Remembered, not seen now: dimmed ([`remembered`]).
    remembered: bool,
    /// What is drawn over all else, its glyph and colour: a known trap, a creature far below.
    over: Option<(char, Rgb)>,
    /// The top of the pile lying there.
    top: Option<(char, Rgb)>,
    /// The terrain's own colour there: a chest's band's, a seal's mark's.
    own: Option<Rgb>,
    /// The ground a feature stands on, whose background it takes.
    ground: Option<TerrainId>,
    /// The wall it is set in ([`cell_colour::wall_of`]), whose background it takes.
    wall: Option<TerrainId>,
    /// The snow, in mm, and how far it is packed (`PerceptionView::trodden`).
    snow: u32,
    trodden: u8,
    /// How damp its ground is (`PerceptionView::damp`).
    damp: u8,
    char: Option<&'a Stain>,
    stain: Option<&'a Stain>,
    zone: Option<ZoneKind>,
}

/// The ground far below the air cell at `p` (docs/dev/world.md): seen now, the creature
/// standing there as it stood, the top of the pile, and the snow; remembered, its terrain.
fn below_facts<'a>(view: &PerceptionView<'a>, p: Pos, below: BelowView<'a>) -> Facts<'a> {
    let content = view.content();
    let (over, top) = match below {
        BelowView::Visible(cell) => (
            (cell.actor).map(|a| (a.glyph(content), a.fg(content))),
            (cell.pile.as_ref()).map(|s| (content.object(s.object).glyph, view.lore().fg(s))),
        ),
        BelowView::Remembered(_) => (None, None),
    };
    Facts {
        terrain: below.terrain(),
        remembered: matches!(below, BelowView::Remembered(_)),
        over,
        top,
        own: None,
        ground: view.below_ground(p, below),
        wall: None,
        snow: view.below_snow(p, below),
        trodden: 0,
        damp: 0,
        char: None,
        stain: None,
        zone: None,
    }
}

/// The cell `f` draws at `p` in base colours (the shader lights it), with its ground for the
/// shader (`Console::set_ground`): its snow (`snow.rs`) and the noise profiles of the terrain's
/// glyph and of the ground's background. The glyph of what is over all, else of the pile (known
/// stairs keep theirs, in its colour), else of the terrain; char and then blood over the snow
/// ([`blood::laid`]), the zone's tint, and a remembered cell dimmed.
fn compose(view: &PerceptionView<'_>, p: Pos, f: &Facts<'_>) -> (Cell, [u8; 12]) {
    let content = view.content();
    let def = content.terrain(f.terrain);
    let (ch, fg) = match (f.over, f.top) {
        (Some(over), _) => over,
        (None, Some((_, fg))) if def.stairs.is_some() => (def.glyph_at(p), fg),
        (None, Some(top)) => top,
        (None, None) => (
            def.glyph_at(p),
            // A deciduous plant takes its prototype's colour of the hour.
            (f.own).unwrap_or_else(|| {
                let leaf = def.leaves.as_deref().zip(view.leaf(p));
                (leaf.and_then(|(year, leaf)| cell_colour::leaf_colour(year, f.terrain, leaf)))
                    .unwrap_or(def.fg)
            }),
        ),
    };
    // What lies over the terrain lies in the blood: only the background takes it.
    let over = f.over.is_some() || f.top.is_some();
    // It keeps its glyph whole in the snow, as do the terrains the player acts on or finds the
    // way by (`snow.rs`).
    let keep = over || snow::left_whole(def);
    let wall = !def.transparent;
    // The terrain's own glyph varies as it; its background as the terrain that shows there.
    let fg_noise = match f.over.is_none() && f.top.is_none() && f.own.is_none() {
        true => ground_noise::of(content, f.terrain) | if def.petals { PETALS } else { 0 },
        false => 0,
    };
    let shown = cell_colour::shown(content, f.terrain, f.ground, f.wall);
    let (bg, bg_noise) = (content.terrain(shown).bg, ground_noise::of(content, shown));
    let snow_def = content.climate().snow();
    let snow = snow_def.map_or(0, |_| f.snow);
    let [depth, mut buried] = snow::bytes(snow, def.snow_hides, keep);
    // A stain under a roof melted no snow, so none runs in over it (`cell_snowy`).
    if (f.char.is_some() || f.stain.is_some()) && view.roofed_at(p) {
        buried = 0;
    }
    let (fg, (stain, share)) = blood::laid(fg, f.char, f.stain, view.time(), wall, over);
    let tint = |c| f.zone.map_or(c, |kind| zone_tint::tinted(c, kind));
    let dim = |c| if f.remembered { remembered(c) } else { c };
    let (fg, bg, Rgb { r, g, b }) = (dim(fg), dim(tint(bg)), dim(tint(stain)));
    (
        Cell { ch, fg, bg },
        [
            depth, buried, fg_noise, bg_noise, f.trodden, 0, f.damp, 0, r, g, b, share,
        ],
    )
}

/// The glyph's noise byte's flag for petals (`frontend::Cells::ground`).
const PETALS: u8 = 0x80;

/// Remembered terrain: dim and desaturated, so it never reads as "in view" (visible terrain in
/// the dark stays a little brighter; see `render::lighting::TERRAIN_FLOOR`).
fn remembered(c: Rgb) -> Rgb {
    let luma = (u32::from(c.r) * 54 + u32::from(c.g) * 183 + u32::from(c.b) * 19) / 256;
    let f = |v: u8| ((u32::from(v) + luma) / 2 * 35 / 100) as u8;
    Rgb::new(f(c.r), f(c.g), f(c.b))
}

/// The message line, or the prompt of the input mode; look mode and aiming describe the cell
/// under the cursor (its blood only if `blood` is shown). Outside the prompts it shows this
/// turn's messages, a page at a time at `--more--` ([`more`]).
fn draw_messages(
    console: &mut Console,
    game: &Game,
    mode: InputMode,
    bindings: &Bindings,
    blood: bool,
) {
    // A prompt's room: the message line between its margins.
    let room = console.cols() as i32 - 2;
    if let InputMode::Way(ask) = mode {
        console.print_in(1, 0, &ask.prompt(bindings), ACCENT, room);
        return;
    }
    if let InputMode::Go(place) = mode {
        let Some(place) = place else {
            console.print_in(1, 0, &ui(T::GO), ACCENT, room);
            return;
        };
        let about = match place.edge {
            true => ui(T::GO_EDGE),
            false => look::describe(&game.world.perception(), place.at, blood),
        };
        console.print_clipped(1, 0, &about, TEXT);
        console.print_clipped(1, 1, &ui(T::GO_HINT), ACCENT);
        return;
    }
    if mode == InputMode::Rest {
        console.print_in(1, 0, &rest_prompt(), ACCENT, room);
        return;
    }
    if let InputMode::Aim(aim) = mode {
        let view = game.world.perception();
        let line = aim.line(&view);
        let mut about = look::describe(&view, aim.at, blood);
        if let Some(refusal) = line.refusal {
            about = format!("{about} {}", refusal.text());
        }
        console.print_clipped(1, 0, &about, TEXT);
        let missile = match aim.kind {
            AimKind::Fire => view.ready_to_fire().map(|(_, item, _)| item),
            AimKind::Throw(item) | AimKind::Zap(item) | AimKind::Read(item) => Some(item),
            AimKind::Ability(_) => None,
        };
        let content = view.content();
        // What is aimed, as a phrase the prompt says in its own form: an ability by its
        // name, an item as the player knows its type.
        let ready = match aim.kind {
            AimKind::Ability(ability) => content.ability_phrase(ability).into(),
            _ => (missile.and_then(|i| view.inventory().get(i))).map_or_else(Arg::empty, |s| {
                let named = view.lore().object_phrase(s.object);
                // A wand the player knows says what it does in their hands (its rung).
                match view
                    .wand_does(s)
                    .filter(|_| matches!(aim.kind, AimKind::Zap(_)))
                {
                    Some(does) => Arg::text(ui_with(
                        T::AIM_WAND,
                        &[("item", named.into()), ("does", does.into())],
                    )),
                    None => named.into(),
                }
            }),
        };
        let confirm = (bindings.key_name(aim.kind.confirm())).unwrap_or_else(|| "?".to_string());
        let prompt = aim.prompt(ready, &confirm);
        console.print(1, 1, &prompt, ACCENT);
        return;
    }
    if let InputMode::Look(p) = mode {
        let about = look::describe(&game.world.perception(), p, blood);
        console.print_clipped(1, 0, &about, TEXT);
        let prompt = match bindings.key_name(KeyCommand::Look) {
            Some(key) => ui_with(T::LOOK_HINT, &[("own", Arg::text(key))]),
            None => ui(T::LOOK_HINT_ESC),
        };
        // What Knowledge tells of a creature takes the row's start: the description above is
        // long enough to clip, the hint can spare it.
        let x = match look::known(&game.world.perception(), p) {
            Some(known) => 2 + console.print_clipped(1, 1, &known, TEXT),
            None => 1,
        };
        console.print_clipped(x, 1, &prompt, TEXT_DIM);
        return;
    }
    more::draw(console, game, mode, bindings);
}

/// A logged message as the player reads it: rendered in their language (`text::message`;
/// `docs/dev/localization.md`), its repeats counted, the keys it names as
/// bound ([`message_key`]).
fn message_text(content: &Content, entry: &Entry, bindings: &Bindings) -> String {
    text::message(content, entry, &|id| message_key(bindings, id))
}

/// A key a message names by its command's id (`{key:help}`), as bound: `?`
/// for `help` with the default keys (`Welcome to Showcase. Press ? for controls.`). Without a key,
/// help points at Esc, whose pause menu holds Controls (as [`controls_hint`] does), and any
/// other command is named.
fn message_key(bindings: &Bindings, id: &str) -> String {
    let Some(command) = KeyCommand::from_id(id) else {
        return id.to_string();
    };
    bindings.key_name(command).unwrap_or_else(|| match command {
        KeyCommand::Help => "Esc".to_string(),
        other => other.name(),
    })
}

/// The rest prompt, naming each choice's fixed key (`settings::fixed::REST`) where a word starts
/// with it: `Rest: (h)our, until (d)awn, until (n)ightfall? (Esc to cancel)`.
fn rest_prompt() -> String {
    let choices: Vec<String> = (crate::settings::fixed::REST.iter())
        .map(|(key, _, words)| {
            let words = &ui(*words);
            let mut starts = std::iter::once(0).chain(words.match_indices(' ').map(|(i, _)| i + 1));
            match starts.find(|&at| words[at..].starts_with(key)) {
                Some(at) => {
                    let rest = &words[at + key.len()..];
                    format!("{}({key}){rest}", &words[..at])
                }
                None => format!("{words} ({key})"),
            }
        })
        .collect();
    ui_with(T::REST, &[("choices", Arg::text(choices.join(", ")))])
}

/// The status bar's reminder of where the keys are: the help key, else the pause menu (which
/// holds Controls).
fn controls_hint(bindings: &Bindings) -> String {
    match bindings.key_name(KeyCommand::Help) {
        Some(key) => ui_with(T::CONTROLS, &[("own", Arg::text(key))]),
        None => ui(T::CONTROLS_MENU),
    }
}

fn draw_status(
    console: &mut Console,
    game: &Game,
    y: i32,
    (clock, dev): (Clock, bool),
    hint: &str,
) {
    let cols = console.cols() as i32;
    console.fill(
        0,
        y,
        cols,
        1,
        Cell {
            ch: ' ',
            fg: TEXT,
            bg: PANEL_BG,
        },
    );
    let view = game.world.perception();
    let segments = status_segments(&view, clock, dev);
    // The controls hint matters most to new players, so it keeps its place unless the window is
    // very narrow; status segments give way around it.
    let hint_w = hint.chars().count() as i32;
    let show_hint = cols >= 50;
    let reserved = if show_hint { hint_w + 3 } else { 0 };
    let width = (cols - 2 - reserved).max(0) as usize;
    let line = fit_segments(&segments, width);
    console.print(1, y, &line, TEXT);
    // The hunger word's colour, as it worsens.
    if let Some(hunger) = view.own_hunger()
        && let Some(tint) = hunger_tint(hunger)
        && let name = word(hunger.name(), "Bare")
        && let Some(x) = segment_x(&line, &name)
    {
        console.print(1 + x, y, &name, tint);
    }
    if show_hint {
        console.print(cols - hint_w - 1, y, hint, TEXT_DIM);
    }
}

/// The colour of the status bar's hunger word, if it has one of its own: from Hungry down.
fn hunger_tint(hunger: Hunger) -> Option<Rgb> {
    match hunger {
        Hunger::Hungry => Some(HUNGRY),
        Hunger::Weak => Some(WEAK),
        Hunger::Fainting => Some(FAINTING),
        Hunger::Starving => Some(STARVING),
        Hunger::NotHungry | Hunger::Satiated | Hunger::Bloated => None,
    }
}

/// Where segment `text` starts in `line` ([`fit_segments`]), in characters: the whole of a
/// segment, so a level or a status effect with the word in its name is not taken for it.
fn segment_x(line: &str, text: &str) -> Option<i32> {
    let mut x = 0;
    for segment in line.split(SEP) {
        if segment == text {
            return Some(x);
        }
        x += (segment.chars().count() + SEP.chars().count()) as i32;
    }
    None
}

/// The status bar's segments, a HUD of the character's status, drawn from what the
/// player perceives (`view`) only, in display order, the time on `clock`. The date, the moon,
/// the weather, and the temperature are the pause menu's (`almanac.rs`), not the bar's. The
/// turn, the position, the light at the player's feet, the vision profile, and the seed are
/// developer segments, shown only where the dev keys are on (`dev`): a player is never told of
/// them.
fn status_segments(view: &PerceptionView, clock: Clock, dev: bool) -> Vec<Segment> {
    let content = view.content();
    // Display order; the number is the drop priority (higher drops first when space runs out;
    // of equal ones the later first). Hit points matter most after the level, and mana right
    // after them, then each alternative resource the player holds (`Rage 7`, `Sta 7/10`), giving
    // way before mana: they outlast the time, and so do the conditions on the character
    // ([`conditions`]). The character level (`Lv 3`) comes after them and goes before them, but
    // after the time. The pool everyone holds (stamina) shows only below full, so it takes no
    // room on a narrow line while it is not in use (the character screen always lists it).
    let resources = (view.own_resources().into_iter())
        .filter(|r| !(content.resource(r.resource).everyone && r.value >= r.max))
        .map(|r| {
            let def = content.resource(r.resource);
            let (name, value) = (
                ("name", Arg::said(data_line::resource_short(&def.id))),
                ("value", number(r.value)),
            );
            let text = match def.show_max {
                true => ui_with(T::RESOURCE, &[name, value, ("max", number(r.max))]),
                false => ui_with(T::RESOURCE_VALUE, &[name, value]),
            };
            Segment::new(1, text)
        });
    // The kept beasts (a companion, a familiar), each its name and how it
    // looks, in words ("Snel: unhurt"), or "Snel: with you" while it travels in the retinue, in
    // actor id order; cut down to its name before it is dropped.
    let kept: Vec<Segment> = (view.kept())
        .map(|(ally, data)| {
            let name = ("name", Arg::text(data.name.clone()));
            let text = match ally.retinue {
                true => ui_with(T::KEPT_RETINUE, &[name]),
                false => ui_with(T::KEPT, &[name, ("health", ally.health.word().into())]),
            };
            Segment::new(2, text).or_short(data.name.clone())
        })
        .collect();
    let stance = view.own_stance();
    let head = [
        Segment::new(1, label_in(content, view.level_name().clone())),
        Segment::new(1, hp_text(view)),
        Segment::new(1, mp_text(view)),
    ];
    let level = number(view.own_experience().level);
    let rest = [
        Some(Segment::new(1, ui_with(T::LEVEL, &[("level", level)]))),
        (!stance.is_neutral())
            .then(|| Segment::new(1, label_in(content, content.stance_phrase(stance)))),
    ];
    let tail = [
        view.region().map(|r| Segment::new(4, r)),
        Some(Segment::new(1, clock.format(view.time()))),
    ];
    // The developer segments, which give way first.
    let dev_tail = dev.then(|| {
        let pos = view.viewer();
        let light = view.light(pos).map_or(0, |l| l.brightness());
        [
            Segment::new(6, format!("Turn {}", view.turn())),
            Segment::new(10, format!("{},{}", pos.x, pos.y)),
            Segment::new(7, format!("Light {light}")),
            Segment::new(8, format!("{} vision", view.vision().name)),
            Segment::new(11, format!("Seed {}", view.seed())),
        ]
    });
    (head.into_iter())
        .chain(resources)
        .chain(conditions(view))
        .chain(rest.into_iter().flatten())
        .chain(kept)
        .chain(tail.into_iter().flatten())
        .chain(dev_tail.into_iter().flatten())
        .collect()
}

/// The status bar's hit points (`HP 9/12`), with a shield's beside them while one holds
/// (`HP 9/12 +5`).
fn hp_text(view: &PerceptionView) -> String {
    let (hp, max) = view.own_hp();
    let (hp, max) = (("hp", number(hp)), ("max", number(max)));
    match view.own_shield() {
        Some(shield) => ui_with(T::HP_SHIELD, &[hp, max, ("shield", number(shield))]),
        None => ui_with(T::HP, &[hp, max]),
    }
}

/// The status bar's mana (`MP 3/5`).
fn mp_text(view: &PerceptionView) -> String {
    let (mp, max) = view.own_mana();
    ui_with(T::MP, &[("mp", number(mp)), ("max", number(max))])
}

/// A number for a UI text's slot (`{hp:bare}`).
fn number(n: impl Into<i64>) -> Arg {
    Arg::Number(n.into())
}

/// The conditions on the character, in display order, as the status bar's segments: the status
/// effects the player suffers (by name, never how bad, the most important first: the last gives way
/// first), Dazzled (strong light on light-blind eyes), Averted (eyes kept from a gaze), hunger
/// (shown unless the player is Not hungry; from Hungry down it outlasts everything, the level's
/// name too), and the burden (when there is one), which slows everything the player does. The
/// Character screen lists the same, all of them, however narrow the window, so the two never
/// disagree.
fn conditions(view: &PerceptionView) -> Vec<Segment> {
    let content = view.content();
    let burden = view.own_load().burden();
    let hunger = view.own_hunger().filter(|h| *h != Hunger::NotHungry);
    let effects = (view.own_effects()).map(|s| Segment::new(1, label(content.status_phrase(s))));
    let rest = [
        (view.dazzled()).then(|| Segment::new(1, ui(T::DAZZLED))),
        (view.averted()).then(|| Segment::new(1, ui(T::AVERTED))),
        view.own_gathered().map(|g| Segment::new(1, gathered(g))),
        hunger.map(|h| Segment::new(u8::from(hunger_tint(h).is_none()), word(h.name(), "Bare"))),
        (burden != Burden::Unburdened).then(|| Segment::new(1, word(burden.name(), "Bare"))),
    ];
    effects.chain(rest.into_iter().flatten()).collect()
}

/// What the player's unique boots have gathered, in the status bar's words.
fn gathered(gathered: OwnGathered) -> String {
    match gathered {
        OwnGathered::Steps(1) => ui(T::MOMENTUM_ONE),
        OwnGathered::Steps(_) => ui(T::MOMENTUM_TWO),
        OwnGathered::FullTilt => ui(T::FULL_TILT),
        OwnGathered::Dodge(n) => ui_with(T::GATHERED, &[("count", number(n))]),
    }
}

/// One segment of the status bar.
struct Segment {
    /// Drop priority: higher gives way first when space runs out.
    priority: u8,
    text: String,
    /// What it is cut down to before it is dropped, if anything.
    short: Option<String>,
}

impl Segment {
    fn new(priority: u8, text: impl Into<String>) -> Self {
        Self {
            priority,
            text: text.into(),
            short: None,
        }
    }

    fn or_short(self, short: impl Into<String>) -> Self {
        Self {
            short: Some(short.into()),
            ..self
        }
    }

    /// The text in `form`: 0 dropped, 1 short, 2 full.
    fn at(&self, form: u8) -> Option<&str> {
        match form {
            2 => Some(&self.text),
            1 => self.short.as_deref(),
            _ => None,
        }
    }
}

/// What the status bar's segments are joined with.
const SEP: &str = "  ";

/// Joins `segments` with separators so the line fits in `width` characters: the segment with
/// the highest priority number gives way first, cut down to its short form if it has one, else
/// dropped. Then, most important first, segments take back the room that is left, until one
/// that was dropped does not fit. Kept segments stay in their original order.
fn fit_segments(segments: &[Segment], width: usize) -> String {
    let line = |forms: &[u8]| {
        (segments.iter().zip(forms))
            .filter_map(|(s, &form)| s.at(form))
            .collect::<Vec<_>>()
            .join(SEP)
    };
    let fits = |forms: &[u8]| line(forms).chars().count() <= width;
    // Shorter forms: a short form if the segment has one, else dropped.
    let shorter = |s: &Segment, form: u8| if form == 2 && s.short.is_some() { 1 } else { 0 };
    let longer = |s: &Segment, form: u8| if form == 0 && s.short.is_some() { 1 } else { 2 };
    let mut forms: Vec<u8> = vec![2; segments.len()];
    while !fits(&forms) {
        let shown = forms.iter().filter(|f| **f > 0).count();
        let give_way = (segments.iter().enumerate())
            .filter(|(i, _)| forms[*i] > 0)
            .max_by_key(|(i, s)| (s.priority, *i))
            .map(|(i, s)| (i, shorter(s, forms[i])));
        match give_way {
            Some((i, form)) if form > 0 || shown > 1 => forms[i] = form,
            // A single segment that is still too long is cut at the edge.
            _ => return line(&forms).chars().take(width).collect(),
        }
    }
    let mut order: Vec<usize> = (0..segments.len()).collect();
    order.sort_by_key(|&i| (segments[i].priority, i));
    for i in order {
        while forms[i] < 2 {
            let was = forms[i];
            forms[i] = longer(&segments[i], was);
            if !fits(&forms) {
                forms[i] = was;
                break;
            }
        }
        if forms[i] == 0 {
            break;
        }
    }
    line(&forms)
}

/// A test world: average scores (St 10 To 10, so burdened over 15 kg), standing on two chain
/// mails (22 kg).
#[cfg(test)]
pub(crate) fn hoard() -> ascmearc_simulation::World {
    let mut files = ascmearc_assets::files();
    files.insert(
        "levels/hoard.toml",
        "name = \"Hoard\"\nmap = '''\n#####\n#@..#\n#####\n'''\n[legend]\n\
         \"@\" = { terrain = \"floor\", spawn = \"player\", \
         objects = [\"chain_mail\", \"chain_mail\"] }\n",
    );
    files.insert(
        "scenarios/hoard.toml",
        "name = \"Hoard\"\nstart_level = \"hoard\"\n",
    );
    let content = ascmearc_simulation::content::Content::load(&files).expect("valid");
    ascmearc_simulation::World::new(std::sync::Arc::new(content), "hoard", None).expect("world")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frontend::air_word;
    use crate::render::console::CellAnim;
    use crate::test_support::LOOKS;
    use ascmearc_simulation::content::CombatStance;
    use ascmearc_simulation::content::Content;
    use ascmearc_simulation::{Action, Dir, Positions, World};
    use std::sync::Arc;

    /// The map's key for a level drawn whole from its corner, with nothing in motion.
    fn key(w: i32, h: i32) -> MapKey {
        MapKey {
            area: Rect2 { x: 0, y: 0, w, h },
            glow: true,
            ..MapKey::default()
        }
    }

    #[test]
    fn the_status_bar_shows_the_burden_after_the_hit_points_and_mana_and_keeps_it_late() {
        let mut world = hoard();
        let texts = |w: &World| -> Vec<String> {
            status_segments(&w.perception(), Clock::H24, true)
                .into_iter()
                .map(|s| s.text)
                .collect()
        };
        assert!(
            !texts(&world).iter().any(|t| t.contains("urdened")),
            "unburdened: nothing"
        );
        world.apply(&Action::PickUp(Positions::default()));
        let segments = status_segments(&world.perception(), Clock::H24, true);
        assert_eq!(segments[1].text, "HP 10/10");
        assert_eq!(
            segments[2].text, "MP 0/0",
            "mana right after the hit points"
        );
        assert_eq!(segments[3].text, "Burdened", "then the burden");
        // Narrow: the time gives way first, then the burden, before the mana and hit points.
        let line = "Hoard  HP 10/10  MP 0/0  Burdened";
        assert_eq!(fit_segments(&segments, line.chars().count()), line);
        assert_eq!(
            fit_segments(&segments, line.chars().count() - 1),
            "Hoard  HP 10/10  MP 0/0"
        );
        assert!(fit_segments(&segments, 66).contains("Burdened  Lv 1  08:"));
    }

    #[test]
    fn the_status_bar_says_averted_while_an_averted_gaze_is_in_sight() {
        let mut files = ascmearc_assets::files();
        files.insert(
            "data/creatures/starer.toml",
            "[[creature]]\nid = \"starer\"\nname = \"starer\"\nglyph = \"S\"\nfg = \"#40a040\"\n\
             weight = 1000\nfaction = \"undead\"\nlevel = 1\nxp = 1\n\
             [creature.gaze]\nrange = 4\naverted = true\n\
             riders = [{ status = \"transfixed\", chance = 100, severity = 1 }]\n",
        );
        files.insert(
            "levels/stare.toml",
            "name = \"Stare\"\nambient = [255, 255, 255, 0]\nmap = '''\n########\n#@....S#\n########\n'''\n\
             [legend]\n\"@\" = { terrain = \"floor\", spawn = \"player\" }\n\
             \"S\" = { terrain = \"floor\", creature = \"starer\" }\n",
        );
        files.insert(
            "scenarios/stare.toml",
            "name = \"Stare\"\nstart_level = \"stare\"\n",
        );
        let content = Arc::new(Content::load(&files).expect("valid"));
        let world = World::new(content, "stare", None).expect("world");
        let texts: Vec<String> = status_segments(&world.perception(), Clock::H24, true)
            .into_iter()
            .map(|s| s.text)
            .collect();
        assert!(texts.contains(&"Averted".to_string()), "{texts:?}");
    }

    #[test]
    fn the_status_bar_names_the_momentum_unique_boots_build() {
        let mut files = ascmearc_assets::files();
        files.insert(
            "levels/run.toml",
            "name = \"Run\"\nambient = [255, 255, 255, 0]\nmap = '''\n########\n#@.....#\n########\n'''\n\
             [legend]\n\"@\" = { terrain = \"floor\", spawn = \"player\" }\n",
        );
        files.insert(
            "scenarios/run.toml",
            "name = \"Run\"\nstart_level = \"run\"\nwield = [\"unique:leohtfot\"]\n",
        );
        let content = Arc::new(Content::load(&files).expect("valid"));
        let mut world = World::new(content, "run", None).expect("world");
        let texts = |w: &World| -> Vec<String> {
            status_segments(&w.perception(), Clock::H24, true)
                .into_iter()
                .map(|s| s.text)
                .collect()
        };
        let words = ["One step", "Two steps", "Full tilt"];
        let shown = |w: &World| texts(w).into_iter().filter(|t| words.contains(&t.as_str()));
        assert_eq!(shown(&world).count(), 0);
        for (n, word) in words.into_iter().chain(["Full tilt"]).enumerate() {
            world.apply(&Action::Move(Dir::E));
            assert_eq!(shown(&world).collect::<Vec<_>>(), [word], "step {n}");
        }
        world.apply(&Action::Wait);
        assert_eq!(shown(&world).count(), 0, "standing still loses it");
    }

    #[test]
    fn the_status_bar_says_dazzled_while_strong_light_dazzles_light_blind_eyes() {
        let world_as = |race: &str| {
            let mut files = ascmearc_assets::files();
            files.edit_table("races", |text| {
                format!(
                    "{text}\n[[race]]\nid = \"blind\"\nname = \"Blind\"\ndescription = \"Blind.\"\n\
                     vision = \"normal\"\nage = [20, 30]\nfaith = \"mynster\"\n\
                     light_blind = {{ glare = 200, sight = 5, to_hit = -1 }}\n"
                )
            });
            // The raced rows (the wizard's; the bard's) name every race.
            files.edit_table("classes", |text| {
                text.replace("races = [\"human\"", "races = [\"human\", \"blind\"")
            });
            files.insert(
                "levels/glare.toml",
                "name = \"Glare\"\nambient = [255, 255, 255, 0]\nmap = '''\n#####\n#@..#\n#####\n'''\n\
                 [legend]\n\"@\" = { terrain = \"floor\", spawn = \"player\" }\n",
            );
            files.insert(
                "scenarios/glare.toml",
                "name = \"Glare\"\nstart_level = \"glare\"\n",
            );
            let content = Arc::new(Content::load(&files).expect("valid"));
            let spec = format!("{race},warrior").parse().expect("spec");
            World::with_character(content, "glare", None, Some(&spec)).expect("world")
        };
        let texts = |w: &World| -> Vec<String> {
            status_segments(&w.perception(), Clock::H24, true)
                .into_iter()
                .map(|s| s.text)
                .collect()
        };
        assert_eq!(
            texts(&world_as("blind"))[3],
            "Dazzled",
            "after the hit points and the mana (stamina, full, is not shown)"
        );
        assert!(!texts(&world_as("human")).contains(&"Dazzled".to_string()));
    }

    #[test]
    fn the_status_bar_shows_hunger_unless_not_hungry_and_keeps_it_later_than_the_burden() {
        let world_starting_at = |nutrition: i32| {
            let mut files = ascmearc_assets::files();
            let hunger = include_str!("../../../../assets/data/hunger.toml")
                .replace("start = 3600", &format!("start = {nutrition}"));
            files.insert("data/hunger.toml", &hunger);
            files.insert(
                "levels/hoard.toml",
                "name = \"Hoard\"\nmap = '''\n#####\n#@..#\n#####\n'''\n[legend]\n\
                 \"@\" = { terrain = \"floor\", spawn = \"player\", \
                 objects = [\"chain_mail\", \"chain_mail\"] }\n",
            );
            files.insert(
                "scenarios/hoard.toml",
                "name = \"Hoard\"\nstart_level = \"hoard\"\n",
            );
            let content = Arc::new(Content::load(&files).expect("valid"));
            World::new(content, "hoard", None).expect("world")
        };
        let texts = |w: &World| -> Vec<String> {
            status_segments(&w.perception(), Clock::H24, true)
                .into_iter()
                .map(|s| s.text)
                .collect()
        };
        assert!(
            !texts(&world_starting_at(3600))
                .iter()
                .any(|t| t.contains("ungry")),
            "not hungry: nothing"
        );
        for (nutrition, shown) in [
            (6000, "Bloated"),
            (5000, "Satiated"),
            (1000, "Hungry"),
            (500, "Weak"),
            (100, "Fainting"),
        ] {
            assert_eq!(
                texts(&world_starting_at(nutrition))[3],
                shown,
                "{nutrition}"
            );
        }
        let mut world = world_starting_at(1000);
        world.apply(&Action::PickUp(Positions::default()));
        let segments = status_segments(&world.perception(), Clock::H24, true);
        assert_eq!(
            texts(&world)[..5],
            ["Hoard", "HP 10/10", "MP 0/0", "Hungry", "Burdened"]
        );
        // Narrow: the time gives way first, then the burden, then the mana, the hit points, and
        // the level's name. From Hungry down, hunger never does.
        let line = "Hoard  HP 10/10  MP 0/0  Hungry  Burdened";
        assert_eq!(fit_segments(&segments, line.chars().count()), line);
        assert_eq!(
            fit_segments(&segments, line.chars().count() - 1),
            "Hoard  HP 10/10  MP 0/0  Hungry"
        );
        assert_eq!(fit_segments(&segments, 30), "Hoard  HP 10/10  Hungry");
        assert_eq!(fit_segments(&segments, 22), "Hoard  Hungry");
        assert_eq!(fit_segments(&segments, 10), "Hungry");
        // A well-fed word gives way as it did: before the mana, and the level's name goes last.
        let fed = world_starting_at(5000);
        let segments = status_segments(&fed.perception(), Clock::H24, true);
        assert_eq!(fit_segments(&segments, 25), "Hoard  HP 10/10  MP 0/0");
        assert_eq!(fit_segments(&segments, 10), "Hoard");
    }

    #[test]
    fn the_status_bar_colours_the_hunger_word_as_it_worsens() {
        assert_eq!(hunger_tint(Hunger::Hungry), Some(HUNGRY));
        assert_eq!(hunger_tint(Hunger::Weak), Some(WEAK));
        assert_eq!(hunger_tint(Hunger::Fainting), Some(FAINTING));
        assert_eq!(hunger_tint(Hunger::Starving), Some(STARVING));
        for fed in [Hunger::NotHungry, Hunger::Satiated, Hunger::Bloated] {
            assert_eq!(hunger_tint(fed), None);
        }
        // The whole segment, not a word within another.
        let line = "Weak Hollow  HP 1/1  Weakened  Weak";
        assert_eq!(segment_x(line, "Weak"), Some(31));
        assert_eq!(segment_x("Hoard  HP 1/1", "Weak"), None);
    }

    #[test]
    fn the_status_bar_shows_status_effects_after_the_hit_points_most_important_first() {
        let mut world = hoard();
        world.apply(&Action::Afflict("poisoned".into()));
        world.apply(&Action::Afflict("bleeding".into()));
        let segments = status_segments(&world.perception(), Clock::H24, true);
        let texts: Vec<&str> = segments.iter().map(|s| s.text.as_str()).collect();
        assert_eq!(
            texts[..5],
            ["Hoard", "HP 10/10", "MP 0/0", "Bleeding", "Poisoned"]
        );
        // They give way late, the least important first, but before the mana and hit points.
        let line = "Hoard  HP 10/10  MP 0/0  Bleeding  Poisoned";
        assert_eq!(fit_segments(&segments, line.chars().count()), line);
        let shorter = "Hoard  HP 10/10  MP 0/0  Bleeding";
        assert_eq!(fit_segments(&segments, line.chars().count() - 1), shorter);
        assert_eq!(fit_segments(&segments, 20), "Hoard  HP 10/10");
        assert!(fit_segments(&segments, 200).contains("Poisoned  "));
    }

    #[test]
    fn the_status_bar_shows_diseased_once_a_disease_shows_never_which() {
        let mut world = hoard();
        world.apply(&Action::Infect("the_shakes".into()));
        let texts = |w: &World| -> Vec<String> {
            status_segments(&w.perception(), Clock::H24, true)
                .into_iter()
                .map(|s| s.text)
                .collect()
        };
        assert!(
            !texts(&world).iter().any(|t| t.contains("isease")),
            "incubating"
        );
        // The shakes show within a day, and are known a day later: still just "Diseased".
        for _ in 0..2 {
            world.apply(&Action::Rest(ascmearc_simulation::Rest::For(
                ascmearc_simulation::time::Duration::hours(24),
            )));
            assert_eq!(
                texts(&world)[..4],
                ["Hoard", "HP 10/10", "MP 0/0", "Diseased"]
            );
        }
        assert!(!texts(&world).iter().any(|t| t.contains("shakes")));
    }

    #[test]
    fn the_status_bar_shows_the_mana_left_after_the_hit_points() {
        let mut files = ascmearc_assets::files();
        files.insert(
            "levels/cell.toml",
            "name = \"Cell\"\nmap = '''\n###\n#@#\n###\n'''\n[legend]\n\
             \"@\" = { terrain = \"floor\", spawn = \"player\" }\n",
        );
        files.insert(
            "scenarios/cell.toml",
            "name = \"Cell\"\nstart_level = \"cell\"\nmana = 12\n",
        );
        let content = Arc::new(Content::load(&files).expect("valid"));
        let mut world = World::new(content, "cell", None).expect("world");
        world.apply(&Action::Drain(7));
        let segments = status_segments(&world.perception(), Clock::H24, true);
        assert_eq!(segments[2].text, "MP 5/12");
    }

    #[test]
    fn the_status_bar_shows_each_resource_held_after_the_mana() {
        let mut world = hoard();
        world.apply(&Action::Resource("rage".into()));
        world.apply(&Action::Resource("inspiration".into()));
        world.apply(&Action::Wait);
        let texts: Vec<String> = status_segments(&world.perception(), Clock::H24, true)
            .into_iter()
            .map(|s| s.text)
            .collect();
        // Rage shows its value alone, inspiration its maximum too.
        assert_eq!(texts[2..5], ["MP 0/0", "Rage 11", "Inspiration 0/5"]);
        // Raging (the rage brings it) raises Toughness, and the maximum with it.
        let line = "Hoard  HP 10/12  MP 0/0  Rage 11  Inspiration 0/5";
        let segments = status_segments(&world.perception(), Clock::H24, true);
        assert_eq!(
            fit_segments(&segments, line.chars().count() - 1),
            "Hoard  HP 10/12  MP 0/0  Rage 11",
            "the last resource gives way first, before the mana"
        );
    }

    #[test]
    fn the_status_bar_shows_the_pool_everyone_holds_only_below_full() {
        let mut world = hoard();
        let stamina = |w: &World| -> Option<String> {
            (status_segments(&w.perception(), Clock::H24, true).into_iter())
                .map(|s| s.text)
                .find(|t| t.starts_with("Sta "))
        };
        assert_eq!(stamina(&world), None, "held, full: not shown");
        // Raging raises Toughness, and stamina's maximum with it: no longer full.
        world.apply(&Action::Resource("rage".into()));
        world.apply(&Action::Wait);
        let view = world.perception();
        let pool = (view.own_resources().into_iter())
            .find(|r| world.content().resource(r.resource).everyone)
            .expect("held");
        assert!(pool.value < pool.max);
        let shown = format!("Sta {}/{}", pool.value, pool.max);
        assert_eq!(stamina(&world), Some(shown));
    }

    #[test]
    fn the_status_bar_names_a_stance_that_is_not_neutral() {
        let mut world = hoard();
        let texts = |w: &World| -> Vec<String> {
            status_segments(&w.perception(), Clock::H24, true)
                .into_iter()
                .map(|s| s.text)
                .collect()
        };
        assert!(!texts(&world).iter().any(|t| t.contains("Neutral")));
        world.apply(&Action::SetStance(CombatStance::Defensive.to_string()));
        let segments = status_segments(&world.perception(), Clock::H24, true);
        let at = |t: &str| segments.iter().position(|s| s.text == t);
        assert_eq!(
            at("Defensive"),
            at("Lv 1").map(|i| i + 1),
            "right after the level"
        );
        world.apply(&Action::SetStance(CombatStance::Neutral.to_string()));
        assert!(!texts(&world).iter().any(|t| t == "Neutral"));
    }

    #[test]
    fn ui_text_has_readable_contrast() {
        use crate::settings::palette::contrast_ratio;
        for (name, fg) in [("TEXT", TEXT), ("TEXT_DIM", TEXT_DIM), ("ACCENT", ACCENT)] {
            for bg in [PANEL_BG, Rgb::BLACK] {
                let ratio = contrast_ratio(fg, bg);
                assert!(ratio >= 4.5, "{name} on {bg:?} is only {ratio:.2}:1");
            }
        }
    }

    /// A unique's name reads, and stands apart from every other rarity's colour, the
    /// curse's, and the selection's accent, in every palette.
    #[test]
    fn the_unique_colour_stands_apart_in_every_palette() {
        use crate::settings::palette::{Palette, Role, contrast_ratio};
        for bg in [PANEL_BG, Rgb::BLACK] {
            let ratio = contrast_ratio(UNIQUE, bg);
            assert!(ratio >= 4.5, "UNIQUE on {bg:?} is only {ratio:.2}:1");
        }
        let distance = |a: Rgb, b: Rgb| {
            let d = |x: u8, y: u8| (f32::from(x) - f32::from(y)).powi(2);
            (d(a.r, b.r) + d(a.g, b.g) + d(a.b, b.b)).sqrt()
        };
        for palette in Palette::ALL {
            let seen = |c: Rgb| palette.apply(c, Role::Fg);
            for (name, other) in [
                ("RARE", RARE),
                ("MAGIC", MAGIC),
                ("CURSED", CURSED),
                ("ACCENT", ACCENT),
            ] {
                let apart = distance(seen(UNIQUE), seen(other));
                assert!(
                    apart >= 70.0,
                    "{palette:?}: UNIQUE is {apart:.0} from {name}"
                );
            }
        }
    }

    #[test]
    fn status_segments_drop_by_priority_and_keep_order() {
        let segs = vec![
            Segment::new(0, "The Hub"),
            Segment::new(1, "Turn 12"),
            Segment::new(5, "7,15"),
            Segment::new(2, "Light 366"),
            Segment::new(6, "Seed 1"),
        ];
        let full = fit_segments(&segs, 200);
        assert_eq!(full, "The Hub  Turn 12  7,15  Light 366  Seed 1");
        let narrow = fit_segments(&segs, 30);
        assert_eq!(narrow, "The Hub  Turn 12  Light 366");
        assert_eq!(fit_segments(&segs, 4), "The ");
    }

    #[test]
    fn status_segments_shorten_before_they_drop_and_take_back_room() {
        let segs = vec![
            Segment::new(0, "Wilds"),
            Segment::new(1, "22:20"),
            Segment::new(2, "Moon ● Full moon").or_short("●"),
            Segment::new(3, "Turn 13"),
            Segment::new(4, "Seed 1"),
        ];
        let all = "Wilds  22:20  Moon ● Full moon  Turn 13  Seed 1";
        assert_eq!(fit_segments(&segs, 200), all);
        // Seed and turn give way, then the moon is cut to its glyph: room for the turn again.
        assert_eq!(fit_segments(&segs, 26), "Wilds  22:20  ●  Turn 13");
        assert_eq!(fit_segments(&segs, 20), "Wilds  22:20  ●");
        assert_eq!(fit_segments(&segs, 13), "Wilds  22:20");
        // The seed is short enough to fit where the turn does not, but never shows without it.
        assert_eq!(fit_segments(&segs, 23), "Wilds  22:20  ●");
    }

    #[test]
    fn the_developer_segments_show_only_with_the_dev_keys() {
        let content = crate::test_support::CONTENT.clone();
        let hub = World::new(content, "showcase", None).expect("starts");
        let texts = |dev| -> Vec<String> {
            (status_segments(&hub.perception(), Clock::H24, dev).iter())
                .map(|s| s.text.clone())
                .collect()
        };
        let pos = hub.player_pos();
        let dev_only = |t: &String| {
            t.starts_with("Seed ")
                || t.starts_with("Turn ")
                || t.starts_with("Light ")
                || t.ends_with(" vision")
                || *t == format!("{},{}", pos.x, pos.y)
        };
        assert_eq!(texts(true).iter().filter(|t| dev_only(t)).count(), 5);
        // A player is never told of the seed, and the turn, the position, the light, and
        // the vision profile are no part of the character's status.
        assert_eq!(texts(false).iter().find(|t| dev_only(t)), None);
    }

    #[test]
    fn the_twelve_hour_clock_is_longer_but_the_status_bar_still_fits() {
        let content = crate::test_support::CONTENT.clone();
        let world = World::new(content, "showcase", None).expect("starts");
        let segments = status_segments(&world.perception(), Clock::H12, true);
        let time = (segments.iter())
            .map(|s| &s.text)
            .find(|t| t.ends_with(" AM") || t.ends_with(" PM"))
            .expect("the time");
        for width in [0, 10, 20, 25, 40, 55, 80, 120] {
            let line = fit_segments(&segments, width);
            assert!(line.chars().count() <= width, "{width}: {line}");
        }
        let line = fit_segments(&segments, 120);
        assert!(line.contains(time.as_str()), "{line}");
        // Narrow: the time gives way first, as in 24-hour form.
        assert_eq!(fit_segments(&segments, 20), "The Hub  HP 15/15");
    }

    #[test]
    fn the_status_bar_shows_hit_points_and_keeps_them_late() {
        let content = crate::test_support::CONTENT.clone();
        let world = World::new(content, "showcase", None).expect("starts");
        let segments = status_segments(&world.perception(), Clock::H24, true);
        assert_eq!(segments[1].text, "HP 15/15", "right after the level");
        // Narrow: everything but the level gives way first, the time included.
        let line = fit_segments(&segments, 25);
        assert!(line.starts_with("The Hub  HP 15/15"), "{line}");
        assert!(!line.contains(':'), "{line}");
        assert_eq!(fit_segments(&segments, 20), "The Hub  HP 15/15");
    }

    #[test]
    fn prompts_name_the_keys_as_bound() {
        let mut b = Bindings::default();
        assert_eq!(
            rest_prompt(),
            "Rest: (h)our, until (d)awn, until (n)ightfall? (Esc to cancel)"
        );
        assert_eq!(controls_hint(&b), "? controls");
        b.0.retain(|(_, c)| *c != KeyCommand::Help);
        assert_eq!(controls_hint(&b), "Esc menu");
    }

    #[test]
    fn the_welcome_line_names_the_help_key_as_bound() {
        let content = crate::test_support::CONTENT.clone();
        let world = World::new(content, "showcase", None).expect("starts");
        let welcome = world.log().iter().next().expect("a welcome");
        let shown = |b: &Bindings| message_text(world.content(), welcome, b);
        let mut b = Bindings::default();
        // The text it always had, with the default keys.
        assert_eq!(shown(&b), "Welcome to Showcase. Press ? for controls.");
        let key = crate::input::KeyBinding::from_text("F1").unwrap();
        b.bind_primary(KeyCommand::Help, key).unwrap();
        assert_eq!(shown(&b), "Welcome to Showcase. Press F1 for controls.");
        b.0.retain(|(_, c)| *c != KeyCommand::Help);
        assert_eq!(shown(&b), "Welcome to Showcase. Press Esc for controls.");
    }

    /// The log is rendered in the language shown each time it is drawn, so switching it (the
    /// settings, `--lang`) switches what was already said: a test language, `xx`, with the
    /// line for nothing to open alone, the rest in English (the welcome too, whose place, a line
    /// of data, `xx` lacks).
    #[test]
    fn the_log_reads_in_the_language_chosen_and_switches_live() {
        let mut files = ascmearc_assets::files();
        let lang = "name = \"Testi\"\ncode = \"xx\"\nmorphology = \"en\"\nfallback = \"en\"\n";
        files.insert("lang/xx/lang.toml", lang);
        files.insert(
            "lang/xx/messages/doors.toml",
            "nothing_to_open = \"Ei avattavaa.\"\n",
        );
        let content = Arc::new(Content::load(&files).expect("content with xx"));
        let mut world = World::new(content, "showcase", None).expect("starts");
        world.apply(&ascmearc_simulation::Action::Open(
            ascmearc_simulation::Dir::N,
        ));
        let b = Bindings::default();
        let shown = |world: &World| -> Vec<String> {
            (world.log().iter())
                .map(|entry| message_text(world.content(), entry, &b))
                .collect()
        };
        let english = shown(&world);
        assert_eq!(english[0], "Welcome to Showcase. Press ? for controls.");
        let door = (english
            .iter()
            .position(|l| l == "There is nothing to open there."))
        .expect("the door line");
        text::use_language("xx");
        let switched = shown(&world);
        text::use_language("en");
        assert_eq!(switched[door], "Ei avattavaa.");
        // What `xx` lacks reads as it did.
        for (i, (s, e)) in switched.iter().zip(&english).enumerate() {
            if i != door {
                assert_eq!(s, e);
            }
        }
        assert_eq!(switched.len(), english.len());
        assert_eq!(shown(&world), english);
    }

    #[test]
    fn camera_centers_small_levels_and_clamps_large_ones() {
        assert_eq!(camera_origin(100, 80, 10), -10);
        assert_eq!(camera_origin(50, 400, 10), 0);
        assert_eq!(camera_origin(50, 400, 200), 175);
        assert_eq!(camera_origin(50, 400, 399), 350);
    }

    #[test]
    fn remembered_colors_are_darker() {
        let c = Rgb::new(200, 100, 50);
        let r = remembered(c);
        assert!(r.r < c.r && r.g < c.g);
    }

    #[test]
    fn map_area_lies_between_messages_and_status() {
        assert_eq!(
            map_area(80, 24),
            Some(Rect2 {
                x: 0,
                y: MESSAGE_ROWS,
                w: 80,
                h: 24 - MESSAGE_ROWS - STATUS_ROWS
            })
        );
        assert_eq!(map_area(80, MESSAGE_ROWS + STATUS_ROWS), None);
    }

    /// The ground far below an air cell is drawn by the map's one composer, its snow with it:
    /// the showcase's tower in midwinter, looked down from its top.
    #[test]
    fn the_ground_far_below_shows_its_snow() {
        let mut files = ascmearc_assets::files();
        files.insert(
            "campaigns/showcase/scenarios/tower.toml",
            "name = \"T\"\nstart_level = \"clearing\"\nstart_date = [1444, 1, 15]\nstart_time = \"10:00\"\n",
        );
        let content = Arc::new(Content::load(&files).expect("content"));
        let mut world = World::new(content, "tower", None).expect("a run");
        world.apply(&Action::Ascend);
        let view = world.perception();
        let (w, h) = (view.width(), view.height());
        let mut grid = MapGrid::default();
        grid.console.resize(w as u32, h as u32);
        let anims = AnimTable::new(
            (view.content(), &LOOKS.anims),
            |_| 0,
            true,
            Default::default(),
        );
        draw_map(&mut grid, (&view, &LOOKS), &anims, &key(w, h), true, false);
        let depths: Vec<u8> = (0..w * h)
            .filter(|&i| match view.below(Pos::new(i % w, i / w)) {
                Some(BelowView::Visible(cell)) => view.content().terrain(cell.terrain).snow > 0,
                _ => false,
            })
            .map(|i| grid.console.ground()[i as usize][0])
            .collect();
        assert!(view.snow_pack().is_some_and(|mm| mm > 0), "midwinter snow");
        assert!(!depths.is_empty(), "snowy ground seen far below");
        assert!(depths.iter().all(|&d| d > 0), "{depths:?}");
    }

    /// The quarters of each cell of a lit row of `cells` (`legend` past the player's "@", which
    /// stands on grass) that touch another ground it blends with, as [`draw_map`] tells the shader.
    fn quarters(cells: &str, legend: &str, earth: &str) -> Vec<u8> {
        let w = cells.len();
        let edge = "#".repeat(w);
        let mut files = ascmearc_assets::files();
        files.insert(
            "levels/row.toml",
            &format!(
                "name = \"Row\"\nambient = [255, 255, 255, 0]\nmap = '''\n{edge}\n{cells}\n{edge}\n'''\n\
                 [legend]\n\"@\" = {{ terrain = \"grass\", spawn = \"player\" }}\n{legend}"
            ),
        );
        files.insert("data/terrain/690-dirt_road.toml", earth);
        files.insert(
            "scenarios/row.toml",
            "name = \"R\"\nstart_level = \"row\"\n",
        );
        let content = Content::load(&files).expect("test content loads");
        let world = World::new(Arc::new(content), "row", None).expect("scenario starts");
        let view = world.perception();
        let anims = AnimTable::new(
            (view.content(), &LOOKS.anims),
            |_| 0,
            true,
            Default::default(),
        );
        let mut grid = MapGrid::default();
        grid.console.resize(w as u32, 3);
        draw_map(
            &mut grid,
            (&view, &LOOKS),
            &anims,
            &key(w as i32, 3),
            true,
            false,
        );
        (grid.console.ground()[w..2 * w].iter())
            .map(|g| g[5])
            .collect()
    }

    /// The shader varies a ground that blends by the background's profile, so every terrain that
    /// shows one is sent one, a feature whose ground the player does not know too.
    #[test]
    fn a_ground_that_blends_has_a_profile() {
        let world = pool_world();
        let view = world.perception();
        let content = view.content();
        let mut blending = 0;
        for def in content.terrain_defs() {
            let terrain = content.terrain_id(&def.id).expect("its own id");
            if ground_noise::blending(content, terrain).is_none() {
                continue;
            }
            let facts = Facts {
                terrain,
                remembered: true,
                over: None,
                top: None,
                own: None,
                ground: None,
                wall: None,
                snow: 0,
                trodden: 0,
                damp: 0,
                char: None,
                stain: None,
                zone: None,
            };
            let (_, ground) = compose(&view, Pos::new(2, 1), &facts);
            assert!(ground[3] > 0, "{}", def.id);
            blending += 1;
        }
        assert!(blending > 0);
    }

    const EARTH: &str = include_str!("../../../../assets/data/terrain/690-dirt_road.toml");

    /// Earth runs into grass; not into or out of a doorway, though the door stands on earth, nor
    /// out from under a roof.
    #[test]
    fn no_ground_blends_through_a_door_or_out_from_under_a_roof() {
        let earth = "\",\" = { terrain = \"dirt_road\" }\n";
        assert_eq!(quarters("#@,#", earth, EARTH), [0, 0b1010, 0b0101, 0]);
        let door = "\",\" = { terrain = \"door_open\", ground = \"dirt_road\" }\n";
        assert_eq!(quarters("#@,#", door, EARTH), [0; 4]);
        let roofed = format!("{EARTH}\nroofed = true\n");
        assert_eq!(quarters("#@,#", earth, &roofed), [0; 4]);
    }

    /// A lone cell of water is a well, its sides straight; a pool's shore is ragged.
    #[test]
    fn a_well_keeps_its_sides_and_a_pool_has_a_shore() {
        let water = "\"~\" = { terrain = \"water\" }\n";
        assert_eq!(quarters("#@~#", water, EARTH), [0; 4]);
        assert_eq!(quarters("#@~~#", water, EARTH), [0, 0b1010, 0b0101, 0, 0]);
    }

    /// Water and an altar on both sides of a door; the player looks, then closes the door.
    fn pool_world() -> World {
        let mut files = ascmearc_assets::files();
        files.insert(
            "levels/pool.toml",
            "name = \"Pool\"\nambient = [255, 255, 255, 0]\nmap = '''\n#######\n#~@+~_#\n#######\n'''\n\
             [legend]\n\"@\" = { terrain = \"floor\", spawn = \"player\" }\n",
        );
        files.insert(
            "scenarios/pool.toml",
            "name = \"P\"\nstart_level = \"pool\"\n",
        );
        let content = Content::load(&files).expect("test content loads");
        let mut world = World::new(Arc::new(content), "pool", None).expect("scenario starts");
        world.apply(&Action::Open(Dir::E));
        world.apply(&Action::Close(Dir::E));
        world
    }

    /// The snow beside a stained cell runs in over it only where a fire can have melted snow.
    #[test]
    fn a_stain_under_a_roof_lets_no_snow_in() {
        let mut files = ascmearc_assets::files();
        files.insert(
            "levels/eaves.toml",
            "name = \"Eaves\"\nambient = [255, 255, 255, 0]\nmap = '''\n#####\n#.@,#\n#####\n'''\n\
             [legend]\n\"@\" = { terrain = \"flagged_floor\", spawn = \"player\" }\n\
             \".\" = { terrain = \"flagged_floor\" }\n\",\" = { terrain = \"grass\" }\n",
        );
        files.insert(
            "scenarios/eaves.toml",
            "name = \"E\"\nstart_level = \"eaves\"\n",
        );
        let content = Content::load(&files).expect("test content loads");
        let mut world = World::new(Arc::new(content), "eaves", None).expect("scenario starts");
        let [roofed, open] = [1, 3].map(|x| Pos::new(x, 1));
        for p in [roofed, open] {
            world.apply(&Action::Blood(p));
        }
        let view = world.perception();
        let anims = AnimTable::new(
            (view.content(), &LOOKS.anims),
            |_| 0,
            true,
            Default::default(),
        );
        let mut grid = MapGrid::default();
        grid.console.resize(5, 3);
        draw_map(&mut grid, (&view, &LOOKS), &anims, &key(5, 3), true, false);
        let ground = |p: Pos| grid.console.ground()[(p.y * 5 + p.x) as usize];
        assert!([roofed, open].iter().all(|&p| ground(p)[11] > 0), "stained");
        assert_eq!((ground(roofed)[1], ground(open)[1] > 0), (0, true));
    }

    #[test]
    fn map_animates_only_visible_terrain_and_hands_pulses_to_free_glyphs() {
        let mut world = pool_world();
        let view = world.perception();
        let content = view.content();
        let anims = AnimTable::new((content, &LOOKS.anims), |_| 0, true, Default::default());
        let mut grid = MapGrid::default();
        grid.console.resize(7, 3);
        let key = key(7, 3);
        draw_map(&mut grid, (&view, &LOOKS), &anims, &key, true, false);

        let at = |x: i32, y: i32| (y * 7 + x) as usize;
        let cell = |x, y| grid.console.get(x, y);
        // Visible water animates; remembered water behind the closed door does not.
        assert!(grid.console.anims()[at(1, 1)].entry > 0);
        assert_eq!(cell(4, 1).map(|c| c.ch), Some('~'));
        assert_eq!(grid.console.anims()[at(4, 1)], CellAnim::STILL);
        // The remembered altar is a still glyph in the grid, not a pulse.
        assert_eq!(cell(5, 1).map(|c| c.ch), Some('_'));
        assert!(grid.free_terrain.is_empty());

        // With the door open the altar is visible: it pulses on the free-glyph layer.
        let altar = content.terrain_id("altar").expect("altar exists");
        world.apply(&Action::Open(Dir::E));
        let view = world.perception();
        draw_map(&mut grid, (&view, &LOOKS), &anims, &key, true, false);
        assert_eq!(grid.free_terrain, vec![(Pos::new(5, 1), altar)]);
        grid.hide(Vec::new());
        assert_eq!(grid.console.get(5, 1).map(|c| c.ch), Some(' '));
    }

    /// Under a creature every glyph is hidden; under a slide, a dying glyph, or the aiming path only
    /// bare terrain's, a pile held back being none: stairs, a chest, and an object show. Once
    /// nothing is over a cell, its glyph is back without a new draw.
    #[test]
    fn only_bare_terrain_gives_way_but_under_a_creature() {
        let mut files = ascmearc_assets::files();
        files.insert(
            "levels/over.toml",
            "name = \"Over\"\nambient = [255, 255, 255, 0]\nmap = '''\n########\n#..@.>c#\n########\n'''\n\
             [legend]\n\"@\" = { terrain = \"stairs_down\", to = \"over\", spawn = \"player\" }\n\
             \".\" = { terrain = \"floor\" }\n\
             \">\" = { terrain = \"stairs_down\", to = \"over\" }\n\
             \"c\" = { terrain = \"chest\", chest = \"coffer\" }\n\
             [[pile]]\nat = [1, 1]\nobjects = [\"dagger\"]\n",
        );
        files.insert(
            "scenarios/over.toml",
            "name = \"O\"\nstart_level = \"over\"\n",
        );
        let content = Content::load(&files).expect("test content loads");
        let world = World::new(Arc::new(content), "over", None).expect("scenario starts");
        let view = world.perception();
        let content = view.content();
        let anims = AnimTable::new((content, &LOOKS.anims), |_| 0, true, Default::default());
        let dagger = content.object_id("dagger").unwrap();
        let [pile, bare, player, _, stairs, chest] = [1, 2, 3, 4, 5, 6].map(|x| Pos::new(x, 1));
        assert!(view.chest_at(chest).is_some());
        let mut grid = MapGrid::default();
        grid.console.resize(8, 3);
        draw_map(&mut grid, (&view, &LOOKS), &anims, &key(8, 3), true, false);
        let drawn = grid.console.cells().to_vec();
        let over = [pile, bare, stairs, chest];
        for (things, over, want) in [
            (vec![], &over[..], vec![bare, player]),
            (vec![(pile, dagger)], &over[..], vec![pile, bare, player]),
            (vec![], &[][..], vec![player]),
        ] {
            grid.held.things = things;
            let standing = view.actors().iter().map(|a| a.pos);
            grid.hide(gives_way(&view, &grid.held, over.iter().copied(), standing));
            let blank = (1..7).map(|x| Pos::new(x, 1));
            let blank: Vec<Pos> = (blank.zip(&drawn[9..]))
                .filter(|(p, cell)| grid.console.get(p.x, p.y) != **cell)
                .map(|(p, _)| p)
                .collect();
            assert_eq!(blank, want);
        }
    }

    /// With corner shadows on, the map's solid cells go to the shader with a margin of
    /// cells round the grid: the walls seen, and the wall not seen behind them that lies within
    /// two cells of the floor seen (`near_solid`); the floor, what lies on it, and a boulder
    /// standing on it are open, and a wall further off is not sent. Off, nothing is sent.
    #[test]
    fn corner_shadows_send_the_solid_cells_the_player_perceives() {
        let mut files = ascmearc_assets::files();
        files.insert(
            "levels/room.toml",
            "name = \"Room\"\nambient = [255, 255, 255, 0]\nmap = '''\n#######\n#######\n#######\n#....o#\n#..@..#\n#######\n'''\n\
             [legend]\n\"@\" = { terrain = \"floor\", spawn = \"player\" }\n\
             \".\" = { terrain = \"floor\" }\n\"o\" = \"boulder\"\n\
             [[pile]]\nat = [1, 3]\nobjects = [\"dagger\"]\n",
        );
        files.insert(
            "scenarios/room.toml",
            "name = \"R\"\nstart_level = \"room\"\n",
        );
        let content = Content::load(&files).expect("test content loads");
        let world = World::new(Arc::new(content), "room", None).expect("scenario starts");
        let view = world.perception();
        let anims = AnimTable::new(
            (view.content(), &LOOKS.anims),
            |_| 0,
            true,
            Default::default(),
        );
        let key = key(7, 6);
        let sent = |shadows: bool| {
            let mut grid = MapGrid::default();
            grid.console.resize(7, 6);
            draw_map(&mut grid, (&view, &LOOKS), &anims, &key, true, shadows);
            grid.solid
        };
        assert_eq!(sent(false), None);
        let solid = sent(true).expect("the solid cells");
        let margin = solid.before[0];
        assert_eq!(solid.size, [7 + 2 * margin, 6 + 2 * margin]);
        let at = |x: u32, y: u32| solid.cells[((y + margin) * solid.size[0] + x + margin) as usize];
        assert_eq!(at(3, 2), 1, "a wall seen");
        assert_eq!(
            at(3, 1),
            1,
            "a wall not seen, two cells from the floor seen"
        );
        assert_eq!(at(3, 0), 0, "a wall three cells off");
        assert_eq!((at(3, 4), at(1, 3)), (0, 0), "the floor, a dagger on it");
        // An object standing in the open shows its ground, shaded as the floor about it.
        assert_eq!(at(5, 3), 0, "a boulder");
    }

    /// With corner shadows on, what stands on the floor in sight goes to the shader's drop
    /// shadows, and a fixture that blocks the way to the sky's too (by its height):
    /// an item and the fixture as the things standing, a fixture lying flat (a rune, an open
    /// door) and the bare floor not; a plant's shadow joining its neighbours', but for a bush a
    /// creature stands in, whose glyph is the creature's; each creature noticed in the creatures'
    /// bytes where its glyph is drawn (still: its cell's middle). Off, none.
    #[test]
    fn drop_shadows_send_what_stands_on_the_floor_in_sight() {
        let mut files = ascmearc_assets::files();
        files.insert(
            "levels/room.toml",
            "name = \"Room\"\nambient = [255, 255, 255, 0]\nmap = '''\n##########\n#@.Ru'kbf#\n##########\n'''\n\
             [legend]\n\"@\" = { terrain = \"floor\", spawn = \"player\" }\n\
             \".\" = { terrain = \"floor\" }\n\
             \"R\" = { terrain = \"statue\" }\n\
             \"u\" = { terrain = \"uv_rune\" }\n\
             \"'\" = { terrain = \"door_open\" }\n\
             \"k\" = { terrain = \"bush\", creature = \"kobold\" }\n\
             \"b\" = { terrain = \"bush\" }\n\
             \"f\" = { terrain = \"fence\" }\n\
             [[pile]]\nat = [2, 1]\nobjects = [\"dagger\"]\n",
        );
        files.insert(
            "scenarios/room.toml",
            "name = \"R\"\nstart_level = \"room\"\n",
        );
        let content = Content::load(&files).expect("test content loads");
        let mut world = World::new(Arc::new(content), "room", None).expect("scenario starts");
        let view = world.perception();
        let anims = AnimTable::new(
            (view.content(), &LOOKS.anims),
            |_| 0,
            true,
            Default::default(),
        );
        let key = key(10, 3);
        let sent = |view: &PerceptionView<'_>, shadows: bool| {
            let mut grid = MapGrid::default();
            grid.console.resize(10, 3);
            draw_map(&mut grid, (view, &LOOKS), &anims, &key, true, shadows);
            let atlas = GlyphAtlas::default();
            place_creature_shadows(&mut grid, view, &Motion::default(), 0.0, &atlas);
            grid.solid
        };
        assert_eq!(sent(&view, false), None, "off");
        let solid = sent(&view, true).expect("the cells");
        let margin = solid.before[0];
        let at = |v: &[u8], x: u32| v[((1 + margin) * solid.size[0] + x + margin) as usize];
        // The player, the dagger, the statue, the rune, the open door, the kobold in a bush, a
        // bush, a fence (a run's join, not a plant's).
        let casts: Vec<u8> = (1..9).map(|x| at(&solid.casts, x)).collect();
        let (drop, join) = (crate::frontend::CAST_DROP, crate::frontend::CAST_JOIN);
        let bush = (view.content().terrain_id("bush")).map(|t| view.content().terrain(t).height);
        let bush = bush.expect("a bush");
        assert_eq!(
            casts,
            [
                0,
                drop,
                4 | drop,
                0,
                0,
                bush | drop,
                bush | drop | join,
                4 | drop | (2 * join)
            ],
            "the things standing"
        );
        let creatures: Vec<u8> = (1..9).map(|x| at(&solid.creatures, x)).collect();
        let still = crate::frontend::creature_byte([0.0; 2]);
        assert_eq!(creatures, [still, 0, 0, 0, 0, still, 0, 0], "the creatures");
        // Off the grid what stands there casts as on it, its glyph given with it.
        let mut grid = MapGrid::default();
        grid.console.resize(7, 3);
        draw_map(&mut grid, (&view, &LOOKS), &anims, &key, true, true);
        let narrow = grid.solid.as_ref().expect("the cells");
        let row = |s: &crate::frontend::Solid| {
            let from = ((1 + s.before[1]) * s.size[0] + s.before[0]) as usize;
            s.casts[from..from + 9].to_vec()
        };
        assert_eq!(row(narrow), row(&solid));
        let glyph = |id, x| {
            let p = Pos::new(x, 1);
            let t = view.content().terrain_id(id).expect("a terrain");
            (p, view.content().terrain(t).glyph_at(p))
        };
        assert_eq!(grid.off_grid, [glyph("bush", 7), glyph("fence", 8)]);
        // One in smoke, seen from outside, drops none: the ground there is not seen.
        world.apply(&"zone:smoke@6,1,0".parse().expect("parses"));
        let view = world.perception();
        assert!(view.smoke_face(Pos::new(6, 1)) && !view.unseen_casters().is_empty());
        let solid = sent(&view, true).expect("the cells");
        assert_eq!(at(&solid.creatures, 6), 0, "the kobold in the smoke");
    }

    /// Off the grid a caster out of sight gives its own glyph, as on it, whatever the player knows
    /// of the cell.
    #[test]
    fn a_caster_out_of_sight_and_off_the_grid_gives_its_glyph() {
        let content = crate::test_support::CONTENT.clone();
        let mut world = World::new(content, "forest", None).expect("scenario starts");
        for action in ["skip:4h", "weather:clear"] {
            world.apply(&action.parse().expect("parses"));
        }
        let view = world.perception();
        let table = (view.content(), &LOOKS.anims);
        let anims = AnimTable::new(table, |_| 0, true, Default::default());
        let mut grid = MapGrid::default();
        grid.console.resize(3, 3);
        grid.level_origin = IVec2::new(view.viewer().x - 1, view.viewer().y - 1);
        draw_map(&mut grid, (&view, &LOOKS), &anims, &key(3, 3), true, true);
        let solid = grid.solid.as_ref().expect("the cells");
        let corner = grid.level_origin - UVec2::from(solid.before).as_ivec2();
        let end = corner + UVec2::from(solid.size).as_ivec2();
        let given = (view.hidden_casters().into_iter()).filter(|c| {
            let at = IVec2::new(c.pos.x, c.pos.y);
            at.cmpge(corner).all() && at.cmplt(end).all()
        });
        let given: Vec<_> = given.map(|c| (c.pos, c.glyph)).collect();
        assert!(!given.is_empty(), "casters out of sight");
        assert!(given.iter().all(|c| grid.off_grid.contains(c)));
    }

    /// With the light's effects on, the air on the cells in sight goes to the shader's fog with
    /// the solid cells (sent for it even with corner shadows off, which then stay off): a brazier's
    /// smoke's density as a byte on its cell, a wall none. With the effects off nothing is sent; with clear
    /// air everywhere no air and no fog. With the heat haze alone, the solid cells go for the
    /// heat of a brazier in sight, and not at all with no hot cell.
    #[test]
    fn the_fog_sends_the_air_on_the_cells_in_sight() {
        let sent = |row: &str, light_fx: bool, haze: bool| {
            let mut files = ascmearc_assets::files();
            let level = format!(
                "name = \"Room\"\nambient = [255, 255, 255, 0]\nmap = '''\n#######\n#{row}@..#\n#######\n'''\n\
                 [legend]\n\"@\" = {{ terrain = \"floor\", spawn = \"player\" }}\n\
                 \".\" = {{ terrain = \"floor\" }}\n\
                 \"b\" = {{ terrain = \"brazier\" }}\n"
            );
            files.insert("levels/room.toml", level.leak());
            files.insert(
                "scenarios/room.toml",
                "name = \"R\"\nstart_level = \"room\"\n",
            );
            let content = Content::load(&files).expect("test content loads");
            let world = World::new(Arc::new(content), "room", None).expect("scenario starts");
            let view = world.perception();
            let anims = AnimTable::new(
                (view.content(), &LOOKS.anims),
                |_| 0,
                true,
                Default::default(),
            );
            let key = MapKey {
                light_fx,
                haze,
                ..key(7, 3)
            };
            let mut grid = MapGrid::default();
            grid.console.resize(7, 3);
            draw_map(&mut grid, (&view, &LOOKS), &anims, &key, true, false);
            let brazier = view.content().terrain_id("brazier").unwrap();
            let def = view.content().terrain(brazier);
            let air = LOOKS.air_glow.terrain(brazier);
            let air = air.expect("a brazier's smoke holds air");
            let word = air_word(
                air.density,
                air.reach,
                def.walkable || def.transparent,
                true,
            );
            (grid, (word, effects::byte(def.haze)))
        };
        assert_eq!(sent("bb", false, false).0.solid, None, "the effects off");
        let (grid, (brazier, _)) = sent("bb", true, false);
        assert!(!grid.shadows, "corner shadows stay off");
        assert_ne!(grid.air, Default::default(), "the fog is on");
        let solid = grid.solid.expect("the cells, for the air");
        let margin = solid.before[0];
        let at = |x: u32, y: u32| ((y + margin) * solid.size[0] + x + margin) as usize;
        assert_eq!(solid.cells[at(0, 1)], 1, "a wall, which stops the air");
        assert_eq!(
            solid.air_spread[at(0, 1)],
            air_word(0.0, 0, false, true),
            "a wall: shut"
        );
        assert_eq!(solid.air_spread[at(1, 1)], brazier);
        assert!(solid.heat.is_empty(), "the heat haze off");
        let (clear, _) = sent("..", true, false);
        assert!(clear.solid.expect("the cells").air_spread.is_empty());
        assert_eq!(clear.air, Default::default(), "clear air: no fog");
        let (grid, (_, heat)) = sent("bb", false, true);
        let solid = grid.solid.expect("the cells, for the heat");
        assert!(heat > 0 && solid.heat[at(1, 1)] == heat);
        assert_eq!(
            (solid.heat[at(0, 1)], solid.cells[at(0, 1)]),
            (0, 1),
            "a wall"
        );
        assert_eq!(sent("..", false, true).0.solid, None, "no hot cell");
    }

    /// Known stairs under a dagger keep their glyph in the dagger's colour, in view and
    /// remembered (dimmed); bare stairs keep their own colour.
    #[test]
    fn stairs_keep_their_glyph_over_a_pile() {
        let mut files = ascmearc_assets::files();
        files.insert(
            "levels/stairs.toml",
            "name = \"Stairs\"\nambient = [255, 255, 255, 0]\nmap = '''\n#########\n#>>@+>>.#\n#########\n'''\n\
             [legend]\n\"@\" = { terrain = \"floor\", spawn = \"player\" }\n\
             \".\" = { terrain = \"floor\" }\n\
             \">\" = { terrain = \"stairs_down\", to = \"stairs\" }\n\
             \"+\" = { terrain = \"door_closed\" }\n\
             [[pile]]\nat = [1, 1]\nobjects = [\"dagger\"]\n\
             [[pile]]\nat = [5, 1]\nobjects = [\"dagger\"]\n",
        );
        files.insert(
            "scenarios/stairs.toml",
            "name = \"S\"\nstart_level = \"stairs\"\n",
        );
        let content = Content::load(&files).expect("test content loads");
        let mut world = World::new(Arc::new(content), "stairs", None).expect("scenario starts");
        world.apply(&Action::Open(Dir::E));
        world.apply(&Action::Close(Dir::E));
        let anims = AnimTable::new(
            (world.perception().content(), &LOOKS.anims),
            |_| 0,
            true,
            Default::default(),
        );
        let key = key(9, 3);
        let mut grid = MapGrid::default();
        grid.console.resize(9, 3);
        let view = world.perception();
        draw_map(&mut grid, (&view, &LOOKS), &anims, &key, true, false);
        let content = view.content();
        let stairs = content.terrain(content.terrain_id("stairs_down").unwrap());
        let dagger = content.object(content.object_id("dagger").unwrap());
        let at = |x: usize| grid.console.cells()[9 + x].unwrap();
        // Cells 1 and 2 are in view (a pile, then bare); 5 and 6 are remembered behind the door.
        assert!(view.is_visible(Pos::new(1, 1)) && !view.is_visible(Pos::new(5, 1)));
        for (x, fg) in [
            (1, dagger.fg),
            (2, stairs.fg),
            (5, remembered(dagger.fg)),
            (6, remembered(stairs.fg)),
        ] {
            assert_eq!(at(x).ch, stairs.glyph, "glyph at {x}");
            assert_eq!(at(x).fg, fg, "colour at {x}");
        }
        // Look mode names the stairs and the pile.
        let text = look::describe(&view, Pos::new(1, 1), true);
        assert!(
            text.contains("dagger") && text.contains("staircase"),
            "{text}"
        );
        let text = look::describe(&view, Pos::new(5, 1), true);
        assert!(
            text.contains("dagger") && text.contains("staircase"),
            "{text}"
        );
    }
}
