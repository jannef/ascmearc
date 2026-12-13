//! A town turned on the player (#2197; the designs `docs/design/defile.md` §6 and
//! `docs/design/faithless-priest-paladin.md` §1): the rite making an altar old on a town's level
//! (`world/classes/rite.rs`), or Defile cursing its ground (`world/classes/defile_ground.rs`),
//! turns the town
//! ([`World::outrage_town_here`]), a town being its data's `levels` (`Content::town_at`); so
//! does any attack of the player's on one of its folk, the first blow enough, a kill too
//! ([`World::outrage_town`], from `World::provoke`, #3249).
//!
//! The town's folk are its own faction (its data's `faction`: `ceaptun`, `gimmwic`; placed there
//! by its level's legend and shops), so turning it is one fact: the faction goes into
//! `Progress::turned_factions`, and from then on it is hostile to the player's faction for the
//! rest of the run ([`Progress::stance_of`]); a town never forgives (the owner, 2026-11-30).
//! Creatures made there later are of the faction already, and the player's own (an ally, one
//! they summoned) are of theirs. Every open shop in the town's places (its levels, or its chunk
//! on the walk) is outraged (it trades no
//! more), and it is said: "Cēaptūn will not forgive this." (the town's first level's name). A
//! town already turned is not turned again, and nothing is said. Nothing here draws at random.

use crate::content::{Content, FactionId, PLAYER_FACTION, Stance, TownDef};
use crate::lang::{Msg, Phrase};
use crate::msg;
use crate::world::people::shop::ShopStatus;
use crate::world::{Progress, World};

impl Progress {
    /// How factions `a` and `b` stand toward each other in this run: as `data/factions/` says,
    /// but a faction turned against the player (see the module docs) is hostile to theirs.
    pub(crate) fn stance_of(
        &self,
        content: &Content,
        a: Option<FactionId>,
        b: Option<FactionId>,
    ) -> Stance {
        // Most runs turn no faction: then the player's faction (a lookup by name) is not needed.
        if self.turned_factions.is_empty() {
            return content.stance_of(a, b);
        }
        let player = content.factions().id(PLAYER_FACTION);
        let turned = |x: Option<FactionId>, y: Option<FactionId>| {
            x.is_some_and(|x| self.turned_factions.contains(&x)) && y.is_some() && y == player
        };
        match turned(a, b) || turned(b, a) {
            true => Stance::Hostile,
            false => content.stance_of(a, b),
        }
    }
}

impl World {
    /// The rite turned the town whose place the player is in (the record where they stand: on
    /// the walk the town's own chunk or its outskirts), if it is one (see the module docs): its
    /// faction turns on the player, its shops close, and it is said.
    pub(in crate::world) fn outrage_town_here(&mut self) {
        let content = self.content.clone();
        let here = self.state.current().record_at(self.player_pos()).id;
        let Some(town) = content.town_at(&here) else {
            return;
        };
        if let Some(said) = self.outrage_town(town) {
            self.say(said);
        }
    }

    /// Turns `town` (see the module docs): its faction turns on the player and its shops
    /// close. What to say of it; nothing for a town already turned, or one without a faction.
    pub(in crate::world) fn outrage_town(&mut self, town: &TownDef) -> Option<Msg> {
        let content = self.content.clone();
        let faction = content.factions().id(&town.faction)?;
        if !self.state.progress.turned_factions.insert(faction) {
            return None;
        }
        // The shops of the town's places: on its own levels, or in its chunk on the walk.
        for level in self.state.levels.values_mut() {
            let ours = |p| town.levels.iter().any(|l| *l == level.record_at(p).id);
            let ours: Vec<bool> = level.shops.iter().map(|s| ours(s.min)).collect();
            let shops = level.shops.iter_mut().zip(ours).filter(|(_, o)| *o);
            for (shop, _) in shops.filter(|(s, _)| s.status == ShopStatus::Open) {
                shop.status = ShopStatus::Outraged;
                shop.unpaid.clear();
            }
        }
        let name = (town.levels.first())
            .and_then(|l| content.level_name_arg(l))
            .unwrap_or_else(|| Phrase::literal(&town.name).into());
        Some(Msg::new(msg::people::TOWN_OUTRAGED).role("town", name))
    }
}
