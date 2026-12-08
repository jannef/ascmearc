//! The merchant's investment (Invest; #1407, #3041, #3101).
//!
//! A character with the Invest class ability (`FortuneMods::invest`, the merchant's from level 1)
//! may put gold to work with the business partner: whoever speaks a dialogue with
//! `[dialogue.partner]` words (Factor Wulfrun, in Cēaptūn), while `data/rules/invest.toml` is in
//! the game. Anyone else chats with the partner as with anyone, and is offered no deal.
//!
//! - **Chatting** ([`World::partner_chat`], one line in `talk.rs::chat`): the opening line chat
//!   would say (a greeting, a cold one, or a one-liner: `talk.rs::opening`), then what the stake
//!   is worth in whole gold (`worth`), or that there is none (`idle`); it takes `chat`'s time and
//!   trains as `chat` does (a first chat as a greeting too), and
//!   opens the dialogue screen on the partner's topics.
//! - **The topics** ([`World::invest_topics`], one line in `talk.rs::topics`): `invest_<n>` for
//!   each of `data/rules/invest.toml`'s `steps` the player carries the gold for, and `invest_all`;
//!   `withdraw_<n>` for each step the stake is worth, and `withdraw_all`. Asking one
//!   ([`World::ask_invest`], one line in `talk.rs::ask`) takes `chat`'s time: the gold goes in
//!   less the fee (`fees.invest` percent, rounded up), or comes out less its fee (`fees.withdraw`)
//!   into the pack, set down at the player's feet what would overload them. Any amount is taken
//!   by its id (`ask:E:invest_250`); more than the player has, or than the stake is worth, is
//!   refused with no time.
//! - **The week** ([`World::tick_fund`], one line in `World::apply` after the action's time has
//!   passed, so a long rest or a journey catches up every week gone): each game week (seven days
//!   from the epoch) begun since the last one the stake took changes by `week.base` plus the
//!   bonus plus `week.dice` basis points, drawn from the week's own stream `invest/<week>`, so
//!   nothing else moves and the result does not depend on when it is worked out. The stake is
//!   kept in hundredths of a coin, so small stakes grow too.
//! - **The bonus** ([`World::invest_bonus`]): `bonus.quest` per quest of the partner's town's
//!   people completed (each quest once; the town whose `people` name the partner,
//!   `Content::town_of`), plus the partner's own `bonus` (its `[dialogue.partner]` words) for each
//!   quest it names completed (Fire in the deep). Derived from the quest records, never saved.
//! - **The partner's death** ([`World::partner_dies`], one line in `fight.rs::dies`): the stake
//!   is lost with them.
//!
//! Saved and hashed: [`WorldState::fund`](crate::world::WorldState), left out while nothing was ever
//! put in, so other runs hash as before.

use crate::action::Event;
use crate::content::{ActionKind, DialogueId, InvestRules, PartnerWords, StatUse, TownDef};
use crate::lang::Msg;
use crate::msg;
use crate::object::Stack;
use crate::rng::Rng;
use crate::time::DAY;
use crate::world::{ActorId, Spent, TopicName, TopicView, World};
use serde::{Deserialize, Serialize};

/// A game week in seconds.
pub const WEEK: u64 = 7 * DAY;

/// Hundredths of a coin in a coin.
const CENTS: u64 = 100;

/// A basis point's divisor: 10 000 basis points are the whole.
const WHOLE: i128 = 10_000;

/// The player's stake with the partner.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Fund {
    /// What it is worth, in hundredths of a gold coin.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub cents: u64,
    /// The last week (since the epoch) whose return it took.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub week: u64,
}

fn is_zero(n: &u64) -> bool {
    *n == 0
}

impl Fund {
    pub fn is_empty(&self) -> bool {
        self.cents == 0 && self.week == 0
    }

    /// What it is worth in whole coins.
    pub fn gold(&self) -> u32 {
        u32::try_from(self.cents / CENTS).unwrap_or(u32::MAX)
    }
}

/// A topic's amount: a number of coins, or everything.
enum Amount {
    All,
    Gold(u32),
}

/// Topic `topic` as a deal: put in (`true`) or taken out, and how much. `None` for any other.
fn deal(topic: &str) -> Option<(bool, Amount)> {
    let (put, amount) = match (
        topic.strip_prefix("invest_"),
        topic.strip_prefix("withdraw_"),
    ) {
        (Some(amount), _) => (true, amount),
        (_, Some(amount)) => (false, amount),
        _ => return None,
    };
    let amount = match amount {
        "all" => Amount::All,
        n => Amount::Gold(n.parse().ok().filter(|&n| n > 0)?),
    };
    Some((put, amount))
}

/// The stake `cents` after a week's return of `bp` basis points (never below nothing).
pub(crate) fn grown(cents: u64, bp: i32) -> u64 {
    let factor = (WHOLE + i128::from(bp)).max(0);
    u64::try_from(i128::from(cents) * factor / WHOLE).unwrap_or(u64::MAX)
}

/// The return of week `week` with the bonus `bonus`, in basis points: the base, the bonus, and
/// the week's roll from its own stream.
pub(crate) fn week_return(rules: &InvestRules, seed: u64, week: u64, bonus: i32) -> i32 {
    let mut rng = Rng::stream(seed, &format!("invest/{week}"));
    rules.base + bonus + rules.dice.roll(&mut rng)
}

impl World {
    /// The words of a business partner, if dialogue `d` is one's.
    fn partner_words(&self, d: DialogueId) -> Option<&PartnerWords> {
        self.content.dialogue(d).partner.as_ref()
    }

    /// Whether the player deals with the business partner: the merchant's Invest, and the rules
    /// (#3101: the merchant's own).
    fn invests(&self) -> bool {
        self.content.invest().is_some()
            && (self.state.player().talent_mods(&self.content))
                .fortune
                .invest
    }

    /// The words of a business partner the player deals with, if dialogue `d` is one's.
    fn dealing_words(&self, d: DialogueId) -> Option<&PartnerWords> {
        self.partner_words(d).filter(|_| self.invests())
    }

    /// The business partner's town and words: the first dialogue with partner words whose
    /// speaker is one of a town's people.
    fn partner_town(&self) -> Option<(&TownDef, &PartnerWords)> {
        (self.content.dialogues().iter().enumerate()).find_map(|(i, d)| {
            let words = d.partner.as_ref()?;
            let town = self.content.town_of(DialogueId(u16::try_from(i).ok()?))?;
            Some((town, words))
        })
    }

    /// The weekly bonus, in basis points, the player's quests earn (the module docs).
    pub fn invest_bonus(&self) -> i32 {
        let Some(rules) = self.content.invest() else {
            return 0;
        };
        let Some((town, partner)) = self.partner_town() else {
            return 0;
        };
        let done = (self.state.quests.records.iter()).filter(|(_, r)| r.completed > 0);
        let mut bonus = 0i32;
        for (id, _) in done {
            let of_town = (self.content.quest_id(id))
                .map(|q| self.content.quest(q).giver)
                .and_then(|giver| self.content.town_of(giver))
                .is_some_and(|t| t == town);
            if of_town {
                bonus = bonus.saturating_add(rules.per_quest);
            }
            bonus = bonus.saturating_add(partner.bonus.get(id).copied().unwrap_or(0));
        }
        bonus
    }

    /// Every week begun since the stake last took its return takes it now (the module docs).
    pub(in crate::world) fn tick_fund(&mut self) {
        let now = self.state.time.seconds() / WEEK;
        if self.state.fund.cents == 0 || self.state.fund.week >= now {
            return;
        }
        let Some(rules) = self.content.invest().cloned() else {
            return;
        };
        let bonus = self.invest_bonus();
        let seed = self.state.seed;
        let fund = &mut self.state.fund;
        while fund.week < now && fund.cents > 0 {
            fund.week += 1;
            fund.cents = grown(fund.cents, week_return(&rules, seed, fund.week, bonus));
        }
        fund.week = now;
    }

    /// The partner's topics (the module docs); none for anyone else, nor for a player who does
    /// not invest.
    pub(in crate::world) fn invest_topics(&self, dialogue: DialogueId) -> Vec<TopicView> {
        let (Some(_), Some(rules)) = (self.dealing_words(dialogue), self.content.invest()) else {
            return Vec::new();
        };
        let topic = |id: String, name: TopicName| TopicView {
            id,
            name,
            price: None,
            items: None,
            ware: None,
        };
        let gold = self.gold_carried();
        let worth = self.state.fund.gold();
        let mut topics = Vec::new();
        for &step in rules.steps.iter().filter(|&&s| s <= gold) {
            topics.push(topic(format!("invest_{step}"), TopicName::Invest(step)));
        }
        if gold > 0 {
            topics.push(topic("invest_all".into(), TopicName::InvestAll(gold)));
        }
        for &step in rules.steps.iter().filter(|&&s| s <= worth) {
            topics.push(topic(format!("withdraw_{step}"), TopicName::Withdraw(step)));
        }
        if worth > 0 {
            topics.push(topic("withdraw_all".into(), TopicName::WithdrawAll(worth)));
        }
        topics
    }

    /// The gold coins the player carries.
    fn gold_carried(&self) -> u32 {
        crate::wealth::currency(&self.content).map_or(0, |c| {
            crate::world::people::shop::count_of(&self.state.player().inventory, c)
        })
    }

    /// Chats with creature `id`, who speaks `dialogue`, if it is a business partner: a
    /// one-liner and what the stake is worth (the module docs). `None` for anyone else, and for a
    /// player who does not invest, whom the partner chats with as anyone does.
    pub(in crate::world) fn partner_chat(
        &mut self,
        id: ActorId,
        dialogue: DialogueId,
        events: &mut Vec<Event>,
    ) -> Option<Spent> {
        let words = self.dealing_words(dialogue)?.clone();
        let worth = match self.state.fund.gold() {
            0 => self.said(id, &words.idle),
            gold => self.said(id, &words.worth).with("gold", i64::from(gold)),
        };
        let met = self.state.actors[&id].rare().talk.met;
        let line = self.opening(id, dialogue);
        self.answer(id, vec![line, worth], None, events);
        self.train_stat(StatUse::Chat);
        if !met {
            self.train_stat(StatUse::Greeted);
        }
        Some(Spent::Turn(
            self.price_of(self.state.player, ActionKind::Chat),
        ))
    }

    /// Asks creature `id`, whose dialogue is `dialogue`, for deal `topic`: puts gold in or takes
    /// it out (the module docs). `None` when it is no partner's deal.
    pub(in crate::world) fn ask_invest(
        &mut self,
        id: ActorId,
        dialogue: DialogueId,
        topic: &str,
        events: &mut Vec<Event>,
    ) -> Option<Spent> {
        let words = self.dealing_words(dialogue)?.clone();
        let (put, amount) = deal(topic)?;
        let rules = self.content.invest()?.clone();
        let (gold, fee) = if put {
            let carried = self.gold_carried();
            let gold = match amount {
                Amount::All => carried,
                Amount::Gold(n) => n,
            };
            if gold == 0 || gold > carried {
                self.say(msg::classes::NOT_CARRYING_THAT_MUCH_GOLD);
                return Some(Spent::Nothing);
            }
            let fee = InvestRules::fee(gold, rules.fee_in);
            self.put_in(gold, fee);
            self.say(Msg::new(msg::classes::HAND_OVER_GOLD).role("gold", i64::from(gold)));
            (gold, fee)
        } else {
            let worth = self.state.fund.gold();
            let gold = match amount {
                Amount::All => worth,
                Amount::Gold(n) => n,
            };
            if gold == 0 || gold > worth {
                self.say(msg::classes::STAKE_NOT_WORTH_THAT_MUCH);
                return Some(Spent::Nothing);
            }
            let fee = InvestRules::fee(gold, rules.fee_out);
            self.take_out(gold, fee);
            (gold, fee)
        };
        let said = if put {
            &words.invested
        } else {
            &words.withdrawn
        };
        let line = (self.said(id, said).with("gold", i64::from(gold))).with("fee", i64::from(fee));
        self.answer(id, line, Some(topic.to_string()), events);
        self.train_stat(StatUse::Chat);
        Some(Spent::Turn(
            self.price_of(self.state.player, ActionKind::Chat),
        ))
    }

    /// `gold` coins from the pack into the stake, `fee` of them kept by the partner. A stake
    /// started afresh takes its first return when the next week begins.
    fn put_in(&mut self, gold: u32, fee: u32) {
        let Some(coin) = crate::wealth::currency(&self.content) else {
            return;
        };
        let player = self.player_mut();
        let gone = crate::world::people::shop::take(&mut player.inventory, coin, gold);
        player.equipment.after_removal(&gone);
        let now = self.state.time.seconds() / WEEK;
        let fund = &mut self.state.fund;
        if fund.cents == 0 {
            fund.week = now;
        }
        fund.cents = (fund.cents).saturating_add(u64::from(gold - fee) * CENTS);
    }

    /// `gold` coins out of the stake, `fee` of them kept by the partner and the rest received.
    fn take_out(&mut self, gold: u32, fee: u32) {
        let fund = &mut self.state.fund;
        fund.cents = fund.cents.saturating_sub(u64::from(gold) * CENTS);
        let paid = gold - fee;
        if let Some(coin) = crate::wealth::currency(&self.content).filter(|_| paid > 0) {
            self.receive(vec![Stack::new(coin, paid)]);
        }
    }

    /// Creature `id` dies: a business partner takes the stake with them (the module docs).
    pub(in crate::world) fn partner_dies(&mut self, id: ActorId) {
        let partner = (self.state.actors.get(&id))
            .and_then(|a| self.dialogue_of(a))
            .is_some_and(|d| self.partner_words(d).is_some());
        if partner && self.state.fund.cents > 0 {
            self.state.fund.cents = 0;
            self.say(msg::classes::STAKE_LOST);
        }
    }

    /// The `progress` dump's row (dev-only): the stake in hundredths, the last week it took,
    /// and the weekly bonus, `invest 98.00 gold, week 7550,
    /// bonus 3 bp`; `None` while nothing was ever put in.
    pub fn invest_row(&self) -> Option<String> {
        let fund = &self.state.fund;
        (!fund.is_empty()).then(|| {
            format!(
                "invest {}.{:02} gold, week {}, bonus {} bp",
                fund.cents / CENTS,
                fund.cents % CENTS,
                fund.week,
                self.invest_bonus()
            )
        })
    }
}
