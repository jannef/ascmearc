//! The animal companion (`docs/dev/creatures.md`): a beast that is the player's for good. It is an
//! ally of the
//! core (`ally.rs`: [`RareInputs::ally`](crate::world::turn::actor_derived::RareInputs::ally), the
//! side, the arm, the orders, the retinue) with `source = Companion(CompanionData)`,
//! `until = None`, and four things of its own:
//!
//! - **how it is gained**: Animal companion (the ranger's level 1, `TalentMods::companion`)
//!   brings one as the run begins ([`World::bring_companion`]): a beast drawn from the
//!   character's race's list in `data/companions.toml`, or at `rare_per_mille` from the rares,
//!   on the stream `companion/<race>,<class>` (two draws); its name on
//!   `companion/name/<actor id>` (one draw). Nothing else moves. A run restored makes none;
//!   with a companion already, none; the design's Tame is the other way to one;
//! - **growth** ([`CompanionData::grade`]): its level is its master's ([`World::grow_companion`]
//!   at every level-up, "Snel grows stronger."), never below its type's own; the hooks that
//!   read the grade above the type's level sit in `actor.rs` (hit points, the blow, Defence,
//!   Protection, the stats; `data/companions.toml [growth]`);
//! - **it always comes along** (`ally.rs::follow_along`): wherever it stands, held fast or not;
//! - **its nose** ([`World::smelled`]): a type with `nose` smells a hostile of its master's
//!   within that many cells (Chebyshev), however dark and through a closed door (the owner, §20),
//!   when its eyes find none; "Snel growls at the dark." once per thing scented unseen.
//!
//! Its name is said instead of "your hound" wherever an ally is named
//! ([`World::called_phrase`](crate::world::World::called_phrase), `fight::End::Named`,
//! `ally.rs::pack_args`). It dies as any creature does, leaving a corpse.

use crate::character::CharacterSpec;
use crate::combat::Profile;
use crate::content::{BodyKind, CompanionGrowth, Content, CreatureId, LevelKind, Trait};
use crate::geom::Pos;
use crate::lang::{Msg, Phrase};
use crate::msg;
use crate::rng::Rng;
use crate::sight::LineOfSight;
use crate::stats::Stat;
use crate::world::combat::fight;
use crate::world::{Actor, ActorId, AllySource, LevelState, World, WorldState};
use serde::{Deserialize, Serialize};

/// What a companion is beyond an ally ([`AllySource::Companion`]).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompanionData {
    /// Its name ("Snel"), said without an article.
    pub name: String,
    /// Its own level: its master's (`[growth] grade_percent` of it), never below its type's,
    /// and `lift` above that.
    pub grade: u8,
    /// How far above the grade its master's level gives it stands: a familiar's spell's rung
    /// (`FamiliarRules::lift`), kept as its master levels; 0 for a companion.
    pub lift: u8,
    /// What its nose is on: the hostile it last scented without seeing, so the growl is said
    /// once per thing scented.
    pub scent: Option<ActorId>,
    /// What Sic 'em set it on, while that hunt lasts (`sic.rs`): an order clears it.
    pub quarry: Option<ActorId>,
}

impl Actor {
    /// Its companion data, if it is someone's companion (not a familiar: the ranger's own
    /// rules read this).
    pub fn companion(&self) -> Option<&CompanionData> {
        match &self.rare().ally.as_ref()?.source {
            AllySource::Companion(data) => Some(data),
            AllySource::Summoned { .. }
            | AllySource::Familiar(_)
            | AllySource::Charmed { .. }
            | AllySource::Escort { .. } => None,
        }
    }

    /// Its data, if it is someone's **kept** beast, a companion or a familiar
    /// ([`AllySource::kept`]): what the shared rules read (the name, growth, always along).
    pub fn kept(&self) -> Option<&CompanionData> {
        self.rare().ally.as_ref()?.source.data()
    }
}

/// The starting beast a character of `spec` draws in the run of `seed`: at `rare_per_mille` one
/// of the rares, else one of the race's list (`None` without a list for the race).
/// Two draws on `companion/<spec>`, and nothing else.
pub fn draw(content: &Content, seed: u64, spec: &CharacterSpec) -> Option<CreatureId> {
    let rules = &content.companions().start;
    let list = rules.list_of(&spec.race)?;
    let mut rng = Rng::stream(seed, &format!("companion/{spec}"));
    let rare = rng.below(1000) < rules.rare_per_mille;
    let pool = if rare { rules.rare.as_slice() } else { list };
    let at = rng.below(u32::try_from(pool.len()).unwrap_or(u32::MAX));
    pool.get(at as usize).copied()
}

/// The name of the companion that is actor `id` in the run of `seed`: one draw on
/// `companion/name/<id>`.
pub fn name_for(content: &Content, seed: u64, id: ActorId) -> String {
    let rules = content.companions();
    let mut rng = Rng::stream(seed, &format!("companion/name/{}", id.0));
    let at = rng.below(u32::try_from(rules.names.len()).unwrap_or(u32::MAX));
    rules.names.get(at as usize).cloned().unwrap_or_default()
}

impl World {
    /// The player's companion, if they have one: their one ally of source `Companion`, on any
    /// level or in the retinue.
    pub fn companion(&self) -> Option<ActorId> {
        (self.allies_of(self.state.player).into_iter())
            .find(|id| self.state.actors[id].companion().is_some())
    }

    /// Actor `actor` as the player calls it in a line, as a phrase (`called`'s words): a kept
    /// beast or a shop's keeper by its name, a named person by it, a servant as the player's
    /// ("your butler"), anyone else by its creature type ("the gardener").
    pub(in crate::world) fn called_phrase(&self, actor: &Actor) -> Phrase {
        if let Some(data) = actor.kept() {
            return Phrase::literal(&data.name);
        }
        let keeper = (self.state.levels.get(actor.level.as_str()))
            .and_then(|level| level.shops.iter().find(|s| s.keeper == actor.id));
        let proper = (self.dialogue_of(actor)).and_then(|d| self.content.proper_name_phrase(d));
        let servant = (self.dialogue_of(actor)).is_some_and(|d| {
            let d = self.content.dialogue(d);
            d.stipend.is_some() || d.partner.is_some() || d.patron.is_some()
        });
        let creature = fight::creature(self.content.creature(actor.creature));
        match (keeper, proper) {
            (Some(shop), _) => Phrase::literal(&shop.name),
            (None, Some(name)) => name,
            (None, None) if servant => creature.owned_by(self.you()),
            (None, None) => creature,
        }
    }

    /// Ally `id` as the subject of a line, as a phrase: an escort by what the player calls it, a
    /// kept beast by its name, any other as the player's ("your wolf").
    pub(in crate::world) fn ally_phrase(&self, id: ActorId) -> Phrase {
        let actor = &self.state.actors[&id];
        if actor.escorting().is_some() {
            return self.called_phrase(actor);
        }
        match actor.kept() {
            Some(data) => Phrase::literal(&data.name),
            None => fight::creature(self.content.creature(actor.creature)).owned_by(self.you()),
        }
    }

    /// Animal companion's beast as the run begins (the module docs): drawn, made beside the
    /// player (into the retinue on the overworld), named, and said. Nothing without the talent,
    /// a character, or with a companion already.
    pub(in crate::world) fn bring_companion(&mut self) {
        let content = self.content.clone();
        if self.companion().is_some() {
            return;
        }
        // Keyed by the lineage (a half-elf's list), `character/template.rs`.
        let Some(spec) = self.lineage_spec() else {
            return;
        };
        if !self.state.player().talent_mods(&content).beast.companion {
            return;
        }
        let rules = content.companions();
        let Some(creature) = draw(&content, self.state.seed, &spec) else {
            return;
        };
        let level = self.state.current_level.clone();
        let overworld = self.state.current().kind() == LevelKind::Overworld;
        let at = match overworld {
            true => self.player_pos(),
            false => self.free_cell_near(&level, self.player_pos()),
        };
        let grade = (rules.growth).grade(self.player_level(), content.creature(creature).level);
        let data = CompanionData {
            name: String::new(),
            grade,
            lift: 0,
            scent: None,
            quarry: None,
        };
        let id = self.make_ally(creature, at, AllySource::Companion(data), None);
        let name = name_for(&content, self.state.seed, id);
        if let Some(actor) = self.state.actors.get_mut(&id) {
            {
                let mut edit = actor.edit(&content);
                if let Some(data) = edit.kept() {
                    data.name = name.clone();
                }
                if overworld && let Some(ally) = edit.ally() {
                    ally.retinue = true;
                }
            }
            // Its grade raised its maximum: it starts whole.
            actor.hp = actor.max_hp();
        }
        let kind = fight::creature(content.creature(creature));
        self.say(
            Msg::new(msg::allies::COMPANION_ARRIVES)
                .role("name", Phrase::literal(&name))
                .role("kind", kind),
        );
    }

    /// Creature `id` becomes the player's companion where it stands (Tame, `tame.rs`): it keeps
    /// its actor (hit points, statuses, its place), takes the player's side (their faction as
    /// its `faction_override`, as [`World::make_ally`] gives a made one), forgets what it was
    /// about (`Mind` and its patrol cleared), and is graded at the player's level (its hit
    /// points rising with its maximum) and named (one draw on `companion/name/<id>`). Returns its name; `None`
    /// without the actor.
    pub(super) fn adopt(&mut self, id: ActorId) -> Option<String> {
        let content = self.content.clone();
        let rules = content.companions();
        let player = self.state.player;
        let faction = self.state.player().faction(&content);
        let level = self.player_level();
        let name = name_for(&content, self.state.seed, id);
        let actor = self.state.actors.get_mut(&id)?;
        let before = actor.max_hp();
        let grade = (rules.growth).grade(level, content.creature(actor.creature).level);
        actor.rare_mut().faction_override = faction;
        actor.mind = crate::world::Mind::default();
        actor.patrol = None;
        let ally = crate::world::Ally {
            master: player,
            source: AllySource::Companion(CompanionData {
                name: name.clone(),
                grade,
                lift: 0,
                scent: None,
                quarry: None,
            }),
            order: crate::world::Order::Follow,
            retinue: false,
            until: None,
            rooted: false,
        };
        self.state.actors.set_ally(&self.content, id, Some(ally));
        let actor = self.state.actors.get_mut(&id)?;
        let after = actor.max_hp();
        // One of a band may have stood above the grade it has now.
        actor.hp = (actor.hp + (after - before).max(0)).min(after);
        Some(name)
    }

    /// The player's level changed: the grade of each kept beast of theirs (a companion, a
    /// familiar) follows it (never down), its `lift` above it kept, its hit points rising with
    /// its maximum; "Snel grows stronger." among the level's news, in actor id order.
    pub(in crate::world) fn grow_companion(&mut self) {
        let content = self.content.clone();
        let rules = content.companions();
        let level = self.player_level();
        for id in self.allies_of(self.state.player) {
            let Some(actor) = self.state.actors.get_mut(&id) else {
                continue;
            };
            let own = content.creature(actor.creature).level;
            let grade = rules.growth.grade(level, own);
            let before = actor.max_hp();
            let name = {
                let mut edit = actor.edit(&content);
                let Some(data) = edit.kept() else {
                    continue;
                };
                let grade = grade.saturating_add(data.lift);
                if grade <= data.grade {
                    continue;
                }
                data.grade = grade;
                data.name.clone()
            };
            let after = actor.max_hp();
            actor.hp += after - before;
            let who = Phrase::literal(&name);
            self.action
                .news
                .push(Msg::new(msg::allies::GROWS_STRONGER).role("who", who));
        }
    }

    /// The nearest actor ally `id`'s nose finds (the module docs): one `wanted` within its
    /// type's `nose` (Chebyshev) that a smell reaches (its line of sight with closed doors open,
    /// whatever the light); ties by lower id. `None` for a type without a nose.
    pub(super) fn smelled(
        &self,
        id: ActorId,
        wanted: &dyn Fn(&WorldState, &Content, &Actor, &Actor) -> bool,
    ) -> Option<(ActorId, Pos)> {
        let me = &self.state.actors[&id];
        smelt(&self.state, &self.content, me, wanted)
            .into_iter()
            .next()
    }

    /// Ally `id` scented `target` without seeing it (`ally.rs::ally_decides`): a companion growls,
    /// "Snel growls at the dark.", when the player sees it and not what it smells, once per
    /// thing scented ([`CompanionData::scent`] remembers; a summon with a nose hunts in silence).
    pub(super) fn scented(&mut self, id: ActorId, target: ActorId, at: Pos) {
        let Some(me) = self.state.actors.get(&id) else {
            return;
        };
        let pos = me.pos;
        let Some(data) = me.kept() else {
            return;
        };
        let fresh = data.scent != Some(target);
        if let Some(actor) = self.state.actors.get_mut(&id)
            && let Some(data) = actor.edit(&self.content).kept()
        {
            data.scent = Some(target);
        }
        if fresh && self.perception.sees_actors_at(pos) && !self.perception.sees_actors_at(at) {
            let who = self.ally_phrase(id);
            self.say(Msg::new(msg::allies::GROWLS_AT_THE_DARK).role("who", who));
        }
    }
}

/// Every actor `me`'s nose finds, nearest first (ties by lower id): each `wanted` one on its
/// level, not in the retinue nor disguised (a mimic smells of nothing), within its type's `nose`
/// (Chebyshev) and reached by a smell (a line of sight from `me` with closed doors counted open,
/// whatever the light; never through a wall). Empty for a type without a nose. The ally's arm
/// takes the first ([`World::smelled`]); Hunter's bond shows the player them all
/// (`Perception::compute`). Pure: nothing drawn, nothing changed.
pub(crate) fn smelt(
    state: &WorldState,
    content: &Content,
    me: &Actor,
    wanted: &dyn Fn(&WorldState, &Content, &Actor, &Actor) -> bool,
) -> Vec<(ActorId, Pos)> {
    match content.creature(me.creature).nose {
        Some(nose) => smelt_within(state, content, me, nose, wanted),
        None => Vec::new(),
    }
}

/// [`smelt`] with a reach of `nose` cells, whatever `me`'s type has (a familiar's for Familiar's
/// sight, `Perception::compute`).
pub(crate) fn smelt_within(
    state: &WorldState,
    content: &Content,
    me: &Actor,
    nose: i32,
    wanted: &dyn Fn(&WorldState, &Content, &Actor, &Actor) -> bool,
) -> Vec<(ActorId, Pos)> {
    let ids = state.in_focus(&me.level);
    let mut near: Vec<(i32, ActorId, Pos)> = (state.actors.of(&ids))
        .filter(|a| a.id != me.id && !a.in_retinue())
        .filter(|a| a.pos.chebyshev(me.pos) <= nose)
        .filter(|a| !a.effects.hides(content) && wanted(state, content, me, a))
        .map(|a| (a.pos.dist2(me.pos), a.id, a.pos))
        .collect();
    if near.is_empty() {
        return Vec::new();
    }
    near.sort_unstable();
    let level: &LevelState = state.current();
    // A smell passes a closed door; the radius covers the Chebyshev square's corners.
    let los = LineOfSight::compute(me.pos, nose * 3 / 2 + 1, |q| {
        level.is_opaque(content, q) && !level.is_closed_door(content, q)
    });
    (near.into_iter())
        .filter(|&(_, _, p)| los.contains(p))
        .map(|(_, other, p)| (other, p))
        .collect()
}

/// The growth hooks (`data/companions.toml [growth]`; the module docs): what a companion's grade
/// above its type's level adds, read by `actor.rs` beside the type's own numbers. Nothing for
/// anyone else but a shopkeeper, whose pace is its grade, by a table of its own
/// (`data/shops.toml [keeper.growth]`; `world/people/keeper.rs`), and a band's member, whose pace
/// is the level it fights at (`world/levels/encounter_party.rs`).
impl Actor {
    /// Its pace is raised to `level`, never lowered, its hit points rising with their maximum.
    pub(in crate::world) fn keep_pace(&mut self, content: &Content, level: u8) {
        if level <= self.rare().pace {
            return;
        }
        let before = self.max_hp();
        self.edit(content).rare().pace = level;
        self.hp += self.max_hp() - before;
    }

    fn growth(&self, content: &Content) -> Option<(CompanionGrowth, i32)> {
        let own = content.creature(self.creature).level;
        let (growth, grade) = match (self.kept(), self.rare().pace) {
            (Some(data), _) => (content.companions().growth, data.grade),
            (None, 0) => return None,
            (None, pace) if content.kind_has(self.true_type(), Trait::Shopkeeper) => {
                let growth = content.shops().keeper.growth;
                (growth, growth.grade(pace, own))
            }
            (None, pace) => (content.companions().growth, pace),
        };
        Some((growth, CompanionGrowth::above(grade, own))).filter(|&(_, above)| above > 0)
    }

    /// Hit points above the type's: `hp_per_level` a level ([`Actor::max_hp`]).
    pub(in crate::world) fn growth_hp(&self, content: &Content) -> i32 {
        self.growth(content)
            .map_or(0, |(g, above)| g.hp_per_level * above)
    }

    /// What the grade adds to `stat`: Strength, Dexterity, and Toughness +1 per `stat_every`.
    pub(in crate::world) fn growth_stat(&self, content: &Content, stat: Stat) -> i32 {
        match stat {
            Stat::Strength | Stat::Dexterity | Stat::Toughness => self
                .growth(content)
                .map_or(0, |(g, above)| above / g.stat_every),
            _ => 0,
        }
    }

    /// Natural Defence the grade adds: +1 per `defence_every` ([`Actor::defence`]).
    pub(in crate::world) fn growth_defence(&self, content: &Content) -> i32 {
        self.growth(content)
            .map_or(0, |(g, above)| above / g.defence_every)
    }

    /// The natural Protection of a companion at its grade: its body's (its hide's `body`, a
    /// hide without one) by the body rule (`data/rules/tuning.toml` `[body]`), for the type's
    /// own to be taken over when it is more ([`Actor::protection_plus`]); 0 for anyone else.
    pub(in crate::world) fn growth_protection(&self, content: &Content) -> i32 {
        let Some(data) = self.kept() else {
            return 0;
        };
        let body =
            (content.creature(self.creature).natural.as_ref()).map_or(BodyKind::Hide, |h| h.body);
        content.tuning().body.protection(body, data.grade)
    }

    /// `profile` with what the grade adds to a companion's blow: +1 to hit per `to_hit_every`,
    /// +1 damage per `damage_bonus_every`, one more die per `damage_dice_every`
    /// ([`Actor::melee`]).
    pub(in crate::world) fn grown(&self, content: &Content, mut profile: Profile) -> Profile {
        if let Some((g, above)) = self.growth(content) {
            profile.to_hit += above / g.to_hit_every;
            profile.bonus += above / g.damage_bonus_every;
            let dice = above / g.damage_dice_every;
            if dice > 0 {
                profile.damage = profile.damage.more(u32::try_from(dice).unwrap_or(0));
            }
        }
        profile
    }
}

#[cfg(test)]
#[path = "companion_tests.rs"]
mod tests;
