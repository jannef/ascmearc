//! Templates in the world (docs/design/polymorph.md §3; `docs/dev/profane-gifts.md`
//! "Templates"): what [`World::bestow`] (`fixtures/boons.rs`) asks and does beyond any talent when
//! the talent is a template, for any actor ([`World::may_bear`], [`World::replace_templates`],
//! [`World::template_taken`]), and the lineage a character is of ([`World::lineage`]): the
//! half-elf is a human holding the `half_elf` template.

use super::alignment::Deed;
use crate::character::CharacterSpec;
use crate::content::{TalentEffect, TalentId, data_line};
use crate::rng::Rng;
use crate::talent::GrowthEffect;
use crate::world::{ActorId, World};

impl World {
    /// Whether `actor`'s body carries tag `tag`: its creature type's tags, and for the player
    /// their race's `tags`.
    pub(in crate::world) fn body_has_tag(&self, actor: ActorId, tag: &str) -> bool {
        let Some(me) = self.state.actors.get(&actor) else {
            return false;
        };
        let race = self.state.race_of(&self.content, me);
        self.content.has_tag(me.creature, tag)
            || race.is_some_and(|r| r.tags.iter().any(|t| t == tag))
    }

    /// Whether `actor` may be given talent `talent`: anything but a template, and a template its
    /// body carries every tag of `needs` for, that it does not hold, and that no template it
    /// holds excludes.
    pub(in crate::world) fn may_bear(&self, actor: ActorId, talent: TalentId) -> bool {
        let content = &self.content;
        let Some(template) = content.templates().template(talent) else {
            return true;
        };
        let Some(me) = self.state.actors.get(&actor) else {
            return false;
        };
        let holds = |t: TalentId| me.rare().talents.has(&content.talents().get(t).id);
        !holds(talent)
            && !template.excludes.iter().any(|&t| holds(t))
            && template
                .needs
                .iter()
                .all(|tag| self.body_has_tag(actor, tag))
    }

    /// Template `talent`'s `replaces`, taken from `actor` as it is given (each one's `undone`
    /// line); nothing for any other talent.
    pub(in crate::world) fn replace_templates(&mut self, actor: ActorId, talent: TalentId) {
        let content = self.content.clone();
        let Some(template) = content.templates().template(talent) else {
            return;
        };
        for &other in &template.replaces {
            self.rescind(actor, other);
        }
    }

    /// What a template does as `actor` takes it, after its talent is held: its pull on alignment,
    /// once, and its `line`, said to the player. Nothing for any other talent.
    pub(in crate::world) fn template_taken(&mut self, actor: ActorId, talent: TalentId) {
        let content = self.content.clone();
        let Some(template) = content.templates().template(talent) else {
            return;
        };
        if template.alignment != 0 {
            self.shift_alignment(actor, template.alignment, Deed::TookTemplate);
        }
        if actor == self.state.player && template.line.is_some() {
            self.say(data_line::said(data_line::template(&template.id, "line")));
        }
    }

    /// Hands out `effects`' `trains` effects to `actor` as a talent is given: each skill trained
    /// at its dice unless already that high, rolled from the stream
    /// `talent/trains/<holder>/<skill>` (the holder: the player's character as chosen, a
    /// creature's actor id), so a half-elf is always trained in Spot.
    pub(in crate::world) fn train_skills(&mut self, actor: ActorId, effects: &[TalentEffect]) {
        let content = self.content.clone();
        let holder = match actor == self.state.player {
            true => self.lineage_spec().map(|s| s.to_string()),
            false => None,
        }
        .unwrap_or_else(|| format!("actor-{}", actor.0));
        for effect in effects {
            let TalentEffect::Growth(GrowthEffect::Trains { skill, dice }) = effect else {
                continue;
            };
            let Some(id) = content.skill_id(skill) else {
                continue;
            };
            let label = format!("talent/trains/{holder}/{skill}");
            let rolled = dice.roll(&mut Rng::stream(self.state.seed, &label));
            let Some(me) = self.state.actors.get_mut(&actor) else {
                return;
            };
            let now = me.skills.get(id).map_or(0, |t| i32::from(t.value));
            if me.skills.get(id).is_none() || rolled > now {
                me.skills.add(id, (rolled - now).max(0));
            }
        }
    }

    /// A new character of a lineage is given its template `template` as the run begins (the
    /// half-elf's), and starts with full hit points and mana, as every character does.
    pub(in crate::world) fn be_born_of(&mut self, template: &str) {
        let content = self.content.clone();
        self.bestow(self.state.player, template, None);
        let me = self.player_mut();
        me.hp = me.max_hp(&content);
        me.mana = me.max_mana(&content);
    }

    /// The lineage the player is of, by race id ([`crate::content::Races::lineage_of`]): the
    /// lineage whose template they hold (a half-elf), else their race. `None` without a
    /// character. What the data keyed by race reads of them (names, familiars, companions, the
    /// story, a talent's `race`).
    pub fn lineage(&self) -> Option<&str> {
        let character = self.state.character.as_ref()?;
        let talents = &self.state.player().rare().talents;
        Some((self.content.races()).lineage_of(&character.spec.race, |t| talents.has(t)))
    }

    /// The player's character as it was chosen: its spec with its lineage for its race (a
    /// half-elf's `half_elf`), what the data keyed by race, the draws keyed by the character, and
    /// a replay (which starts the run again from it) read. `None` without a character.
    pub fn lineage_spec(&self) -> Option<CharacterSpec> {
        let mut spec = self.state.character.as_ref()?.spec.clone();
        spec.race = self.lineage()?.to_string();
        Some(spec)
    }
}
