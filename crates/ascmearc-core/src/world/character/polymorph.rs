//! Permanent polymorph (docs/design/polymorph.md §5, docs/dev/character-creation.md "A change of
//! species"): the player's species changes for good, never undone: to a race (`spec.race`
//! rewritten) or to a creature type (`Character::species`, and `Actor::creature` that type).
//!
//! - **The table**: the new species' racial table (`Content::species`) replaces the old one's:
//!   each stored score moves by the difference of the two adjustments (dice at their average,
//!   rounded half up), within the scores' range, its potential with it; `hp_base` and `mana_base`
//!   by the difference of the tables' `hp` and `mana`, plus half of it for each level gained up to
//!   `hp_level` and `mana_level`; the eyes are the new table's. Hit points keep their share.
//! - **The layers**: the old race's talents go and the new table's come (a type's kin talent);
//!   gifts, boons, and templates stay (`stars::grant`).
//! - **The gear**: what is worn in a slot the new body lacks drops (a body that is not
//!   `sapient` has none), then the heaviest stack until the load is within the carry limit.
//! - Level, experience, skills, talents, spells, faith, and alignment are kept.
//!
//! Its sources are the potion of polymorph and the polymorph trap, each a race drawn at random
//! among those the player is not ([`World::polymorph`]).

use crate::action::Positions;
use crate::content::{SAPIENT, Species};
use crate::lang::{Msg, Phrase};
use crate::msg;
use crate::object;
use crate::rng::draw;
use crate::stats::{PerStat, Stat};
use crate::world::World;
use crate::world::health::form::{adjustment, kept_share};

impl World {
    /// The player becomes a race drawn at random among those they are not (the potion of
    /// polymorph, the polymorph trap: `cause` names the draw). Nothing without a character.
    pub(in crate::world) fn polymorph(&mut self, cause: &str) {
        let content = self.content.clone();
        let Some(character) = self.state.character.as_ref() else {
            return;
        };
        let own = (character.species.is_none()).then_some(character.spec.race.as_str());
        // A lineage (the half-elf) is no race of its own: a race and a template.
        let races: Vec<&str> = (content.races().list.iter())
            .filter(|r| r.lineage.is_none())
            .map(|r| r.id.as_str())
            .filter(|&id| Some(id) != own)
            .collect();
        if races.is_empty() {
            return;
        }
        let race = races[draw!(self, "polymorph/{cause}/player").index(races.len())];
        self.change_species(Species::Race(race));
    }

    /// The player's species becomes `species` for good (module docs), said once. Nothing
    /// without a character, nor for a species without a table.
    pub(in crate::world) fn change_species(&mut self, species: Species<'_>) {
        let content = self.content.clone();
        let (Some(_), Some(new)) = (self.state.character.as_ref(), content.species(species)) else {
            return;
        };
        let old = self.state.species_of(&content, self.state.player());
        let mut delta = PerStat::splat(0);
        for stat in Stat::ALL {
            delta[stat] = adjustment(Some(new), stat) - adjustment(old, stat);
        }
        let rules = content.experience();
        let level = self.player_level();
        let gained = |up_to: u8| i32::from(level.min(up_to).saturating_sub(1));
        let (old_hp, old_mana) = old.map_or((0, 0), |t| (t.hp, t.mana));
        let hp = new.hp - old_hp + (new.hp / 2 - old_hp / 2) * gained(rules.hp_level());
        let mana = new.mana - old_mana + (new.mana / 2 - old_mana / 2) * gained(rules.mana_level());
        let character = self.state.character.as_mut().expect("a character");
        let (own, said) = match species {
            Species::Race(id) => {
                character.spec.race = id.to_string();
                character.species = None;
                let player = content.ids().player.expect("a player creature");
                (player, content.race_phrase(id))
            }
            Species::Type(t) => {
                character.species = Some(t);
                (
                    t,
                    Phrase::id(format!("creature:{}", content.creature(t).id)),
                )
            }
        };
        self.state.vision = new.vision.clone();
        let me = self.player_mut();
        let before = me.max_hp(&content);
        for stat in Stat::ALL {
            me.stats.gift(stat, delta[stat]);
        }
        me.hp_base += hp;
        me.grow_mana_base(&content, mana);
        // Under a form the body stays the form's: only the self beneath it changes, and the
        // form's shift is now from the new table.
        match me.rare_held_mut().and_then(|r| r.underneath.as_mut()) {
            Some(under) => {
                under.creature = own;
                for stat in Stat::ALL {
                    under.shift[stat] -= delta[stat];
                }
            }
            None => me.creature = own,
        }
        let after = me.max_hp(&content);
        me.hp = kept_share(me.hp, before, after);
        self.say(Msg::new(msg::character::SPECIES_CHANGED).role("species", said));
        self.regrant();
        self.shed_unfitting(own);
        self.shed_overload();
        let id = self.state.player;
        self.keep_hp_within_max(id);
        self.keep_mana_within_max(id);
    }

    /// What is worn in a slot the body of type `body` lacks falls to the player's cell: all of
    /// it for a body that is not `sapient`, else what [`World::shed_unworn`] sheds.
    pub(in crate::world) fn shed_unfitting(&mut self, body: crate::content::CreatureId) {
        if self.content.has_tag(body, SAPIENT) {
            self.shed_unworn();
            return;
        }
        let worn: Vec<usize> = {
            let mut items: Vec<usize> = self
                .state
                .player()
                .equipment
                .iter()
                .map(|(_, i)| i)
                .collect();
            items.sort_unstable();
            items.dedup();
            items
        };
        for &item in worn.iter().rev() {
            let what = self.state.player().inventory[item].clone();
            let what = self.lore().title_phrase(&what).owned_by(self.you());
            self.say(Msg::new(msg::items::NO_LONGER_FITS).role("what", what));
        }
        self.drop_stacks(&Positions::of(worn));
    }

    /// While the player carries more than they can, their heaviest stack (the first of equal
    /// ones) falls to their cell, said each.
    fn shed_overload(&mut self) {
        let content = self.content.clone();
        loop {
            let me = self.state.player();
            let load = self.state.load(&content, me);
            if load.carried <= load.limit {
                return;
            }
            let heaviest = (me.inventory.iter().enumerate())
                .map(|(i, s)| (s.weight(&content), i))
                .max_by(|a, b| a.0.cmp(&b.0).then(b.1.cmp(&a.1)));
            let Some((_, item)) = heaviest else {
                return;
            };
            let what = me.inventory[item].clone();
            let what = self.lore().title_phrase(&what).owned_by(self.you());
            self.say(Msg::new(msg::items::TOO_HEAVY_NOW).role("what", what));
            self.drop_stacks(&Positions::of([item]));
        }
    }

    /// The player's stacks at `chosen` fall to their cell, taken off first if worn.
    fn drop_stacks(&mut self, chosen: &Positions) {
        let content = self.content.clone();
        let inventory = self.state.player().inventory.clone();
        let (dropped, kept): (Vec<_>, Vec<_>) =
            (inventory.into_iter().enumerate()).partition(|(i, _)| chosen.contains(*i));
        let unzip = |v: Vec<(usize, object::Stack)>| v.into_iter().map(|(_, s)| s).collect();
        let (dropped, kept): (Vec<_>, Vec<_>) = (unzip(dropped), unzip(kept));
        *self.state.inventory_mut() = kept;
        self.player_mut().equipment.after_removal(chosen);
        let here = self.player_pos();
        let level = self.state.current_mut();
        let mut pile = level.objects_at(here).to_vec();
        object::add_to_pile(&mut pile, &dropped, &content);
        level.set_pile(here, pile);
    }
}
