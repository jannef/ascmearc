//! Sneak attacks (`docs/dev/surprise.md`): an attack that rolls to hit on a target that has not
//! seen its attacker ([`World::unaware`], `surprise.rs`), or is flat-footed (Stunned:
//! [`World::off_guard`]), is a sneak attack, by anyone with anything: a blow at any reach; a shot,
//! a throw, or an attack spell within the rules' `missile_reach` cells (Long reach's farther). Its
//! damage is rolled the attacker's sneak multiplier times (the rules' `multiplier` plus its
//! talents' `sneak_step`s: Ambusher, Improved sneak attack; a creature's own `sneak`; the
//! attack's weapon skill's `sneak` at its rank: daggers, short blades), before Protection, which comes off
//! once, and a confirmed critical stacks on it ([`Profile::sneak`], `combat::strike`). Against a
//! target with no vitals ([`World::has_vitals`], `Content::vitals_less`) the sneak and critical
//! multipliers are each one less, never below ×1. No cap. It is asked before the strike (no
//! draw), and with Master thief threatens a critical sooner; a hit builds the attacker's
//! resources and marks the player's Dexterity (training stream).
//!
//! The ranger's Favoured prey is here too: against the creature type the player has killed most
//! ([`crate::world::Quests::prey`]), its attacks hit likelier and do more damage.

use super::weapon_ability::Fired;
use crate::action::{AttackKind, Event};
use crate::combat::{Blow, Profile};
use crate::content::{Build, Trigger, WeaponSkillId};
use crate::skills::Use;
use crate::world::{ActorId, AttackSkills, World};

impl World {
    /// Whether `attacker` sneak-attacks `target`, a blow or (`missile`) not (tests ask it;
    /// `resolve` asks [`World::sneaks`], having asked `unaware` itself).
    #[cfg(test)]
    pub(in crate::world) fn sneaking(
        &mut self,
        attacker: ActorId,
        target: ActorId,
        missile: bool,
    ) -> bool {
        let unaware = self.unaware(target, attacker);
        self.sneaks(attacker, target, unaware, missile)
    }

    /// Whether `attacker`'s attack on `target`, a blow or (`missile`) a shot, a throw, or an
    /// attack spell, is a sneak attack, with whether `target` is `unaware` of it already asked:
    /// the target is unaware or flat-footed (Stunned: [`World::off_guard`]), and a
    /// missile flies no farther than the rules' `missile_reach` plus the attacker's Long reach.
    /// Never without the surprise rules.
    pub(in crate::world) fn sneaks(
        &self,
        attacker: ActorId,
        target: ActorId,
        unaware: bool,
        missile: bool,
    ) -> bool {
        if !(unaware || self.off_guard(target)) {
            return false;
        }
        let (Some(a), Some(t), Some(rules)) = (
            self.state.actors.get(&attacker),
            self.state.actors.get(&target),
            self.content.surprise(),
        ) else {
            return false;
        };
        let reach = rules.missile_reach + a.talent_mods(&self.content).stealth.sneak_reach;
        !missile || a.pos.chebyshev(t.pos) <= reach
    }

    /// A multi-attack of `attacker`'s on `target` begins (`open`; a single blow opens none):
    /// every blow of it (both hands, a flurry, grown hands, more natural attacks) is a sneak
    /// attack if its first was, unaware asked once, before the first blow.
    pub(in crate::world) fn open_sequence(
        &mut self,
        attacker: ActorId,
        target: ActorId,
        open: bool,
    ) {
        self.sequence = open.then_some((attacker, target, None));
    }

    /// The multi-attack under way has ended: blows after it ask afresh.
    pub(in crate::world) fn close_sequence(&mut self) {
        self.sequence = None;
    }

    /// What the first blow of the multi-attack of `attacker` on `target` under way found:
    /// whether the target was unaware; `None` for a blow that is no later one of a sequence.
    pub(in crate::world) fn sequence_unaware(
        &self,
        attacker: ActorId,
        target: ActorId,
    ) -> Option<bool> {
        match self.sequence {
            Some((a, t, found)) if (a, t) == (attacker, target) => found,
            _ => None,
        }
    }

    /// The first blow of the multi-attack of `attacker` on `target` under way found it
    /// `unaware` (or not); nothing outside one.
    pub(in crate::world) fn hold_sequence(
        &mut self,
        attacker: ActorId,
        target: ActorId,
        unaware: bool,
    ) {
        if let Some((a, t, found)) = self.sequence.as_mut()
            && (*a, *t) == (attacker, target)
        {
            *found = Some(unaware);
        }
    }

    /// Actor `id`'s sneak multiplier for an attack made with weapon skill `skill` (the attack's
    /// own: a thrown dagger's is Thrown): the rules' `multiplier`, its talents' `sneak_step`s,
    /// its creature type's `sneak`, and the skill's `sneak` at its rank, added, uncapped; 1
    /// (none) without the surprise rules.
    pub(in crate::world) fn sneak_multiplier(
        &self,
        id: ActorId,
        skill: Option<WeaponSkillId>,
    ) -> u32 {
        let (Some(a), Some(rules)) = (self.state.actors.get(&id), self.content.surprise()) else {
            return 1;
        };
        let talents = a.talent_mods(&self.content).stealth.sneak_step;
        let own = self.content.creature(a.creature).sneak;
        let weapon = u32::from(a.benefit(&self.content, skill).sneak);
        (rules.multiplier.saturating_add(talents))
            .saturating_add(own)
            .saturating_add(weapon)
    }

    /// `profile` of an attack by `attacker` with weapon skill `skill`, `unseen` (it is
    /// [`World::sneaks`]): its damage rolled the attacker's sneak multiplier times
    /// ([`Profile::sneak`]), and with Master thief's lower threat (never below 3).
    pub(in crate::world) fn sneak_profile(
        &self,
        attacker: ActorId,
        (skill, unseen): (Option<WeaponSkillId>, bool),
        profile: Profile,
    ) -> Profile {
        if !unseen {
            return profile;
        }
        let profile = Profile {
            sneak: self.sneak_multiplier(attacker, skill),
            ..profile
        };
        self.sneak_threat(attacker, unseen, profile)
    }

    /// Whether actor `target` has vitals to find (`Content::has_vitals`).
    pub(in crate::world) fn has_vitals(&self, target: ActorId) -> bool {
        let Some(t) = self.state.actors.get(&target) else {
            return true;
        };
        self.content.has_vitals(t.creature)
    }

    /// Whether actor `target` has a mind to fear, fool, or charm (`Content::has_mind`); gone:
    /// yes.
    pub(in crate::world) fn has_mind(&self, target: ActorId) -> bool {
        (self.state.actors.get(&target)).is_none_or(|t| self.content.has_mind(t.creature))
    }

    /// Whether a sure critical of `crit` (Vital strike, an exploit) at `target` comes to ×1, the
    /// target having no vitals to find (asked before the blow): a ×2 weapon's, one less.
    pub(in crate::world) fn no_vital_spot_for(&self, target: ActorId, crit: u8) -> bool {
        let less =
            (self.state.actors.get(&target)).map_or(0, |t| self.content.vitals_less(t.creature));
        less > 0 && u32::from(crit).saturating_sub(less) <= 1
    }

    /// A blow of the player's that would be a critical whenever it hits (Vital strike, an
    /// exploit) hit a target whose missing vitals brought it to ×1 (`plain`,
    /// [`World::no_vital_spot_for`], asked before the blow): it was a plain blow, and the player
    /// is told so after its line.
    pub(in crate::world) fn no_vital_spot(&mut self, plain: bool, blow: Option<Blow>) {
        if plain && blow.is_some_and(|b| b.strike.is_hit()) {
            self.news.push(crate::msg::combat::NO_VITAL_SPOT.into());
        }
    }

    /// `profile` of an attack by `attacker`, `unseen` (it is [`World::sneaks`]), with Master
    /// thief's lower threat (never below 3).
    pub(in crate::world) fn sneak_threat(
        &self,
        attacker: ActorId,
        unseen: bool,
        mut profile: Profile,
    ) -> Profile {
        if !unseen {
            return profile;
        }
        if let Some(a) = self.state.actors.get(&attacker) {
            let lower = a.talent_mods(&self.content).stealth.ambush_threat;
            // Never below 3, nor above what it was (an exploit's ladder may have brought it
            // to 2 already, `openings.rs::exploit_profile`).
            let lowered = profile.threat.saturating_sub(lower).max(3);
            profile.threat = lowered.min(profile.threat);
        }
        profile
    }

    /// `blow` by `attacker` at `target` was `unseen` (it is [`World::sneaks`], its damage
    /// already multiplied): a hit builds the attacker's resources, loses what the target's
    /// boots gathered (Fǣgerfōt, `gather.rs`, a sneak spell's too), and marks the player's
    /// Dexterity (training stream). No draw of its own.
    pub(in crate::world) fn ambushed(
        &mut self,
        (attacker, target): (ActorId, ActorId),
        unseen: bool,
        blow: Option<Blow>,
    ) {
        if !unseen || !blow.is_some_and(|b| b.strike.is_hit()) {
            return;
        }
        // A sneak attack that hits builds the attacker's resources; its
        // openings only on its mark, or with none standing (`mark.rs`); an exploit's, spending
        // them, builds none (`openings.rs`).
        if !self.exploiting(attacker) {
            let marked = self.builds_on(attacker, target);
            self.build_resources(attacker, Build::SneakAttack, marked);
        }
        self.lose_gathering(target);
        if attacker == self.state.player && self.trains(Use::SneakAttack) {
            self.train(Use::SneakAttack);
        }
    }

    /// The `sneak_attack` weapon-ability trigger (Knife in the dark, Hunter's shot): `blow`, an
    /// attack of `kind` by `attacker` on `target` made with `skills`, was `unseen` (it is
    /// [`World::sneaks`]) and hit. Raised after the attack's own line and its `hit` triggers, before
    /// the damage is dealt, as they are.
    pub(in crate::world) fn sneak_trigger(
        &mut self,
        (attacker, target): (ActorId, ActorId),
        (kind, skills): (AttackKind, AttackSkills),
        (unseen, blow): (bool, Option<Blow>),
        events: &mut Vec<Event>,
    ) {
        if !unseen || !blow.is_some_and(|b| b.strike.is_hit()) {
            return;
        }
        let fired = Fired {
            other: target,
            kind,
            skills,
            blow,
        };
        self.weapon_trigger(attacker, Trigger::SneakAttack, fired, events);
    }

    /// `profile` of an attack by `attacker` at `target`, with Favoured prey's to-hit and damage
    /// when the player makes it at a creature of the type they have killed most, and Sworn
    /// foe's at one whose type carries the tag it was taken for (each tag sworn adds), and the
    /// oath table's `sworn_foes` once at a creature any of those tags answers for.
    pub(in crate::world) fn favoured(
        &self,
        attacker: ActorId,
        target: ActorId,
        mut profile: Profile,
    ) -> Profile {
        if attacker != self.state.player {
            return profile;
        }
        let me = self.state.player();
        if me.talents.is_empty() {
            return profile;
        }
        let mods = me.talent_mods(&self.content);
        let creature = self.state.actors.get(&target).map(|a| a.creature);
        let mut sworn = false;
        for (tag, to_hit, damage) in &mods.offence.sworn_foe {
            if creature.is_some_and(|c| self.content.has_tag(c, tag)) {
                profile.to_hit += to_hit;
                profile.bonus += damage;
                sworn = true;
            }
        }
        if sworn {
            profile.to_hit += mods.offence.sworn_foes.0;
            profile.bonus += mods.offence.sworn_foes.1;
        }
        let (to_hit, damage) = mods.offence.favoured_prey;
        if (to_hit, damage) == (0, 0) {
            return profile;
        }
        let prey = self.state.quests.prey();
        if creature.is_some_and(|c| prey == Some(self.content.family_key(c))) {
            profile.to_hit += to_hit;
            profile.bonus += damage;
        }
        profile
    }
}
