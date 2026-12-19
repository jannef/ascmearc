//! The summoners (#520): every type with a summoning carries the `summoner` tag and one of
//! another tribe, and every `summoner` summons; every one but a rooted gate (#1295) has mana.

use crate::content::Trait;
use crate::test_support::builtin;

/// The summoners of #520 by id.
const ROSTER: &[&str] = &["goblin_wizard", "necromancer", "dark_wizard"];

#[test]
fn every_summoner_summons_and_belongs_to_another_tribe() {
    let content = builtin();
    let tagged: Vec<_> = content.kinds_in("summoner", None).collect();
    assert!(tagged.len() >= ROSTER.len());
    for (i, def) in content.creatures.iter().enumerate() {
        let is_tagged = tagged.iter().any(|c| usize::from(c.0) == i);
        assert_eq!(
            def.summon.is_some(),
            is_tagged,
            "{}: a summoning goes with the `summoner` tag",
            def.id
        );
        if is_tagged {
            assert!(
                (def.traits.iter()).any(|t| {
                    let t = &content.traits()[t.place()];
                    t.means.is_none() && t.id != "summoner" && t.id != "caster"
                }),
                "{}: a summoner is of some other tribe too",
                def.id
            );
            // A rooted gate's summoning costs nothing (#1295): its cooldown and `most` limit it.
            assert!(
                def.base_mana > 0 || def.traits.has(Trait::Rooted),
                "{}: summoning costs mana",
                def.id
            );
        }
    }
}
