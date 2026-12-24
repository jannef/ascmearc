//! The compose pass (`compose_light.wgsl`) on a real device: the map's light as the GPU
//! makes it from the game's light and the frame's parameters, read back from its target, a row
//! of cells a test.

use super::tests::{drawn, frame};
use super::*;
use ascmearc_engine::{
    Casters, CloudShadows, CreatureShadows, Flicker, Light, LightCells, LightEase, LightMode,
    LightParams, PointLight, SkyShadow,
};

const LIT: u8 = 1;
const OPAQUE: u8 = 2;
const BLOCKS: u8 = 8;
const CASTER: u8 = 64;
/// A wall the player knows.
const WALL: u8 = LIT | OPAQUE | BLOCKS;
const LUMA: [f32; 3] = [0.2126, 0.7152, 0.0722];

/// A row of cells of the game's light: each cell's flags and base light (grey), and the lights
/// each one's reach names (bits, with a share of 1).
struct Row {
    /// The cells in each line of the grid: all of them in a row's one.
    wide: usize,
    flags: Vec<u8>,
    base: Vec<f32>,
    reach: Vec<u32>,
    sky: Option<Vec<f32>>,
    /// The cells of [`Row::sky`] the game shades from it (alpha 1).
    shaded: Vec<bool>,
    /// How tall what casts on each cell stands, in quarter cells ([`Casters`]).
    casters: Vec<i32>,
    ease: Option<Vec<f32>>,
}

impl Row {
    /// `n` lit open cells with no light at all.
    fn dark(n: usize) -> Self {
        Self {
            wide: n,
            flags: vec![LIT; n],
            base: vec![0.0; n],
            reach: vec![0; n],
            sky: None,
            shaded: vec![false; n],
            casters: vec![0; n],
            ease: None,
        }
    }

    fn light(&self) -> Light {
        let share = u32::from_le_bytes([128; 4]);
        let lines = self.flags.len() / self.wide;
        Light {
            size: [self.wide as u32, lines as u32],
            margin: 1,
            flags: self.flags.iter().flat_map(|&f| [f, 255, 0, 0]).collect(),
            cells: Some(LightCells {
                base: (self.base.iter())
                    .flat_map(|&l| [l, l, l, 0.0])
                    .flat_map(f32::to_ne_bytes)
                    .collect(),
                reach: Some(
                    (self.reach.iter())
                        .flat_map(|&bits| [bits, 0, 0, share])
                        .flat_map(u32::to_ne_bytes)
                        .collect(),
                ),
                sky: self.sky.as_ref().map(|sky| {
                    (sky.iter().zip(&self.shaded))
                        .flat_map(|(&l, &s)| [l, l, l, f32::from(u8::from(s))])
                        .flat_map(f32::to_ne_bytes)
                        .collect()
                }),
                casters: Casters {
                    size: [(self.casters.len() / lines) as u32, lines as u32],
                    quarters: self.casters.clone(),
                },
                ease: (self.ease.as_ref())
                    .map(|e| e.iter().flat_map(|&s| [(s * 255.0) as u8; 4]).collect()),
            }),
        }
    }
}

/// A white light of `level` in the middle of cell `x`, reaching ten cells.
fn lamp(x: usize, level: f32) -> PointLight {
    PointLight {
        at: [x as f32 + 0.5, 0.5],
        reach2: 100.0,
        rgb: [level; 3],
        ..PointLight::default()
    }
}

/// The share of a [`lamp`]'s light `cells` cells from it.
fn falloff(cells: f32) -> f32 {
    (100.0 - cells * cells) / 100.0
}

/// A renderer with `row` and `params` taken at visual time `time`, drawn once.
fn made(gpu: &Gpu, row: &Row, params: &LightParams, time: f32) -> Renderer {
    let mut renderer = Renderer::new(gpu, OFFSCREEN_FORMAT);
    let mut frame = frame();
    frame.light = Some(row.light());
    again(gpu, &mut renderer, frame, params, time);
    renderer
}

/// `frame` with `params` at `time`, taken and drawn.
fn again(gpu: &Gpu, renderer: &mut Renderer, mut frame: Frame, params: &LightParams, time: f32) {
    frame.light_params = params.clone();
    frame.time = time;
    renderer.take(&mut frame);
    drawn(gpu, renderer, [4, 4]);
}

/// The light the renderer made: red, green, blue, and the gain of each cell.
fn light(gpu: &Gpu, renderer: &Renderer) -> Vec<[f32; 4]> {
    // The gain is the alpha's high half float (`pack_light`), a positive one.
    let half = |h: u16| f32::from_bits((u32::from(h) + (112 << 10)) << 13);
    let bytes = renderer.compose.light.read(gpu);
    (bytes.as_chunks::<16>().0.iter())
        .map(|texel| [0, 4, 8, 12].map(|i| u32::from_ne_bytes(texel[i..i + 4].try_into().unwrap())))
        .map(|[r, g, b, look]| {
            let [r, g, b] = [r, g, b].map(f32::from_bits);
            [r, g, b, half((look >> 16) as u16)]
        })
        .collect()
}

/// The red of each cell of the light made from `row` and `params` at `time`.
fn reds(gpu: &Gpu, row: &Row, params: &LightParams, time: f32) -> Vec<f32> {
    let renderer = made(gpu, row, params, time);
    light(gpu, &renderer).iter().map(|c| c[0]).collect()
}

/// What shows of a table's light over a grey steady light `steady` (`adapted`).
fn shows(steady: f32) -> f32 {
    (1.0 - steady).max(0.0).powi(2)
}

/// Equal to within what the lights' modulation holds (half floats: a part in two thousand).
fn near(a: f32, b: f32) -> bool {
    (a - b).abs() <= 1e-3 * (1.0 + b.abs())
}

fn assert_near(got: &[f32], wanted: &[f32]) {
    assert_eq!(got.len(), wanted.len(), "{got:?}");
    for (a, b) in got.iter().zip(wanted) {
        assert!(near(*a, *b), "{got:?}, wanted {wanted:?}");
    }
}

/// One light the cells' reach names, and no more.
fn one(light: PointLight) -> LightParams {
    LightParams {
        lights: vec![light],
        reached: 1,
        ..LightParams::default()
    }
}

/// A cell's light is its base light and the table's lights its reach names, each its colour
/// times its falloff at the cell's centre and the headroom its base leaves to full light,
/// squared (none over full light); a cell out of sight has none; a lit one's gain is 1.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_cell_is_its_base_light_and_the_lights_its_reach_names() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    let mut row = Row::dark(5);
    row.base = vec![0.25, 0.0, 0.5, 9.0, 1.0];
    row.reach = vec![1, 1, 0, 1, 1];
    row.flags[3] = 0;
    let renderer = made(&gpu, &row, &one(lamp(0, 2.0)), 0.0);
    let cells = light(&gpu, &renderer);
    let reds: Vec<f32> = cells.iter().map(|c| c[0]).collect();
    assert_near(
        &reds,
        &[0.25 + 2.0 * shows(0.25), 2.0 * falloff(1.0), 0.5, 0.0, 1.0],
    );
    assert!(cells[..3].iter().all(|c| near(c[3], 1.0)), "{cells:?}");
}

/// A light flickers by its key, its stability, and the visual time alone: within its amount,
/// another light at another moment, the same at the same; its hue turns with its luminance
/// kept; with the flicker off it is steady.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_light_flickers_with_the_time_and_is_steady_with_the_flicker_off() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    let mut row = Row::dark(1);
    row.reach = vec![1];
    let flame = PointLight {
        rgb: [1.0, 0.6, 0.3],
        key: 0xbeef,
        flicker: Flicker {
            amount: 0.2,
            speed: 3.0,
            degrees: 20.0,
            hue_speed: 2.0,
            ..Flicker::default()
        },
        ..lamp(0, 1.0)
    };
    let steady = one(flame);
    let flickering = LightParams {
        flicker: true,
        ..steady.clone()
    };
    let at = |params: &LightParams, time: f32| light(&gpu, &made(&gpu, &row, params, time))[0];
    let luma = |c: [f32; 4]| c[0] * LUMA[0] + c[1] * LUMA[1] + c[2] * LUMA[2];
    let calm = at(&steady, 1.3);
    assert_near(&calm, &[1.0, 0.6, 0.3, 1.0]);
    let moments: Vec<_> = [0.4, 1.3, 2.9, 7.7]
        .map(|t| at(&flickering, t))
        .into_iter()
        .collect();
    for c in &moments {
        assert!(
            (0.8..=1.2).contains(&c[3]) && !near(c[3], 1.0),
            "the gain: {c:?}"
        );
        assert!(
            near(luma(*c), luma(calm)),
            "the hue keeps the luminance: {c:?}"
        );
        assert!(!near(c[1] / c[0], 0.6), "the hue turned: {c:?}");
    }
    assert!(moments.windows(2).all(|w| w[0] != w[1]), "{moments:?}");
    assert_eq!(at(&flickering, 2.9), moments[2], "the same moment again");
    // Another key is another light.
    let mut other = flickering.clone();
    other.lights[0].key = 0xf00d;
    assert_ne!(at(&other, 2.9), moments[2]);
}

/// A dip eases a light down by at most its depth, once in each slot of time, and back.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_light_dips_once_a_slot_by_its_depth_at_most() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    let mut row = Row::dark(1);
    row.reach = vec![1];
    let dipping = LightParams {
        flicker: true,
        ..one(PointLight {
            key: 5,
            flicker: Flicker {
                dip_depth: 0.3,
                dip_every: 1.0,
                dip_length: 0.5,
                ..Flicker::default()
            },
            ..lamp(0, 1.0)
        })
    };
    let mut renderer = made(&gpu, &row, &dipping, 0.0);
    // Two slots, a twentieth of a second apart.
    let gains: Vec<f32> = (0..40)
        .map(|i| {
            again(
                &gpu,
                &mut renderer,
                Frame::default(),
                &dipping,
                i as f32 * 0.05,
            );
            light(&gpu, &renderer)[0][3]
        })
        .collect();
    assert!(
        gains.iter().all(|g| (0.7 - 1e-4..=1.0).contains(g)),
        "{gains:?}"
    );
    for slot in gains.chunks(20) {
        let low = slot.iter().copied().fold(1.0, f32::min);
        assert!(low < 0.9, "a dip in each slot: {slot:?}");
        assert!(
            slot.contains(&1.0),
            "and the light whole outside it: {slot:?}"
        );
    }
}

/// A creature in a light's way keeps part of the light from what is behind it, most right
/// behind it and all of it again at the shadow's reach; its own cell and what is before it take
/// the light whole. A free light (a missile's, a spell's) is shaded as the table's. Without
/// creature shadows nothing is.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_creature_shades_every_light_behind_it() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    let mut row = Row::dark(8);
    row.reach = vec![1; 8];
    row.flags[2] |= CASTER;
    let whole: Vec<f32> = (0..8).map(|x| falloff(x as f32)).collect();
    let shadows = CreatureShadows {
        keep: 0.4,
        reach: 3.0,
    };
    // Smoothstep from the keep right behind the creature to all of it three cells away.
    let keep = |behind: f32| {
        let t = ((behind - 1.0) / 2.0).clamp(0.0, 1.0);
        0.4 + 0.6 * t * t * (3.0 - 2.0 * t)
    };
    let shaded: Vec<f32> = (0..8)
        .map(|x| whole[x] * if x > 2 { keep(x as f32 - 2.0) } else { 1.0 })
        .collect();
    assert!(shaded[3] < whole[3] * 0.41 && shaded[4] < whole[4] && shaded[5] == whole[5]);
    for free in [false, true] {
        let params = LightParams {
            reached: u32::from(!free),
            shadows: Some(shadows),
            ..one(lamp(0, 1.0))
        };
        assert_near(&reds(&gpu, &row, &params, 0.0), &shaded);
        let none = LightParams {
            shadows: None,
            ..params
        };
        assert_near(&reds(&gpu, &row, &none, 0.0), &whole);
    }
}

/// The sky's light is dimmed under the cloud shadows, by their depth at most and not
/// everywhere, and the base light never; the patches drift with the time when they move and
/// stand when they do not.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn the_sky_is_dimmed_under_the_clouds() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    let n = 64;
    let mut row = Row::dark(n);
    row.base = vec![0.5; n];
    row.sky = Some(vec![1.0; n]);
    let clouds = CloudShadows {
        size: 6.0,
        wind: [0.5, 0.0],
        moves: true,
        depth: 0.25,
        threshold: 0.5,
        edge: 0.2,
    };
    let params = LightParams {
        clouds: Some(clouds),
        origin: [100, 40],
        ..LightParams::default()
    };
    let open = reds(&gpu, &row, &LightParams::default(), 0.0);
    assert_near(&open, &vec![1.5; n]);
    let under = reds(&gpu, &row, &params, 3.0);
    assert!(
        under.iter().all(|&l| (1.25 - 1e-4..=1.5).contains(&l)),
        "{under:?}"
    );
    let clear = under.iter().filter(|&&l| l == 1.5).count();
    assert!(
        clear > 4 && clear < n - 4,
        "{clear} of {n} cells in the open"
    );
    // The same shadow, carried along by the wind: two cells in four seconds.
    let later = reds(&gpu, &row, &params, 7.0);
    assert_near(&later[2..], &under[..n - 2]);
    // Standing clouds are the same at every moment.
    let standing = LightParams {
        clouds: Some(CloudShadows {
            moves: false,
            ..clouds
        }),
        ..params.clone()
    };
    assert_eq!(
        reds(&gpu, &row, &standing, 3.0),
        reds(&gpu, &row, &standing, 7.0)
    );
    // No sky, no clouds: the base light alone.
    row.sky = None;
    assert_near(&reds(&gpu, &row, &params, 3.0), &vec![0.5; n]);
}

/// The terrain's shadows on the sky's light: a shadow takes sin h / (sin h + `DIFFUSE`) of the
/// light at its foot (more under a high sun than a low one), keeping it as grey; its tip blurs by
/// the sun's disc, the more the longer the shadow, and a shadow that ends on a wall keeps its depth
/// to the end.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn the_terrains_shadows_are_soft_at_the_tip_and_weaker_under_a_low_sun() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    // A wall in the west, the sun beyond it, its shadow `length` cells east, then sunlight.
    let row = |length: usize| {
        let mut row = Row::dark(24);
        row.flags[0] = WALL;
        row.sky = Some((0..24).map(|x| f32::from(u8::from(x > 0))).collect());
        row.shaded = (0..24).map(|x| (1..=length).contains(&x)).collect();
        row.casters[0] = 4 * length as i32;
        row
    };
    let sun = |elevation: f32| LightParams {
        sky: SkyShadow {
            step: [1.0, 0.0],
            length: 1.0,
            elevation,
            disc: 0.53,
            direct: 1.0,
        },
        ..LightParams::default()
    };
    let taken = |elevation: f32| {
        let s = elevation.to_radians().sin();
        s / (s + 0.1)
    };
    for elevation in [7.0, 53.0] {
        let drawn = reds(&gpu, &row(2), &sun(elevation), 0.0);
        assert_near(
            &drawn[1..4],
            &[1.0 - taken(elevation), 1.0 - taken(elevation), 1.0],
        );
    }
    assert!(taken(53.0) > taken(7.0) + 0.3);

    // A short shadow ends sharp; a long one's last cell and the sunlit cell past it share the
    // disc, the light rising along it.
    let low = sun(7.0);
    let short = reds(&gpu, &row(4), &low, 0.0);
    assert_near(&short[3..6], &[1.0 - taken(7.0), 1.0 - taken(7.0), 1.0]);
    let long = reds(&gpu, &row(16), &low, 0.0);
    assert_near(&long[1..3], &[1.0 - taken(7.0); 2]);
    let (tip, past) = (long[16], long[17]);
    assert!(
        1.0 - taken(7.0) + 0.01 < tip && tip < past && past < 0.999,
        "{long:?}"
    );
    assert!(
        long[1..].windows(2).all(|w| w[0] <= w[1] + 1e-6),
        "{long:?}"
    );
    assert_near(&long[20..], &[1.0; 4]);

    // Cut short by a wall, the shadow keeps its depth to it.
    let mut walled = row(23);
    walled.flags[17] = WALL;
    walled.sky.as_mut().expect("sky")[17] = 0.0;
    assert_near(
        &reds(&gpu, &walled, &low, 0.0)[14..17],
        &[1.0 - taken(7.0); 3],
    );

    // From two cells past the grid toward the sun it falls as from its first cell, two on.
    let mut past = row(14);
    past.casters.splice(..1, [64, 0, 0]);
    assert_near(
        &reds(&gpu, &past, &low, 0.0)[1..22],
        &reds(&gpu, &row(16), &low, 0.0)[3..],
    );

    // By a caster whose shape the glyphs' shadows draw the game's shade is left to them; by one
    // the player does not know it falls in whole cells, with no soft tip to tell how tall it is.
    let mut shaped = row(16);
    shaped.casters[0] = -64;
    assert_near(&reds(&gpu, &shaped, &low, 0.0)[1..], &[1.0; 23]);
    let mut unknown = row(16);
    unknown.casters[0] = 0;
    let drawn = reds(&gpu, &unknown, &low, 0.0);
    assert_near(&drawn[1..17], &[1.0 - taken(7.0); 16]);
    assert_near(&drawn[17..], &[1.0; 7]);
}

/// Where the game's light rose, the steady light is drawn from the share it had to all of it
/// over the ease's time, fast at first; a light the darkening leaves alone never eases.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn light_that_rose_eases_in_from_its_share() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    let mut row = Row::dark(2);
    row.base = vec![0.4, 0.4];
    row.reach = vec![0b11, 0b11];
    row.ease = Some(vec![0.25, 1.0]);
    let flash = PointLight {
        bright: true,
        ..lamp(1, 1.0)
    };
    let params = LightParams {
        lights: vec![lamp(0, 1.0), flash],
        reached: 2,
        ease: Some(LightEase {
            start: 1.0,
            seconds: 0.2,
        }),
        ..LightParams::default()
    };
    // The first cell's base and lamp, which ease, and the flash on it, which does not; each
    // light as much as shows over the eased base.
    let bright = falloff(1.0);
    let share = |x: f32| 0.25 + 0.75 * (1.0 - (1.0 - x) * (1.0 - x));
    let second = 0.4 + (falloff(1.0) + 1.0) * shows(0.4);
    for (time, x) in [(1.0, 0.0), (1.05, 0.25), (1.1, 0.5), (1.2, 1.0), (9.0, 1.0)] {
        let base = 0.4 * share(x);
        let wanted = [base + (share(x) + bright) * shows(base), second];
        let got = reds(&gpu, &row, &params, time);
        for (a, b) in got.iter().zip(wanted) {
            assert!(
                (a - b).abs() < 0.006,
                "at {time}: {got:?}, wanted {wanted:?}"
            );
        }
    }
    assert!(share(0.5) > 0.25 + 0.75 * 0.5, "fast at first");
}

/// The spells' darkening scales the base light and the lights but the bright ones; slow eyes
/// scale all of it; and a light is drawn by its fade.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn the_darkening_spares_bright_lights_and_fades_scale_their_own() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    let mut row = Row::dark(3);
    row.base = vec![0.5; 3];
    row.reach = vec![0b01, 0b10, 0];
    let flash = PointLight {
        bright: true,
        fade: 0.5,
        ..lamp(1, 4.0)
    };
    let params = LightParams {
        lights: vec![lamp(0, 2.0), flash],
        reached: 2,
        keep: 0.25,
        eyes: 0.8,
        ..LightParams::default()
    };
    let base = 0.5 * 0.25 * 0.8;
    assert_near(
        &reds(&gpu, &row, &params, 0.0),
        &[
            base + 2.0 * 0.25 * 0.8 * shows(base),
            base + 4.0 * 0.5 * 0.8 * shows(base),
            base,
        ],
    );
    // A light not shown yet (held back until what gives it arrives) lights nothing.
    let mut held = params.clone();
    held.lights[0].fade = 0.0;
    assert!(near(reds(&gpu, &row, &held, 0.0)[0], base));
}

/// A free light (no reach names it) lights every lit cell it has a straight way to: a wall
/// the player knows stops it and takes the light of the open cell beside it, a cell out of
/// sight takes none, and a soft one falls off by the square.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_free_light_lights_what_it_has_a_way_to() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    let mut row = Row::dark(6);
    row.flags[1] = 0;
    row.flags[4] = WALL;
    let free = |light: PointLight| LightParams {
        reached: 0,
        ..one(light)
    };
    let f = |x: usize| falloff(x as f32);
    assert_near(
        &reds(&gpu, &row, &free(lamp(0, 2.0)), 0.0),
        &[2.0, 0.0, 2.0 * f(2), 2.0 * f(3), 2.0 * f(3), 0.0],
    );
    let soft = PointLight {
        soft: true,
        ..lamp(0, 2.0)
    };
    assert_near(
        &reds(&gpu, &row, &free(soft), 0.0)[2..4],
        &[2.0 * f(2) * f(2), 2.0 * f(3) * f(3)],
    );
}

/// In dynamic light the table's lights are left to the pixels on open cells
/// (`lighting.wgsl::sources_at`); a wall takes its open neighbour's light with them, flat.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn in_dynamic_light_only_walls_take_the_tables_lights_here() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    let mut row = Row::dark(3);
    row.base = vec![0.1; 3];
    row.reach = vec![1; 3];
    row.flags[2] = WALL;
    let params = LightParams {
        mode: LightMode::Dynamic,
        ..one(lamp(0, 1.0))
    };
    assert_near(
        &reds(&gpu, &row, &params, 0.0),
        &[0.1, 0.1, 0.1 + falloff(1.0) * shows(0.1)],
    );
}

/// The maps of `wall_light.txt`: a wall takes the light on the faces it shows the viewer, and a
/// corner that of the wall beside it in the row.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_wall_is_lit_to_the_end_of_its_row_and_dark_on_its_near_side() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    let maps = include_str!("wall_light.txt").split("\n\n").skip(1);
    for (title, map) in maps.map(|m| m.split_once('\n').expect("a title and a map")) {
        let wide = map.lines().map(str::len).max().expect("a line");
        let cells: Vec<u8> = (map.lines())
            .flat_map(|line| format!("{line:wide$}").into_bytes())
            .collect();
        let mut row = Row::dark(cells.len());
        row.wide = wide;
        for (i, c) in cells.iter().enumerate() {
            (row.flags[i], row.base[i]) = match c {
                b' ' => (0, 0.9),
                b'#' | b'*' => (WALL, 0.9),
                b'o' => (LIT, 0.5),
                _ => (LIT, 0.0),
            };
        }
        let at = cells.iter().position(|&c| c == b'@').expect("a viewer");
        let params = LightParams {
            viewer: [at % wide, at / wide].map(|v| v as i32),
            ..LightParams::default()
        };
        let got = reds(&gpu, &row, &params, 0.0);
        let wanted: Vec<f32> = (cells.iter())
            .map(|c| if b"o*".contains(c) { 0.5 } else { 0.0 })
            .collect();
        assert_eq!(got, wanted, "{title}\n{map}");
    }
}

/// The light is made again only when something in it changed: the light or the parameters
/// given anew, or the time while a light flickers, the clouds drift, or light eases in (and
/// once more when the ease has ended). A still scene makes none.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn a_still_light_is_made_once_and_a_moving_one_every_frame() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    let mut row = Row::dark(2);
    row.reach = vec![1, 1];
    let steady = one(lamp(0, 1.0));
    let mut renderer = made(&gpu, &row, &steady, 0.0);
    let step = |renderer: &mut Renderer, params: &LightParams, time: f32| {
        again(&gpu, renderer, Frame::default(), params, time);
        renderer.compose.runs
    };
    assert_eq!(
        step(&mut renderer, &steady, 1.0),
        1,
        "another time, the same light"
    );
    assert_eq!(step(&mut renderer, &steady, 2.0), 1);
    // The darkening is a parameter: once for the change.
    let dimmed = LightParams {
        keep: 0.5,
        ..steady.clone()
    };
    assert_eq!(step(&mut renderer, &dimmed, 2.0), 2);
    assert_eq!(step(&mut renderer, &dimmed, 3.0), 2);
    // A flame: every frame of another time, none of the same.
    let mut flame = steady.clone();
    flame.flicker = true;
    flame.lights[0].flicker.amount = 0.1;
    flame.lights[0].flicker.speed = 1.0;
    assert_eq!(step(&mut renderer, &flame, 3.0), 3, "the change");
    assert_eq!(step(&mut renderer, &flame, 3.0), 3, "the same moment");
    assert_eq!(step(&mut renderer, &flame, 3.1), 4);
    assert_eq!(step(&mut renderer, &flame, 3.2), 5);
    // The flicker switched off: once for the change, then still.
    assert_eq!(step(&mut renderer, &steady, 3.3), 6);
    assert_eq!(step(&mut renderer, &steady, 3.4), 6);
    // An ease: while it runs, and once more when it has ended.
    let easing = LightParams {
        ease: Some(LightEase {
            start: 4.0,
            seconds: 0.2,
        }),
        ..steady.clone()
    };
    row.ease = Some(vec![0.5, 1.0]);
    let frame = Frame {
        light: Some(row.light()),
        ..Frame::default()
    };
    again(&gpu, &mut renderer, frame, &easing, 4.0);
    assert_eq!(renderer.compose.runs, 7);
    assert_eq!(step(&mut renderer, &easing, 4.1), 8);
    assert_eq!(step(&mut renderer, &easing, 4.3), 9, "its end");
    assert_eq!(step(&mut renderer, &easing, 4.4), 9);
    assert_eq!(light(&gpu, &renderer)[0][0], 1.0, "at its light");
}

/// Flat light (the lowest graphics quality) draws each pixel in its own cell's light as it is;
/// basic light reads it between the cells' centres.
#[test]
#[ignore = "renders a frame: run locally with --ignored"]
fn flat_light_is_the_cells_own_and_basic_light_is_read_between_cells() {
    let Some(gpu) = super::test_gpu::shared() else {
        return;
    };
    // The map of `frame`: two cells by two of two pixels, the first row's glyph and
    // backgrounds; a margin of light about it. The top-left cell dim, the others bright.
    let picture = |mode: LightMode| {
        let mut frame = frame();
        let mut cells = frame.map.cells.take().expect("cells");
        cells.bg = [255u8; 16].to_vec();
        cells.glyphs = vec![0; 16];
        frame.map.cells = Some(cells);
        let grey = |l: f32| [l, l, l, 0.0].map(f32::to_ne_bytes).concat();
        let levels = (0..16).map(|i| if i == 5 { 0.2 } else { 1.0 });
        frame.light = Some(Light {
            size: [4, 4],
            margin: 1,
            flags: [LIT, 255, 0, 0].repeat(16),
            cells: Some(LightCells {
                base: levels.flat_map(grey).collect(),
                ..LightCells::default()
            }),
        });
        frame.light_params.mode = mode;
        let mut renderer = Renderer::new(&gpu, OFFSCREEN_FORMAT);
        renderer.take(&mut frame);
        drawn(&gpu, &mut renderer, [4, 4])
    };
    let flat = picture(LightMode::Flat);
    let basic = picture(LightMode::Basic);
    // The dim cell's two pixels of the first row, then the bright cell's.
    assert_eq!(flat[0], flat[1], "one light a cell");
    assert_eq!(flat[2], flat[3]);
    assert!(flat[0][0] < flat[2][0]);
    assert!(
        basic[0][0] > flat[0][0],
        "toward the bright cells: {basic:?}"
    );
    assert!(
        basic[2][0] < flat[2][0],
        "and they toward the dim one: {basic:?}"
    );
}
