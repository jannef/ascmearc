//! Outcomes in play (the tables are `content/outcome.rs`): drawing one
//! from a table, and applying it to the player. Each field of an
//! [`OutcomeEffect`] is one hook into a system that already exists (healing, statuses, hunger,
//! loot, traps, identification, harm, the player's light, spawning, diseases, stat damage, experience,
//! a teleport, the burst spell code, terrain), applied in the order the struct
//! lists them. Every draw is from the gameplay stream. The prayer that uses them is `pray.rs`,
//! the drink at a spring `drink.rs`.
//!
//! The outcome's line is said first (one of its `messages`, drawn when it has several), then its
//! hooks run; a hook that finds nothing to do (no unidentified item to make clear) says the
//! outcome's `otherwise` line instead, if it has one. A status an outcome gives is told by the
//! outcome's line, not the status's own start line. Harm an outcome does is the place's: its
//! kills are no one's and earn nothing ([`Harm::Place`]), as a trap's.

use crate::action::{Event, Positions};
use crate::combat::Blow;
use crate::content::data_line;
use crate::content::{
    Amount, CreatureSpawn, Harmful, Near, OutcomeDef, OutcomeEffect, OutcomeKind, OutcomeSummon,
    OutcomeTable, TerrainId, danger,
};
use crate::damage::Damage;
use crate::geom::{Dir, Pos};
use crate::hunger::Hunger;
use crate::lang::Msg;
use crate::msg;
use crate::object::{Stack, add_to_pile};
use crate::rng::draw;
use crate::stats::Stat;
use crate::talent::{MagicEffect, OffenceEffect};
use crate::world::combat::fight::Harm;
use crate::world::levels::travel::make_creature;
use crate::world::magic::spell::Caster;
use crate::world::{ActorId, TalentEffect, World};

/// The hunger state `states` states better than `at` (or worse): never past Satiated, never into
/// Starving; one already beyond them is left as is.
pub(super) fn states_on(at: Hunger, states: i8) -> Hunger {
    // `Hunger::ALL` is the most fed first.
    let place = |state| Hunger::ALL.iter().position(|&h| h == state).unwrap_or(0) as i32;
    let at = place(at);
    let (best, worst) = (place(Hunger::Satiated), place(Hunger::Fainting));
    let to = (at - i32::from(states)).clamp(best.min(at), worst.max(at));
    Hunger::ALL[to.unsigned_abs() as usize]
}

impl World {
    /// Draws an outcome of `table`: the kind first, among those with an outcome that may befall the
    /// player ([`World::may_befall`]), then one of its outcomes by weight. `None` only for a table
    /// with nothing to draw.
    pub(in crate::world) fn draw_outcome<'t>(
        &mut self,
        table: &'t OutcomeTable,
    ) -> Option<&'t OutcomeDef> {
        let kinds: Vec<(OutcomeKind, u32)> = (OutcomeKind::ALL.into_iter().zip(table.kinds))
            .filter(|&(kind, _)| table.of(kind).any(|o| self.may_befall(o)))
            .collect();
        let &(kind, _) = draw!(self, "outcome/kind/player").weighted(&kinds, |&(_, w)| w)?;
        self.draw_in(table, kind)
    }

    /// Whether `outcome` may befall the player: any but a bargain they have struck or
    /// that would mean nothing to them: to be wed takes a weapon in the main hand (and no quest's),
    /// and to echo, a spell known. No altar's glow burns a hole in the world.
    pub(super) fn may_befall(&self, outcome: &OutcomeDef) -> bool {
        let (me, content) = (self.state.player(), &self.content);
        if me.is_hole() && outcome.effect.burn.is_some() {
            return false;
        }
        outcome.effect.bargain.is_none_or(|t| {
            let bargain = content.talents().get(t);
            let fits = |e: &TalentEffect| match e {
                TalentEffect::Offence(OffenceEffect::WedWeapon { .. }) => {
                    (me.main_weapon(content)).is_some_and(|i| !self.untakeable(&me.inventory[i]))
                }
                TalentEffect::Magic(MagicEffect::Echoes) => {
                    !me.is_hole() && !me.known_spells(content).is_empty()
                }
                _ => true,
            };
            !me.rare().talents.has(&bargain.id) && bargain.effects.iter().all(fits)
        })
    }

    /// One of `table`'s outcomes of `kind` that may befall the player, by weight. `None` when none
    /// may.
    pub(super) fn draw_in<'t>(
        &mut self,
        table: &'t OutcomeTable,
        kind: OutcomeKind,
    ) -> Option<&'t OutcomeDef> {
        let outcomes: Vec<&OutcomeDef> = table.of(kind).filter(|o| self.may_befall(o)).collect();
        draw!(self, "outcome/in/player")
            .weighted(&outcomes, |o| o.weight)
            .copied()
    }

    /// A use of `table` at the feature on `at` (named `use_` in its draw's key) is done, the
    /// feature `before` it: unless it changed or the player died, one draw of the table's
    /// `exhaust` spends it, its cell the table's `spent` terrain and its own light gone. Whether
    /// it did.
    pub(in crate::world) fn wear_out(
        &mut self,
        (use_, at): (&str, Pos),
        table: &OutcomeTable,
        before: Option<TerrainId>,
    ) -> bool {
        if self.state.current().terrain_at(at) != before || self.state.death.is_some() {
            return false;
        }
        let Some(spent) = table.spent else {
            return false;
        };
        if table.exhaust == 0
            || !draw!(self, "{use_}/exhaust/{},{}", at.x, at.y).chance(u32::from(table.exhaust))
        {
            return false;
        }
        self.set_light(at, None);
        self.set_terrain(at, spent);
        true
    }

    /// `outcome` befalls the player at the place whose feature is on `feature` (module docs).
    pub(in crate::world) fn befall(
        &mut self,
        outcome: &OutcomeDef,
        feature: Pos,
        events: &mut Vec<Event>,
    ) {
        let line = match outcome.messages.len() {
            0 => None,
            1 => Some(data_line::outcome_message(outcome, 0)),
            n => {
                let i = draw!(self, "outcome/line/player").index(n);
                Some(data_line::outcome_message(outcome, i))
            }
        }
        .map(data_line::said);
        // The line is said after the hooks when one of them may have nothing to do.
        let effect = &outcome.effect;
        if outcome.otherwise.is_none()
            && let Some(line) = &line
        {
            self.say(line.clone());
        }
        let done = self.hooks(effect, feature, events, |w| {
            if let (Some(line), Some(_)) = (&line, &outcome.otherwise) {
                w.say(line.clone());
            }
        });
        if !done && outcome.otherwise.is_some() {
            self.say(data_line::said(data_line::outcome_otherwise(outcome)));
        }
    }

    /// Runs `effect`'s hooks in order; `before` is called once a hook has found something to do,
    /// before it says anything of its own. Returns whether any did something.
    fn hooks(
        &mut self,
        effect: &OutcomeEffect,
        feature: Pos,
        events: &mut Vec<Event>,
        before: impl FnOnce(&mut Self),
    ) -> bool {
        let content = self.content.clone();
        let me = self.state.player;
        let mut before = Some(before);
        let mut found = |w: &mut Self| {
            if let Some(f) = before.take() {
                f(w);
            }
        };
        let mut done = false;
        if let Some(heal) = effect.heal {
            self.restore_hp(heal, events);
            done = true;
        }
        if let Some(mana) = effect.mana {
            self.restore_mana(mana);
            done = true;
        }
        if let Some(drain) = effect.drain {
            let amount = drain.roll(&mut draw!(self, "outcome/drain/player"));
            crate::world::magic::mana::drain(self.player_mut(), amount);
            done = true;
        }
        for &(status, degrees) in &effect.status {
            // The outcome's line tells it, not the status's own; a ward's is told.
            let mut told = Vec::new();
            self.afflict(me, status, degrees, None, &mut told);
            events.extend((told.into_iter()).filter(|e| matches!(e, Event::Warded { .. })));
            done = true;
        }
        if effect.hunger != 0 {
            self.feed_by_states(effect.hunger);
            done = true;
        }
        if !effect.objects.is_empty() {
            self.leave_objects(effect, feature);
            done = true;
        }
        if effect.forget {
            done |= self.forget_one(found_once(&mut found));
        }
        if let Some(burn) = effect.burn {
            let taken = self.harm_taken(burn, events);
            self.hurt_by(me, &Blow::plain(taken, burn.kind), Harm::Spared, events);
            done = true;
        }
        if let Some(smite) = effect.smite {
            let taken = self.harm_taken(smite, events);
            let blow = Blow::plain(taken, smite.kind);
            if taken > 0 && !self.hurt_by(me, &blow, Harm::Place, events) {
                self.wounded(me, &blow, None, events);
            }
            done = true;
        }
        if effect.snuff {
            self.snuff_light();
            done = true;
        }
        if let Some(summon) = effect.summon {
            self.summon_hostiles(summon, feature);
            done = true;
        }
        if effect.disease {
            let all: Vec<_> = self.content.disease_ids().map(|(id, _)| id).collect();
            if !all.is_empty() {
                let disease = all[draw!(self, "outcome/disease/player").index(all.len())];
                self.infect(me, disease, None);
            }
            done = true;
        }
        if let Some(disease) = effect.catch {
            self.infect(me, disease, None);
            done = true;
        }
        if let Some(wither) = effect.wither {
            let mut rng = draw!(self, "outcome/wither/player");
            let stat = Stat::ALL[rng.index(Stat::ALL.len())];
            let points = wither.roll(&mut rng);
            let actor = self.player_mut();
            let score = actor.stats.score(stat);
            actor.edit(&content).rare().damage.take(stat, points, score);
            done = true;
        }
        if let Some((stat, points)) = effect.drain_stat
            && self.drain_points(me, stat, points) > 0
        {
            // The outcome's line tells it, not a drain's own.
            found(self);
            done = true;
        }
        if effect.tithe {
            done |= self.tithe(found_once(&mut found));
        }
        if let Some(explosion) = &effect.explode {
            self.sound_at(explosion.noise, feature);
            let burst = explosion.burst.clone();
            self.cast_burst(Caster::Place, (feature, feature), &burst, events);
            done = true;
        }
        if let Some(terrain) = effect.becomes {
            self.set_light(feature, None);
            self.set_terrain(feature, terrain);
            done = true;
        }
        // For good (`boons.rs`).
        if let Some(gift) = effect.gift {
            self.gift_stat(gift);
            done = true;
        }
        if effect.level_lost && self.lose_level() {
            found(self);
            // The level's line, after the outcome's.
            self.say_news();
            done = true;
        }
        if effect.flaw {
            done |= self.bestow_flaw(found_once(&mut found));
        }
        if let Some(bargain) = effect.bargain {
            self.strike_bargain(bargain, events);
            done = true;
        }
        done
    }

    /// Hit points back by magic ([`World::heal_by_magic`]: bleeding stops too): `heal`'s roll,
    /// or half the maximum, never past it.
    fn restore_hp(&mut self, heal: Amount, events: &mut Vec<Event>) {
        let roll = match heal {
            Amount::Dice(d) => d.roll(&mut draw!(self, "outcome/restore_hp/player")),
            Amount::Half => self.state.player().max_hp() / 2,
        };
        let player = self.state.player;
        self.heal_by_magic((player, player), roll, events);
    }

    /// Mana back: `mana`'s roll, or half the maximum, never past it.
    fn restore_mana(&mut self, mana: Amount) {
        let roll = match mana {
            Amount::Dice(d) => d.roll(&mut draw!(self, "outcome/restore_mana/player")),
            Amount::Half => self.state.player().max_mana() / 2,
        };
        let me = self.player_mut();
        let max = me.max_mana();
        me.mana = me.mana.saturating_add(roll.max(0)).min(max).max(me.mana);
    }

    /// The player's nutrition `states` states better (or worse, [`states_on`]), from the least of
    /// the state it lands in.
    fn feed_by_states(&mut self, states: i8) {
        let content = self.content.clone();
        let def = content.hunger();
        let Some(before) = self.player_hunger() else {
            return;
        };
        let target = states_on(before, states);
        if target == before {
            return;
        }
        let Some(least) = def.least(target) else {
            return;
        };
        if let Some(fed) = self.edit_player().satiation() {
            fed.nutrition = least;
            fed.banked = 0;
        }
        self.hunger_news(before);
    }

    /// Where something left by a place lies: the walkable cell beside its feature on `feature`
    /// that no one stands on, nearest the player (ties by cell order); else the player's own.
    fn foot_of(&self, feature: Pos) -> Pos {
        let level = self.state.current();
        let me = self.player_pos();
        let mut cells: Vec<Pos> = (Dir::ALL.iter().map(|&d| feature.step(d)))
            .filter(|&p| level.is_walkable(&self.content, p))
            .filter(|&p| p == me || self.state.actor_at(level.id(), p).is_none())
            .filter(|&p| p != me)
            .collect();
        cells.sort_by_key(|p| (p.dist2(me), *p));
        cells.first().copied().unwrap_or(me)
    }

    /// One of `effect.objects`, by weight, at the feature's foot.
    fn leave_objects(&mut self, effect: &OutcomeEffect, feature: Pos) {
        // The loader keeps the weights above 0 in all and within a `u32`.
        let mut rng = draw!(self, "outcome/objects/{},{}", feature.x, feature.y);
        let Some(&(object, count, _)) = rng.weighted(&effect.objects, |o| o.2) else {
            return;
        };
        let n = u32::try_from(count.roll(&mut rng).max(1)).unwrap_or(1);
        let at = self.foot_of(feature);
        let mut stack = Stack::new(object, n);
        let content = self.content.clone();
        stack.draw_wand_rung(&content, &mut rng);
        self.lay(at, stack);
    }

    /// `stack` lies on `at` of the current level, on top of its pile.
    fn lay(&mut self, at: Pos, stack: Stack) {
        let content = self.content.clone();
        let level = self.state.current_mut();
        add_to_pile(level.objects.entry(at).or_default(), &[stack], &content);
    }

    /// One identified magic item the player carries is unidentified again ([`Stack::forget`]).
    /// Whether one was; `found` before.
    fn forget_one(&mut self, found: impl FnOnce(&mut Self)) -> bool {
        let known: Vec<usize> = (self.state.player().inventory.iter().enumerate())
            .filter(|(_, s)| s.known_magic().is_some())
            .map(|(i, _)| i)
            .collect();
        if known.is_empty() {
            return false;
        }
        found(self);
        let i = known[draw!(self, "outcome/forget/player").index(known.len())];
        let content = self.content.clone();
        self.player_mut()
            .edit(&content)
            .inventory
            .change(i, &content, Stack::forget);
        true
    }

    /// What of `harm`'s roll reaches the player, less what they resist.
    fn harm_taken(&mut self, harm: Harmful, events: &mut Vec<Event>) -> i32 {
        let roll = harm
            .damage
            .roll(&mut draw!(self, "outcome/harm/player"))
            .max(0);
        self.taken_or_absorbed(self.state.player, Damage::new(roll, harm.kind), events)
    }

    /// The most valuable stack the player carries (worn and wielded things too; the first of
    /// equal ones) but a quest's object (`untakeable.rs`) vanishes. Whether one did; `found`
    /// before.
    fn tithe(&mut self, found: impl FnOnce(&mut Self)) -> bool {
        let content = self.content.clone();
        let best = (self.state.player().inventory.iter().enumerate())
            .filter(|&(i, s)| !self.untakeable(s) && !self.wed_to(i))
            .map(|(i, s)| (s.value(&content), i))
            .filter(|&(v, _)| v > 0)
            .max_by_key(|&(v, i)| (v, std::cmp::Reverse(i)));
        let Some((_, i)) = best else {
            return false;
        };
        found(self);
        remove_stacks(self.player_mut(), &[i], &content);
        true
    }

    /// `summon.count` hostile creatures of the floor's danger plus `summon.danger` come, awake,
    /// where `summon.near` says (module docs). Nothing comes on a level
    /// without a danger, or where no cell is free.
    fn summon_hostiles(&mut self, summon: OutcomeSummon, feature: Pos) {
        let id = self.state.current_level.clone();
        let place = self.place_at(feature).to_owned();
        let Some((own, generic, odds)) = self.hostile_candidates(&place) else {
            return;
        };
        let base = self.danger(&place);
        if base == 0 {
            return;
        }
        let danger = base.saturating_add(summon.danger);
        let mut rng = draw!(self, "outcome/summon/{},{}", feature.x, feature.y);
        let count = summon.count.roll(&mut rng).max(1);
        for _ in 0..count {
            let drawn = danger::draw(&mut rng, &own, &generic, danger, &odds);
            // Too deep for the branch's population: its deepest type.
            let creature = drawn.or_else(|| {
                (own.iter().chain(&generic))
                    .max_by_key(|&&(c, level, ..)| (level, std::cmp::Reverse(c)))
                    .map(|&(c, ..)| c)
            });
            let Some(creature) = creature else {
                return;
            };
            let Some(pos) = self.summon_cell(summon.near, feature) else {
                return;
            };
            let spawn = CreatureSpawn {
                creature,
                faction: None,
                alignment: None,
                npc: None,
                pos,
                route: Vec::new(),
                carry: Vec::new(),
                equipment: Default::default(),
                rolls_gear: true,
                asleep: false,
                status: Vec::new(),
            };
            make_creature(&mut self.state, &self.content, &id, &spawn);
            self.player_summoned(creature);
        }
    }

    /// Where a summoned creature comes: beside the feature (the free cell nearest it, ties by
    /// cell order), or at the room's edge (its walkable cells farthest from the feature, out of
    /// the player's view if any is; one drawn).
    fn summon_cell(&mut self, near: Near, feature: Pos) -> Option<Pos> {
        let level = self.state.current();
        let content = &self.content;
        let free = |p: Pos| {
            level.is_walkable(content, p)
                && self.state.actor_at(level.id(), p).is_none()
                && level.stairs_at(p).is_none()
                && !level.is_door(content, p)
        };
        match near {
            Near::Feature => {
                let mut ring: Vec<Pos> = (1..=3)
                    .flat_map(|r| {
                        (-r..=r).flat_map(move |dy| {
                            (-r..=r).map(move |dx| Pos::new(feature.x + dx, feature.y + dy))
                        })
                    })
                    .filter(|&p| free(p))
                    .collect();
                ring.sort_by_key(|p| (p.chebyshev(feature), *p));
                ring.first().copied()
            }
            Near::Edge => {
                let room = level.room_at(feature)?;
                let cells: Vec<Pos> = room.cells().into_iter().filter(|&p| free(p)).collect();
                let far = cells.iter().map(|p| p.chebyshev(feature)).max()?;
                let edge: Vec<Pos> = (cells.iter().copied())
                    .filter(|p| p.chebyshev(feature) == far)
                    .collect();
                let hidden: Vec<Pos> = (edge.iter().copied())
                    .filter(|&p| !self.perception.sees_actors_at(p))
                    .collect();
                let pool = if hidden.is_empty() { edge } else { hidden };
                let i = draw!(self, "outcome/summon_cell/{},{}", feature.x, feature.y)
                    .index(pool.len());
                pool.get(i).copied()
            }
        }
    }

    /// A place (`Caster::Place`: an altar's fire) does `damage` to `target`, with no roll to hit,
    /// less what it resists: the player is told when they are hit, or
    /// see who is; a kill is no one's.
    pub(in crate::world) fn place_hurts(
        &mut self,
        target: ActorId,
        damage: Damage,
        events: &mut Vec<Event>,
    ) {
        let Some(to) = self.state.actors.get(&target).map(|a| a.pos) else {
            return;
        };
        let taken = self.taken_or_absorbed(target, damage, events);
        let verb = self.content.damage_verb(damage.kind, false);
        if target == self.state.player {
            self.say(match taken {
                t if t <= 0 => Msg::new(msg::fixtures::ALTAR_FIRE_HARMLESS),
                _ => Msg::new(msg::fixtures::ALTAR_FIRE_HITS_YOU).role("verb", verb.clone()),
            });
        } else if self.sees_doer(target, to) {
            // By its type ("a kobold", "Black Wystan").
            let creature = self.state.actors[&target].creature;
            let who = crate::world::combat::fight::creature(self.content.creature(creature));
            self.say(
                Msg::new(msg::fixtures::ALTAR_FIRE_HITS)
                    .role("verb", verb)
                    .role("who", who),
            );
        }
        if taken <= 0 {
            return;
        }
        let blow = Blow::plain(taken, damage.kind);
        if !self.hurt_by(target, &blow, Harm::Place, events) {
            self.wounded(target, &blow, None, events);
        }
    }
}

/// A hook's `found` call, at most once.
fn found_once<'f, W>(found: &'f mut impl FnMut(&mut W)) -> impl FnOnce(&mut W) + 'f {
    move |w| found(w)
}

/// Takes the stacks at `positions` out of `actor`'s pack (and off them).
pub(in crate::world) fn remove_stacks(
    actor: &mut crate::world::Actor,
    positions: &[usize],
    content: &crate::content::Content,
) {
    let positions = Positions::of(positions.iter().copied());
    actor.edit(content).inventory.remove(&positions, content);
}
