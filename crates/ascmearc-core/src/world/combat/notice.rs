//! Noticing (`docs/dev/surprise.md` "Noticing"; the design, `docs/design/stealth.md` §4): one
//! check, every look, for every actor, per pair.
//!
//! - **The sets**: each actor keeps the actors it has noticed ([`crate::world::Actor::noticed`],
//!   by key, with the turn it last saw each). A creature **sees** another when the rules of
//!   sight let it **and** it has noticed it, or the other is not hostile to it ([`knows`]; asked
//!   by `surprise.rs::sees_now` for every rule that asks).
//! - **The look** ([`looks_at`], a creature's at each of its actions, `ai.rs::nearest_in_sight`):
//!   for each hostile its sight reaches, noticed already, the entry's turn is refreshed; not, the
//!   watcher makes the **noticing check**: 2d12 + its Willpower modifier + Notice (Spot's `spot`)
//!   against `[notice] base` + the hider's passive ([`passive`]), no automatic results, one keyed
//!   draw pair `notice/<watcher>/<hider>`. Made, it notices the hider; failed, the hider stays
//!   unnoticed for this look (the player's Stealth marks a `sneak` use).
//! - **Without a check** ([`World::attack_noticed`]): an attacker is noticed by its target and by
//!   every hostile creature whose sight reaches it. Being hurt by anything else reveals no one.
//! - **Forgetting** ([`forget`], at the start of each look): an entry not refreshed for
//!   `memory_turns` turns lapses, as does one for an actor dead or on another level.
//!
//! The player's own look and set are the next slice's (S3): here the player is only a hider.
//! Without the surprise rules or with `[notice] enabled = false`, nobody hides and nothing here
//! draws.

use crate::check;
use crate::content::{Content, NoticeRules, Stance, VisionProfile};
use crate::geom::Pos;
use crate::light::{Light, LightCache};
use crate::sight::{self, LineOfSight};
use crate::skills::Effect;
use crate::stats::Stat;
use crate::world::allies::beast_friend;
use crate::world::creatures::parley;
use crate::world::{Actor, ActorId, ActorKind, World, WorldState};

/// The noticing rules, if anyone hides from anyone.
pub(in crate::world) fn rules(content: &Content) -> Option<NoticeRules> {
    content.surprise().and_then(|r| r.notice)
}

/// Whether `other` is hostile to watcher `me`: an enemy by faction stance, not befriended (Beast
/// friend), not held back by a Parley. The look's test, and so the noticing's.
pub(in crate::world) fn hostile(
    state: &WorldState,
    content: &Content,
    me: &Actor,
    other: &Actor,
) -> bool {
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
        let key = them.key.clone();
        if let Some(me) = state.actors.get_mut(&id) {
            me.noticed.insert(key, turn);
        }
        return Look::Seen;
    }
    if !hostile(state, content, me, them) {
        return Look::Seen;
    }
    let needed = rules.base + passive(state, content, lights, &rules, (id, eye), other, p);
    let (Some(me), Some(them)) = (state.actors.get(&id), state.actors.get(&other)) else {
        return Look::Seen;
    };
    let modifier = me.effective_stats(content).modifier(Stat::Willpower)
        + me.skill_effect(content, Effect::Spot);
    let mut rng = state.draws.keyed(
        state.seed,
        state.time.seconds(),
        format_args!("notice/{}/{}", me.key, them.key),
    );
    if !check::check(&mut rng, modifier, needed) {
        return Look::Missed;
    }
    let key = them.key.clone();
    if let Some(me) = state.actors.get_mut(&id) {
        me.noticed.insert(key, turn);
    }
    Look::Seen
}

/// The hider `other`'s passive against watcher `id` (with `eye`), standing on `p`: what the
/// watcher's roll must beat beyond `base` (the design's §4.2): its Dexterity modifier and Hide,
/// the distance, the light on its cell but its own, its own light as a beacon, a busy watcher,
/// and stillness.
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
    let own = lights.carried(state, content, other);
    let beacon = (own.iter())
        .map(|&light| content.light(light).beacon.unwrap_or(rules.beacon))
        .max();
    let cell = if state.current().is_opaque(content, p) {
        Light::DARK
    } else {
        sight::light_but(state, content, lights, p, eye, true, Some(other))
    };
    let brightness = i32::from(eye.perceive(cell).brightness());
    let busy = busy(state, rules, me, Some(&them.key));
    them.effective_stats(content).modifier(Stat::Dexterity)
        + them.skill_effect(content, Effect::Hide)
        + rules.distance(me.pos.chebyshev(p), beacon.is_some())
        + rules.light(brightness, i32::from(eye.threshold), beacon.is_some())
        - beacon.unwrap_or(0)
        + if busy { rules.busy } else { 0 }
        + if them.waited { rules.still } else { 0 }
}

/// Whether watcher `me` is busy: it saw a hostile it noticed, other than `but`, within
/// `busy_turns` turns. Noticing's and hearing's `busy` term.
pub(in crate::world) fn busy(
    state: &WorldState,
    rules: &NoticeRules,
    me: &Actor,
    but: Option<&str>,
) -> bool {
    (me.noticed.iter()).any(|(key, &seen)| {
        Some(key.as_str()) != but && state.turn.saturating_sub(seen) <= rules.busy_turns
    })
}

/// At the start of creature `id`'s look: the entries of its set not refreshed for
/// `memory_turns` turns lapse, and those for actors dead or on another level go.
pub(in crate::world) fn forget(state: &mut WorldState, content: &Content, id: ActorId) {
    let Some(rules) = rules(content) else {
        return;
    };
    let Some(me) = state.actors.get(&id).filter(|a| !a.noticed.is_empty()) else {
        return;
    };
    let turn = state.turn;
    let here = |key: &str| state.actors.on_level(&me.level).any(|a| a.key == key);
    let gone: Vec<String> = (me.noticed.iter())
        .filter(|&(key, &seen)| turn.saturating_sub(seen) > rules.memory_turns || !here(key))
        .map(|(key, _)| key.clone())
        .collect();
    if let Some(me) = state.actors.get_mut(&id) {
        for key in gone {
            me.noticed.remove(&key);
        }
    }
}

impl World {
    /// Whether actor `id` has noticed actor `other` (its set holds it), whether or not it sees
    /// it now.
    pub(in crate::world) fn has_noticed(&self, id: ActorId, other: ActorId) -> bool {
        let actors = &self.state.actors;
        (actors.get(&id)).is_some_and(|me| me.noticed.contains_key(actors.key(other).as_ref()))
    }

    /// `attacker` attacked `target` (a blow, a shot, a throw, a spell that rolls to hit): the
    /// target notices it, and so does every creature hostile to it whose sight reaches it now,
    /// with no check (module docs). Nothing without the rules; the player's set is the next
    /// slice's.
    pub(in crate::world) fn attack_noticed(&mut self, attacker: ActorId, target: ActorId) {
        if rules(&self.content).is_none() {
            return;
        }
        let Some(them) = self.state.actors.get(&attacker) else {
            return;
        };
        let (key, level, at) = (them.key.clone(), them.level.clone(), them.pos);
        let turn = self.state.turn;
        let (state, content) = (&self.state, &self.content);
        let watchers: Vec<ActorId> = (state.actors.on_level(&level))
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
                me.noticed.insert(key.clone(), turn);
            }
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
