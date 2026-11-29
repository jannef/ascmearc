//! Divine wrath (`docs/dev/prayer.md` "Divine wrath"; the design
//! `docs/design/prayer-streamlined.md` §2.5): the one source of divine punishment. Whatever
//! angers a god calls [`World::divine_wrath`] with its [`Trigger`], and nothing punishes in a
//! god's name any other way.
//!
//! - **The line**: the caller's (a prayer's is its face's or faith's `weary`, a heretic
//!   prayer's `heresy`; a rite's its own, `world/classes/rite.rs`), said first.
//! - **The tier**: the strain now, after the act has added its own, read against `prayer.toml`'s
//!   `[wrath]` (`WrathTiers::tier`): the strain is how angry the god is; never below the least
//!   tier the caller asks (an offence's `least_wrath`, `sacrifice.rs`; minor for every other).
//! - **The outcome**: one draw by weight among the tier's rows of
//!   `data/outcomes/divine_wrath.toml`, keyed `wrath/<trigger>/<n>`, `<n>` the run's count of
//!   wrath rolls so far (`Progress::wrath`, which the roll raises); it befalls the player where
//!   they stand (`World::befall`, as an old altar's bane does), with whatever the outcome draws.
//!
//! Nothing without the prayer's rules or the table (fixtures).

use crate::action::Event;
use crate::content::{OutcomeDef, OutcomeTier};
use crate::lang::Msg;
use crate::rng::draw;
use crate::world::World;

/// What angered the god: each trigger keys its own draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::world) enum Trigger {
    /// A rite worked on an old altar that still answers, or on the other side's altar
    /// (`world/classes/rite.rs`).
    Rite,
    /// A prayer that asked too much: it found the strain above the patience (`pray.rs`).
    Weary,
    /// A prayer at a living altar of the other side (`heresy.rs`).
    Heresy,
    /// An offering that offends the god (`sacrifice.rs`).
    Offence,
}

impl Trigger {
    /// Its key in the draw's label: `wrath/<key>/<n>`.
    const fn key(self) -> &'static str {
        match self {
            Trigger::Rite => "rite",
            Trigger::Weary => "weary",
            Trigger::Heresy => "heresy",
            Trigger::Offence => "offence",
        }
    }
}

impl World {
    /// The god's wrath falls on the player for `trigger` (module docs): `line` said, then one
    /// outcome of the tier the strain picks, `least` at the least.
    pub(in crate::world) fn divine_wrath(
        &mut self,
        trigger: Trigger,
        line: Msg,
        least: OutcomeTier,
        events: &mut Vec<Event>,
    ) {
        let content = self.content.clone();
        let (Some(rules), Some(table)) = (content.prayer(), content.divine_wrath()) else {
            return;
        };
        let tier = rules.wrath.tier(self.strain_now()).max(least);
        let n = self.state.progress.wrath;
        self.state.progress.wrath = n.saturating_add(1);
        let rows: Vec<&OutcomeDef> = (table.outcomes.iter()).filter(|o| o.tier == tier).collect();
        let drawn = draw!(self, "wrath/{}/{n}", trigger.key())
            .weighted(&rows, |o| o.weight)
            .copied();
        self.say(line);
        if let Some(outcome) = drawn {
            let here = self.player_pos();
            self.befall(outcome, here, events);
        }
    }
}
