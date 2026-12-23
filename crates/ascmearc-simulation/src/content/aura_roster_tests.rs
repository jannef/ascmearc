//! The bearers of auras and innate statuses:
//! what every aura and innate status holds to, whoever bears it.

use crate::test_support::builtin;

/// It meets cold resistance.
#[test]
fn an_aura_that_makes_sluggish_is_cold() {
    let content = builtin();
    let cold = content.damage_type_id("cold");
    for def in &content.creatures {
        if let Some(aura) = &def.aura
            && content.status(aura.status).id == "sluggish"
        {
            assert_eq!(aura.kind, cold, "{}", def.id);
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
