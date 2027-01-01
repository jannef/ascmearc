//! Eating and corpses.
//!
//! **A meal** ([`Action::Eat`](crate::Action::Eat): one of a stack from the pack or the floor)
//! takes as many turns as the food says, each the `eat` action, and passes them like a rest
//! ([`World::dine`], through [`World::keep_at`]): it stops early after a turn in which a creature
//! came into view or a message was logged that stops a rest ("You stop eating."), and the food is
//! left as it was. Only when the last turn is done is one eaten, and it feeds: "You eat the
//! ration." A shop's goods are refused where they lie: they are bought first. Then come what a
//! corpse does when eaten and the news of the player's hunger ("You feel satiated.").
//!
//! **What food does**: its nutrition, up to the most there can be. A meal that would go past it
//! is overeating: the player may choke to death on it (a chance, 0 by default: off), else vomit
//! (a chance), else what does not fit is lost. Vomiting leaves at most `vomit_leaves` nutrition
//! and feeds nothing. A remedy (food with `cures`, `data/objects.toml`) then cures what it
//! names, as [`World::cure`] does (a disease remedy ends every disease).
//!
//! **Rotten food** (food rots by its age, `world/health/rot.rs`): eating any food
//! past its keeping is risky (vomiting, else sickness and exposure to the diseases rotten food
//! carries, [`World::expose_to`], and then it feeds). Old food is as good as fresh. A race that
//! `eats_rotten` (ratfolk) eats it without harm: it only feeds them.
//!
//! **Corpses**: a creature that dies leaves one on top of its pile ([`World::leave_corpse`]), its
//! death time in the stack, from which it rots like any food. A fresh one feeds by its
//! creature's size and does what its creature's `on_eat` says, in this order, each draw from the
//! gameplay stream: its message, a chance to vomit, then per stat its training marks (sure, into
//! the pile; "Something of its strength passes into you." for 30 or more) and a chance to widen
//! the potential by 1 ("You feel you could grow stronger yet."), the skills it teaches (an
//! untrained one learned, a trained one raised up to the corpse's cap; a caster's corpse,
//! Decipher script), healing, harm, a profane corpse's gifts and deed (a layer boss's:
//! [`World::profane_meal`], `world/character/profane.rs`), and extra nutrition; a rotten one has lost all
//! of that. A corpse never raises a score itself: the
//! marks wait for the checks (`world/character/stat_training.rs`). The player learns what a corpse does
//! only by eating it.
//!
//! **Sickness**: harm from what was eaten is degrees of the status `sickness` names
//! (`data/hunger.toml`: poisoned), given through [`World::afflict`],
//! the one way to give a status; it costs hit points as time passes and may kill ("Died of
//! poison").

use super::object_phrase;
use crate::action::{Event, Meal};
use crate::content::{ActionKind, CreatureId, Knowledge, ObjectId, SkillRef, data_line};
use crate::lang::{Arg, Msg};
use crate::msg;
use crate::object::{self, Stack};
use crate::rng::{Rng, draw};
use crate::stats::Stat;
use crate::talent::TalentMods;
use crate::time::GameTime;
use crate::world::turn::plan::Plan;
use crate::world::{Actor, ActorId, Cause, Ended, Spent, World};
use std::cell::Cell;

/// A meal under way: where the food is, the food as it lay when the meal began (its object and
/// when it was made; food is never magic), and the turns it takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::world) struct Dish {
    meal: Meal,
    object: ObjectId,
    died: Option<GameTime>,
    turns: u32,
}

/// What a corpse's training marks of `stat` say, when they are many ([`LOUD_MARKS`]).
fn gift_news(stat: Stat) -> Msg {
    let what = match stat {
        Stat::Strength => msg::words::STAT_STRENGTH_GIFT,
        Stat::Dexterity => msg::words::STAT_DEXTERITY_GIFT,
        Stat::Toughness => msg::words::STAT_TOUGHNESS_GIFT,
        Stat::Intelligence => msg::words::STAT_INTELLIGENCE_GIFT,
        Stat::Willpower => msg::words::STAT_WILLPOWER_GIFT,
        Stat::Presence => msg::words::STAT_PRESENCE_GIFT,
    };
    Msg::new(msg::health::GIFT_PASSES).role("what", what)
}

/// The fewest marks of one stat a corpse gives that the player feels (design §8.4): fewer are
/// quiet, as marks are.
const LOUD_MARKS: u32 = 30;

impl World {
    /// The kind of action consuming `meal` is, as a status's `blocks` names it: a potion is a
    /// `drink` (it is drunk, though through the meal action), anything else `eat`.
    pub(in crate::world) fn eat_kind(&self, meal: Meal) -> ActionKind {
        let stack = match meal {
            Meal::Pack(i) => self.state.player().inventory.get(i),
            Meal::Floor(i) => self.state.current().objects_at(self.player_pos()).get(i),
        };
        match stack {
            Some(s) if self.content.object(s.object).drink.is_some() => ActionKind::Drink,
            _ => ActionKind::Eat,
        }
    }

    /// The player sets out to consume `meal`: a potion is drunk at once ([`World::drink_potion`]),
    /// food is a meal. Refused, taking no time, when there is no such stack, or it is none of
    /// those, or it is food and the player does not hunger.
    pub(in crate::world) fn eat(&mut self, meal: Meal, events: &mut Vec<Event>) -> Spent {
        let content = self.content.clone();
        let stack = match meal {
            Meal::Pack(i) => self.state.player().inventory.get(i).cloned(),
            Meal::Floor(i) => {
                let here = self.player_pos();
                self.state.current().objects_at(here).get(i).cloned()
            }
        };
        let Some(stack) = stack else {
            return self.refuse(match meal {
                Meal::Pack(_) => msg::health::CARRY_NO_SUCH_THING,
                Meal::Floor(_) => msg::health::NO_SUCH_THING_HERE,
            });
        };
        if let Meal::Floor(_) = meal
            && self.asking_price(self.player_pos(), &stack).is_some()
        {
            let what = self.lore().phrase(&stack);
            return self.refuse(Msg::new(msg::people::HAVE_NOT_BOUGHT).role("what", what));
        }
        let def = content.object(stack.object);
        if def.drink.is_some() {
            let player = self.state.player;
            return Spent::Turn(self.carry_out(player, Plan::Drink(meal), events));
        }
        let Some(food) = def.food else {
            let what = self.lore().object_phrase(stack.object).count(1);
            return self.refuse(Msg::new(msg::health::CANNOT_CONSUME).role("what", what));
        };
        if !self.may_eat() {
            return self.refuse(msg::health::NO_NEED_TO_EAT);
        }
        Spent::Meal(Dish {
            meal,
            object: stack.object,
            died: stack.died(),
            turns: food.turns,
        })
    }

    /// Whether food is anything to the player: they hunger, or their bargain took the hunger
    /// alone (Never hungry) and what a corpse gives is still theirs.
    pub(in crate::world) fn may_eat(&self) -> bool {
        let me = self.state.player();
        me.rare().satiation.is_some() || me.talent_mods(&self.content).hunger.never_hungers
    }

    /// Eats `dish` turn after turn through the normal pipeline ([`World::keep_at`]: the player
    /// eats, the others act, perception), each turn the `eat` action, stopping early after a turn
    /// in which a creature came into view or a message was logged that stops a rest, or the
    /// player died. The food is eaten only when the last turn is done.
    pub(in crate::world) fn dine(&mut self, dish: Dish, events: &mut Vec<Event>) {
        let left = Cell::new(dish.turns);
        let ended = self.keep_at(
            events,
            |_| left.get() > 0,
            |w, _| {
                left.set(left.get() - 1);
                w.price_of(w.state.player, ActionKind::Eat)
            },
        );
        match ended {
            Ended::Died => {}
            _ if left.get() == 0 => self.end_seen(events, |w, e| w.finish(dish, e)),
            Ended::Came(came) => {
                let came = self.came_msg(came);
                self.say(Msg::new(msg::health::STOP_EATING_CAME).role("came", came));
            }
            Ended::Said | Ended::Done => self.say(msg::health::STOP_EATING),
        }
    }

    /// The last turn of a meal is done: one of the food is eaten (from where it lay, or the first
    /// like it there if the pile changed meanwhile), and it feeds and does what it does: rotten
    /// food, by its age now, what rotten food does.
    fn finish(&mut self, dish: Dish, events: &mut Vec<Event>) {
        let burden = self.load_of(self.state.player).burden();
        let Some(food) = self.take_one(&dish) else {
            self.say(msg::health::NOTHING_LEFT_TO_EAT);
            return;
        };
        if !self.may_eat() {
            return;
        }
        self.train_judged(&food, self.state.time);
        let what = object_phrase(&self.content, food.object);
        self.say(Msg::new(msg::health::EAT).role("what", what));
        self.consume(&food, burden, false, events);
        // The meal that ends the character is no deed of theirs.
        if self.state.death.is_none() && self.content.object(food.object).corpse.is_none() {
            self.player_did(crate::world::Deed::AteMeal);
        }
    }

    /// The player has eaten `food` (said already), carrying `burden` before: it feeds and does
    /// what it does (module docs), and the news of their hunger and burden follows. Kept
    /// down (`keep_down`: Gorb's Devour, `world/combat/devour.rs`), it never makes them vomit
    /// nor choke, and draws nothing for either: what does not fit is lost.
    pub(in crate::world) fn consume(
        &mut self,
        food: &Stack,
        burden: crate::burden::Burden,
        keep_down: bool,
        events: &mut Vec<Event>,
    ) {
        let content = self.content.clone();
        if !self.may_eat() {
            return;
        }
        let before = self.player_hunger();
        let def = content.object(food.object);
        if let Some(creature) = def.corpse {
            self.ate_corpse(creature);
            self.ate_flesh(creature);
        }
        let nutrition = def.food.map_or(0, |f| f.nutrition) as i32;
        let rotten = self.stage(food).is_some_and(|s| s.is_rotten());
        let meal = (nutrition, food.object, keep_down);
        match def.corpse {
            _ if rotten => self.eat_rotten(meal, events),
            Some(creature) => {
                let on_eat = content.creature(creature).on_eat.clone();
                let on_eat = on_eat.unwrap_or_default();
                self.eat_fresh(meal, creature, on_eat, events);
            }
            None => self.feed(nutrition, food.object, keep_down, events),
        }
        // Choked: it does nothing more for the dead.
        if self.state.death.is_some() {
            return;
        }
        for cure in &def.cures {
            self.cure(self.state.player, cure, events);
        }
        self.meal_heals(food, rotten);
        if let Some(before) = before {
            self.hunger_news(before);
        }
        self.burden_news(burden);
    }

    /// Takes one of `dish`'s food from where its meal says: the stack there if it is still that
    /// food, else the first stack like it there (of the same age if there is one: corpses do not
    /// join). Returns the one taken, with its age, if there was one.
    fn take_one(&mut self, dish: &Dish) -> Option<Stack> {
        let same = |s: &Stack| s.object == dish.object && s.died() == dish.died;
        let like = |s: &Stack| s.object == dish.object;
        let find = |stacks: &[Stack], i: usize| {
            (stacks.get(i).filter(|s| same(s)).map(|_| i))
                .or_else(|| stacks.iter().position(same))
                .or_else(|| stacks.get(i).filter(|s| like(s)).map(|_| i))
                .or_else(|| stacks.iter().position(like))
        };
        match dish.meal {
            Meal::Pack(i) => {
                let content = self.content.clone();
                let player = self.player_mut();
                let at = find(&player.inventory, i)?;
                let one = player.inventory[at].single();
                player.edit(&content).inventory.spend(at, 1, &content);
                Some(one)
            }
            Meal::Floor(i) => {
                let here = self.player_pos();
                let level = self.state.current_mut();
                let mut pile = level.objects_at(here).to_vec();
                let at = find(&pile, i)?;
                let one = pile[at].single();
                if pile[at].count > 1 {
                    pile[at].count -= 1;
                } else {
                    pile.remove(at);
                }
                level.set_pile(here, pile);
                Some(one)
            }
        }
    }

    /// A fresh corpse feeds by its size and does what its creature's `on_eat` says (module docs).
    fn eat_fresh(
        &mut self,
        (nutrition, what, keep_down): (i32, ObjectId, bool),
        creature: CreatureId,
        on_eat: crate::content::OnEat,
        events: &mut Vec<Event>,
    ) {
        if on_eat.message.is_some() {
            let key = data_line::on_eat(self.content.creature(creature).words());
            self.say(crate::lang::data_line(Arg::said(key)));
        }
        // Herb lore, Nourished: a corpse's own harm never touches
        // them (no draw for it).
        let harmless = self
            .state
            .player()
            .talent_mods(&self.content)
            .hunger
            .corpse_harmless;
        // What the corpse does to them: one stream (`eat/corpse/player`).
        let mut rng = draw!(self, "eat/corpse/player");
        if !harmless && !keep_down && on_eat.vomit > 0 && rng.chance(u32::from(on_eat.vomit)) {
            self.vomit();
            return;
        }
        self.corpse_gifts(&on_eat);
        self.corpse_skills(&on_eat);
        self.corpse_weapon_skills(&on_eat);
        if let Some(knowledge) = on_eat.knowledge {
            self.corpse_knowledge(knowledge);
        }
        if let Some(heal) = on_eat.heal {
            let points = heal.roll(&mut rng);
            let max = self.state.player().max_hp();
            let player = self.player_mut();
            if points > 0 && player.hp < max {
                player.hp = player.hp.saturating_add(points).min(max);
                self.say(msg::health::FEEL_BETTER);
            }
        }
        if let Some(harm) = on_eat.harm.filter(|_| !harmless) {
            let degrees = harm.roll(&mut rng);
            self.sicken(degrees, events);
        }
        // A layer boss's: its signature, its draws, the deed (`world/character/profane.rs`).
        self.profane_meal(&on_eat);
        let points = nutrition.saturating_add(on_eat.satiation).max(0);
        self.feed(points, what, keep_down, events);
    }

    /// A fresh corpse's gifts to the stats, per stat in display order: its `train` marks into
    /// the pile (sure: no draw), said when they are many, then a gameplay draw with its `widen`
    /// chance to raise the potential by 1 (never past the scores' range). Gourmand and Devourer's
    /// belly (`corpse_stats_percent`) scale both, the chance never above certain.
    fn corpse_gifts(&mut self, on_eat: &crate::content::OnEat) {
        let more = self
            .state
            .player()
            .talent_mods(&self.content)
            .hunger
            .corpse_stats_percent;
        for stat in Stat::ALL {
            let marks = on_eat.train.get(&stat).copied().unwrap_or(0);
            let marks = TalentMods::scaled(u64::from(marks), more).min(u64::from(u32::MAX)) as u32;
            if marks > 0 {
                self.gain_stat_marks(stat, marks);
                if marks >= LOUD_MARKS {
                    self.say(gift_news(stat));
                }
            }
            let chance = on_eat.widen.get(&stat).copied().unwrap_or(0);
            let chance = TalentMods::scaled(u64::from(chance), more).min(100) as u32;
            if chance > 0
                && draw!(self, "eat/widen/player").chance(chance)
                && self.edit_player().stats.widen(stat, 1) > 0
            {
                let more = stat.comparative();
                self.say(Msg::new(msg::health::COULD_GROW_YET).role("more", more));
            }
        }
    }

    /// A fresh corpse's skills, in skill id order (`SkillGift::apply`): an untrained skill
    /// learned at its `gives` ("learn" news, `[corpses.skills]`), a trained one raised by it up to
    /// its `up_to` ("rise" news), nothing (and nothing said) once there. No draw.
    fn corpse_skills(&mut self, on_eat: &crate::content::OnEat) {
        let content = self.content.clone();
        let Some(news) = (content.hunger().corpses.as_ref()).map(|c| &c.skills) else {
            return;
        };
        for (name, gift) in &on_eat.skills {
            let (Some(id), true) = (content.skill_id(name), news.contains_key(name)) else {
                continue;
            };
            let before = self.state.player().skills.value(id);
            let Some(after) = gift.apply(before) else {
                continue;
            };
            let by = i32::from(after) - i32::from(before.unwrap_or(0));
            self.player_mut().edit(&content).add_skill(id, by);
            let key = data_line::skill_gift(name, before.is_none());
            self.say(crate::lang::data_line(Arg::said(key)));
        }
    }

    /// A fresh corpse's weapon skills and styles ([`crate::content::OnEat::weapon_skills`]): each
    /// raised, within the cap. Its signature gift's line tells of them: nothing is said here.
    fn corpse_weapon_skills(&mut self, on_eat: &crate::content::OnEat) {
        let content = self.content.clone();
        for (name, &by) in &on_eat.weapon_skills {
            if let Some(id) = content.weapon_skills().id(name) {
                self.raise_skill(SkillRef::Weapon(id), i32::from(by));
            }
        }
    }

    /// Skills at random from a fresh corpse ([`Knowledge`]): first those the player lacks, then the
    /// rises, each of a skill they have below the cap. Each new one and each raised one is said
    /// once.
    fn corpse_knowledge(&mut self, knowledge: Knowledge) {
        let content = self.content.clone();
        let most = u16::from(content.skill_rolls().held(i32::MAX));
        let mut rng = draw!(self, "corpse/knowledge/player");
        for _ in 0..knowledge.new {
            let Some(skill) = self.skill_of_value(&mut rng, |v| v == 0) else {
                break;
            };
            self.raise_skill(skill, i32::from(knowledge.at));
            let name = match skill {
                SkillRef::Skill(id) => content.skill_phrase(id),
                SkillRef::Weapon(id) => content.weapon_skill_phrase(id),
                SkillRef::Spell(_) => continue,
            };
            self.say(Msg::new(msg::health::SKILL_FROM_NOWHERE).role("skill", name));
        }
        let mut raised = Vec::new();
        for _ in 0..knowledge.rises {
            let Some(skill) = self.skill_of_value(&mut rng, |v| v > 0 && v < most) else {
                break;
            };
            self.raise_skill(skill, knowledge.by.roll(&mut rng));
            if !raised.contains(&skill) {
                raised.push(skill);
            }
        }
        for skill in raised {
            self.say(match skill {
                SkillRef::Weapon(id) => {
                    Msg::new(msg::combat::SKILL_RISEN).role("how", content.weapon_skill_how(id))
                }
                SkillRef::Skill(id) => {
                    Msg::new(msg::character::SKILL_IMPROVES).role("skill", content.skill_phrase(id))
                }
                SkillRef::Spell(_) => continue,
            });
        }
    }

    /// One of the skills, weapon skills, and styles whose value with the player (0: not held)
    /// `wanted` takes, each as likely; never a style nobody starts on (`WeaponSkillDef::hidden`)
    /// that they do not hold. `None` when there is none.
    fn skill_of_value(&self, rng: &mut Rng, wanted: impl Fn(u16) -> bool) -> Option<SkillRef> {
        let me = self.state.player();
        let skills = (self.content.skill_ids())
            .map(|(id, _)| (SkillRef::Skill(id), me.skills.value(id).unwrap_or(0)));
        let weapons = (self.content.weapon_skills().ids())
            .filter(|&(id, def)| !def.hidden || me.weapon_skills.holds(id))
            .map(|(id, _)| (SkillRef::Weapon(id), me.weapon_skills.value(id)));
        let pool: Vec<SkillRef> = (skills.chain(weapons))
            .filter(|&(_, value)| wanted(value))
            .map(|(skill, _)| skill)
            .collect();
        (!pool.is_empty()).then(|| pool[rng.index(pool.len())])
    }

    /// The player's `skill` raised `by` points, within the cap.
    fn raise_skill(&mut self, skill: SkillRef, by: i32) {
        let content = self.content.clone();
        match skill {
            SkillRef::Skill(id) => self.player_mut().edit(&content).add_skill(id, by),
            SkillRef::Weapon(id) => {
                let me = self.player_mut();
                let value = i32::from(me.weapon_skills.value(id)) + by;
                (me.weapon_skills).raise_to(id, content.skill_rolls().held(value));
            }
            SkillRef::Spell(_) => {}
        }
    }

    /// A rotten corpse: the player vomits (a chance), else it makes them sick, exposes them to
    /// the diseases rotten food carries (grave rot), and then feeds them; a player whose race
    /// `eats_rotten` it only feeds. Kept down (`keep_down`), it never makes them vomit.
    pub(in crate::world) fn eat_rotten(
        &mut self,
        (nutrition, what, keep_down): (i32, ObjectId, bool),
        events: &mut Vec<Event>,
    ) {
        let content = self.content.clone();
        let rotten = &content.hunger().rotten;
        let me = self.state.player();
        // Deep roots (a Wood-born's pick) eats it as such a race does.
        let rooted = me.talent_mods(&content).hunger.eats_rotten;
        if rooted || me.own_people(&content).eats_rotten {
            let name = object_phrase(&content, what);
            self.say(Msg::new(msg::health::ROTTEN_NO_MIND).role("what", name));
            self.feed(nutrition, what, keep_down, events);
            return;
        }
        let name = object_phrase(&content, what);
        self.say(Msg::new(msg::health::UGH_ROTTEN).role("what", name));
        // Iron stomach: never vomits, and half the sickness (no draw for
        // the vomiting it is spared).
        let iron = self
            .state
            .player()
            .talent_mods(&content)
            .hunger
            .iron_stomach;
        // What the rot does to them: one stream (`eat/rotten/player`).
        let mut rng = draw!(self, "eat/rotten/player");
        if !iron && !keep_down && rotten.vomit > 0 && rng.chance(u32::from(rotten.vomit)) {
            self.vomit();
            return;
        }
        let degrees = rotten.harm.roll(&mut rng);
        // Iron stomach halves it, and a talent that eats rot better (a birth sign's Evergreen)
        // lessens it, rounded down.
        let degrees = if iron { degrees / 2 } else { degrees };
        let percent = self
            .state
            .player()
            .talent_mods(&content)
            .hunger
            .rot_harm_percent;
        let degrees = if percent == 0 {
            degrees
        } else {
            let kept =
                crate::talent::TalentMods::scaled(u64::try_from(degrees).unwrap_or(0), percent);
            i32::try_from(kept).unwrap_or(0)
        };
        if degrees > 0 {
            self.sicken(degrees, events);
        }
        // Rotten food may carry a disease (grave rot): a check to resist it.
        self.expose_to(self.state.player, "rotten_food");
        self.feed(nutrition, what, keep_down, events);
    }

    /// What the player's talents heal of a meal of `food` besides (Herb lore's angelica root):
    /// each match rolls its dice, never past the maximum. A rotten meal
    /// heals nothing; no draw without a match.
    fn meal_heals(&mut self, food: &Stack, rotten: bool) {
        let mods = self.state.player().talent_mods(&self.content);
        let corpse = self.content.object(food.object).corpse.is_some();
        let matched: Vec<_> = (mods.hunger.meal_heals.iter())
            .filter(|(object, _)| match object {
                Some(o) => *o == food.object,
                None => corpse && !rotten,
            })
            .map(|(_, dice)| *dice)
            .collect();
        let mut rng = draw!(self, "eat/heals/player");
        for dice in matched {
            let points = dice.roll(&mut rng).max(0);
            let max = self.state.player().max_hp();
            let me = self.player_mut();
            if points > 0 && me.hp < max {
                me.hp = me.hp.saturating_add(points).min(max);
                self.say(msg::health::FEEL_BETTER);
            }
        }
    }

    /// What the player ate makes them sick: `degrees` of the status `sickness` names
    /// (`data/hunger.toml`; none for 0 or less), given through [`World::afflict`].
    fn sicken(&mut self, degrees: i32, events: &mut Vec<Event>) {
        let sickness =
            (self.content.hunger().sickness.as_deref()).and_then(|s| self.content.status_id(s));
        if let (Some(status), Ok(degrees @ 1..)) = (sickness, u16::try_from(degrees)) {
            self.afflict(self.state.player, status, degrees, None, events);
        }
    }

    /// The player gains `points` of nutrition from `what`. A meal that would go past the most
    /// there can be is overeating: they may choke to death (if choking is on), else vomit, else
    /// what does not fit is lost; the most is the data's `max`, `capacity_percent` more for a
    /// halfling (`HungerMods::capacity`). With Gourmand a meal never leaves them
    /// Bloated: what does not fit below it is lost, and they never overeat. Kept down
    /// (`keep_down`), a meal past the most is no overeating: what does not fit is lost.
    fn feed(&mut self, points: i32, what: ObjectId, keep_down: bool, events: &mut Vec<Event>) {
        let content = self.content.clone();
        let def = content.hunger();
        let Some(nutrition) = self.state.player().rare().satiation.map(|s| s.nutrition) else {
            return;
        };
        if self.state.player().talent_mods(&content).hunger.no_bloating {
            let most = (def.states.bloated - 1).max(nutrition);
            if nutrition.saturating_add(points) > most {
                self.say(msg::health::EAT_YOUR_FILL);
            }
            if let Some(fed) = self.edit_player().satiation() {
                fed.feed(points, most);
            }
            return;
        }
        // The most there can be: the data's, more for one who holds more (Second breakfast).
        let max = (self.state.player().talent_mods(&content).hunger).capacity(def.max);
        if nutrition.saturating_add(points) > max && !keep_down {
            let o = def.overeating;
            let mut rng = draw!(self, "eat/overeat/player");
            if o.choke > 0 && rng.chance(u32::from(o.choke)) {
                // A Restore power near may undo it (`restore.rs`), or Death's debtor.
                if !self.try_restore(self.state.player, events) && !self.rise_indebted(events) {
                    self.die_of(Cause::Choked(what), self.state.time);
                }
                return;
            }
            let iron = self
                .state
                .player()
                .talent_mods(&content)
                .hunger
                .iron_stomach;
            if !iron && o.vomit > 0 && rng.chance(u32::from(o.vomit)) {
                self.vomit();
                return;
            }
            self.say(msg::health::HARD_TIME_GETTING_DOWN);
        }
        if let Some(fed) = self.edit_player().satiation() {
            fed.feed(points, max);
        }
    }

    /// Actor `id` gains `points` of nutrition at once, not from a meal (a potion of sustenance):
    /// the eat path's add, never into Bloated (no overeating, no choking), never lowering it.
    /// Returns whether it is fuller: never one that knows no hunger, as no creature does yet.
    pub(super) fn satiate(&mut self, id: ActorId, points: i32) -> bool {
        let bloated = self.content.hunger().states.bloated;
        let Some(actor) = self.state.actors.get_mut(&id) else {
            return false;
        };
        let mut edit = actor.edit(&self.content);
        let Some(fed) = edit.satiation() else {
            return false;
        };
        let before = fed.nutrition;
        fed.feed(points.max(0), (bloated - 1).max(before));
        fed.nutrition > before
    }

    /// The player vomits: what they ate does not feed them, and they are left with at most
    /// `vomit_leaves` nutrition.
    fn vomit(&mut self) {
        let leaves = self.content.hunger().vomit_leaves;
        self.say(msg::health::VOMIT);
        if let Some(fed) = self.edit_player().satiation() {
            fed.nutrition = fed.nutrition.min(leaves);
        }
        self.stat_deed(crate::content::StatDeed::Vomited);
    }

    /// `actor`, a creature that just died, leaves its corpse (if its type leaves one) on top of
    /// the pile where it fell.
    pub(in crate::world) fn leave_corpse(&mut self, actor: &Actor) {
        let content = self.content.clone();
        let Some(corpse) = crate::rot::corpse_left(&content, actor.creature, self.state.time)
        else {
            return;
        };
        let Some(level) = self.state.levels.get_mut(actor.level.as_str()) else {
            return;
        };
        let mut pile = level.objects_at(actor.pos).to_vec();
        object::add_to_pile(&mut pile, &[corpse], &content);
        level.set_pile(actor.pos, pile);
    }
}
