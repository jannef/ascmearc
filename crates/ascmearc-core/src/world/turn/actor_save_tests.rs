//! An actor saves its fields as it did with all of them inline (#3271): every field, in the same
//! order, whether it is kept inline or in the rare block (`world/turn/actor_rare.rs`). Each
//! fixture is an actor as `main`'s derived `Actor` wrote it before the block (JSON, and the
//! postcard bytes of a save and a state hash): read and written again, it gives back the very
//! text and the very bytes.

use crate::world::Actor;

/// A creature as most are: nothing rare about it.
const PLAIN: &str = r#"{"id":7,"key":"hub/32,14@44909884800#0","kind":"creature","creature":22,"underneath":null,"level":"hub","pos":{"x":32,"y":14},"patrol":{"route":["E","W"],"step":1},"energy":-250,"heard":[],"mind":{"last_seen":null,"noise":null,"post":null,"glimpsed":null,"heard_roar":false},"noticed":{},"waited":false,"inventory":[],"equipment":{},"stats":{"score":{"strength":10,"dexterity":11,"toughness":6,"intelligence":1,"willpower":10,"presence":7},"potential":{"strength":10,"dexterity":11,"toughness":6,"intelligence":1,"willpower":10,"presence":7}},"hp":6,"hp_base":0,"regen":0,"mana":0,"mana_base":0,"mana_regen":0,"resources":[],"skills":{},"stat_marks":{"strength":0,"dexterity":0,"toughness":0,"intelligence":0,"willpower":0,"presence":0},"effects":[],"diseases":[],"damage":{"points":{"strength":0,"dexterity":0,"toughness":0,"intelligence":0,"willpower":0,"presence":0},"mend":0},"drained":{"strength":0,"dexterity":0,"toughness":0,"intelligence":0,"willpower":0,"presence":0},"weapon_skills":[],"faction_override":null,"grade":0,"summoner":null,"split_from":null,"ally":null,"risen":null,"alignment":null,"alignment_override":null,"faith":null,"satiation":null,"stance":"neutral","free_blows":{"cleave":false,"great_cleave":false,"riposte":false,"opportunist":false,"flurry":false,"gatekeeper":false},"talents":[],"boons":[],"spells":{},"streak":null,"npc":null,"talk":{"said":0,"muttered":0,"met":false},"home":null,"rage_sleeps":null,"tallies":{"owed":0,"grudges":{}},"planted":null,"gathered":null,"truce":null,"shield":null,"frozen_at":null}"#;

/// [`PLAIN`] in postcard, in hex.
const PLAIN_BYTES: &str = "07176875622f33322c3134403434393039383834383030233001160003687562401c0102020601f303000000000000000000000608737472656e6774680a096465787465726974790b09746f7567686e657373060c696e74656c6c6967656e6365010977696c6c706f7765720a0870726573656e6365070608737472656e6774680a096465787465726974790b09746f7567686e657373060c696e74656c6c6967656e6365010977696c6c706f7765720a0870726573656e6365070c000000000000000608737472656e67746800096465787465726974790009746f7567686e657373000c696e74656c6c6967656e6365000977696c6c706f776572000870726573656e63650000000608737472656e67746800096465787465726974790009746f7567686e657373000c696e74656c6c6967656e6365000977696c6c706f776572000870726573656e636500000608737472656e67746800096465787465726974790009746f7567686e657373000c696e74656c6c6967656e6365000977696c6c706f776572000870726573656e6365000000000000000000000000010000000000000000000000000000000000000000000000";

/// An actor with every field the rare block holds set, and the inline ones between them.
const EVERY_FIELD: &str = r#"{"id":3,"key":"hub/1,2@5#1","kind":"creature","creature":22,"underneath":{"creature":21,"status":4,"shift":{"strength":1,"dexterity":0,"toughness":-1,"intelligence":0,"willpower":0,"presence":2},"inventory":[],"equipment":{}},"level":"hub","pos":{"x":1,"y":2},"patrol":null,"energy":0,"heard":[],"mind":{"last_seen":{"x":3,"y":4},"noise":{"x":5,"y":6},"post":{"x":1,"y":2},"glimpsed":9,"heard_roar":true},"noticed":{},"waited":true,"inventory":[],"equipment":{},"stats":{"score":{"strength":10,"dexterity":11,"toughness":6,"intelligence":1,"willpower":10,"presence":7},"potential":{"strength":10,"dexterity":11,"toughness":6,"intelligence":1,"willpower":10,"presence":7}},"hp":6,"hp_base":2,"regen":40,"mana":3,"mana_base":1,"mana_regen":20,"resources":[{"resource":2,"value":10,"progress":5}],"skills":{},"stat_marks":{"strength":1,"dexterity":0,"toughness":0,"intelligence":-2,"willpower":0,"presence":0},"effects":[],"diseases":[{"disease":0,"left":3,"shown":true,"progressions":0,"streak":0,"by":null}],"damage":{"points":{"strength":0,"dexterity":1,"toughness":0,"intelligence":0,"willpower":0,"presence":0},"mend":4},"drained":{"strength":0,"dexterity":0,"toughness":2,"intelligence":0,"willpower":0,"presence":0},"weapon_skills":[],"faction_override":3,"grade":1,"summoner":2,"split_from":"half","ally":{"master":0,"source":{"summoned":{"spell":4}},"order":"follow","retinue":false,"until":null,"rooted":false},"risen":100,"alignment":-300,"alignment_override":"good","faith":1,"satiation":{"nutrition":3600,"banked":0,"starving":0},"stance":"aggressive","free_blows":{"cleave":true,"great_cleave":false,"riposte":false,"opportunist":false,"flurry":false,"gatekeeper":false},"talents":[{"id":"versatile","choice":null}],"boons":[{"id":"chosen","choice":"x"}],"spells":{"4":{"value":10,"marks":3}},"streak":{"target":2,"count":2,"turn":7},"npc":"eadgyth","talk":{"said":1,"muttered":2,"met":true},"home":"depths:1","rage_sleeps":50,"tallies":{"owed":3,"grudges":{"2":{"creature":22,"hits":2}}},"planted":{"at":{"x":1,"y":2},"turns":2},"gathered":{"Momentum":2},"truce":"holds","shield":{"hp":3,"until":90},"frozen_at":120}"#;

/// [`EVERY_FIELD`] in postcard, in hex.
const EVERY_FIELD_BYTES: &str = "030b6875622f312c324035233101160115040608737472656e67746802096465787465726974790009746f7567686e657373010c696e74656c6c6967656e6365000977696c6c706f776572000870726573656e6365040000036875620204000000010608010a0c010204010901000100000608737472656e6774680a096465787465726974790b09746f7567686e657373060c696e74656c6c6967656e6365010977696c6c706f7765720a0870726573656e6365070608737472656e6774680a096465787465726974790b09746f7567686e657373060c696e74656c6c6967656e6365010977696c6c706f7765720a0870726573656e6365070c042806021401020a05000608737472656e67746802096465787465726974790009746f7567686e657373000c696e74656c6c6967656e6365030977696c6c706f776572000870726573656e63650000010003010000000608737472656e67746800096465787465726974790109746f7567686e657373000c696e74656c6c6967656e6365000977696c6c706f776572000870726573656e636500040608737472656e67746800096465787465726974790009746f7567686e657373020c696e74656c6c6967656e6365000977696c6c706f776572000870726573656e6365000001030101020100010000010400000000016401d7040100010101a0380000000100000000000109766572736174696c6500010663686f73656e01017801040a030102020701076561646779746801020101086465707468733a310132030102160201020402010002010001065a0178";

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(text: &str) -> Vec<u8> {
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&text[i..i + 2], 16).expect("hex"))
        .collect()
}

/// The fixture read as JSON, written again as JSON and as postcard.
fn round_trip(saved: &str) -> (String, String) {
    let actor: Actor = serde_json::from_str(saved).expect("a saved actor reads");
    let json = serde_json::to_string(&actor).expect("an actor writes");
    (
        json,
        hex(&postcard::to_allocvec(&actor).expect("an actor writes")),
    )
}

/// The bytes read as postcard and written again.
fn bytes_round_trip(saved: &str) -> String {
    let actor: Actor = postcard::from_bytes(&unhex(saved)).expect("a saved actor reads");
    hex(&postcard::to_allocvec(&actor).expect("an actor writes"))
}

#[test]
fn a_plain_creature_saves_as_before() {
    assert_eq!(
        round_trip(PLAIN),
        (PLAIN.to_string(), PLAIN_BYTES.to_string())
    );
    assert_eq!(bytes_round_trip(PLAIN_BYTES), PLAIN_BYTES);
}

#[test]
fn an_actor_with_every_rare_field_saves_as_before() {
    assert_eq!(
        round_trip(EVERY_FIELD),
        (EVERY_FIELD.to_string(), EVERY_FIELD_BYTES.to_string())
    );
    assert_eq!(bytes_round_trip(EVERY_FIELD_BYTES), EVERY_FIELD_BYTES);
}

/// An actor keeps the fields almost every actor leaves empty behind one pointer (#3271): it was
/// 992 bytes with all of them inline, and is 416 without them (its mind stays inline; 424 with
/// its derived numbers stored, #3400; 448 with its effective traits, #3651).
#[test]
fn an_actor_keeps_its_rare_fields_behind_one_pointer() {
    assert!(std::mem::size_of::<Actor>() <= 448);
}

/// A patrol route of up to 21 steps is kept in the actor itself, its step beside it (#3354): 16
/// bytes and no allocation, where a `Vec` and a `usize` took 32 and a heap chunk.
#[test]
fn a_patrol_route_is_kept_inline() {
    assert!(std::mem::size_of::<Option<crate::world::Patrol>>() <= 16);
}

/// A creature read from a save with none of the rare fields holds no block for them.
#[test]
fn a_plain_creature_reads_without_a_block() {
    let actor: Actor = postcard::from_bytes(&unhex(PLAIN_BYTES)).expect("a saved actor reads");
    assert!(!actor.has_rare());
}
