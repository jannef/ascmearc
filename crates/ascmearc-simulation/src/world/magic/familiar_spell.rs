//! The familiar spells (`docs/dev/creatures.md`): a spell of `kind = "summon"` with `effect = {
//! familiar = { tier = N } }` calls the caster's familiar (`world/allies/familiar.rs`), one at a
//! time, a higher tier mightier.
//!
//! **The cast** ([`World::cast_familiar`], the summon arm of `cast.rs::goes_off`, after the cast
//! path's own refusals):
//!
//! - refused, with no time and no mana, while a familiar of this tier or a higher lives,
//!   wherever it is ("Your familiar lives yet, and no other answers.");
//! - else paid, said (`[spell.cast] message`), and heard (`[spell.cast] noise`); a familiar of a
//!   lower tier alive departs ([`World::familiar_departs`]);
//! - the one the caster remembers (`Character::familiar`) comes back, the same kind and name,
//!   if it is of this tier, with no draw; else one is drawn from the tier's list for the
//!   caster's race (keyed `familiar/draw/player`, one draw) and named;
//! - either way it comes at the rung the cast reaches (`Actor::spell_rung` on the spell's
//!   `count` ladder, a scroll's at its own rungs), which lifts its grade
//!   (`FamiliarRules::lift`);
//! - with no free cell beside the caster (`World::familiar_cell`), or no list for their race,
//!   nothing comes ("Nothing comes."), the mana spent.

use super::cast::Cast;
use crate::action::Event;
use crate::character::RememberedFamiliar;
use crate::content::SpellData;
use crate::lang::Msg;
use crate::msg;
use crate::rng::draw;
use crate::world::World;

impl World {
    /// A familiar spell asks that no familiar of its tier or a higher one lives.
    pub(super) fn may_call_familiar(&self, def: &SpellData) -> Result<(), Msg> {
        let tier = def.effect.familiar.map(|f| f.tier);
        let remembered = (self.state.character.as_ref()).and_then(|c| c.familiar.as_ref());
        // While one lives it is the one remembered (`make_familiar`).
        if self.familiar().is_some() && remembered.is_some_and(|r| Some(r.tier) >= tier) {
            return Err(msg::allies::FAMILIAR_LIVES.into());
        }
        Ok(())
    }

    /// The player's familiar spell `cast` (module docs).
    pub(super) fn cast_familiar(&mut self, cast: &Cast<'_>, events: &mut Vec<Event>) {
        let content = self.content.clone();
        let Some(tier) = cast.def.effect.familiar.map(|f| f.tier) else {
            return;
        };
        let rules = content.familiars();
        let remembered = (self.state.character.as_ref()).and_then(|c| c.familiar.clone());
        self.sound_at(cast.def.look.noise, self.player_pos());
        if let Some(id) = self.familiar() {
            self.familiar_departs(id, events);
        }
        let player = self.state.player;
        let coming = match remembered {
            Some(RememberedFamiliar {
                creature,
                name,
                tier: was,
            }) if was == tier => Some((creature, Some(name))),
            _ => {
                let race = self.lineage();
                let list = (rules.tier(tier))
                    .and_then(|t| race.and_then(|r| t.list_of(r).map(<[_]>::to_vec)));
                list.and_then(|list| {
                    let mut rng = draw!(self, "familiar/draw/player");
                    let at = rng.below(u32::try_from(list.len()).unwrap_or(u32::MAX));
                    list.get(at as usize).map(|&c| (c, None))
                })
            }
        };
        let (Some((creature, returning)), Some(at)) = (coming, self.familiar_cell()) else {
            self.say(msg::allies::NOTHING_COMES);
            return;
        };
        if returning.is_none() {
            self.say(msg::allies::SOMETHING_COMES);
        }
        let rung = {
            let (by, player) = (cast.cast_by(), self.state.player());
            let mods = player.spell_mods_in_style_by(&content, cast.def, by);
            player.spell_rung(cast.def, by, &mods)
        };
        self.make_familiar((creature, tier, rung), at, returning, events);
        self.spell_landed(cast, player, true);
    }
}
