//! Stat training (`assets/data/stats.toml`): uses of the player's stats earn training marks into a
//! signed
//! pile per stat, and at every level gained and every day at 06:00 each stat gets one check,
//! its chance set by its pile against the price of its next point.
//!
//! A use ([`StatUse`]) is reported where it happens (`World::train` for the uses skills share,
//! `World::train_stat` for the rest); each `[[training.use]]` rule for it gives its stat a mark
//! with the rule's chance. A point costs [`StatTraining::price`] marks: `price_base +
//! price_per_point × score`, ramped quadratically past the potential (`ramp_divisor`); a drop
//! pays back [`StatTraining::drop_price`], half (`drop_share`) the base of the point lost. At a
//! check a pile `m` moves its stat with [`StatTraining::odds`]: nothing while `quarter × |m|` is
//! below the price, else `|m|^p / (|m|^p + price^p)` (`p` = `odds_power`).
//!
//! A few deliberate deeds ([`StatDeed`]: starving, fainting, carrying too much, a known trap
//! sprung, caught stealing) take marks: each `[[training.deed]]` rule takes from its stat a mark
//! with its `chance`, or its `marks` at once. A pile pushed low enough drops its stat at a
//! check, paying the drop's price back toward zero (`World::settle`).

use crate::stats::Stat;
use serde::Deserialize;

/// The highest `odds_power` (the odds' integer arithmetic holds up to 5).
pub const MAX_POWER: u8 = 5;
/// The scale of [`StatTraining::odds`]: a chance of `odds / ODDS_SCALE`, drawn as one
/// `below(ODDS_SCALE)`.
pub const ODDS_SCALE: u32 = 65_536;
/// The pile is counted up to this many times the price (99.8 % at the cube); above it the
/// chance is the same.
const PILE_CAP: u64 = 8;
/// The least a stack picked up weighs to train [`StatUse::Hauled`], in grams: 20 kg.
pub const HAUL_GRAMS: u64 = 20_000;

/// A use of the player's stats that may earn a training mark, reported at
/// the one place the thing happens.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StatUse {
    /// An action other than waiting while the load slows the player (Balance's use).
    Burdened,
    /// A melee blow of the player's that hits (a kick, a bash too).
    Blow,
    /// A confirmed critical of the player's in melee.
    Critical,
    /// A blow on the player that their shield blocked.
    Block,
    /// A turn of digging.
    Dig,
    /// A kick at a closed door, a chest, or a statue (Athletics' use).
    Kick,
    /// Long work done to its end, whatever came of it (a recipe made, Temper or Whittle, a gem
    /// cut or set, an enchanting, a mend, a field forge, a rig, a scroll made out): trains only
    /// the rule of the stat the work is made with (its check's; `World::train_craft`).
    Crafted,
    /// A struggle against a hold or other bonds, won or not (Strength's and Willpower's both).
    Struggled,
    /// A step through deep water (not over its ice).
    Waded,
    /// A pick-up that lifts a stack of [`HAUL_GRAMS`] or more (a corpse, a load of ore).
    Hauled,
    /// An attack on the player that missed because of their Dexterity or Dodge (Dodging's use).
    Dodge,
    /// A blow on the player that their Parry turned.
    Parry,
    /// A shot or a throw of the player's that hits.
    Shot,
    /// A step within earshot of a creature that could hear it (Stealth's use).
    Sneak,
    /// A sneak attack of the player's that hits (Sneak attack's use).
    SneakAttack,
    /// Climbing out of the water onto ice, or out of a pit.
    Climb,
    /// A try at picking a lock, whatever came of it (Open lock's use).
    Picked,
    /// A try at disarming a trap, whatever came of it (Disable device's use; Dexterity's and
    /// Intelligence's both).
    Disarmed,
    /// A theft attempted, whatever came of it (Pick pocket's use).
    Stole,
    /// An attack spell of the player's that hits (a ray, a bolt, a touch).
    Aimed,
    /// A blow that costs the player hit points.
    Hurt,
    /// A big hit or a confirmed critical on the player.
    BigHit,
    /// A kill of the player's in melee of a creature of their level or above.
    Killed,
    /// A check won against what someone or something put on the player: a disease (catching
    /// it or as it progresses), a creature's rider, aura, or drain, fear. Trains only the rule
    /// of the stat the check was made with (`World::train_resisting`).
    Resisted,
    /// Falling through the ice.
    Plunge,
    /// A step on the overworld (Survival's use).
    Marched,
    /// An action other than waiting while Hungry (not yet Weak).
    HungryStep,
    /// Digesting while Bloated, for one whose talent trains on it (the halflings' Second
    /// breakfast, `bloated_training`): every so many points of nutrition digested
    /// (`World::digest`).
    Bloated,
    /// A status that harms as it ticks (bleeding, poison, ebbing mana) wearing off by time.
    ShookOff,
    /// Stamina spent on a weapon ability.
    Exerted,
    /// A daily stat check made while the player stands below freezing (0 °C).
    Chilled,
    /// A search that finds something (a secret door, a trap).
    Found,
    /// A scroll read.
    Read,
    /// An item identified by reading.
    Identified,
    /// A grimoire read to its end, whatever comes of it (Decipher script's use too).
    Study,
    /// A scroll written to its end (the wizard's Scribe).
    Scribe,
    /// The first kill of a creature type.
    Discovered,
    /// A spell the player knows cast (not a scroll's, not a class or sign ability): trains the
    /// stats its `[spell.scales]` name (damage's, else Intelligence; reach's when it has a
    /// reach; duration's when it has a status), the rules of the stats among them.
    Spell,
    /// The first arrival on a level that pays arrival experience.
    Explored,
    /// A carried thing told for what it is by looking it over (Appraise's use).
    Appraised,
    /// A turn of searching that found nothing.
    Searched,
    /// A forage that ran its time, whatever it found (Survival's use).
    Foraged,
    /// Noticing something hidden in passing (Spot's use; a trap noticed so too).
    Spot,
    /// A long action of more than one turn done to its end: a rest, a wall dug through, a
    /// search for a while, a meal.
    Endured,
    /// A blow of the player's that lands while they are Hungry or worse.
    HungryFight,
    /// Mana spent on an ability (`World::spend_mana`).
    Cast,
    /// A prayer done at an old altar.
    Prayed,
    /// A magic crystal consumed (from the Consume list, `e`; `world/crafting/crystal.rs`).
    Consumed,
    /// A check against a drain of the player's stats made.
    HeldOut,
    /// A chat (asking about a topic takes no time, so it trains nothing).
    Chat,
    /// A purchase paid for or a sale made.
    Trade,
    /// A quest completed.
    Quest,
    /// A creature making way for the player.
    Swapped,
    /// Inspire or Throw your voice: an active that works on others' minds (or one's own).
    Inspired,
    /// A guild rank won.
    Promoted,
    /// A deal made in a shop while Negotiation bettered the price.
    Bargained,
    /// The first chat with someone.
    Greeted,
    /// A potion drunk: names its stat (the potion's), and gives the potion's marks at once.
    Drank,
    /// An elixir drunk: names its stat, and gives the elixir's marks at once.
    Elixir,
}

impl StatUse {
    /// The use a skill use is for stats too, if any: the uses the two share (one report,
    /// `World::train`).
    pub const fn of_skill(used: crate::skills::Use) -> Option<StatUse> {
        use crate::skills::Use;
        match used {
            Use::Burdened => Some(StatUse::Burdened),
            Use::Kick => Some(StatUse::Kick),
            Use::Pick => Some(StatUse::Picked),
            Use::Disarm => Some(StatUse::Disarmed),
            Use::Steal => Some(StatUse::Stole),
            Use::Travel => Some(StatUse::Marched),
            Use::Appraise => Some(StatUse::Appraised),
            Use::Forage => Some(StatUse::Foraged),
            Use::Dodge => Some(StatUse::Dodge),
            Use::Sneak => Some(StatUse::Sneak),
            Use::SneakAttack => Some(StatUse::SneakAttack),
            Use::Spot => Some(StatUse::Spot),
            Use::Study => Some(StatUse::Study),
            _ => None,
        }
    }

    /// How the wiki says it.
    pub const fn describe(self) -> &'static str {
        match self {
            StatUse::Burdened => "acting (not waiting) while your load slows you",
            StatUse::Blow => "a blow of yours that hits up close (a kick or a shield bash too)",
            StatUse::Critical => "a critical of yours up close",
            StatUse::Block => "a blow on you that your shield blocked",
            StatUse::Dig => "a turn of digging",
            StatUse::Kick => "kicking at a closed door, a chest, or a statue",
            StatUse::Crafted => {
                "craft work that uses this stat, done to its end, whatever comes of it"
            }
            StatUse::Struggled => "struggling against a hold or bonds, won or not",
            StatUse::Waded => "a step through deep water",
            StatUse::Hauled => "picking up something of 20 kg or more (a corpse, a heavy load)",
            StatUse::Dodge => {
                "an attack on you that your Dexterity or Dodge made miss, or a known trap you \
                 stepped past"
            }
            StatUse::Parry => "a blow on you that your Parry turned",
            StatUse::Shot => "a shot or a throw of yours that hits",
            StatUse::Sneak => {
                "a step within earshot of a creature that could hear it, or a creature's look you \
                 stay unnoticed by"
            }
            StatUse::SneakAttack => "a sneak attack of yours that hits",
            StatUse::Climb => "climbing out of the water onto ice, or out of a pit",
            StatUse::Picked => "a try at picking a lock",
            StatUse::Disarmed => "a try at disarming a trap",
            StatUse::Stole => "a theft attempted",
            StatUse::Aimed => "an attack spell of yours that hits (a ray, a bolt, a touch)",
            StatUse::Hurt => "a blow that costs you hit points",
            StatUse::BigHit => "a big hit or a critical on you",
            StatUse::Killed => "a kill of yours up close, of a foe of your level or above",
            StatUse::Resisted => {
                "a check of this stat won against a disease, a poison, a grab, fear, or another \
                 creature's attack"
            }
            StatUse::Plunge => "falling through the ice",
            StatUse::Marched => "a step on the overworld",
            StatUse::HungryStep => "acting (not waiting) while Hungry, not yet Weak",
            StatUse::Bloated => {
                "digesting while Bloated, for a halfling (Second breakfast says how often)"
            }
            StatUse::ShookOff => {
                "shaking off bleeding, poison, or anything else that harms as it lasts (it wears \
                 off)"
            }
            StatUse::Exerted => "spending stamina on a weapon ability",
            StatUse::Chilled => "dawn (06:00) finding you below freezing",
            StatUse::Found => "finding something hidden by searching",
            StatUse::Read => "reading a scroll",
            StatUse::Identified => "identifying an item",
            StatUse::Study => "learning a spell from a grimoire",
            StatUse::Scribe => "writing a scroll of a spell you know",
            StatUse::Discovered => "your first kill of a kind of creature",
            StatUse::Spell => {
                "casting a spell you know whose damage, reach, or duration grows with this stat \
                 (Intelligence too for one whose damage grows with none)"
            }
            StatUse::Explored => "your first arrival on a level that pays experience",
            StatUse::Appraised => "telling a thing you carry for what it is by looking it over",
            StatUse::Searched => "a turn of searching that finds nothing",
            StatUse::Foraged => "foraging, whatever you find",
            StatUse::Spot => "noticing something hidden in passing",
            StatUse::Endured => {
                "a long action of more than one turn done to its end (a rest, a wall dug \
                 through, a search for a while, a meal)"
            }
            StatUse::HungryFight => "a blow of yours that lands while you are Hungry or worse",
            StatUse::Cast => "spending mana on an ability",
            StatUse::Prayed => "praying at an old altar",
            StatUse::Consumed => "consuming a magic crystal",
            StatUse::HeldOut => "holding out against something that drains your stats",
            StatUse::Chat => "chatting with someone",
            StatUse::Trade => "paying for goods, or selling",
            StatUse::Quest => "completing a quest",
            StatUse::Swapped => "a creature making way for you",
            StatUse::Inspired => "inspiring with song, or throwing your voice",
            StatUse::Promoted => "winning a guild rank",
            StatUse::Bargained => "a deal in a shop where your Negotiation bettered the price",
            StatUse::Greeted => "your first chat with someone",
            StatUse::Drank => "a potion drunk: each of its marks, in the stat it names",
            StatUse::Elixir => "an elixir drunk: each of its marks, in the stat it names",
        }
    }
}

/// A deed of the player's that costs a stat marks (the design's §7.1): few, and
/// deliberate, each reported at the one hook that already knows the event.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StatDeed {
    /// The 06:00 check made while Weak, Fainting, or Starving (before the check's draws).
    HungryDawn,
    /// A hit point lost to starvation.
    Starved,
    /// A vomit (overeating, rotten food, a corpse that disagreed).
    Vomited,
    /// A faint from hunger.
    Fainted,
    /// An action that took time, not a wait or a drop, while Overloaded.
    Overloaded,
    /// A trap the player knew of sprung under them.
    KnewBetter,
    /// Caught stealing.
    Caught,
}

impl StatDeed {
    /// How the wiki says it.
    pub const fn describe(self) -> &'static str {
        match self {
            StatDeed::HungryDawn => "greeting the dawn (06:00) Weak, Fainting, or Starving",
            StatDeed::Starved => "each hit point lost to starvation",
            StatDeed::Vomited => "vomiting (overeating, rotten food, a corpse that disagreed)",
            StatDeed::Fainted => "fainting from hunger",
            StatDeed::Overloaded => "an action (not a wait or a drop) while Overloaded",
            StatDeed::KnewBetter => "springing a trap you knew was there",
            StatDeed::Caught => "being caught stealing",
        }
    }
}

/// What a deed takes from its stat: on each `on`, a mark with `chance` percent (1 to 100, one
/// draw of the training stream, like a use), or `marks` at once (1 or more, no draw); exactly
/// one of the two.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeedRule {
    pub stat: Stat,
    pub on: StatDeed,
    #[serde(default)]
    pub chance: Option<u8>,
    #[serde(default)]
    pub marks: Option<u16>,
}

/// When a stat earns a training mark: on each `on`, with `chance` percent (1 to 100). `stat` is
/// `None` exactly for a use that names its own (`drank`, `elixir`: a potion's stat).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StatRule {
    #[serde(default)]
    pub stat: Option<Stat>,
    pub on: StatUse,
    pub chance: u8,
}

/// The rules of stat training.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StatTraining {
    /// What a point's price starts at: 20.
    pub price_base: u16,
    /// What each point of the score adds to its price: 10.
    pub price_per_point: u16,
    /// The ramp past the potential: the `over`-th point past it costs `(ramp_divisor + over ×
    /// (over + 1)) / ramp_divisor` times the base: 2.
    pub ramp_divisor: u16,
    /// The power of the odds' S-curve: 3.
    pub odds_power: u8,
    /// A pile under `1 / quarter` of the price is out of play: 4.
    pub quarter: u16,
    /// A drop pays back the base price of the point lost divided by this: 2.
    pub drop_share: u16,
    /// The mark rules, in file order (the order the training stream is drawn in).
    #[serde(default, rename = "use")]
    pub uses: Vec<StatRule>,
    /// The deeds that take marks, in file order (the order the training stream is drawn in).
    #[serde(default, rename = "deed")]
    pub deeds: Vec<DeedRule>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct File {
    training: StatTraining,
}

impl StatTraining {
    /// Parses `data/stats.toml`.
    fn checked(File { training }: File) -> Result<Self, String> {
        // The divisors of the prices, and the power the odds raise within `u128`.
        for (name, value) in [
            ("ramp_divisor", training.ramp_divisor),
            ("drop_share", training.drop_share),
        ] {
            if value == 0 {
                return Err(format!("{name} must be at least 1"));
            }
        }
        if training.odds_power > MAX_POWER {
            return Err(format!(
                "odds_power {} is more than {MAX_POWER}",
                training.odds_power
            ));
        }
        Ok(training)
    }

    /// The deed rules for `deed`, in file order.
    pub fn deeds(&self, deed: StatDeed) -> impl Iterator<Item = &DeedRule> {
        self.deeds.iter().filter(move |r| r.on == deed)
    }

    /// Whether a pile of `marks` is in play at a check against `price`: not while `quarter ×
    /// |marks|` is under it (the quarter rule), and never at zero.
    pub fn in_play(&self, marks: i32, price: u32) -> bool {
        let size = u64::from(marks.unsigned_abs());
        marks != 0 && size * u64::from(self.quarter) >= u64::from(price)
    }

    /// Whether anything trains at all: without rules no level checks a stat either.
    pub fn is_active(&self) -> bool {
        !self.uses.is_empty()
    }

    /// The rules for `used`, in file order.
    pub fn rules(&self, used: StatUse) -> impl Iterator<Item = &StatRule> {
        self.uses.iter().filter(move |r| r.on == used)
    }

    /// The plain price of the point after `score`: `price_base + price_per_point × score`
    /// (at least 1).
    pub fn base_price(&self, score: u8) -> u32 {
        (u32::from(self.price_base) + u32::from(self.price_per_point) * u32::from(score)).max(1)
    }

    /// The marks a stat at `score` with `potential` pays for its next point: the base price,
    /// ramped past the potential. With `over = score + 1 − potential` (1 for the first point
    /// past it), `base × (ramp_divisor + over × (over + 1)) / ramp_divisor`; the point reaching
    /// the potential costs the base.
    pub fn price(&self, score: u8, potential: u8) -> u32 {
        let base = self.base_price(score);
        let over = (u32::from(score) + 1).saturating_sub(u32::from(potential));
        let ramp = u32::from(self.ramp_divisor);
        let price = u64::from(base) * u64::from(ramp + over * (over + 1)) / u64::from(ramp);
        price.clamp(1, u64::from(u32::MAX)) as u32
    }

    /// The marks a drop from `score` pays back: the base price of the point lost divided by
    /// `drop_share`, never ramped (at least 1).
    pub fn drop_price(&self, score: u8) -> u32 {
        (self.base_price(score.saturating_sub(1)) / u32::from(self.drop_share)).max(1)
    }

    /// The price a pile of `marks` is checked against: the rise's for a positive pile, the
    /// drop's for a negative one, none for zero.
    pub fn price_for(&self, marks: i32, score: u8, potential: u8) -> Option<u32> {
        match marks {
            0 => None,
            1.. => Some(self.price(score, potential)),
            _ => Some(self.drop_price(score)),
        }
    }

    /// A check of a stat at `score` whose draw below [`ODDS_SCALE`] is `draw`: the marks left if
    /// its pile of `marks` moves it (up for a positive pile, down for a negative one), `None` if
    /// it stays. A move pays its price; a pile short of it goes to zero, no debt and no credit.
    pub fn moved(&self, marks: i32, score: u8, potential: u8, draw: u32) -> Option<i32> {
        let price = self.price_for(marks, score, potential)?;
        let size = marks.unsigned_abs();
        (draw < self.odds(size, price)).then(|| {
            let left = size.saturating_sub(price);
            marks.signum() * i32::try_from(left).unwrap_or(i32::MAX)
        })
    }

    /// The chance a pile of `marks` (its size; the sign is the caller's) moves its stat at a
    /// check against `price`, out of [`ODDS_SCALE`]: 0 while `quarter × marks < price`, else
    /// `marks^p / (marks^p + price^p)` with the pile counted up to eight times the price.
    /// Integers only: both are scaled to the price first (`marks × 65 536 / price` against
    /// 65 536), which keeps every power up to [`MAX_POWER`] within `u128`.
    pub fn odds(&self, marks: u32, price: u32) -> u32 {
        let price = u64::from(price.max(1));
        let marks = u64::from(marks);
        if marks * u64::from(self.quarter) < price {
            return 0;
        }
        let scale = u64::from(ODDS_SCALE);
        let m = u128::from(marks.min(PILE_CAP * price) * scale / price);
        let power = u32::from(self.odds_power);
        let num = m.pow(power);
        let den = num + u128::from(scale).pow(power);
        (num * u128::from(scale) / den) as u32
    }
}

impl super::table::Rules for StatTraining {
    const PATH: &'static str = "data/stats.toml";
    type File = File;

    fn resolve(file: File, _: &super::Content) -> Result<Self, String> {
        Self::checked(file)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::table::Rules as _;
    use crate::test_support::refused_by;

    fn parse(text: &str) -> Result<StatTraining, String> {
        StatTraining::read(text, &Default::default())
    }

    const HEAD: &str = "[training]\nprice_base = 20\nprice_per_point = 10\nramp_divisor = \
                        4\nodds_power = 3\nquarter = 4\ndrop_share = 2\n";

    /// A chance out of [`ODDS_SCALE`] in whole percent, rounded.
    fn percent(odds: u32) -> u32 {
        (odds * 100 + ODDS_SCALE / 2) / ODDS_SCALE
    }

    #[test]
    fn the_price_is_linear_to_the_potential_and_ramps_past_it() {
        let t = parse(HEAD).unwrap();
        assert!(!t.is_active());
        // The design's table (§4.2): the base, then the 1st to 6th point past the potential.
        assert_eq!(t.price(14, 16), 160);
        assert_eq!(
            t.price(13, 14),
            150,
            "the point reaching the potential costs the base"
        );
        let past: Vec<u32> = (1..=6).map(|over| t.price(14, 15 - over)).collect();
        assert_eq!(past, [240, 400, 640, 960, 1360, 1840]);
        let past: Vec<u32> = (1..=6).map(|over| t.price(35, 36 - over)).collect();
        assert_eq!(past, [555, 925, 1480, 2220, 3145, 4255]);
        assert_eq!(t.price(6, 1), 920);
        // The drop: half the base of the point lost, never ramped.
        assert_eq!(t.drop_price(14), 75);
        assert_eq!(t.drop_price(6), 35);
        assert_eq!(t.drop_price(35), 180);
        assert_eq!(t.price_for(0, 14, 16), None);
        assert_eq!(t.price_for(5, 14, 14), Some(240));
        assert_eq!(t.price_for(-5, 14, 14), Some(75));
    }

    #[test]
    fn the_odds_are_the_cube_with_the_quarter_rule() {
        let t = parse(HEAD).unwrap();
        // §4.3's column, at a price of 160.
        let at = |share: u32| percent(t.odds(160 * share / 100, 160));
        assert_eq!(at(24), 0, "under a quarter: out of play");
        assert_eq!(at(25), 2);
        assert_eq!(at(50), 11);
        assert_eq!(at(75), 30);
        assert_eq!(at(100), 50);
        assert_eq!(at(125), 66);
        assert_eq!(at(150), 77);
        assert_eq!(at(200), 89);
        assert_eq!(at(300), 96);
        // Exact at the price, capped at eight times it.
        assert_eq!(t.odds(160, 160), ODDS_SCALE / 2);
        assert_eq!(t.odds(8 * 160, 160), t.odds(100 * 160, 160));
        assert!(t.odds(u32::MAX, 160) < ODDS_SCALE);
        // The worst price the fields can hold still computes.
        let mut worst = t.clone();
        (worst.price_base, worst.price_per_point, worst.ramp_divisor) = (u16::MAX, u16::MAX, 1);
        worst.odds_power = MAX_POWER;
        let price = worst.price(40, 1);
        assert!(worst.odds(price, price).abs_diff(ODDS_SCALE / 2) <= 1);
        assert!(worst.odds(u32::MAX, price) < ODDS_SCALE);
    }

    #[test]
    fn a_check_under_the_odds_moves_the_stat_and_pays_the_price() {
        let t = parse(HEAD).unwrap();
        // At 10 a rise costs 120 below the potential and 180 at it; a drop from 14 costs 75.
        for (marks, score, potential, left) in [
            (240, 10, 18, 120),
            (240, 10, 10, 60),
            (60, 10, 18, 0), // short of the price: no debt
            (-100, 14, 16, -25),
            (-30, 14, 16, 0), // and no credit
        ] {
            let price = t.price_for(marks, score, potential).unwrap();
            let odds = t.odds(marks.unsigned_abs(), price);
            assert!(odds > 0, "{marks} at {score} is in play");
            let moved = |draw| t.moved(marks, score, potential, draw);
            assert_eq!(moved(odds - 1), Some(left), "{marks} at {score}");
            assert_eq!(moved(odds), None, "{marks} at {score}");
        }
        // Out of play, no draw moves it.
        for marks in [0, 29, -18] {
            assert_eq!(t.moved(marks, 14, 18, 0), None, "{marks}");
        }
    }

    #[test]
    fn rules_are_validated() {
        let rule = |chance: u32| {
            format!(
                "{HEAD}[[training.use]]\nstat = \"strength\"\non = \"blow\"\nchance = {chance}\n"
            )
        };
        let t = parse(&rule(5)).unwrap();
        assert!(t.is_active());
        assert_eq!(t.rules(StatUse::Blow).count(), 1);
        assert_eq!(t.rules(StatUse::Dig).count(), 0);
        refused_by(
            parse,
            &[
                (
                    HEAD.replace("divisor = 4", "divisor = 0"),
                    "ramp_divisor must be at least 1",
                ),
                (
                    HEAD.replace("odds_power = 3", "odds_power = 6"),
                    "odds_power 6 is more than",
                ),
                (rule(5).replace("strength", "luck"), "unknown stat `luck`"),
            ],
        );
    }

    #[test]
    fn deeds_are_validated() {
        let deed = |takes: &str| {
            format!("{HEAD}[[training.deed]]\nstat = \"toughness\"\non = \"starved\"\n{takes}\n")
        };
        let t = parse(&deed("chance = 50")).unwrap();
        assert!(!t.is_active(), "deeds alone train nothing");
        let rule = t.deeds(StatDeed::Starved).next().unwrap();
        assert_eq!((rule.chance, rule.marks), (Some(50), None));
        assert_eq!(t.deeds(StatDeed::Caught).count(), 0);
        let t = parse(&deed("marks = 15")).unwrap();
        assert_eq!(t.deeds(StatDeed::Starved).next().unwrap().marks, Some(15));
        let idle = deed("marks = 5").replace("starved", "idle");
        refused_by(parse, &[(idle, "unknown variant `idle`")]);
    }

    /// The quarter rule as a check reads it.
    #[test]
    fn a_stat_is_in_play_from_a_quarter_of_the_price() {
        let t = parse(HEAD).unwrap();
        assert!(!t.in_play(0, 75));
        assert!(!t.in_play(-18, 75));
        assert!(t.in_play(-19, 75));
        assert!(t.in_play(40, 160));
        assert!(!t.in_play(39, 160));
    }

    #[test]
    fn a_potion_use_names_its_own_stat() {
        let drank = format!("{HEAD}[[training.use]]\non = \"drank\"\nchance = 100\n");
        let t = parse(&drank).unwrap();
        assert_eq!(t.rules(StatUse::Drank).next().map(|r| r.stat), Some(None));
    }

    /// Every use there is trains a stat in the shipped rules: one no rule heard would be reported
    /// for nothing, unseen.
    #[test]
    fn every_use_trains_some_stat() {
        use serde::de::{IntoDeserializer, value::Error};
        // The type's own names, all of them, as its refusal of another lists them.
        let other: Result<StatUse, Error> = StatUse::deserialize("?".into_deserializer());
        let names = other.expect_err("no use").to_string();
        let names: Vec<&str> = names.split('`').skip(3).step_by(2).collect();
        assert!(names.contains(&"burdened") && names.contains(&"elixir"));
        let content = crate::test_support::builtin();
        for name in names {
            let used: Result<StatUse, Error> = StatUse::deserialize(name.into_deserializer());
            let used = used.expect(name);
            let named = matches!(used, StatUse::Drank | StatUse::Elixir);
            let mut rules = content.stat_training().rules(used);
            assert!(rules.any(|r| r.stat.is_some() != named), "{name}");
        }
    }
}
