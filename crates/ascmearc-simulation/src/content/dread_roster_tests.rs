//! The dread sort: what every dread type holds to.
//! Dread is a flag, not a tier: a dread type keeps the rarity it had.

use crate::test_support::builtin;

#[test]
fn no_unique_is_dread() {
    // A unique (the layer keepers, the demilich) is placed by its own rules, never dread-drawn.
    let content = builtin();
    for def in content.creature_defs() {
        assert!(
            !(def.unique && def.dread),
            "{}: a unique is never dread",
            def.id
        );
    }
}

#[test]
fn only_a_dread_type_or_a_unique_that_speaks_has_a_first_sight_line() {
    // §9 channel 4: every dread type gets one; the traits do not. A unique with last words
    // says who it was at first sight too (the fallen of the Ring, #4660).
    let content = builtin();
    for def in content.creature_defs() {
        assert_eq!(
            def.first_sight.is_some(),
            def.dread || (def.unique && def.last_words.is_some()),
            "{}: a first-sight line exactly when dread, or a unique that speaks",
            def.id
        );
    }
    for template in content.templates().iter() {
        if let Some(made) = &template.creature {
            assert_eq!(made.first_sight.is_some(), made.dread, "{}", template.id);
        }
    }
}

#[test]
fn every_leaving_is_laid() {
    use super::Leaving;
    let content = builtin();
    for leaving in [
        Leaving::Statue,
        Leaving::Web,
        Leaving::AcidPit,
        Leaving::TornCloth,
    ] {
        assert!(content.leaving(leaving).is_some(), "{leaving:?} is laid");
    }
}
