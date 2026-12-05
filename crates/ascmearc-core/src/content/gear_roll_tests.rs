//! What a creature type's gear lines roll (`gear::roll`) for a roster's tests: its racial weapon
//! on the first draw of its line, and what it rolls for a slot held (#2931: rigged, not counted
//! over seeds).

use super::Content;
use crate::content::CreatureId;
use crate::kit::Pack;

/// The gear of `creature` rolled at item level 10 on a stream whose first draw (the racial
/// weapon's line, the first, `content/gear.rs`) comes to `roll` of 100.
pub(crate) fn rolled_on(content: &Content, creature: CreatureId, roll: u32) -> Pack {
    let mut rng = crate::test_support::drawing("gear", &[(100, roll)]);
    crate::gear::roll(content, &mut rng, creature, 10)
}

/// Whether `creature`'s racial weapon line comes up on its last draw under its chance (the
/// weapon in its pack, held) and not on a draw of its chance (no weapon).
pub(crate) fn wields_its_racial_weapon(content: &Content, creature: CreatureId) -> bool {
    let gear = &content.creature(creature).gear;
    let Some(weapon) = gear.racial_weapon else {
        return false;
    };
    let chance = u32::from(gear.lines[0].chance);
    let held = |roll| {
        let pack = rolled_on(content, creature, roll);
        (pack.items.iter().enumerate()).any(|(i, s)| s.object == weapon && pack.equipment.holds(i))
    };
    held(chance - 1) && !held(chance)
}

/// Whether every piece `creature` rolls for a slot over a few streams is held (an invariant of
/// each roll).
pub(crate) fn holds_what_takes_a_slot(content: &Content, creature: CreatureId) -> bool {
    (0..30).all(|seed| {
        let pack = crate::gear::roll(
            content,
            &mut crate::rng::Rng::gear(seed, "test"),
            creature,
            10,
        );
        (pack.items.iter().enumerate())
            .all(|(i, s)| content.object(s.object).slot.is_none() || pack.equipment.holds(i))
    })
}

/// Whether `creature` rolls no weapon over a few streams (an invariant of each roll).
pub(crate) fn rolls_no_weapon(content: &Content, creature: CreatureId) -> bool {
    (0..30).all(|seed| {
        let pack = crate::gear::roll(
            content,
            &mut crate::rng::Rng::gear(seed, "test"),
            creature,
            10,
        );
        (pack.items.iter()).all(|s| {
            let object = content.object(s.object);
            object.attack.is_none() && object.launches.is_none()
        })
    })
}
