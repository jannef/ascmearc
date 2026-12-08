//! An actor saves its fields as it always did (#3271): the same names, in the same order, the
//! empty ones left out, whether a field is kept inline or in the rare block
//! (`world/turn/actor_rare.rs`). Each fixture is a saved actor: read and written again, it
//! gives back the very text, so a save and a state hash hold the same bytes.

use crate::world::Actor;

/// A creature as most are: nothing rare about it.
const PLAIN: &str = r#"{"id":7,"key":"hub/32,14@44909884800#0","kind":"creature","creature":22,"level":"hub","pos":{"x":32,"y":14},"patrol":{"route":["E","W"],"step":1},"energy":-250,"stats":{"score":{"strength":10,"dexterity":11,"toughness":6,"intelligence":1,"willpower":10,"presence":7},"potential":{"strength":10,"dexterity":11,"toughness":6,"intelligence":1,"willpower":10,"presence":7}},"hp":6,"hp_base":0}"#;

/// An actor with every field the rare block holds set, and the inline ones between them.
const EVERY_FIELD: &str = r#"{"id":3,"key":"hub/1,2@5#1","kind":"creature","creature":22,"underneath":{"creature":21,"status":4,"shift":{"strength":1,"dexterity":0,"toughness":-1,"intelligence":0,"willpower":0,"presence":2}},"level":"hub","pos":{"x":1,"y":2},"patrol":null,"energy":0,"mind":{"last_seen":{"x":3,"y":4},"noise":{"x":5,"y":6},"post":{"x":1,"y":2},"glimpsed":9,"heard_roar":true},"waited":true,"stats":{"score":{"strength":10,"dexterity":11,"toughness":6,"intelligence":1,"willpower":10,"presence":7},"potential":{"strength":10,"dexterity":11,"toughness":6,"intelligence":1,"willpower":10,"presence":7}},"hp":6,"hp_base":2,"regen":40,"mana":3,"mana_base":1,"mana_regen":20,"resources":[{"resource":2,"value":10,"progress":5}],"stat_marks":{"strength":1,"dexterity":0,"toughness":0,"intelligence":-2,"willpower":0,"presence":0},"diseases":[{"disease":0,"left":3,"shown":true}],"damage":{"points":{"strength":0,"dexterity":1,"toughness":0,"intelligence":0,"willpower":0,"presence":0},"mend":4},"drained":{"strength":0,"dexterity":0,"toughness":2,"intelligence":0,"willpower":0,"presence":0},"faction_override":3,"grade":1,"summoner":2,"split_from":"half","ally":{"master":0,"source":{"kind":"summoned"},"order":{"kind":"follow"}},"risen":100,"alignment":-300,"alignment_override":"good","faith":1,"satiation":{"nutrition":3600},"stance":"aggressive","free_blows":{"cleave":true},"talents":[{"id":"versatile"}],"boons":[{"id":"chosen","choice":"x"}],"spells":{"4":1},"streak":{"target":2,"count":2,"turn":7},"npc":"eadgyth","talk":{"said":1,"muttered":2,"met":true},"home":"depths:1","rage_sleeps":50,"tallies":{"owed":3,"grudges":{"2":{"creature":22,"hits":2}}},"planted":{"at":{"x":1,"y":2},"turns":2},"gathered":{"Momentum":2},"truce":"holds","shield":{"hp":3,"until":90},"frozen_at":120}"#;

fn round_trip(saved: &str) -> String {
    let actor: Actor = serde_json::from_str(saved).expect("a saved actor reads");
    serde_json::to_string(&actor).expect("an actor writes")
}

#[test]
fn a_plain_creature_saves_as_before() {
    assert_eq!(round_trip(PLAIN), PLAIN);
}

#[test]
fn an_actor_with_every_rare_field_saves_as_before() {
    assert_eq!(round_trip(EVERY_FIELD), EVERY_FIELD);
}

/// An actor keeps the fields almost every actor leaves empty behind one pointer (#3271): it was
/// 992 bytes with all of them inline, and is 360 without them.
#[test]
fn an_actor_keeps_its_rare_fields_behind_one_pointer() {
    assert!(std::mem::size_of::<Actor>() <= 360);
}

/// A creature read from a save with none of the rare fields holds no block for them.
#[test]
fn a_plain_creature_reads_without_a_block() {
    let actor: Actor = serde_json::from_str(PLAIN).expect("a saved actor reads");
    assert!(!actor.has_rare());
}
