//! The stance menu's rows (#3013; the client's `ui/stance_screen.rs`): every stance the player
//! knows, each with why it may not be taken now ([`Actor::stance_refusal`], the one check, which
//! `stance:` refuses by too: `World::stance_refused`, `frenzy.rs`).

use crate::content::{CombatStance, Content};
use crate::lang::Msg;
use crate::msg;
use crate::perception::PerceptionView;
use crate::world::Actor;

/// Why the player may not take a stance now: the stance menu greys its row with
/// [`StanceRefusal::reason`], and `stance:` says [`StanceRefusal::said`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StanceRefusal {
    /// Their own rage holds them in the frenzy (`frenzy.rs`).
    Raging,
    /// The frenzy, which only rage brings.
    NeedsRage,
    /// The craving's floor is the aggressive stance: no change at all
    /// (`world/character/craving.rs`).
    OneWay,
    /// A stance calmer than the craving's floor.
    Craving,
    /// A martial stance whose weapons (its row's `weapons`) are not in hand.
    NotSoHeld,
}

/// A stance as the stance menu lists it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StanceRow {
    pub stance: CombatStance,
    /// The one the player holds now.
    pub held: bool,
    /// Why it may not be taken now, if it may not.
    pub refused: Option<StanceRefusal>,
}

impl StanceRefusal {
    /// The reason, as the menu says it beside the greyed row: a clause ("your rage holds you").
    pub fn reason(self) -> Msg {
        match self {
            StanceRefusal::Raging => msg::combat::STANCE_RAGING.into(),
            StanceRefusal::NeedsRage => msg::combat::STANCE_ONLY_RAGE.into(),
            StanceRefusal::OneWay => msg::combat::STANCE_ONE_WAY.into(),
            StanceRefusal::Craving => msg::combat::STANCE_CRAVING.into(),
            StanceRefusal::NotSoHeld => msg::ability::NOT_SO_HELD.into(),
        }
    }

    /// The line said as `stance:` is refused: "Your rage holds you in the frenzy.", "The craving
    /// will not let you cower.", "You do not hold the weapons for the wind stance."
    pub fn said(self, stance: CombatStance, content: &Content) -> Msg {
        match self {
            StanceRefusal::Raging => msg::combat::FRENZY_HOLDS.into(),
            StanceRefusal::NeedsRage => msg::combat::FRENZY_NEEDS_RAGE.into(),
            StanceRefusal::OneWay => msg::character::ONE_WAY_TO_FIGHT.into(),
            StanceRefusal::Craving if stance == CombatStance::Coward => {
                msg::character::WILL_NOT_LET_YOU_COWER.into()
            }
            StanceRefusal::Craving => msg::character::WILL_NOT_LET_YOU_HOLD_BACK.into(),
            StanceRefusal::NotSoHeld => {
                Msg::new(msg::combat::STANCE_NOT_HELD).role("stance", content.stance_phrase(stance))
            }
        }
    }
}

impl Actor {
    /// Why it may not take `stance` now, if it may not: its rage holds it, only rage brings the
    /// frenzy, the craving's floor, or a martial stance's weapons not in hand. Whether it knows
    /// the stance is not asked ([`Actor::knows_stance`]).
    pub fn stance_refusal(&self, content: &Content, stance: CombatStance) -> Option<StanceRefusal> {
        if super::frenzy::raging(self, content) {
            return Some(StanceRefusal::Raging);
        }
        if stance == CombatStance::Frenzy {
            return Some(StanceRefusal::NeedsRage);
        }
        if let Some(refusal) = self.craving_refusal(content, stance) {
            return Some(refusal);
        }
        let weapons = &content.stances().get(stance).weapons;
        let held =
            (self.melee_skill(content)).map(|skill| &content.weapon_skills().skill(skill).id);
        match weapons.is_empty() || held.is_some_and(|id| weapons.contains(id)) {
            true => None,
            false => Some(StanceRefusal::NotSoHeld),
        }
    }
}

impl PerceptionView<'_> {
    /// The stances the player may choose among, as the stance menu lists them:
    /// the chosen four, the frenzy while rage holds them in it, then each martial stance they
    /// know, in file order.
    pub fn stances(&self) -> Vec<StanceRow> {
        let (content, player) = (self.content, self.player);
        let frenzy = (player.stance == CombatStance::Frenzy).then_some(CombatStance::Frenzy);
        let martial = (0..content.stances().all().len() - CombatStance::ALL.len())
            .filter_map(|n| u16::try_from(n).ok())
            .map(CombatStance::Martial)
            .filter(|&stance| player.knows_stance(content, stance));
        (CombatStance::CHOSEN
            .into_iter()
            .chain(frenzy)
            .chain(martial))
        .map(|stance| StanceRow {
            stance,
            held: player.stance == stance,
            refused: player.stance_refusal(content, stance),
        })
        .collect()
    }
}
