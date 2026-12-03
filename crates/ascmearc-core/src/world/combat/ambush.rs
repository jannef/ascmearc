//! Sneak attacks (`docs/dev/surprise.md`): an attack on a
//! target that has not seen its attacker, or is Surprised, does the attacker's sneak dice more
//! damage, after Protection: the Sneak attack skill's d6s ([`Effect::SneakDice`]) and its
//! talents' ambush dice on top (Ambusher, Improved sneak attack; `Dice::and`), and with Master
//! thief threatens a critical sooner. A blow counts at any reach; a shot, a throw, or an attack
//! spell within `missile_reach` cells (Long reach's farther). Nothing lands on a target with no
//! vitals ([`World::has_vitals`], `Content::has_vitals`: also immune to
//! criticals, `combat::Target::no_criticals`). "Has not seen" is [`World::unaware`]
//! (`surprise.rs`). It is asked before the strike (no draw); the dice are drawn from the gameplay
//! stream only when a hit lands, and the player's sneak attack marks Sneak attack and Dexterity
//! (training stream).
//!
//! The ranger's Favoured prey is here too: against the creature type the player has killed most
//! ([`crate::world::Quests::prey`]), its attacks hit likelier and do more damage.

use super::weapon_ability::Fired;
use crate::action::{AttackKind, Event};
use crate::combat::{Blow, Profile, Target};
use crate::content::{Build, Trigger};
use crate::dice::Dice;
use crate::rng::draw;
use crate::skills::{Effect, Use};
use crate::world::{ActorId, AttackSkills, World};

impl World {
    /// Whether `attacker` falls on `target` unseen with its sneak dice, a blow or (`missile`)
    /// not (tests ask it; `resolve` asks [`World::sneaks`], having asked `unaware` itself).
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
    /// the attacker has sneak dice, the target is unaware or flat-footed (Surprised, Stunned:
    /// [`World::off_guard`]), has vitals for the
    /// attacker, and a missile flies no farther than the rules' `missile_reach` plus the
    /// attacker's Long reach (no limit, and vitals everywhere, without the surprise rules).
    pub(in crate::world) fn sneaks(
        &self,
        attacker: ActorId,
        target: ActorId,
        unaware: bool,
        missile: bool,
    ) -> bool {
        if !(unaware || self.off_guard(target)) || self.sneak_dice(attacker).is_none() {
            return false;
        }
        if !self.has_vitals(target) {
            return false;
        }
        let (Some(a), Some(t), Some(rules)) = (
            self.state.actors.get(&attacker),
            self.state.actors.get(&target),
            self.content.surprise(),
        ) else {
            return true;
        };
        let reach = rules.missile_reach + a.talent_mods(&self.content).stealth.sneak_reach;
        !missile || a.pos.chebyshev(t.pos) <= reach
    }

    /// The dice actor `id`'s sneak attacks add: its Sneak attack skill's d6s and its talents'
    /// ambush dice, together; `None` with neither.
    pub(in crate::world) fn sneak_dice(&self, id: ActorId) -> Option<Dice> {
        let a = self.state.actors.get(&id)?;
        let count = a.skill_effect(&self.content, Effect::SneakDice);
        let skill = u32::try_from(count)
            .ok()
            .filter(|&n| n > 0)
            .map(|n| Dice::of(n, 6));
        let talents = a.talent_mods(&self.content).stealth.ambush;
        match (skill, talents) {
            (Some(skill), Some(talents)) => Some(skill.and(talents)),
            (skill, talents) => skill.or(talents),
        }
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

    /// A blow of the player's that would be a critical whenever it hits (Vital strike, an
    /// exploit) hit a target that had no vitals (`vitalless`, asked before the blow):
    /// it was a plain blow, and the player is told so after its line.
    pub(in crate::world) fn no_vital_spot(&mut self, vitalless: bool, blow: Option<Blow>) {
        if vitalless && blow.is_some_and(|b| b.strike.is_hit()) {
            self.news.push(crate::msg::combat::NO_VITAL_SPOT.into());
        }
    }

    /// `struck`, the side of `target` an attack strikes, immune to criticals when it has no
    /// vitals.
    pub(in crate::world) fn vitals(&self, target: ActorId, struck: Target) -> Target {
        Target {
            no_criticals: !self.has_vitals(target),
            ..struck
        }
    }

    /// `profile` of an attack by `attacker`, `unseen` (it is [`World::sneaking`]), with Master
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

    /// `blow` by `attacker` at `target`, `unseen` (it is [`World::sneaking`]), with the sneak
    /// dice added when it hit.
    pub(in crate::world) fn ambushed(
        &mut self,
        (attacker, target): (ActorId, ActorId),
        unseen: bool,
        blow: Blow,
    ) -> Blow {
        if !unseen || !blow.strike.is_hit() {
            return blow;
        }
        let Some(dice) = self.sneak_dice(attacker) else {
            return blow;
        };
        let mut rng = draw!(
            self,
            "ambush/sneak/{}/{}",
            self.state.actors.key(attacker),
            self.state.actors.key(target)
        );
        let extra = dice.roll(&mut rng).max(0);
        // A sneak attack that hits builds the attacker's resources; its
        // openings only on its mark, or with none standing (`mark.rs`); an exploit's, spending
        // them, builds none (`openings.rs`).
        if !self.exploiting(attacker) {
            let marked = self.builds_on(attacker, target);
            self.build_resources(attacker, Build::SneakAttack, marked);
        }
        // And marks the player's Sneak attack and Dexterity (training stream).
        if attacker == self.state.player && self.trains(Use::SneakAttack) {
            self.train(Use::SneakAttack);
        }
        Blow {
            damage: blow.damage + extra,
            ..blow
        }
    }

    /// The `sneak_attack` weapon-ability trigger (Knife in the dark, Hunter's shot): `blow`, an
    /// attack of `kind` by `attacker` on `target` made with `skills`, was `unseen` (it is
    /// [`World::sneaks`]: the attacker has sneak dice) and hit, so its dice landed in
    /// [`World::ambushed`]. Raised after the attack's own line and its `hit` triggers, before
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
