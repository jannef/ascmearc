//! What the client's tests share.

use ascmearc_core::content::Content;
use ascmearc_core::{Action, World};
use std::sync::{Arc, LazyLock};

/// The built-in content, loaded once for all the tests that share it.
pub(crate) fn content() -> Arc<Content> {
    static CONTENT: LazyLock<Arc<Content>> =
        LazyLock::new(|| Arc::new(ascmearc_assets::content().expect("the built-in content loads")));
    CONTENT.clone()
}

/// A run of the arena that ended in death: the player bleeds out, unseen in the dark corner,
/// with no fight waited out (#2931; as `ui/screens.rs`'s `pip_dead`).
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
