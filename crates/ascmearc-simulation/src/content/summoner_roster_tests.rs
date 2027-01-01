//! The summoners: every type with a summoning carries the `summoner` tag and one of
//! another tribe (one of a kind needs none), and every `summoner` summons; every one but a rooted gate has mana.

use crate::content::Trait;
use crate::test_support::builtin;

#[test]
fn every_summoner_summons_and_belongs_to_another_tribe() {
    let content = builtin();
    let summoner = content.trait_id("summoner").expect("summoner");
    assert!(content.kinds_tagged("summoner").count() > 0);
    for def in content.every_creature() {
        let is_tagged = def.traits.has(summoner);
        assert_eq!(
            def.summon.is_some(),
            is_tagged,
            "{}: a summoning goes with the `summoner` tag",
            def.id
        );
        if is_tagged {
            assert!(
                def.unique
                    || (def.traits.iter()).any(|t| {
                        let t = &content.traits()[t.place()];
                        t.means.is_none() && t.id != "summoner" && t.id != "caster"
                    }),
                "{}: a summoner is of some other tribe too",
                def.id
            );
            // A rooted gate's summoning costs nothing: its cooldown and `most` limit it.
            assert!(
                def.base_mana > 0 || def.traits.has(Trait::Rooted),
                "{}: summoning costs mana",
                def.id
            );
        }
    }
}
