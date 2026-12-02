//! The element gifts that are more than one read at a hook (the talents of
//! the `stars` tree): Fire's active, **Blaze**, used from the abilities menu's Birth sign group
//! ([`crate::ability::Ability::Sign`]) as [`Action::Gift`] (`use:blaze`), dispatched with the
//! other actives by `World::use_gift` in `gifts.rs`. The passive gifts
//! (Kindled's lantern, Forge-born's marks, Tidal's mana) are one read each where their rule
//! lives: `WorldState::lantern_light`, `OffenceMods::marks`, `World::mana_rate`.
//!
//! Blaze is a burst of flame around the player, cast with the scrolls' shared burst code
//! ([`crate::world::magic::spell::burst_cells`], [`World::spell_hurts`], [`World::shock`]): one gameplay roll
//! of its damage for every creature it reaches but the player (each takes it whole: a burst of
//! radius 1 is all edge), the ice it reaches melted, a fire on every walkable cell it reaches
//! but the player's (as a burning missile's where it lands: light for a while, then gone), then
//! its cooldown status. Refused, taking no time, without the gift, while the cooldown lasts, and
//! on the overworld.
//!
//! [`Action::Gift`]: crate::action::Action::Gift

use crate::action::{Event, SpellShape};
use crate::content::SignActive;
use crate::damage::Damage;
use crate::dice::Dice;
use crate::geom::Pos;
use crate::ice::Shock;
use crate::msg;
use crate::rng::draw;
use crate::world::combat::fight::Words;
use crate::world::magic::spell::{Caster, burst_cells};
use crate::world::{ActorId, Spent, World};
use std::collections::BTreeSet;

impl World {
    /// Blaze (module docs): flames burst from the player, for the time of a `cast`.
    pub(super) fn blaze(&mut self, events: &mut Vec<Event>) -> Spent {
        let content = self.content.clone();
        let player = self.state.player;
        let mods = self.state.player().talent_mods(&content).into_owned();
        let Some(mut blaze) = mods.sign.blaze else {
            return Spent::Nothing;
        };
        // Wildfire (a Fire-born's pick): hotter, and farther.
        if let Some((radius, damage)) = mods.sign.wildfire {
            (blaze.radius, blaze.damage) = (radius, damage);
        }
        // In Fire's season, a die more (`flavour.rs`).
        let more = self.in_season(player, "blaze");
        if more > 0 && blaze.damage.count() > 0 {
            let die = Dice::of(more.unsigned_abs(), blaze.damage.sides());
            blaze.damage = blaze.damage.and(die);
        }
        if !self.can_loose_here() {
            return Spent::Nothing;
        }
        let price = self.price_of(player, SignActive::Blaze.cost());
        let here = self.player_pos();
        let level = self.state.current();
        let opaque = |p: Pos| p != here && level.is_opaque(&content, p);
        let cells = burst_cells(here, blaze.radius, opaque);
        self.say(msg::character::FLAMES_BURST);
        // Its fire flashes as a spell's (`world/magic/flash.rs`).
        self.flash(blaze.kind, here, &cells);
        let mut made = vec![Event::Spell {
            effect: blaze.spell.clone(),
            origin: here,
            shape: SpellShape::Burst {
                center: here,
                radius: blaze.radius,
            },
            cells: cells.clone(),
            cast: None,
        }];
        let roll = blaze
            .damage
            .roll(&mut draw!(self, "element_gifts/blaze/player"));
        let reached: BTreeSet<Pos> = cells.iter().copied().collect();
        let on = self.state.current_level.clone();
        let caught: Vec<ActorId> = (self.state.actors.values())
            .filter(|a| a.id != player && a.level == on && reached.contains(&a.pos))
            .map(|a| a.id)
            .collect();
        for id in caught {
            let damage = Damage::new(roll, blaze.kind);
            self.spell_hurts(Caster::Actor(player), id, (here, false), damage, &mut made);
        }
        self.shock(here, blaze.radius, Shock::Heat, &mut made);
        self.kindle(&cells, here, blaze.fire, blaze.burns);
        let noun = content.sign_noun_phrase(SignActive::Blaze);
        let words = Words::of_kind_or_burns(noun, blaze.kind, &content);
        self.say_spell(words, made, events);
        if self.state.death.is_none() {
            self.gift_cooldown(blaze.cooldown, 1, events);
        }
        Spent::Turn(price)
    }

    /// Fires on `cells` but `here` (Blaze's).
    fn kindle(&mut self, cells: &[Pos], here: Pos, light: crate::content::LightId, seconds: u32) {
        for &p in cells.iter().filter(|&&p| p != here) {
            self.lay_fire(p, light, seconds);
        }
    }
}
