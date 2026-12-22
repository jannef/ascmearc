//! Diseases in the world; the rules of one actor's infections are
//! [`crate::disease`], the diseases data ([`crate::content::DiseaseDef`]).
//!
//! - **Exposure** ([`World::expose`]): a bite whose `on_hit` names a disease (its chance drawn
//!   first, [`World::after_blow`]), the terrain a disease is caught in as the player steps onto
//!   it ([`World::wade`]), or a named source a rule exposes an actor to ([`World::expose_to`]:
//!   eating a rotten corpse). An actor that does not carry the disease yet makes a check
//!   ([`crate::check`]: 2d12 plus its modifier in the disease's `check` stat, and the player's
//!   race's `disease_check`, against its `difficulty`, [`World::disease_modifier`]); failing
//!   it, it catches it ([`World::infect`]): it incubates for its
//!   `incubation`, rolled in days. Nothing of this is said or shown.
//! - **Its turns** ([`World::disease_turn`], as the clock moves: `World::live`): at the end of
//!   its incubation it shows (its `onset` is said, and the actor is Diseased, the status
//!   diseases show as); then every `interval` days it progresses: a check. A failure costs its
//!   `damage` (stat damage, [`crate::stats::StatDamage`]) and `hp`, and says its next symptom;
//!   a win counts toward `recovery`, and that many in a row shake it off (its `recovered` is
//!   said; with none left showing, Diseased ends). The sufferer knows which disease it is after
//!   its first progression.
//! - **Stat damage** never takes a score below 1, and its hit point damage never takes the last
//!   one, unless the disease `kills`: then a progression that takes the last hit point, or
//!   Toughness to 0, kills (by Diseased, `Event::Died`'s `of`; credited to whoever gave it).
//!   Toughness damage lowers the most hit points (what is left is cut down to them). Once no
//!   disease shows, a point of each damaged stat mends every day ([`mending`]).
//! - **Healing**: while a disease shows, hit points come back at the slowest of Diseased's
//!   `regen` and the disease's own (`World::healing_rate`).
//! - **Cures**: [`World::cure`] ends the diseases that list the means in their `cured_by`,
//!   showing or not; nothing applies one yet (potions and priests will).

use crate::action::{DiseaseNews, Event};
use crate::check::check;
use crate::content::{Content, DiseaseId, Effect, TerrainId};
use crate::lang::{Arg, Msg};
use crate::msg;
use crate::rng::draw;
use crate::skills::Use;
use crate::stats::Stat;
use crate::talent::TalentMods;
use crate::time::{DAY, GameTime};
use crate::world::combat::fight::Harm;
use crate::world::{Actor, ActorId, Spent, World};

/// The odds of a `per_hour` chance are out of this many percent-seconds: 100 % of an hour.
const PER_HOUR: u64 = 100 * crate::time::HOUR;

impl World {
    /// Actor `id` is exposed to `disease`, by `by` (if anyone): unless it carries the disease
    /// already, it resists with a check (two draws), which trains the stat when made, and
    /// catches it if that fails. Returns whether it caught it. Nothing is said: the sufferer
    /// finds out when it shows. The one way to expose an actor to a disease.
    pub(crate) fn expose(&mut self, id: ActorId, disease: DiseaseId, by: Option<ActorId>) -> bool {
        let def = self.content.disease(disease);
        let Some(actor) = self.state.actors.get(&id) else {
            return false;
        };
        if actor.rare().diseases.has(disease) {
            return false;
        }
        // Purity of body: never caught, nothing rolled.
        if actor.talent_mods(&self.content).vigour.disease_immune {
            return false;
        }
        // Immune by its type: nothing lives in it to sicken.
        let immune = &self.content.creature(actor.creature).immune;
        if (self.content.disease_status()).is_some_and(|s| immune.contains(&s)) {
            return false;
        }
        let (stat, difficulty) = (def.check, def.difficulty);
        let modifier = self.disease_modifier(actor, stat);
        // Know your enemy (Knowledge, `knowledge.rs`): a disease a creature's attack carries.
        let modifier = modifier.saturating_add(self.resisting(id, by));
        if check(
            &mut draw!(self, "disease/expose/{}", self.state.actors.key(id)),
            modifier,
            difficulty,
        ) {
            self.train_resisting(id, stat);
            return false;
        }
        self.infect(id, disease, by)
    }

    /// What `actor` adds to a check against a disease whose `check` stat is `stat`: its
    /// modifier in the stat (of the effective score), its talents' bonus
    /// (Strong constitution, and what adds to every check of the stat: Iron will), and the player's race's `disease_check`
    /// (ratfolk shrug diseases off).
    pub(in crate::world) fn disease_modifier(&self, actor: &Actor, stat: Stat) -> i32 {
        let race = self.state.race_of(&self.content, actor);
        let talents = actor.talent_mods(&self.content);
        (actor.check_modifier(&self.content, stat))
            .saturating_add(talents.vigour.disease_checks)
            .saturating_add(actor.mods().get(Effect::DiseaseCheck))
            .saturating_add(race.map_or(0, |r| r.disease_check))
    }

    /// Actor `id` catches `disease`, given by `by` (if anyone): it incubates for its
    /// `incubation` (rolled, in days). Returns whether it did: not when it carries it already.
    pub(crate) fn infect(&mut self, id: ActorId, disease: DiseaseId, by: Option<ActorId>) -> bool {
        let def = self.content.disease(disease);
        if !(self.state.actors.get(&id)).is_some_and(|a| !a.rare().diseases.has(disease)) {
            return false;
        }
        let mut rng = draw!(self, "disease/incubation/{}", self.state.actors.key(id));
        let days = u64::try_from(def.incubation.roll(&mut rng).max(1)).unwrap_or(1);
        (self.state.actors.get_mut(&id))
            .is_some_and(|a| a.rare_mut().diseases.catch(disease, days * DAY, by))
    }

    /// Actor `id` is exposed to every disease caught from `source` (one of
    /// [`crate::content::SOURCES`]: `rotten_food`), in disease order. Eating a rotten corpse
    /// (`world/health/eat.rs`) exposes the eater here.
    pub(crate) fn expose_to(&mut self, id: ActorId, source: &str) {
        let caught: Vec<DiseaseId> = (self.content.disease_ids())
            .filter(|(_, def)| def.caught.iter().any(|c| c == source))
            .map(|(disease, _)| disease)
            .collect();
        for disease in caught {
            self.expose(id, disease, None);
        }
    }

    /// The player stepped onto `terrain`, a step of `seconds`: for every disease caught there
    /// that they do not carry, one draw for its chance (`per_hour` percent an hour, by the
    /// step's length; none when it is sure), then exposure. Creatures do not catch diseases
    /// from the land, nor does one with Nature's ward (no draw). A wading step may also earn Swim
    /// a mark, whoever wades ([`Use::Wade`]); deep water has marks of its own (`swim.rs`).
    pub(in crate::world) fn wade(&mut self, terrain: TerrainId, seconds: u64) {
        let player = self.state.player;
        let content = self.content.clone();
        let def = content.terrain(terrain);
        if self.wading_step(def) && !def.swim && self.trains(Use::Wade) {
            self.train(Use::Wade);
        }
        // A strong swimmer never catches anything wading, nor does one
        // with Nature's ward.
        let mods = self.state.player().talent_mods(&content);
        if mods.movement.swimmer || mods.movement.wading_proof {
            return;
        }
        for (disease, def) in content.disease_ids() {
            let Some(wading) = def
                .wading
                .as_ref()
                .filter(|w| w.terrain.iter().any(|t| t.id() == terrain))
            else {
                continue;
            };
            if self.state.player().rare().diseases.has(disease) {
                continue;
            }
            let odds = u64::from(wading.per_hour).saturating_mul(seconds.max(1));
            let sure = odds >= PER_HOUR;
            if sure || u64::from(draw!(self, "disease/wade/player").below(PER_HOUR as u32)) < odds {
                self.expose(player, disease, None);
            }
        }
    }

    /// The turn of actor `id`'s `disease` came, at `when`: its onset, or a progression (a
    /// check; a failure costs its damage). Returns whether the actor lives on.
    pub(in crate::world) fn disease_turn(
        &mut self,
        id: ActorId,
        disease: DiseaseId,
        when: GameTime,
        events: &mut Vec<Event>,
    ) -> bool {
        let content = self.content.clone();
        let def = content.disease(disease);
        let player = self.state.player;
        let interval = u32::try_from(def.interval_seconds()).unwrap_or(u32::MAX);
        let Some(actor) = self.state.actors.get(&id) else {
            return false;
        };
        let modifier = self.disease_modifier(actor, def.check);
        let Some(actor) = self.state.actors.get_mut(&id) else {
            return false;
        };
        let talents = actor.talent_mods(&content);
        let recovery = recovery_of(def, &talents);
        // Ageless (an elf's): the progressions come further apart.
        let interval = match talents.vigour.disease_interval_percent {
            0 => interval,
            percent => {
                let scaled = TalentMods::scaled(u64::from(interval), percent).max(1);
                u32::try_from(scaled).unwrap_or(u32::MAX)
            }
        };
        let key = actor.key;
        let Some(infection) = (actor.rare_held_mut()).and_then(|r| r.diseases.get_mut(disease))
        else {
            return true;
        };
        infection.left = interval;
        let by = infection.by;
        if !infection.shown {
            infection.shown = true;
            if id == player {
                let news = DiseaseNews::Onset;
                self.counts.perceivable += 1;
                events.push(Event::Disease {
                    actor: id,
                    disease,
                    news,
                });
            }
            if let Some(status) = content.disease_status() {
                self.afflict(id, status, 1, by, events);
            }
            return true;
        }
        infection.progressions = infection.progressions.saturating_add(1);
        let n = infection.progressions;
        // The check and the damage of a failed one: one stream (`disease/turn/<actor>`).
        let mut rng = draw!(self, "disease/turn/{key}");
        if check(&mut rng, modifier, def.difficulty) {
            infection.streak = infection.streak.saturating_add(1);
            if def.recovers() && infection.streak >= recovery {
                self.end_disease(id, disease, events);
            }
            self.train_resisting(id, def.check);
            return true;
        }
        infection.streak = 0;
        // The damage of a failed check, stat by stat in display order, then hit points.
        let mut no_toughness = false;
        for stat in Stat::ALL {
            let dice = def.damage[stat];
            if dice.is_zero() {
                continue;
            }
            let points = dice.roll(&mut rng);
            let score = actor.stats.score(stat);
            let gone = actor.edit(&content).rare().damage.take(stat, points, score);
            no_toughness |= gone && stat == Stat::Toughness;
        }
        let lost = def.hp.map_or(0, |hp| hp.roll(&mut rng));
        if id == player {
            let news = DiseaseNews::Worse(n);
            self.counts.perceivable += 1;
            events.push(Event::Disease {
                actor: id,
                disease,
                news,
            });
        }
        // No Toughness left kills; a point of it comes back first, for one who is spared to live
        // by. Else the hit points go (never the last one unless it kills), and what is left is
        // cut down to the new most.
        let of = content.disease_status();
        let harm = if def.kills {
            Harm::Status { of, by, when }
        } else {
            Harm::Spared
        };
        if def.kills && no_toughness {
            if let Some(actor) = self.state.actors.get_mut(&id) {
                actor.edit(&content).rare().damage.mend_one(Stat::Toughness);
            }
            if !self.undo_death(id, harm, events) {
                self.dies(id, by, of, when, events);
                return false;
            }
        } else if self.hurt(id, lost, harm, events) {
            return false;
        }
        let Some(actor) = self.state.actors.get_mut(&id) else {
            return false;
        };
        actor.hp = actor.hp.min(actor.max_hp());
        // Damage to the mental stats lowers the most mana the same way.
        actor.mana = actor.mana.min(actor.max_mana());
        true
    }

    /// Actor `id` is rid of `disease`: shaken off or cured. The player is told if it showed;
    /// with no disease left showing, Diseased ends.
    pub(in crate::world) fn end_disease(
        &mut self,
        id: ActorId,
        disease: DiseaseId,
        events: &mut Vec<Event>,
    ) {
        let player = self.state.player;
        let status = self.content.disease_status();
        let Some(actor) = self.state.actors.get_mut(&id) else {
            return;
        };
        let Some(gone) = actor.rare_mut().diseases.remove(disease) else {
            return;
        };
        if gone.shown && id == player {
            let news = DiseaseNews::Recovered;
            events.push(Event::Disease {
                actor: id,
                disease,
                news,
            });
        }
        // Not `ended`: the status only stands for the diseases that show, and has no end of its own.
        if let Some(status) = status
            && !actor.rare().diseases.shows()
            && actor.edit(&self.content).effects.remove(status)
            && id == player
        {
            events.push(Event::Status {
                actor: id,
                status,
                began: false,
            });
        }
    }

    /// The dev action `infect:DISEASE` ([`crate::action::Action::Infect`]): the player catches
    /// disease `id`. Refused for an unknown disease, or one they carry already. Takes no time.
    pub(in crate::world) fn infect_dev(&mut self, id: &str) -> Spent {
        let Some(disease) = self.content.disease_id(id) else {
            self.say(Msg::new(msg::health::NO_DISEASE).role("id", Arg::id(id)));
            return Spent::Nothing;
        };
        let player = self.state.player;
        let name = Arg::id(self.content.disease(disease).name.clone());
        if !self.infect(player, disease, None) {
            self.say(Msg::new(msg::health::CARRY_DISEASE_ALREADY).role("name", name.clone()));
            return Spent::Nothing;
        }
        self.say(Msg::new(msg::health::CATCH_DISEASE).role("name", name));
        Spent::NoTime
    }
}

/// How many checks won in a row shake `def` off a sufferer with `talents`: its `recovery`, less
/// what Fever-proof takes off, never under 1.
pub(super) fn recovery_of(def: &crate::content::DiseaseDef, talents: &TalentMods) -> u8 {
    let recovery = i32::from(def.recovery) - talents.vigour.disease_recovery;
    u8::try_from(recovery.max(1)).unwrap_or(def.recovery)
}

/// Whether `actor`'s stat damage mends now: it has some, and no disease shows.
pub(super) fn mending(actor: &Actor) -> bool {
    actor.rare().damage.is_damaged() && !actor.rare().diseases.shows()
}

/// Seconds until the next moment `actor`'s diseases or stat damage do something: a disease's
/// turn, or a point mended. `None`: nothing will.
pub(super) fn until_next(actor: &Actor) -> Option<u64> {
    let mend = mending(actor).then(|| DAY - u64::from(actor.rare().damage.mend));
    actor
        .rare()
        .diseases
        .until_next()
        .into_iter()
        .chain(mend)
        .min()
}

/// `seconds` pass for `actor`'s diseases and stat damage (callers keep them within
/// [`until_next`]): a point of every damaged stat mends each day it mends, and the diseases'
/// timers run. Returns the diseases whose turn came, in disease order.
pub(super) fn pass(actor: &mut Actor, content: &Content, seconds: u64) -> Vec<DiseaseId> {
    // No disease and no damage: nothing passes (and no block of rare fields is made).
    if !actor.has_rare() {
        return Vec::new();
    }
    if mending(actor) {
        let banked = u64::from(actor.rare().damage.mend) + seconds;
        let mut edit = actor.edit(content);
        let damage = &mut edit.rare().damage;
        if banked >= DAY {
            damage.mend_point();
        }
        damage.mend = u32::try_from(banked % DAY).unwrap_or(0);
        if !damage.is_damaged() {
            damage.mend = 0;
        }
    } else if actor.rare().damage.mend != 0 {
        // Only the mending's bank, which nothing derived reads; a block is never made for it.
        actor.edit(content).rare().damage.mend = 0;
    }
    actor.rare_mut().diseases.pass(seconds)
}
