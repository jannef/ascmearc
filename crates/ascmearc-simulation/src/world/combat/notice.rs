//! Noticing (`docs/dev/combat.md` "Noticing"): one
//! check, every look, for every actor, per pair.
//!
//! - **The sets**: each actor keeps the actors it has noticed ([`crate::world::Actor::noticed`],
//!   by key, with the turn it last saw each). A creature **sees** another when the rules of
//!   sight let it **and** it has noticed it, or the other is not hostile to it ([`knows`]; asked
//!   by `surprise.rs::sees_now` for every rule that asks). The player is unaware of a creature
//!   exactly when their set lacks it (`surprise.rs`), and the snapshot leaves out every hostile
//!   their set lacks (`unseen.rs::unseen_by_player`).
//! - **The look** ([`looks_at`], a creature's at each of its actions, `ai.rs::look_for`;
//!   [`World::player_looks`], the player's at each turn's perception, `perceive.rs`, at the
//!   actors their own eyes reach, `Perception::reached`, the not hostile put in their set with no
//!   check, so one that turns on them stays in view): for each hostile its sight reaches,
//!   noticed already, the entry's turn is refreshed; not, the watcher makes the **noticing
//!   check** ([`notices`]): 2d12 + its Willpower modifier + Notice (`Actor::notice`: Spot's `spot` + talents) against
//!   `[notice] base` + the hider's passive ([`passive`]), no automatic results, one keyed draw
//!   pair `notice/<watcher>/<hider>` (none when every throw, or none, makes it: the outcome is
//!   the same). Made, it notices the hider (the player's Spot marks a
//!   `sight` use); failed, the hider stays unnoticed for this look (the player's Stealth marks a
//!   `sneak` use). The player checks once a turn for each hider: a second perception in the same
//!   turn (an action that takes no time) makes no second check for one missed (`player_missed`).
//! - **Without a check** ([`World::attack_noticed`]): an attacker is noticed by its target, by
//!   every hostile creature whose sight reaches it, and by the player when their eyes reached it
//!   at their last look; the player notices whatever they attack (a blow at the unseen, hit or
//!   miss). An attacker the player noticed only by its blow on them is told as unseen for that
//!   turn ("Something hits you.", `perceive.rs`). Being hurt by anything else reveals no one.
//! - **Forgetting** ([`forget`], at the start of each look): an entry not refreshed for
//!   `memory_turns` turns lapses, as does one for an actor dead or on another level.
//!
//! With `[notice] enabled = false`, nobody hides and nothing here draws.

use crate::check;
use crate::content::{Content, NoticeRules, Stance, VisionProfile};
use crate::geom::Pos;
use crate::light::{self, Light, LightCache};
use crate::sight::{self, LineOfSight};
use crate::skills::Use;
use crate::stats::Stat;
use crate::world::allies::beast_friend;
use crate::world::creatures::parley;
use crate::world::{Actor, ActorId, ActorKey, ActorKind, World, WorldState};

/// The noticing rules, if anyone hides from anyone.
pub(in crate::world) fn rules(content: &Content) -> Option<NoticeRules> {
    content.surprise().notice
}

/// Whether `other` is hostile to watcher `me`: an enemy by faction stance, not befriended (Beast
/// friend), not held back by a Parley. The look's test, and so the noticing's.
pub(crate) fn hostile(state: &WorldState, content: &Content, me: &Actor, other: &Actor) -> bool {
    (state.progress).stance_of(content, me.faction(content), other.faction(content))
        == Stance::Hostile
        && !beast_friend::befriended(state, content, me, other)
        && !parley::holds_hand(state, me, other)
}

/// Whether watcher `me` knows `other` is there, sight aside: it has noticed it, or `other` is not
/// hostile to it (noticed with no check), or nobody hides from anyone.
pub(crate) fn knows(state: &WorldState, content: &Content, me: &Actor, other: &Actor) -> bool {
    rules(content).is_none()
        || me.noticed.contains_key(&other.key)
        || !hostile(state, content, me, other)
}

/// What came of a watcher's look at one actor ([`looks_at`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::world) enum Look {
    /// Its sight does not reach it.
    Unseen,
    /// It sees it: noticed now or before, or not hostile to it.
    Seen,
    /// Its sight reaches it, but it failed to notice it at this look.
    Missed,
}

/// Creature `id`'s look at actor `other` on cell `p`, with line of sight `los` and `eye` (module
/// docs): the rules of sight, then noticing. The check is rolled here, and only here.
#[allow(clippy::too_many_arguments)]
pub(in crate::world) fn looks_at(
    state: &mut WorldState,
    content: &Content,
    lights: &mut LightCache,
    los: &LineOfSight,
    eye: &VisionProfile,
    id: ActorId,
    other: ActorId,
    p: Pos,
) -> Look {
    if !sight::sees(state, content, lights, los, eye, p) {
        return Look::Unseen;
    }
    let Some(rules) = rules(content) else {
        return Look::Seen;
    };
    let (Some(me), Some(them)) = (state.actors.get(&id), state.actors.get(&other)) else {
        return Look::Seen;
    };
    let turn = state.turn;
    if me.noticed.contains_key(&them.key) {
        let key = them.key;
        if let Some(me) = state.actors.get_mut(&id) {
            me.noticed.insert(key, turn);
        }
        return Look::Seen;
    }
    if !hostile(state, content, me, them) {
        return Look::Seen;
    }
    let key = them.key;
    if !notices(state, content, lights, &rules, (id, eye), other, p) {
        return Look::Missed;
    }
    if let Some(me) = state.actors.get_mut(&id) {
        me.noticed.insert(key, turn);
    }
    Look::Seen
}

/// The noticing check (module docs): watcher `id` (with `eye`) rolls to notice hider `other`
/// standing on `p`; whether it made it.
fn notices(
    state: &mut WorldState,
    content: &Content,
    lights: &mut LightCache,
    rules: &NoticeRules,
    (id, eye): (ActorId, &VisionProfile),
    other: ActorId,
    p: Pos,
) -> bool {
    let needed = rules.base + passive(state, content, lights, rules, (id, eye), other, p);
    let (Some(me), Some(them)) = (state.actors.get(&id), state.actors.get(&other)) else {
        return false;
    };
    let modifier = me.effective_stats().modifier(Stat::Willpower) + me.notice(content);
    // An outcome every throw gives (all 144 of 2d12 make it, or none) is not rolled: the same
    // outcome, no draw.
    match check::ways(modifier, needed) {
        0 => return false,
        144 => return true,
        _ => {}
    }
    let mut rng = state.draws.keyed(
        state.seed,
        state.time.seconds(),
        format_args!("notice/{}/{}", me.key, them.key),
    );
    check::check(&mut rng, modifier, needed)
}

/// The hider `other`'s passive against watcher `id` (with `eye`), standing on `p`: what the
/// watcher's roll must beat beyond `base` (the design's §4.2): its Dexterity modifier and Hide,
/// the distance, the light on its cell but its own, its own light as a beacon, a busy watcher,
/// and stillness (with Lurk's Hide more, `thief.rs`).
pub(in crate::world) fn passive(
    state: &WorldState,
    content: &Content,
    lights: &mut LightCache,
    rules: &NoticeRules,
    (id, eye): (ActorId, &VisionProfile),
    other: ActorId,
    p: Pos,
) -> i32 {
    let (Some(me), Some(them)) = (state.actors.get(&id), state.actors.get(&other)) else {
        return 0;
    };
    let own = light::carried(state, content, other);
    let beacon = (own.iter())
        .map(|&light| content.light(light).beacon.unwrap_or(rules.beacon))
        .max();
    let cell = if state.current().is_opaque(content, p) {
        Light::DARK
    } else {
        sight::light_but(state, content, lights, p, eye, Some(other))
    };
    let brightness = i32::from(eye.perceive(cell).brightness());
    let busy = busy(state, content, rules, me, Some(them.key));
    them.effective_stats().modifier(Stat::Dexterity)
        + them.hiding(content)
        + rules.distance(me.pos.chebyshev(p), beacon.is_some())
        + rules.light(brightness, i32::from(eye.threshold), beacon.is_some())
        - beacon.unwrap_or(0)
        + if busy { rules.busy } else { 0 }
        + if them.waited {
            rules.still + crate::world::classes::thief::lurk_hide(content, them)
        } else {
            0
        }
}

/// Whether watcher `me` is busy: it saw a hostile it noticed, other than `but`, within
/// `busy_turns` turns (the player's set holds the not hostile too). Noticing's and hearing's
/// `busy` term.
pub(in crate::world) fn busy(
    state: &WorldState,
    content: &Content,
    rules: &NoticeRules,
    me: &Actor,
    but: Option<ActorKey>,
) -> bool {
    let near = state.in_focus(&me.level);
    (me.noticed.iter()).any(|(key, &seen)| {
        Some(*key) != but
            && state.turn.saturating_sub(seen) <= rules.busy_turns
            && (state.actors.of(&near))
                .find(|a| a.key == *key)
                .is_none_or(|a| hostile(state, content, me, a))
    })
}

/// At the start of actor `id`'s look: the entries of its set not refreshed for
/// `memory_turns` turns lapse, and those for actors dead or on another level go.
pub(in crate::world) fn forget(state: &mut WorldState, content: &Content, id: ActorId) {
    let Some(rules) = rules(content) else {
        return;
    };
    let Some(me) = state.actors.get(&id).filter(|a| !a.noticed.is_empty()) else {
        return;
    };
    let turn = state.turn;
    let near = state.in_focus(&me.level);
    let here = |key: &ActorKey| state.actors.of(&near).any(|a| a.key == *key);
    let gone: Vec<ActorKey> = (me.noticed.iter())
        .filter(|&(key, &seen)| turn.saturating_sub(seen) > rules.memory_turns || !here(key))
        .map(|(key, _)| *key)
        .collect();
    if let Some(me) = state.actors.get_mut(&id) {
        for key in gone {
            me.noticed.remove(&key);
        }
    }
}

impl World {
    /// The player's look (module docs), from `perceive` once the snapshot is computed (their
    /// lapsed entries went before it, `World::look_round`): each actor their own eyes reach
    /// (`Perception::reached`) is refreshed if noticed or not hostile (noticed with no check, as a
    /// blind prophet notices all they sense), else checked for (once a turn for each), and each
    /// noticed by the check marks Spot's `sight` use. Returns whether the set now holds other actors than before, so the
    /// snapshot, which leaves out the unnoticed, must see its actors again.
    pub(in crate::world) fn player_looks(&mut self) -> bool {
        let Some(rules) = rules(&self.content) else {
            return false;
        };
        let player = self.state.player;
        let before: Vec<ActorKey> = self.state.player().noticed.keys().copied().collect();
        let (turn, eye) = (self.state.turn, self.state.eyes(&self.content));
        if self.player_missed.0 != turn {
            self.player_missed = (turn, Vec::new());
        }
        for other in self.perception.reached().to_vec() {
            let World {
                state,
                content,
                lights,
                ..
            } = self;
            let Some(them) = state.actors.get(&other) else {
                continue;
            };
            let (key, p) = (them.key, them.pos);
            // One not hostile is noticed with no check: should it turn on them, it is in view. So
            // is whatever a blind prophet senses.
            let me = state.player();
            let foe = hostile(state, content, me, them) && !me.is_blind();
            if foe && !state.player().noticed.contains_key(&key) {
                let missed = &mut self.player_missed.1;
                if missed.contains(&other)
                    || !notices(state, content, lights, &rules, (player, &eye), other, p)
                {
                    if !missed.contains(&other) {
                        missed.push(other);
                    }
                    continue;
                }
                if self.trains(Use::Sight) {
                    self.train(Use::Sight);
                }
            }
            // Those who go about unaware of the player are watched, not met.
            let aware = !foe
                || self.state.actors[&other]
                    .noticed
                    .contains_key(&ActorKey::PLAYER);
            self.player_mut().noticed.insert(key, turn);
            if aware {
                self.party_met(other);
            }
        }
        !self.state.player().noticed.keys().eq(before.iter())
    }

    /// A loaded save's `player_missed` (not saved): the save was made after the turn's look, so
    /// the hostiles their eyes reach and their set lacks are those it missed this turn; a
    /// no-time action after the load makes no second check for them, as it would have made none
    /// unsaved. Draws nothing.
    pub(in crate::world) fn player_missed_as_saved(&mut self) {
        let (state, content) = (&self.state, &self.content);
        let me = state.player();
        let missed = (self.perception.reached().iter())
            .filter(|id| {
                (state.actors.get(id)).is_some_and(|them| !knows(state, content, me, them))
            })
            .copied()
            .collect();
        self.player_missed = (state.turn, missed);
    }

    /// `attacker` attacked `target` (a blow, a shot, a throw, a spell that rolls to hit): the
    /// target notices it, and so does every creature hostile to it whose sight reaches it now,
    /// with no check, and the player whose eyes reached it at their last look; the player
    /// notices whatever they attack (module docs). Nothing without the rules.
    pub(in crate::world) fn attack_noticed(&mut self, attacker: ActorId, target: ActorId) {
        if rules(&self.content).is_none() {
            return;
        }
        self.player_notices_attack(attacker, target);
        let Some(them) = self.state.actors.get(&attacker) else {
            return;
        };
        let (key, level, at) = (them.key, them.level, them.pos);
        let turn = self.state.turn;
        let (state, content) = (&self.state, &self.content);
        let near = state.in_focus(&level);
        let watchers: Vec<ActorId> = (state.actors.of(&near))
            .filter(|a| a.kind == ActorKind::Creature && a.id != attacker)
            .filter(|a| a.id == target || !a.noticed.contains_key(&key))
            .filter(|a| a.id == target || hostile(state, content, a, &state.actors[&attacker]))
            .filter(|a| a.id == target || a.pos.chebyshev(at) <= content.creature(a.creature).sight)
            .map(|a| a.id)
            .collect();
        for id in watchers {
            if (id == target || self.sight_reaches(id, attacker))
                && let Some(me) = self.state.actors.get_mut(&id)
            {
                me.noticed.insert(key, turn);
            }
        }
    }

    /// The player's half of [`World::attack_noticed`]: they notice the one they attack, the one
    /// that attacks them (told as unseen this turn if they had not noticed it), and one their
    /// eyes reached at their last look that attacks anyone. Only hostiles go in their set.
    fn player_notices_attack(&mut self, attacker: ActorId, target: ActorId) {
        let player = self.state.player;
        let other = if attacker == player {
            target
        } else if target == player || self.perception.reached().contains(&attacker) {
            attacker
        } else {
            return;
        };
        let (state, content) = (&self.state, &self.content);
        let Some(them) = state.actors.get(&other) else {
            return;
        };
        if other == player || !hostile(state, content, state.player(), them) {
            return;
        }
        let (key, turn) = (them.key, state.turn);
        let fresh = self.player_mut().noticed.insert(key, turn).is_none();
        if fresh {
            self.party_met(other);
        }
        if fresh && target == player {
            self.struck_unnoticed.push(attacker);
        }
    }

    /// Actor `id`'s last action was a wait (`waited`) or not: it is still, or no longer
    /// (`[notice] still`).
    pub(in crate::world) fn set_waited(&mut self, id: ActorId, waited: bool) {
        if let Some(me) = self.state.actors.get_mut(&id) {
            me.waited = waited;
        }
    }
}
