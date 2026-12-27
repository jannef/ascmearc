use super::*;

fn scene() -> TitleScene {
    crate::test_support::GAME.3.title.clone()
}

const MOVING: Moves = Moves {
    drift: true,
    flicker: true,
    glitter: true,
};
const STILL: Moves = Moves {
    drift: false,
    flicker: false,
    glitter: false,
};

fn painting(scene: &TitleScene, window: (f32, f32)) -> Painting {
    let cell = Vec2::new(10.0, 20.0);
    let window = Vec2::from(window);
    let grid = (window / cell).ceil().as_ivec2() + 2;
    Painting::new(scene, window, cell, grid, -cell)
}

fn marks(painting: &Painting, scene: &TitleScene, time: f32, moves: Moves) -> Vec<Mark> {
    let mut out = Vec::new();
    painting.draw(scene, time, moves, |m| out.push(m));
    out
}

#[test]
fn a_window_of_any_size_is_painted_and_the_same_every_time() {
    let scene = scene();
    for window in [
        (1.0, 1.0),
        (640.0, 360.0),
        (1280.0, 720.0),
        (720.0, 1280.0),
        (2560.0, 1440.0),
    ] {
        let a = painting(&scene, window);
        let b = painting(&scene, window);
        let (a, b) = (
            marks(&a, &scene, 3.7, MOVING),
            marks(&b, &scene, 3.7, MOVING),
        );
        assert_eq!(a, b, "{window:?}");
        assert!(
            a.iter()
                .all(|m| m.rgb.is_finite() && m.rgb.min_element() >= 0.0 && m.at.is_finite()),
            "{window:?}"
        );
    }
}

#[test]
fn small_windows_have_as_many_dabs_as_large_ones_have_cells() {
    // The grain is the canvas's, not the UI's: about `columns` dabs across at any size.
    let scene = scene();
    let small = painting(&scene, (1280.0, 720.0));
    let large = painting(&scene, (2560.0, 1440.0));
    assert!(small.easel.scale < 0.7, "{}", small.easel.scale);
    assert!(small.dabs() > 8_000, "{}", small.dabs());
    assert!(
        large.dabs() < small.dabs() * 3,
        "{} {}",
        large.dabs(),
        small.dabs()
    );
}

#[test]
fn without_motion_the_painting_stands_still() {
    let scene = scene();
    let p = painting(&scene, (1280.0, 720.0));
    assert_eq!(
        marks(&p, &scene, 0.0, STILL),
        marks(&p, &scene, 41.3, STILL)
    );
    assert_ne!(
        marks(&p, &scene, 0.0, MOVING),
        marks(&p, &scene, 41.3, MOVING)
    );
    let (mut a, mut b) = (Vec::new(), Vec::new());
    p.wash(&scene, 0.0, STILL, &mut a);
    p.wash(&scene, 41.3, STILL, &mut b);
    assert_eq!(a, b);
}

#[test]
fn the_skyline_stands_at_the_bottom_and_the_sky_takes_the_rest() {
    // In a tall window the land is no taller: the moon is as far over the bottom edge.
    let scene = scene();
    let moon = scene.moon.at;
    let wide = painting(&scene, (1280.0, 720.0)).easel;
    let tall = painting(&scene, (1280.0, 1600.0)).easel;
    assert_eq!(
        wide.window.y - wide.place(moon).y,
        tall.window.y - tall.place(moon).y
    );
}

#[test]
fn a_flash_comes_now_and_then_and_never_at_once() {
    let scene = scene();
    let easel = painting(&scene, (1280.0, 720.0)).easel;
    for (i, flash) in scene.flashes.iter().enumerate() {
        let lit = |t: f32| sky::flash(scene.seed, i, flash, &easel, t).is_some();
        assert!(
            !(0..300).any(|n| lit(n as f32 * 0.01)),
            "none in the first seconds"
        );
        let on = (0..12_000).filter(|&n| lit(n as f32 * 0.01)).count();
        assert!(on > 0 && on < 1_500, "{on}");
    }
}

#[test]
fn the_clouds_hide_behind_the_land_pixel_by_pixel() {
    let scene = scene();
    let p = painting(&scene, (1280.0, 720.0));
    let sky = p.sky();
    assert_eq!((sky.size.x, sky.size.y, sky.cell), (1280, 720, Vec2::ONE));
    // The top row is open sky, the bottom row water.
    let row = 1280;
    assert!(sky.open[..row].iter().all(|&open| open));
    assert!(sky.open[sky.open.len() - row..].iter().all(|&open| !open));
    // Only the clouds are drawn behind it, and none is left out for standing low: the mask
    // cuts them, so a cloud never pops as its middle crosses a crest.
    let all = marks(&p, &scene, 3.7, MOVING);
    let clouds = all.iter().filter(|m| m.behind).count();
    assert!(clouds > 0 && clouds < all.len());
    let low = |m: &&Mark| {
        m.behind && !sky.open[(m.at.y as usize).min(719) * row + (m.at.x as usize).min(1279)]
    };
    assert!(
        all.iter().any(|m| low(&m)),
        "a cloud's dab over the land, drawn and cut"
    );
    // In a window larger than the mask's cells, a cell is more than a pixel.
    let huge = painting(&scene, (3840.0, 2160.0)).sky();
    assert_eq!((huge.size.x, huge.cell), (1920, Vec2::splat(2.0)));
}

/// Whatever the window's height, so wherever the wash's rows fall on the shore and on what the
/// water mirrors of it, the wash has no step from one cell to the next along a row.
#[test]
fn the_wash_has_no_step_along_the_shore() {
    let scene = scene();
    let cell = Vec2::new(10.0, 20.0);
    let step = |height: f32| {
        let easel = Easel::new(&scene.canvas, Vec2::new(1280.0, height), cell);
        let land = Land::new(&scene, easel);
        let painter = Painter { land: &land };
        let rgb = |x: i32, y: i32| {
            let at = Vec2::new(x as f32 + 0.5, y as f32 + 0.5) * cell;
            let tint = painter.under(at).tint;
            tint.base + tint.warm
        };
        // From the bottom to a cell over the shore.
        let rows = (easel.window.y * 0.85 / cell.y) as i32..(easel.window.y / cell.y) as i32;
        rows.flat_map(|y| (1..128).map(move |x| (x, y)))
            .map(|(x, y)| (rgb(x, y) - rgb(x - 1, y)).abs().max_element())
            .fold(0.0, f32::max)
    };
    for height in 720..740 {
        let step = step(height as f32);
        assert!(step < 0.03, "a step of {step} at a height of {height}");
    }
}
