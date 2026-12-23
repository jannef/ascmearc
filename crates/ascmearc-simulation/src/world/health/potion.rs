//! Drinking potions: the Consume command's action, [`Action::Eat`], hands a
//! stack with a `drink` table here instead of starting a meal ([`World::eat`]).
//!
//! - **A drink** takes the `drink` action's time (one turn) and one of the stack, from the pack
//!   or the floor (in a shop, a potion drunk is bought, as food eaten is). With Thrifty drinker
//!   or worn items of the Alchemist (`potion_kept`) the potion is kept by their chance
//!   ([`Actor::potion_kept`]): one draw of the gameplay stream a drink, none while the chance
//!   is 0.
//! - **What it was**: "You drink the fizzy red potion." and, for a type the player did not know,
//!   "It is a potion of healing." Drinking identifies its type, as reading does a scroll's
//!   ([`World::learn_scroll`]).
//! - **What it does**, by its kind ([`Draught`]), each through the one path that does it: hit
//!   points back (never past the maximum) and what it cures; cures ([`World::cure`], and every
//!   disease for `diseases`); mana back; a stat raised for good (an elixir, `world/health/elixir.rs`);
//!   sickness ([`World::afflict`]); a meal's nutrition, never into Bloated (a nourish,
//!   [`World::satiate`]); the scroll of restoration's cleanse (a restore, [`World::restore`]);
//!   the drinker teleported elsewhere on the level (a blink,
//!   [`World::teleport_away`]; nothing on the overworld); one outcome of a table of
//!   `data/outcomes/` drawn and applied as a spring's drink is (a gamble, `outcome.rs`: two
//!   draws, the kind and the outcome). Dice are gameplay draws; the blink draws nothing (the
//!   trap's cell is a hash of the turn and place).
//!   A boost, a vision, a haste, or a resistance gives its status for a while
//!   ([`World::afflict`]: Fortified, Owl-eyed, Hasted, Fire-proof), which lasts as the status's
//!   `eases` says and the drinker's talents lengthen (Lasting draughts: `status_lasts`). What begins and ends of statuses and diseases is told from the action's
//!   events, as perception reports them ("You feel hale.", "The poison wears off."); a dose
//!   that only strengthens one already felt says the status's own line again, and one that
//!   changes nothing says so.
//! - **Marks**: each stat its `marks` name gets that many sure training marks (the `drank` use,
//!   [`World::train_stat_times`]; an elixir's are the `elixir` use's).
//!
//! Creatures do not drink.
//!
//! [`Action::Eat`]: crate::action::Action::Eat
//! [`Draught`]: crate::content::Draught

use super::object_phrase;
use crate::action::{Event, Meal};
use crate::content::{
    ActionKind, Cleansing, Content, Draught, Effect, LevelKind, StatUse, StatusId,
};
use crate::lang::{Arg, Msg};
use crate::msg;
use crate::object::Stack;
use crate::rng::draw;
use crate::world::{Actor, Spent, World};

impl Actor {
    /// The chance in percent a potion this actor drinks is not used up: Thrifty drinker's
    /// (`MagicMods::potion_kept`) plus the worn items' `potion_kept` (of the Alchemist,
    /// unidentified too), the sum held to the `[potion_kept]` `most` of `data/rules/tuning.toml`
    /// unless the talent alone is above it.
    pub fn potion_kept(&self, content: &Content) -> u8 {
        let talent = self.talent_mods(content).magic.potion_kept;
        let worn = self.mods().get(Effect::PotionKept).max(0);
        let most = content.tuning().potion_kept.most;
        let sum = (i32::from(talent) + worn).min(i32::from(most.max(talent)));
        u8::try_from(sum).unwrap_or(talent)
    }
}

/// What a potion of restoration cleanses: stat damage and drains both.
const RESTORE: Cleansing = Cleansing {
    mends: true,
    restores: true,
};

impl World {
    /// The player drinks one of `stack`, lying where `meal` says (module docs). Returns what it
    /// cost: always a turn.
    pub(super) fn drink_potion(
        &mut self,
        meal: Meal,
        stack: &Stack,
        events: &mut Vec<Event>,
    ) -> Spent {
        let content = self.content.clone();
        let Some(drink) = content.object(stack.object).drink.clone() else {
            return Spent::Nothing;
        };
        let price = self.price_of(self.state.player, ActionKind::Drink);
        let title = self.lore().title_phrase(stack);
        let (one, kept) = self.take_draught(meal);
        self.say(Msg::new(msg::health::DRINK).role("what", title));
        if (self.state.player().talent_mods(&content).magic).potions_inert {
            if !kept {
                self.drank_goods(meal, &one);
            }
            self.say(msg::health::POTION_INERT);
            return Spent::Turn(price);
        }
        if self.learn_scroll(stack.object) {
            let what = object_phrase(&content, stack.object).count(1);
            self.say(Msg::new(msg::health::IT_IS).role("what", what));
        }
        if !kept {
            self.drank_goods(meal, &one);
        }
        match &drink.does {
            Draught::Heal { dice, cures } => {
                let points = dice.roll(&mut draw!(self, "potion/heal/player")).max(0);
                let player = self.state.player;
                // A heal by magic (`magic_heal.rs`): bleeding stops too.
                let healed = self.heal_by_magic(player, points, events) > 0;
                if !self.healing_wounds(player) {
                    self.say(if healed {
                        msg::health::WOUNDS_CLOSE_YOU
                    } else {
                        msg::health::FEEL_HEALTHY
                    });
                }
                for cure in cures {
                    self.cure(player, cure, events);
                }
            }
            Draught::Cure { cures, diseases } => {
                let from = events.len();
                let player = self.state.player;
                for cure in cures {
                    self.cure(player, cure, events);
                }
                if *diseases {
                    let all: Vec<_> = (self.state.player().rare().diseases.iter())
                        .map(|i| i.disease)
                        .collect();
                    for disease in all {
                        self.end_disease(player, disease, events);
                    }
                }
                if events.len() == from {
                    self.say(msg::health::FEEL_CLEANSED);
                }
            }
            Draught::Mana { dice } => {
                let points = dice.roll(&mut draw!(self, "potion/mana/player")).max(0);
                let max = self.state.player().max_mana();
                let me = self.player_mut();
                let before = me.mana;
                me.mana = me.mana.saturating_add(points).min(max).max(me.mana);
                let gained = me.mana > before;
                self.say(if gained {
                    msg::health::MIND_CLEARS
                } else {
                    msg::health::MIND_FEELS_CLEAR
                });
            }
            &Draught::Elixir {
                stat,
                points,
                potential,
            } => self.drink_elixir(stat, points, potential),
            Draught::Harm {
                dice,
                status,
                difficulty,
            } => {
                let degrees = dice.roll(&mut draw!(self, "potion/harm/player"));
                self.say(msg::health::TASTES_FOUL);
                if let Ok(degrees @ 1..) = u16::try_from(degrees) {
                    let player = self.state.player;
                    // Fear (nightmares) by the fear rule (`fear.rs`).
                    let fear = self.fear_of("drink", (*status, degrees), *difficulty, false);
                    self.lay_status(None, player, (*status, degrees), fear, events);
                }
            }
            Draught::Boost { .. }
            | Draught::Vision { .. }
            | Draught::Haste { .. }
            | Draught::Resistance { .. }
            | Draught::Status { .. } => {
                if let Some((status, severity)) = drink.does.lends() {
                    self.lend(status, severity, events);
                }
            }
            &Draught::Nourish { satiation } => {
                let fuller = self.satiate(satiation);
                self.say(if fuller {
                    msg::health::FILLS_YOU
                } else {
                    msg::health::NO_FULLER
                });
            }
            Draught::Restore => {
                if !self.restore(RESTORE, events) {
                    self.say(msg::health::FEEL_WHOLE);
                }
            }
            Draught::Blink => self.blink_draught(events),
            Draught::Polymorph => self.polymorph("potion"),
            Draught::Gamble { outcomes } => self.gamble(outcomes, events),
        }
        let used = match drink.does {
            Draught::Elixir { .. } => StatUse::Elixir,
            _ => StatUse::Drank,
        };
        for &(stat, marks) in &drink.marks {
            self.train_stat_times(used, Some(stat), marks);
        }
        if kept {
            self.say(msg::health::DRAUGHT_KEPT);
        }
        Spent::Turn(price)
    }

    /// A potion's status for a while (a boost, a vision, a haste, a resistance, a status):
    /// `severity` degrees of `status` on the player. Its start line is the action's event when
    /// it begins; when it only grows stronger the line is said here, and when nothing changes,
    /// that.
    fn lend(&mut self, status: StatusId, severity: u16, events: &mut Vec<Event>) {
        let player = self.state.player;
        let before = self.state.player().effects.get(status).map(|e| e.severity);
        self.afflict(player, status, severity, None, events);
        let after = self.state.player().effects.get(status).map(|e| e.severity);
        match (before, after) {
            (Some(was), Some(now)) if now > was => {
                let def = self.content.status(status);
                if def.start.is_some() {
                    let key = crate::content::data_line::status_start(def);
                    self.say(crate::lang::data_line(Arg::said(key)));
                }
            }
            (Some(_), _) => self.say(msg::health::NOTHING_MORE_COMES),
            _ => {}
        }
    }

    /// A potion of blinking: the player is teleported at once to a cell of the level
    /// ([`World::teleport_away`]). Not on the overworld, a map of the land.
    fn blink_draught(&mut self, events: &mut Vec<Event>) {
        if self.state.current().kind() == LevelKind::Overworld {
            self.say(msg::health::LAND_LURCHES);
            return;
        }
        let (player, here) = (self.state.player, self.player_pos());
        if !self.teleport_away(player, events) {
            return;
        }
        self.say(if self.player_pos() == here {
            msg::health::LURCH_STAY
        } else {
            msg::health::BLINK_ELSEWHERE
        });
    }

    /// A gamble: one outcome of the table `outcomes` drawn (the kind, then one of its outcomes
    /// by weight: two draws; nothing leans) and applied where the player stands, as a healing
    /// spring's drink is (`outcome.rs`).
    fn gamble(&mut self, outcomes: &str, events: &mut Vec<Event>) {
        let content = self.content.clone();
        let Some(table) = content.outcomes().get(outcomes) else {
            return;
        };
        if let Some(outcome) = self.draw_outcome(table) {
            let here = self.player_pos();
            self.befall(outcome, here, events);
        }
    }

    /// Takes one potion from where `meal` says: from the pack (the last empties its stack, and
    /// what was worn follows its letters) or the pile underfoot. Returns it, and whether it was
    /// kept instead ([`Actor::potion_kept`]; a draw, `potion/kept/player`, only above 0).
    fn take_draught(&mut self, meal: Meal) -> (Stack, bool) {
        let keep = self.state.player().potion_kept(&self.content);
        let kept = keep > 0 && draw!(self, "potion/kept/player").chance(u32::from(keep));
        match meal {
            Meal::Pack(i) => {
                let content = self.content.clone();
                let player = self.player_mut();
                let one = player.inventory[i].single();
                if !kept {
                    player.edit(&content).inventory.spend(i, 1, &content);
                }
                (one, kept)
            }
            Meal::Floor(i) => {
                let here = self.player_pos();
                let level = self.state.current_mut();
                let mut pile = level.objects_at(here).to_vec();
                let one = pile[i].single();
                if !kept {
                    pile[i].count -= 1;
                    if pile[i].count == 0 {
                        pile.remove(i);
                    }
                    level.set_pile(here, pile);
                }
                (one, kept)
            }
        }
    }
}
