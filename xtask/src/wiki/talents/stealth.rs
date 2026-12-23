//! What the stealth talents do, in the wiki's words (`ascmearc_simulation::talent::StealthEffect`):
//! one arm a variant, beside the area's enum and sum in
//! `ascmearc-simulation/src/talent/stealth.rs`.

use crate::wiki::util::signed;
use ascmearc_simulation::content::{Content, Ref, StatusDef};
use ascmearc_simulation::talent::StealthEffect;

/// What `effect` does, as the talents' tables say it.
pub(super) fn text(content: &Content, effect: &StealthEffect) -> String {
    let percent = |v: i32| format!("{} %", signed(v));
    let status = |id: &Ref<StatusDef>| content.status(id.id()).name.clone();
    match effect.clone() {
        StealthEffect::FootstepsPercent { value } => format!("footsteps {}", percent(value)),
        StealthEffect::Hide { value } => format!(
            "[Hide](skill-uses.md#hide-quiet-notice-listen) {}: {} to notice",
            signed(value),
            if value < 0 { "easier" } else { "harder" }
        ),
        StealthEffect::Quiet { value } => format!(
            "[Quiet](skill-uses.md#hide-quiet-notice-listen) {}: your steps and doors {} to \
             hear",
            signed(value),
            if value < 0 { "easier" } else { "harder" }
        ),
        StealthEffect::SneakStep { value } => format!(
            "+{value} to your sneak multiplier: a sneak attack's damage is rolled {value} time{} \
             more",
            if value == 1 { "" } else { "s" }
        ),
        StealthEffect::SneakReach { value } => {
            format!("your shots, throws, and attack spells sneak-attack {value} cells farther")
        }
        StealthEffect::SneakKillStatus { status: id } => format!(
            "a sneak attack of yours that kills leaves you {} (1 degree)",
            status(&id)
        ),
        StealthEffect::SeesUnaware => "you see which creatures in view have not noticed you: \
                                      look mode says \"unaware of you\", and their glyphs are \
                                      drawn a shade cooler, breathing slowly (standing still \
                                      with reduced effects)"
            .to_string(),
        StealthEffect::SilentUnburdened => "no footsteps at all while Unburdened".to_string(),
        StealthEffect::Fade { cooldown } => {
            let lasts = (content.status_id("invisible"))
                .and_then(|s| content.status(s).eases)
                .unwrap_or_default();
            format!(
                "active (no time, no mana; heard as chanting): you are {} for {lasts} seconds (no \
                 creature sees you unless it sees the invisible or has no eyes), then cannot fade \
                 again for {cooldown} seconds from the fading; refused while Silenced",
                content
                    .status_id("invisible")
                    .map_or("invisible", |s| &content.status(s).name)
            )
        }
        StealthEffect::AttackNoisePercent { value } => {
            format!("the noise of your attacks {}", percent(value))
        }
        StealthEffect::PickLock => "the Pick lock ability without Open lock".to_string(),
        StealthEffect::Steal => "the Steal ability without the Steal skill".to_string(),
        StealthEffect::Feint { value } => {
            format!("+{value} to your feint roll as you attack (Bluff)")
        }
        StealthEffect::AmbushThreat { value } => format!(
            "attacks on a creature that has not seen you threaten a critical {value} lower \
             (never below 3)"
        ),
        StealthEffect::Lurk { hide } => format!(
            "passive: while you wait (a wait, each turn of a search or a rest), \
             [Hide](skill-uses.md#hide-quiet-notice-listen) {} on top of stillness's; a hostile \
             that steps up beside you then without having noticed you takes your blow at once, \
             a sneak attack; at most one such blow a turn",
            signed(hide)
        ),
    }
}
