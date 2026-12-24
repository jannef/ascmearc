//! Sneak attacks (`docs/dev/combat.md`): an attack that rolls to hit on a target that has not
//! seen its attacker ([`World::unaware`], `surprise.rs`), or is flat-footed (Stunned:
//! [`World::off_guard`]), is a sneak attack, by anyone with anything: a blow at any reach; a shot,
//! a throw, or an attack spell within the rules' `missile_reach` cells (Long reach's farther). Its
//! damage is rolled the attacker's sneak multiplier times (the rules' `multiplier` plus its
//! talents' `sneak_step`s: Ambusher, Improved sneak attack; a creature's own `sneak`; the
//! attack's weapon skill's `sneak` at its rank: daggers, short blades), before Protection, which comes off
//! once, and a confirmed critical stacks on it ([`Profile::sneak`], `combat::strike`). Against a
//! target with no vitals (the trait `no-vitals`, `Content::vitals_less`) the sneak and critical
//! multipliers are each one less, never below ×1. No cap. It is asked before the strike (no
//! draw), and with Master thief threatens a critical sooner; a hit builds the attacker's
//! resources and marks the player's Dexterity (training stream).
//!
//! Sworn foe is here too: against a creature whose type carries a sworn tag, the player's attacks
//! hit likelier and do more damage.

use super::blow::Made;
use super::powers::{Moments, Situation};
use crate::action::Event;
use crate::combat::{Blow, Profile};
use crate::content::{Power, Trait, Trigger, WeaponSkillId};
use crate::skills::Use;
use crate::world::{ActorId, World};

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
        let (Some(a), Some(t)) = (
            self.state.actors.get(&attacker),
            self.state.actors.get(&target),
        ) else {
            return false;
        };
        let rules = self.content.surprise();
        let reach = rules.missile_reach + a.talent_mods(&self.content).stealth.sneak_reach;
        !missile || a.pos.chebyshev(t.pos) <= reach
    }

    /// A melee attack of `attacker`'s on `target` begins, of one blow or many: every blow of it
    /// (both hands, a flurry, grown hands, more natural attacks) is a sneak attack if its first
    /// was, unaware asked once, before the first blow.
    pub(in crate::world) fn open_sequence(&mut self, attacker: ActorId, target: ActorId) {
        self.blow.sequence = Some((attacker, target, None));
    }

    /// The multi-attack under way has ended: blows after it ask afresh.
    pub(in crate::world) fn close_sequence(&mut self) {
        self.blow.sequence = None;
    }

    /// What the first blow of the multi-attack of `attacker` on `target` under way found:
    /// whether the target was unaware; `None` for a blow that is no later one of a sequence.
    pub(in crate::world) fn sequence_unaware(
        &self,
        attacker: ActorId,
        target: ActorId,
    ) -> Option<bool> {
        match self.blow.sequence {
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
        if let Some((a, t, found)) = self.blow.sequence.as_mut()
            && (*a, *t) == (attacker, target)
        {
            *found = Some(unaware);
        }
    }

    /// Actor `id`'s sneak multiplier for an attack made with weapon skill `skill` (the attack's
    /// own: a thrown dagger's is Thrown): the rules' `multiplier`, its talents' `sneak_step`s,
    /// its creature type's `sneak`, and the skill's `sneak` at its rank, added, uncapped.
    pub(in crate::world) fn sneak_multiplier(
        &self,
        id: ActorId,
        skill: Option<WeaponSkillId>,
    ) -> u32 {
        let Some(a) = self.state.actors.get(&id) else {
            return 1;
        };
        let rules = self.content.surprise();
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

    /// Whether a sure critical of `crit` (Vital strike) at `target` comes to ×1, the
    /// target having no vitals to find (asked before the blow): a ×2 weapon's, one less.
    pub(in crate::world) fn no_vital_spot_for(&self, target: ActorId, crit: u8) -> bool {
        let less = (self.content).vitals_less(self.has_trait(target, Trait::NoVitals));
        less > 0 && u32::from(crit).saturating_sub(less) <= 1
    }

    /// A `blow` of the player's that would be a critical whenever it hits (Vital strike), at a
    /// target whose missing vitals bring it to ×1 ([`World::no_vital_spot_for`], asked before the
    /// blow): one that hit was a plain blow, and the player is told so after its line.
    pub(in crate::world) fn no_vital_spot(&mut self, blow: Option<Blow>) {
        if blow.is_some_and(|b| b.strike.is_hit()) {
            self.action
                .news
                .push(crate::msg::combat::NO_VITAL_SPOT.into());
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
            // Never below 3, nor above what it was.
            let lowered = profile.threat.saturating_sub(lower).max(3);
            profile.threat = lowered.min(profile.threat);
        }
        profile
    }

    /// `blow` by `attacker` at `target` was `unseen` (it is [`World::sneaks`], its damage
    /// already multiplied): a hit loses what the target's
    /// boots gathered (Fǣgerfōt, `gather.rs`, a sneak spell's too), and marks the player's
    /// Dexterity (training stream). No draw of its own.
    pub(in crate::world) fn ambushed(
        &mut self,
        (attacker, target): (ActorId, ActorId),
        unseen: bool,
        blow: Blow,
    ) {
        if !unseen || !blow.strike.is_hit() {
            return;
        }
        self.lose_gathering(target);
        if attacker == self.state.player && self.trains(Use::SneakAttack) {
            self.train(Use::SneakAttack);
        }
    }

    /// The `sneak_attack` moment (Knife in the dark, Hunter's shot), and the `ambushed` of the one
    /// struck: `blow`, an attack by `attacker` on `target` `made` so, with the unique weapon's
    /// `power`, was `unseen` (it is [`World::sneaks`]) and hit. Raised after the attack's own line
    /// and its `hit` triggers, before the damage is dealt, as they are.
    pub(in crate::world) fn sneak_trigger(
        &mut self,
        (attacker, target): (ActorId, ActorId),
        (made, power): (Made, Option<&Power>),
        (unseen, blow): (bool, Blow),
        events: &mut Vec<Event>,
    ) {
        if !unseen || !blow.strike.is_hit() {
            return;
        }
        let fired = Situation {
            owner: attacker,
            moment: Moments::on(Trigger::SneakAttack),
            other: target,
            made,
            power,
            blow: Some(blow),
        };
        self.trigger(fired, events);
        let mut struck = Situation {
            owner: target,
            moment: Moments::on(Trigger::Ambushed),
            other: attacker,
            ..fired
        };
        struck.made.skills = self.held_skills(target);
        self.trigger(struck, events);
    }

    /// `profile` of an attack by `attacker` at `target`, with Sworn foe's to-hit and damage when
    /// the player makes it at a creature whose type carries the tag it was taken for (each tag
    /// sworn adds), and the oath table's `sworn_foes` once at a creature any of those tags
    /// answers for.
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
        if me.rare().talents.is_empty() {
            return profile;
        }
        let mods = me.talent_mods(&self.content);
        let them = self.state.actors.get(&target);
        let mut sworn = false;
        for (tag, to_hit, damage) in &mods.offence.sworn_foe {
            if them.is_some_and(|a| a.is_named(&self.content, tag)) {
                profile.to_hit += to_hit;
                profile.bonus += damage;
                sworn = true;
            }
        }
        if sworn {
            profile.to_hit += mods.offence.sworn_foes.0;
            profile.bonus += mods.offence.sworn_foes.1;
        }
        profile
    }
}
