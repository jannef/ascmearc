//! For the people's and the campaigns' tests (#2931): a creature killed by the player as their blow would kill it
//! (`World::dies`), with what the turn says of it (`World::say_news`, `World::quest_news`), without the
//! fight that a test of a quest's rules has no need of.

use crate::world::{ActorId, World};

/// Actor `id` is killed by the player; what the kill earned is said, as after their blow, and
/// the progress it made on the active quests, as at the end of their turn.
pub(in crate::world) fn slain(world: &mut World, id: ActorId) {
    let before = world.quest_progress();
    let (player, now) = (world.state.player, world.state.time);
    world.dies(id, Some(player), None, now, &mut Vec::new());
    world.say_news();
    world.quest_news(&before);
}
