//! A vault's monster pools: `monsters = { pool = "level", count = 20
//! }` on a legend entry marks cells of a pool of creatures, drawn at the floor's danger when the
//! level is generated (`mapgen/population.rs`), so who is inside differs from one visit to the
//! next.
//!
//! `pool` is `"level"`, the floor's own population with its strays, or one tag or a list of them
//! (`"goblin"`, `["orc", "troll"]`: a tribe is its tag). A tag's types ([`Content::drawn_by`]) are
//! those that may come as strays ([`Content::may_stray`]: hostile to the player, no unique, no
//! animated object) but mimics (a vault places none), and the templated ones among them that some
//! branch of the campaign names, so a draw stays in the tribe and only reaches deeper in it.
//! `count` monsters come, each on a different marked cell of the entry; without one, every marked
//! cell gets one.
//!
//! The entry may say what a placed creature's may: `status` (each
//! draw is placed with it, `["asleep"]`), `carry` (the first placed carries it, a key to the
//! vault's lock: `check_keys` counts it within reach when every marked cell is), and `route` (each
//! draw walks it from its cell, checked from every marked cell as a placed creature's is).

use super::de::OneOrMany;
use super::{Content, CreatureId, StatusId};
use crate::geom::{Dir, Pos};
use crate::object::Stack;
use serde::Deserialize;
use std::collections::BTreeSet;

/// The word in a pool for the floor's own population.
const LEVEL: &str = "level";

/// A legend's `monsters`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct MonsterPoolSpec {
    pool: OneOrMany<String>,
    count: Option<u32>,
}

/// Who a monster pool may bring.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MonsterPool {
    /// The floor's own: its population, now and then a stray ([`super::danger::draw`]).
    Level,
    /// The types of its tags ([`MonsterPool::types`]).
    Tags(Vec<String>),
}

impl MonsterPool {
    /// The types of a tag pool a branch of `campaign` may draw, sorted (none for a tag no type that
    /// may be drawn carries); none for [`MonsterPool::Level`].
    pub fn types(&self, content: &Content, campaign: Option<&str>) -> Vec<CreatureId> {
        let MonsterPool::Tags(tags) = self else {
            return Vec::new();
        };
        let types: BTreeSet<CreatureId> = (tags.iter())
            .flat_map(|tag| content.drawn_by(tag, campaign))
            .filter(|&c| content.may_stray(c) && !content.is_mimic(c))
            .collect();
        types.into_iter().collect()
    }
}

/// One legend entry's monster pool: how many it brings, and the cells they may stand on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VaultMonsters {
    pub pool: MonsterPool,
    pub count: u32,
    /// In row order.
    pub cells: Vec<Pos>,
    /// The statuses each draw is placed with, at their degrees (`status = ["asleep"]`).
    pub status: Vec<(StatusId, u16)>,
    /// What the first draw placed carries on top of its gear (`carry = ["iron_key"]`).
    pub carry: Vec<Stack>,
    /// The patrol each draw walks from its cell; empty: a short walk drawn for each.
    pub route: Vec<Dir>,
}

impl MonsterPoolSpec {
    /// The pool it names, with no cells yet; refuses a `count` of 0, which stands for every
    /// cell inside, and `level` among tags, which would be read as one.
    pub(super) fn resolve(&self) -> Result<VaultMonsters, String> {
        if self.count == Some(0) {
            return Err("`count` must be at least 1".into());
        }
        let names = self.pool.as_slice();
        let pool = match names {
            [only] if only == LEVEL => MonsterPool::Level,
            _ if names.iter().any(|n| n == LEVEL) => {
                return Err(format!("`{LEVEL}` stands alone in a pool, not with tags"));
            }
            _ => MonsterPool::Tags(names.to_vec()),
        };
        Ok(VaultMonsters {
            pool,
            count: self.count.unwrap_or(0),
            cells: Vec::new(),
            status: Vec::new(),
            carry: Vec::new(),
            route: Vec::new(),
        })
    }
}

impl VaultMonsters {
    /// With its cells known: its count, every cell by default (no more come than the cells
    /// hold, `mapgen/population.rs`).
    pub(super) fn counted(mut self) -> Self {
        if self.count == 0 {
            self.count = u32::try_from(self.cells.len()).unwrap_or(u32::MAX);
        }
        self
    }
}

// Tests: `mapgen/vault_monsters_tests.rs`.
