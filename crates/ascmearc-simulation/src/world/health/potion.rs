//! Drinking potions, whoever drinks ([`Plan::Drink`]): the player by the Consume command's action,
//! [`Action::Eat`], for a stack with a `drink` table ([`World::eat`]); a creature by its own choice
//! of what it carries (`world/creatures/draught.rs`).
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
//! - **A creature's drink** does the same to its body. The player who sees it is told that it
//!   drinks, and what then shows: wounds that close, a status by the word it shows by, a drinker
//!   gone. What shows tells the potion's type too ("It was a potion of healing."); what does not
//!   (mana, an elixir, a drink that did nothing) teaches nothing, nor does one drunk unseen. A
//!   drink makes no sound.
//! - **What does nothing to a creature yet** says so at its place in `World::draught_works`:
//!   nourishment, another race, a gamble; and it earns no marks.
//!
//! [`Action::Eat`]: crate::action::Action::Eat
//! [`Draught`]: crate::content::Draught
//! [`Plan::Drink`]: crate::world::turn::plan::Plan::Drink

use super::object_phrase;
use crate::action::{Event, Meal};
use crate::content::{
    ActionKind, Cleansing, Content, Draught, Effect, LevelKind, StatUse, StatusId, Trait,
};
use crate::dice::Dice;
use crate::lang::{Arg, Msg, Phrase};
use crate::msg;
use crate::rng::draw;
use crate::talent::TalentMods;
use crate::world::{Actor, ActorId, World};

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
pub(in crate::world) const RESTORE: Cleansing = Cleansing {
    mends: true,
    restores: true,
};

impl World {
    /// Actor `by` drinks a potion lying where `meal` says (module docs). Returns the price: a
    /// drink's.
    pub(in crate::world) fn drink_potion(
        &mut self,
        by: ActorId,
        meal: Meal,
        events: &mut Vec<Event>,
    ) -> i64 {
        let content = self.content.clone();
        let price = self.price_of(by, ActionKind::Drink);
        let me = &self.state.actors[&by];
        let stack = match meal {
            Meal::Pack(i) => me.inventory.get(i),
            Meal::Floor(i) => self.state.current().objects_at(me.pos).get(i),
        };
        let Some((stack, drink)) =
            stack.and_then(|s| Some((s.clone(), content.object(s.object).drink.as_ref()?)))
        else {
            return price;
        };
        let own = by == self.state.player;
        // Named before it drinks: it may be gone after.
        let seen = self.seen_phrase(me).filter(|_| !own);
        let inert = me.talent_mods(&content).magic.potions_inert;
        let title = self.lore().title_phrase(&stack);
        let kept = self.take_draught(by, meal);
        if own {
            self.say(Msg::new(msg::health::DRINK).role("what", title));
        } else if let Some(who) = &seen {
            let line = Msg::new(msg::health::DRINKS).role("who", who.clone());
            self.say(line.role("what", title));
        }
        if inert {
            if own {
                self.say(msg::health::POTION_INERT);
            }
            return price;
        }
        let what = object_phrase(&content, stack.object).count(1);
        if own && self.learn_scroll(stack.object) {
            self.say(Msg::new(msg::health::IT_IS).role("what", what.clone()));
        }
        let shown = self.draught_works(by, seen, &drink.does, events);
        if shown && self.learn_scroll(stack.object) {
            self.say(Msg::new(msg::health::IT_WAS).role("what", what));
        }
        // Marks are the player's training (`stat_training.rs`).
        if own {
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
        }
        price
    }

    /// What drinking a potion that `does` this does to actor `by` (module docs). Whether the
    /// player, who sees the creature as `seen`, saw it work; their own they always feel.
    fn draught_works(
        &mut self,
        by: ActorId,
        seen: Option<Phrase>,
        does: &Draught,
        events: &mut Vec<Event>,
    ) -> bool {
        let own = by == self.state.player;
        let key = self.state.actors.key(by);
        match does {
            Draught::Heal { dice, cures } => {
                self.healing_draught((by, by), seen, (dice, cures), events)
            }
            Draught::Cure { cures, diseases } => {
                let from = events.len();
                let shown = self.draught_cures(by, cures, events);
                if *diseases {
                    let all: Vec<_> = (self.state.actors[&by].rare().diseases.iter())
                        .map(|i| i.disease)
                        .collect();
                    for disease in all {
                        self.end_disease(by, disease, events);
                    }
                }
                if own && events.len() == from {
                    self.say(msg::health::FEEL_CLEANSED);
                }
                shown
            }
            Draught::Mana { dice } => {
                let points = dice.roll(&mut draw!(self, "potion/mana/{key}")).max(0);
                let points = self.potion_gives(by, points);
                let Some(me) = self.state.actors.get_mut(&by) else {
                    return false;
                };
                let before = me.mana;
                me.mana = (me.mana.saturating_add(points))
                    .min(me.max_mana())
                    .max(me.mana);
                let gained = me.mana > before;
                if own {
                    self.say(if gained {
                        msg::health::MIND_CLEARS
                    } else {
                        msg::health::MIND_FEELS_CLEAR
                    });
                }
                false
            }
            &Draught::Elixir {
                stat,
                points,
                potential,
            } => {
                self.drink_elixir(by, (stat, points, potential));
                false
            }
            Draught::Harm {
                dice,
                status,
                difficulty,
            } => {
                let degrees = dice.roll(&mut draw!(self, "potion/harm/{key}"));
                if own {
                    self.say(msg::health::TASTES_FOUL);
                }
                let Ok(degrees @ 1..) = u16::try_from(degrees) else {
                    return false;
                };
                // Fear (nightmares) by the fear rule (`fear.rs`).
                let fear = self.fear_of("drink", (*status, degrees), *difficulty, false);
                let had = self.degrees_of(by, *status).is_some();
                self.lay_status(None, by, (*status, degrees), fear, events);
                !had && self.shows_status(by, seen, *status)
            }
            Draught::Boost { .. }
            | Draught::Vision { .. }
            | Draught::Haste { .. }
            | Draught::Resistance { .. }
            | Draught::Status { .. } => does.lends().is_some_and(|(status, degrees)| {
                let degrees = self.potion_gives(by, degrees);
                self.lend(by, seen, (status, degrees), events)
            }),
            &Draught::Nourish { satiation } => {
                // No creature hungers yet (`hunger.rs`): it does nothing for one.
                let fuller = self.satiate(by, self.potion_gives(by, satiation));
                if own {
                    self.say(if fuller {
                        msg::health::FILLS_YOU
                    } else {
                        msg::health::NO_FULLER
                    });
                }
                false
            }
            Draught::Restore => {
                if !self.restore(by, RESTORE, events) && own {
                    self.say(msg::health::FEEL_WHOLE);
                }
                false
            }
            Draught::Blink => self.blink_draught(by, seen, events),
            // A creature's body is its type's, not a race's to change (`polymorph.rs`), and the
            // outcomes of a table befall the player alone (`outcome.rs`).
            Draught::Polymorph | Draught::Gamble { .. } if !own => false,
            Draught::Polymorph => {
                self.polymorph("potion");
                false
            }
            Draught::Gamble { outcomes } => {
                self.gamble(outcomes, events);
                false
            }
        }
    }

    /// What a potion worth `points` (of anything it gives) is worth to actor `id`: a talent's
    /// percent more (`MagicMods::potions_percent`; Forgetful draught).
    pub(super) fn potion_gives<N>(&self, id: ActorId, points: N) -> N
    where
        N: Copy + TryInto<u64> + TryFrom<u64>,
    {
        let more = (self.state.actors.get(&id))
            .map_or(0, |a| a.talent_mods(&self.content).magic.potions_percent);
        (points.try_into().ok())
            .and_then(|worth| N::try_from(TalentMods::scaled(worth, more)).ok())
            .unwrap_or(points)
    }

    /// A healing potion's `dice` and `cures` do their work on actor `id`, who drank it or whom
    /// `by` threw it at (`flask.rs`): a heal by magic (`magic_heal.rs`), so bleeding stops too and
    /// an undead is seared, and cured of nothing. Whether the player saw it work on the creature
    /// they see as `seen`.
    pub(super) fn healing_draught(
        &mut self,
        (by, id): (ActorId, ActorId),
        seen: Option<Phrase>,
        (dice, cures): (&Dice, &[String]),
        events: &mut Vec<Event>,
    ) -> bool {
        let key = self.state.actors.key(id);
        let points = dice.roll(&mut draw!(self, "potion/heal/{key}")).max(0);
        let points = self.potion_gives(id, points);
        let hp = |w: &Self| w.state.actors.get(&id).map(|a| a.hp);
        let (wounds, before) = (self.healing_wounds(id), hp(self));
        let healed = self.heal_by_magic((by, id), points, events) > 0;
        if wounds {
            return seen.is_some() && hp(self) != before;
        }
        if id == self.state.player {
            self.say(if healed {
                msg::health::WOUNDS_CLOSE_YOU
            } else {
                msg::health::FEEL_HEALTHY
            });
        }
        let better = seen.filter(|_| healed);
        let shown = better.is_some();
        if let Some(who) = better {
            self.say(Msg::new(msg::creatures::LOOKS_BETTER).role("who", who));
        }
        self.draught_cures(id, cures, events) || shown
    }

    /// A draught cures actor `by` by each of `cures`. Whether the player saw it rid of
    /// something.
    fn draught_cures(&mut self, by: ActorId, cures: &[String], events: &mut Vec<Event>) -> bool {
        let mut shown = false;
        for means in cures {
            let ended = self.cured_by(by, means);
            self.cure(by, means, events);
            shown |= self.say_rid_of(by, &ended);
        }
        shown
    }

    /// The degrees of `status` actor `id` has, if it has it.
    fn degrees_of(&self, id: ActorId, status: StatusId) -> Option<u16> {
        let actor = self.state.actors.get(&id)?;
        actor.effects.get(status).map(|e| e.severity)
    }

    /// The player who sees creature `by` as `seen` is told that `status`, just begun, shows on it:
    /// by its word, or, Invisible, by its being gone. Whether they were.
    fn shows_status(&mut self, by: ActorId, seen: Option<Phrase>, status: StatusId) -> bool {
        let Some(who) = seen.filter(|_| self.degrees_of(by, status).is_some()) else {
            return false;
        };
        let line = if let Some(word) = self.content.seen_phrase(status) {
            Msg::new(msg::health::IS_STATUS).role("status", word)
        } else if self.has_trait(by, Trait::Invisible)
            && !self.has_trait(self.state.player, Trait::SeesInvisible)
        {
            Msg::new(msg::magic::VANISHES)
        } else {
            return false;
        };
        self.say(line.role("who", who));
        true
    }

    /// A potion's status for a while (a boost, a vision, a haste, a resistance, a status):
    /// `severity` degrees of `status` on actor `by`. The player's start line is the action's
    /// event when it begins; when it only grows stronger the line is said here, and when nothing
    /// changes, that. Whether it showed on a creature the player sees as `seen`.
    fn lend(
        &mut self,
        by: ActorId,
        seen: Option<Phrase>,
        (status, severity): (StatusId, u16),
        events: &mut Vec<Event>,
    ) -> bool {
        let before = self.degrees_of(by, status);
        self.afflict(by, status, severity, None, events);
        let after = self.degrees_of(by, status);
        if by != self.state.player {
            return before.is_none() && self.shows_status(by, seen, status);
        }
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
        false
    }

    /// A potion of blinking: actor `by` is teleported at once to a cell of the level
    /// ([`World::teleport_away`]). Not on the overworld, a map of the land. Whether the player
    /// saw a creature, `seen` where it stood, go.
    fn blink_draught(
        &mut self,
        by: ActorId,
        seen: Option<Phrase>,
        events: &mut Vec<Event>,
    ) -> bool {
        let own = by == self.state.player;
        if self.state.current().kind() == LevelKind::Overworld {
            if own {
                self.say(msg::health::LAND_LURCHES);
            }
            return false;
        }
        let here = self.state.actors[&by].pos;
        if !self.teleport_away(by, events) {
            return false;
        }
        let stays = (self.state.actors.get(&by)).is_some_and(|a| a.pos == here);
        if own {
            self.say(if stays {
                msg::health::LURCH_STAY
            } else {
                msg::health::BLINK_ELSEWHERE
            });
            return false;
        }
        let Some(who) = seen.filter(|_| !stays) else {
            return false;
        };
        self.say(Msg::new(msg::magic::VANISHES).role("who", who));
        true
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

    /// Takes one potion from where `meal` says: from actor `by`'s pack (the last empties its
    /// stack, and what was worn follows its letters) or the pile at its feet. Returns whether it
    /// was kept instead ([`Actor::potion_kept`]; a draw, `potion/kept/{key}`, only above 0).
    fn take_draught(&mut self, by: ActorId, meal: Meal) -> bool {
        let me = &self.state.actors[&by];
        let (keep, here) = (me.potion_kept(&self.content), me.pos);
        let key = self.state.actors.key(by);
        if keep > 0 && draw!(self, "potion/kept/{key}").chance(u32::from(keep)) {
            return true;
        }
        match meal {
            Meal::Pack(i) => self.spend_one(by, Some(i)),
            Meal::Floor(i) => {
                let level = self.state.current_mut();
                let mut pile = level.objects_at(here).to_vec();
                pile[i].count -= 1;
                if pile[i].count == 0 {
                    pile.remove(i);
                }
                level.set_pile(here, pile);
            }
        }
        false
    }
}
