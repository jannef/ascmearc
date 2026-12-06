//! The familiar spells (`docs/dev/familiar.md`): a spell of `kind = "summon"` with `effect = {
//! familiar = { tier = N } }` calls the caster's familiar (`world/allies/familiar.rs`), one at a
//! time, a higher tier mightier.
//!
//! **The cast** ([`World::cast_familiar`], the summon arm of `cast.rs::perform`, after the cast
//! path's own refusals):
//!
//! - refused, with no time and no mana, without `data/familiars.toml` or `data/allies.toml`
//!   ("Nothing answers your call."), and while a familiar of this tier or a higher lives,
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
use crate::msg;
use crate::rng::draw;
use crate::world::World;

impl World {
    /// The player's familiar spell `cast` (module docs); whether it went off.
    pub(super) fn cast_familiar(&mut self, cast: &Cast<'_>, events: &mut Vec<Event>) -> bool {
        let content = self.content.clone();
        let Some(tier) = cast.def.effect.familiar else {
            return false;
        };
        let Some(rules) = content.familiars().filter(|_| content.allies().is_some()) else {
            self.say(msg::magic::NOTHING_ANSWERS);
            return false;
        };
        let remembered = (self.state.character.as_ref()).and_then(|c| c.familiar.clone());
        // While one lives it is the one remembered (`make_familiar`).
        let alive = self.familiar();
        if alive.is_some() && remembered.as_ref().is_some_and(|r| r.tier >= tier) {
            self.say(msg::allies::FAMILIAR_LIVES);
            return false;
        }
        if !self.pay_cast(cast) {
            return true;
        }
        self.say_cast_message(cast.def);
        self.sound_at(cast.def.look.noise, self.player_pos());
        if let Some(id) = alive {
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
                let race = self.lineage_spec().map(|spec| spec.race);
                let list = (rules.tier(tier))
                    .and_then(|t| race.and_then(|r| t.list_of(&r).map(<[_]>::to_vec)));
                list.and_then(|list| {
                    let mut rng = draw!(self, "familiar/draw/player");
                    let at = rng.below(u32::try_from(list.len()).unwrap_or(u32::MAX));
                    list.get(at as usize).map(|&c| (c, None))
                })
            }
        };
        let (Some((creature, returning)), Some(at)) = (coming, self.familiar_cell()) else {
            self.say(msg::allies::NOTHING_COMES);
            return true;
        };
        if returning.is_none() {
            self.say(msg::allies::SOMETHING_COMES);
        }
        let rung = {
            let (by, player) = (cast.cast_by(), self.state.player());
            let mods = player.spell_mods_in_style_by(&content, cast.def, by);
            player.spell_rung(&content, cast.def, by, &mods)
        };
        self.make_familiar((creature, tier, rung), at, returning, events);
        self.spell_landed(cast, player, true);
        true
    }
}
