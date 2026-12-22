//! How things look, where only the client asks (`assets/data/looks/`): the title and the death
//! scene, how often a window draws, the view's sway, shape light, and how fire is drawn. Core
//! leaves the folder unread, so a change to it keeps every save; the files name core's ids.

mod death_scene;
mod fire_look;
mod pace;
mod shape_light;
mod sway;
mod title;

pub use death_scene::DeathScene;
pub use fire_look::FireLook;
pub use pace::FramePace;
pub use shape_light::ShapeLight;
#[cfg(test)]
pub use sway::{Reel, Waver};
pub use sway::{SwayMotion, ViewSway};
pub use title::{
    Brush as TitleBrush, Canvas as TitleCanvas, CloudLayer, Flash as TitleFlash,
    Frost as TitleFrost, Lava as TitleLava, Ridge as TitleRidge, TitleLight, TitleScene,
};

use ascmearc_core::content::{Content, ContentError, ContentFiles};
use std::collections::BTreeMap;

/// The files of `data/looks/`, read and checked.
#[derive(Clone, Debug)]
pub struct Looks {
    pub title: TitleScene,
    pub pace: FramePace,
    pub sway: ViewSway,
    pub shape_light: ShapeLight,
    pub fire: FireLook,
}

impl Looks {
    /// The looks of `files`, whose content is loaded: each file is there, and no other is (but a
    /// `README.toml`, the authors' notes).
    pub fn load(files: &ContentFiles, content: &Content) -> Result<Self, ContentError> {
        let mut texts: BTreeMap<&str, &str> = (files.table("looks"))
            .filter(|(path, _)| !path.ends_with("/README.toml"))
            .collect();
        let load = || {
            let mut one = |path: &'static str| match texts.remove(path) {
                Some(text) => Ok((path, text)),
                None => Err(ContentError::new(path, "file is missing")),
            };
            let looks = Self {
                title: one("data/looks/title.toml")
                    .and_then(|(p, t)| title::parse(p, t, content))?,
                pace: one("data/looks/pace.toml").and_then(|(p, t)| pace::parse(p, t))?,
                sway: one("data/looks/sway.toml").and_then(|(p, t)| sway::parse(p, t))?,
                shape_light: one("data/looks/shape_light.toml")
                    .and_then(|(p, t)| shape_light::parse(p, t))?,
                fire: one("data/looks/fire_look.toml").and_then(|(p, t)| fire_look::parse(p, t))?,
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

    /// Every glyph the looks draw with beside the content's own.
    pub fn glyphs(&self) -> impl Iterator<Item = char> {
        (self.title.glyphs().into_iter()).chain(self.fire.dab_glyphs.chars())
    }
}
