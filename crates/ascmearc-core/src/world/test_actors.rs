//! The actor pokes and readers the world's tests share (#3669), named from
//! `crate::test_support`: they live here because they reach what only `world` sees.

use super::*;
use crate::content::{ObjectId, StatusId};
use crate::object::Stack;
use crate::skills::Trained;

/// The player stands at `at` and has looked around from there.
pub(crate) fn put_player(world: &mut World, at: Pos) {
    let id = world.state.player;
    world.state.actors.get_mut(&id).expect("player").pos = at;
    world.perceive(&mut Vec::new());
}

/// Who stands at (`x`, `y`) of the current level.
pub(crate) fn actor_at(w: &World, x: i32, y: i32) -> ActorId {
    let level = &w.state.current().record.id;
    w.state.actor_at(level, Pos::new(x, y)).expect("someone").id
}

pub(crate) fn object(w: &World, id: &str) -> ObjectId {
    w.content().object_id(id).unwrap_or_else(|| panic!("{id}"))
}

pub(crate) fn status(w: &World, id: &str) -> StatusId {
    w.content().status_id(id).unwrap_or_else(|| panic!("{id}"))
}

/// The player takes talent `id`, without a level to pick it at.
pub(crate) fn take(w: &mut World, id: &str) {
    assert!(w.content().talents().id(id).is_some(), "{id}");
    w.player_takes(id, None);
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

/// Actor `id`'s skill `skill` is `value`, with no marks.
pub(crate) fn train(w: &mut World, id: ActorId, skill: &str, value: u16) {
    let skill = w.content.skill_id(skill).expect("skill");
    let mut edit = w.edit_actor(id).expect("actor");
    let skills = &mut edit.skills;
    let mut all: Vec<_> = skills.iter().filter(|(s, _)| *s != skill).collect();
    all.push((
        skill,
        Trained {
            value: u8::try_from(value).unwrap_or(u8::MAX),
            marks: 0,
        },
    ));
    *skills = all.into_iter().collect();
    drop(edit);
}

/// The player born under `sign` (none: under no sign): the sign's gifts in place of the old
/// sign's, the scores and kit as they were rolled, and looked around with them.
pub(crate) fn born_under(w: &mut World, sign: Option<crate::content::Sign>) {
    w.state.character.as_mut().expect("a character").sign = sign;
    w.regrant();
    w.perceive(&mut Vec::new());
}
