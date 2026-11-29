//! Worship (`docs/dev/prayer.md` "Worship"; the design `docs/design/sacrifice.md` §2.1 step 3,
//! §2.5): what a prayer is where the player's god is near and there is nothing to ask of it.
//!
//! - **Where**: a hearer that takes worship ([`Hearer::worships`]): a living altar of the
//!   player's side, any living altar for a faith of no side (the Big Ones), and an unholy place
//!   for one who communes with the dark. Away from those nothing changes: a prayer with nothing
//!   to mend is refused free, and a god that does not hear is silent.
//! - **When** (`World::pray_to`): nothing among the uses held ails the player, or their god does
//!   not hear them (Unheard, Shunned), whatever ails them.
//! - **What**: a cast's time, the `worship` line; then, while the score with their god is below
//!   `piety.toml`'s `[worship] cap` and fewer than `daily` worships have counted since the last
//!   dawn (06:00), `piety` added, never past the cap (a band crossed says its note); at the cap
//!   or above the `worship_full` line, else with the day's worships done the `worship_today`
//!   line. It works from any depth below the cap. No price, no strain, no wrath, no draw.
//!
//! The day is kept in `Progress::worship` ([`Worshipped`]): when the last worship that counted
//! was, and how many counted since the dawn before it.

use super::pray::{Hearer, Prayed};
use crate::content::{ActionKind, FaithId, WorshipRules};
use crate::time::{DAWN, GameTime};
use crate::world::{Spent, World};
use serde::{Deserialize, Serialize};

/// The player's last worship that counted (saved in `Progress::worship`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Worshipped {
    /// When it was.
    pub(crate) at: GameTime,
    /// How many worships counted from the dawn before `at` to `at`.
    pub(crate) count: u8,
}

impl Worshipped {
    /// How many worships have counted since the last dawn before `now`: none once a dawn has
    /// come since `at`.
    pub(crate) fn today(&self, now: GameTime) -> u8 {
        if self.at.next_at(DAWN) <= now {
            0
        } else {
            self.count
        }
    }
}

impl World {
    /// Whether a prayer to `hearer` may be worship: the place takes it, the player's god keeps
    /// an opinion, and the rules have `[worship]`.
    pub(super) fn takes_worship(&self, hearer: &Hearer) -> bool {
        let Some(rules) = self.content.piety() else {
            return false;
        };
        hearer.worships
            && rules.worship.is_some()
            && (hearer.asks).is_some_and(|f| rules.table(f).is_some())
    }

    /// The player worships `hearer`'s god (module docs).
    pub(super) fn worship(&mut self, hearer: Hearer) -> (Spent, Prayed) {
        let content = self.content.clone();
        let (Some(rules), Some(faith)) = (content.piety().and_then(|p| p.worship), hearer.asks)
        else {
            return (Spent::Nothing, Prayed::Refused);
        };
        let spent = Spent::Turn(self.price_of(self.state.player, ActionKind::Cast));
        let Hearer { words, face, .. } = hearer;
        self.say(self.prayer_line(words, face, "worship"));
        let score = self.piety_score(faith);
        let now = self.state.time;
        let today = (self.state.progress.worship).map_or(0, |w| w.today(now));
        if score >= rules.cap {
            self.say(self.prayer_line(words, face, "worship_full"));
        } else if today >= rules.daily {
            self.say(self.prayer_line(words, face, "worship_today"));
        } else {
            self.worship_counts(&rules, faith, score, today);
        }
        (spent, Prayed::Worshipped)
    }

    /// A worship that counts: `piety` added to the score with `faith`, never past the cap, and
    /// the day's count written.
    fn worship_counts(&mut self, rules: &WorshipRules, faith: FaithId, score: i32, today: u8) {
        let gain = rules.piety.min(rules.cap - score);
        self.please_god(faith, |_| gain);
        self.state.progress.worship = Some(Worshipped {
            at: self.state.time,
            count: today.saturating_add(1),
        });
    }
}
