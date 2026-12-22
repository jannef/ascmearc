//! The ratfolk craving (`docs/dev/character.md`;
//! `data/rules/craving.toml`, `content/craving.rs`): a player of the race that craves who eats
//! the flesh of the thinking grows in power and loses themselves; and one of another race who
//! takes Surrender to hunger (the talent with `craves`) likewise from the pick on, the corpses
//! counted from it (`laws.craving_from`, [`World::surrender`]) and every count read half again
//! as far (`[surrender] scale`, [`CravingRules::at`]).
//!
//! [`World::craved`] runs from [`World::ate_flesh`](super::laws) after the eat law has counted
//! the corpse, before the corpse's own gifts and its vomit roll: one training mark into a stat
//! drawn evenly among the six (the keyed draw `craving/mark/player`, nothing said); at the first
//! corpse the craving's `first` line in place of the law's; and at each row's count its talent
//! given ([`World::bestow`]), its message said, the deed [`Deed::CravingThreshold`], the stance
//! settled up to the row's floor ([`World::settle_craving_stance`]), the softeners stripped at the
//! row that strips them ([`World::strip_softeners`]); at a row that draws, and at every
//! `[again]` past the last row, a profane gift drawn and given, and the deed
//! [`Deed::CravingGift`] ([`World::craving_draws`], each draw made once: `laws.craving_gifts`);
//! and the band's news said with the meal. A gift that is the thirteenth ever received ends the
//! character there (`bestow_gift`, `profane_taken.rs`), and the meal with them.
//!
//! What a row does later is read off the rows whose talent the player holds (a row's talent is
//! given at its count and never taken): the stance floor that [`World::set_stance`] keeps
//! ([`Actor::craving_refusal`]), the shift every fight rule reads ([`Actor::fought_as`]), and
//! Sustenance doing nothing ([`World::unshielded`]). What is saved: the stripped talents,
//! `Progress::stripped`, which no grant, pick, or gift gives back, and the draws made.

use super::alignment::Deed;
use crate::content::{
    CombatStance, Content, CravingRules, DamageTypeId, Effect, GiftTier, TalentDef, TalentId,
    data_line,
};
use crate::lang::Msg;
use crate::msg;
use crate::rng::draw;
use crate::stats::Stat;
use crate::talent::{Taken, TalentMods};
use crate::world::{Actor, StanceRefusal, World};

impl Actor {
    /// The stance the fight rules read for it: the one it holds (Neutral for a martial stance
    /// whose weapons are not in hand, `Actor::fights_in`), one step more aggressive once a row
    /// of the craving that shifts it is crossed (Defensive fights as Neutral; Aggressive and
    /// Frenzy stay). Creatures hold no craving talents: theirs is the one held.
    pub fn fought_as(&self, content: &Content) -> CombatStance {
        let held = match self.fights_in(content, self.stance) {
            true => self.stance,
            false => CombatStance::Neutral,
        };
        if self.rare().talents.is_empty() {
            return held;
        }
        if (content.craving()).stance_shift(content, &self.rare().talents) {
            held.more_aggressive()
        } else {
            held
        }
    }

    /// Why the craving's floor forbids it `stance`, if it does: one calmer than the floor (a
    /// martial stance ranks as Neutral), and any change at all once the floor is the aggressive
    /// stance (`+` and `-` only say so). The stance menu's check (`stance_menu.rs`).
    pub(in crate::world) fn craving_refusal(
        &self,
        content: &Content,
        stance: CombatStance,
    ) -> Option<StanceRefusal> {
        let floor = (content.craving()).stance_floor(content, &self.rare().talents)?;
        match floor {
            CombatStance::Aggressive => Some(StanceRefusal::OneWay),
            _ if calmer(stance, floor) => Some(StanceRefusal::Craving),
            _ => None,
        }
    }

    /// The damage types its talents make it immune to (the craving's `immune`).
    pub(in crate::world) fn talent_immune_kinds(&self, content: &Content) -> Vec<DamageTypeId> {
        if self.rare().talents.is_empty() {
            return Vec::new();
        }
        self.talent_mods(content).vigour.immune_kinds.clone()
    }
}

impl World {
    /// Whether the player craves: their race is the craving's, or they surrendered to it.
    pub(crate) fn craves(&self) -> bool {
        let race = (self.state.character.as_ref()).map(|c| c.spec.race.as_str());
        let surrendered = self.state.progress.laws.craving_from.is_some();
        surrendered || race == Some(self.content.craving().race.as_str())
    }

    /// The player's craving count with `eaten` sapient corpses eaten (those since the pick, for
    /// one who surrendered), and the scale the craving's counts are read at for them.
    fn craving_count(&self, rules: &CravingRules, eaten: u32) -> (u32, u32) {
        match self.state.progress.laws.craving_from {
            Some(from) => (eaten.saturating_sub(from), rules.surrender_scale()),
            None => (eaten, crate::content::CRAVING_UNSCALED),
        }
    }

    /// How many of the craving's rows the player has crossed; `None` while they do not crave
    /// (the `progress` dump's laws row).
    pub fn craving_crossed(&self) -> Option<usize> {
        if !self.craves() {
            return None;
        }
        let rules = self.content.craving();
        let (count, scale) = self.craving_count(rules, self.state.progress.laws.eaten);
        Some(rules.crossed_by(count, scale))
    }

    /// The player took `def`: if it is the one with `craves` (Surrender to hunger) and they do
    /// not crave yet, the craving counts from the corpses eaten now.
    pub(in crate::world) fn surrender(&mut self, def: &TalentDef) {
        let craves = TalentMods::of(&self.content, def.effects.iter().cloned())
            .hunger
            .craves;
        if craves && !self.craves() {
            let laws = &mut self.state.progress.laws;
            laws.craving_from = Some(laws.eaten);
        }
    }

    /// The line said at Surrender to hunger's pick (`[surrender] first`).
    pub(in crate::world) fn surrender_line(&mut self) {
        let surrenders = self.content.craving().surrender.is_some();
        if surrenders {
            self.say(data_line::said(data_line::craving("surrender.first")));
        }
    }

    /// Whether the craving has drawn and the profane table has nothing left to give the player:
    /// every draw from now on finds nothing (the dump's `dry`).
    pub fn craving_dry(&self) -> bool {
        self.state.progress.laws.craving_gifts > 0
            && GiftTier::ALL.iter().all(|&t| self.gift_pool(t).0 == 0)
    }

    /// The talents the craving has taken from the player for good, in id order (the dump).
    pub fn stripped(&self) -> impl Iterator<Item = &str> {
        self.state.progress.stripped.iter().map(String::as_str)
    }

    /// The calmest stance the player may hold, if a row crossed sets one.
    pub(in crate::world) fn stance_floor(&self) -> Option<CombatStance> {
        let rules = self.content.craving();
        rules.stance_floor(&self.content, &self.state.player().rare().talents)
    }

    /// Whether the player's hunger softeners are stripped: worn Sustenance and a template's
    /// softening do nothing for them ([`World::hunger_percent`]).
    pub(in crate::world) fn unshielded(&self) -> bool {
        (self.content.craving()).unshielded(&self.content, &self.state.player().rare().talents)
    }

    /// The player, who has now eaten `eaten` sapient corpses, ate one more (module docs).
    /// Whether the craving said the first line, in place of the law's.
    pub(in crate::world) fn craved(&mut self, eaten: u32) -> bool {
        if !self.craves() {
            return false;
        }
        let content = self.content.clone();
        let rules = content.craving();
        // One who surrendered heard the pick's line, not `first`; the law's they heard long ago.
        let first = eaten == 1 && self.state.progress.laws.craving_from.is_none();
        let (count, scale) = self.craving_count(rules, eaten);
        let stat = Stat::ALL[draw!(self, "craving/mark/player").index(Stat::ALL.len())];
        self.gain_stat_marks(stat, u32::from(rules.mark));
        if first {
            self.say(data_line::said(data_line::craving("first")));
        }
        let book = content.talents();
        let mut crossed = false;
        for row in (rules.thresholds.iter()).filter(|t| CravingRules::at(t.eaten, scale) == count) {
            let id = &book.get(row.talent).id;
            if self.state.player().rare().talents.has(id) {
                continue;
            }
            crossed = true;
            self.bestow(self.state.player, id, None);
            self.say(data_line::said(data_line::craving_threshold(
                &content, row.talent,
            )));
            self.player_did(Deed::CravingThreshold);
            self.settle_craving_stance();
            if row.strip_softeners {
                self.strip_softeners();
            }
        }
        let drew = self.craving_draws(count, scale);
        // The Profane took them (`profane_taken.rs`): the meal ends with them.
        if self.state.death.is_some() {
            return first;
        }
        if crossed || drew {
            // The band crossed, said with the meal, before the hunger news.
            self.say_news();
        }
        first
    }

    /// The profane draws due at `count` corpses, read at `scale` ([`CravingRules::draws_at`], each made once:
    /// `laws.craving_gifts` counts them): `[again]`'s message, then each draw ([`World::draw_gift`])
    /// given ([`World::bestow_gift`], which may end the character, `profane_taken.rs`) and the
    /// deed [`Deed::CravingGift`], or "Nothing more of it will take in you." and no deed.
    /// Whether any draw was made.
    fn craving_draws(&mut self, count: u32, scale: u32) -> bool {
        let content = self.content.clone();
        let rules = content.craving();
        let Some(rolls) = rules.draws_at(count, scale) else {
            return false;
        };
        let made = u32::from(self.state.progress.laws.craving_gifts);
        let due = rules.draws_by(count, scale).saturating_sub(made);
        if due == 0 {
            return false;
        }
        if !(rules.thresholds.iter()).any(|t| CravingRules::at(t.eaten, scale) == count)
            && rules.again.is_some()
        {
            self.say(data_line::said(data_line::craving("again.message")));
        }
        for _ in 0..due.min(u32::from(rolls.rolls)) {
            let laws = &mut self.state.progress.laws;
            laws.craving_gifts = laws.craving_gifts.saturating_add(1);
            match self.draw_gift(rolls) {
                Some(gift) => {
                    if self.bestow_gift(gift) && self.state.death.is_none() {
                        self.player_did(Deed::CravingGift);
                    }
                }
                None => self.say(msg::character::NOTHING_MORE_TAKES),
            }
            if self.state.death.is_some() {
                break;
            }
        }
        true
    }

    /// A row raised the floor above the stance held: the stance is put at the floor, and the
    /// player told (in place of a refusal). A frenzy is above every floor and stays.
    fn settle_craving_stance(&mut self) {
        let Some(floor) = self.stance_floor() else {
            return;
        };
        if !calmer(self.state.player().stance, floor) {
            return;
        }
        self.player_mut().stance = floor;
        self.say(match floor {
            CombatStance::Defensive => msg::character::CANNOT_BRING_YOURSELF_TO_COWER,
            CombatStance::Neutral => msg::character::CANNOT_BRING_YOURSELF_TO_HOLD_BACK,
            _ => msg::character::ONE_WAY_NOW,
        });
    }

    /// What the templates the player holds slow their hunger by (a percent, 0 or less): what
    /// they are, never stripped, but it counts for nothing once [`World::unshielded`].
    pub(in crate::world) fn template_shield(&self) -> i32 {
        let content = &self.content;
        let book = content.talents();
        (self.state.player().rare().talents.iter())
            .filter_map(|t| content.templates().template(book.id(&t.id)?))
            .map(|t| TalentMods::of(content, book.get(t.talent).effects.iter().cloned()))
            .map(|mods| mods.hunger.hunger_percent.min(0))
            .sum()
    }

    /// Takes every hunger softener the player holds from them for good (in the order held), but
    /// a template: out of their talents and boons, its id into `Progress::stripped`, a line for
    /// each; then, if any went, a template softened, or Sustenance is worn, that nothing shields
    /// them any more.
    fn strip_softeners(&mut self) {
        let content = self.content.clone();
        let book = content.talents();
        let softeners: Vec<(String, TalentId)> = (self.state.player().rare().talents.iter())
            .filter_map(|t| book.id(&t.id))
            .filter(|&t| content.templates().template(t).is_none())
            .filter(|&t| {
                TalentMods::of(&content, book.get(t).effects.iter().cloned())
                    .hunger
                    .softens()
            })
            .map(|t| (book.get(t).id.clone(), t))
            .collect();
        for (id, talent) in &softeners {
            let me = self.player_mut();
            me.forget_talent(&content, id);
            me.rare_mut().boons.retain(|b: &Taken| &b.id != id);
            self.state.progress.stripped.insert(id.clone());
            let name = content.talent_phrase(*talent);
            self.say(Msg::new(msg::character::CRAVING_TAKES).role("talent", name));
        }
        let sustained = self.state.player().mods().get(Effect::Hunger) > 0;
        if !softeners.is_empty() || sustained || self.template_shield() < 0 {
            self.say(msg::character::NOTHING_SHIELDS_YOU);
        }
    }
}

/// Whether `stance` is calmer than `floor` (further toward the coward among the chosen ones, a
/// martial stance ranked as Neutral); the frenzy is calmer than nothing.
fn calmer(stance: CombatStance, floor: CombatStance) -> bool {
    let rank = |s: CombatStance| (CombatStance::CHOSEN.iter()).position(|&c| c == s.stepped());
    match (rank(stance), rank(floor)) {
        (Some(s), Some(f)) => s < f,
        _ => false,
    }
}
