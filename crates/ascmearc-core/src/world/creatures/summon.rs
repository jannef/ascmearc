//! Summoning (#520): a creature with `[creature.summon]` in its type
//! (`content/summon.rs`) calls forth creatures of its side. Enemy-only: no player ability.
//!
//! **When** ([`World::summons_at`], asked first in `ai.rs::fight`): it sees a hostile within its
//! summoning's `range`, its casting is not blocked (Silenced), its cooldown status is off, it has
//! the mana, fewer than `most` of those it summoned live, and a free cell lies within `spread`.
//! Deciding draws nothing.
//!
//! **What** ([`World::creature_summons`]): it pays the mana (`World::spend_mana`), takes the
//! cooldown status, makes a spell's noise, and rolls `count` on the gameplay stream; then each
//! creature is one of the pool (`below(pool.len())`), made (`travel::make_creature`, its gear
//! rolled as a spawn's) on the next of the free cells ([`World::summon_cells`]). Fewer cells than
//! the roll, or than `most` leaves room for: fewer come. The summoned take the summoning's
//! `faction`, else the summoner's (a gate's fiends come `loosed`, #1316); a summoner set on
//! another side than its type's (a gate the Pit's warden opened, #1298) brings them to that side
//! instead. They remember who called them ([`crate::world::Actor::summoner`]); a kill of one pays its
//! experience like any other. The action costs a `cast`.
//!
//! **Words**: the player who sees the summoner is told what it calls forth that they see
//! ("The goblin wizard calls forth 2 goblins and a warg!", "something" for none); unseen, only
//! what appears where they see it ("A skeleton appears!").

use crate::action::{AttackKind, Event};
use crate::content::{ActionKind, Content, CreatureId, CreatureSpawn};
use crate::geom::Pos;
use crate::lang::{Arg, Msg};
use crate::msg;
use crate::noise::Act;
use crate::rng::{Rng, draw};
use crate::sight::LineOfSight;
use crate::world::combat::fight;
use crate::world::turn::phrase::something;
use crate::world::{ActorId, World};

impl World {
    /// Whether creature `id` summons now, at a hostile it sees at `at` (module docs).
    pub(super) fn summons_at(&self, id: ActorId, at: Pos) -> bool {
        let me = &self.state.actors[&id];
        let Some(summon) = self.content.creature(me.creature).summon.as_ref() else {
            return false;
        };
        me.pos.chebyshev(at) <= summon.range
            && !me.effects.has(summon.status)
            && me
                .effects
                .blocking(&self.content, ActionKind::Cast)
                .is_none()
            && me.mana >= me.mana_cost(&self.content, summon.mana)
            && self.live_summons(id) < usize::from(summon.most)
            && !self.summon_cells(id, summon.spread).is_empty()
    }

    /// How many creatures summoned by `id` live beside it: not those it left on another level
    /// when it followed the player (`stair_followers.rs`).
    pub(in crate::world) fn live_summons(&self, id: ActorId) -> usize {
        let Some(me) = self.state.actors.get(&id) else {
            return 0;
        };
        let near = self.state.in_focus(&me.level);
        (self.state.actors.of(&near))
            .filter(|a| a.rare().summoner == Some(id))
            .count()
    }

    /// Where creature `id`'s summoned may appear: the cells within `spread` (Chebyshev) it has a
    /// line of sight to, walkable, with no one there, and not a sanctuary it would shun; nearest
    /// first (Chebyshev distance, then squared distance, then row order). The dev `ally:` places
    /// the player's allies with it too (`ally.rs`).
    pub(in crate::world) fn summon_cells(&self, id: ActorId, spread: i32) -> Vec<Pos> {
        let me = &self.state.actors[&id];
        let level = self.state.current();
        let radius = LineOfSight::radius_for(2 * spread * spread);
        let los = LineOfSight::compute(me.pos, radius, |p| level.is_opaque(&self.content, p));
        let shuns = self.shuns(id);
        let mut cells: Vec<Pos> = (-spread..=spread)
            .flat_map(|dy| (-spread..=spread).map(move |dx| (dx, dy)))
            .map(|(dx, dy)| Pos::new(me.pos.x + dx, me.pos.y + dy))
            .filter(|&p| p != me.pos && los.contains(p))
            // A summon is put in focus (`docs/design/continuous-world.md` §5.2).
            .filter(|&p| level.in_focus(p) && level.is_walkable(&self.content, p))
            .filter(|&p| self.state.actor_at(&level.record.id, p).is_none() && !shuns(p))
            .collect();
        cells.sort_by_key(|p| (p.chebyshev(me.pos), p.dist2(me.pos), p.y, p.x));
        cells
    }

    /// One creature drawn from summoning pool `pool` (not empty) on the gameplay stream, shared
    /// by the enemy summoner and the player's summon spells (`summon_spell.rs`). Without a
    /// `bias`, or with one that matches nothing, one `below(pool.len())`, each entry as likely.
    /// With one (the owner's Q9 of #828: `AllyMods::summon_bias`), an entry whose type
    /// carries a bias's tag weighs that bias's weight (several multiply), the rest 1, and the
    /// draw is one `below(total)`; a total of 0 falls back to the plain draw.
    pub(in crate::world) fn summon_draw(
        &mut self,
        by: ActorId,
        pool: &[CreatureId],
        bias: &[(String, u32)],
    ) -> CreatureId {
        let mut rng = draw!(self, "summon/draw/{}", self.state.actors.key(by));
        let plain = |rng: &mut Rng| {
            let len = u32::try_from(pool.len()).unwrap_or(u32::MAX);
            pool[rng.below(len) as usize]
        };
        if bias.is_empty() {
            return plain(&mut rng);
        }
        let weights: Vec<u32> = (pool.iter())
            .map(|&c| {
                let tags = &self.content.creature(c).tags;
                (bias.iter())
                    .filter(|(tag, _)| tags.contains(tag))
                    .fold(1u32, |w, &(_, by)| w.saturating_mul(by))
            })
            .collect();
        if weights.iter().all(|&w| w == 1) {
            return plain(&mut rng);
        }
        let weighted: Vec<(CreatureId, u32)> = pool.iter().copied().zip(weights).collect();
        match rng.weighted(&weighted, |&(_, w)| w) {
            Some(&(creature, _)) => creature,
            None => plain(&mut rng),
        }
    }

    /// Creature `id` summons (its AI saw to it that it can). Returns the price: a `cast`.
    pub(in crate::world) fn creature_summons(
        &mut self,
        id: ActorId,
        events: &mut Vec<Event>,
    ) -> i64 {
        let content = self.content.clone();
        let me = &self.state.actors[&id];
        let price = self.price_of(id, ActionKind::Cast);
        let Some(summon) = content.creature(me.creature).summon.as_ref() else {
            return price;
        };
        let cells = self.summon_cells(id, summon.spread);
        if !self.spend_mana(id, summon.mana) {
            return price;
        }
        self.afflict(id, summon.status, summon.degrees, None, events);
        self.make_noise(id, Act::Attack(AttackKind::Spell));
        let me = &self.state.actors[&id];
        // The summoning's own `faction` holds only for a summoner of its type's faction: one set
        // on another side (a gate a warden opened) brings its summons to that side.
        let faction = match me.rare().faction_override {
            None => summon.faction.or_else(|| me.faction(&content)),
            Some(side) => Some(side),
        };
        let pos = me.pos;
        let rolled = summon
            .count
            .roll(&mut draw!(self, "summon/count/{}", me.key));
        let count = usize::try_from(rolled.max(1)).unwrap_or(1);
        // Never more live at once than `most`.
        let room = usize::from(summon.most).saturating_sub(self.live_summons(id));
        let count = count.min(room);
        let level = self.state.current_level.clone();
        let mut came: Vec<(CreatureId, Pos)> = Vec::new();
        for &at in cells.iter().take(count) {
            let creature = self.summon_draw(id, &summon.pool, &[]);
            let own = content.creature(creature).faction;
            let spawn = CreatureSpawn {
                creature,
                faction: faction.filter(|&f| Some(f) != own),
                alignment: None,
                npc: None,
                pos: at,
                route: Vec::new(),
                carry: Vec::new(),
                equipment: Default::default(),
                rolls_gear: true,
                asleep: false,
                status: Vec::new(),
            };
            let made = crate::world::levels::travel::make_creature(
                &mut self.state,
                &content,
                &level,
                &spawn,
            );
            if let Some(actor) = self.state.actors.get_mut(&made) {
                actor.rare_mut().summoner = Some(id);
            }
            self.spawned += 1;
            came.push((creature, at));
        }
        self.say_summoning(id, pos, &came);
        price
    }

    /// What the player is told of creature `id`'s summoning at `pos` that brought `came`
    /// (module docs).
    fn say_summoning(&mut self, id: ActorId, pos: Pos, came: &[(CreatureId, Pos)]) {
        let content = self.content.clone();
        // What the player sees appear, by type in the order they came.
        let mut seen: Vec<(CreatureId, u32)> = Vec::new();
        for &(c, at) in came {
            if !self.perception.sees_actors_at(at) {
                continue;
            }
            match seen.iter_mut().find(|(s, _)| *s == c) {
                Some((_, n)) => *n += 1,
                None => seen.push((c, 1)),
            }
        }
        let came = counted_arg(&content, &seen);
        let summoner = &self.state.actors[&id];
        let def = content.creature(summoner.creature);
        let line = if self.perception.sees_actors_at(pos) {
            let verb = match def.summon {
                Some(_) => Arg::said(crate::content::data_word::creature_verb(&def.id, "summon")),
                None => Arg::from(msg::creatures::VERB_SUMMONS),
            };
            let what = came.unwrap_or_else(|| something().into());
            Msg::new(msg::creatures::SUMMONS)
                .role("who", fight::creature(def))
                .role("verb", verb)
                .role("what", what)
        } else if let Some(came) = came {
            Msg::new(msg::creatures::APPEAR).role("what", came)
        } else {
            return;
        };
        self.say(line);
    }
}

/// Creatures the player saw come, `(type, how many)` in the order they came, as one argument a
/// line says counted ("a kobold", "2 goblins", "a kobold and 2 goblins"): one type alone is its
/// phrase with its count, so its number agrees the verb; several types a list. None for none.
pub(super) fn counted_arg(content: &Content, seen: &[(CreatureId, u32)]) -> Option<Arg> {
    let mut phrases: Vec<Arg> = (seen.iter())
        .map(|&(c, n)| fight::creature(content.creature(c)).count(n).into())
        .collect();
    match phrases.len() {
        0 => None,
        1 => phrases.pop(),
        _ => Some(Arg::List(phrases)),
    }
}
