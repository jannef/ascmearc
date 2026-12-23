//! Temples by faith (docs/dev/character.md "Faiths, altars, and the rite"): a temple's speaker names the church it serves
//! (its dialogue's `faith`), and besides the band rule ([`World::scorns`]) it turns away a player
//! whose faith is answered by the other face: the Mynster's sister greets a cultist of the Dark
//! coldly whatever their band, and serves a dwarf of the Spark as one of the Light. Only the
//! greeting changes: quests, services, and prices are the same for everyone.

use crate::content::{Dialogue, Face};
use crate::world::World;

impl World {
    /// The face of the church a speaker of `d` serves, when it turns the player away for their
    /// faith: the player's faith is answered by the other face. `None` for a speaker of no
    /// church, a church with no face, or a player whose faith has none (or who has no faith).
    pub(in crate::world) fn faith_scorns(&self, d: &Dialogue) -> Option<Face> {
        let church = self.content.faith(d.faith?).face?;
        let player = self.state.player().prayer_face(&self.content)?;
        (player != church).then_some(church)
    }
}
