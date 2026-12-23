//! Animated types generated at load: their ids and order,
//! their numbers by the tier's formulas, what every one of them is, and the files refused.

use super::{ID_PREFIX, Numbers};
use crate::content::Trait;
use crate::stats::Stat;
use crate::test_support::{builtin, refused};

#[test]
fn one_type_per_body_after_the_shared_files_before_every_campaigns() {
    let content = builtin();
    let defs = content.creature_defs();
    let animated: Vec<usize> = (0..defs.len())
        .filter(|&i| defs[i].animated.is_some_and(|a| a.body.is_some()))
        .collect();
    let bodies = &content.animated().bodies;
    assert_eq!(animated.len(), bodies.len());
    // In a row, in body (path) order, each its own family.
    for (n, &i) in animated.iter().enumerate() {
        assert_eq!(i, animated[0] + n, "in a row");
        let def = &defs[i];
        assert_eq!(def.id, format!("{ID_PREFIX}{}", bodies[n].spec.id));
        let a = def.animated.expect("animated");
        assert_eq!((a.body, usize::from(a.family.0)), (Some(n), i));
    }
    assert_eq!(defs[animated[0]].id, "animated_bellows");
    // Every shared type before them, the families after them, the mimics' family next
    // (`content/mimic.rs`), every campaign's after those.
    assert!(defs[..animated[0]].iter().all(|d| d.campaign.is_none()));
    let last = (0..defs.len())
        .rfind(|&i| defs[i].animated.is_some())
        .expect("one");
    assert_eq!(
        defs[animated[animated.len() - 1] + 1].id,
        "animated_blade_5"
    );
    let after = &defs[last + 1..];
    assert!(
        !after.is_empty()
            && after
                .iter()
                .all(|d| d.campaign.is_some() || d.mimic.is_some())
    );
}

/// Rounded down part by part, the tier's own added; the dice the ladder's nearest to the curve.
#[test]
fn the_numbers_follow_the_formulas() {
    let more = [(Stat::Strength, -4), (Stat::Dexterity, 5)].into();
    let of = |level, hp_factor, steps| Numbers::of(level, &more, hp_factor, steps);
    let scores = |n: &Numbers| Stat::ALL.map(|s| n.stats[&s]);
    // St Dx To In Wi Pr, each with its share of the level.
    let ten = of(10, 1.0, 0);
    assert_eq!(scores(&ten), [11, 17, 16, 2, 19, 2]);
    assert_eq!((ten.base_hp, ten.dice), (25, "2d6"));
    // The damage climbs slower from level 20.
    let forty = of(40, 0.5, 0);
    assert_eq!(scores(&forty), [23, 25, 28, 2, 30, 2]);
    assert_eq!((forty.base_hp, forty.dice), (50, "4d8"));
    assert_eq!(
        [-2, 1, -20, 20].map(|s| of(10, 1.0, s).dice),
        ["1d8", "2d8", "1d2", "5d12"]
    );
    // A level-1 starter's Toughness and hit points are cut to 40 %.
    let one = of(1, 2.0, 0);
    assert_eq!((one.stats[&Stat::Toughness], one.base_hp), (5, 2));
}

#[test]
fn a_body_may_have_a_name_of_its_own() {
    let content = builtin();
    let def = |id: &str| content.creature(content.creature_id(id).expect(id));
    assert_eq!(def("animated_cutlery").name, "clatter of cutlery");
    assert_eq!(def("animated_cutlery").plural, "clatters of cutlery");
    assert_eq!(def("animated_candlestick").plural, "animated candlesticks");
}

#[test]
fn every_animated_type_is_a_bloodless_construct_of_its_faction() {
    let content = builtin();
    let faction = content.factions().id("animated").expect("the faction");
    let immune: Vec<_> = ["diseased", "poisoned", "bleeding"]
        .map(|s| content.status_id(s).expect(s))
        .to_vec();
    for def in content
        .creature_defs()
        .iter()
        .filter(|d| d.animated.is_some())
    {
        assert_eq!(def.faction, Some(faction), "{}", def.id);
        let kinds = ["animated", "construct"].map(|t| content.trait_id(t).expect(t));
        assert!(kinds.iter().all(|&t| def.traits.has(t)), "{}", def.id);
        assert!(
            def.traits.has(Trait::NoCorpse) && def.blood.is_none(),
            "{}",
            def.id
        );
        assert!(
            content
                .corpse_of(content.creature_id(&def.id).expect("id"))
                .is_none()
        );
        assert_eq!(def.immune, immune, "{}", def.id);
        assert_eq!(
            (def.weight, def.loot),
            (1, 0),
            "{}: its body is its weight",
            def.id
        );
        if let Some(body) = content.animated().body_of(def.animated.as_ref()) {
            assert_eq!(def.glyph, content.object(body.object).glyph, "{}", def.id);
        }
    }
    // The faction is hostile to the player only.
    let player = content.factions().id("player").expect("player");
    let undead = content.factions().id("undead").expect("undead");
    let stance = |a, b| content.factions().stance(a, b);
    assert_eq!(stance(faction, player), super::Stance::Hostile);
    assert_eq!(stance(faction, undead), super::Stance::Neutral);
}

#[test]
fn a_colliding_id_and_bad_bodies_are_refused() {
    refused(&[
        (
            "data/creatures/rat.toml",
            "id = \"rat\"",
            "id = \"animated_broom\"",
            "duplicate creature id `animated_broom`",
        ),
        (
            "data/animated/stool.toml",
            "object = \"stool\"",
            "object = \"nothing\"",
            "unknown object",
        ),
        (
            "data/animated/stool.toml",
            "speed = 900",
            "speed = 900\ncount = [2, 3]",
            "stackable",
        ),
    ]);
}
