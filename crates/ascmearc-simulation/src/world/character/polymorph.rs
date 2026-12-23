//! Permanent polymorph (docs/dev/character.md "A change of
//! species"): the player's species changes for good, never undone: to a race (`spec.race`
//! rewritten) or to a creature type (`Character::species`, and `Actor::creature` that type).
//!
//! - **The table**: the new species' racial table (`Content::species`) replaces the old one's:
//!   each stored score moves by the difference of the two adjustments (dice at their average,
//!   rounded half up), within the scores' range, its potential by the difference of the two
//!   races' own (`RaceDef::potential_of`); `hp_base` and `mana_base` by the difference of the
//!   tables' `hp` and `mana`, plus half of it for each level gained up to `hp_level` and
//!   `mana_level`; the eyes are the new table's, and the height is what one born to the race
//!   would have had. Hit points keep their share.
//! - **The layers**: the old race's talents go and the new table's come (a type's kin talent);
//!   gifts, boons, and templates stay (`stars::grant`).
//! - **The gear**: what is worn in a slot the new body lacks drops (a body that is not
//!   `sapient` has none), then the heaviest stack until the load is within the carry limit.
//! - Level, skills, talents, spells, faith, and alignment are kept, and the experience at the
//!   same share of the way to the next level, as the new race counts it.
//! - Every rule that asks the race from then on reads the new one (`Character::table`,
//!   `Character::lineage`).
//!
//! Its sources are the potion of polymorph and the polymorph trap, each a race drawn at random
//! among those the player is not ([`World::polymorph`]).

use crate::action::Positions;
use crate::content::{Content, Species, Trait, data_line};
use crate::lang::{Msg, Phrase};
use crate::msg;
use crate::rng::draw;
use crate::stats::{PerStat, Stat};
use crate::world::World;
use crate::world::health::form::{adjustment, average, kept_share};

/// The races one of `own` may become. A lineage (the half-elf) is no race of its own: a race and
/// a template.
pub(super) fn other_races<'c>(content: &'c Content, own: Option<&str>) -> Vec<&'c str> {
    (content.races().list.iter())
        .filter(|r| r.lineage.is_none())
        .map(|r| r.id.as_str())
        .filter(|&id| Some(id) != own)
        .collect()
}

impl World {
    /// The player becomes a race drawn at random among those they are not (the potion of
    /// polymorph, the polymorph trap: `cause` names the draw). Nothing without a character, nor to
    /// a hole in the world.
    pub(in crate::world) fn polymorph(&mut self, cause: &str) {
        if self.untouched(self.state.player) {
            return;
        }
        let content = self.content.clone();
        let Some(character) = self.state.character.as_ref() else {
            return;
        };
        let own = (character.species.is_none()).then_some(character.spec.race.as_str());
        let races = other_races(&content, own);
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
        let (potentials, craved) = (self.born_potentials(), self.craves());
        let rules = content.experience();
        let (level, pace) = (self.player_level(), self.experience_factor());
        // What a species gives by the player's level: its own, then half of it a level gained.
        let given =
            |own: i32, up_to: u8| own + own / 2 * i32::from(level.min(up_to).saturating_sub(1));
        let (old_hp, old_mana) = old.map_or((0, 0), |t| (t.hp, t.mana));
        let hp = given(new.hp, rules.hp_level()) - given(old_hp, rules.hp_level());
        let mana = given(new.mana, rules.mana_level()) - given(old_mana, rules.mana_level());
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
        self.state.experience =
            rules.carried(self.state.experience, pace, self.experience_factor());
        let born = self.born_potentials();
        if let Some(race) = self.lineage().and_then(|id| content.race(id)) {
            let height = crate::character::height(race, self.state.seed);
            self.state.character.as_mut().expect("a character").height = height;
        }
        let mut bent = self.state.character.as_ref().expect("a character").bent;
        let me = self.player_mut();
        let before = me.max_hp();
        {
            let mut edit = me.edit(&content);
            for stat in Stat::ALL {
                let (score, potential) = bent[stat];
                let raised = born[stat] - potentials[stat] - potential;
                bent[stat] = edit.stats.shift(stat, delta[stat] - score, raised);
            }
            edit.hp_base += hp;
        }
        me.grow_mana_base(&content, mana);
        // Under a form the body stays the form's: only the self beneath it changes, and the
        // form's shift is now from the new table.
        let mut edit = me.edit(&content);
        match edit.rare_held().and_then(|r| r.underneath.as_mut()) {
            Some(under) => {
                under.creature = own;
                for stat in Stat::ALL {
                    under.shift[stat] -= delta[stat];
                }
            }
            None => edit.creature = own,
        }
        drop(edit);
        let after = me.max_hp();
        me.hp = kept_share(me.hp, before, after);
        self.state.character.as_mut().expect("a character").bent = bent;
        self.say(Msg::new(msg::character::SPECIES_CHANGED).role("species", said));
        if !craved && self.craves() && self.state.progress.laws.eaten > 0 {
            self.say(data_line::said(data_line::craving("first")));
        }
        self.regrant();
        self.shed_unfitting(own);
        self.shed_overload();
        let id = self.state.player;
        self.keep_hp_within_max(id);
        self.keep_mana_within_max(id);
    }

    /// The potentials the player's race is born with, dice at their average; a lineage's its own.
    fn born_potentials(&self) -> PerStat<i32> {
        let content = &self.content;
        let race = (self.lineage().and_then(|id| content.race(id))).or(self.player_race());
        let mut born = PerStat::splat(0);
        for stat in Stat::ALL {
            born[stat] = race.map_or(0, |r| {
                let base = content.races().base_potential;
                i32::from(r.potential_of(stat, base, average(r.potential[stat])))
            });
        }
        born
    }

    /// What is worn in a slot the body of type `body` lacks falls to the player's cell: all of
    /// it for a body that is not `sapient`, else what [`World::shed_unworn`] sheds.
    pub(in crate::world) fn shed_unfitting(&mut self, body: crate::content::CreatureId) {
        if self.content.kind_has(body, Trait::Sapient) {
            self.shed_unworn();
            return;
        }
        let worn: Vec<usize> = {
            let mut items: Vec<usize> = self
                .state
                .player()
                .equipment()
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
                .filter(|&(i, _)| !self.wed_to(i))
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
        let dropped = self.edit_player().inventory.remove(chosen, &content);
        self.fall(self.player_pos(), &dropped);
    }
}
