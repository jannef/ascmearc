//! [`Frame`]: what the client asks its host to show and do after one frame.
//!
//! The layers, bottom to top: [`Frame::map`] (lit by [`Frame::light`], burnt away by
//! [`Frame::burn`]), the glow's halos ([`Frame::glow`]), the particles ([`Frame::particles`])
//! about the free glyphs ([`Frame::glyphs`]) and the kept picture ([`Frame::picture`]), the
//! glow's glints, the tints ([`Post::tints`]),
//! the frosts ([`Post::frosts`]), and [`Frame::ui`]; bloom over all but the frosts and the UI
//! ([`Post::bloom`]), and the warp ([`Post::warp`]) with it.
//!
//! It grows field by field as the layers move across the seam (`docs/dev/client.md`, "The
//! plan"): a field is added in the change that makes the host read it from here, never before.
//! Positions and sizes are in framebuffer pixels, colours linear RGBA, as the shaders take them.

use super::layers::{Atlas, Burn, Console, GridAnims, Light, LightParams, Solid};
use super::particles::Particles;
use super::picture::Picture;
use super::quads::{FreeGlyphs, Glow};
use std::path::PathBuf;

/// One frame of the client, for the host to present.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Frame {
    /// Visual time in seconds: every layer moves by it but the burn and the kept picture, which
    /// have clocks of their own ([`BurnParams::time`](super::BurnParams::time),
    /// [`PictureParams::time`](super::PictureParams::time)).
    pub time: f32,
    /// The glyph atlas both consoles read, when it changed (a new font size, display scale, or
    /// glyph set).
    pub atlas: Option<Atlas>,
    /// The animation table both consoles read, when it changed.
    pub anims: Option<Box<GridAnims>>,
    /// The map grid: the bottom layer, lit by [`Frame::light`].
    pub map: Console,
    /// The game's light on the map, when it changed: the renderer makes the light the map is
    /// drawn with from it.
    pub light: Option<Light>,
    /// What of the map's light this frame says anew: its point lights, and what scales it.
    pub light_params: LightParams,
    /// The map's solid cells, when they changed: the renderer makes the solid field the map's
    /// ambient occlusion reads from them.
    pub solid: Option<Solid>,
    /// The map console's burn mask: off unless the client turns it on.
    pub burn: Burn,
    /// Asks the renderer to keep a picture of the scene as this frame draws it, with its halos
    /// and warp but without the frosts and the UI, for the next frame's [`Frame::picture`].
    pub keep: bool,
    /// The kept picture over the scene, burning away. The renderer frees it with the first frame
    /// that has none.
    pub picture: Option<Picture>,
    /// The glow: the glowing glyphs' halos over the map, and their glints over
    /// [`Frame::glyphs`].
    pub glow: Glow,
    /// The particles: over the glow's halos, about the free glyphs' first part (those of the
    /// layer `under` beneath it, those of `over` above it). With a [`Frame::picture`] the order is
    /// the first part, `under`, the picture, the rest of the glyphs, `over`.
    pub particles: Particles,
    /// The free glyphs: over the map and the glow's halos, under the tint.
    pub glyphs: FreeGlyphs,
    /// The UI console: the top layer, over the tint.
    pub ui: Console,
    /// The post-processing over the layers.
    pub post: Post,
    /// The client is done (the player quit, or the host asked with
    /// [`InputEvent::CloseRequested`](super::InputEvent::CloseRequested)): the host closes the
    /// window and ends the process. The client has saved what it had to.
    pub quit: bool,
    /// Asked in a frame to be saved: the host writes that frame's picture to the path, and
    /// ends the process after the last one (`--capture`'s one picture, `--clip`'s frames).
    pub capture: Option<CaptureRequest>,
    /// The frame's sound: the levels, the mixer's numbers and the sound set when they change,
    /// and the plays that start in it (docs/design/audio.md §2.4). A host with no sound
    /// device (a capture, a run with none) ignores it.
    pub audio: super::Audio,
    /// Asks the host to measure how fast its GPU blends particles. It answers in a later
    /// frame's input with [`InputEvent::FillMeasured`](super::InputEvent::FillMeasured),
    /// within a few seconds, having measured over several frames without holding any back; a
    /// host that lost its graphics meanwhile never answers (it sends
    /// [`InputEvent::Gpu`](super::InputEvent::Gpu) again).
    pub measure_fill: bool,
    /// Samples a pixel of the scene: the renderer draws the most its adapter offers that is no
    /// more than this ([`Multisampling::within`], [`GpuInfo::multisampling`](super::GpuInfo)),
    /// and builds its scene's target and pipelines anew when that changes.
    pub multisampling: Multisampling,
    /// A run is under way: the renderer has every pipeline it may draw with made before it
    /// draws, so no frame of a run waits for one. Before that (the title), a frame waits only
    /// for those it draws with, and the rest are made at the start of the next.
    pub run: bool,
    /// How long the host may let pass before the next frame if nothing happens meanwhile:
    /// nothing this frame shows changes sooner (a still screen, whose scene moves in steps).
    /// Input, a new size, or the system asking for a redraw brings the next frame at once.
    /// Zero (the default): the next as soon as the display takes one. A host waits at most
    /// `host::pump::MAX_WAIT`; one with no window waits for nothing. While a fill measure is out
    /// ([`Frame::measure_fill`]) a client asks for none: the host steps it once a tick.
    pub wait: std::time::Duration,
}

/// Samples a pixel of the scene's pass (every layer but the UI console). The layers' shaders run
/// once a pixel whatever it is; more samples smooth the edge of a quad that lies off the pixel
/// grid (a lightning bolt's turned segments, slanting rain), which with one is a pixel wholly
/// in or wholly out. Glyph edges are smoothed in the atlas either way.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Multisampling {
    /// One sample a pixel.
    Off,
    Two,
    #[default]
    Four,
}

impl Multisampling {
    pub const ALL: [Self; 3] = [Self::Off, Self::Two, Self::Four];

    /// Samples a pixel.
    pub fn samples(self) -> u32 {
        match self {
            Self::Off => 1,
            Self::Two => 2,
            Self::Four => 4,
        }
    }

    /// The most of `offered` that is no more than this one; [`Multisampling::Off`] when none
    /// is.
    pub fn within(self, offered: &[Self]) -> Self {
        (offered.iter().copied())
            .filter(|m| *m <= self)
            .max()
            .unwrap_or(Self::Off)
    }
}

/// The longest, in seconds, that a picture drawn with [`Post::bloom`] goes on changing after the
/// frames stop: its exposure (eye adaptation) eases back from a flash on the GPU. A client keeps
/// its frames coming that long.
pub const EXPOSURE_SETTLES: f32 = 1.2;

/// Post-processing settings for a frame.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Post {
    /// Bloom (on an HDR target) for colours brighter than 1: the `glow` effect switch.
    pub bloom: bool,
    /// The tints over the map, drawn in order (later over earlier), under the UI console.
    pub tints: Vec<Tint>,
    /// Frosted glass, drawn in order over the tints and under the UI console.
    pub frosts: Vec<Frost>,
    /// The picture under the UI console displaced, read elsewhere than where it is shown:
    /// `None` (the default) draws as without it, to the byte.
    pub warp: Option<Warp>,
}

/// A displacement of the picture inside a rectangle, in the screen pass: each pixel shows the
/// scene, the tints, and bloom's halos as they are at `p − d`, `d` its [`Warp::displacement`],
/// read between pixels (bilinear) and never from outside the clip. The frosts and the UI
/// console are drawn over the warped picture, untouched. With bloom off it costs a screen pass
/// of its own while it is set; with bloom on, nothing but its sums in the pass bloom has.
///
/// The client animates it: the engine keeps nothing of it between frames.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Warp {
    /// Where the picture is displaced: the map viewport. Outside it nothing moves.
    pub clip: Rect,
    /// The whole clip's sway or waver.
    pub sway: Sway,
    /// Rings of displacement along their radius; past the first [`MAX_RINGS`] none is drawn.
    pub rings: Vec<Ring>,
}

/// How many [`Warp::rings`] a frame draws.
pub const MAX_RINGS: usize = 4;

/// A sway of the whole clip: `d = (amplitude[0] · sin(phase + k·y), amplitude[1] · cos(phase +
/// k·x))`, `x` and `y` from the clip's top left, `k` 2π over `wavelength`. With no wavelength
/// the clip moves as one, on an ellipse as the client turns `phase` (a slow sway); with one,
/// rows and columns move apart in a travelling wave (a waver, as under water).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sway {
    /// The largest displacement across and down, in pixels.
    pub amplitude: [f32; 2],
    /// Where in its cycle, in radians.
    pub phase: f32,
    /// The wave's length in pixels; 0 or less: none, the clip moves as one.
    pub wavelength: f32,
}

/// A ring of displacement along its radius about `center`: at a distance `r`, `strength · (1 −
/// t²)²` pixels outward (inward if negative) for `t = (r − radius) / width` within ±1, and
/// nothing elsewhere. A pressure ring travelling outward is the client growing `radius` and
/// fading `strength`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ring {
    /// Framebuffer pixels; it may lie outside the clip.
    pub center: [f32; 2],
    /// The ring's middle, in pixels from the centre.
    pub radius: f32,
    /// Half the ring's width, in pixels, above 0 (none: no ring).
    pub width: f32,
    /// The largest displacement, in pixels.
    pub strength: f32,
}

impl Warp {
    /// The displacement at the pixel position `at` (a pixel's centre): `[0, 0]` outside the
    /// clip. The reference `bloom.wgsl`'s `displacement` computes the same way, step by step.
    pub fn displacement(&self, at: [f32; 2]) -> [f32; 2] {
        let (min, max) = (self.clip.min, self.clip.max);
        if !(min[0] <= at[0] && at[0] < max[0] && min[1] <= at[1] && at[1] < max[1]) {
            return [0.0; 2];
        }
        let s = &self.sway;
        let k = if s.wavelength > 0.0 {
            std::f32::consts::TAU / s.wavelength
        } else {
            0.0
        };
        let mut d = [
            s.amplitude[0] * (s.phase + k * (at[1] - min[1])).sin(),
            s.amplitude[1] * (s.phase + k * (at[0] - min[0])).cos(),
        ];
        for ring in self.rings.iter().take(MAX_RINGS) {
            let v = [at[0] - ring.center[0], at[1] - ring.center[1]];
            let r = (v[0] * v[0] + v[1] * v[1]).sqrt();
            let t = (r - ring.radius) / ring.width;
            if ring.width > 0.0 && r > 0.0 && t.abs() < 1.0 {
                let bump = (1.0 - t * t) * (1.0 - t * t);
                let push = ring.strength * bump / r;
                d = [d[0] + push * v[0], d[1] + push * v[1]];
            }
        }
        d
    }

    /// Where the pixel at `at` reads the picture: `at` itself where nothing moves it, else `at
    /// − d` kept half a pixel inside the clip.
    pub fn source(&self, at: [f32; 2]) -> [f32; 2] {
        let d = self.displacement(at);
        if d == [0.0; 2] {
            return at;
        }
        // As WGSL's `clamp`: the top wins in a clip less than a pixel across.
        [0, 1].map(|i| {
            (at[i] - d[i])
                .max(self.clip.min[i] + 0.5)
                .min(self.clip.max[i] - 0.5)
        })
    }
}

/// Frosted glass over a rectangle: the screen under it (everything below the UI console, the
/// tints included) blurred, then the tint over the blur.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frost {
    /// Where it shows. The blur's taps reach past it, so what is beyond its edge bleeds in.
    pub clip: Rect,
    /// The blur's sigma, in cell heights of the map, as bloom's sigmas are.
    pub sigma: f32,
    /// Linear RGB laid over the blur; its alpha how much (0: the blur alone).
    pub tint: [f32; 4],
    /// What bends the blurred picture; the default bends nothing.
    pub haze: Haze,
}

/// How a [`Frost`] bends the picture under it, as hot air does: slow noise that boils in place,
/// a function of the frame's time.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Haze {
    /// The farthest a point is moved along either axis, in cell heights of the map; 0: nothing
    /// is bent, whatever the rest.
    pub bend: f32,
    /// How large a piece of the noise is, in cell heights.
    pub wave: f32,
    /// How many pieces of it pass a second.
    pub pace: f32,
    /// How much farther red is moved, and how much less far blue, as a share: the colours part.
    pub split: f32,
}

/// A colour laid over a rectangle of the screen, the same everywhere or shaped.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tint {
    /// Where it shows: the map viewport.
    pub clip: Rect,
    /// Linear RGBA, not premultiplied; its alpha the peak opacity, above 0.
    pub color: [f32; 4],
    /// How the opacity changes over the clip; `None`: the same everywhere.
    pub falloff: Option<Falloff>,
}

/// A tint's shape: its opacity times `mix(ends[0], ends[1], s)`, `s` rising smoothly from 0 at
/// the ellipse `inner × radius` about `center` to 1 at the ellipse `radius` and past it. Black
/// with `ends` [0, 1] is a vignette; `ends` [1, 0] a flash about `center`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Falloff {
    /// Framebuffer pixels; it may lie outside the clip.
    pub center: [f32; 2],
    /// The outer ellipse's half-axes in pixels, each above 0.
    pub radius: [f32; 2],
    /// The inner ellipse as a share of the outer, 0 to 1 (1: a hard edge).
    pub inner: f32,
    /// The factor at the centre, and at the outer ellipse and past it.
    pub ends: [f32; 2],
}

impl Tint {
    /// The opacity at the pixel position `at`, inside the clip: the reference `tint.wgsl`
    /// computes the same way, step by step.
    pub fn opacity(&self, at: [f32; 2]) -> f32 {
        let Some(f) = &self.falloff else {
            return self.color[3];
        };
        let d = [0, 1].map(|i| (at[i] - f.center[i]) / f.radius[i]);
        let d = (d[0] * d[0] + d[1] * d[1]).sqrt();
        let s = ((d - f.inner) / (1.0 - f.inner).max(1e-4)).clamp(0.0, 1.0);
        let s = s * s * (3.0 - 2.0 * s);
        self.color[3] * (f.ends[0] + (f.ends[1] - f.ends[0]) * s)
    }
}

/// A rectangle in framebuffer pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub min: [f32; 2],
    pub max: [f32; 2],
}

/// A request to save the frame's picture.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CaptureRequest {
    /// The PNG file to write.
    pub path: PathBuf,
    /// The last picture asked for: the run ends once it is saved.
    pub last: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    // A browser offers Off and Four: Two draws Off there, Four and Off draw as asked.
    #[test]
    fn multisampling_is_the_most_offered_that_is_no_more() {
        use Multisampling::{Four, Off, Two};
        let web = [Off, Four];
        assert_eq!([Off, Two, Four].map(|m| m.within(&web)), [Off, Off, Four]);
        assert_eq!(Four.within(&Multisampling::ALL), Four);
        assert_eq!(Four.within(&[Off, Two]), Two);
        assert_eq!(Two.within(&[]), Off);
    }

    fn black(falloff: Option<Falloff>) -> Tint {
        Tint {
            clip: Rect {
                min: [0.0; 2],
                max: [200.0, 100.0],
            },
            color: [0.0, 0.0, 0.0, 0.8],
            falloff,
        }
    }

    const CORNERS: [[f32; 2]; 4] = [[0.0, 0.0], [200.0, 0.0], [0.0, 100.0], [200.0, 100.0]];

    #[test]
    fn a_flat_tint_is_its_alpha_everywhere() {
        let tint = black(None);
        for at in [[100.0, 50.0], [0.0, 0.0], [-40.0, 300.0]] {
            assert_eq!(tint.opacity(at), 0.8);
        }
    }

    /// The vignette (design 4.19): its centre the clip's, its radius the half size × √2, so
    /// the ellipse passes through the corners.
    #[test]
    fn a_vignette_is_clear_inside_and_full_at_the_corners() {
        let vignette = Falloff {
            center: [100.0, 50.0],
            radius: [100.0, 50.0].map(|half| half * std::f32::consts::SQRT_2),
            inner: 0.5,
            ends: [0.0, 1.0],
        };
        let tint = black(Some(vignette));
        assert_eq!(tint.opacity([100.0, 50.0]), 0.0);
        // Within the inner ellipse, still clear.
        assert_eq!(tint.opacity([130.0, 60.0]), 0.0);
        for corner in CORNERS {
            assert!((tint.opacity(corner) - 0.8).abs() < 1e-5, "{corner:?}");
        }
        // Rising in between, the same at the same share of the way on either axis.
        let (along, down) = (tint.opacity([200.0, 50.0]), tint.opacity([100.0, 100.0]));
        assert!(along > 0.0 && along < 0.8, "{along}");
        assert!((along - down).abs() < 1e-6, "{along} {down}");

        // `ends` [1, 0]: the reverse, a flash about the centre.
        let flash = black(Some(Falloff {
            ends: [1.0, 0.0],
            ..vignette
        }));
        assert_eq!(flash.opacity([100.0, 50.0]), 0.8);
        for corner in CORNERS {
            assert!(flash.opacity(corner).abs() < 1e-5, "{corner:?}");
        }
        assert!((flash.opacity([200.0, 50.0]) - (0.8 - along)).abs() < 1e-6);
    }

    #[test]
    fn an_inner_of_one_is_a_hard_edge() {
        let tint = black(Some(Falloff {
            center: [0.0; 2],
            radius: [10.0; 2],
            inner: 1.0,
            ends: [0.0, 1.0],
        }));
        assert_eq!(tint.opacity([9.99, 0.0]), 0.0);
        assert_eq!(tint.opacity([10.0, 0.0]), 0.0);
        assert_eq!(tint.opacity([10.01, 0.0]), 0.8);
    }

    fn warp(sway: Sway, rings: Vec<Ring>) -> Warp {
        Warp {
            clip: Rect {
                min: [10.0, 20.0],
                max: [210.0, 120.0],
            },
            sway,
            rings,
        }
    }

    #[test]
    fn nothing_moves_outside_the_clip_or_with_nothing_set() {
        let sway = Sway {
            amplitude: [2.0, 1.0],
            phase: 1.0,
            wavelength: 0.0,
        };
        let w = warp(sway, Vec::new());
        for at in [[9.5, 50.0], [210.5, 50.0], [50.0, 19.5], [50.0, 120.5]] {
            assert_eq!(w.displacement(at), [0.0; 2], "{at:?}");
            assert_eq!(w.source(at), at);
        }
        let still = warp(Sway::default(), Vec::new());
        for at in [[10.5, 20.5], [100.5, 70.5], [209.5, 119.5]] {
            assert_eq!(still.displacement(at), [0.0; 2]);
            assert_eq!(still.source(at), at);
        }
    }

    /// With no wavelength the clip moves as one, on the ellipse of its amplitudes; with one,
    /// a row a whole wavelength down moves as the first, half of one down the other way.
    #[test]
    fn a_sway_moves_the_clip_as_one_or_as_a_wave() {
        let half_pi = std::f32::consts::FRAC_PI_2;
        let one = warp(
            Sway {
                amplitude: [2.0, 1.0],
                phase: half_pi,
                wavelength: 0.0,
            },
            Vec::new(),
        );
        for at in [[10.5, 20.5], [100.5, 70.5], [209.5, 119.5]] {
            let [x, y] = one.displacement(at);
            assert!((x - 2.0).abs() < 1e-6 && y.abs() < 1e-6, "{at:?}: {x} {y}");
            let [sx, sy] = one.source(at);
            assert!(
                (sx - (at[0] - x)).abs() < 1e-5 || sx == 10.5,
                "{at:?}: {sx}"
            );
            assert!((sy - (at[1] - y)).abs() < 1e-5, "{at:?}: {sy}");
        }
        let wave = warp(
            Sway {
                amplitude: [1.5, 0.0],
                phase: half_pi,
                wavelength: 40.0,
            },
            Vec::new(),
        );
        let row = |y: f32| wave.displacement([50.5, 20.0 + y])[0];
        assert!((row(0.0) - 1.5).abs() < 1e-5);
        assert!((row(40.0) - 1.5).abs() < 1e-4);
        assert!((row(20.0) + 1.5).abs() < 1e-4);
        assert!(row(10.0).abs() < 1e-4);
    }

    /// A ring pushes outward along its radius, most at its middle, nothing a width or more
    /// away; a negative strength pulls inward; past [`MAX_RINGS`] a ring is not drawn.
    #[test]
    fn a_ring_pushes_along_its_radius_within_its_width() {
        let ring = Ring {
            center: [100.0, 70.0],
            radius: 30.0,
            width: 4.0,
            strength: 2.0,
        };
        let w = warp(Sway::default(), vec![ring]);
        let [x, y] = w.displacement([130.0, 70.0]);
        assert!((x - 2.0).abs() < 1e-6 && y == 0.0, "{x} {y}");
        let [x, y] = w.displacement([100.0, 100.0]);
        assert!(x == 0.0 && (y - 2.0).abs() < 1e-6, "{x} {y}");
        let [x, _] = w.displacement([132.0, 70.0]);
        assert!((x - 2.0 * 0.75 * 0.75).abs() < 1e-6, "{x}");
        for at in [[134.0, 70.0], [126.0, 70.0], [100.0, 70.0], [150.0, 70.0]] {
            assert_eq!(w.displacement(at), [0.0; 2], "{at:?}");
        }
        let pull = warp(
            Sway::default(),
            vec![Ring {
                strength: -2.0,
                ..ring
            }],
        );
        assert!((pull.displacement([130.0, 70.0])[0] + 2.0).abs() < 1e-6);
        let mut rings = vec![Ring::default(); MAX_RINGS];
        rings.push(ring);
        assert_eq!(
            warp(Sway::default(), rings).displacement([130.0, 70.0]),
            [0.0; 2]
        );
    }
}
