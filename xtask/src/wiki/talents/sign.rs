//! What the sign talents do, in the wiki's words (`ascmearc_simulation::talent::SignEffect`): one
//! arm a variant, beside the area's enum and sum in `ascmearc-simulation/src/talent/sign.rs`.

use super::{cooldown_for, sign_cooldown};
use ascmearc_simulation::content::{Content, Ref, SignActive, StatusDef};
use ascmearc_simulation::talent::SignEffect;

/// What `effect` does, as the talents' tables say it.
pub(super) fn text(content: &Content, effect: &SignEffect) -> String {
    let status = |id: &Ref<StatusDef>| content.status(id.id()).name.clone();
    match effect.clone() {
        SignEffect::Blaze {
            radius,
            damage,
            damage_type,
            fire,
            burns,
            cooldown,
            ..
        } => {
            let kind = content.damage_type(damage_type.id()).name.to_lowercase();
            let light = content.light(fire.id()).radius;
            let until = (content.status(cooldown.id()).eases)
                .map_or_else(String::new, |s| format!(" for {} h", s / 3600));
            format!(
                "active (the time of a cast; not on the overworld): a burst of radius {radius} \
                 around you, {damage} {kind} damage (one roll) to every creature in it but you, \
                 whole to each; it melts the ice it reaches and leaves a fire on every walkable \
                 cell of it but yours, its light reaching {light} cells, for {burns} s; then \
                 {}{until}",
                status(&cooldown)
            )
        }
        SignEffect::HornsGrace {
            cures,
            diseases,
            cooldown,
            degrees,
        } => {
            let names: Vec<String> = cures.iter().map(status).collect();
            format!(
                "active (the time of a wait): {} end and the first {diseases} of the diseases \
                 that show are shaken off (refused with nothing to mend); then {}",
                names.join(" and "),
                cooldown_for(content, cooldown, degrees)
            )
        }
        SignEffect::HornOfPlenty { per_level, degrees } => format!(
            "Horn's grace also gives back {per_level} hit point per level (never past your \
             maximum; it may then be used with only wounds to mend), and leaves {} instead",
            sign_cooldown(content, SignActive::HornsGrace, degrees)
        ),
        SignEffect::Stare {
            range,
            status: id,
            severity,
            cooldown,
            degrees,
        } => {
            let (cost, eases) = (content.status(id.id()).cost, content.status(id.id()).eases);
            let eases =
                eases.map_or_else(String::new, |e| format!(", a degree easing every {e} s"));
            format!(
                "active (the time of a wait, silent): a hostile you see within {} cells that \
                 sees you suffers {} at {severity} degrees (its actions cost {cost} %{eases}); \
                 one that does not see you is not held, and the cooldown waits; then {}",
                range,
                status(&id),
                cooldown_for(content, cooldown, degrees)
            )
        }
        SignEffect::PetrifyingGaze { severity, degrees } => format!(
            "the Transfixing stare leaves {severity} degrees of its status, and leaves {} instead",
            sign_cooldown(content, SignActive::TransfixingStare, degrees)
        ),
        SignEffect::Wildfire { radius, damage } => {
            format!("Blaze bursts out to radius {radius} and does {damage} instead")
        }
        SignEffect::FireBreath {
            name,
            range,
            length,
            damage,
            damage_type,
            cooldown,
            degrees,
            ..
        } => {
            let kind = (content.damage_type_id(&damage_type)).map_or(damage_type.clone(), |d| {
                content.damage_type(d).name.to_lowercase()
            });
            // A gift's breath named apart from its gift: "Frost breath: active ...".
            let named = name.map_or_else(String::new, |n| format!("{n}: "));
            format!(
                "{named}active (the time of a cast; not on the overworld), aimed at a cell within {} \
                 cells: a bolt along the line toward it and on, {length} cells long or to the \
                 first wall, {damage} {kind} damage (one roll) to everyone on it; then {}",
                range,
                cooldown_for(content, cooldown, degrees)
            )
        }
        SignEffect::HoundsBay {
            status: id,
            severity,
            cooldown,
        } => {
            let eases = (content.status(id.id()).eases)
                .map_or_else(String::new, |e| format!(", a degree easing every {e} s"));
            format!(
                "active (the time of a wait; not on the overworld): a howl of loudness {}; \
                 every hostile that hears it and whose level is below yours suffers {} at \
                 {severity} degrees (it runs from you while a step takes it farther{eases}); \
                 no check; then {}",
                ascmearc_simulation::noise::HOWL_NOISE,
                status(&id),
                cooldown_for(content, cooldown, 1)
            )
        }
    }
}
