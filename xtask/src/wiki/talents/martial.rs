//! What the martial talents do, in the wiki's words (`ascmearc_core::talent::MartialEffect`, #1495):
//! one arm a variant, beside the area's enum and sum in `ascmearc-core/src/talent/martial.rs`.

use super::resource_name;
use ascmearc_core::content::Content;
use ascmearc_core::talent::MartialEffect;

/// What `effect` does, as the talents' tables say it.
pub(super) fn text(content: &Content, effect: &MartialEffect) -> String {
    let status = |id: &str| {
        (content.status_id(id)).map_or_else(|| id.to_string(), |s| content.status(s).name.clone())
    };
    match effect.clone() {
        MartialEffect::Rage {
            resource: id,
            stages,
        } => {
            let rage = content.resource_id(&id).map(|r| content.resource(r));
            let gain = rage.map_or(id.clone(), |r| {
                format!("{} {}", r.start, r.name.to_lowercase())
            });
            let brings = rage.and_then(|r| r.status).map_or_else(String::new, |s| {
                format!(
                    ", and you are {} while you hold any",
                    content.status(s).name
                )
            });
            let stages = match stages {
                1 => "a stage".to_string(),
                n => format!("{n} stages"),
            };
            format!(
                "active (the time of a wait): you gain {gain} (see [Resources](resources.md)){brings}; no rage \
                 while it or what follows it lasts. Gives {stages} of [rage](rage.md#stages)"
            )
        }
        MartialEffect::WarCry {
            status: id,
            severity,
            difficulty,
        } => {
            let eases = (content.status_id(&id))
                .and_then(|s| content.status(s).eases)
                .map_or_else(String::new, |e| format!(", a degree easing every {e} s"));
            format!(
                "active (the time of a wait): a roar of loudness {}; every hostile that hears \
                 it, sees you, and has vitals rolls its Willpower against {difficulty} + your \
                 Strength modifier + your Intimidate (see Skills); failed, it suffers {} at \
                 {severity} degrees (it runs from you while a step takes it farther{eases}). \
                 No level cut; with nobody to hear it the roar is still made, its time and cost \
                 spent",
                ascmearc_core::noise::HOWL_NOISE,
                status(&id),
            )
        }
        MartialEffect::RageUnbidden {
            big_share,
            difficulty,
        } => format!(
            "a harm by someone else that takes 1/{big_share} of your maximum hit points is \
             enough to [set you raging](rage.md#when-rage-takes-you), and the Willpower check \
             to master it is {difficulty} harder"
        ),
        MartialEffect::BlindFury => "nothing you do spares a friend, a neutral, or an ally: \
             moving into anyone attacks them, and every attack, sweep, cleave, and cry that \
             picks out foes takes them as foes"
            .into(),
        MartialEffect::Trample { chance, steps } => format!(
            "when your melee blow kills a creature beside you, or drives it back, you have a \
             {chance}% chance to step into the cell it left, at no cost in time; with Cleave, \
             your next blow is chosen from your new cell, starting straight ahead. At most \
             {steps} such steps in one attack. A creature in the way, a wall, deep water, lava, \
             ice, or a trap you know of stops the step"
        ),
        MartialEffect::Unstoppable { statuses, cost } => {
            let names: Vec<String> = statuses.iter().map(|s| status(s)).collect();
            format!(
                "while raging: {} tick nothing, and a blow that would take your last hit point \
                 leaves it for {cost} rage, when you have that much (spending the last of it \
                 ends the rage)",
                names.join(" and ")
            )
        }
        MartialEffect::Charge { per_cell } => format!(
            "active, aimed at a hostile you see: you rush along the straight line to it and \
             strike it once, ending beside it, for {per_cell} more stamina a cell moved (at \
             least 1 cell, the time of the steps, the blow free); creatures passed or left get \
             no free blows, and a wall, a closed door, deep water, a known trap, or a creature \
             you see on the line refuses it"
        ),
        MartialEffect::WhirlingCharge => {
            "your Charge also strikes every hostile beside each cell you pass, in the order \
             passed, each once and the one you charge at only its own blow: free blows, no \
             time, no stamina; one that falls does not stop the charge"
                .to_string()
        }
        MartialEffect::QuiveringPalm {
            status: id,
            severity,
        }
        | MartialEffect::StunningStrike {
            status: id,
            severity,
        } => format!(
            "active (the time of a melee attack), in a direction, nothing in hand: a bare-handed \
             blow; a hit that does damage leaves {severity} degrees of {}",
            status(&id)
        ),
        MartialEffect::WindStep { status: id } => format!(
            "active, taking no time: a degree of {}, so the next action, whatever it is, costs \
             half its time; refused while you are {} already",
            status(&id),
            status(&id)
        ),
        MartialEffect::Stillness { name, statuses } => {
            let names: Vec<String> = statuses.iter().map(|s| status(s)).collect();
            format!(
                "active ({name}), taking no time: whichever of {} you suffer ends at once; \
                 refused with none of them to end",
                names.join(", ")
            )
        }
        MartialEffect::Roundhouse => {
            "active (the time of one kick), any grip: a kick at every hostile beside you, one \
             each, clockwise from the north; neutral and peaceful creatures are left alone; \
             refused with no hostile beside you"
                .to_string()
        }
        MartialEffect::FlurryCost { resource, cost } => format!(
            "each second blow of the flurry spends {cost} {}; with less, there is none",
            resource_name(content, &resource).to_lowercase()
        ),
        MartialEffect::CatchMissiles { resource, cost } => format!(
            "a shot or throw (a trap's too) that would hit you while you hold no weapon and no \
             shield spends {cost} {} by itself and misses, the missile falling at your feet; \
             with less, it hits",
            resource_name(content, &resource).to_lowercase()
        ),
    }
}
