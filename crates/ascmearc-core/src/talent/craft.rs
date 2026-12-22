//! The craft talents: what a talent does to the holder's crafts: the trades, salvage,
//! tempering, craft time and grades, fletching, and the craftsperson's actives. [`CraftEffect`] is
//! the data (a talent's `[[effect]]` of one of [`CraftEffect::KINDS`]), [`CraftMods`] the sum every
//! rule reads (`TalentMods::craft`). A new effect of the area is a variant here, its field and its
//! arm in [`CraftMods::add`] here, its wiki text in `xtask/src/wiki/talents/craft.rs`, and its one
//! read.

use crate::content::{Ref, SkillDef};
use crate::dice::Dice;
use crate::skills::SkillId;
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
    /// Handed out once, as it is taken (a Crafts trade: Smith, Wright, ...; `world/crafting/trade.rs`):
    /// `skill` trained at `dice`, rolled from the stream
    /// `character/trade/<race>,<class>/<skill>`, and the tools of the trade, kit lines
    /// (`content/kit.rs`) made from the same stream and carried, worn, or wielded as they say.
    /// The skill is then a trade of the holder's: a level-up roll on it throws the die one step
    /// up, as a class's known-for skill does (`CraftMods::trades`, read in `skill_roll`).
    Trade {
        skill: Ref<SkillDef>,
        dice: Dice,
        #[serde(default)]
        tools: Vec<crate::content::KitLineSpec>,
    },
    /// Nothing is wasted in its hands (Waste not): salvage gives back `salvage` % of each made
    /// material's grams, and a failed recipe `failed` % of its stock and object inputs, each
    /// where it is more than everyone's (`data/rules/salvage.toml`'s, `data/recipes.toml`'s
    /// `yield`; `world/crafting/salvage.rs::salvage_percent`, `world/crafting/craft_make.rs::failed_percent`).
    WasteNot { salvage: u8, failed: u32 },
    /// A failed Temper or Whittle damages nothing: the item is as it was, the attempt counted
    /// (Waste not; `world/crafting/temper.rs`).
    TemperSafe,
    /// Every craft it works takes `value` % of its time: recipes, Temper and Whittle, Cut and
    /// Set, Salvage, and the craftsperson's actives (Quick hands; the least held;
    /// `world/crafting/mastery.rs::craft_seconds`).
    CraftTimePercent { value: u32 },
    /// Added to a made check's margin as its grade or cut is read, never to whether it is made
    /// (Master's hand; summed; `world/crafting/mastery.rs::graded_margin`).
    GradeEase { value: i32 },
    /// Its graded work bears its mark (Maker's mark): an item made with a `kind` is built marked
    /// (`world/crafting/craft_make.rs::make_out`, the one read), and a marked item is worth
    /// `worth_percent` % more
    /// ([`TalentBook::mark_percent`](crate::content::TalentBook::mark_percent), `Worked::value`),
    /// the patron pays more for it, and it holds one enchantment more (`magic/capacity.rs`).
    MakersMark { worth_percent: u32 },
}

impl CraftEffect {
    /// The `kind`s of the data that are effects of the area, one a variant (`TalentEffect`'s
    /// deserializer hands these to [`CraftEffect`]).
    pub const KINDS: [&'static str; 7] = [
        "craft_time_percent",
        "fletcher",
        "grade_ease",
        "makers_mark",
        "temper_safe",
        "trade",
        "waste_not",
    ];
}

/// What an actor's talents of the area do, summed: one field per effect kind, read by one
/// rule each.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CraftMods {
    /// Its trades (the Crafts talents): a level-up roll on one throws the die one step up, as a
    /// class's known-for skill does (`world/character/skill_roll.rs`).
    pub trades: Vec<SkillId>,
    /// Salvage's yield in percent, where more than `data/rules/salvage.toml`'s (Waste not; the most
    /// held; `world/crafting/salvage.rs::salvage_percent`).
    pub salvage_percent: u8,
    /// What a failed recipe gives back in percent, where more than `data/recipes.toml`'s `yield`
    /// (Waste not; the most held; `world/crafting/craft_make.rs::failed_percent`).
    pub failed_percent: u32,
    /// A failed Temper or Whittle damages nothing (Waste not; `world/crafting/temper.rs::work_out`).
    pub temper_safe: bool,
    /// The percent of its time every craft takes, where held (Quick hands; the least held;
    /// `world/crafting/mastery.rs::craft_seconds`).
    pub craft_time_percent: Option<u32>,
    /// Added to a made check's margin as it is graded, never to the check (Master's hand;
    /// `world/crafting/mastery.rs::graded_margin`).
    pub grade_ease: i32,
    /// Its graded work is built bearing its mark (Maker's mark; `world/crafting/craft_make.rs::make_out`).
    pub makers_mark: bool,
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
            // Its skill and tools are handed out as it is taken (`world/crafting/trade.rs`); the skill
            // stays a trade of the holder's.
            CraftEffect::Trade { skill, .. } => self.trades.push(skill.id()),
            CraftEffect::WasteNot { salvage, failed } => {
                self.salvage_percent = self.salvage_percent.max(salvage);
                self.failed_percent = self.failed_percent.max(failed);
            }
            CraftEffect::TemperSafe => self.temper_safe = true,
            CraftEffect::CraftTimePercent { value } => {
                let least = self.craft_time_percent.map_or(value, |had| had.min(value));
                self.craft_time_percent = Some(least);
            }
            CraftEffect::GradeEase { value } => self.grade_ease += value,
            CraftEffect::MakersMark { .. } => self.makers_mark = true,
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
