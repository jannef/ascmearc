//! Status effects as buffs, hexes, and cooldowns: what a status
//! does besides ticking and healing, while it lasts and as it ends. What each does is data
//! (`data/status/`, [`crate::content::StatusDef`]: `penalty`, `combat`, `cost`, `blocks`,
//! `follows`); the one way to give a status is still [`World::afflict`] (an ability that buffs
//! the player is `afflict(player, status, 1, player)`).
//!
//! - **Stats**: a `penalty` may raise scores as well as lower them (Raging: Strength +2); every
//!   rule reads them through [`crate::world::Actor::effective_stats`].
//! - **Fighting**: a status's `combat` to-hit and damage join every attack profile with the
//!   combat stance's ([`crate::world::Actor::stanced`]); its Dodge and Parry join the actor's Defence
//!   ([`crate::world::Actor::defence`]). Creatures too: a hex is a status on a creature.
//! - **Slowness**: its `cost` multiplies the price of every action the actor takes, after its
//!   burden and hunger (`World::burdened`, the one place every price passes).
//! - **Blocks**: the player cannot take an action of a kind a status of theirs `blocks` (a raging
//!   berserker cannot read): the rules refuse it, taking no time ([`World::why_blocked`]), and
//!   the abilities menu greys out an ability that costs one
//!   ([`crate::ability::Unavailable::While`]). Creatures' plans consult it for steps only: one a
//!   status of its blocks `step` (Held) neither steps nor opens a door, and fights back
//!   (`lucky.rs`).
//! - **Follows**: as a status ends, worn off or cured, the status it `follows` begins at one
//!   degree, caused by whoever caused the one that ended (Raging, then Exhausted); hit points
//!   above a maximum the ended status raised fall back to it ([`World::ended`]).
//! - **Cooldowns** are statuses with `eases` and no tick: while one lasts, the ability it limits
//!   cannot be used ([`crate::ability::Unavailable::While`]), a visible limit that only time
//!   lifts.

use crate::action::{Action, Event};
use crate::content::{ActionKind, StatusId, TalentActive};
use crate::geom::{Dir, Pos};
use crate::lang::Msg;
use crate::msg;
use crate::status::Effect;
use crate::world::ActorId;
use crate::world::World;

impl World {
    /// Why the player's `action` is refused: their body or one of their statuses blocks actions
    /// of its kind ("You cannot read while raging."), or it is magic and they are a hole in the
    /// world (`world/magic/hole.rs`); `None` lets it go ahead.
    pub(in crate::world) fn why_blocked(&self, action: &Action) -> Option<Msg> {
        let kind = self.kind_of(action)?;
        if let Some(why) = self.why_not_in_body(kind) {
            return Some(why);
        }
        let me = self.state.player();
        if me.hole_refuses(&self.content, kind) {
            return Some(msg::magic::NO_MAGIC_IN_YOU.into());
        }
        let status = me.effects.blocking(&self.content, kind)?;
        Some(
            Msg::new(msg::health::CANNOT_WHILE)
                .role("doing", kind.doing())
                .role("status", self.content.status_phrase(status)),
        )
    }

    /// The kind of action the player's `action` is, as a status's `blocks` names it; `None` for
    /// what is no action in the world (settings, trading, the dev actions).
    pub(super) fn kind_of(&self, action: &Action) -> Option<ActionKind> {
        Some(match action {
            Action::Move(dir) | Action::Run(dir) => self.move_kind(*dir),
            Action::RunToStairs(_) | Action::RunTo(_) | Action::Explore => ActionKind::Step,
            // Fading from sight is a casting, as the duergar monsters' is (Silenced stops it).
            Action::UseTalent(TalentActive::Fade) => ActionKind::Cast,
            Action::UseTalent(TalentActive::Vigour) => ActionKind::HoldBack,
            Action::Rest | Action::UseTalent(_) | Action::Resume => ActionKind::Wait,
            Action::Open(dir) => {
                let to = self.player_pos().step(*dir);
                self.shut_at(to).unwrap_or(ActionKind::OpenDoor)
            }
            Action::Close(_) => ActionKind::CloseDoor,
            Action::Kick(_) => ActionKind::Kick,
            Action::PickLock(_) => ActionKind::PickLock,
            Action::Ascend | Action::Descend | Action::Depart => ActionKind::Stairs,
            Action::UseTool => ActionKind::Light,
            Action::PickUp(_) => ActionKind::PickUp,
            Action::Drop(_) | Action::Deal(_) => ActionKind::Drop,
            Action::Equip { slot, .. } | Action::Remove(slot) => {
                self.content.slot(self.content.slot_id(slot)?).action
            }
            Action::Fire(_) => ActionKind::Shoot,
            Action::Throw { .. } => ActionKind::Throw,
            Action::Chat(_) | Action::Ask { .. } => ActionKind::Chat,
            Action::Steal(_) => ActionKind::Steal,
            Action::Tame(_) => ActionKind::Tame,
            Action::Sing(_) => ActionKind::Song,
            Action::Intimidate(_) => ActionKind::Intimidate,
            Action::Mark(_) => ActionKind::Wait,
            Action::ThrowVoice(_) => ActionKind::ThrowVoice,
            Action::Eat(meal) => self.eat_kind(*meal),
            Action::Read { item, .. } => self.read_kind(*item),
            Action::Scribe { .. } => ActionKind::Scribe,
            Action::Dig(_) => ActionKind::Dig,
            Action::Wait | Action::Search(_) => ActionKind::Search,
            Action::Pray => ActionKind::Pray,
            Action::Drink => ActionKind::Drink,
            Action::Forage => ActionKind::Forage,
            Action::Gather(_) => ActionKind::Gather,
            Action::Decipher { .. } => ActionKind::Decipher,
            Action::Temper { .. } => ActionKind::Temper,
            Action::Whittle { .. } => ActionKind::Whittle,
            Action::Salvage { .. } => ActionKind::Salvage,
            Action::MerchantsEye(_) => ActionKind::Read,
            Action::Rig { .. } | Action::BareRig | Action::MakeDo(_) | Action::FieldForge(_) => {
                ActionKind::Craft
            }
            Action::Give { .. } => ActionKind::Wear,
            Action::Disarm(_) => ActionKind::Disarm,
            Action::Listen(_) => ActionKind::Wait,
            Action::Wedge(_) => ActionKind::Wait,
            Action::Heal { .. } => ActionKind::Heal,
            Action::Use(active, _) | Action::UseAt(active, _) => active.cost(),
            Action::Gift(active, _) => active.cost(),
            // A `use:ID` of a weapon active (no spell's id) is the action its energy names.
            Action::Cast(id, _) | Action::Act(id, _)
                if self.content.spell_id(id).is_none()
                    && self.content.weapon_ability_id(id).is_some() =>
            {
                let id = self.content.weapon_ability_id(id)?;
                self.content.weapon_ability(id).active?.action
            }
            Action::Act(..) => return None,
            Action::Craft { .. } => ActionKind::Craft,
            Action::Cast(..) | Action::CastOn(..) => ActionKind::Cast,
            Action::Order(_)
            | Action::Ally { .. }
            | Action::Summon { .. }
            | Action::SetStance(_)
            | Action::SetVision(_)
            | Action::SkipTime(_)
            | Action::SetWeather(_)
            | Action::Spawn
            | Action::Meet { .. }
            | Action::Encounter(_)
            | Action::Parting(_)
            | Action::Keep(_)
            | Action::Effect { .. }
            | Action::Identify(_)
            | Action::Wish { .. }
            | Action::Afflict(_)
            | Action::Drain(_)
            | Action::Resource(_)
            | Action::Infect(_)
            | Action::Reveal(_)
            | Action::Lure(_)
            | Action::QuestDone(_)
            | Action::QuestGiven(_)
            | Action::Travel(_)
            | Action::Goto(_)
            | Action::Blood(_)
            | Action::Profane(_)
            | Action::Rescind(_)
            | Action::QuestRoll { .. }
            | Action::Talent { .. }
            | Action::Advance(_)
            | Action::LevelUpAuto
            | Action::GrantXp(_)
            | Action::SetPiety(_)
            | Action::Profess(_)
            | Action::SetWeaponValue { .. }
            | Action::Freeze { .. }
            | Action::Thaw { .. }
            | Action::Web { .. }
            | Action::Zone { .. } => return None,
        })
    }

    /// What opening what is shut at `to` would be for the player, if anything is: a chest (or a
    /// mimic they take for one) or a door.
    fn shut_at(&self, to: Pos) -> Option<ActionKind> {
        let def = self.content.terrain(*self.state.current().terrain.get(to)?);
        let mimic = (self.mimic_at(to)).is_some_and(|m| !self.perception.shows(m));
        if def.is_shut_chest() || mimic {
            return Some(ActionKind::OpenChest);
        }
        def.is_closed_door().then_some(ActionKind::OpenDoor)
    }

    /// What a step in `dir` would be for the player, in [`World::player_moves`]'s order: an attack
    /// on a hostile creature seen inside what is solid there, opening a closed door or a shut
    /// chest, an attack on any other hostile creature, or a step.
    fn move_kind(&self, dir: Dir) -> ActionKind {
        let level = self.state.current();
        let to = self.player_pos().step(dir);
        let foe = (self.state.actor_at(level.id(), to))
            .is_some_and(|other| self.may_strike(self.state.player, other.id));
        let solid = (level.terrain.get(to)).is_some_and(|t| !self.content.terrain(*t).walkable);
        let inside = foe && solid && self.perception.sees_actors_at(to);
        match self.shut_at(to).filter(|_| !inside) {
            Some(opening) => opening,
            None if foe => ActionKind::Melee,
            None => ActionKind::Step,
        }
    }

    /// Every status of `statuses` that actor `id` suffers ends early, all at once, in their order
    /// ([`World::ended`]). Returns what ended, as it last was.
    pub(in crate::world) fn end_statuses(
        &mut self,
        id: ActorId,
        statuses: &[StatusId],
        events: &mut Vec<Event>,
    ) -> Vec<Effect> {
        let Some(actor) = self.state.actors.get_mut(&id) else {
            return Vec::new();
        };
        let ended: Vec<Effect> = (statuses.iter())
            .filter_map(|&s| actor.effects.get(s).copied())
            .collect();
        for e in &ended {
            actor.edit(&self.content).effects.remove(e.status);
        }
        self.ended(id, &ended, events);
        ended
    }

    /// Statuses have just ended on actor `id`, worn off or cured (`ended`, their effects as they
    /// last were): the player is told, each status that one `follows` begins at one degree,
    /// caused by whoever caused the one that ended, and hit points above a maximum an ended
    /// status raised fall back within it.
    pub(in crate::world) fn ended(
        &mut self,
        id: ActorId,
        ended: &[Effect],
        events: &mut Vec<Event>,
    ) {
        if ended.is_empty() {
            return;
        }
        if id == self.state.player {
            events.extend(ended.iter().map(|e| Event::Status {
                actor: id,
                status: e.status,
                began: false,
            }));
        }
        for e in ended {
            if let Some(next) = self.content.status(e.status).follows.map(|r| r.id()) {
                self.afflict(id, next, 1, e.by, events);
            }
        }
        if ended
            .iter()
            .any(|e| self.content.status(e.status).form.is_some())
        {
            self.reshape(id, None);
        }
        self.end_resources_of(id, ended, events);
        // The rage's end forgives a Tally's debt (`tally.rs`).
        self.debt_forgiven(id);
        self.unveiled(id, ended);
        self.keep_hp_within_max(id);
        // Rage's end leaves the frenzy for the aggressive stance (`frenzy.rs`).
        self.settle_stance(id);
    }
}
