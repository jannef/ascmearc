//! Lure quests ("Lure quests"; `docs/dev/creatures.md`): a unique creature
//! the player draws after them, stair by stair, to the quest's level, where the giver binds it
//! (`type = "lure"`, [`Goal::Lure`](crate::content::Goal::Lure)). The Ascmearc's one is the crystal
//! guardian of Meyn Bew, bound to Gimmwīc's gem trade by Ysella the Binder.
//!
//! - **Where it waits** ([`World::lure_places`], from `World::travel` on every arrival and
//!   `quest.rs::give` as the quest is given): while the quest is active and no creature of its
//!   type is anywhere in the run, one is made on the quest's `waits` place (or the nearest free
//!   cell, `escort_waits::spot`), awake. Killed before it is bound, it forms there anew the next
//!   time the player comes to that level (the binding's `reforms` line, said then; its
//!   `shatters` line as it dies): the quest can always be tried again.
//! - **The way home** is the stairs' own rule (`stair_followers.rs`): it is hostile, so beside the
//!   player as they take a staircase it follows them, through Gimmwīc's portal too (a staircase
//!   down by its terrain, `crystal_portal`). Left behind, it stays on its floor, hunting, until
//!   fetched. Nothing else moves it between levels.
//! - **The binding** ([`World::lure_home`], from `World::take_stairs` after the followers
//!   arrive): the creature on the quest's level with the player, unbound, and the giver there too:
//!   the binding's `words` are told, then it is bound: its faction is the binding's (at peace),
//!   its mind calm, its stance neutral, its post the binding's `post`, where `ai.rs` walks it and
//!   leaves it, and it carries the binding's `status` (no `eases`: for good; it glows, in
//!   `data/looks/spell_glow.toml`, so its bearer's glyph shows it). Then the giver says `done` and pays
//!   (`complete_saying`). The giver dead or elsewhere: no binding (it hunts the player there as
//!   anywhere).
//! - **The boon** ([`World::binding_boon`], one term of `World::craft_check`): while a bound
//!   creature stands on the player's level, the binding's `boon.bonus` adds to every crafting
//!   check of `boon.skill` (Jewelcraft's recipes, Cut and Set, and salvage's gems in Gimmwīc).
//!   Killed, it is gone, and so is the boon; the quest stays done.
//!
//! Nothing here draws from any stream; what is saved is the actor itself (its status, faction,
//! and post) and the quest's record.

use super::escort_waits::spot;
use crate::content::{CombatStance, CreatureSpawn, data_line};
use crate::equipment::Equipment;
use crate::geom::Pos;
use crate::lang::{Arg, Msg, Phrase};
use crate::msg;
use crate::skills::SkillId;
use crate::world::levels::surface::level_at;
use crate::world::levels::travel::make_creature;
use crate::world::{Actor, ActorId, Event, Spent, World};

impl World {
    /// The player is in place `place`, or is given a quest whose creature waits there: each active
    /// lure quest whose creature waits there and is nowhere in the run gets it made on its cell,
    /// once the place is made (the module docs).
    pub(in crate::world) fn lure_places(&mut self, place: &str) {
        let content = self.content.clone();
        let Some((on, _)) = level_at(&self.state, &content, place) else {
            return;
        };
        let campaign = self.state.campaign.clone();
        for (_, def) in content.view(&campaign).quests() {
            let Some((creature, _, waits, binding)) = def.lure() else {
                continue;
            };
            if waits.level != place || !self.state.quests.is_active(def) {
                continue;
            }
            // The whole map: the lured creature once a run, wherever it is (§6.1), by its unique
            // type: it carries no npc id, which would keep it off the stairs it must follow the
            // player up (`stair_followers.rs`), so `Actors::named` cannot find it. Once
            // an arrival, never a turn.
            if (self.state.actors.values()).any(|a| a.true_type() == creature) {
                continue;
            }
            let Some(pos) = spot(&self.state, &content, waits) else {
                continue;
            };
            make_creature(
                &mut self.state,
                &content,
                &on,
                &waiting_spawn(creature, pos),
            );
            // Killed before, it has formed anew (`quests.slain` keeps every unique's death).
            let slain = &content.creature(creature).id;
            if self.place_at(self.player_pos()) == place
                && self.state.quests.slain_set().contains(slain)
                && binding.reforms.is_some()
            {
                self.say(data_line::said(data_line::quest(
                    &def.id,
                    "binding.reforms",
                )));
            }
        }
    }

    /// The player has arrived by the stairs, the followers beside them: on a lure quest's level,
    /// its creature there unbound and its giver there too, the giver binds it and the quest is
    /// done (the module docs).
    pub(in crate::world) fn lure_home(&mut self, events: &mut Vec<Event>) {
        let content = self.content.clone();
        let here = self.place_at(self.player_pos()).to_owned();
        let campaign = self.state.campaign.clone();
        for (i, def) in content.view(&campaign).quests() {
            let Some((creature, level, _, binding)) = def.lure() else {
                continue;
            };
            if level != here || !self.state.quests.is_active(def) {
                continue;
            }
            let near = self.state.in_focus(&self.state.current_level);
            let on_level = |a: &&Actor| !a.in_retinue();
            let lured = (self.state.actors.of(&near))
                .filter(on_level)
                .find(|a| a.true_type() == creature && !a.effects.has(binding.status))
                .map(|a| a.id);
            let giver = (self.state.actors.of(&near))
                .filter(on_level)
                .find(|a| self.dialogue_of(a) == Some(def.giver))
                .map(|a| a.id);
            let lies = level_at(&self.state, &content, level);
            let (Some(lured), Some(giver), Some((_, lies))) = (lured, giver, lies) else {
                continue;
            };
            for n in 0..binding.words.len() {
                let key = data_line::quest(&def.id, &format!("binding.words.{n}"));
                self.say(data_line::said(key));
            }
            self.bind(lured, lies.cell(binding.post), binding, events);
            self.complete_saying(giver, i, None);
        }
    }

    /// Creature `id` is bound by `binding`: at peace, calm, its post on cell `post`, and the
    /// binding's status on it for good.
    fn bind(
        &mut self,
        id: ActorId,
        post: Pos,
        binding: &crate::content::Binding,
        events: &mut Vec<Event>,
    ) {
        if let Some(actor) = self.state.actors.get_mut(&id) {
            actor.rare_mut().faction_override = Some(binding.faction);
            actor.stance = CombatStance::Neutral;
            actor.patrol = None;
            actor.mind = Default::default();
            actor.mind.post = Some(post);
        }
        self.afflict_one(id, binding.status, 1, None, events);
    }

    /// The dev action `lure:ID` ([`crate::action::Action::Lure`]): active lure quest `id`'s
    /// creature comes beside the player, aware of them, made if it is nowhere. Takes no time.
    pub(in crate::world) fn lure_dev(&mut self, id: &str) -> Spent {
        let content = self.content.clone();
        let def = (content.quest_id(id)).map(|q| content.quest(q));
        let Some((def, (creature, ..))) = def.and_then(|d| Some((d, d.lure()?))) else {
            return self.refuse(Msg::new(msg::people::NO_LURE_QUEST_DEV).role("id", Arg::id(id)));
        };
        if !self.state.quests.is_active(def) {
            return self
                .refuse(Msg::new(msg::people::NOT_UNDER_WAY_DEV).role("quest", def.name_arg()));
        }
        let here = self.state.current_level.clone();
        let at = self.player_pos();
        let Some(cell) = self.free_cell_within(&here, at, 1, |_| true) else {
            return self.refuse(msg::people::NO_ROOM_BESIDE_YOU);
        };
        // The whole map: the lured creature wherever it is (§6.1), by its unique type, as in
        // `lure_places` (a dev action).
        let found = (self.state.actors.values())
            .find(|a| a.true_type() == creature)
            .map(|a| a.id);
        let lured = match found {
            Some(lured) => {
                self.cross_to(lured, &here, cell);
                lured
            }
            None => make_creature(
                &mut self.state,
                &content,
                &here,
                &waiting_spawn(creature, cell),
            ),
        };
        let turn = self.state.turn;
        if let Some(a) = self.state.actors.get_mut(&lured) {
            a.patrol = None;
            a.mind.post = None;
            a.mind.last_seen = Some(at);
            // It has noticed the player, so it follows them (`notice.rs`).
            a.noticed.insert(crate::world::ActorKey::PLAYER, turn);
        }
        let name = Phrase::id(format!("creature:{}", content.creature(creature).id));
        self.say(Msg::new(msg::people::LURE_DEV).role("who", name));
        Spent::NoTime
    }

    /// `actor` died: a lure quest's creature, unbound while the quest is active, has its
    /// `shatters` line told (it forms anew: the module docs). The lines to say.
    pub(in crate::world) fn lured_dies(&self, actor: &Actor) -> Vec<Msg> {
        (self.view().quests())
            .filter_map(|(_, def)| {
                let (creature, _, _, binding) = def.lure()?;
                let unbound = actor.true_type() == creature && !actor.effects.has(binding.status);
                let shatters = data_line::quest(&def.id, "binding.shatters");
                (unbound && self.state.quests.is_active(def) && binding.shatters.is_some())
                    .then(|| data_line::said(shatters))
            })
            .collect()
    }

    /// What bound creatures in the player's place add to every crafting check of skill `skill`
    /// (the module docs; read through `World::craft_check`): each lure quest's boon of that
    /// skill whose creature stands there bound.
    pub(in crate::world) fn binding_boon(&self, skill: SkillId) -> i32 {
        let near = self.state.in_focus(&self.state.current_level);
        let here = self.place_at(self.player_pos());
        (self.view().quests())
            .filter_map(|(_, def)| {
                let (creature, _, _, binding) = def.lure()?;
                let boon = binding.boon.filter(|b| b.skill == skill)?;
                let bound = (self.state.actors.of(&near))
                    .filter(|a| self.place_at(a.pos) == here)
                    .any(|a| a.true_type() == creature && a.effects.has(binding.status));
                bound.then_some(boon.bonus)
            })
            .sum()
    }
}

/// A lure quest's creature as it is made on cell `pos`: awake, of its type's own faction, with
/// no route and no gear of its own.
fn waiting_spawn(creature: crate::content::CreatureId, pos: crate::geom::Pos) -> CreatureSpawn {
    CreatureSpawn {
        creature,
        faction: None,
        alignment: None,
        npc: None,
        pos,
        route: Vec::new(),
        carry: Vec::new(),
        equipment: Equipment::default(),
        rolls_gear: false,
        asleep: false,
        status: Vec::new(),
    }
}
