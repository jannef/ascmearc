//! The gods' gifts (`docs/dev/character.md` "Piety and the gods' gifts"; the priest and paladin design §3): a faith's
//! `gifts` (`content/faith.rs`) are talents its god gives the player of that faith who reaches a
//! band of piety with it.
//!
//! - **The one hook**: `World::set_piety` (`piety.rs`) on a rise with the player's own faith,
//!   and the dev action `piety:N` (`set_piety_dev`), call [`World::give_gifts`] with the band
//!   reached: every gift of that band or a lower one that the player does not hold is given, as
//!   a pick is ([`class::hand_out`]), and said with the class's "You gain ..." line.
//! - **Kept**: nothing takes a gift back. A score that falls leaves every talent given, as the
//!   class's table does (`spec/12-character.md`).
//! - **Sided**: a gift of a side the player does not lean to is held but dormant, as any sided
//!   talent is (`TalentDef::held_for`), and its line is not said.

use crate::content::{FaithId, PietyRules, Standing};
use crate::lang::Msg;
use crate::msg;
use crate::world::World;
use crate::world::classes::class;

impl World {
    /// Gives the player every gift of `faith`'s god at standing `reached` or below that they do
    /// not hold yet, in file order, each said as a note (none for a dormant one).
    pub(in crate::world) fn give_gifts(&mut self, faith: FaithId, reached: Standing) {
        let content = self.content.clone();
        let level = self.player_level();
        let book = content.talents();
        for gift in &content.faith(faith).gifts {
            if PietyRules::rises(reached, gift.standing) {
                continue;
            }
            let Some(id) = book.id(&gift.talent) else {
                continue;
            };
            let def = book.get(id);
            if self.state.player().rare().talents.holds(&def.id, None) {
                continue;
            }
            let player = self.player_mut();
            player.take_talent(&content, &def.id, None);
            class::hand_out(&content, player, def, level);
            self.take_up_skills(def.effects.iter().cloned());
            if def.held_for(self.state.player()) {
                let gain =
                    Msg::new(msg::classes::GAIN_TALENT).role("talent", content.talent_phrase(id));
                self.action.notes.push(gain);
            }
        }
    }
}
