//! The bearers of auras and innate statuses (design `docs/design/monster-dread.md` §6, #1128):
//! what every aura and innate status holds to, whoever bears it.

use crate::test_support::builtin;

#[test]
fn the_auras_keep_to_the_sort() {
    let content = builtin();
    let cold = content.damage_type_id("cold");
    for def in &content.creatures {
        let Some(aura) = &def.aura else {
            continue;
        };
        let id = &def.id;
        // The deeper the bearer, the harder its check; never past what a check may be.
        if let Some((_, difficulty)) = aura.check {
            assert!(
                (12..=24).contains(&difficulty),
                "{id}: difficulty {difficulty}"
            );
        }
        // A cold aura meets cold resistance.
        if content.status(aura.status).id == "sluggish" {
            assert_eq!(aura.kind, cold, "{id}: the cold aura is cold");
        }
    }
}

#[test]
fn every_innate_status_strikes_back() {
    let content = builtin();
    for def in &content.creatures {
        // The aura's cousin for the thing that hurts to hit.
        for &s in &def.innate {
            assert!(
                content.status(s).retaliates.is_some(),
                "{}: retaliates",
                def.id
            );
        }
    }
}
