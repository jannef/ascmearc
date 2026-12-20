//! A spell's flash (#2281): a spell of a type that names a `flash` light (`[types]` in
//! `data/spells.toml`; lightning and fire) lights every cell it reaches, and its caster's, for
//! the rest of that turn.
//!
//! - **Made** by the one casting code of each shape ([`World::flash`]: `spell.rs`'s
//!   [`World::cast_bolt`], [`World::cast_burst_reaching`], [`World::cast_cone`], and
//!   `cast.rs::cast_single`'s flight), so a spell, a scroll, a wand, a trap, a creature's cast, and
//!   a breath flash alike; what draws its own spell event elsewhere calls it too, keyed by its
//!   own damage type (a reflected or forked flight, an arc or conduction, Blaze, the rise by
//!   fire, the hexes): each cell becomes a light source of the preset in
//!   `LevelState::flashes`, which `light/cache.rs` lists among the level's sources (key tag
//!   `FLASH`). A cell flashed twice keeps the first light.
//! - **Its light is any light's**: walls block it, a darkness and a douser put it out, the
//!   perception sees by it (what it shows goes into memory; a creature in it is seen), creatures
//!   see by it (a caster in the dark is lit for everyone in sight), and a light-blind eye on a
//!   flashed cell is dazzled (`world/turn/glare.rs`).
//! - **Gone when the player's next action begins** ([`World::take_flashes`], from `World::apply`
//!   and each turn of a long action, `rest.rs::keep_at`): creatures acting later in the turn of
//!   the cast, and the perception that ends it, see by it; the action after does not. An action
//!   that takes no time, or is refused, or a long action that ran no turn, gives them back
//!   ([`World::give_back_flashes`]): no turn has passed. A turn of a long action that leaves a
//!   flash is perceived at once, and one the player sees within `stop_within` stops it
//!   (`rest.rs::keep_at`).
//!
//! No draw. Saved with the level, so a load between the cast and the next action perceives what
//! was saved.

use crate::content::{DamageTypeId, LightId};
use crate::geom::Pos;
use crate::world::World;
use std::collections::BTreeMap;

/// Every level's flashes, taken out by [`World::take_flashes`]: by level id.
pub(in crate::world) type Flashes = Vec<(String, BTreeMap<Pos, LightId>)>;

impl World {
    /// A spell of damage type `kind` reached `cells` from `origin` (its caster's cell, a trap's):
    /// if its type flashes, each of them and the origin is lit until the player's next action
    /// (module docs).
    pub(in crate::world) fn flash(
        &mut self,
        kind: Option<DamageTypeId>,
        origin: Pos,
        cells: &[Pos],
    ) {
        let Some(light) = self.content.spell_type(kind).and_then(|t| t.flash) else {
            return;
        };
        let level = self.state.current_mut();
        // None on a frozen chunk of a world (`docs/design/continuous-world.md` §5.4).
        let focus = level.focus_bound();
        let cells = std::iter::once(&origin).chain(cells);
        for &p in cells.filter(|p| focus.is_none_or(|f| f.contains(**p))) {
            level.flashes.entry(p).or_insert(light);
            self.counts.perceivable += 1;
        }
    }

    /// The player's next action begins: every level's flashes go out, kept for
    /// [`World::give_back_flashes`].
    pub(in crate::world) fn take_flashes(&mut self) -> Flashes {
        (self.state.levels.iter_mut())
            .filter(|(_, level)| !level.flashes.is_empty())
            .map(|(id, level)| (id.clone(), std::mem::take(&mut level.flashes)))
            .collect()
    }

    /// The action took no time: the flashes `taken` shine again, with any it made.
    pub(in crate::world) fn give_back_flashes(&mut self, taken: Flashes) {
        for (id, mut flashes) in taken {
            if let Some(level) = self.state.levels.get_mut(&id) {
                // The taken ones came first: they keep their light (module docs).
                for (p, light) in std::mem::take(&mut level.flashes) {
                    flashes.entry(p).or_insert(light);
                }
                level.flashes = flashes;
            }
        }
    }
}
