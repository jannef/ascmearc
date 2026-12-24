//! The actor pokes and readers the world's tests share, named from
//! `crate::test_support`: they live here because they reach what only `world` sees.

use super::combat::blow::Made;
use super::combat::powers::{Moments, Situation};
use super::*;
use crate::action::{AttackKind, Event};
use crate::combat::{Blow, Profile, Strike};
use crate::content::{CreatureSpawn, ObjectId, RecipeId, StatusId};
use crate::magic::{Affix, Rarity};
use crate::object::Stack;
use crate::skills::Trained;
use crate::stats::{PerStat, Stats};
use crate::test_support::{known, noticed, run, scene, texts};
use std::sync::LazyLock;

/// The record of the place the player is in ([`crate::WorldState::here`]), to change.
pub(crate) fn here_mut(w: &mut World) -> &mut super::ChunkRecord {
    let at = w.player_pos();
    w.state.current_mut().record_at_mut(at)
}

/// The player stands at `at` and has looked around from there (`test_support::stand_at` only
/// puts them there: what they see is still the old place's).
pub(crate) fn stand_and_look(world: &mut World, at: Pos) {
    crate::test_support::stand_at(world, at);
    world.perceive(&mut Vec::new());
}

/// Who stands at (`x`, `y`) of the current level.
pub(crate) fn actor_at(w: &World, x: i32, y: i32) -> ActorId {
    let level = w.state.current().id();
    w.state.actor_at(level, Pos::new(x, y)).expect("someone").id
}

/// The creatures of type `creature`, by id.
pub(crate) fn all_of(w: &World, creature: &str) -> Vec<ActorId> {
    let kind = w.content.creature_id(creature).expect(creature);
    let all = w.state.actors.values().filter(|a| a.creature == kind);
    all.map(|a| a.id).collect()
}

/// The first creature of type `creature`.
pub(crate) fn first_of(w: &World, creature: &str) -> ActorId {
    *all_of(w, creature).first().expect(creature)
}

/// The events of `actions`, one after another.
pub(crate) fn events(w: &mut World, actions: &str) -> Vec<Event> {
    (run(w, actions).into_iter().flat_map(|o| o.events)).collect()
}

/// The attacks of `by` at `on` among `events`, each its kind and how it landed.
pub(crate) fn attacks(
    events: &[Event],
    by: ActorId,
    on: ActorId,
) -> Vec<(AttackKind, Option<Strike>)> {
    let attacks = events.iter().filter_map(|e| match *e {
        Event::Attacked {
            attacker,
            target,
            kind,
            strike,
            ..
        } if (attacker, target) == (by, on) => Some((kind, strike)),
        _ => None,
    });
    attacks.collect()
}

pub(crate) fn object(w: &World, id: &str) -> ObjectId {
    w.content().object_id(id).unwrap_or_else(|| panic!("{id}"))
}

/// The id of the terrain at `p` of the current level.
pub(crate) fn terrain_at(w: &World, p: Pos) -> &str {
    &w.content().terrain(w.state.current().terrain[p]).id
}

/// Terrain `id` put at `p` of the current level.
pub(crate) fn lay_terrain(w: &mut World, p: Pos, id: &str) {
    let terrain = w.content().terrain_id(id).expect(id);
    w.set_terrain(p, terrain);
}

pub(crate) fn status(w: &World, id: &str) -> StatusId {
    w.content().status_id(id).unwrap_or_else(|| panic!("{id}"))
}

/// The player takes talent `id`, without a level to pick it at.
pub(crate) fn take(w: &mut World, id: &str) {
    assert!(w.content().talents().id(id).is_some(), "{id}");
    w.player_takes(id, None);
}

/// A run of the showcase as a human warrior with nothing carried or worn, no weapon skill
/// trained, and no talent.
pub(crate) fn bare_warrior() -> World {
    let content = crate::test_support::builtin();
    let spec: crate::character::CharacterSpec = "human,warrior".parse().expect("a character");
    let mut w = World::with_character(content.clone(), "showcase", Some(7), Some(&spec))
        .expect("the showcase");
    let me = w.player_mut();
    let mut edit = me.edit(&content);
    edit.inventory.set_stacks(Vec::new(), &content);
    edit.inventory.set_equipment(Default::default(), &content);
    edit.rare().talents = Default::default();
    drop(edit);
    me.weapon_skills = Default::default();
    w
}

/// Actor `id` gets `stack` and puts it on, in the first free slot it fits: a weapon in a hand.
pub(crate) fn wear(w: &mut World, id: ActorId, stack: Stack) {
    let content = w.content().clone();
    let me = w.state.actors.get_mut(&id).expect("the actor");
    let slot = crate::equipment::free_slot(&content, me.equipment(), stack.object);
    let slots = crate::equipment::slots_taken(&content, stack.object, slot.expect("a free slot"));
    let item = me.edit(&content).inventory.push(stack, &content);
    me.edit(&content).inventory.put_on(&slots, item, &content);
}

/// How many of object `id` the player carries.
pub(crate) fn carried(w: &World, id: &str) -> u32 {
    let id = object(w, id);
    let pack = w.state.player().inventory.iter();
    pack.filter(|s| s.object == id).map(|s| s.count).sum()
}

/// The player's points of resource `id`, if they hold the pool.
pub(crate) fn held(w: &World, id: &str) -> Option<u16> {
    let id = w
        .content()
        .resource_id(id)
        .unwrap_or_else(|| panic!("{id}"));
    (w.state.player().rare().resources.get(id)).map(|p| p.value)
}

/// Actor `id` is trained in `skill` at `value` with no marks, or not at all (`None`); their other
/// skills stay as they were.
pub(crate) fn train(w: &mut World, id: ActorId, skill: &str, value: Option<u8>) {
    let skill = w.content.skill_id(skill).expect("skill");
    let mut edit = w.edit_actor(id).expect("actor");
    let others = edit.skills.iter().filter(|(s, _)| *s != skill);
    let all = others
        .chain(value.map(|v| (skill, Trained::at(v))))
        .collect();
    edit.skills = all;
}

/// The player stands on the first free cell beside actor `id`, on their own level (no time
/// passes); the way to it.
pub(crate) fn beside_actor(w: &mut World, id: ActorId) -> Dir {
    let at = w.state.actors[&id].pos;
    let (player, level) = (w.player_id(), w.state.current());
    let free = |p: Pos| {
        let taken = w.state.actor_at(level.id(), p);
        level.is_walkable(w.content(), p) && taken.is_none_or(|a| a.id == player)
    };
    let from = (Dir::ALL.into_iter()).find(|&d| free(at.step(d)));
    let from = from.expect("a free cell beside them");
    stand_and_look(w, at.step(from));
    from.opposite()
}

/// Unique character `npc`, on the player's level.
pub(crate) fn person(w: &World, npc: &str) -> ActorId {
    let on_level = w.state.actors.on_level(w.state.current().id());
    let mut them = on_level.filter(|a| a.rare().npc.as_deref() == Some(npc));
    them.next().unwrap_or_else(|| panic!("{npc} is here")).id
}

/// [`beside_actor`] of [`person`] `npc`.
pub(crate) fn beside_person(w: &mut World, npc: &str) -> Dir {
    beside_actor(w, person(w, npc))
}

/// The player's quests are those of `quests` and no other: each done, as if handed in, as often
/// as it is named.
pub(crate) fn quests_done(w: &mut World, quests: &[&str]) {
    let times = |q: &str| quests.iter().filter(|other| **other == q).count();
    let done = |q: &&str| {
        let record = serde_json::json!({ "stage": "done", "completed": times(q) });
        (q.to_string(), record)
    };
    let records: serde_json::Map<_, _> = quests.iter().map(done).collect();
    let json = serde_json::json!({ "records": records }).to_string();
    w.state.quests = crate::test_support::quests(&json);
    w.state.quests.campaign = w.state.campaign.clone();
    w.state.quests.rebuild(&w.content);
}

/// [`train`] for the player.
pub(crate) fn trained(w: &mut World, skill: &str, value: Option<u8>) {
    train(w, w.state.player, skill, value);
}

/// The marks gathered on the player's skill `skill`; none when they are untrained in it.
pub(crate) fn skill_marks(w: &World, skill: &str) -> Option<u8> {
    let skill = w.content.skill_id(skill).expect("skill");
    w.state.player().skills.get(skill).map(|t| t.marks)
}

impl World {
    /// Trains the player in Mining at 0, if untrained: digging needs it, and at 0 it
    /// adds nothing to the work, so a test's times are the untrained digger's of before. The
    /// test helper of every file that digs.
    pub(crate) fn learn_mining(&mut self) {
        let id = self.content().skill_id("mining").expect("Mining");
        if self.state.player().skills.get(id).is_none() {
            self.edit_player().skills.add(id, 0);
        }
    }
}

/// The player's people become the race `id` for good.
pub(crate) fn become_race(w: &mut World, id: &str) {
    let people = w.content.race_people(id).expect(id);
    w.change_species(people);
}

/// The player is of `level`, given nothing of what the levels bring.
pub(crate) fn of_level(w: &mut World, level: u8) {
    let factor = w.experience_factor();
    w.state.experience = w.content.experience().threshold_for(level, factor);
    w.edit_player().own_level = level;
}

/// The player gains the experience that takes them to `level`: every choice it brings is due.
pub(crate) fn level_to(w: &mut World, level: u8) {
    let factor = w.experience_factor();
    let need = w.content.experience().threshold_for(level, factor);
    let more = need - w.player_xp();
    run(w, &format!("xp:{more}"));
    assert_eq!(w.player_level(), level);
}

/// [`level_to`], every choice made (`levelup:auto`).
pub(crate) fn level_to_spent(w: &mut World, level: u8) {
    level_to(w, level);
    if w.due().is_some() {
        run(w, "levelup:auto");
    }
    assert_eq!(w.due(), None, "every choice spent");
}

/// `stack` at the end of the player's pack, in a place of its own (it joins no stack there);
/// its position.
pub(crate) fn gives_stack(w: &mut World, stack: Stack) -> usize {
    let content = w.content.clone();
    w.edit_player().inventory.push(stack, &content)
}

/// [`gives_stack`] of `count` of object `id`.
pub(crate) fn gives(w: &mut World, id: &str, count: u32) -> usize {
    let stack = Stack::new(object(w, id), count);
    gives_stack(w, stack)
}

/// [`gives_stack`] of `count` pieces of `material` (ingots, billets, hides).
pub(crate) fn gives_pieces(w: &mut World, material: &str, count: u32) -> usize {
    let id = w.content.material_id(material).expect(material);
    let stack = crate::piece::make(&w.content, id, count).expect("pieces");
    gives_stack(w, stack)
}

/// `id`'s weapon skills and styles are exactly `values`.
pub(crate) fn weapon_values(w: &mut World, id: ActorId, values: &[(&str, u16)]) {
    let content = w.content().clone();
    let table = content.weapon_skills();
    let values = (values.iter()).map(|&(skill, value)| (table.id(skill).expect(skill), value));
    w.state_mut()
        .actors
        .get_mut(&id)
        .expect("the actor")
        .weapon_skills = crate::weapon_skills::WeaponSkills::from_values(values);
}

/// Actor `id` carries `stacks` alone and wears them all, each put on as [`wear`] does; with
/// none, it carries nothing.
pub(crate) fn outfit(w: &mut World, id: ActorId, stacks: impl IntoIterator<Item = Stack>) {
    let content = w.content.clone();
    let mut edit = w.edit_actor(id).expect("the actor");
    edit.inventory.set_stacks(Vec::new(), &content);
    edit.inventory.set_equipment(Default::default(), &content);
    drop(edit);
    for stack in stacks {
        wear(w, id, stack);
    }
}

/// The player's pack, each stack as they know it ("3 steel ingots").
pub(crate) fn pack_names(w: &World) -> Vec<String> {
    let pack = w.state.player().inventory.iter();
    pack.map(|s| w.lore().describe(s)).collect()
}

/// An `object` of `rarity` and item level `level` with each of `affixes` (id, tier) at its tier's
/// least value; a rare one is a "Grim Bite". `known`: whether the player has identified it.
pub(crate) fn magic_item(
    w: &World,
    object: &str,
    (rarity, level): (Rarity, u8),
    affixes: &[(&str, u8)],
    known: bool,
) -> Stack {
    let affixes = affixes.iter().map(|&(id, tier)| {
        let def = w.content.affixes().get(id).expect(id);
        let value = def.tiers[usize::from(tier) - 1].min;
        let id = id.into();
        Affix { id, tier, value }
    });
    let affixes = affixes.collect();
    let mut stack = crate::test_support::enchanted(&w.content, object, (rarity, level), affixes);
    stack.magic_mut().expect("magic").identified = known;
    stack
}

pub(crate) fn recipe(w: &World, id: &str) -> RecipeId {
    w.content.recipes().id(id).expect(id)
}

/// Actor `id` suffers `degrees` more of status `status`, caused by no one.
pub(crate) fn afflict(w: &mut World, id: ActorId, status: &str, degrees: u16) {
    let status = self::status(w, status);
    w.afflict(id, status, degrees, None, &mut Vec::new());
}

/// Puts actor `id` to sleep: it takes no turn and is unaware of everyone.
pub(crate) fn lull(w: &mut World, id: ActorId) {
    let content = w.content.clone();
    let asleep = content.sleep_status().expect("asleep");
    let mut edit = w.edit_actor(id).expect("actor");
    (edit.effects).add(asleep, content.status(asleep), 1, None);
}

/// The degrees of status `status` on actor `id`, if they suffer it.
pub(crate) fn severity(w: &World, id: ActorId, status: &str) -> Option<u16> {
    let status = self::status(w, status);
    w.state.actors[&id].effects.get(status).map(|e| e.severity)
}

/// A kept beast's data: Snel, of grade 1.
pub(crate) fn snel() -> CompanionData {
    CompanionData {
        name: "Snel".into(),
        lift: 0,
        scent: None,
        quarry: None,
    }
}

/// Ally `id` is the player's by `source` from now on.
pub(crate) fn keep(w: &mut World, id: ActorId, source: AllySource) {
    w.edit_actor(id)
        .expect("the actor")
        .ally()
        .expect("an ally")
        .source = source;
}

/// Ally `id` in the retinue: on no cell of the level.
pub(crate) fn in_retinue(w: &mut World, id: ActorId) {
    w.edit_actor(id)
        .expect("the actor")
        .ally()
        .expect("an ally")
        .retinue = true;
}

/// A kitted run of `spec` in a small lit room, whoever it brings beside it.
pub(crate) fn in_a_room(spec: &str) -> World {
    let room =
        scene("###########\n#.........#\n#....@....#\n#.........#\n#.........#\n###########");
    room.character(spec).kit().seed(7).world()
}

/// The hit points actor `id` is short of their most.
pub(crate) fn hp_lost(w: &World, id: ActorId) -> i32 {
    let actor = &w.state.actors[&id];
    actor.max_hp() - actor.hp
}

/// How well fed the player is.
pub(crate) fn nutrition(w: &World) -> i32 {
    let fed = w.state.player().rare().satiation;
    fed.expect("the player hungers").nutrition
}

pub(crate) fn set_nutrition(w: &mut World, nutrition: i32) {
    w.edit_player().rare().satiation = Some(crate::hunger::Satiation::new(nutrition));
}

/// Who knows of whom as a creature is put before the player ([`spawn_at`];
/// `world/combat/notice.rs`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Noticed {
    /// The player has noticed it, and it has not noticed them.
    ByPlayer,
    /// It and everyone else on the level have noticed the player, and the player them.
    Each,
}

/// A creature of type `creature` at `at` of the player's level, walking `route`, made as a level
/// makes its own (`make_creature`), carrying nothing; its id.
pub(crate) fn creature_at(w: &mut World, creature: &str, at: Pos, route: Vec<Dir>) -> ActorId {
    let spawn = CreatureSpawn {
        creature: w.content.creature_id(creature).expect(creature),
        faction: None,
        alignment: None,
        npc: None,
        pos: at,
        route,
        carry: Vec::new(),
        equipment: Default::default(),
        rolls_gear: false,
        asleep: false,
        status: Vec::new(),
    };
    let (content, level) = (w.content.clone(), w.state.current_level.clone());
    levels::travel::make_creature(&mut w.state, &content, &level, &spawn)
}

/// A rat at `at` ([`creature_at`]).
pub(crate) fn rat_at(w: &mut World, at: Pos) -> ActorId {
    creature_at(w, "rat", at, Vec::new())
}

/// [`creature_at`], neither greater nor lesser, with `hp` hit points. The player sees it at once.
pub(crate) fn spawn_at(
    w: &mut World,
    creature: &str,
    at: Pos,
    hp: i32,
    notice: Noticed,
) -> ActorId {
    let id = creature_at(w, creature, at, Vec::new());
    let mut edit = w.edit_actor(id).expect("made");
    (edit.grade, edit.hp_base) = (0, hp);
    drop(edit);
    w.state.actors.get_mut(&id).expect("made").hp = hp;
    match notice {
        Noticed::ByPlayer => known(w, id),
        Noticed::Each => noticed(w),
    }
    *w.perception = w.computed_perception();
    id
}

/// [`spawn_at`] the cell `dir` of the player.
pub(crate) fn beside(w: &mut World, creature: &str, dir: Dir, hp: i32, notice: Noticed) -> ActorId {
    spawn_at(w, creature, w.player_pos().step(dir), hp, notice)
}

/// The player born under `sign` (none: under no sign): the sign's gifts in place of the old
/// sign's, the scores and kit as they were rolled, and looked around with them.
pub(crate) fn born_under(w: &mut World, sign: Option<crate::content::Sign>) {
    w.state.character.as_mut().expect("a character").sign = sign;
    w.regrant();
    w.perceive(&mut Vec::new());
}

/// The player born in the year of the `element` `animal` on `day` of the month, on which alone
/// a lucky day depends (the 2nd is no sign's): [`born_under`] it, every score 14, whole.
pub(crate) fn born_on(w: &mut World, (element, animal): (&str, &str), day: u32) {
    w.state.character.as_mut().expect("a character").born.day = day;
    let sign = crate::content::Sign {
        animal: animal.into(),
        element: element.into(),
    };
    born_under(w, Some(sign));
    w.edit_player().stats = Stats::new(PerStat::splat(14), PerStat::splat(40));
    let most = w.state.player().max_hp();
    w.player_mut().hp = most;
}

/// Actor `on` takes the sheep's status, as the spell lays it.
pub(crate) fn sheep(w: &mut World, on: ActorId) {
    let sheeped = status(w, "sheeped");
    w.afflict(on, sheeped, 1, None, &mut Vec::new());
}

/// What actor `id`'s plain attack of `kind` is made of, with what it wields.
pub(in crate::world) fn made(w: &World, id: ActorId, kind: AttackKind) -> Made {
    Made {
        kind,
        skills: w.skills_of(id, kind, None),
        ..Made::melee(&w.state.actors[&id], None, w.content())
    }
}

impl World {
    /// Actor `attacker`'s attack of `kind` wounded actor `target` and left it alive: the powers of
    /// both act.
    pub(crate) fn wound(
        &mut self,
        attacker: ActorId,
        target: ActorId,
        kind: AttackKind,
        events: &mut Vec<Event>,
    ) {
        let made = made(self, attacker, kind);
        for (owner, other, moment) in [
            (target, attacker, Moments::WOUND_TAKEN),
            (attacker, target, Moments::WOUND_DEALT),
        ] {
            let on = Situation {
                owner,
                moment,
                other,
                made,
                power: None,
                blow: None,
            };
            self.trigger(on, events);
        }
    }

    /// Actor `attacker`'s plain attack of `kind` on actor `target` with `profile`, with its noise.
    pub(crate) fn attack_with(
        &mut self,
        attacker: ActorId,
        target: ActorId,
        kind: AttackKind,
        profile: Profile,
        events: &mut Vec<Event>,
    ) -> Option<Blow> {
        let made = made(self, attacker, kind);
        self.resolve(attacker, target, made, profile, true, events)
    }
}

/// The built-in content with nobody hungering and nobody met on the way: journeys take days.
pub(crate) static QUIET: LazyLock<Arc<Content>> =
    LazyLock::new(|| scene("").without_hunger().without_encounters().content());

/// A run of `scenario` on [`QUIET`].
pub(crate) fn quiet(scenario: &str) -> World {
    World::new(QUIET.clone(), scenario, None).expect("a run")
}

/// Whether a line that begins with `start` was said.
pub(crate) fn heard(w: &World, start: &str) -> bool {
    texts(w).iter().any(|m| m.starts_with(start))
}

pub(crate) fn stage(w: &World, quest: &str) -> Option<Stage> {
    w.state.quests.record(quest).map(|r| r.stage)
}

/// What [`person`] `npc` can be asked about, by id, in the order listed.
pub(crate) fn topics(w: &World, npc: &str) -> Vec<String> {
    let topics = w.topics(person(w, npc)).into_iter();
    topics.map(|t| t.id).collect()
}

/// The player goes up to `npc` ([`beside_person`]) and asks about `topic`.
pub(crate) fn ask(w: &mut World, npc: &str, topic: &str) {
    let to = beside_person(w, npc);
    run(w, &format!("ask:{to}:{topic}"));
}

/// How many of object `id` lie on cell `p` of the player's level.
pub(crate) fn lying(w: &World, p: Pos, id: &str) -> u32 {
    let id = object(w, id);
    let pile = w.state.current().objects_at(p).iter();
    pile.filter(|s| s.object == id).map(|s| s.count).sum()
}

/// How much gold actor `id` carries.
pub(crate) fn gold(world: &World, id: ActorId) -> u32 {
    let currency = world.content().shops().currency;
    count_of(&world.state.actors[&id].inventory, currency)
}

/// Actor `id`'s purse set to `amount` gold.
pub(crate) fn set_gold(world: &mut World, id: ActorId, amount: u32) {
    let content = world.content.clone();
    let currency = content.shops().currency;
    let mut edit = world.edit_actor(id).expect("an actor");
    (edit.inventory).edit_stacks(&content, |v| v.retain(|s| s.object != currency));
    if amount > 0 {
        (edit.inventory).add(Stack::new(currency, amount), &content);
    }
}
