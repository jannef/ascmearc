//! Who keeps a shop (the trait `shopkeeper`) keeps pace with the player: its own level follows the
//! highest level the player has reached (`data/shops.toml` `[keeper] pace`), and so do its arms
//! (`kit`), as it is made and at every level-up wherever it stands, never lowered. So one met long
//! ago, or of a town left long ago, is as strong as one met now, whatever turns it hostile and
//! whenever.

use crate::action::Positions;
use crate::content::{Content, Trait};
use crate::equipment;
use crate::world::{Actor, World, WorldState};

/// Shopkeeper `actor` rises as the player's highest `level` asks, and arms itself as its trade can
/// pay for by then. Nothing for anyone else.
pub fn keep_pace(actor: &mut Actor, content: &Content, level: u8) {
    if !actor.is(Trait::Shopkeeper) {
        return;
    }
    let keeper = &content.shops().keeper;
    actor.grow_to(content, keeper.level(level));
    let kit = keeper.kit(level);
    let worn = Positions::of(actor.equipment().items().map(|(_, item)| item));
    let wears = |piece| worn.iter().any(|i| actor.inventory[i].same_goods(piece));
    if kit.iter().all(wears) {
        return;
    }
    let mut edit = actor.edit(content);
    let pack = &mut edit.inventory;
    pack.remove(&worn, content);
    for stack in kit {
        let slot = equipment::free_slot(content, pack.equipment(), stack.object);
        let slot = slot.expect("a kit is checked as it loads");
        let at = pack.push(stack.clone(), content);
        pack.put_on(
            &equipment::slots_taken(content, stack.object, slot),
            at,
            content,
        );
    }
}

impl WorldState {
    /// The highest level the player has reached.
    pub(in crate::world) fn highest_level(&self) -> u8 {
        self.player().own_level.max(self.player().rare().peak)
    }
}

impl World {
    /// The player's level changed: every shopkeeper of every level keeps pace.
    pub(in crate::world) fn pace_keepers(&mut self) {
        let level = self.state.highest_level();
        for actor in self.state.actors.values_mut() {
            keep_pace(actor, &self.content, level);
        }
    }
}
