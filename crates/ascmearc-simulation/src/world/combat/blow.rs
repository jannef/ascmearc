//! One blow from beginning to end: every attack rolled against Defence, a melee blow, a shot, a
//! throw, whoever makes it ([`World::resolve`]). A spell's strike is `cast.rs::spell_attack`.
//!
//! Five steps, each a function here that calls the special powers of that moment in order. A
//! power's rule stands in its own file; when it has its say stands here:
//!
//! 1. [`World::blow_profile`]: what the attacker brings against this target.
//! 2. [`World::blow_finds`]: how the blow finds the target (unaware, unseen, from the dark), and
//!    who notices it; [`World::found_profile`] and [`World::blow_target`]: what that makes of
//!    both sides.
//! 3. [`World::blow_rolled`]: the roll against the target's Defence, and what changes its
//!    outcome or its damage.
//! 4. [`World::blow_lands`]: the outcome is told, heard, minded, and learned from, and fires
//!    what fires on it.
//! 5. [`World::blow_harms`], then [`World::blow_followed`]: the damage, which may kill, and what
//!    comes after it.

use crate::action::{AttackKind, Caught, Event};
use crate::combat::{self, Blow, Category, Profile, Strike};
use crate::content::{Build, Content, ObjectId, Power, SlotId, Trigger};
use crate::damage;
use crate::geom::Pos;
use crate::noise::Act;
use crate::rng::draw;
use crate::skills::Use;
use crate::world::creatures::mimic::Reveal;
use crate::world::{Actor, ActorId, AttackSkills, World};

use super::fight::Harm;
use super::powers::{Moments, Situation};

/// What a blow is made of.
#[derive(Clone, Copy, Debug)]
pub(in crate::world) struct Made {
    pub(in crate::world) kind: AttackKind,
    /// A missile, a shield, or another hand's weapon; `None` for what the attacker wields, else
    /// its natural attack or bare hands.
    pub(in crate::world) with: Option<ObjectId>,
    /// The hand holding what a melee blow is struck with; `None` for bare hands, a natural
    /// attack, a kick, and a missile. A power or a harm asks what is in it
    /// ([`Actor::struck_with`]).
    pub(in crate::world) hand: Option<SlotId>,
    /// Which natural attack it is, if one after an attack's first blow.
    pub(in crate::world) natural: Option<u8>,
    pub(in crate::world) skills: AttackSkills,
}

impl Made {
    /// Of `kind`, drawing on `skills`, with nothing in the hand that counts: a spell, or an event
    /// that is no one blow.
    pub(in crate::world) fn handless(kind: AttackKind, skills: AttackSkills) -> Self {
        Self {
            kind,
            with: None,
            hand: None,
            natural: None,
            skills,
        }
    }

    /// `me`'s melee blow with what lies at `item` of its inventory in another hand or a bash, or
    /// (`None`) with what it wields.
    pub(in crate::world) fn melee(me: &Actor, item: Option<usize>, content: &Content) -> Self {
        let with = item.map(|i| me.inventory[i].object);
        let hand = (item.or_else(|| me.weapon_item(content)))
            .and_then(|i| me.equipment().slots_of(i).first().copied());
        Self {
            kind: AttackKind::Melee,
            with,
            hand,
            natural: None,
            skills: me.attack_skills(content, AttackKind::Melee, with),
        }
    }
}

/// Who strikes whom, from where, and with what: the same through all of a blow's steps.
#[derive(Clone, Copy)]
struct Stroke {
    attacker: ActorId,
    target: ActorId,
    from: Pos,
    to: Pos,
    made: Made,
    /// At a target dummy (`dummy.rs`): never caught unawares, and struck in peace, as no one
    /// minds and nothing is heard.
    dummy: bool,
}

impl Stroke {
    /// Whether it is a shot or a throw.
    fn missile(self) -> bool {
        matches!(self.made.kind, AttackKind::Ranged | AttackKind::Thrown)
    }

    /// Its attacker is asked for its powers at `moment` (`powers.rs`).
    fn attacker_at(self, moment: Moments, (profile, blow): (&Profile, Blow)) -> Situation<'_> {
        Situation {
            owner: self.attacker,
            moment,
            other: self.target,
            made: self.made,
            power: profile.power.as_ref(),
            blow: Some(blow),
        }
    }

    /// Its target is.
    fn target_at(self, moment: Moments, struck: (&Profile, Blow)) -> Situation<'_> {
        Situation {
            owner: self.target,
            other: self.attacker,
            ..self.attacker_at(moment, struck)
        }
    }
}

/// How a blow found its target.
#[derive(Clone, Copy)]
struct Found {
    /// The target was unaware of the attacker (`surprise.rs`).
    unaware: bool,
    /// It came from the dark at the lit (a Nightside unique, `nightside.rs`): its to-hit.
    dark: Option<i32>,
    /// It is a sneak attack (`ambush.rs`).
    unseen: bool,
    /// How it is told.
    caught: Option<Caught>,
}

impl World {
    /// Rolls an attack `made` so (the player's skills in it earn their marks), and applies it,
    /// with its noise if `noisy` (the module docs). `None` if either is gone.
    pub(in crate::world) fn resolve(
        &mut self,
        attacker: ActorId,
        target: ActorId,
        made: Made,
        profile: Profile,
        noisy: bool,
        events: &mut Vec<Event>,
    ) -> Option<Blow> {
        // The thrust-through under way, its share of the damage (`thrust.rs`).
        let share = self.blow.thrusting.take();
        let on = Stroke {
            attacker,
            target,
            from: self.state.actors.get(&attacker)?.pos,
            to: self.state.actors.get(&target)?.pos,
            made,
            dummy: self.dummy(target).is_some(),
        };
        // A unique weapon's thrust-through strikes on with the profile as it came (`thrust.rs`).
        let thrust = matches!(profile.power, Some(Power::Thrust(_))).then(|| profile.clone());
        let profile = self.blow_profile(on, profile);
        let found = self.blow_finds(on, events);
        let profile = self.found_profile(on, found, profile);
        let against = self.blow_target(on, found);
        let blow = self.blow_rolled(on, (&profile, &against), events);
        let blow = Self::thrust_share(blow, share);
        self.blow_lands(on, found, (&profile, blow), noisy, events);
        self.blow_harms(on, found, (&profile, blow), events);
        self.blow_followed(on, (&profile, blow), events);
        if let Some(profile) = thrust {
            self.thrust_through(attacker, (on.from, on.to), made, (profile, blow), events);
        }
        Some(blow)
    }

    /// `profile` as the attacker brings it against this target, however it is found.
    fn blow_profile(&mut self, on: Stroke, profile: Profile) -> Profile {
        let Stroke {
            attacker,
            target,
            made: Made { kind, .. },
            ..
        } = on;
        // A unique weapon's Grows (`grows.rs`) and FirstBlood (`first_blood.rs`).
        let profile = self.first_blood(target, self.grown_blow(attacker, profile));
        // Strong light (`glare.rs`) and averted eyes (`avert.rs`): a fight half-blind.
        let profile = self.glared(attacker, profile);
        let profile = self.averted_blow(attacker, profile);
        // Relentless: a streak of blows at one creature, which this blow continues.
        let profile = self.relentless(attacker, target, kind, profile);
        // Keen edge in Metal's season (`flavour.rs`).
        let profile = self.season_threat(attacker, profile);
        // Its banes: a creature's tags, a unique launcher's by size (`bane.rs`).
        let profile = self.baned(target, profile);
        let profile = self.felled(target, kind, profile);
        // A unique weapon's debt or grudges (`tally.rs`).
        let profile = self.tallied(attacker, target, profile);
        // Sworn foe (`ambush.rs`), and Survival's Mark: a marked foe (`mark.rs`).
        let profile = self.favoured(attacker, target, profile);
        let profile = self.marked_blow(attacker, target, profile);
        // An ally's master's gifts to it (Beast-bond).
        let profile = self.ally_blow(attacker, profile);
        // Pack tactics: a flanked creature (`pack.rs`).
        let profile = self.pack_blow(attacker, target, kind, profile);
        // Sic 'em's Savage: a sure critical, a degree for each hit (`sic.rs`).
        self.savage_blow(attacker, profile)
    }

    /// How the blow finds its target; and it is noticed: whoever was unaware is aware of the
    /// attacker after it.
    fn blow_finds(&mut self, on: Stroke, events: &mut Vec<Event>) -> Found {
        let Stroke {
            attacker, target, ..
        } = on;
        let fair = !on.dummy;
        // A blow after the first of a multi-attack keeps what its first found (`ambush.rs`), and
        // catches no one again.
        let held = self.sequence_unaware(attacker, target);
        let unaware = match held {
            Some(unaware) => fair && unaware,
            None => {
                let unaware = fair && self.unaware(target, attacker);
                self.hold_sequence(attacker, target, unaware);
                unaware
            }
        };
        // An approach unseen in a unique's boots counts as unaware (`approach.rs`).
        let approach = self.spend_approach(attacker, on.made.kind) && fair;
        let dark = fair
            .then(|| self.out_of_the_dark(attacker, target))
            .flatten();
        let caught_out = unaware || approach || dark.is_some();
        let unseen = fair && self.sneaks(attacker, target, caught_out, on.missile());
        #[cfg(test)]
        self.sneak_log.push((attacker, target, unseen));
        let caught = self.caught_by(attacker, target, unaware && held.is_none());
        // The blow is noticed by its target and by every hostile in sight of it (`notice.rs`).
        if fair {
            self.attack_noticed(attacker, target);
        }
        // A blow of the player's side breaks a Parley's truce (`parley.rs`).
        self.break_truce(attacker, target);
        // A blow at a disguised mimic finds it out (`mimic.rs`), after the sneak attack is
        // decided: it was unaware.
        if self.disguised(target) {
            self.reveal_mimic(target, Reveal::Struck, events);
        }
        Found {
            unaware,
            dark,
            unseen,
            caught,
        }
    }

    /// `profile` of the blow that `found` its target so.
    fn found_profile(&self, on: Stroke, found: Found, mut profile: Profile) -> Profile {
        profile.to_hit += found.dark.unwrap_or(0);
        // A sneak attack's multiplier, and Master thief's threat (`ambush.rs`).
        let sneak = (on.made.skills.skill, found.unseen);
        let profile = self.sneak_profile(on.attacker, sneak, profile);
        // A blow at the unseen (`unseen.rs`).
        self.at_the_unseen(on.attacker, on.target, profile)
    }

    /// The target's side of a blow that `found` it so.
    fn blow_target(&mut self, on: Stroke, found: Found) -> combat::Target {
        let close = on.made.kind == AttackKind::Ranged && on.from.chebyshev(on.to) <= 1;
        let struck = self.target_shot(on.target, on.missile(), close);
        let struck = self.flat_footed(on.target, found.unaware, struck);
        let struck = World::caught_in_light(found.dark, struck);
        let struck = self.small_target(on.attacker, on.target, struck);
        // False lead (a weapon active, `weapon_active.rs`): rolled without the categories it
        // ignores.
        self.take_false_lead(on.attacker, struck)
    }

    /// The blow rolled, on its own stream (`fight/strike/<attacker>/<target>`), and what the
    /// powers of both sides make of it.
    fn blow_rolled(
        &mut self,
        on: Stroke,
        (profile, against): (&Profile, &combat::Target),
        events: &mut Vec<Event>,
    ) -> Blow {
        let Stroke {
            attacker,
            target,
            made,
            ..
        } = on;
        // A talent may roll a fumble again (a birth sign's Winner's luck).
        let lucky = (self.state.actors.get(&attacker)).is_some_and(|a| {
            !a.rare().talents.is_empty() && a.talent_mods(&self.content).offence.reroll_fumble
        });
        let mut rng = draw!(
            self,
            "fight/strike/{}/{}",
            self.state.actors.key(attacker),
            self.state.actors.key(target)
        );
        // What turns a hit into nothing comes first, before anything the hit costs or causes.
        let mut blow = combat::strike_with(profile, against, &mut rng, lucky);
        if blow.strike.is_hit() {
            let averted = self.trigger(on.target_at(Moments::AVERT, (profile, blow)), events);
            blow = averted.unwrap_or(blow);
        }
        // Poison lore (`caster.rs`).
        let blow = self.lore_blow(attacker, target, blow);
        // A greater familiar's bite at what its master hexed (`familiar.rs`).
        let blow = self.familiar_bite(attacker, target, blow);
        // Holy wrath's die (`smite.rs`).
        let blow = self.holy_wrathed(attacker, target, blow);
        // Lēohtfōt's momentum, on a bare-handed blow (`gather.rs`).
        let blow = self.momentum_blow((attacker, target), (made.kind, made.with), blow);
        self.share_blow((attacker, target), made, blow)
    }

    /// `blow`, if it is the hit of a natural attack with a `share`, takes that much of `target`'s
    /// maximum hit points, whatever it wears and however it was struck.
    fn share_blow(&self, (attacker, target): (ActorId, ActorId), made: Made, blow: Blow) -> Blow {
        let actors = &self.state.actors;
        let share = (actors.get(&attacker))
            .filter(|_| made.kind == AttackKind::Melee && made.with.is_none())
            .and_then(|me| {
                let n = usize::from(made.natural.unwrap_or(0));
                let def = self.content.creature(me.creature);
                def.natural_attacks().nth(n)
            })
            .map_or(0, |attack| attack.share);
        match actors.get(&target) {
            Some(them) if share > 0 && blow.strike.is_hit() => {
                Blow::plain(damage::share(them.max_hp(), share), blow.kind)
            }
            _ => blow,
        }
    }

    /// What `blow` came to is told, heard, minded, and learned from, and fires what fires on a
    /// hit or a miss, before any harm is done.
    fn blow_lands(
        &mut self,
        on: Stroke,
        found: Found,
        (profile, blow): (&Profile, Blow),
        noisy: bool,
        events: &mut Vec<Event>,
    ) {
        let Stroke {
            attacker,
            target,
            made: Made { kind, .. },
            ..
        } = on;
        let hit = blow.strike.is_hit();
        self.ambushed((attacker, target), found.unseen, blow);
        self.tally_paid(attacker, profile.power.as_ref(), blow);
        if hit {
            self.savage_spent(attacker, events);
        }
        self.glimpse(attacker, target, hit);
        // Fǣgerfōt's gathered Dodge: a miss adds, a hit empties (`gather.rs`).
        self.gather_on(target, kind, blow);
        events.push(Event::Attacked {
            attacker,
            target,
            kind,
            from: on.from,
            to: on.to,
            strike: Some(blow.strike),
            with: on.made.with,
            damage: blow.kind,
            natural: on.made.natural,
            caught: found.caught,
        });
        // A unique weapon's Silent power (the Dierne's).
        if noisy && !on.dummy && !matches!(profile.power, Some(Power::Silent { .. })) {
            self.make_noise(attacker, Act::Attack(kind));
        }
        // Whoever the player attacks minds it (`provoke.rs`).
        if attacker == self.state.player {
            self.provoke(target);
        }
        self.blow_teaches(on, blow);
        // Resources built by blows: a hit and a critical that do harm
        // build the attacker's; being hit at all, soaked or resisted to nothing too, the
        // target's (rage: hits taken before mitigation).
        if let Strike::Hit { critical } = blow.strike {
            self.gain_resource(attacker, Build::Hit);
            if critical {
                self.gain_resource(attacker, Build::Critical);
            }
        }
        if hit {
            self.gain_resource(target, Build::Struck);
            self.trigger(on.target_at(Moments::LANDED, (profile, blow)), events);
        }
        // Weapon abilities (`weapon_ability.rs`) fire on the same events, and on a melee
        // attack's miss by the target's Shield, Dexterity, or Dodge.
        let struck = (on.made, profile.power.as_ref());
        self.resolve_triggers((attacker, target), struck, blow, events);
        let sneak = (found.unseen, blow);
        self.sneak_trigger((attacker, target), struck, sneak, events);
        if hit {
            self.trigger(
                on.attacker_at(Moments::BEFORE_HARM, (profile, blow)),
                events,
            );
        }
    }

    /// What `blow` teaches: the player's stats, the armour worn, and the player's weapon skill
    /// and fighting style.
    fn blow_teaches(&mut self, on: Stroke, blow: Blow) {
        // An attack the player dodged (Dexterity or Dodge made it miss) trains Dodging.
        let dodged = matches!(
            blow.strike,
            Strike::Missed {
                by: Some(Category::Dexterity | Category::Dodge)
            }
        );
        if dodged && on.target == self.state.player && self.trains(Use::Dodge) {
            self.train(Use::Dodge);
        }
        if !on.dummy {
            self.train_fight((on.attacker, on.target), on.made.kind, &blow);
            // The armour worn learns from every attack aimed at it (`armour_skill.rs`).
            self.armour_struck((on.attacker, on.target), blow.strike);
        }
        if blow.strike.is_hit() && on.attacker == self.state.player {
            let level = u32::from(self.level_of(on.target));
            // A miss teaches nothing. The weapon skill first, then the style: their news is said
            // in that order.
            for skill in on.made.skills.trained() {
                self.practise_on(on.target, (on.made.kind, skill), level);
            }
        }
    }

    /// `blow`'s damage, if it does any, and what a kill or a wound brings at once.
    fn blow_harms(
        &mut self,
        on: Stroke,
        found: Found,
        (profile, blow): (&Profile, Blow),
        events: &mut Vec<Event>,
    ) {
        let Stroke {
            attacker,
            target,
            made: Made { kind, .. },
            ..
        } = on;
        if blow.damage <= 0 {
            return;
        }
        if profile.power != Some(Power::Silent { blood: false }) {
            self.bleed((attacker, target), on.from, kind, blow);
        }
        if self.hurt(target, blow.damage, Harm::Actor(attacker), events) {
            // A unique weapon's Devour power (Gorb's, `devour.rs`).
            if profile.power == Some(Power::Devour) {
                self.devour(attacker, target, events);
            }
            self.train_kill((attacker, target), kind);
            // Of Siphoning and of the Hunt: a kill of one's own close by (`siphon.rs`).
            self.siphon(attacker, (target, on.to));
            let kill = Moments::on(Trigger::Kill);
            self.trigger(on.attacker_at(kill, (profile, blow)), events);
            // A sneak attack that kills: Vanishing act (`thief.rs`).
            if found.unseen {
                self.vanishing_act(attacker, events);
            }
        } else {
            let big = Moments::on(Trigger::BigHit);
            self.big_hit_trigger(on.attacker_at(big, (profile, blow)), events);
            // The wound, and what a hit causes besides its damage (a unique weapon's Inflict).
            self.after_blow(attacker, target, kind, (&blow, &profile.on_hit), events);
            self.trigger(on.target_at(Moments::WOUND_TAKEN, (profile, blow)), events);
            self.trigger(
                on.attacker_at(Moments::WOUND_DEALT, (profile, blow)),
                events,
            );
        }
    }

    /// What follows `blow` once its harm is done, harm or none.
    fn blow_followed(
        &mut self,
        on: Stroke,
        (profile, blow): (&Profile, Blow),
        events: &mut Vec<Event>,
    ) {
        let Stroke {
            attacker,
            target,
            made,
            ..
        } = on;
        self.absorbed(target, blow.heals, events);
        // Scrift's penance by blows: the wielder's prayer strain (`shrive.rs`).
        self.shriven(attacker, target, profile, blow);
        if blow.strike.is_hit() {
            // A familiar's touch is its master's hex (`familiar.rs`), on a hit that leaves it
            // alive.
            self.familiar_touch(attacker, target, made.kind, events);
            // A unique weapon's Spread: the wielder's hexes on it spread (`spread.rs`).
            self.spread_hexes((attacker, target), (made.kind, profile), events);
            self.trigger(on.attacker_at(Moments::HARM_DONE, (profile, blow)), events);
            self.trigger(on.target_at(Moments::HARM_TAKEN, (profile, blow)), events);
        }
        // Drowning grip: a hit holds, a miss or another target lets go.
        self.grip(attacker, target, made.kind, &blow, events);
        let bashes = (made.with).is_some_and(|o| self.content.object(o).bash.is_some());
        if bashes && made.kind == AttackKind::Melee {
            let bash = Moments::on(Trigger::Bash);
            self.trigger(on.attacker_at(bash, (profile, blow)), events);
        }
    }
}
