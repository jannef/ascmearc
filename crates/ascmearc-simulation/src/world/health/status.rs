//! Status effects and passive healing in the world; the
//! rules of one actor's effects are [`crate::status`], the statuses data
//! ([`crate::content::StatusDef`]).
//!
//! - **Causes**: a blow that hits and leaves its target alive ([`World::after_blow`]) causes
//!   every status whose `wound` it meets (bleeding: a big hit or a confirmed critical), then each
//!   `on_hit` effect of the attack (a giant rat's bite may poison, or expose its target to filth
//!   fever: `world/health/disease.rs`), each with one draw of the gameplay stream for its chance (none
//!   at 100 %). Other rules call [`World::afflict`].
//!   Every hit that took a hit point by a status's own damage type may give it too (poison,
//!   Poisoned: [`World::hurt_by`]).
//! - **Time**: as the scheduler moves the clock, every actor on the current level lives through
//!   it ([`World::pass_time`]): its effects tick (costing hit points, and mana for a status with
//!   `mana_damage`) and ease, and it gets hit points back at its healing rate and mana at its
//!   mana rate (`world/magic/mana.rs`), in time order, so it makes no difference how the time is cut up
//!   (by a long journey or many short actions). Diseases take their turns and stat damage mends
//!   at their own moments too (`world/health/disease.rs`), and so do the points an alternative resource
//!   gains or loses over time (`world/character/resource.rs`: one that decays to 0 and ends there ends at
//!   that moment). At one moment a hit point back, a point of mana back, and a resource's point
//!   come first, then the ticks, then the easing, then the player's hunger, then a point of stat
//!   damage mending, then the diseases' turns, then food rotting away in its pack
//!   (`world/health/rot.rs`). Actors on other levels are frozen, as with energy, and the dev time skip
//!   passes no time for anyone.
//! - **Healing** ([`World::healing_rate_at`]): normally one hit point per
//!   [`combat::regen_seconds`] of the actor's (effective) Toughness; twice as fast while the
//!   player rests (`[healing] resting`) and three times as fast in a sanctuary (a special
//!   room's `regen`); slowed or stopped by the slowest `regen` of its statuses (bleeding stops
//!   it, poison and disease halve it) and of the diseases that show (marsh ague slows it more),
//!   and stopped while the player is Starving; faster with regeneration
//!   affixes on what it wears and wields.
//! - **Hunger**: the player's nutrition burns as they live through the time, and starving costs
//!   them hit points ([`World::digest`], `hunger.rs`); each change of their hunger state is a
//!   moment of its own, so healing stops exactly when they start to starve.
//! - **Deaths**: a tick that takes the last hit point kills, at that moment, by the status
//!   (`Event::Died`'s `of`, [`crate::world::Death`]'s `of`); the creature counts as killed by whoever
//!   caused the effect ([`crate::status::Effect::by`]). Starving to death is the player's death
//!   by hunger ([`crate::world::Death`]'s `cause`), at its moment too.
//! - **Messages**: the player's statuses beginning and ending are events
//!   ([`Event::Status`]), said as the turn is perceived, in order with the attacks that caused
//!   them ("The giant rat bites you. You feel sick."); a status ending ("The bleeding stops.") is
//!   only logged and lets a rest go on. Nothing is said of a creature's statuses but its death
//!   ("The giant rat bleeds to death."); look mode shows those that show.
//! - **Cures**: [`World::cure`] ends what a named means cures (`cured_by`: magical healing stops
//!   bleeding; diseases list their own), for potions, remedies eaten, and priests.
//! - **Endings**: a status that ends, worn off or cured, may be followed by another (`follows`;
//!   buffs, hexes, and cooldowns are `world/health/buff.rs`).

use crate::action::{AttackKind, Event};
use crate::combat::{self, Blow, Strike};
use crate::content::Effect as ItemEffect;
use crate::content::data_line;
use crate::content::{Affliction, DamageTypeId, DiseaseId, OnHit, StatusId};
use crate::damage::{self, KindSet, Pace};
use crate::hunger::Hunger;
use crate::lang::{Arg, Msg};
use crate::msg;
use crate::rng::draw;
use crate::stats::Stat;
use crate::status::Added;
use crate::time::{Duration, GameTime};
use crate::world::combat::fight::Harm;
use crate::world::health::fear::{Degrees, Fear};
use crate::world::items::untakeable::untakeable_from;
use crate::world::{
    ActorId, Spent, World, character::resource, health::disease, health::rot, magic::mana,
};

/// What happened to an actor at one moment while time passed.
struct Moment {
    /// Hit points its effects cost then.
    damage: i32,
    /// Mana its effects drain then (`mana_damage`).
    drained: i32,
    /// The first status that ticked (the most important) and who caused it: a death is by it.
    by: Option<(StatusId, Option<ActorId>)>,
}

impl World {
    /// Actor `id` comes to suffer `severity` degrees of status `status`, caused by `by` (if
    /// anyone): added to what it has by the status's stacking rule. A status that is a kind of
    /// damage (poison) meets the actor's resistance to it: an immune actor never suffers it, and
    /// each degree is kept off by the resistance's chance ([`World::dose_taken`]). The player is
    /// told when it begins. A unique item the actor wears that wards off the status (Ward) refuses
    /// it, and the player is told so. With Hunter's bond a buff on the player or their companion
    /// lands on the other too (`bond.rs`).
    /// The one way to give an actor a status (a type's innate statuses aside, `aura.rs`).
    pub(crate) fn afflict(
        &mut self,
        id: ActorId,
        status: StatusId,
        severity: u16,
        by: Option<ActorId>,
        events: &mut Vec<Event>,
    ) {
        self.afflict_one(id, status, severity, by, events);
        self.share_buff(id, status, severity, by, events);
    }

    /// Whether a unique item's Ward keeps `status` from actor `id`: never taken, and the player is
    /// told ([`Event::Warded`]).
    pub(super) fn warded(&self, id: ActorId, status: StatusId, events: &mut Vec<Event>) -> bool {
        let ward = (self.state.actors.get(&id)).and_then(|a| a.ward(&self.content, status));
        if ward.is_some() && id == self.state.player {
            events.push(Event::Warded { status });
        }
        ward.is_some()
    }

    /// [`World::afflict`] on `id` alone, never shared.
    pub(in crate::world) fn afflict_one(
        &mut self,
        id: ActorId,
        status: StatusId,
        severity: u16,
        by: Option<ActorId>,
        events: &mut Vec<Event>,
    ) {
        // Nothing comes over the dead player.
        if id == self.state.player && self.state.death.is_some() {
            return;
        }
        // Immune by its type (an animated thing never bleeds), and a
        // wound's status (Bleeding) takes only where there is blood: never on the bloodless.
        let wound = self.content.status(status).wound.is_some();
        if (self.state.actors.get(&id)).is_some_and(|a| {
            let def = self.content.creature(a.creature);
            def.immune.contains(&status)
                || (wound && def.blood.is_none())
                // A talent's immunity (the ratfolk craving's): as its type's.
                || (!a.rare().talents.is_empty()
                    && (a.talent_mods(&self.content).vigour.immune_statuses).contains(&status))
        }) {
            return;
        }
        // Chest-wise: a mimic's grip never holds it.
        if self.content.status(status).hold.is_some() && self.slips(id, by) {
            return;
        }
        if self.warded(id, status, events) {
            return;
        }
        let def = self.content.status(status);
        let severity = match def.damage_type.map(|r| r.id()) {
            None => severity,
            Some(kind) => match self.dose_taken(id, (status, severity), kind) {
                0 => return,
                dose => dose,
            },
        };
        // A hold lasts its turns, drawn (`hold.rs`).
        let severity = self.hold_turns(id, status, severity);
        let def = self.content.status(status);
        let Some(actor) = self.state.actors.get_mut(&id) else {
            return;
        };
        let added = actor
            .edit(&self.content)
            .effects
            .add(status, def, severity, by);
        // One given during the sufferer's own action is not eased by it (`weapon_ability.rs`),
        // nor does a sleep that comes over the player then end with it.
        if (def.per_action || def.sleeps) && self.acting == Some(id) {
            self.fresh.push((id, status));
        }
        // The degree step: a status that kills at its max does (Stiffening, to stone), and one
        // with stages tells the player each degree past the first they live to reach.
        let now = actor.effects.get(status).map_or(0, |e| e.severity);
        let kills = def.kills_at_max && now >= def.max && added != Added::Same;
        let stage = (usize::from(now).checked_sub(1))
            .filter(|&i| i < def.stages.len())
            .filter(|_| added == Added::Worse && id == self.state.player && !kills)
            .map(|_| data_line::status_stage(def, usize::from(now)));
        if added == Added::Began && id == self.state.player {
            events.push(Event::Status {
                actor: id,
                status,
                began: true,
            });
        }
        // A form gives its body as it begins (`form.rs`).
        if added == Added::Began && self.content.status(status).form.is_some() {
            self.reshape(id, Some(status));
        }
        // Rage brings the frenzy (`frenzy.rs`).
        self.settle_stance(id);
        if kills {
            self.killed_at_max(id, status, events);
        } else if let Some(key) = stage {
            self.say(crate::lang::data_line(Arg::said(key)));
        }
    }

    /// The degrees of `status` that take on actor `id`, of a dose of `severity` of damage type
    /// `kind` ([`damage::dose`]): its draws are of the gameplay stream, none on one who resists
    /// nothing of it or everything.
    pub(in crate::world) fn dose_taken(
        &mut self,
        id: ActorId,
        (status, severity): (StatusId, u16),
        kind: DamageTypeId,
    ) -> u16 {
        let percent = self.resistances_of(id).get(Some(kind));
        if percent == 0 {
            return severity;
        }
        let who = self.state.actors.key(id);
        let mut rng = draw!(self, "status/dose/{who}/{}", self.content.status(status).id);
        damage::dose(severity, percent, &mut rng)
    }

    /// What actor `id` resists of the damage type of `status`, in percent (0 for one of none).
    fn resists_status(&self, id: ActorId, status: StatusId) -> i32 {
        (self.content.status(status).damage_type.as_ref())
            .map_or(0, |kind| self.resistances_of(id).get(Some(kind.id())))
    }

    /// Actor `id` takes the harm of `blow` ([`World::hurt`]) and, if it lives and lost a hit
    /// point, a degree of each status that harm of a kind the blow did gives (`harm_gives`:
    /// poison, Poisoned), with no check. Returns whether it died. The one way harm of a damage
    /// type is done.
    pub(in crate::world) fn hurt_by(
        &mut self,
        id: ActorId,
        blow: &Blow,
        harm: Harm,
        events: &mut Vec<Event>,
    ) -> bool {
        let hp = |w: &Self| w.state.actors.get(&id).map(|a| a.hp);
        let before = hp(self);
        if self.hurt(id, blow.damage, harm, events) {
            return true;
        }
        if hp(self) >= before {
            return false;
        }
        let by = match harm {
            Harm::Actor(by) => Some(by),
            _ => None,
        };
        self.harm_gives(id, blow.did, by, events);
        false
    }

    /// Harm of the kinds `did` reached actor `id`: a degree of each status such harm gives.
    pub(in crate::world) fn harm_gives(
        &mut self,
        id: ActorId,
        did: KindSet,
        by: Option<ActorId>,
        events: &mut Vec<Event>,
    ) {
        let content = self.content.clone();
        for (status, def) in content.status_ids() {
            let did = (def.damage_type.as_ref()).is_some_and(|kind| did.has(kind.id()));
            if def.harm_gives > 0 && did {
                self.afflict(id, status, def.harm_gives, by, events);
            }
        }
    }

    /// Actor `id` reached the max of `status`, one that kills there (`kills_at_max`): the status
    /// goes (so nothing lingers on one who rises from the ashes), and it dies of it, by whoever
    /// gave the last degree, as a tick's death is.
    fn killed_at_max(&mut self, id: ActorId, status: StatusId, events: &mut Vec<Event>) {
        let Some(actor) = self.state.actors.get_mut(&id) else {
            return;
        };
        let by = actor.effects.get(status).and_then(|e| e.by);
        actor.edit(&self.content).effects.remove(status);
        // Past any shield (`shield.rs`): stone is no harm it can take.
        let hp = actor.hp.max(1) + actor.shield_at(self.state.time).map_or(0, |s| s.hp);
        let when = self.state.time;
        self.hurt(
            id,
            hp,
            crate::world::combat::fight::Harm::Status {
                of: Some(status),
                by,
                when,
            },
            events,
        );
    }

    /// Cures actor `id` with `cure`, a means named in the statuses' and diseases' `cured_by`
    /// (`antidote`, `remove_disease`): every status of its that the means cures ends (and what
    /// `follows` it begins), and every disease (showing or not). Returns whether any did.
    pub(crate) fn cure(&mut self, id: ActorId, cure: &str, events: &mut Vec<Event>) -> bool {
        let content = self.content.clone();
        let Some(actor) = self.state.actors.get(&id) else {
            return false;
        };
        let cures = |by: &[String]| by.iter().any(|c| c == cure);
        let cured: Vec<StatusId> = (actor.effects.iter())
            .map(|e| e.status)
            .filter(|&s| cures(&content.status(s).cured_by))
            .collect();
        let healed: Vec<DiseaseId> = (actor.rare().diseases.iter())
            .map(|i| i.disease)
            .filter(|&d| cures(&content.disease(d).cured_by))
            .collect();
        self.end_statuses(id, &cured, events);
        for &disease in &healed {
            self.end_disease(id, disease, events);
        }
        !cured.is_empty() || !healed.is_empty()
    }

    /// A blow by `attacker` with an attack of `kind` hit `target` and left it alive: the
    /// statuses its wound causes (bleeding from a big hit or a confirmed critical), then `made`,
    /// the `on_hit` effects its profile carries, each by its chance (a natural attack's, its
    /// type's throw's, a unique weapon's Inflict power).
    pub(in crate::world) fn after_blow(
        &mut self,
        attacker: ActorId,
        target: ActorId,
        kind: AttackKind,
        (blow, made): (&Blow, &[OnHit]),
        events: &mut Vec<Event>,
    ) {
        if !self.state.actors.contains_key(&target) {
            return;
        }
        self.wounded(target, blow, Some(attacker), events);
        // Staggering blow: a critical confirmed in melee staggers.
        let critical = matches!(blow.strike, Strike::Hit { critical: true });
        let staggers = (self.actor_or_fallen(attacker))
            .and_then(|a| a.talent_mods(&self.content).offence.critical_status);
        if let Some(status) = staggers.filter(|_| critical && kind == AttackKind::Melee) {
            self.afflict(target, status, 1, Some(attacker), events);
        }
        for &hit in made {
            self.rider(attacker, target, hit, events);
        }
    }

    /// An `on_hit` entry `hit` of `attacker`'s falls on `target` by its chance (one draw of the
    /// gameplay stream, below 100 only): a blow's riders, and a gaze's (`gaze.rs`). Fear takes
    /// it by the fear rule ([`World::frighten`]).
    pub(in crate::world) fn rider(
        &mut self,
        attacker: ActorId,
        target: ActorId,
        hit: OnHit,
        events: &mut Vec<Event>,
    ) {
        let lands = hit.chance >= 100
            || draw!(
                self,
                "status/rider/{}/{}",
                self.state.actors.key(attacker),
                self.state.actors.key(target)
            )
            .chance(u32::from(hit.chance));
        if !lands {
            return;
        }
        match hit.what {
            // Fear (a status that flees) is the fear rule's (`fear.rs`), its Willpower
            // difficulty the rider's (the loader asks for one).
            Affliction::Status {
                status,
                severity,
                check: Some((_, difficulty)),
            } if self.content.status(status).flees => {
                let fear = Fear {
                    source: "rider",
                    status,
                    difficulty,
                    degrees: Degrees::Fixed(severity),
                    mindless: false,
                };
                self.frighten(Some(attacker), target, fear, events);
            }
            Affliction::Status {
                status,
                severity,
                check,
            } => {
                // A status with a check (a creature's always has one: its own, else its
                // status's `rider_check`) is resisted as a drain is (`drain.rs`).
                let resisted = check.is_some_and(|(stat, difficulty)| {
                    self.resists(target, Some(attacker), stat, difficulty, 0)
                });
                if !resisted {
                    self.afflict(target, status, severity, Some(attacker), events);
                }
            }
            Affliction::Hold { status, check, .. } => {
                // A grab may be slipped as a status is resisted.
                let slipped = check.is_some_and(|(stat, difficulty)| {
                    self.resists(target, Some(attacker), stat, difficulty, 0)
                });
                if !slipped {
                    self.afflict(target, status, 1, Some(attacker), events);
                }
            }
            Affliction::Disease(disease) => {
                self.expose(target, disease, Some(attacker));
            }
            Affliction::Drain(drain) => self.drain(target, drain, Some(attacker), events),
        }
    }

    /// `target` took `blow`, dealt by `by` (none for a trap's), and lives: the
    /// statuses its wound causes (bleeding from a big hit or a confirmed critical, of a kind
    /// that wounds that way: slashing and piercing bleed, a club and a fireball do not).
    pub(in crate::world) fn wounded(
        &mut self,
        target: ActorId,
        blow: &Blow,
        by: Option<ActorId>,
        events: &mut Vec<Event>,
    ) {
        let content = self.content.clone();
        let Some(victim) = self.state.actors.get(&target) else {
            return;
        };
        let critical = matches!(blow.strike, Strike::Hit { critical: true });
        let big = combat::big_hit(blow.damage, victim.max_hp());
        let vigour = &victim.talent_mods(&content).vigour;
        let (clots, thin) = (vigour.clotting, vigour.wound_more);
        for (status, def) in content.status_ids() {
            let degrees = (def.wound.as_ref())
                .filter(|w| w.caused_by(blow.kind))
                .map_or(0, |w| wound_degrees(w, (critical, big), clots, thin));
            if degrees > 0 {
                self.afflict(target, status, degrees, by, events);
            }
        }
    }

    /// [`World::healing_rate_at`] now.
    #[cfg(test)]
    pub(crate) fn healing_rate(&self, id: ActorId) -> u32 {
        self.healing_rate_at(id, self.state.time)
    }

    /// How fast actor `id` gets hit points back at `now`, a moment of [`World::live`], in
    /// percent of the normal pace: the slowest `regen` of its statuses and of the diseases that
    /// show (100 without any), times the resting bonus while the player rests, times the `regen` of
    /// a special room it stands in (a sanctuary: three times), times what the regeneration affixes
    /// of what it wears and wields add (+50 % is half again as fast), with its talents' (Healthy;
    /// Sun-blessed's under the open sun). The one place that decides it. A Starving player gets
    /// none back; disease slows it through Diseased's `regen` and its own. The player heals the
    /// flavour's `birthday_healing` percent as fast on their birthday.
    pub(crate) fn healing_rate_at(&self, id: ActorId, now: GameTime) -> u32 {
        let Some(actor) = self.state.actors.get(&id) else {
            return 0;
        };
        // Starving, no hit point comes back; Another head (a Hydra's pick) heals on.
        if actor.hunger(&self.content) == Some(Hunger::Starving)
            && !(!actor.rare().talents.is_empty()
                && actor.talent_mods(&self.content).vigour.starving_heals)
        {
            return 0;
        }
        // A disease that slows healing slows a quickened one too (`Effects::regen`).
        // Its own pace (a troll's), which a slowing status still slows.
        let innate = self.content.creature(actor.creature).regen;
        let statuses = actor.effects.regen(&self.content, innate);
        let diseases = actor.rare().diseases.regen(&self.content);
        let mut rate = u32::from(if diseases < 100 {
            statuses.min(diseases)
        } else {
            statuses
        });
        if self.resting() && id == self.state.player {
            // Resting's pace, and half again with Fast healer.
            let faster = actor.talent_mods(&self.content).vigour.resting_percent;
            let resting = u32::from(self.content.healing().resting);
            let resting = resting * u32::try_from((100 + faster).max(0)).unwrap_or(0) / 100;
            rate = rate * resting / 100;
        }
        let room = (self.state.levels.get(actor.level.as_str())).map_or(100, |level| {
            level.effects_at(&self.content, actor.pos).regen()
        });
        let rate = rate * room / 100;
        // Then the regeneration of what it wears and wields, and its talents' (Healthy).
        let talents = actor.talent_mods(&self.content);
        let faster = actor.mods().get(ItemEffect::Regeneration) + talents.vigour.healing_percent;
        let percent = u32::try_from((100 + faster).max(0)).unwrap_or(0);
        rate * percent / 100 * self.birthday_healing(id, now) / 100
    }

    /// `seconds` of game time from `start` pass for actors `ids` (on the current level, in
    /// schedule order): each lives through them ([`World::live`]), then holds the level's anchor
    /// ([`World::level_anchor`]: after, so a stretch longer than its easing never lets it lapse
    /// before anyone acts). Some may die.
    pub(in crate::world) fn pass_time(
        &mut self,
        ids: impl Iterator<Item = ActorId>,
        start: GameTime,
        seconds: u64,
        events: &mut Vec<Event>,
    ) {
        let level = self.state.current();
        let anchors = level.any_place(level.focus_bound(), |r| r.no_teleport);
        for id in ids {
            let before = self.regenerating_hp(id);
            self.live(id, start, seconds, events);
            self.say_wounds_close(id, before);
            if anchors {
                self.level_anchor(id, events);
            }
        }
    }

    /// Whether `seconds` of game time from `start` change nothing for creature `id` (not the
    /// player): at full hit points and mana, with no effects, diseases, stat damage, resources,
    /// hunger, birthday, or food in its pack to rot. Then [`World::live`] only empties its
    /// healing banks, without working out its paces (a full floor's creatures
    /// live through every moment of a rest).
    fn untouched_by(&self, id: ActorId, start: GameTime, seconds: u64) -> bool {
        let content = &self.content;
        let Some(actor) = self.state.actors.get(&id) else {
            return false;
        };
        id != self.state.player
            && actor.hp > 0
            && actor.effects.is_empty()
            && actor.rare().diseases.is_empty()
            && actor.rare().damage.is_none()
            && actor.rare().resources.is_empty()
            && actor.rare().satiation.is_none()
            && rot::until_rots(&actor.inventory, content, start, &Default::default()).is_none()
            && self
                .until_birthday_turns(id, start)
                .is_none_or(|b| b >= seconds)
            && actor.is_whole()
    }

    /// Actor `id` is rid of every status of a damage type it is immune to.
    fn shake_off(&mut self, id: ActorId, events: &mut Vec<Event>) {
        let Some(actor) = self.state.actors.get(&id) else {
            return;
        };
        let gone: Vec<StatusId> = (actor.effects.iter())
            .map(|e| e.status)
            .filter(|&s| self.resists_status(id, s) >= damage::IMMUNE)
            .collect();
        self.end_statuses(id, &gone, events);
    }

    /// The pace of each effect of actor `id`: its status's own, by its talents, then by what it
    /// resists of its damage type.
    fn status_paces(&self, id: ActorId) -> Vec<(StatusId, Pace)> {
        let Some(actor) = self.state.actors.get(&id).filter(|a| !a.effects.is_empty()) else {
            return Vec::new();
        };
        let talents = actor.talent_mods(&self.content);
        (actor.effects.iter())
            .map(|e| {
                let eases = (self.content.status(e.status).eases)
                    .map(|every| talents.vigour.eases_every(e.status, every));
                (e.status, Pace::at(eases, self.resists_status(id, e.status)))
            })
            .collect()
    }

    /// `seconds` of game time from `start` pass for actor `id`: its effects tick and ease, it
    /// heals and gets mana back, (the player) hungers, its stat damage mends, its diseases take
    /// their turns, (the player) the dawn or their doom comes, and the food in its pack rots away,
    /// each at the moment it happens, until the time is up or it dies.
    fn live(&mut self, id: ActorId, start: GameTime, seconds: u64, events: &mut Vec<Event>) {
        // Appraise's hourly look at what the player carries.
        if id == self.state.player {
            self.appraise_hours(start, seconds);
        }
        self.forget_full_pool(id);
        // Nothing to live through (and nothing in its pack that rots).
        if self.untouched_by(id, start, seconds) {
            if let Some(actor) = self.state.actors.get_mut(&id) {
                (actor.regen, actor.mana_regen) = (0, 0);
            }
            return;
        }
        let content = self.content.clone();
        // What rotted away while it was frozen (on another level, or over a dev skip) goes first.
        self.rot_pack(id, start);
        if id == self.state.player {
            self.appraise_carried(seconds);
        }
        let mut passed = 0;
        while passed < seconds {
            self.shake_off(id, events);
            let now = start + Duration::seconds(passed);
            let rate = self.healing_rate_at(id, now);
            let birthday = self.until_birthday_turns(id, now);
            let mana_rate = self.mana_rate(id);
            let hungrier = self.until_hungrier(id);
            let paces = self.resource_paces(id);
            let dated = self.until_dawn_or_doom(id, now);
            // A hold's harm where its holder's attack names its own (`hold.rs`).
            let harms = self.hold_harms(id);
            let paced = self.status_paces(id);
            // What never rots away from its pack (`untakeable.rs`).
            let state = &mut *self.state;
            let kept = untakeable_from(&state.quests, state.player, id);
            let Some(actor) = state.actors.get_mut(&id) else {
                return;
            };
            if actor.hp <= 0 {
                return;
            }
            let left = seconds - passed;
            let rots = rot::until_rots(
                &actor.inventory,
                &content,
                start + Duration::seconds(passed),
                kept,
            );
            if actor.effects.is_empty()
                && hungrier.is_none()
                && actor.rare().diseases.is_empty()
                && actor.rare().damage.is_none()
                && rots.is_none_or(|r| r > left)
                && crate::resource::until_next(&actor.rare().resources, &content, &paces)
                    .is_none_or(|r| r > left)
                && birthday.is_none_or(|b| b >= left)
                && dated.is_none_or(|c| c > left)
            {
                heal(actor, left, rate);
                mana::regain(actor, left, mana_rate);
                if !actor.rare().resources.is_empty() {
                    crate::resource::pass(&mut actor.rare_mut().resources, &content, &paces, left);
                }
                return;
            }
            // Up to the next moment something happens: a tick, an easing, a hit point or a point
            // of mana back, a change in its hunger (a new state, a hit point lost to starving), a
            // disease's turn, a point of stat damage mended, or food in its pack rotting away.
            let healed = need(actor).filter(|_| rate > 0).map(|need| {
                let bank = u64::from(actor.regen);
                need.saturating_sub(bank).div_ceil(u64::from(rate)).max(1)
            });
            let step = [
                hungrier,
                // The birthday's start or end: the healing pace changes then.
                birthday.map(|b| b.max(1)),
                disease::until_next(actor),
                // The dawn, at 06:00 (`dawn.rs`), or the player's doom.
                dated.map(|c| c.max(1)),
                rots.map(|r| r.max(1)),
                healed,
                mana::until_regained(actor, mana_rate),
                crate::resource::until_next(&actor.rare().resources, &content, &paces),
            ];
            let mut step = step.into_iter().flatten().fold(left, u64::min);
            // What of the talents' sum this pass reads, kept apart from the actor it changes
            // below (empty lists, so nothing is allocated, for an actor without such talents).
            let talents = actor.talent_mods(&content);
            let numb_while = (talents.martial.unstoppable.as_ref())
                .map(|u| u.numb.clone())
                .zip(talents.martial.rage_status(&content));
            let wrath = talents.faith.holy_wrath.map(|w| w.status);
            let mended_by = talents.vigour.mended_by;
            let mut mended = 0;
            let pace = |s: StatusId| {
                (paced.iter().find(|&&(status, _)| status == s))
                    .map_or(Pace::at(content.status(s).eases, 0), |&(_, pace)| pace)
            };
            for e in actor.effects.iter() {
                let (def, pace) = (content.status(e.status), pace(e.status));
                step = (e.until_tick(def, pace).into_iter())
                    .chain(e.until_eases_every(pace.eases))
                    .fold(step, u64::min);
            }
            passed += step;
            heal(actor, step, rate);
            mana::regain(actor, step, mana_rate);
            // A resource's point gained or lost; one that decays to 0 and
            // ends there ends now, and the status it brought with it (the rage's Raging).
            let mut gone = Vec::new();
            // Only an actor that holds a pool has any to pass (most hold none: no block made).
            let ended = match actor.rare().resources.is_empty() {
                true => Vec::new(),
                false => {
                    crate::resource::pass(&mut actor.rare_mut().resources, &content, &paces, step)
                }
            };
            for ended in ended {
                gone.extend(resource::ended(actor, &content, ended, events));
            }
            let mut moment = Moment {
                damage: 0,
                drained: 0,
                by: None,
            };
            // Unstoppable: while raging, some statuses tick nothing.
            let numb: &[StatusId] = match &numb_while {
                Some((numb, rage)) if actor.effects.has(*rage) => numb,
                _ => &[],
            };
            // Holy wrath's turns, each paid for below (`holy_wrath.rs`).
            let mut wrath_turns = 0;
            // Only an actor with a status has one to tick (an edit makes its numbers again).
            let who = actor.key;
            if !actor.effects.is_empty() {
                for e in actor.edit(&content).effects.iter_mut() {
                    let (def, pace) = (content.status(e.status), pace(e.status));
                    let (mut ticks, eased) = e.advance_every(def, pace, step);
                    let eased = u16::try_from(eased).unwrap_or(u16::MAX);
                    e.severity = e.severity.saturating_sub(eased);
                    if let Some((banked, every)) = e.left_over(def) {
                        let mut rng = state.draws.keyed(
                            state.seed,
                            state.time.seconds(),
                            format_args!("status/last/{who}/{}", def.id),
                        );
                        ticks += u64::from(rng.below(every) < banked);
                    }
                    if Some(e.status) == wrath {
                        wrath_turns += ticks;
                    }
                    if ticks > 0 && !numb.contains(&e.status) {
                        let damage = (harms.iter().find(|(s, _)| *s == e.status))
                            .map_or(def.damage, |&(_, d)| d);
                        let mut cost = u64::from(damage) * ticks;
                        // Inside out: it mends, in place of the harm.
                        if let Some((_, hp)) = mended_by.filter(|&(s, _)| s == e.status) {
                            mended += hp.saturating_mul(i32::try_from(ticks).unwrap_or(i32::MAX));
                            cost = 0;
                        }
                        moment.damage += i32::try_from(cost).unwrap_or(i32::MAX);
                        let drain = u64::from(def.mana_damage) * ticks;
                        let drain = i32::try_from(drain).unwrap_or(i32::MAX);
                        moment.drained = moment.drained.saturating_add(drain);
                        // One that costs no hit points is no harm (Holy wrath, Ebbing).
                        if cost > 0 {
                            moment.by.get_or_insert((e.status, e.by));
                        }
                    }
                }
            }
            if mended > 0 {
                actor.hp = actor
                    .hp
                    .saturating_add(mended)
                    .min(actor.max_hp())
                    .max(actor.hp);
            }
            mana::drain(actor, moment.drained);
            let unpaid = crate::world::classes::holy_wrath::upkeep(actor, &content, wrath_turns);
            // Edited only when one is spent: an edit makes its numbers again (`actor_derived.rs`).
            let any_spent = actor.effects.iter().any(|e| e.severity == 0);
            let mut spent = match any_spent {
                true => actor.edit(&content).effects.drop_spent(),
                false => Vec::new(),
            };
            spent.extend(gone);
            spent.extend(unpaid);
            let due = disease::pass(actor, &content, step);
            // The ticks' harm first, then starving's: whichever takes the last hit point kills.
            let when = start + Duration::seconds(passed);
            if let Some((status, by)) = moment.by {
                let of = Some(status);
                if self.hurt(id, moment.damage, Harm::Status { of, by, when }, events) {
                    return;
                }
            }
            let (starved, hunger) = self.digest(id, step);
            if starved > 0 {
                if self.hurt(id, starved, Harm::Starving(when), events) {
                    return;
                }
                self.starving_stops_rest(id);
            }
            self.train_shaking_off(id, &spent);
            self.ended(id, &spent, events);
            if let Some(before) = hunger {
                self.hunger_news(before);
            }
            for disease in due {
                if !self.disease_turn(id, disease, when, events) {
                    return;
                }
            }
            self.rot_pack(id, when);
            if self.profane_takes(id, when) {
                return;
            }
            self.dawn(id, when);
        }
    }

    /// The dev action `afflict:STATUS` ([`crate::action::Action::Afflict`]): the player suffers
    /// status `id` at severity 1. Refused for an unknown status, and for the one diseases show
    /// as. Takes no time.
    pub(in crate::world) fn afflict_dev(&mut self, id: &str, events: &mut Vec<Event>) -> Spent {
        let Some(status) = self.content.status_id(id) else {
            return self.refuse(Msg::new(msg::health::NO_STATUS).role("id", Arg::id(id)));
        };
        if self.content.disease_status() == Some(status) {
            return self
                .refuse(Msg::new(msg::health::STATUS_COMES_OF_DISEASE).role("id", Arg::id(id)));
        }
        // A status a resource brings lasts while that is held: Raging
        // comes of Rage.
        if let Some(r) = (self.content.resources().iter()).find(|r| r.status == Some(status)) {
            let resource = r.id.to_string();
            return self.refuse(
                Msg::new(msg::health::STATUS_COMES_OF_RESOURCE)
                    .role("id", Arg::id(id))
                    .role("resource", Arg::id(resource)),
            );
        }
        let player = self.state.player;
        self.afflict(player, status, 1, None, events);
        Spent::NoTime
    }
}

/// The degrees of wound `w` a hit causes, a `critical`, a `big` one, or both, on one whose blood
/// `clots` (Clotting: a big hit wounds them no more, a critical a degree less) or whose skin is
/// `thin` (Thin-skinned: so many degrees more of a big hit that wounds).
pub(super) fn wound_degrees(
    w: &crate::content::Wound,
    (critical, big): (bool, bool),
    clots: bool,
    thin: u16,
) -> u16 {
    let degrees = match (clots, critical) {
        (false, _) => w.degrees(critical, big),
        (true, false) => 0,
        (true, true) => w.degrees(true, big).saturating_sub(1),
    };
    match big && degrees > 0 {
        true => degrees.saturating_add(thin),
        false => degrees,
    }
}

/// Hit points back for `actor` over `seconds` at `rate` percent of the normal pace: its
/// progress ([`crate::world::Actor::regen`]) grows by `rate` a second, and every
/// [`combat::regen_seconds`] × 100 of it is a hit point. Nothing at full health (the progress is
/// dropped) or dead.
fn heal(actor: &mut crate::world::Actor, seconds: u64, rate: u32) {
    let Some(need) = need(actor) else {
        actor.regen = 0;
        return;
    };
    let max = actor.max_hp();
    let banked = u64::from(actor.regen).saturating_add(seconds.saturating_mul(u64::from(rate)));
    let gained = i32::try_from(banked / need).unwrap_or(i32::MAX);
    actor.hp = actor.hp.saturating_add(gained).min(max);
    actor.regen = if actor.hp >= max {
        0
    } else {
        u32::try_from(banked % need).unwrap_or(0)
    };
}

/// The progress `actor` needs for a hit point back ([`crate::world::Actor::regen`]); `None` when it
/// heals no more: at full health, or dead.
fn need(actor: &crate::world::Actor) -> Option<u64> {
    let toughness = actor.effective_stats().score(Stat::Toughness);
    (actor.hp > 0 && actor.hp < actor.max_hp())
        .then(|| u64::from(combat::regen_seconds(toughness)) * 100)
}
