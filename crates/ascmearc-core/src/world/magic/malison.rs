//! The tithe, a fiend familiar's (docs/design/class-witch.md §3; #905, #3104): a creature that
//! dies under a hex the player laid (an effect whose status is one of
//! [`crate::content::Content::hex_statuses`] and whose giver is the player), of any cause and by
//! anyone's hand, pays the player, while their familiar of a tier with a `tithe`
//! (`familiars.toml`, tier 3) lives, the dead creature's level divided by that `tithe` in mana,
//! at least 1, never past their maximum. No range and no line of sight: the hex is the tether.
//! The one caller is `World::dies` (fight.rs), for a creature's death, before the creature
//! leaves the world. The greater familiar's bite is `familiar.rs::familiar_bite`. No draw, no
//! saved state.

use crate::world::{ActorId, World, familiar_powers};

impl World {
    /// Creature `slain` is dying: if it is under a hex of the player's and the player's familiar
    /// of a tithing tier lives, their mana rises by its level / the tier's `tithe` (at least 1,
    /// to their maximum), and "The hex comes home." waits in the news when it rose at all.
    pub(in crate::world) fn hex_tithe(&mut self, slain: ActorId) {
        let player = self.state.player;
        if slain == player {
            return;
        }
        let (Some(me), Some(dead)) = (
            self.state.actors.get(&player),
            self.state.actors.get(&slain),
        ) else {
            return;
        };
        let Some(per_levels) = familiar_powers(&self.state, &self.content).tithe else {
            return;
        };
        if self.familiar().is_none() {
            return;
        }
        let hexes = self.content.hex_statuses();
        let hexed =
            (dead.effects.iter()).any(|e| e.by == Some(player) && hexes.contains(&e.status));
        if !hexed {
            return;
        }
        let level = u32::from(self.content.creature(dead.true_type()).level);
        let paid = (level / u32::from(per_levels.max(1))).max(1);
        let max = me.max_mana();
        let before = me.mana;
        let after = before.max(
            before
                .saturating_add(i32::try_from(paid).unwrap_or(i32::MAX))
                .min(max),
        );
        if after > before {
            self.player_mut().mana = after;
            self.action
                .news
                .push(crate::msg::magic::HEX_COMES_HOME.into());
        }
    }
}
