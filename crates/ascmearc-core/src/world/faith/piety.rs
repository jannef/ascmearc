//! Piety's rules (#2181, `docs/dev/character.md`): what the player's god thinks of them.
//!
//! - **The score**: `Progress::piety`, a [`Piety`] per faith, saved; an
//!   entry appears the first time a god has an opinion. A score with no entry is 0, where every
//!   score starts (#2810: no class starts with a vow).
//! - **Deeds**: [`World::please`] (from `player_did`, `quest_done`) and [`World::please_kill`]
//!   (from `judge_kill`) add the deed's worth to the player's faith's score: its merged table
//!   (`content/piety.rs`: the side's base and the faith's own), linearly, stopped at the ends of
//!   the play range ([`PietyRules::moved`]). A band crossed says its line as a note.
//! - **Prayer**: an answered prayer pays its price ([`World::pay_piety`], `pray.rs`), the same
//!   way; worship (`worship.rs`) adds a little, up to its cap.
//! - **Nothing else moves it**: no time passing, no drift back toward the start (the owner,
//!   2026-11-29). The dawn only counts as a deed: under the open sky, `dawn_sky`
//!   ([`World::greet_dawn`], from `daily_stat_check`). No draw.
//! - **The standing** ([`standing_of`]): the band of the score; `heard` without the rules, or
//!   for a faith that notices nothing. Prayer reads it through `World::standing`.
//!
//! Nothing here touches the craving (`Progress::laws`, its rows and gifts): piety reads two of
//! its events as deeds and writes nothing of it.

use crate::content::{Content, CreatureId, FaithId, PietyRules, Standing, data_line};
use crate::lang::Msg;
use crate::msg;
use crate::piety::{Deed, Piety};
use crate::world::{Spent, World};
use std::collections::BTreeMap;

/// Where the player stands with `faith` by the scores `piety`: its band; `heard` without the
/// rules or for a faith that notices nothing (a missing score is 0).
pub(crate) fn standing_of(
    content: &Content,
    piety: &BTreeMap<FaithId, Piety>,
    faith: FaithId,
) -> Standing {
    let Some(rules) = content.piety() else {
        return Standing::Heard;
    };
    if rules.table(faith).is_none() {
        return Standing::Heard;
    }
    rules.standing(piety.get(&faith).map_or(0, |p| p.value()))
}

/// The key of the line Pray's description ends with while the player's standing with `faith` is
/// not `heard`: the faith's own word for it, else the band's. `None` while heard.
pub(crate) fn pray_clause(
    content: &Content,
    piety: &BTreeMap<FaithId, Piety>,
    faith: FaithId,
) -> Option<String> {
    let standing = standing_of(content, piety, faith);
    if standing == Standing::Heard {
        return None;
    }
    let def = content.faith(faith);
    let own = (def.piety.as_ref()).and_then(|p| p.words.get(standing));
    Some(match own {
        Some(_) => data_line::faith_piety(&def.id, standing),
        None => data_line::piety_band(standing, "words"),
    })
}

/// A god's opinion as the dev dumps show it: the faith, its score, its standing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PietyRow {
    pub faith: FaithId,
    pub score: i32,
    pub standing: Standing,
}

impl World {
    /// The player's score with `faith`: its entry, else 0, where every score starts (#2810: no
    /// class starts with a vow).
    fn piety_of(&self, faith: FaithId) -> Piety {
        let saved = self.state.progress.piety.get(&faith).copied();
        saved.unwrap_or(Piety::new(0))
    }

    /// The player did `deed`: their god adds its worth to its opinion (module docs).
    pub(in crate::world) fn please(&mut self, deed: Deed) {
        self.please_by(|table| table.worth(deed));
    }

    /// The player killed a creature of type `creature`, judged as `deed`: the kind's worth,
    /// each of its tags', and, for a hostile kill, each status's the player is under, summed and
    /// added once.
    pub(in crate::world) fn please_kill(&mut self, creature: CreatureId, deed: Deed) {
        let content = self.content.clone();
        let effects = self.state.player().effects.clone();
        self.please_by(|table| {
            let tagged: i32 = (table.tags.iter())
                .filter(|(t, _)| content.kind_is(creature, t))
                .map(|(_, w)| w)
                .sum();
            let under: i32 = match deed {
                Deed::KilledHostile => (table.statuses.iter())
                    .filter(|(s, _)| effects.has(**s))
                    .map(|(_, w)| w)
                    .sum(),
                _ => 0,
            };
            table.worth(deed) + tagged + under
        });
    }

    /// The player's score with `faith` now (0 without an entry).
    pub(in crate::world) fn piety_score(&self, faith: FaithId) -> i32 {
        self.piety_of(faith).value()
    }

    /// An answered prayer's price (`world/faith/pray.rs`): `price` taken off the player's score
    /// with `faith`, whole, below 0 too, stopped only at the end of the play range. Nothing for
    /// a faith that notices nothing.
    pub(super) fn pay_piety(&mut self, faith: FaithId, price: i32) {
        self.please_god(faith, |_| -price, None);
    }

    /// Adds what `worth` says the player's faith's table makes of a deed to its score.
    fn please_by(&mut self, worth: impl FnOnce(&crate::content::FaithTable) -> i32) {
        if let Some(faith) = self.state.player().rare().faith {
            self.please_god(faith, worth, None);
        }
    }

    /// Adds what `worth` says `faith`'s table makes of a deed to the player's score with it: a
    /// gain grown by the player's talents' percent (Anointed's `piety_gain`), rounded down, then
    /// never taking the score past `cap` (worship's); a loss whole.
    /// Every move of a piety score goes through this.
    pub(super) fn please_god(
        &mut self,
        faith: FaithId,
        worth: impl FnOnce(&crate::content::FaithTable) -> i32,
        cap: Option<i32>,
    ) {
        let content = self.content.clone();
        let Some(rules) = content.piety() else {
            return;
        };
        let Some(table) = rules.table(faith) else {
            return;
        };
        let mut amount = worth(table);
        if amount > 0 {
            let more = self.state.player().talent_mods(&content).faith.piety_gain;
            amount = amount.saturating_add(amount.saturating_mul(i32::from(more)) / 100);
            if let Some(cap) = cap {
                amount = amount.min(cap.saturating_sub(self.piety_of(faith).value()));
            }
        }
        if amount != 0 {
            let to = rules.moved(self.piety_of(faith), amount);
            self.set_piety(rules, faith, to);
        }
    }

    /// Writes the player's score with `faith`; a band crossed with their own faith says its
    /// line as a note: the faith's word for the band reached, else the band's `rise` or `fall`;
    /// a rise gives the gifts of the band reached and below (`gifts.rs`).
    fn set_piety(&mut self, rules: &PietyRules, faith: FaithId, to: Piety) {
        let from = self.piety_of(faith);
        self.state.progress.piety.insert(faith, to);
        if self.state.player().rare().faith != Some(faith) {
            return;
        }
        let (was, now) = (rules.standing(from.value()), rules.standing(to.value()));
        if was == now {
            return;
        }
        let def = self.content.faith(faith);
        let own = (def.piety.as_ref()).and_then(|p| p.words.get(now));
        let band = rules.band(now);
        let rise = PietyRules::rises(was, now);
        let key = match (own, if rise { &band.rise } else { &band.fall }) {
            (Some(_), _) => Some(data_line::faith_piety(&def.id, now)),
            (None, Some(_)) => Some(data_line::piety_band(
                now,
                if rise { "rise" } else { "fall" },
            )),
            (None, None) => None,
        };
        if let Some(key) = key {
            self.action.notes.push(data_line::said(key));
        }
        if rise {
            self.give_gifts(faith, now);
        }
    }

    /// The dawn (module docs): in a place under the open sky it is the `dawn_sky` deed; nothing
    /// else.
    pub(in crate::world) fn greet_dawn(&mut self) {
        if self.state.here().kind.is_sky_exposed() {
            self.please(Deed::DawnSky);
        }
    }

    /// Every god's opinion of the player, in faith order (the dev dumps; hidden in the game).
    pub fn piety_rows(&self) -> Vec<PietyRow> {
        (self.state.progress.piety.iter())
            .map(|(&faith, score)| PietyRow {
                faith,
                score: score.value(),
                standing: standing_of(&self.content, &self.state.progress.piety, faith),
            })
            .collect()
    }

    /// The dev action `piety:N` ([`crate::action::Action::SetPiety`]): the player's piety with
    /// their own faith becomes `score` (clamped to the type), with no band note, and the gifts of
    /// its band and those below are given (`gifts.rs`). Refused
    /// without a faith. Takes no time.
    pub(in crate::world) fn set_piety_dev(&mut self, score: i32) -> Spent {
        let Some(faith) = self.state.player().rare().faith else {
            self.say(msg::character::NO_FAITH_DEV);
            return Spent::Nothing;
        };
        let piety = Piety::new(score);
        self.state.progress.piety.insert(faith, piety);
        // The gifts of the band set and those below it (`gifts.rs`), so a replay reaches them.
        let reached = (self.content.piety()).map(|rules| rules.standing(piety.value()));
        if let Some(reached) = reached {
            self.give_gifts(faith, reached);
        }
        let said = Msg::new(msg::character::PIETY_DEV).role("score", i64::from(piety.value()));
        self.say(said);
        Spent::NoTime
    }
}
