//! Holds (#431): a status with a `hold` ([`crate::content::Hold`],
//! Held) is one actor holding another fast. Its effect's `by` is the holder (saved with the
//! effect, as every cause is).
//!
//! - **Turns**: a dose's degrees are drawn from the hold's `turns` dice ([`World::afflict`]), and
//!   the status eases a degree a turn, so a hold lasts a few turns at most; a new dose keeps the
//!   longer (`stacking = "highest"`). The safety net: nothing holds for ever.
//! - **Letting go** ([`World::loosen_holds`]): a hold ends, as if worn off ([`World::ended`]:
//!   "You are free to move."), when its holder is dead, on another level, not beside the held
//!   one, or itself suffers a status that blocks its steps (held) or slows its actions (a `cost`
//!   above 100: staggered, transfixed, sluggish). Asked after the player's action, after every
//!   creature's turn, and as the turn ends (`run_turn`). A hold no one caused (the dev
//!   `afflict:held`) has no holder to lose: only its turns and a struggle end it.
//! - **Struggling** ([`World::struggle`], asked before [`World::refuse_blocked`]): the held
//!   player's step (not an attack: those go ahead) is an attempt to break free, a check of the
//!   hold's `check` stat (Strength: the effective modifier, what talents add to its checks, and
//!   what Knowledge gives against the holder, `knowledge.rs`) against the holder's grip, its
//!   attack's `difficulty` (its `on_hit` entry), else the hold's own. Made, the hold ends and the
//!   step goes ahead; failed, the turn is spent, a step's price ("You struggle, but the ghast
//!   holds you fast."). Two draws of the gameplay stream. A held creature struggles by the same
//!   check (#2582; [`World::creature_struggles`], asked by `World::held_back`, `lucky.rs`) when
//!   it would step, unless it fights a hostile holder beside it instead.
//! - **Bonds** (the owner: "any action that gets blocked by the webs, should instead be converted
//!   into attempt to break free"): a status that is no hold carries `escape` as its difficulty in
//!   data (Webbed, Pinned), and whatever it blocks is a struggle against it, with no Knowledge: a
//!   check of Strength (the effective modifier and what talents add to its checks). Made, the
//!   status ends with its own `end` line and the action goes ahead at its price; failed, the
//!   action's price ("You struggle, but you are still caught in a web."). Holding still is no
//!   struggle: the bonds ease as their status does. A creature in bonds struggles by the same
//!   check when it would step ([`World::creature_struggles`]). A status that blocks and is neither a hold
//!   nor bonds (Raging, Silenced) is refused by `refuse_blocked`, no time, as is a second status
//!   blocking the same action, which asks on the next attempt.
//! - **Escape artist** (no action, no ability row: the check is part of the attempt, the owner's
//!   rule, #1015): trained, the check against a hold or bonds reads the better of its stat and
//!   Dexterity and adds [`SkillEffect::Escape`]. A marked status that only slows (`cost` above
//!   100; none in the data today) is checked for the trained only, and the action goes ahead
//!   either way: made, at its plain price; failed, slowed, no worse. Every check marks
//!   [`Use::Escape`] (the training stream) and `StatUse::Struggled`.
//!
//! - **Harm**: a hold that ticks costs its status's `damage` a tick, or the holder's attack's
//!   own `damage` (its `on_hit` entry) while that holder holds ([`World::hold_harms`], read by
//!   the status pass: the rug of smothering's engulfing costs 1, the charnel heap's 2).
//!
//! Drowning grip (`lucky.rs`) is a hold too: the player's hit holds a creature, and a miss,
//! another target, or a step lets go, as before; the rules here end it too.

use crate::action::{Action, AttackKind, Event};
use crate::check::check;
use crate::content::{ActionKind, Affliction, Content, Stance, StatusId};
use crate::lang::Msg;
use crate::msg;
use crate::rng::draw;
use crate::skills::{Effect as SkillEffect, Use};
use crate::stats::Stat;
use crate::status::Effect;
use crate::world::Actor;
use crate::world::{ActorId, Spent, World};

impl World {
    /// The degrees a dose of hold `status` on actor `id` lasts: its `turns` drawn (within 1 and
    /// its `max`), or `severity` for a status that is no hold.
    pub(super) fn hold_turns(&mut self, id: ActorId, status: StatusId, severity: u16) -> u16 {
        let def = self.content.status(status);
        let Some(hold) = def.hold else {
            return severity;
        };
        let turns = hold
            .turns
            .roll(&mut draw!(self, "hold/turns/{}", self.state.actors.key(id)));
        u16::try_from(turns).unwrap_or(1).clamp(1, def.max)
    }

    /// Ends every hold on the current level whose holder no longer holds (module docs).
    pub(in crate::world) fn loosen_holds(&mut self, events: &mut Vec<Event>) {
        let near = self.state.in_focus(&self.state.current_level);
        let mut loose: Vec<(ActorId, Effect)> = Vec::new();
        for actor in self.state.actors.of(&near) {
            for e in actor.effects.iter() {
                let Some(holder) = e.by else {
                    continue;
                };
                if self.content.status(e.status).hold.is_some() && !self.holds(holder, actor.id) {
                    loose.push((actor.id, *e));
                }
            }
        }
        for (id, e) in loose {
            if let Some(actor) = self.state.actors.get_mut(&id) {
                actor.edit(&self.content).effects.remove(e.status);
            }
            self.ended(id, &[e], events);
        }
    }

    /// Whether `holder` can still hold `held`: alive, on its level, beside it, and neither held
    /// nor slowed by a status of its own.
    fn holds(&self, holder: ActorId, held: ActorId) -> bool {
        let (Some(h), Some(me)) = (self.state.actors.get(&holder), self.state.actors.get(&held))
        else {
            return false;
        };
        let content = &self.content;
        let bound = h.effects.blocking(content, ActionKind::Step).is_some()
            || h.effects
                .iter()
                .any(|e| content.status(e.status).cost > 100);
        h.level == me.level && h.pos.chebyshev(me.pos) == 1 && !bound
    }

    /// What creature `id`, held fast (a status of its `blocks` its steps), does instead of
    /// `plan`'s step: it attacks whoever holds it if that one is hostile and beside it; else it
    /// struggles ([`World::creature_struggles`]): free, its plan stands; still caught, it waits.
    /// Any other plan stands.
    pub(in crate::world) fn held_back(
        &mut self,
        id: ActorId,
        plan: crate::world::creatures::ai::Plan,
        events: &mut Vec<Event>,
    ) -> crate::world::creatures::ai::Plan {
        use crate::world::creatures::ai::Plan;
        if !matches!(plan, Plan::Step(_) | Plan::Patrol) {
            return plan;
        }
        let Some(me) = self.state.actors.get(&id) else {
            return plan;
        };
        let Some(status) = me.effects.blocking(&self.content, ActionKind::Step) else {
            return plan;
        };
        let holder = (me.effects.get(status).and_then(|e| e.by))
            .and_then(|by| self.state.actors.get(&by))
            .filter(|h| h.level == me.level && h.pos.chebyshev(me.pos) == 1)
            .filter(|h| self.stance(id, h.id) == Stance::Hostile);
        if let Some(h) = holder {
            return Plan::Attack {
                target: h.id,
                kind: AttackKind::Melee,
            };
        }
        if !self.creature_struggles(id, status, events) {
            return Plan::Wait;
        }
        // Free of that, another status may still block its steps.
        match self.state.actors.get(&id) {
            Some(me)
                if me
                    .effects
                    .blocking(&self.content, ActionKind::Step)
                    .is_none() =>
            {
                plan
            }
            _ => Plan::Wait,
        }
    }

    /// The player's `action`, if a status of theirs they can fix stops or slows it, is a struggle
    /// (module docs): failed, the turn it cost when it stops it, and `None` when it only slows it;
    /// made, the status ends and `None` lets the action go ahead. `None` too for any other action.
    pub(in crate::world) fn struggle(
        &mut self,
        action: &Action,
        events: &mut Vec<Event>,
    ) -> Option<Spent> {
        let kind = self.kind_of(action)?;
        let content = self.content.clone();
        let me = self.state.player();
        let trained = me.skills.trains_effect(&content, SkillEffect::Escape);
        if let Some(status) = me.effects.blocking(&content, kind) {
            if content.status(status).hold.is_some() {
                return self.struggle_hold(status, kind, trained);
            }
            let difficulty = content.status(status).escape?;
            let modifier = match trained {
                true => self.slipping(Stat::Strength),
                false => me.check_modifier(&content, Stat::Strength),
            };
            let free = self.slip(status, modifier, difficulty, events);
            return (!free).then(|| Spent::Turn(self.price_of(self.state.player, kind)));
        }
        if !trained {
            return None;
        }
        let (status, difficulty) = me.effects.iter().find_map(|e| {
            let def = content.status(e.status);
            def.escape.filter(|_| def.cost > 100).map(|d| (e.status, d))
        })?;
        let modifier = self.slipping(Stat::Strength);
        self.slip(status, modifier, difficulty, events);
        None
    }

    /// A struggle against hold `status`, which blocks actions of `kind`: `trained`, with what
    /// [`World::slipping`] says, else with the hold's own stat; what comes of it is the same.
    fn struggle_hold(
        &mut self,
        status: StatusId,
        kind: ActionKind,
        trained: bool,
    ) -> Option<Spent> {
        let content = self.content.clone();
        let player = self.state.player;
        let hold = content.status(status).hold?;
        let me = self.state.player();
        let effect = *me.effects.get(status)?;
        let holder = effect.by.and_then(|by| self.state.actors.get(&by));
        let difficulty = holder
            .and_then(|h| grip(&content, h, status))
            .and_then(|(difficulty, _)| difficulty)
            .unwrap_or(hold.difficulty);
        let name = holder
            .filter(|h| self.perception.sees_actors_at(h.pos))
            .map(|h| self.called_phrase(h));
        let modifier = match trained {
            true => self.slipping(hold.check),
            false => me.check_modifier(&content, hold.check),
        };
        // Know your enemy (Knowledge, `knowledge.rs`): the holder's.
        let modifier = modifier.saturating_add(self.resisting(player, effect.by));
        let free = check(
            &mut draw!(self, "hold/struggle/player"),
            modifier,
            difficulty,
        );
        self.struggled();
        if free {
            self.player_mut().edit(&content).effects.remove(status);
            self.say(match name {
                Some(name) => Msg::new(msg::health::BREAK_FREE_OF).role("who", name),
                None => msg::health::BREAK_FREE.into(),
            });
            // Said as it is: the status's own end ("You are free to move.") would repeat it.
            return None;
        }
        self.say(match name {
            Some(name) => Msg::new(msg::health::STRUGGLE_HELD).role("who", name),
            None => msg::health::STRUGGLE_FREE.into(),
        });
        Some(Spent::Turn(self.price_of(player, kind)))
    }

    /// The player's check against bonds `status` that are no hold, of `modifier` against
    /// `difficulty`. Made, it ends with its own `end` line; failed, its `seen` says so. Whether it
    /// was made.
    fn slip(
        &mut self,
        status: StatusId,
        modifier: i32,
        difficulty: i32,
        events: &mut Vec<Event>,
    ) -> bool {
        let free = check(&mut draw!(self, "hold/slip/player"), modifier, difficulty);
        self.struggled();
        if free {
            let player = self.state.player;
            if let Some(effect) = self.state.player().effects.get(status).copied() {
                self.edit_player().effects.remove(status);
                self.ended(player, &[effect], events);
            }
        } else if let Some(seen) = self.content.seen_phrase(status) {
            self.say(Msg::new(msg::health::STRUGGLE_STILL).role("status", seen));
        }
        free
    }

    /// What a trained player adds to a check against bonds (the owner: "better of the two with
    /// the skill"): the better of `stat` and Dexterity, each with what talents add to that
    /// stat's checks, plus Escape artist.
    pub(in crate::world) fn slipping(&self, stat: Stat) -> i32 {
        slipping(&self.content, self.state.player(), stat)
    }

    /// Creature `id`, its steps blocked by `status`, struggles as the player does (the owner,
    /// #2582: one rule for both): the same check, the hold's `check` stat against its holder's
    /// grip (else the hold's own difficulty), or Strength against the bonds' `escape`, with
    /// Escape artist's better of the stat and Dexterity when it is trained in it. Two draws of
    /// the gameplay stream (`hold/struggle/<actor key>`); a status that is neither a hold nor
    /// bonds (Rooted) is no struggle and draws nothing. Made, the status ends (a seen creature
    /// "breaks free"), and its step goes ahead; failed, it stays where it is. Creatures do not
    /// train, and Knowledge is the player's alone. Whether it broke free.
    pub(in crate::world) fn creature_struggles(
        &mut self,
        id: ActorId,
        status: StatusId,
        events: &mut Vec<Event>,
    ) -> bool {
        let content = self.content.clone();
        let def = content.status(status);
        let Some(me) = self.state.actors.get(&id) else {
            return false;
        };
        let Some(effect) = me.effects.get(status).copied() else {
            return false;
        };
        let (stat, difficulty) = match def.hold {
            Some(hold) => {
                let holder = effect.by.and_then(|by| self.state.actors.get(&by));
                let grip = holder
                    .and_then(|h| grip(&content, h, status))
                    .and_then(|(difficulty, _)| difficulty);
                (hold.check, grip.unwrap_or(hold.difficulty))
            }
            None => match def.escape {
                Some(escape) => (Stat::Strength, escape),
                None => return false,
            },
        };
        let modifier = match me.skills.trains_effect(&content, SkillEffect::Escape) {
            true => slipping(&content, me, stat),
            false => me.check_modifier(&content, stat),
        };
        let (key, pos) = (me.key, me.pos);
        if !check(
            &mut draw!(self, "hold/struggle/{}", key),
            modifier,
            difficulty,
        ) {
            return false;
        }
        if let Some(me) = self.state.actors.get_mut(&id) {
            me.edit(&content).effects.remove(status);
        }
        self.ended(id, &[effect], events);
        if self.perception.sees_actors_at(pos) {
            let who = self.called_phrase(&self.state.actors[&id]);
            self.say(Msg::new(msg::health::BREAKS_FREE).role("who", who));
        }
        true
    }

    /// The harm a tick of each hold on actor `id` costs where its holder's attack names its own
    /// (`on_hit`'s `damage`): `(status, damage)`, in the order of its effects. A hold not listed
    /// costs its status's `damage`.
    pub(in crate::world) fn hold_harms(&self, id: ActorId) -> Vec<(StatusId, u16)> {
        let Some(me) = self.state.actors.get(&id) else {
            return Vec::new();
        };
        let content = &self.content;
        (me.effects.iter())
            .filter(|e| content.status(e.status).hold.is_some())
            .filter_map(|e| {
                let holder = self.state.actors.get(&e.by?)?;
                let (_, damage) = grip(content, holder, e.status)?;
                Some((e.status, damage?))
            })
            .collect()
    }

    /// The marks of a check against bonds: the stats', and Escape artist's; and it is hard work
    /// (`hunger.rs`).
    fn struggled(&mut self) {
        self.exert(crate::content::Activity::Struggle);
        self.train_stat(crate::content::StatUse::Struggled);
        if self.trains(Use::Escape) {
            self.train(Use::Escape);
        }
    }
}

/// What `actor`, trained in Escape artist, adds to a check against bonds of `stat`
/// ([`World::slipping`]): the better of `stat` and Dexterity, each with what talents add to that
/// stat's checks, plus Escape artist.
fn slipping(content: &Content, actor: &Actor, stat: Stat) -> i32 {
    let of = |s: Stat| actor.check_modifier(content, s);
    (of(stat).max(of(Stat::Dexterity)))
        .saturating_add(actor.skill_effect(content, SkillEffect::Escape))
}

/// The hold of `status` that `holder`'s attack lays (its `on_hit` entry), if any: its grip's
/// difficulty and its harm a tick, each `None` where the status's own stands.
fn grip(content: &Content, holder: &Actor, status: StatusId) -> Option<(Option<i32>, Option<u16>)> {
    let attack = content.creature(holder.creature).attack.as_ref()?;
    attack.on_hit.iter().find_map(|o| match o.what {
        Affliction::Hold {
            status: s,
            difficulty,
            damage,
            ..
        } if s == status => Some((difficulty, damage)),
        _ => None,
    })
}
