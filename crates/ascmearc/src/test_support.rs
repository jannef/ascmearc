//! What the client's tests share.

use crate::game::GameContent;
use crate::looks::Looks;
use crate::render::atlas::{Font, GlyphAtlas, glyph_set};
use ascmearc_simulation::content::Content;
use ascmearc_simulation::{Action, World};
use std::sync::{Arc, LazyLock};

/// The built-in content, loaded once and shared by every test (it is the UI text's own):
/// `&CONTENT` for a `&Content`, `CONTENT.clone()` for an `Arc`.
pub(crate) use crate::ui::text::BUILTIN as CONTENT;

/// [`CONTENT`] with its looks and sounds and music.
pub(crate) static GAME: LazyLock<GameContent> = LazyLock::new(|| {
    let files = ascmearc_assets::files();
    let (sounds, music) = crate::audio::load(&files, &CONTENT).expect("they load");
    let looks = Looks::load(&files, &CONTENT).expect("they load");
    GameContent(
        CONTENT.clone(),
        Arc::new(sounds),
        Arc::new(music),
        Arc::new(looks),
    )
});

/// The looks of [`GAME`].
pub(crate) static LOOKS: LazyLock<&Looks> = LazyLock::new(|| &GAME.3);

/// A run of the arena that ended in death: the player bleeds out, unseen in the dark corner,
/// with no fight waited out (as `ui/screens.rs`'s `pip_dead`).
pub(crate) fn bled_out(content: Arc<Content>) -> World {
    let mut world = World::new(content, "arena", None).expect("a run");
    for _ in 0..5 {
        world.apply(&Action::Afflict("bleeding".into()));
    }
    for _ in 0..100 {
        if world.death().is_some() {
            break;
        }
        world.apply(&Action::Wait);
    }
    assert!(world.death().is_some(), "bled out");
    world
}

/// A gnome warrior in the showcase, trained far enough in Jewelcraft to set gems, with a cut
/// sapphire and an uncut garnet (its secret closet's) and two swords to set them in.
pub(crate) fn jeweller() -> World {
    let gnome = "gnome,warrior".parse().expect("a character");
    let world = World::with_character(CONTENT.clone(), "showcase", Some(8), Some(&gnome));
    let mut world = world.expect("a run");
    let gems = "goto:17,18 pickup wish:long_sword:1 wish:short_sword:1 \
                xp:300 advance:jewelcraft*2";
    for action in ascmearc_simulation::action::parse_actions(gems).expect("actions") {
        world.apply(&action);
    }
    world
}

/// An atlas with a slot of its own for each glyph of `content`.
pub(crate) fn atlas(content: &Content) -> GlyphAtlas {
    let chars = glyph_set(content.glyphs());
    GlyphAtlas::new(&Font::of(&chars).expect("a font").0, 18.0, &chars)
}
