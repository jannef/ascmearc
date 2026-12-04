//! The rite (`docs/dev/faith.md` "The rite"; the design `docs/design/defile.md`): one rite with
//! two names, **Consecrate** a goodly faith's (`consecrate.rs`) and **Defile** a wicked one's
//! (`defile.rs`), each the other's mirror. What the two share lives here: who holds which (a
//! talent's `side`, [`Actor::faith_side`]), the gate, the altars they take, and the minute's
//! work.
//!
//! **The gate** (the design §3): the rite is answered only while the player's god holds them at
//! `[rite] standing` or better (`data/prayer.toml`; Heard, piety 0 or more). Below it, or with no
//! faith, it is used and does nothing: the faith's `unheard` words, a cast's time, no mana. No
//! alignment bars it.
//!
//! **The altars** (§5): the altar on the player's cell, else the first beside them in
//! [`Dir::ALL`] order, that the rite can take ([`altar_for`]), by its [`Row`]:
//! - a **spent** one, whatever it was: woken, the player's church's, a deed for the side;
//! - a living one **of the player's side** that is not their church's (another church's, an
//!   unnamed one, a home altar): it becomes theirs, free, with no deed; a home altar keeps its
//!   mark;
//! - an **old** one (unaligned) that still answers: taken for certain, a deed, then `[rite] old`
//!   strain and one roll of divine wrath (`world/faith/wrath.rs`, [`Trigger::Rite`]);
//! - a living one **of the other side**, or a crude one (a faith of no side's, #2808), a home
//!   altar too: an attempt, won `[rite] turn` percent
//!   of the time (one draw, `rite/turn/<x>,<y>`); won, it is the player's church's, a deed, its
//!   home mark gone; lost, it stands as it was. Won or lost, `[rite] other` strain and one roll of
//!   divine wrath, and on a town's level the town turns on the player
//!   (`world/people/town_outrage.rs`).
//!
//! Never the player's own church's altar. Without the prayer's rules (fixtures) the priced rows
//! are not offered. Taken, the record is the player's church's, on their side, the cell the
//! living altar, its light the faith's glow.

use crate::ability::Ability;
use crate::action::Event;
use crate::alignment::Alignment;
use crate::content::{
    ActionKind, Altar, ClassActive, Content, FaithId, OutcomeTier, Standing, data_line,
};
use crate::geom::{Dir, Pos};
use crate::lang::{MessageId, Msg};
use crate::msg;
use crate::perception::PerceptionView;
use crate::rng::draw;
use crate::talent::Rite as Cost;
use crate::time::GameTime;
use crate::world::faith::wrath::Trigger;
use crate::world::{Actor, Deed, LevelState, Spent, World, standing_of, turn::rest::Ended};

/// Which rite: Consecrate or Defile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Rite {
    Consecrate,
    Defile,
}

impl Rite {
    /// The side whose faiths work it.
    pub(crate) fn side(self) -> Alignment {
        match self {
            Rite::Consecrate => Alignment::Good,
            Rite::Defile => Alignment::Evil,
        }
    }

    /// The line said where there is nothing for it.
    pub(super) fn nothing(self) -> MessageId {
        match self {
            Rite::Consecrate => msg::classes::NOTHING_TO_CONSECRATE,
            Rite::Defile => msg::classes::NOTHING_TO_DEFILE,
        }
    }
}

/// What the rite is at an altar (the design §5's rows).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Row {
    /// A spent altar: woken, free.
    Spent,
    /// A living altar of another church of the player's side: a flip, free, no risk, no deed;
    /// the deliberate way to make it their own, since a prayer there is refused (the owner,
    /// 2026-12-04: so for now).
    Own,
    /// An old altar that still answers: taken, then a wrath roll.
    Old,
    /// A living altar of the other side, or a crude one: an attempt, then a wrath roll, won or
    /// lost.
    Other,
}

/// An altar a rite takes: where, the record it becomes, and its row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Taking {
    pub(crate) at: Pos,
    pub(crate) altar: Altar,
    pub(crate) row: Row,
}

/// The altar a rite of `side` would take for a player of `faith` at `here` on `level`, on their
/// cell or beside them (module docs); `None` for a faith of another side, or with no such altar.
pub(crate) fn altar_for(
    level: &LevelState,
    content: &Content,
    faith: FaithId,
    side: Alignment,
    here: Pos,
) -> Option<Taking> {
    if content.faith(faith).side != Some(side) {
        return None;
    }
    let mine = Altar {
        side,
        faith: Some(faith),
        home: false,
    };
    // The priced rows roll the wrath, which needs the prayer's rules.
    let priced = content.prayer().is_some();
    let altars = content.altars();
    let take = |at: Pos| -> Option<Taking> {
        let terrain = level.terrain_at(at);
        let taking = |altar, row| Taking { at, altar, row };
        if terrain.is_some() && terrain == altars.spent {
            return Some(taking(mine, Row::Spent));
        }
        if terrain.is_none() || terrain != altars.terrain {
            return None;
        }
        let record = *level.altar_at(at)?;
        match record.side {
            _ if record.kind() == crate::content::AltarKindId::Old => {
                priced.then(|| taking(mine, Row::Old))
            }
            s if s == side && record.faith == Some(faith) => None,
            s if s == side => Some(taking(
                Altar {
                    home: record.home,
                    ..mine
                },
                Row::Own,
            )),
            _ => priced.then(|| taking(mine, Row::Other)),
        }
    };
    (std::iter::once(here).chain(Dir::ALL.iter().map(|&d| here.step(d)))).find_map(take)
}

impl Actor {
    /// The side of its faith: `None` without one, or for a faith of no side.
    pub(crate) fn faith_side(&self, content: &Content) -> Option<Alignment> {
        self.faith.and_then(|f| content.faith(f).side)
    }
}

impl World {
    /// The rite's cost, if the player holds it.
    fn rite_cost(&self, rite: Rite) -> Option<Cost> {
        let mods = self.state.player().talent_mods(&self.content);
        match rite {
            Rite::Consecrate => mods.faith.consecrate,
            Rite::Defile => mods.faith.defile,
        }
    }

    /// Whether the player's god answers the rite now: they have a faith, and it holds them at
    /// `[rite] standing` or better (module docs).
    fn rite_heard(&self) -> bool {
        let Some(faith) = self.state.player().faith else {
            return false;
        };
        let least = (self.content.prayer()).map_or(Standing::Heard, |r| r.rite.standing);
        self.standing(faith).at_least(least)
    }

    /// The rite used unheard: the faith's `unheard` words (its own, else its face's), a cast's
    /// time, nothing spent.
    fn rite_unheard(&mut self) -> Spent {
        let me = self.state.player();
        let text = match (me.faith, me.prayer_face(&self.content)) {
            (Some(faith), Some(face)) => {
                let def = self.content.faith(faith);
                data_line::said(match def.words.get("unheard") {
                    Some(_) => data_line::faith_words(&def.id, "unheard"),
                    None => data_line::prayer_words(face, "unheard"),
                })
            }
            _ => msg::classes::UNANSWERED_PRAYER.into(),
        };
        self.say(text);
        Spent::Turn(self.price_of(self.state.player, ActionKind::Cast))
    }

    /// The altar `rite` would take for the player, on or beside them ([`altar_for`]).
    pub(super) fn rite_altar(&self, rite: Rite) -> Option<Taking> {
        let faith = self.state.player().faith?;
        let (level, here) = (self.state.current(), self.player_pos());
        altar_for(level, &self.content, faith, rite.side(), here)
    }

    /// `use:consecrate`, `use:defile`: the player begins the rite, its mana spent; refused with
    /// no time where there is nothing for it (`has_work`), unheard below the gate.
    pub(super) fn begin_rite(&mut self, rite: Rite, has_work: bool) -> Spent {
        let Some(cost) = self.rite_cost(rite) else {
            return Spent::Nothing;
        };
        if !has_work {
            self.say(rite.nothing());
            return Spent::Nothing;
        }
        if !self.rite_heard() {
            return self.rite_unheard();
        }
        let player = self.state.player;
        if !self.spend_mana(player, cost.mana) {
            self.say(msg::classes::TOO_LITTLE_MANA);
            return Spent::Nothing;
        }
        self.say(match rite {
            Rite::Consecrate => msg::classes::KNEEL_TO_CONSECRATE,
            Rite::Defile => msg::classes::BEGIN_TO_DEFILE,
        });
        Spent::Rite(rite, self.state.time + cost.time)
    }

    /// Works the rite turn after turn until `until`, unless something interrupts (anything that
    /// would stop a rest: the mana and the time are spent, nothing is done); then it is done.
    pub(in crate::world) fn work_rite(
        &mut self,
        rite: Rite,
        until: GameTime,
        events: &mut Vec<Event>,
    ) {
        let wait = self.price_of(self.state.player, ActionKind::Wait);
        let ended = self.keep_at(
            events,
            |w| w.state.time < until,
            |w, _| wait.min(w.price_until(until)),
        );
        let (came, stopped) = match rite {
            Rite::Consecrate => (
                msg::classes::STOP_PRAYER_CAME,
                msg::classes::STOP_YOUR_PRAYER,
            ),
            Rite::Defile => (msg::classes::STOP_RITE_CAME, msg::classes::STOP_THE_RITE),
        };
        match ended {
            Ended::Died => {}
            // The rite's last turn was perceived before the altar changed: its end is perceived
            // on its own, so the new light shows now, not a turn later, and the last turn's
            // messages are not said again.
            _ if self.state.time >= until => self.end_seen(events, |w, e| match rite {
                Rite::Consecrate => w.consecrated(e),
                Rite::Defile => w.defiled(e),
            }),
            Ended::Came(who) => {
                let who = self.came_msg(who);
                self.say(Msg::new(came).role("came", who));
            }
            Ended::Said | Ended::Done => self.say(stopped),
        }
    }

    /// The rite is done at the altar `taking` names (module docs): taken, or on the other side's
    /// an attempt; on the priced rows the strain rises and the wrath falls, and an attempt in a
    /// town turns the town.
    pub(super) fn rite_at_altar(&mut self, rite: Rite, taking: Taking, events: &mut Vec<Event>) {
        let Some(rules) = self.content.prayer().map(|r| r.rite) else {
            return self.take_altar(rite, taking);
        };
        let line = match taking.row {
            Row::Spent | Row::Own => return self.take_altar(rite, taking),
            Row::Old => {
                self.take_altar(rite, taking);
                self.raise_strain(rules.old);
                msg::classes::OLD_ALTAR_ANSWERS
            }
            Row::Other => {
                let at = taking.at;
                let won = draw!(self, "rite/turn/{},{}", at.x, at.y).chance(rules.turn.into());
                if won {
                    self.take_altar(rite, taking);
                }
                self.raise_strain(rules.other);
                match won {
                    true => msg::classes::ALTAR_TURNS,
                    false => msg::classes::ALTAR_HOLDS,
                }
            }
        };
        self.divine_wrath(Trigger::Rite, line.into(), OutcomeTier::Minor, events);
        if taking.row == Row::Other {
            self.outrage_town_here();
        }
    }

    /// The altar `taking` names becomes the player's church's: the living altar, glowing as its
    /// church (else as its kind), the gamble gone there for good; a deed for its side unless it
    /// was a flip within the side.
    fn take_altar(&mut self, rite: Rite, taking: Taking) {
        let Taking { at, altar, row } = taking;
        let content = self.content.clone();
        let level = self.state.current_mut();
        level.altars.insert(at, altar);
        match content.altar_glow(&altar) {
            Some(glow) => level.lights.insert(at, glow),
            None => level.lights.remove(&at),
        };
        if let Some(terrain) = content.altars().terrain {
            self.set_terrain(at, terrain);
        }
        if let Some(faith) = altar.faith {
            let line = match rite {
                Rite::Consecrate => msg::classes::ALTAR_CONSECRATED,
                Rite::Defile => msg::classes::ALTAR_DEFILED,
            };
            self.say(Msg::new(line).role("faith", content.faith_phrase(faith)));
        }
        if let Some(deed) = (row != Row::Own)
            .then(|| Deed::dedicated(altar.side))
            .flatten()
        {
            self.player_did(deed);
        }
    }
}

/// What the rite asks before it begins on a priced row (the design §5.6), or before Defile
/// curses a town's ground, as the player knows it: words only, never the strain.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RiteQuestion {
    /// Defile cursing a town's ground (no altar): only the town's line is asked.
    pub ground: bool,
    /// The other side's altar (an attempt); else an old altar that still answers.
    pub other: bool,
    /// The heavens are already stirred: the wrath it brings would be more than the least.
    pub stirred: bool,
    /// An attempt, or cursing the ground, on a town's level, which turns the town.
    pub town: bool,
}

impl PerceptionView<'_> {
    /// What using `ability` asks first, if it is a rite the player's god answers that would
    /// work a priced row here (an old altar that still answers, the other side's altar); `None`
    /// for a free row, or anything else. Read where the rite will work: Consecrate on unholy
    /// ground lifts it, not the altar.
    pub fn rite_question(&self, ability: Ability) -> Option<RiteQuestion> {
        let rite = match ability {
            Ability::Class(ClassActive::Consecrate) => Rite::Consecrate,
            Ability::Class(ClassActive::Defile) => Rite::Defile,
            _ => return None,
        };
        let (content, level, here) = (self.content, self.level, self.player.pos);
        let (faith, rules) = (self.player.faith?, content.prayer()?);
        if !standing_of(content, &self.progress.piety, faith).at_least(rules.rite.standing) {
            return None;
        }
        if rite == Rite::Consecrate && super::consecrate::lifts_ground(level, content, here) {
            return None;
        }
        let in_town = content.town_at(&level.id).is_some();
        let Some(taking) = altar_for(level, content, faith, rite.side(), here) else {
            let ground = rite == Rite::Defile
                && in_town
                && super::defile_ground::curse_at(level, content, here).is_some();
            return ground.then_some(RiteQuestion {
                ground: true,
                other: false,
                stirred: false,
                town: true,
            });
        };
        let added = match taking.row {
            Row::Old => rules.rite.old,
            Row::Other => rules.rite.other,
            Row::Spent | Row::Own => return None,
        };
        let strain = (self.progress.prayer).map_or(0, |s| s.now(rules, self.time));
        let other = taking.row == Row::Other;
        Some(RiteQuestion {
            ground: false,
            other,
            stirred: rules.wrath.tier(strain.saturating_add(added)) != OutcomeTier::Minor,
            town: other && in_town,
        })
    }
}
