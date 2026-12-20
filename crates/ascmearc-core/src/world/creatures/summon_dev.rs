//! The dev action `summon:CREATURE[@X,Y][:N]` ([`crate::action::Action::Summon`]): creatures
//! placed on the current level at once, as the level would make them (their type's own faction,
//! so a monster is hostile; awake; with the gear their type rolls), so a replay or a test sets up
//! a fight without a scratch mod (#2274; `ally:` places friendly ones, `allies/ally.rs`). They
//! stand on cell `X,Y` if it is free, else on the free cells nearest it (nearest the player
//! without a cell). No time passes.

use crate::content::{CreatureSpawn, LevelKind};
use crate::geom::Pos;
use crate::lang::{Arg, Msg};
use crate::msg;
use crate::world::combat::fight;
use crate::world::levels::travel::make_creature;
use crate::world::{Spent, World};

/// The most creatures one `summon:` places.
pub const MAX_DEV_SUMMONS: u8 = 12;

/// How far from its cell (the player's without one) a summoned creature may stand.
const REACH: i32 = 5;

impl World {
    /// Places `count` creatures of type `creature` at `at` (beside the player without it).
    /// Takes no time; refused on the overworld, for an unknown type or the player's, for a cell
    /// off the level, and with no free cell.
    pub(in crate::world) fn summon_dev(
        &mut self,
        creature: &str,
        at: Option<Pos>,
        count: u8,
    ) -> Spent {
        if self.state.current().record.kind == LevelKind::Overworld {
            self.say(msg::creatures::NO_SUMMONING_HERE_DEV);
            return Spent::Nothing;
        }
        let Some(kind) =
            (self.content.creature_id(creature)).filter(|&c| Some(c) != self.content.ids().player)
        else {
            self.say(Msg::new(msg::allies::NO_SUCH_CREATURE).role("creature", Arg::id(creature)));
            return Spent::Nothing;
        };
        let level = self.state.current();
        let center = at.unwrap_or_else(|| self.player_pos());
        let off =
            center.x < 0 || center.y < 0 || center.x >= level.width() || center.y >= level.height();
        if off {
            self.say(msg::creatures::OFF_THE_LEVEL_DEV);
            return Spent::Nothing;
        }
        let here = self.state.current_level.clone();
        let mut made = 0;
        for _ in 0..count {
            let free_center = at.is_some()
                && self.state.current().is_walkable(&self.content, center)
                && self.state.actor_at(&here, center).is_none();
            let cell = match free_center {
                true => Some(center),
                false => self.free_cell_within(&here, center, REACH, |_| true),
            };
            let Some(cell) = cell else {
                break;
            };
            let spawn = CreatureSpawn {
                creature: kind,
                faction: None,
                alignment: None,
                npc: None,
                pos: cell,
                route: Vec::new(),
                carry: Vec::new(),
                equipment: Default::default(),
                rolls_gear: true,
                asleep: false,
                status: Vec::new(),
            };
            make_creature(&mut self.state, &self.content, &here, &spawn);
            // A rest perceives after the turn something appeared.
            self.counts.spawned += 1;
            made += 1;
        }
        if made == 0 {
            self.say(msg::creatures::NO_ROOM_DEV);
            return Spent::Nothing;
        }
        let what = fight::creature(self.content.creature(kind)).count(made);
        self.say(Msg::new(msg::creatures::SUMMONED_DEV).role("what", what));
        Spent::NoTime
    }
}
