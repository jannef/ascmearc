//! Dynamic light against basic light (`light_sources.rs`): the same light at every open cell's
//! centre, and never any on a cell the game calls dark.

use super::{shadowed, share_byte};
use crate::render::lighting::BLOCKS;
use crate::render::lighting::{
    LightInputs, SpellLight, SpellLights, TransientLight, Transients, VisualLight,
};
use crate::render::shadows::Shadows;
use ascmearc_core::action::parse_actions;
use ascmearc_core::{Pos, World};
use glam::{IVec2, UVec2, Vec2, Vec3};
use std::sync::Arc;

fn showcase(actions: &str) -> World {
    let content = Arc::new(ascmearc_assets::content().expect("builtin content"));
    let mut world = World::new(content, "showcase", None).expect("world");
    for action in parse_actions(actions).expect("actions parse") {
        world.apply(&action);
    }
    world
}

/// The start room, and the hall of lights from its doorway (`tests/golden/manifest/showcase.toml`).
const PLACES: [&str; 2] = ["wait", "move:N*3 open:N move:N*2 move:E*6 open:N move:N*2"];

/// `world`'s whole level composited in basic and in dynamic light, with creature shadows and
/// `inputs`, steady (no flicker: its intensity is a gain after shading in basic light, folded
/// into the light in dynamic light).
fn both(world: &World, inputs: LightInputs<'_>) -> [VisualLight; 2] {
    let view = world.perception();
    let shadows = Shadows::compute(&view);
    let size = UVec2::new(view.width() as u32, view.height() as u32);
    [false, true].map(|dynamic| {
        let mut light = VisualLight::default();
        light.composite_with(&view, &shadows, inputs, IVec2::ZERO, size, None, dynamic);
        light
    })
}

fn idle() -> (Transients, SpellLights) {
    (Transients::default(), SpellLights::default())
}

fn inputs<'a>(transients: &'a Transients, spells: &'a SpellLights) -> LightInputs<'a> {
    LightInputs {
        transients,
        spells,
        eyes: 1.0,
        ease: None,
        clouds: None,
    }
}

fn center(p: Pos) -> Vec2 {
    Vec2::new(p.x as f32 + 0.5, p.y as f32 + 0.5)
}

/// Every cell's light at its centre in both modes: the same cells lit, and the same light within
/// the share's rounding (half a step of 1/128 of the sources' light, a byte a channel), but where
/// a light the game lets reach the cell has its way to the centre crossing a wall (the 2D
/// shadows are sharper than the game's light): there no more than basic light. Gives the cells
/// lit, and those of them in such a shadow.
fn assert_agree(world: &World, inputs: LightInputs<'_>) -> (usize, usize) {
    let [basic, dynamic] = both(world, inputs);
    let view = world.perception();
    let sources = dynamic.sources().expect("dynamic light");
    let size = UVec2::new(view.width() as u32, view.height() as u32);
    let blocks = |c: IVec2| dynamic.flags_of(c) & BLOCKS != 0;
    let (mut lit, mut shaded) = (0, 0);
    for y in 0..view.height() {
        for x in 0..view.width() {
            let p = Pos::new(x, y);
            let (a, b) = (basic.sample(center(p)), dynamic.sample(center(p)));
            assert_eq!(a.is_some(), b.is_some(), "{p}");
            assert_eq!(a.is_some(), view.light(p).is_some(), "{p}: the game's");
            let (Some(a), Some(b)) = (a, b) else {
                continue;
            };
            let tolerance = 1e-3 + a.rgb.max_element() * (0.5 / 128.0);
            let i = (p.y as u32 * size.x + p.x as u32) as usize;
            let in_shadow = (sources.lights.iter().enumerate()).any(|(bit, light)| {
                sources.reach[i] & (1 << bit) != 0
                    && shadowed(Vec2::from(light.at), center(p), blocks)
            });
            if in_shadow {
                assert!(
                    b.rgb.cmple(a.rgb + tolerance).all(),
                    "{p}: {} > {}",
                    b.rgb,
                    a.rgb
                );
                shaded += 1;
            } else {
                assert!(
                    (a.rgb - b.rgb).abs().max_element() <= tolerance,
                    "{p}: {} basic, {} dynamic",
                    a.rgb,
                    b.rgb
                );
            }
            assert_eq!(a.saturation, b.saturation, "{p}");
            lit += 1;
        }
    }
    (lit, shaded)
}

#[test]
fn dynamic_light_is_basic_light_at_every_cell_centre() {
    let (transients, spells) = idle();
    for actions in PLACES {
        let world = showcase(actions);
        let (lit, shaded) = assert_agree(&world, inputs(&transients, &spells));
        assert!(
            lit > 100 && shaded * 4 < lit,
            "{actions}: {shaded} of {lit} in a 2D shadow"
        );
        let [_, dynamic] = both(&world, inputs(&transients, &spells));
        let sources = dynamic.sources().expect("dynamic light has sources");
        assert!(
            !sources.lights.is_empty(),
            "{actions}: point lights drawn per pixel"
        );
    }
}

#[test]
fn moving_lights_and_spells_agree_too() {
    // A flaming missile between cells and a spell's light, which darkens the rest of the view.
    let world = showcase("wait");
    let torch = world.content().light_id("torch").expect("a torch preset");
    let transients = Transients {
        lights: vec![TransientLight {
            at: Vec2::new(9.3, 14.7),
            preset: torch,
            key: 7,
        }],
        held: Vec::new(),
    };
    let spells = SpellLights {
        lights: vec![SpellLight {
            at: Vec2::new(11.5, 13.5),
            rgb: Vec3::new(4.0, 2.0, 0.5),
            radius: 4,
        }],
        dim: 0.6,
        open: Vec::new(),
        flash: Vec::new(),
    };
    assert!(assert_agree(&world, inputs(&transients, &spells)).0 > 100);
}

/// Each cell's field light, the two bytes [`VisualLight::take_texels`] packs.
fn fields(light: &mut VisualLight) -> Vec<[u8; 2]> {
    let texels = light.take_texels(true).expect("asked again");
    (texels.grid().flags.chunks(4))
        .map(|f| [f[2], f[3]])
        .collect()
}

#[test]
fn the_field_light_is_the_steady_light_in_both_modes() {
    // A field tests the same light in basic and in dynamic light, and neither a missile's light
    // nor a spell's (nor its darkening) moves it.
    for actions in PLACES {
        let world = showcase(actions);
        let (transients, spells) = idle();
        let [mut basic, mut dynamic] = both(&world, inputs(&transients, &spells));
        let steady = fields(&mut basic);
        assert!(steady.iter().any(|&f| f != [0, 0]), "{actions}: lit");
        assert_eq!(fields(&mut dynamic), steady, "{actions}");
        let torch = world.content().light_id("torch").expect("a torch preset");
        let transients = Transients {
            lights: vec![TransientLight {
                at: Vec2::new(9.3, 14.7),
                preset: torch,
                key: 7,
            }],
            held: Vec::new(),
        };
        let spells = SpellLights {
            lights: vec![SpellLight {
                at: Vec2::new(11.5, 13.5),
                rgb: Vec3::new(4.0, 2.0, 0.5),
                radius: 4,
            }],
            dim: 0.6,
            open: Vec::new(),
            flash: Vec::new(),
        };
        for mut light in both(&world, inputs(&transients, &spells)) {
            assert_eq!(fields(&mut light), steady, "{actions}");
        }
    }
}

#[test]
fn a_dark_cell_never_looks_lit_anywhere_in_it() {
    // Inside every cell, not only at its centre: no light where the game has none, and
    // between two lit cells nothing past the brighter of what basic light draws about them.
    let (transients, spells) = idle();
    for actions in PLACES {
        let world = showcase(actions);
        let [basic, dynamic] = both(&world, inputs(&transients, &spells));
        let view = world.perception();
        for y in 0..view.height() {
            for x in 0..view.width() {
                let p = Pos::new(x, y);
                for (fx, fy) in [(0.05, 0.05), (0.5, 0.9), (0.95, 0.3), (0.25, 0.75)] {
                    let at = Vec2::new(x as f32 + fx, y as f32 + fy);
                    let (a, b) = (basic.sample(at), dynamic.sample(at));
                    assert_eq!(a.is_some(), b.is_some(), "{p} at {at}");
                    if view.light(p).is_none() {
                        assert_eq!(b, None, "{p} is dark");
                    }
                }
            }
        }
    }
}

/// The 2D shadows' walk: stopped by a wall between, not by one beside the way, nor by the walls
/// a light set in a wall leaves first, nor between two walls touching at a corner.
#[test]
fn a_wall_between_casts_a_shadow() {
    // A wall at (3, 1); walls along the row y = 0, as about a sconce at (1, 0).
    let walls = |c: IVec2| c == IVec2::new(3, 1) || c.y == 0;
    let at = |x: f32, y: f32| Vec2::new(x, y);
    assert!(
        shadowed(at(1.5, 1.5), at(5.5, 1.5), walls),
        "the wall between"
    );
    assert!(
        shadowed(at(1.5, 1.5), at(5.2, 1.9), walls),
        "and off the centre line"
    );
    assert!(
        !shadowed(at(1.5, 1.5), at(2.9, 1.5), walls),
        "before the wall"
    );
    assert!(
        !shadowed(at(1.5, 1.5), at(5.5, 3.5), walls),
        "past its corner"
    );
    assert!(!shadowed(at(1.5, 1.5), at(1.5, 1.5), walls), "its own cell");
    // The sconce in the wall row shines from its face, along the wall too.
    assert!(
        !shadowed(at(1.5, 0.5), at(2.5, 1.5), walls),
        "out of its wall"
    );
    assert!(!shadowed(at(1.5, 0.5), at(2.9, 1.2), walls));
    assert!(
        shadowed(at(1.5, 0.5), at(5.5, 1.9), walls),
        "a wall past the open"
    );
    // Exactly through a corner: two walls touching at it let light between them.
    let pair = |c: IVec2| c == IVec2::new(1, 1) || c == IVec2::new(2, 2);
    assert!(!shadowed(at(1.5, 2.5), at(2.5, 1.5), pair));
    assert!(!shadowed(at(1.5, 2.5), at(3.5, 0.5), |c| pair(c) && c.x < 3));
}

#[test]
fn shares_round_trip_through_a_byte() {
    assert_eq!(share_byte(1.0), 128);
    assert_eq!(share_byte(0.0), 0);
    assert_eq!(share_byte(9.0), 255);
    for share in [0.3, 0.77, 1.0, 1.5] {
        let back = f32::from(share_byte(share)) / 128.0;
        assert!((back - share).abs() <= 0.5 / 128.0);
    }
}

#[test]
fn a_light_that_lights_nothing_on_the_grid_takes_no_slot() {
    // A window on the level's corner, which no light reaches: the lights in view all light
    // cells elsewhere, so none of them takes one of the shader's `MAX_LIGHTS` slots, which go to
    // the lights on screen.
    let (transients, spells) = idle();
    let world = showcase("wait");
    let view = world.perception();
    assert!(view.light_sources().iter().any(|s| s.pos().is_some()));
    let shadows = Shadows::compute(&view);
    let mut light = VisualLight::default();
    let inputs = inputs(&transients, &spells);
    let size = UVec2::splat(2);
    light.composite_with(&view, &shadows, inputs, IVec2::ZERO, size, None, true);
    let sources = light.sources().expect("dynamic light has sources");
    assert_eq!(sources.lights, Vec::new());
}
