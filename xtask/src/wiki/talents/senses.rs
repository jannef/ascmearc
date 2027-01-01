//! What the senses talents do, in the wiki's words (`ascmearc_simulation::talent::SensesEffect`):
//! one arm a variant, beside the area's enum and sum in `ascmearc-simulation/src/talent/senses.rs`.

use crate::wiki::util::signed;
use ascmearc_simulation::content::{Content, Ref, StatusDef};
use ascmearc_simulation::talent::SensesEffect;

/// What `effect` does, as the talents' tables say it.
pub(super) fn text(content: &Content, effect: &SensesEffect) -> String {
    let percent = |v: i32| format!("{} %", signed(v));
    let status = |id: &Ref<StatusDef>| content.status(id.id()).name.clone();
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
        SensesEffect::Blind { senses } => format!(
            "you see nothing and feel the cells beside you; every living creature within {senses} \
             cells shows through any wall, and what is not alive only as it touches you"
        ),
        SensesEffect::SensesLiving => "you sense every living creature on the land around you, \
                                       on a dungeon floor everywhere on it, through any wall; \
                                       never the undead or other things without life"
            .to_string(),
        SensesEffect::ForgetsFloors => {
            "the map of every floor you leave is wiped: coming back, you find your way anew"
                .to_string()
        }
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
        SensesEffect::SightPercent { value } => {
            format!("sight {} % (on the land and below it)", signed(value))
        }
        SensesEffect::InnerLight { light } => {
            format!(
                "you always shed a faint light reaching {} cell (everyone sees it)",
                content.light(light.id()).radius
            )
        }
        SensesEffect::LanternLight { light } => {
            format!(
                "your lantern burns brighter: its light reaches {} cells",
                content.light(light.id()).radius
            )
        }
    }
}
