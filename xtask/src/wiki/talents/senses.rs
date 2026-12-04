//! What the senses talents do, in the wiki's words (`ascmearc_core::talent::SensesEffect`, #1495):
//! one arm a variant, beside the area's enum and sum in `ascmearc-core/src/talent/senses.rs`.

use crate::wiki::util::signed;
use ascmearc_core::content::Content;
use ascmearc_core::talent::SensesEffect;

/// What `effect` does, as the talents' tables say it.
pub(super) fn text(content: &Content, effect: &SensesEffect) -> String {
    let percent = |v: i32| format!("{} %", signed(v));
    let status = |id: &str| {
        (content.status_id(id)).map_or_else(|| id.to_string(), |s| content.status(s).name.clone())
    };
    match effect.clone() {
        SensesEffect::Notice { value } => format!(
            "[Notice](skill-uses.md#hide-quiet-notice-listen) {}: you notice those keeping \
             out of sight {}",
            signed(value),
            if value < 0 { "later" } else { "sooner" }
        ),
        SensesEffect::Listen { value } => format!(
            "[Listen](skill-uses.md#hide-quiet-notice-listen) {}: you hear {} sounds",
            signed(value),
            if value < 0 { "only louder" } else { "fainter" }
        ),
        SensesEffect::ThresholdPercent { value } => {
            format!("the light your eyes need {}", percent(value))
        }
        SensesEffect::Darkvision { value } => format!("darkvision {} cells", signed(value)),
        SensesEffect::Vision { profile } => format!(
            "your eyes are of the [{}](vision.md#the-four-types) type, whatever your race's",
            (content.vision(&profile)).map_or(profile.clone(), |v| v.name.to_lowercase())
        ),
        SensesEffect::Scent { status: id, radius } => format!(
            "smells creatures that are {} in line of sight within {radius} cells, however dark: \
             their cells are shown, though they are not noticed",
            status(&id).to_lowercase()
        ),
        SensesEffect::NightSight { value } => {
            format!("overworld sight at night {} cells", signed(value))
        }
        SensesEffect::DaySight { value } => {
            format!("overworld sight by day {} cells", signed(value))
        }
        SensesEffect::InnerLight { light } => {
            let reach = |id: &str| (content.light_id(id)).map_or(0, |l| content.light(l).radius);
            format!(
                "you always shed a faint light reaching {} cell (everyone sees it)",
                reach(&light)
            )
        }
        SensesEffect::LanternLight { light } => {
            let reach = |id: &str| (content.light_id(id)).map_or(0, |l| content.light(l).radius);
            format!(
                "your lantern burns brighter: its light reaches {} cells",
                reach(&light)
            )
        }
    }
}
