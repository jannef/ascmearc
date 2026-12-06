//! Field forge (the craftsperson design §7.7):
//! Metalcraft's active (#3126: anyone trained in `data/rules/mend.toml`'s `skill` has it),
//! [`ClassActive::FieldForge`], aimed in a direction (`use:field_forge:E`).
//!
//! - **Takes**: one ingot of any metal carried (a [`crate::piece`] of a material of the `metal`
//!   group, the first such stack in the pack that is not unpaid goods), spent at the end; a
//!   quest's object refused ("You keep an iron ingot for a quest.", `untakeable.rs`).
//! - **The cell**: the one the way named, beside the player: open ground ([`open_ground`]:
//!   walkable floor that is no door, chest, stairs, grave, water, ice, glowing fungus, or shop
//!   floor), with nobody on it, no trap the player knows of, and nothing lying there; a cell of
//!   a level, never the overworld; and no cell whose blocking would cut the level's ways apart
//!   ([`cuts_the_way`]: a 1-wide corridor, a doorway, the one way to the stairs), since the anvil
//!   stands in the way for good (#2671). Refused with the reason, taking no time.
//! - **The work**: `mend.toml`'s `[field_forge]` `seconds` (an hour) in turns of the `craft` action
//!   ([`World::work`], the rest's machinery; the last turn cut short to end on time); a
//!   creature coming into view, a message, or a blow stops it, and nothing is made (the time is
//!   spent, the ingot kept).
//! - **Done**: no check (an hour's labour, not a craft). The cell and the ingot are asked again;
//!   the ingot is spent and the cell becomes the `makeshift_anvil` terrain, for good (a terrain of
//!   the level, saved with it): "You set the block on a heap of stones: a makeshift anvil." It
//!   works as the anvil ([`crate::content::Content::works_as`]), so every recipe at the anvil,
//!   Temper, and the walk-in are made there. A pick clears it to floor, and nothing is mined
//!   out of it (`world/crafting/mine.rs`).
//!
//! No draws at all.

use super::work::{Job, Task};
use crate::action::Event;
use crate::content::{Content, LevelKind, TerrainId};
use crate::geom::{Dir, Pos};
use crate::lang::MessageId;
use crate::msg;
use crate::object::Stack;
use crate::stats::Stat;
use crate::world::people::shop::unpaid_parts;
use crate::world::{LevelState, Spent, World};

/// A field forge under way: the cell it is set on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Forging {
    at: Pos,
}

impl Job for Forging {
    fn leave(&self) -> crate::lang::Msg {
        msg::crafting::LEAVE_ANVIL_UNFINISHED.into()
    }

    /// No check, but an hour at the block of metal: Strength's.
    fn stat(&self, _: &World) -> Option<Stat> {
        Some(Stat::Strength)
    }

    fn done(&self, w: &mut World, _: &mut Vec<Event>) {
        w.forged(self.at);
    }
}

/// Whether `p` on `level`, of terrain `terrain`, is open ground an anvil may be set on (module
/// docs): walkable, and no door, chest, stairs, grave, water or ice, glowing fungus, or shop
/// floor. Who or what stands there is asked apart.
pub(crate) fn open_ground(
    content: &Content,
    level: &LevelState,
    terrain: TerrainId,
    p: Pos,
) -> bool {
    let def = content.terrain(terrain);
    let fungus = content.herbs().is_some_and(|h| h.terrain == terrain);
    def.walkable
        && !def.is_door()
        && def.chest.is_none()
        && def.stairs.is_none()
        && !def.grave
        && def.freeze.is_none()
        && def.ice.is_none()
        && !def.swim
        && !fungus
        && level.stairs_at(p).is_none()
        && !level.shops().iter().any(|s| s.contains(p))
}

/// Whether an anvil at `at` on `level` would cut the level's ways apart (#2671): a cell beside
/// it that one may walk on or open (a door, closed or locked as well) can no longer be reached
/// from `from`, the player's cell, round it. Ways are the eight steps over the level's terrain as
/// it is (ground truth: the anvil must never wall anyone in, nor the stairs off). If every such
/// neighbour is still reached, so is everything that was reached through `at`.
pub(crate) fn cuts_the_way(content: &Content, level: &LevelState, from: Pos, at: Pos) -> bool {
    // Within focus (`world/turn/focus.rs`): the whole of a dense level.
    let focus = level.focus();
    let open = |q: Pos| {
        q != at && focus.contains(q) && (level.is_walkable(content, q) || level.is_door(content, q))
    };
    let mut ways: Vec<Pos> = (Dir::ALL.iter())
        .map(|&d| at.step(d))
        .filter(|&q| open(q))
        .collect();
    if !focus.contains(from) {
        return true;
    }
    let mut seen = level.marks(focus);
    seen[from] = true;
    let mut queue = std::collections::VecDeque::from([from]);
    while let Some(p) = queue.pop_front() {
        ways.retain(|&q| q != p);
        if ways.is_empty() {
            return false;
        }
        for d in Dir::ALL {
            let q = p.step(d);
            if open(q) && !seen[q] {
                seen[q] = true;
                queue.push_back(q);
            }
        }
    }
    true
}

/// Whether `stack` is an ingot: a piece of a material of the `metal` group.
fn is_ingot(content: &Content, stack: &Stack) -> bool {
    content.object(stack.object).id == crate::piece::ID
        && (stack.parts(content).first())
            .is_some_and(|p| content.material(p.material).group.as_deref() == Some("metal"))
}

impl World {
    /// The first stack of ingots the player carries and may use (not all of it unpaid goods).
    fn ingot(&self) -> Option<usize> {
        let inventory = &self.state.player().inventory;
        let unpaid = match self.shop_here() {
            Some(i) => unpaid_parts(inventory, &self.state.current().shops[i].unpaid),
            None => Vec::new(),
        };
        (inventory.iter().enumerate()).position(|(i, s)| {
            is_ingot(&self.content, s) && unpaid.get(i).copied().unwrap_or(0) < s.count
        })
    }

    /// Why the cell at `at` will not take an anvil, as the player is told; `None` when it will.
    fn forge_ground(&self, at: Pos) -> Option<MessageId> {
        let level = self.state.current();
        let open = (level.terrain_at(at)).is_some_and(|t| open_ground(&self.content, level, t, at));
        if !open {
            return Some(msg::crafting::NO_OPEN_GROUND);
        }
        if self.state.actor_at(&self.state.current_level, at).is_some() {
            return Some(msg::crafting::SOMETHING_IN_THE_WAY);
        }
        if level.trap_at(at).is_some_and(|t| t.known) {
            return Some(msg::crafting::TRAP_THERE);
        }
        if !level.objects_at(at).is_empty() {
            return Some(msg::crafting::CLEAR_THE_GROUND);
        }
        if cuts_the_way(&self.content, level, self.player_pos(), at) {
            return Some(msg::crafting::ANVIL_WOULD_BLOCK_THE_WAY);
        }
        None
    }

    /// The player begins to set an ingot on a heap of stones the way `dir`; refused, taking no
    /// time, without the ability, on the overworld, without an ingot, with a quest's object as the
    /// ingot, or where the ground will not take it (module docs).
    pub(in crate::world) fn start_field_forge(&mut self, dir: Dir) -> Spent {
        let Some(seconds) = self.content.mend().map(|m| m.forge_seconds) else {
            return Spent::Nothing;
        };
        if self.state.current().kind() == LevelKind::Overworld {
            self.say(msg::crafting::CANNOT_FORGE_OUT_HERE);
            return Spent::Nothing;
        }
        let Some(item) = self.ingot() else {
            self.say(msg::crafting::NO_INGOT);
            return Spent::Nothing;
        };
        // A quest's object is never used up (`untakeable.rs`): "You keep … for a quest."
        if self.keeps_for_quest(item) {
            return Spent::Nothing;
        }
        let at = self.player_pos().step(dir);
        if let Some(why) = self.forge_ground(at) {
            self.say(why);
            return Spent::Nothing;
        }
        self.say(msg::crafting::HEAP_UP_STONES);
        self.craft_work(Task::FieldForge(Forging { at }), seconds)
    }

    /// The time is up: the ingot spent and the anvil set, if both still hold.
    fn forged(&mut self, at: Pos) {
        let content = self.content.clone();
        let Some(anvil) = content.ids().makeshift_anvil else {
            return;
        };
        let Some(item) = self.ingot() else {
            self.say(msg::crafting::NO_INGOT);
            return;
        };
        if let Some(why) = self.forge_ground(at) {
            self.say(why);
            return;
        }
        let me = self.player_mut();
        me.inventory[item].count -= 1;
        if me.inventory[item].count == 0 {
            me.inventory.remove(item);
            me.equipment
                .after_removal(&crate::action::Positions::of([item]));
        }
        self.set_terrain(at, anvil);
        self.say(msg::crafting::MAKESHIFT_ANVIL);
    }
}
