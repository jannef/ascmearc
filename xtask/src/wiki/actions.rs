//! Action costs, how long an action takes at a normal pace, and everyone's
//! speed.

use super::order;
use super::util::{at_normal_pace, at_speed, capital};
use ascmearc_core::content::{ActionKind, BASE_TURN, Content, NORMAL_COST, price};
use std::fmt::Write as _;

/// This topic's generated files: name and table (`super::generate`).
pub(super) const TABLES: &[(&str, super::Table)] =
    &[("actions.md", action_costs), ("speeds.md", speeds)];

/// What each action costs and how long it takes at a normal pace, and the
/// creature types whose attacks cost something else.
pub(super) fn action_costs(content: &Content) -> String {
    let mut out = String::from("| Action | Cost | Takes at a normal pace |\n|---|---:|---:|\n");
    for &kind in ActionKind::ALL {
        let what = match kind {
            ActionKind::Step => "A step onto normal ground (other ground: see Terrain)",
            ActionKind::Wait => "A creature waiting, or a turn of resting",
            ActionKind::HoldBack => {
                "Holding back: a fighting ability that strikes no foe (Shield wall, Second wind, \
                 Veteran's wind; Step of the wind and Stillness take no time)"
            }
            ActionKind::OpenDoor => "Opening a door",
            ActionKind::CloseDoor => "Closing a door",
            ActionKind::OpenChest => "Opening a chest",
            ActionKind::Unlock => "Unlocking a door or chest with a key (on top of opening it)",
            ActionKind::PickLock => {
                "A try at picking a lock (once it gives, opening the door comes on top)"
            }
            ActionKind::Kick => "Kicking (a door, or a creature)",
            ActionKind::Light => "Lighting or dousing a lantern ready in the Tool slot (`u`)",
            ActionKind::Hood => "Lowering a lit lantern's hood (`u`)",
            ActionKind::Stairs => {
                "Taking stairs, entering a place from the overworld, or walking off an area's edge"
            }
            ActionKind::PickUp => "Picking up (however many stacks)",
            ActionKind::Drop => "Dropping (however many stacks)",
            ActionKind::Melee => {
                "Attacking up close with a bite, a claw, or the like (a weapon, bare hands, and a \
                 shield bash take their own time: see Combat)"
            }
            ActionKind::Shoot => "Shooting (each missile weapon takes its own time: see Combat)",
            ActionKind::Throw => {
                "Throwing something not made for throwing (a throwing weapon: see Combat)"
            }
            ActionKind::Reload => {
                "Reloading a crossbow (after every shot, on top of shooting; a heavy crossbow takes \
                 longer: see Combat)"
            }
            ActionKind::Cast => "Casting a spell (creatures)",
            ActionKind::Wield => "Wielding something, or putting it away",
            ActionKind::Wear | ActionKind::BodyArmor => "Putting something on, or taking it off",
            ActionKind::Ready => "Readying something, or putting it away",
            ActionKind::Eat => "A turn of eating (a meal takes several: see Food and corpses)",
            ActionKind::Read => "Reading a scroll",
            ActionKind::Study => {
                "A turn of reading a grimoire to learn its spell (a reading takes many, by the spell's level)"
            }
            ActionKind::Scribe => {
                "A turn of writing a scroll (the wizard's Scribe: as many as reading its spell's grimoire)"
            }
            ActionKind::CallFamiliar => {
                "A turn of calling a familiar (the witch's Call familiar: an hour's sitting takes many)"
            }
            ActionKind::Dig => "A turn of digging (digging through a wall takes many)",
            ActionKind::Search => {
                "Waiting, which is a turn of searching (searching for a while takes several)"
            }
            ActionKind::Pray => "A turn of praying at an altar (a prayer takes a minute)",
            ActionKind::Drink => {
                "A turn of drinking at a healing spring (a drink takes ten seconds)"
            }
            ActionKind::Decipher => {
                "A turn of making out a scroll without reading it (a try takes ten minutes)"
            }
            ActionKind::Forage => "A turn of foraging in the wild (a forage takes ten minutes)",
            ActionKind::Gather => {
                "A turn of gathering herbs from the glowing fungus (a gather takes five minutes)"
            }
            ActionKind::Temper => {
                "A turn of tempering an item at a forge's anvil (tempering takes ten minutes)"
            }
            ActionKind::Whittle => {
                "A turn of whittling a wooden item with a knife (whittling takes ten minutes)"
            }
            ActionKind::Craft => "A turn of making a recipe (the recipe says how long it takes)",
            ActionKind::Salvage => {
                "A turn of salvaging an item for its materials (salvaging takes ten minutes)"
            }
            ActionKind::Disarm => "Trying to disarm a trap (whatever comes of it)",
            ActionKind::Heal => "Treating yourself with the Heal skill (whatever comes of it)",
            ActionKind::Chat => "Chatting with someone (asking about a topic takes no time)",
            ActionKind::Song => "Singing a song (a bard's inspire)",
            ActionKind::Steal => "Trying to steal from someone, whatever comes of it",
            ActionKind::Tame => "One turn of taming a beast (a try takes several)",
            ActionKind::Intimidate => "Intimidating a foe, whatever comes of it",
            ActionKind::ThrowVoice => "Throwing your voice",
            ActionKind::Climb => {
                "Climbing out of the water onto ice (on top of the step onto the ice)"
            }
        };
        // Equipment actions say which slots take them (data/slots.toml); a kind no slot uses
        // is left out.
        let what = if kind.is_equipment() {
            let slots = slots_of(content, kind);
            if slots.is_empty() {
                continue;
            }
            format!("{what}: {slots}")
        } else {
            what.to_string()
        };
        let cost = content.action_costs().cost(kind);
        let _ = writeln!(
            out,
            "| {what} | {cost} | {} |",
            at_normal_pace(price(cost, BASE_TURN))
        );
    }
    for c in content.creature_defs() {
        if let Some(cost) = c.attack_cost {
            let _ = writeln!(out, "\nThe {}'s attacks cost {cost} each.", c.name);
        }
    }
    out
}

/// Everyone's speed: yours, whatever your race, then every creature's, the
/// quickest first (then by name), with how long a normal action takes each.
pub(super) fn speeds(content: &Content) -> String {
    let mut out = String::from("| Who | Speed | A normal action takes |\n|---|---:|---:|\n");
    let mut all = order::creatures(content);
    all.sort_by_key(|(_, c)| (c.id != "player", std::cmp::Reverse(c.speed)));
    for (_, c) in all {
        let who = if c.id == "player" {
            "You, whatever your race".to_string()
        } else {
            capital(&c.name)
        };
        let _ = writeln!(
            out,
            "| {who} | {} | {} |",
            c.speed,
            at_speed(price(NORMAL_COST, BASE_TURN), c.speed)
        );
    }
    out
}

/// The names of the slots whose action is `kind`, in screen order, lower case after the first:
/// "Head, neck, cloak".
fn slots_of(content: &Content, kind: ActionKind) -> String {
    let names: Vec<String> = (content.slots().iter())
        .filter(|s| s.action == kind)
        .map(|s| s.name.to_lowercase())
        .collect();
    capital(&names.join(", "))
}
