//! Banes (`world/combat/bane.rs`): a bane affix adds its value to hit and to damage against a
//! creature of its tag only; a weapon's counts in melee, a launcher's and its ammunition's both
//! on a shot, each against its own tag.

use crate::action::AttackKind;
use crate::content::Power;
use crate::magic::Rarity;
use crate::object::Stack;
use crate::test_support::{CONTENT, magic_item, outfit};
use crate::world::classes::class_active_tests::world;
use crate::world::classes::war_cry_tests::foe_at;
use crate::world::*;

/// One `id` with the one affix `affix` at tier `tier`, and the value it rolled.
fn baned(w: &World, id: &str, affix: &str, tier: u8) -> (Stack, i32) {
    let stack = magic_item(w, id, (Rarity::Magic, 1), &[(affix, tier)], true);
    let value = stack.magic().expect("magic").affixes[0].value;
    (stack, value)
}

#[test]
fn a_bane_strikes_its_own_creatures_harder_and_no_one_else() {
    let mut w = world("berserker");
    let (player, me) = (w.state.player, w.player_pos());
    let orc = foe_at(&mut w, "orc_warrior", Pos::new(me.x + 2, me.y), 10);
    let kobold = foe_at(&mut w, "kobold", Pos::new(me.x + 3, me.y), 10);
    let (dagger, more) = baned(&w, "dagger", "of_orc_bane", 2);
    outfit(&mut w, player, [dagger]);
    let blow = w.state.player().melee(&CONTENT);
    assert_eq!(blow.banes, [("orc".to_string(), more)]);
    let at_orc = w.baned(orc, blow.clone());
    let harder = (blow.to_hit + more, blow.bonus + more);
    assert_eq!((at_orc.to_hit, at_orc.bonus), harder);
    assert_eq!(w.baned(kobold, blow.clone()), blow, "a kobold is no orc");
}

#[test]
fn a_shot_carries_the_launchers_bane_and_its_arrows() {
    let mut w = world("berserker");
    let (player, me) = (w.state.player, w.player_pos());
    let orc = foe_at(&mut w, "orc_warrior", Pos::new(me.x + 2, me.y), 10);
    let skeleton = foe_at(&mut w, "skeleton", Pos::new(me.x + 3, me.y), 10);
    let kobold = foe_at(&mut w, "kobold", Pos::new(me.x + 4, me.y), 10);
    let (bow, bows) = baned(&w, "short_bow", "of_orc_bane", 1);
    let (arrow, arrows) = baned(&w, "arrow", "of_undead_bane", 2);
    assert_ne!(bows, arrows);
    outfit(&mut w, player, [bow, arrow]);
    let shot = w.state.player().ranged(&CONTENT).expect("a shot");
    let banes = [("orc".to_string(), bows), ("undead".to_string(), arrows)];
    assert_eq!(shot.banes, banes);
    let at = |target| {
        let p = w.baned(target, shot.clone());
        (p.to_hit - shot.to_hit, p.bonus - shot.bonus)
    };
    let harder = [(bows, bows), (arrows, arrows), (0, 0)];
    assert_eq!([at(orc), at(skeleton), at(kobold)], harder);
}

/// Every shipped bane is the bane of creatures that exist: its trait is some creature type's.
#[test]
fn every_shipped_bane_has_its_creatures() {
    let banes: Vec<&str> = (CONTENT.affixes().all().iter())
        .filter_map(|a| a.tag.as_deref())
        .collect();
    for tag in banes {
        assert!(
            CONTENT.kinds_tagged(tag).next().is_some(),
            "no creature is a {tag}"
        );
    }
}

/// Entbana's Feller: its shots have its bonus to hit and damage against every creature larger
/// than its size, nothing against the others, nothing in melee, and a plain sling has none.
#[test]
fn entbana_fells_the_big_and_spares_the_small() {
    let entbana = CONTENT.unique("entbana").expect("Entbana");
    let Some(Power::Feller { larger_than, bonus }) = entbana.power else {
        panic!("Entbana fells");
    };
    let mut w = world("berserker");
    let (player, me) = (w.state.player, w.player_pos());
    let orc = foe_at(&mut w, "orc_warrior", Pos::new(me.x + 2, me.y), 10);
    let kobold = foe_at(&mut w, "kobold", Pos::new(me.x + 3, me.y), 10);
    let size = |id| w.state.size_of(&CONTENT, &w.state.actors[&id]);
    assert!(size(orc) > larger_than && size(kobold) == larger_than);
    let plain = Stack::one(CONTENT.object_id("sling").expect("a sling"));
    for (sling, kind, target, more) in [
        (&entbana.stack, AttackKind::Ranged, orc, bonus),
        (&entbana.stack, AttackKind::Ranged, kobold, 0),
        (&entbana.stack, AttackKind::Melee, orc, 0),
        (&plain, AttackKind::Ranged, orc, 0),
    ] {
        outfit(&mut w, player, [sling.clone()]);
        let shot = w.state.player().ranged(&CONTENT).expect("a shot");
        let felled = w.felled(target, kind, shot.clone());
        let got = (felled.to_hit - shot.to_hit, felled.bonus - shot.bonus);
        assert_eq!(got, (more, more), "{kind:?} at {target:?}");
    }
}
