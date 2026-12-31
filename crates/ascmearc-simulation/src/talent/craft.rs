//! The craft talents: what a talent does to the holder's crafts (fletching). [`CraftEffect`] is the
//! data (a talent's `[[effect]]`), [`CraftMods`] the sum every rule reads (`TalentMods::craft`). A
//! new effect of the area is a variant here, its field and its arm in [`CraftMods::add`] here, its
//! wiki text in `xtask/src/wiki/talents/craft.rs`, and its one read.

use serde::Deserialize;

/// What a talent of the area does, one typed effect, read by one rule each.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum CraftEffect {
    /// A batch of arrows or bolts (Fletcher, the ranger's level 1): `check`
    /// more on its check, `count_times` the count after the margin, `time_percent` of its time,
    /// and plain at any Woodcraft.
    Fletcher {
        check: i32,
        count_times: i32,
        time_percent: u32,
    },
}

/// What an actor's talents of the area do, summed: one field per effect kind, read by one
/// rule each.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CraftMods {
    /// It fletches far better (Fletcher, the ranger's; `world/crafting/fletch.rs`).
    pub fletcher: Option<Fletcher>,
}

impl CraftMods {
    /// Adds what `effect` does.
    pub(crate) fn add(&mut self, effect: CraftEffect) {
        match effect {
            CraftEffect::Fletcher {
                check,
                count_times,
                time_percent,
            } => {
                self.fletcher = Some(Fletcher {
                    check,
                    count_times,
                    time_percent,
                });
            }
        }
    }
}

/// What Fletcher does to a batch: plain arrows at any Woodcraft, and these
/// numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fletcher {
    /// Added to the batch's check.
    pub check: i32,
    /// What the count is multiplied by, after the check's margin.
    pub count_times: i32,
    /// Percent of the batch's time it takes.
    pub time_percent: u32,
}
