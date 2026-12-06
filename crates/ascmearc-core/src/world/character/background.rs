//! A chosen character's background story, told as the run begins (docs/dev/background.md):
//! [`World::tell_background`], called by `World::start_run` after the creation picks, so the story
//! reads every choice (the Random picks too) and no pick's prerequisite can be met by a gift of
//! fate; nor broken by one: no line takes a score below what a talent held needs (#3054). It builds the [`Witness`] from the finished character, tells the story
//! ([`background::tell`]), keeps the ids in `Character::story`, and applies each rolled effect
//! once, one function per kind:
//!
//! - **stat**: `Stats::gift`, the score and its potential together, a score never below 1; with
//!   Hard-won, each point taken is stat training marks on the stat;
//! - **gold**: coins joining the pack, or taken from it (never below none);
//! - **item**: the kit's way (`Pack::put`, `Pack::equip`: a free slot, else carried); a magic one
//!   identified; a scroll or potion known, as the kit's are; food made now;
//! - **skill**: `Skills::add` (started at the roll, or raised);
//! - **weapon marks**: `WeaponSkills::add_marks`, never a rank (`best`: the weapon skill held
//!   highest);
//! - **alignment**: the starting score moved, the start's fourth term (never `shift_alignment`:
//!   nothing has happened yet);
//! - **talent** and **flaw**: `World::bestow` (`world/fixtures/boons.rs`, the old altar's Chosen
//!   and Forsaken with the id fixed): with what it hands out, kept in `Actor::boons` so
//!   a restored run puts it back (the roll never draws a line giving what is held).
//!
//! Then hit points and mana to their maxima. A run that nobody chose (no kit) has no story.
//!
//! [`World::tell_epilogue`] tells the epilogue as the run ends by an ending (`Action::Depart`):
//! the same witness, read as the character is at the end, with the end's deeds
//! ([`background::Deeds`]); it gives nothing, and its ids are saved on the ending.

use crate::action::Positions;
use crate::alignment::Score;
use crate::background::{self, Deeds, Rolled, Told, Witness};
use crate::character::Character;
use crate::content::{Content, GOLD, Keep, Marks, WeaponSkillId};
use crate::kit::Pack;
use crate::object::Stack;
use crate::world::World;

impl World {
    /// Tells the player's background story and applies it (see the module docs).
    pub(in crate::world) fn tell_background(&mut self) {
        let content = self.content.clone();
        let Some(character) = self.state.character.clone() else {
            return;
        };
        if content.background().is_none() {
            return;
        }
        let trained = self.trained_weapon_skills();
        let witness = self.witness(&content, &character, &trained, None);
        let story = background::tell(&content, self.state.seed, &witness);
        for effect in story.effects {
            self.apply_story(&content, effect);
        }
        if let Some(c) = self.state.character.as_mut() {
            c.story = story.told;
        }
        let player = self.player_mut();
        player.hp = player.max_hp(&content);
        player.mana = player.max_mana(&content);
    }

    /// Tells the epilogue of a run ending by ending `id` (`Action::Depart`, before the ending is
    /// kept): the witness is the character as the run ends, with the end's deeds. Nothing without a
    /// character or epilogue chapters.
    pub(in crate::world) fn tell_epilogue(&self, id: &str) -> Vec<Told> {
        let content = self.content.clone();
        let (Some(character), Some(def)) = (self.state.character.as_ref(), content.ending(id))
        else {
            return Vec::new();
        };
        let player = self.state.player();
        let faith = player.faith.map(|f| content.faith(f).id.as_str());
        let deeds = Deeds {
            ending: id,
            outcome: def.outcome,
            slain: self.state.quests.slain_set(),
            faith,
        };
        let trained = self.trained_weapon_skills();
        let witness = self.witness(&content, character, &trained, Some(deeds));
        background::tell_epilogue(&content, self.state.seed, &witness, &character.story)
    }

    /// What a story's conditions read of `character`, the player as they are now (the age by
    /// the clock, the band, skills, talents, and kept beasts), with `deeds` for the epilogue.
    fn witness<'a>(
        &'a self,
        content: &Content,
        character: &'a Character,
        trained: &'a [WeaponSkillId],
        deeds: Option<Deeds<'a>>,
    ) -> Witness<'a> {
        let companion = (self.companion()).map(|id| self.state.actors[&id].creature);
        let familiar = (self.familiar()).map(|id| self.state.actors[&id].creature);
        let player = self.state.player();
        let band = (content.alignment())
            .zip(player.alignment)
            .map(|(rules, score)| rules.band(score));
        Witness {
            character,
            lineage: self.lineage().unwrap_or(&character.spec.race),
            age: character.age_on(self.state.time),
            lucky: character.lucky(content).is_some(),
            band,
            skills: &player.skills,
            talents: &player.talents,
            trained,
            candidate: self.candidate(),
            campaign: &self.state.campaign,
            companion,
            familiar,
            kept: companion.is_some() || familiar.is_some(),
            deeds,
        }
    }

    /// The player's weapon skills and styles with a value: what an item line's `prefer_trained`
    /// prefers.
    fn trained_weapon_skills(&self) -> Vec<WeaponSkillId> {
        (self.state.player().weapon_skills.trained())
            .filter(|(_, t)| t.value > 0)
            .map(|(id, _)| id)
            .collect()
    }

    /// Applies one rolled effect of the story to the player.
    fn apply_story(&mut self, content: &Content, effect: Rolled) {
        match effect {
            Rolled::Stat(stat, by) => self.player_mut().stats.gift(stat, by),
            Rolled::Gold(by) => self.story_gold(content, by),
            Rolled::Item(stack, keep) => self.story_item(content, stack, keep),
            Rolled::Skill(id, by) => self.player_mut().skills.add(id, by),
            Rolled::WeaponMarks(to, count) => {
                let id = match to {
                    Marks::Skill(id) => Some(id),
                    Marks::Best => best_weapon_skill(content, &self.state.player().weapon_skills),
                };
                // The one hook of weapon marks (#2840): a skill not held appears at 1.
                if let Some(id) = id {
                    self.mark_weapon(id, count);
                }
            }
            Rolled::Alignment(by) => {
                let player = self.player_mut();
                if let Some(score) = player.alignment {
                    player.alignment = Some(Score::new(score.value() + by));
                }
            }
            Rolled::Talent(id, choice) => {
                self.bestow(self.state.player, &id, choice.as_deref());
            }
            Rolled::Flaw(id) => {
                self.bestow(self.state.player, &id, None);
            }
        }
    }

    /// `by` gold coins into the pack, or (negative) out of it, as many as there are.
    fn story_gold(&mut self, content: &Content, by: i32) {
        let Some(gold) = content.object_id(GOLD) else {
            return;
        };
        let player = self.player_mut();
        if by > 0 {
            crate::object::add_to_inventory(
                &mut player.inventory,
                Stack::new(gold, by as u32),
                content,
            );
            return;
        }
        let mut left = by.unsigned_abs();
        for stack in player.inventory.iter_mut().rev() {
            if stack.object == gold && left > 0 {
                let taken = stack.count.min(left);
                stack.count -= taken;
                left -= taken;
            }
        }
        let gone =
            Positions::of((0..player.inventory.len()).filter(|&i| player.inventory[i].count == 0));
        player.inventory.retain(|s| s.count > 0);
        player.equipment.after_removal(&gone);
    }

    /// An item into the pack as a kit line puts it: worn or wielded in a free slot, else carried.
    pub(in crate::world) fn story_item(&mut self, content: &Content, mut stack: Stack, keep: Keep) {
        let date = self.state.time;
        crate::rot::made_at(std::iter::once(&mut stack), content, date);
        if crate::kit::is_labelled(content, stack.object) {
            self.state.known_scrolls.insert(stack.object);
        }
        let player = self.player_mut();
        let mut pack = Pack {
            items: std::mem::take(&mut player.inventory),
            equipment: std::mem::take(&mut player.equipment),
        };
        let at = pack.put(stack, content);
        if keep != Keep::Carry {
            pack.equip(at, content);
        }
        player.inventory = pack.items;
        player.equipment = pack.equipment;
    }
}

/// The weapon skill (not a style, nor an armour skill) held at the highest value, ties by data
/// order; `None` when no weapon skill has a value.
fn best_weapon_skill(
    content: &Content,
    skills: &crate::weapon_skills::WeaponSkills,
) -> Option<WeaponSkillId> {
    let table = content.weapon_skills();
    let mut best: Option<(WeaponSkillId, u16)> = None;
    for (id, t) in skills.trained() {
        if !table.skill(id).role.attacks() || t.value == 0 {
            continue;
        }
        if best.is_none_or(|(_, value)| t.value > value) {
            best = Some((id, t.value));
        }
    }
    best.map(|(id, _)| id)
}

#[cfg(test)]
#[path = "background_tests.rs"]
mod tests;
