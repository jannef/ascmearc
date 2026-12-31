// Copyright © 2026 Janne Lê Forsell. Part of Ascmearc: https://github.com/jannef/ascmearc
// Licensed under the GNU General Public License, version 3 only, with additional terms under
// its section 7(b): see LICENSE and NOTICE in this crate's directory.
//! Ascmearc's engine seam: what a host hands the client each frame ([`InputEvent`]) and what
//! the client hands back ([`Frame`]) (`docs/dev/client.md` has the whole picture).
//!
//! **It depends on nothing but `std`**: no `ascmearc-simulation`, no other crate (its `Cargo.toml`
//! has no dependencies). The client depends on it and names it as `crate::frontend`, a
//! re-export; the engine's other crates depend on it, each for its part: the loop every host
//! shares (`ascmearc-pump`), the renderer (`ascmearc-render`), the sound (`ascmearc-audio`),
//! and the window and the page (`ascmearc-host`).

pub mod audio;
pub mod frame;
pub mod input;
pub mod layers;
pub mod particles;
pub mod picture;
pub mod quads;
pub mod together;

pub use audio::{
    Audio, AudioParams, BUS_ALERTS, BUS_AMBIENCE, BUS_COMBAT, BUS_INTERFACE, BUS_MAGIC, BUS_MUSIC,
    BUS_WORLD, BUSES, Buffer, BufferMaker, Mark, MixParams, Play, RenderAhead, SoundSet, Speakers,
    Step, Stream, StreamCommand, StreamMaker,
};
pub use frame::{
    CaptureRequest, EXPOSURE_SETTLES, Falloff, Frame, Frost, Haze, MAX_RINGS, Multisampling, Post,
    Rect, Ring, Sway, Tint, Warp,
};
pub use input::{
    ButtonState, FILL_PROBE, GpuInfo, GpuKind, InputEvent, Key, KeyCode, KeyInput, PointerButton,
    WheelDelta,
};
pub use layers::{
    AIR_WEATHER, Atlas, BURN_LOOKS, Bitmap, Burn, BurnField, BurnLook, BurnParams, CAST_DROP,
    CAST_JOIN, Casters, Cells, CloudShadows, Console, ConsoleParams, CreatureShadows,
    FIELD_LIGHT_SCALE, Flicker, GRID_ANIMS, GROUND_PROFILES, GridAnim, GridAnims, HIDDEN, Light,
    LightCells, LightEase, LightMode, LightParams, MAP_SPAN_MOST, MAX_LIGHTS, MapTexel, PointLight,
    SDF_EDGE, SDF_RANGE, SHEEN_LOOK, SkyShadow, Solid, TILTED_ALPHA, air_word, creature_byte,
    field_light_bytes,
};
pub use particles::{CellMask, EmitterRow, KindRow, ParticleDraw, ParticleParams, Particles};
pub use picture::{PICTURE_TINTS, Picture, PictureParams};
pub use quads::{
    CURVE_PULSE, CURVE_STILL, CURVE_WAVE, FreeGlyphParams, FreeGlyphs, GLYPH_BREATH, GLYPH_CRISP,
    GLYPH_CYCLE, GLYPH_GLOW, GLYPH_LIGHT, GLYPH_LIT, GLYPH_LOOKS, GLYPH_MORPH, GLYPH_SHAPED,
    GLYPH_SHIMMER, GLYPH_SKY, GLYPH_SWAY, Glow, GlowAtlas, GlowInstance, GlowParams, GlyphInstance,
    GlyphLook,
};

pub use together::{GLIDE, LEVEL, Together, of_part};

#[cfg(test)]
mod tests {
    /// docs/design/music.md §11.1: the streams' commands are plain data, so a frame keeps its
    /// derives, and two loads are equal when their bytes are.
    #[test]
    fn a_frame_with_stream_commands_keeps_its_derives() {
        fn derives<T: Clone + std::fmt::Debug + Default + PartialEq + Send + 'static>() {}
        derives::<super::Frame>();
        let load = |bytes: Vec<u8>| super::StreamCommand::Load {
            piece: 1,
            kind: 2,
            bytes: bytes.into(),
        };
        let mut frame = super::Frame::default();
        frame.audio.streams = vec![
            load(vec![1, 2, 3]),
            super::StreamCommand::Play {
                slot: 0,
                piece: 1,
                bus: super::BUS_MUSIC,
                gain: 1.0,
                fade: 0.0,
                at: None,
            },
        ];
        let copy = frame.clone();
        assert_eq!(copy, frame);
        frame.audio.streams[0] = load(vec![1, 2, 4]);
        assert_ne!(copy, frame);
    }
}
