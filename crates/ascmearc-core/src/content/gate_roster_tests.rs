//! The gates (#1295, docs/dev/creatures/gates.md; design `docs/design/miscasts-review.md` §6.2):
//! rooted summoners of the `gates` faction (#1316) with no attack and no mana, letting
//! their fiends through `loosed`, met only through a miscast, each opened by the one miscast row
//! of its id.

use crate::content::Trait;
use super::{FactionId, MishapEffect, PLAYER_FACTION, Stance};
use crate::test_support::builtin;

#[test]
fn every_gate_is_a_rooted_summoner_of_loosed_fiends_at_no_cost() {
    let content = builtin();
    let loosed = content.factions().id("loosed").expect("the loosed");
    let gates = content.factions().id("gates").expect("the gates");
    let tagged: Vec<_> = content.kinds_in("gate", None).collect();
    assert!(!tagged.is_empty());
    for c in tagged {
        let def = content.creature(c);
        let id = &def.id;
        assert!(def.traits.has(Trait::Rooted), "{id}: rooted");
        assert_eq!(def.faction, Some(gates), "{id}: of the gates");
        assert!(
            def.attack.is_none() && def.more_attacks.is_empty(),
            "{id}: no attack"
        );
        assert!(!def.stray && !def.unique && def.traits.has(Trait::NoCorpse), "{id}");
        let summon = def.summon.as_ref().expect("a summoning");
        assert_eq!(summon.mana, 0, "{id}: it costs nothing");
        assert_eq!(
            summon.faction,
            Some(loosed),
            "{id}: lets them through loosed"
        );
        // Every one it lets through a fiend.
        for &f in &summon.pool {
            let fiend = content.creature(f);
            assert!(
                fiend.traits.has(Trait::Fiend),
                "{id}: {}",
                fiend.id
            );
        }
    }
}

#[test]
fn each_gate_is_opened_by_its_one_unprotected_miscast_row() {
    let content = builtin();
    let safe_below = content
        .miscast_rules()
        .expect("the miscast rules")
        .safe_below;
    for gate in content.kinds_in("gate", None) {
        let id = &content.creature(gate).id;
        let rows: Vec<_> = (content.miscasts().iter())
            .filter(|m| matches!(m.effect, MishapEffect::Summon { creature } if creature == gate))
            .collect();
        assert_eq!(rows.len(), 1, "{id}: one row opens it");
        assert_eq!(&rows[0].id, id, "{id}: the row of its id");
        assert!(rows[0].from >= safe_below, "{id}: above the protected half");
    }
}

#[test]
fn the_gates_are_at_peace_with_every_faction_but_the_players() {
    let content = builtin();
    let factions = content.factions();
    let gates = factions.id("gates").expect("the gates");
    let player = factions.id(PLAYER_FACTION).expect("the player's");
    for (i, def) in factions.defs().iter().enumerate() {
        let other = FactionId(i as u16);
        let want = if other == player {
            Stance::Hostile
        } else {
            Stance::Neutral
        };
        assert_eq!(factions.stance(gates, other), want, "{}", def.id);
        assert_eq!(factions.stance(other, gates), want, "{}", def.id);
    }
}
