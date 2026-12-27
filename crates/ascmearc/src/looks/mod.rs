//! How things look, where only the client asks (`assets/data/looks/`): the title and the death
//! scene, particles, spell effects, how glyphs move and glow, the air, how often a window draws,
//! the view's sway, shape light, and how fire is drawn. Core leaves the folder unread, so a change
//! to it keeps every save; the files name core's ids.

mod air_glow;
mod anim;
mod death_scene;
mod effect;
mod fire_look;
mod pace;
pub(crate) mod particles;
mod shape_light;
mod spell_glow;
mod sway;
mod title;

pub use air_glow::AirGlow;
pub use anim::{Anims, GlyphAnim};
pub use death_scene::DeathScene;
pub use effect::{Afterglow, Afterimage, EffectLook, FILL_GLYPH, MAX_DARKEN, Shake};
pub use fire_look::FireLook;
pub use pace::FramePace;
pub use particles::{
    DrawnLight, GlyphPick, GraphicsQuality, Lean, MaskSet, ParticleKind, ParticleKindId,
    ParticleLayer, ParticleLimits, ParticleTrigger, Particles, Placement, PlacementWhen,
    QualityLimits, Source, Sun,
};
pub use shape_light::ShapeLight;
pub use spell_glow::{SpellGlow, school_index};
#[cfg(test)]
pub use sway::{Reel, Waver};
pub use sway::{SwayMotion, ViewSway};
pub use title::{
    Brush as TitleBrush, Canvas as TitleCanvas, CloudLayer, Flash as TitleFlash,
    Frost as TitleFrost, Haze as TitleHaze, Lava as TitleLava, Ridge as TitleRidge, TitleLight,
    TitleScene,
};

use ascmearc_simulation::content::{Content, ContentError, ContentFiles};
use std::collections::BTreeMap;

/// The files of `data/looks/`, read and checked.
#[derive(Clone, Debug)]
pub struct Looks {
    pub title: TitleScene,
    pub pace: FramePace,
    pub sway: ViewSway,
    pub shape_light: ShapeLight,
    pub fire: FireLook,
    pub particles: Particles,
    /// The kind of the puff where a missile comes down or strikes, which the client places itself.
    pub missile_puff: ParticleKindId,
    /// Each spell effect's look, in the content's order.
    pub effects: Vec<EffectLook>,
    pub anims: Anims,
    pub air_glow: AirGlow,
    pub spell_glow: SpellGlow,
}

impl Looks {
    /// The looks of `files`, whose content is loaded: each file is there, and no other is (but a
    /// `README.toml`, the authors' notes).
    pub fn load(files: &ContentFiles, content: &Content) -> Result<Self, ContentError> {
        let mut texts: BTreeMap<&str, &str> = (files.table("looks"))
            .filter(|(path, _)| !path.ends_with("/README.toml"))
            .collect();
        for (path, _) in files.table(particles::TABLE) {
            texts.remove(path);
        }
        let load = || {
            let mut one = |path: &'static str| match texts.remove(path) {
                Some(text) => Ok((path, text)),
                None => Err(ContentError::new(path, "file is missing")),
            };
            let effects =
                one("data/looks/effects.toml").and_then(|(p, t)| effect::parse(p, t, content))?;
            // The title and the death scene name kinds.
            let particles = particles::load(files, content, &effects)?;
            let looks = Self {
                title: one("data/looks/title.toml")
                    .and_then(|(p, t)| title::parse(p, t, &particles))?,
                pace: one("data/looks/pace.toml").and_then(|(p, t)| pace::parse(p, t))?,
                sway: one("data/looks/sway.toml").and_then(|(p, t)| sway::parse(p, t))?,
                shape_light: one("data/looks/shape_light.toml")
                    .and_then(|(p, t)| shape_light::parse(p, t))?,
                fire: one("data/looks/fire_look.toml").and_then(|(p, t)| fire_look::parse(p, t))?,
                anims: one("data/looks/anim.toml").and_then(|(p, t)| anim::parse(p, t, content))?,
                air_glow: one("data/looks/air_glow.toml")
                    .and_then(|(p, t)| air_glow::parse(p, t, content))?,
                spell_glow: one("data/looks/spell_glow.toml")
                    .and_then(|(p, t)| spell_glow::parse(p, t, content))?,
                missile_puff: particles.missile_puff()?,
                effects,
                particles,
            };
            match texts.first_key_value() {
                Some((path, _)) => Err(ContentError::new(
                    path,
                    "no loader reads this file: is its name or directory misspelt?",
                )),
                None => Ok(looks),
            }
        };
        content.naming(load).map_err(|e| files.blame(e))
    }

    /// The look of the spell effect `id`.
    pub fn effect(&self, id: &str) -> Option<&EffectLook> {
        self.effects.iter().find(|e| e.id == id)
    }

    /// Every glyph the looks draw with beside the content's own.
    pub fn glyphs(&self) -> impl Iterator<Item = char> {
        // Every kind's glyphs, placed in data or not: the client places some itself.
        let kinds = self.particles.kinds().iter();
        (self.title.glyphs().into_iter())
            .chain(self.fire.dab_glyphs.chars())
            .chain(kinds.flat_map(|k| k.glyphs.chars()))
            .chain(self.effects.iter().flat_map(EffectLook::glyphs))
            .chain(self.anims.glyphs())
    }
}
