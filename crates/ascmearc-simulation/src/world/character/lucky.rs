//! The lucky days' gifts that are more than one read at a hook (the
//! `stars` tree's talents a `[[lucky]]` grants): the Firebird's Reborn whole, read as the Phoenix
//! rises (`stars.rs`), and the Deep One's Drowning grip, the hold a melee hit puts on a creature
//! ([`crate::talent::OffenceMods::grip`]). The Iron Scourge's and the Gate Warden's gifts are
//! free blows and sums read where those rules live. Nothing here draws at random.

use crate::action::{AttackKind, Event};
use crate::combat::Blow;
use crate::lang::Msg;
use crate::msg;
use crate::status::Effect;
use crate::world::{ActorId, World};

impl World {
    /// The player rising from the ashes is reborn whole, if their talents say so: every status
    /// effect and disease burned away (nothing `follows` them) and every hit point back. Returns
    /// whether they were; else the rising leaves them Ashen as it does.
    pub(super) fn reborn_whole(&mut self, events: &mut Vec<Event>) -> bool {
        let content = self.content.clone();
        let player = self.state.player;
        if !self
            .state
            .player()
            .talent_mods(&content)
            .vigour
            .reborn_whole
        {
            return false;
        }
        let diseases: Vec<_> = (self.state.player().rare().diseases.iter())
            .map(|i| i.disease)
            .collect();
        for disease in diseases {
            self.end_disease(player, disease, events);
        }
        let me = self.player_mut();
        let gone: Vec<Effect> = me.effects.iter().copied().collect();
        // Not `ended`: risen whole, so no status `follows` what is gone.
        for e in &gone {
            me.edit(&content).effects.remove(e.status);
        }
        events.extend(gone.iter().map(|e| Event::Status {
            actor: player,
            status: e.status,
            began: false,
        }));
        // A form burned away gives back their own body (`world/health/form.rs`).
        self.reshape(player, None);
        // A rage burned away takes its resource and a Tally's debt with it.
        self.end_resources_of(player, &gone, events);
        self.debt_forgiven(player);
        let me = self.player_mut();
        me.hp = me.max_hp();
        self.settle_stance(player);
        true
    }

    /// `attacker`'s attack of `kind` at `target` has come to `blow`: with
    /// Drowning grip, a melee blow lets go of every creature it held but `target`, a hit that
    /// leaves `target` alive holds it, and a miss lets go of it too.
    pub(in crate::world) fn grip(
        &mut self,
        attacker: ActorId,
        target: ActorId,
        kind: AttackKind,
        blow: &Blow,
        events: &mut Vec<Event>,
    ) {
        if kind != AttackKind::Melee || attacker == target || self.state.death.is_some() {
            return;
        }
        let Some(status) = self.grip_of(attacker) else {
            return;
        };
        let hit = blow.strike.is_hit();
        let keep = (hit && self.state.actors.contains_key(&target)).then_some(target);
        self.let_go(attacker, keep);
        let Some(target) = keep else {
            return;
        };
        let held = self.state.actors[&target].effects.has(status);
        self.afflict(target, status, 1, Some(attacker), events);
        let at = self.state.actors[&target].pos;
        if !held && attacker == self.state.player && self.perception.sees_actors_at(at) {
            let who = self.called_phrase(&self.state.actors[&target]);
            // Said after the blow's own report ("You hit the kobold.").
            (self.action.news).push(Msg::new(msg::character::CAUGHT_IN_GRIP).role("who", who));
        }
    }

    /// `holder` lets go of every creature it holds but `keep` (it struck another, missed, or
    /// moved): their grip status ends, silently. Nothing for an actor without Drowning grip.
    pub(in crate::world) fn let_go(&mut self, holder: ActorId, keep: Option<ActorId>) {
        let Some(status) = self.grip_of(holder) else {
            return;
        };
        // The whole map: whoever it holds, by its id (§6.1).
        for actor in self.state.actors.values_mut() {
            let held = actor
                .effects
                .get(status)
                .is_some_and(|e| e.by == Some(holder));
            if held && Some(actor.id) != keep {
                // Not `ended`: it is silent.
                actor.edit(&self.content).effects.remove(status);
            }
        }
    }

    /// The status actor `id`'s melee hits hold with, if it has Drowning grip.
    fn grip_of(&self, id: ActorId) -> Option<crate::content::StatusId> {
        (self.state.actors.get(&id))
            .filter(|a| !a.rare().talents.is_empty())
            .and_then(|a| a.talent_mods(&self.content).offence.grip)
    }
}
