//! The energy scheduler, ADOM-like: who acts when.
//!
//! Every actor has a speed (its creature type's [`crate::content::CreatureDef::speed`];
//! [`crate::content::NORMAL_SPEED`], 1000, for the player and normal creatures) and energy
//! ([`Actor::energy`]). Actors on the current level gain their speed in energy per second of game
//! time. An action costs its energy price ([`crate::content::price`]): its cost (1000 for a
//! normal action, `data/actions.toml`) times its base time in seconds (6 s, or a step's travel
//! time on the overworld), so it takes an actor `cost / 1000 × 1000 / speed × base`. An actor may
//! act while its energy is at least 0, and whatever is left over carries on, so over any span the
//! actions an actor takes stay proportional to its speed and their costs while the clock keeps
//! whole seconds: a run of actions takes their exact total time, up to the next whole second,
//! with no drift. An actor's burden ([`crate::burden`]) raises every price it
//! pays, ×1.25 Burdened and ×1.5 Strained or Overloaded, as a lower speed would: the prices
//! here ([`World::price_of`], [`World::step_price`], [`World::attack_price`],
//! [`World::reload_price`]) are the one place that happens, so it covers every action, overworld
//! journeys included; being Bloated raises
//! them the same way, after the burden, and so do slowing status effects (`cost`), after both.
//! Creatures on other levels are frozen (they gain nothing until the player is back), so coming
//! back to a level never sets off a burst of actions; the dev time skip gives nobody energy either.
//!
//! After the player acts, the other actors on the level act in time order until the player may
//! act again ([`World::run_turn`]): next is whoever reaches 0 soonest, the clock moves to that
//! moment, and ties go to the player first, then to ascending actor ids. With equal speeds and
//! costs every creature acts once per player turn, in id order, right after the player.
//!
//! Speed is hidden from the player: it is in neither the perception snapshot nor any message.

use crate::action::Event;
use crate::content::Effect as ItemEffect;
use crate::content::{
    ActionKind, BASE_TURN, Benefit, COSTS, Grip, LevelKind, Role, TerrainDef, Trait, percent_of,
    price,
};
use crate::geom::Pos;
use crate::magic::mods::faster;
use crate::skills::Effect;
use crate::time::{Duration, GameTime};
use crate::world::{Actor, ActorId, AttackSkills, World};
use std::collections::BTreeMap;

/// Whole seconds until an actor with `energy` and `speed` may act: 0 if it may act now.
fn wait(energy: i64, speed: u32) -> u64 {
    if energy >= 0 {
        0
    } else {
        energy.unsigned_abs().div_ceil(u64::from(speed.max(1)))
    }
}

/// `price` with `percent` (0 to 100) taken off, rounded up; at least 1.
fn shortened(price: i64, percent: i32) -> i64 {
    let keep = i64::from(100 - percent.clamp(0, 100));
    (price.saturating_mul(keep).saturating_add(99) / 100).max(1)
}

/// `price`, with `percent` of what it asks above `plain` spared (rounded up): `plain` at 100.
fn surcharge_spared(price: i64, plain: i64, percent: i32) -> i64 {
    let surcharge = price.saturating_sub(plain).max(0);
    let keep = i64::from(100 - percent.clamp(0, 100));
    price.min(plain + (surcharge.saturating_mul(keep).saturating_add(99) / 100))
}

/// An actor in the running turn's schedule.
pub(super) struct Scheduled {
    pub(super) id: ActorId,
    /// Its speed as the turn began: a change of speed in the turn counts from the next.
    speed: u32,
}

impl World {
    /// The energy price of action `kind` for actor `id`: what it costs it ([`World::cost_of`])
    /// over the 6-second base, slowed by its burden ([`World::burdened`]). Steps are priced by
    /// the terrain instead ([`World::step_price`]), attacks by [`World::attack_price`].
    pub(in crate::world) fn price_of(&self, id: ActorId, kind: ActionKind) -> i64 {
        let base = price(self.cost_of(id, kind), BASE_TURN);
        self.burdened(id, base)
    }

    /// The energy price of actor `id`'s cast of `spell`: the `cast` action for each of the
    /// spell's `casts`, slowed by its burden, then its value's `time` percent off (or on;
    /// `spell_value.rs`), never more than nine tenths off.
    pub(in crate::world) fn cast_price(
        &self,
        id: ActorId,
        spell: &crate::content::SpellData,
    ) -> i64 {
        let cost = self.cost_of(id, ActionKind::Cast);
        let full = self.burdened(id, price(cost, BASE_TURN)) * i64::from(spell.casts);
        let percent = self.state.actors[&id]
            .spell_mods(&self.content, spell)
            .time
            .max(-90);
        (full * i64::from(100 + percent) / 100).max(1)
    }

    /// What action `kind` costs actor `id`: its creature type's cost of it; a
    /// step is faster by the moving speed of what it wears. Attacks
    /// cost what [`World::attack_cost`] says.
    pub(super) fn cost_of(&self, id: ActorId, kind: ActionKind) -> u32 {
        let content = &self.content;
        let actor = &self.state.actors[&id];
        let cost = content.action_cost(actor.creature, kind);
        let speed = match kind {
            ActionKind::Step => actor.mods().get(ItemEffect::MoveSpeed),
            _ => 0,
        };
        if speed == 0 {
            cost
        } else {
            faster(cost, speed)
        }
    }

    /// What attack `kind` costs actor `id` made `with` the object at that position in its
    /// inventory (the weapon it wields for a blow, the shield it bashes with, the missile weapon
    /// it shoots, what it throws), or with nothing (bare hands, a kick, a creature's throw): its
    /// creature type's cost of the attack if it gives one, else what the attack is made with
    /// says ([`World::own_attack_cost`]), else the action's. So a shield bash costs a bash, never
    /// what a blow with the wielded weapon would.
    pub(in crate::world) fn attack_cost(
        &self,
        id: ActorId,
        kind: ActionKind,
        with: Option<usize>,
    ) -> u32 {
        let content = &self.content;
        let actor = &self.state.actors[&id];
        let cost = content.action_cost(actor.creature, kind);
        let stack = with.and_then(|i| actor.inventory.get(i));
        match content.creature(actor.creature).attack_cost {
            Some(_) => cost,
            None => self.own_attack_cost(actor, kind, stack).unwrap_or(cost),
        }
    }

    /// The percent off attack `kind` by actor `id` made `with` the object at that position in its
    /// inventory, drawing on `skills`: the one pool of "faster". The weapon skill's and the style's
    /// `speed` (with the talents that add to it: Thrower), the attack speed of what it wears and of
    /// the object's own affixes (Celerity; not a thrown thing's), and Iron grip's on a blow with a
    /// two-handed weapon, added; at most `[attack_speed] most` in `actions.toml`. No curse slows
    /// attacks (attack speed is no effect a curse may have, `Effect::may_be_cursed`), so the pool
    /// is all there is of the affixes.
    pub(in crate::world) fn attack_speed_pool(
        &self,
        id: ActorId,
        kind: ActionKind,
        with: Option<usize>,
        skills: AttackSkills,
    ) -> u32 {
        let content = &self.content;
        let actor = &self.state.actors[&id];
        let stack = with.and_then(|i| actor.inventory.get(i));
        let trained = i32::from(actor.benefit_of(content, skills).speed);
        let local = (stack.filter(|_| kind != ActionKind::Throw))
            .map_or(0, |s| actor.local(s, content).get(ItemEffect::AttackSpeed));
        let affixes = actor.mods().get(ItemEffect::AttackSpeed) + local;
        // Iron grip: blows with a two-handed weapon come quicker.
        let two_handed = stack.is_some_and(|s| content.object(s.object).two_handed);
        let grip = match kind == ActionKind::Melee && two_handed {
            true => -actor.talent_mods(content).offence.two_handed_price,
            false => 0,
        };
        let most = content.action_costs().attack_speed_most();
        u32::try_from((trained + affixes + grip).max(0))
            .unwrap_or(0)
            .min(most)
    }

    /// What attack `kind` by `actor` made with `stack` costs by what it is made with, if that gives
    /// a cost: a weapon's or a missile weapon's own (its tier's, moved by its material,
    /// [`crate::object::Stack::attack_cost`]); a shield's bash the `shield_bash` skill's
    /// `attack_cost`; a blow with bare hands (no natural attack) the `unarmed` skill's; a throwing
    /// weapon (one with a range) thrown the `thrown` skill's. Anything else, a kick among them,
    /// costs its action.
    fn own_attack_cost(
        &self,
        actor: &Actor,
        kind: ActionKind,
        stack: Option<&crate::object::Stack>,
    ) -> Option<u32> {
        let content = &self.content;
        let skills = content.weapon_skills();
        let row = |role| (skills.of_role(role)).and_then(|id| skills.skill(id).attack_cost);
        let def = stack.map(|s| content.object(s.object));
        match (kind, stack, def) {
            (ActionKind::Melee | ActionKind::Shoot, Some(s), Some(def)) => {
                s.attack_cost(content).or_else(|| {
                    (kind == ActionKind::Melee && def.shield > 0)
                        .then(|| row(Role::ShieldBash))
                        .flatten()
                })
            }
            (ActionKind::Melee, None, _) if content.creature(actor.creature).attack.is_none() => {
                row(Role::Unarmed)
            }
            (ActionKind::Throw, Some(_), Some(def)) if def.is_thrown() => row(Role::Thrown),
            _ => None,
        }
    }

    /// Whether actor `id` stepping to `to` flees: some hostile creature stands next to it now and
    /// the step takes it out of that creature's reach ([`World::leaves`]; a
    /// coward's flight is cheaper and quieter).
    pub(in crate::world) fn flees(&self, id: ActorId, to: Pos) -> bool {
        let Some(me) = self.state.actors.get(&id) else {
            return false;
        };
        let stance = self.content.stance_def(me.fought_as(&self.content));
        if stance.flee_cost == 100 && stance.flee_noise == 100 {
            return false;
        }
        let near = self.state.in_focus(&me.level);
        (self.state.actors.of(&near)).any(|other| self.leaves(me, other, to))
    }

    /// The energy price of attack `kind` (a blow, a bash, a kick, a shot, a throw, a spell) for
    /// actor `id`, made `with` the object at that position in its inventory, if any, drawing on
    /// weapon skill and fighting style `skills`:
    /// its cost ([`World::attack_cost`]) less the pool of what makes it quicker
    /// ([`World::attack_speed_pool`]; rounded down, at least the cheapest action; with a weapon
    /// in each hand both hands' costs, [`World::hands_cost`]), as dear
    /// as the actor's combat stance makes every attack, slowed by its burden
    /// ([`World::burdened`]). Every attack is priced as it begins, before it is made: a rank its
    /// marks raise, a load it lightens (a throw), or a kill changes the price of the next one,
    /// never its own.
    pub(in crate::world) fn attack_price(
        &self,
        id: ActorId,
        kind: ActionKind,
        with: Option<usize>,
        skills: AttackSkills,
    ) -> i64 {
        let actor = &self.state.actors[&id];
        // Both hands' with a weapon in each (`two_weapons.rs`).
        let cost = self.hands_cost(id, kind, with, skills);
        let cost = u32::try_from(cost).unwrap_or(u32::MAX).max(*COSTS.start());
        let cost = self.beside_shield(id, kind, with, cost);
        let base = price(cost, BASE_TURN);
        let stance = self
            .content
            .stance_def(actor.fought_as(&self.content))
            .attack_cost;
        let base = percent_of(base, stance);
        // Blood frenzy (while raging, the sum's `while`): every
        // melee attack costs less.
        let base = match actor
            .talent_mods(&self.content)
            .offence
            .attack_price_percent
        {
            0 => base,
            _ if kind != ActionKind::Melee => base,
            percent => percent_of(base, u32::try_from((100 + percent).max(0)).unwrap_or(0)),
        };
        let base = self.shields_slowed(id, base);
        // A status that makes attacks dearer (Walled) on top of what makes every action so.
        let base = actor.effects.slow_attack(&self.content, base);
        self.burdened(id, base)
    }

    /// `cost` of attack `kind` by actor `id` made `with` the object at that position in its
    /// inventory, made dearer by the shield on its arm:
    /// by the shield's slowness ([`crate::object::Stack::shield_slow`]) less Sword and Board's
    /// `ease_shield` percent of it, each step rounded down. Only a blow or a throw beside a
    /// shield: never the shield's own bash, nor with two shields (their own slowness,
    /// [`World::shields_slowed`]).
    fn beside_shield(&self, id: ActorId, kind: ActionKind, with: Option<usize>, cost: u32) -> u32 {
        let content = &self.content;
        let actor = &self.state.actors[&id];
        if !matches!(kind, ActionKind::Melee | ActionKind::Throw)
            || actor.two_shields(content).is_some()
        {
            return cost;
        }
        let Some(item) = actor.shield_item(content).filter(|&i| Some(i) != with) else {
            return cost;
        };
        let Some(slow) = actor
            .inventory
            .get(item)
            .and_then(|s| s.shield_slow(content))
        else {
            return cost;
        };
        let table = content.weapon_skills();
        let style = table.style_for(Grip::WeaponAndShield, &[]);
        let ease = u32::from(actor.benefit(content, style).ease_shield.min(100));
        let slow = slow * (100 - ease) / 100;
        u32::try_from(u64::from(cost) * u64::from(100 + slow) / 100).unwrap_or(u32::MAX)
    }

    /// The energy price of reloading a missile weapon after a shot for actor `id` drawing on
    /// `skills`: the `reload` action (the readied missile weapon's own `reload_cost`, if it has
    /// one: a heavy crossbow's windlass) less what their values take off (`reload`), slowed by its
    /// burden. Reloading is not an attack: neither attack speed nor the stance changes it.
    pub(in crate::world) fn reload_price(&self, id: ActorId, skills: AttackSkills) -> i64 {
        let actor = &self.state.actors[&id];
        let saving = actor.benefit_of(&self.content, skills).reload;
        let own = (actor.launcher_item(&self.content))
            .and_then(|i| actor.inventory.get(i))
            .and_then(|s| self.content.object(s.object).reload_cost);
        let cost = own.unwrap_or_else(|| self.cost_of(id, ActionKind::Reload));
        self.burdened(id, price(Benefit::saving(cost, saving), BASE_TURN))
    }

    /// The energy price of actor `id` stepping onto terrain `to` on the current level, slowed by
    /// its burden ([`World::burdened`]); `fleeing` ([`World::flees`]) makes it as dear as its
    /// stance says. Terrain its talents price as another's (`terrain_as`: Pathfinder's forest,
    /// Swimmer's water) costs that terrain's step. Off the overworld wading is spared by Swim's
    /// percent ([`Effect::Wade`]), all of it by the talents that spare it. On the overworld its
    /// skills (survival) take their percent off the journey, rounded up (at
    /// least 1). Snow-free: a step onto a cell of the level is [`World::step_price_at`].
    pub(in crate::world) fn step_price(&self, id: ActorId, to: &TerrainDef, fleeing: bool) -> i64 {
        self.priced_step(id, to, 0, fleeing)
    }

    /// [`World::step_price`] onto `to` on the current level, its terrain's, made dearer by the
    /// snow there by its depth band's percent ([`World::snow_step`], `world/levels/snow.rs`).
    /// Off the overworld that surcharge is rough ground, which Balance spares a part of
    /// ([`Effect::Footing`]); on the overworld it lengthens the journey, which survival and the
    /// talents then shorten.
    pub(in crate::world) fn step_price_at(&self, id: ActorId, to: Pos, fleeing: bool) -> i64 {
        let terrain = self.content.terrain(self.state.current().terrain[to]);
        self.priced_step(id, terrain, self.snow_step(to), fleeing)
    }

    /// [`World::step_price`] with `snow` percent more for the snow there.
    fn priced_step(&self, id: ActorId, to: &TerrainDef, snow: u32, fleeing: bool) -> i64 {
        let actor = &self.state.actors[&id];
        let talents = actor.talent_mods(&self.content);
        let step = self.cost_of(id, ActionKind::Step);
        let level = self.state.current();
        // Its talents may price the terrain as another (Swimmer, Trailblazer).
        let to = match self.content.terrain_id(&to.id) {
            Some(t) => (talents.movement.terrain_as.iter())
                .find(|(from, _)| *from == t)
                .map_or(to, |&(_, like)| self.content.terrain(like)),
            None => to,
        };
        // The airborne pay nothing for the ground: off the overworld a plain step's
        // price, whatever the terrain, and no snow anywhere. Its journey on the map is as long.
        let flies = self.has_trait(id, Trait::Airborne);
        let mut price = if flies && level.kind() != LevelKind::Overworld {
            crate::content::price(step, BASE_TURN).max(1)
        } else {
            level.step_price(to, step)
        };
        if snow > 0 && !actor.is(Trait::Weightless) {
            price = percent_of(price, 100 + snow);
        }
        // A strong swimmer wades as if on dry land, and so does one
        // Undertow (a Water-born's pick) or Water walking bears. Swim spares a part of it, never
        // more.
        if !flies && self.wading_step(to) {
            // A creature that swims swims deep water at a plain step's price (`swim.rs`).
            let free = actor.is(Trait::WadesFree) || (to.swim && actor.is(Trait::Aquatic));
            let spared = if free {
                100
            } else {
                actor.skill_effect(&self.content, Effect::Wade)
            };
            let plain = crate::content::price(step, BASE_TURN).max(1);
            price = surcharge_spared(price, plain, spared);
        } else if !flies
            && (self.rough_step(to) || (snow > 0 && level.kind() != LevelKind::Overworld))
        {
            // Rough ground that is not water, or snow: Balance spares a part of what it adds.
            let spared = actor.skill_effect(&self.content, Effect::Footing);
            let plain = crate::content::price(step, BASE_TURN).max(1);
            price = surcharge_spared(price, plain, spared);
        }
        if level.kind() == LevelKind::Overworld {
            price = shortened(price, actor.skill_effect(&self.content, Effect::Travel));
            // Then its talents (Long strider): a signed percent of the journey's time.
            let percent = talents.movement.travel_percent;
            if percent != 0 {
                price = percent_of(price, u32::try_from((100 + percent).max(1)).unwrap_or(1));
            }
        }
        // Fleet and Headlong: lighter steps, Fleet's unarmoured,
        // Headlong's while raging (the sum's `while`).
        let talents = actor.talent_mods(&self.content);
        if !talents.movement.step_percent.is_empty() {
            let armoured = actor.wears_body_armour(&self.content);
            let burdened = self.load_of(id).penalty() != crate::burden::Burden::Unburdened;
            let shield = actor.shield(&self.content).is_some();
            let percent = talents.movement.step_percent(armoured, burdened, shield);
            if percent != 0 {
                price = percent_of(price, u32::try_from((100 + percent).max(1)).unwrap_or(1));
            }
        }
        if fleeing {
            price = percent_of(
                price,
                self.content
                    .stance_def(actor.fought_as(&self.content))
                    .flee_cost,
            );
        }
        self.burdened(id, price)
    }

    /// Whether a step onto `to` on the current level is wading: off the overworld, onto wading
    /// terrain, or deep water, that makes the step dearer.
    pub(in crate::world) fn wading_step(&self, to: &TerrainDef) -> bool {
        self.state.current().kind() != LevelKind::Overworld
            && to.move_cost > 100
            && (to.swim || crate::world::character::stars::wading(&self.content, to))
    }

    /// `price` as actor `id` pays it now: ×1.25 Burdened, ×1.5 Strained or Overloaded
    /// ([`crate::burden::Burden::slow`]), nothing more for a race that ignores Burdened while it is
    /// Burdened, and less of the slowdown for its skills (balance); and then, while it is Bloated,
    /// by `[bloated] slow` ([`World::bloated`]); and then by the `cost` of each of its status
    /// effects (Slowed). An action is priced at the burden, hunger, and statuses its actor has as
    /// it begins.
    pub(in crate::world) fn burdened(&self, id: ActorId, price: i64) -> i64 {
        let actor = &self.state.actors[&id];
        let talents = actor.talent_mods(&self.content);
        // The burden line (Pack mule) eases the burden's slowdown on top of
        // Balance.
        let ease = actor.skill_effect(&self.content, Effect::Burden) + talents.movement.burden_ease;
        let price = self.bloated(id, self.load_of(id).penalty().slow_eased(price, ease));
        // A talent's `speed_percent` (Quick, Brisk) is not read here: `Actor::speed` counts
        // it, once. Its blood is (Cold-blooded: the temperature where it stands,
        // `cold_blood.rs`).
        let price = self.warmed(id, price);
        actor.effects.slow_with(price, |s| self.status_cost(id, s))
    }

    /// The price that leaves the player ready to act exactly at `until` (the last turn of a
    /// rest): all the energy they have and will gain until then.
    pub(in crate::world) fn price_until(&self, until: GameTime) -> i64 {
        let player = self.state.player();
        let speed = i64::from(player.speed());
        let seconds = i64::try_from(until.since(self.state.time).as_seconds()).unwrap_or(i64::MAX);
        player.energy.saturating_add(speed.saturating_mul(seconds))
    }

    /// Who acts in the turn under way, in the order ties go: the player, then the creatures of
    /// the current level whose chunk is in focus (`LevelState::focus_bound`; on a dense level, every one
    /// of them) by ascending id (§6.1, §6.4). The retinue travels with the player and takes no
    /// turn (`ally.rs`).
    pub(super) fn turn_order(&self) -> Vec<Scheduled> {
        let player = self.state.player;
        let scheduled = |a: &Actor| Scheduled {
            id: a.id,
            speed: a.speed(),
        };
        let focus = self.state.current().focus_bound();
        let ids = (self.state.actors).in_focus(&self.state.current_level, focus);
        let creatures = (self.state.actors.of(&ids)).filter(|a| a.id != player && !a.in_retinue());
        std::iter::once(self.state.player())
            .chain(creatures)
            .map(scheduled)
            .collect()
    }

    /// Phase 2, the rest of a turn whose player action costs `price` energy: the player pays for
    /// it, then the other actors on the current level in focus act in time order
    /// ([`World::creature_turn`]) until the player may act again. The clock advances to the
    /// moment of each action, and ends at the moment the player is ready.
    ///
    /// As the clock moves, every actor in the schedule lives through the time
    /// ([`World::pass_time`]: status effects tick and ease, hit points come back, the player's
    /// nutrition burns). A player who faints from hunger as the turn begins pays for the turns
    /// lost too ([`World::faint`]), and so does one asleep ([`World::doze`]). A creature that dies
    /// leaves the schedule; the player's death ends the turn there and then.
    pub(in crate::world) fn run_turn(&mut self, price: i64, events: &mut Vec<Event>) {
        self.state.turn += 1;
        let began = self.state.time;
        // The player has acted: what they heard before is spent, and they hear afresh (lines
        // muttered too: said only if heard this turn).
        self.player_mut().heard.clear();
        self.action.mutters.clear();
        // What the player notices in passing where their turn left them.
        self.notice_hidden();
        // A turn in deep water is a Swim check (`swim.rs`).
        self.afloat(events);
        // What the action did burns its time again (`hunger.rs`).
        self.burn_exertion(price);
        let price = price.saturating_add(self.faint());
        // A player asleep sleeps on after their action (`den.rs`).
        let price = price.saturating_add(self.doze());
        let player = self.state.player;
        // Focus follows where the action left the player, before anyone else acts (`anchor.rs`).
        self.refocus();
        let mut schedule = self.turn_order();
        // Nobody scheduled stands frozen: one may come to only by a freeze from here on.
        let freezes = self.counts.freezes;
        self.acted(player, price, events);
        // The player's death ends the turn, and the run, at once.
        while self.state.death.is_none() {
            // A blow that woke the player from their doze gives back what is left of it.
            let energy = self.roused(self.state.player().energy);
            self.player_mut().energy = energy;
            let actors = &self.state.actors;
            let (seconds, next) = schedule
                .iter()
                .enumerate()
                .filter_map(|(i, s)| Some((wait(actors.get(&s.id)?.energy, s.speed), i)))
                .min()
                .expect("the player is scheduled");
            if seconds > 0 {
                let (start, fallen) = (self.state.time, self.action.fallen.len());
                self.state.time += Duration::seconds(seconds);
                self.state.refresh_heavens(&self.content);
                // Whoever steps onto the ice next meets the ice of the moment.
                self.update_ice();
                self.pass_time(schedule.iter().map(|s| s.id), start, seconds, events);
                let seconds = i64::try_from(seconds).unwrap_or(i64::MAX);
                for s in &schedule {
                    if let Some(actor) = self.state.actors.get_mut(&s.id) {
                        let gain = i64::from(s.speed).saturating_mul(seconds);
                        actor.energy = actor.energy.saturating_add(gain);
                    }
                }
                // Some may have died of their wounds meanwhile: whoever is ready now acts
                // next (the same actor, unless it died).
                if self.action.fallen.len() > fallen {
                    schedule.retain(|s| self.state.actors.contains_key(&s.id));
                }
                continue;
            }
            if next == 0 || self.state.death.is_some() {
                break;
            }
            let fallen = self.action.fallen.len();
            let id = schedule[next].id;
            // One put into a frozen chunk since it was scheduled acts no more (`freeze.rs`).
            if self.counts.freezes != freezes && self.frozen_out(&mut schedule, next) {
                continue;
            }
            self.acting = Some(id);
            let price = self.creature_turn(id, events);
            self.acted(id, price, events);
            // One that stepped into a frozen chunk froze there: it leaves the turn with the
            // energy its step left it (§7.3).
            if self.counts.freezes != freezes {
                self.frozen_out(&mut schedule, next);
            }
            // Those who died are gone from the schedule (the player stays, first).
            if self.action.fallen.len() > fallen {
                schedule.retain(|s| self.state.actors.contains_key(&s.id));
            }
        }
        // The player's doze, slept to its end, ends in waking (`den.rs`).
        self.doze_ends();
        // The player's next turn starts where they stand (`zone.rs`, `fire.rs`).
        if self.state.death.is_none() {
            self.zone_turn_start(player, events);
        }
        if self.state.death.is_none() {
            self.fire_turn_start(player, events);
        }
        // Allies whose time has run out depart (`ally.rs`).
        self.allies_lapse(events);
        // The prayer strain passes at the pace of what the player wears (`pray.rs`).
        self.keep_strain_pace();
        // The player's next action is under way from here.
        self.acting = Some(player);
        self.fresh.clear();
        // What comes to the level meanwhile.
        self.spawn_tick();
        // Whom the time brought the player on the map (`encounter.rs`).
        self.meet_tick(self.state.time.since(began).as_seconds());
        // The dead that rise meanwhile (a cursed room).
        self.rise_tick();
        // The living the player feels about them (`spell_rule.rs`).
        self.heartbeats();
        // Zones past their end are dropped (`zone.rs`).
        self.zones_fade();
        // Fires spread and burn out (`fire.rs`).
        self.fires_burn(events);
        // The player's blood warms or cools where the turn left them (`cold_blood.rs`).
        if self.state.death.is_none() {
            self.blood_turn();
        }
        // What walks after the player comes to where they are (`pursuer.rs`).
        if self.state.death.is_none() {
            self.pursuers_come(events);
        }
        self.stamp_kept(events);
    }

    /// Actor `id`'s action, of `price` energy, is over: what every action's end brings, the
    /// player's or a creature's.
    fn acted(&mut self, id: ActorId, price: i64, events: &mut Vec<Event>) {
        self.pay_energy(id, price.max(1));
        // What eases by actions eases (`weapon_ability.rs`).
        self.spend_actions(id, events);
        // A planted shield counts the turn (`plant.rs`).
        self.plant_turn(id);
        // Unique boots' momentum builds or empties (`gather.rs`).
        self.gather_turn(id);
        self.acting = None;
        events.push(Event::ActionEnds);
        // Holds whose holder no longer holds end (`hold.rs`).
        self.loosen_holds(events);
    }

    /// Whether the creature at `i` in the turn's schedule stands frozen, put into a frozen chunk
    /// since the turn began (`freeze.rs`, §7.3): if so it leaves the schedule, keeping the
    /// energy it has, and lives through no more of the turn.
    fn frozen_out(&self, schedule: &mut Vec<Scheduled>, i: usize) -> bool {
        let frozen =
            (self.state.actors.get(&schedule[i].id)).is_some_and(|a| a.frozen_at.is_some());
        if frozen {
            schedule.remove(i);
        }
        frozen
    }

    /// Actor `id` pays `price` energy, whenever in a turn it is (a pit's climb after a trample
    /// in another's turn, too).
    pub(in crate::world) fn pay_energy(&mut self, id: ActorId, price: i64) {
        if let Some(actor) = self.state.actors.get_mut(&id) {
            actor.energy = actor.energy.saturating_sub(price);
        }
    }

    /// How long from now no creature in the current level's focus (all of a dense level; one
    /// out of focus is frozen, `docs/design/continuous-world.md` §5.3) that disturbs a rest
    /// ([`World::disturbs_rest`], one hostile to the player) could come within
    /// [`World::stop_within`] of them, so a rest need not look after turns that end by then and
    /// in which the player heard nothing and nothing happened but creatures moving. Only one that
    /// close stops a rest, and every step costs at least the level's cheapest step: before its
    /// first step that could bring it that close, it needs the energy for all the steps that
    /// cannot. (Creature types give only their attacks costs of their own, so a step costs every
    /// creature the same but for what magic items it wears take off; a burden only makes it dearer,
    /// and an overloaded creature cannot step at all.) The others (neutral and peaceful ones) never
    /// stop a rest by coming into view, and what they do that the player could notice is heard
    /// (their steps, their muttering) or an event that ends the stretch (`keep_at`).
    pub(super) fn out_of_view_for(&self) -> Duration {
        let level = self.state.current();
        // The cheapest step on the level for each step cost, as creatures need them.
        let mut cheapest_for: BTreeMap<u32, i64> = BTreeMap::new();
        let mut cheapest = |step: u32| {
            *cheapest_for.entry(step).or_insert_with(|| {
                (self.content.terrain_defs().iter())
                    .filter(|t| t.walkable)
                    .map(|t| level.step_price(t, step))
                    .min()
                    .unwrap_or(1)
            })
        };
        let player = self.player_pos();
        let close = self.stop_within();
        // While the player rests, an idle creature may take a whole stride at once.
        let ahead = if self.resting() {
            super::stride::STRIDE
        } else {
            0
        };
        // Only those in focus can come: the others are frozen (§5.3; every one of a dense
        // level's).
        let ids = self.state.in_focus(level.id());
        (self.state.actors.of(&ids))
            .filter(|a| self.disturbs_rest(a))
            .map(|a| {
                let steps = i64::from((a.pos.chebyshev(player) - close - 1 - ahead).max(0));
                let cheapest = cheapest(self.cost_of(a.id, ActionKind::Step));
                let short = steps.saturating_mul(cheapest).saturating_sub(a.energy);
                let speed = a.speed();
                Duration::seconds(wait(short.saturating_neg(), speed))
            })
            .min()
            .unwrap_or(Duration::seconds(u64::MAX))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waits_round_up_to_whole_seconds() {
        assert_eq!(wait(0, 1000), 0);
        assert_eq!(wait(250, 1000), 0);
        assert_eq!(wait(-6000, 1000), 6);
        assert_eq!(wait(-6000, 2000), 3);
        assert_eq!(wait(-6000, 1500), 4);
        assert_eq!(wait(-6001, 1000), 7);
        assert_eq!(wait(-1, 10_000), 1);
    }

    #[test]
    fn journeys_are_shortened_by_whole_percents_rounded_up() {
        assert_eq!(shortened(1_200_000, 0), 1_200_000);
        assert_eq!(shortened(1_200_000, 20), 960_000);
        assert_eq!(shortened(1_200_000, 150), 1, "never free");
        assert_eq!(shortened(1_200_000, -5), 1_200_000);
        assert_eq!(shortened(101, 10), 91);
    }

    #[test]
    fn only_what_ground_adds_to_a_step_is_spared() {
        for (price, percent, left) in [
            (12_000, 0, 12_000),
            (12_000, 60, 8_400),
            (12_000, 100, 6_000),
            (12_000, 150, 6_000),
            (12_000, -5, 12_000),
            (6_001, 60, 6_001),
            // Ground easier than plain is left as it is.
            (5_000, 60, 5_000),
        ] {
            assert_eq!(
                surcharge_spared(price, 6_000, percent),
                left,
                "{price}, {percent} %"
            );
        }
    }
}
