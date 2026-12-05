//! Speed curves (#2834, `docs/design/attack-speed.md` §6): every weapon skill's and style's
//! speed, and Two Shields' ease of the slowness, is a straight line from nothing at value 0 to
//! its amount at 100, so every point of value is worth the same (no steps at the tens).

use crate::content::Benefit;
use crate::test_support::CONTENT;

/// Whether `amount` of each value 0 to 100 lies on the straight line from 0 at value 0 to its
/// amount at 100, rounded down; the first value off the line, if any.
fn off_the_line(id: crate::content::WeaponSkillId, amount: fn(&Benefit) -> u8) -> Option<u16> {
    let table = CONTENT.weapon_skills();
    let most = u32::from(amount(&table.benefit(id, 100)));
    (0..=100u16).find(|&v| u32::from(amount(&table.benefit(id, v))) != most * u32::from(v) / 100)
}

#[test]
fn every_skills_speed_rises_straight_to_its_speed_at_100() {
    for (id, skill) in CONTENT.weapon_skills().ids() {
        if let Some(v) = off_the_line(id, |b| b.speed) {
            panic!("`{}`'s speed is off the straight line at {v}", skill.id);
        }
    }
}

#[test]
fn two_shields_eases_the_slowness_straight_to_its_ease_at_100() {
    let table = CONTENT.weapon_skills();
    let id = table.id("two_shields").expect("two_shields");
    assert_eq!(off_the_line(id, |b| b.ease_slow), None);
}
