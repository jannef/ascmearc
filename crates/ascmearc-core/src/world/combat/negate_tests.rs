//! The Masterpiece (#2100): a unique mithril chain mail shirt, very light, +5 Defence and +5
//! Protection, no hindrance to casting, and its Negate power (`negate.rs`): half the hits that beat
//! its wearer's Defence come to nothing, rolled only for a hit, and never on anything rolled.

use crate::action::AttackKind;
use crate::combat::{Blow, Category, Strike};
use crate::content::ContentFiles;
use crate::item_parts::ItemPart;
use crate::magic::loot::LootGrade;
use crate::magic::{Rarity, worn_powers};
use crate::object::Stack;
use crate::rng::Rng;
use crate::test_support::peek;
use crate::world::*;
use std::sync::LazyLock;

/// A lit room: the player, and an adder beside them whose every bite poisons.
const LEVEL: &str = r##"
name = "Workshop"
ambient = [255, 255, 255, 0]
map = '''
######
#@a..#
######
'''
[legend]
"@" = { terrain = "floor", spawn = "player" }
"a" = { terrain = "floor", creature = "adder" }
"##;

/// A biter with hit points to spare, no Protection, and a bite that always poisons.
const ADDER: &str = r##"
[[creature]]
id = "adder"
level = 1
xp = 1
name = "adder"
glyph = "s"
fg = "#808080"
faction = "vermin"
vision = "normal"
sight = 6
ears = -4
weight = 2000
base_hp = 100
stats = { strength = 10 }
[creature.attack]
damage = "2d4"
name = "bite"
verb = "bites"
on_hit = [{ status = "poisoned", chance = 100, severity = 1 }]
"##;

fn files() -> ContentFiles {
    let mut files = ContentFiles::builtin();
    files.insert("data/creatures/adder.toml", ADDER);
    files.insert("levels/workshop.toml", LEVEL);
    files.insert(
        "scenarios/workshop.toml",
        "name = \"Workshop\"\nstart_level = \"workshop\"\nhp = 30\n",
    );
    files
}

static CONTENT: LazyLock<Arc<Content>> =
    LazyLock::new(|| Arc::new(Content::load(&files()).expect("test content is valid")));

fn world() -> World {
    World::new(CONTENT.clone(), "workshop", Some(1)).expect("world")
}

fn masterpiece() -> Stack {
    CONTENT
        .unique("masterpiece")
        .expect("the Masterpiece")
        .stack
        .clone()
}

/// A plain chain mail shirt, of mithril if `mithril`.
fn shirt(mithril: bool) -> Stack {
    let stack = Stack::one(CONTENT.object_id("chain_mail").expect("chain mail"));
    match mithril {
        true => stack.with_parts(vec![ItemPart {
            part: None,
            of: "mithril".into(),
            gem: None,
        }]),
        false => stack,
    }
}

/// The player wears `stack` on their body, and carries nothing else.
fn wear(w: &mut World, stack: Stack) {
    let content = w.content().clone();
    let player = w.state.player;
    let me = w.state.actors.get_mut(&player).expect("the player");
    me.edit(&content)
        .inventory
        .set_stacks(vec![stack], &content);
    me.edit(&content)
        .inventory
        .set_equipment(Default::default(), &content);
    me.edit(&content).inventory.put_on(
        &[content.slot_id("body").expect("the body slot")],
        0,
        &content,
    );
}

fn adder(w: &World) -> ActorId {
    let adder = w.content().creature_id("adder").expect("adder");
    (w.state.actors.values())
        .find(|a| a.creature == adder)
        .map(|a| a.id)
        .expect("the adder")
}

fn poisoned(w: &World) -> bool {
    let poisoned = w.content().status_id("poisoned").expect("poisoned");
    (w.state.player().effects.iter()).any(|e| e.status == poisoned)
}

/// The adder bites the player, `to_hit` more to hit: the blow, as `resolve` leaves it.
fn bite(w: &mut World, to_hit: i32) -> Option<Blow> {
    let foe = adder(w);
    let mut profile = w.state.actors[&foe].melee(w.content());
    profile.to_hit += to_hit;
    let player = w.state.player;
    w.attack_with(
        foe,
        player,
        AttackKind::Melee,
        Some(profile),
        &mut Vec::new(),
    )
}

/// The label of the negation's draw for the player.
fn negate_label(w: &World) -> String {
    format!("negate/{}", w.state.actors.key(w.state.player))
}

const NEGATED: &str = "unique:masterpiece.power.message";

/// Whether the player was told their mail negated a blow.
fn told(w: &World) -> bool {
    (w.action.news.iter())
        .any(|m| crate::test_support::english_of(w.content(), m).contains("nothing"))
}

#[test]
fn featherweight_takes_its_share_off_the_mithril_shirts_weight() {
    // Mithril's own lightness, then Featherweight's percent off: stacked.
    let mithril = shirt(true).weight(&CONTENT);
    let piece = masterpiece();
    let featherweight =
        crate::magic::Mods::local(&piece, &CONTENT).get(crate::magic::Effect::Weight);
    assert!(featherweight > 0, "the Masterpiece is Featherweight");
    assert_eq!(
        piece.weight(&CONTENT),
        crate::magic::mods::less(mithril, featherweight)
    );
}

#[test]
fn it_adds_five_defence_and_five_protection() {
    let mut w = world();
    let player = w.state.player;
    wear(&mut w, shirt(true));
    let (defence, protection) = (w.defence_of(player), w.protection_of(player).base);
    wear(&mut w, masterpiece());
    assert_eq!(w.defence_of(player).total(), defence.total() + 5);
    assert_eq!(
        w.defence_of(player).bonus(Category::Deflection),
        defence.bonus(Category::Deflection) + 5
    );
    assert_eq!(w.protection_of(player).base, protection + 5);
}

#[test]
fn it_never_hampers_casting() {
    let mut w = world();
    let content = w.content().clone();
    wear(&mut w, shirt(true));
    let plain = w.state.player().worn_spell_cost(&content);
    assert!(plain > 0, "a plain mithril shirt hinders casting (#2820)");
    wear(&mut w, masterpiece());
    let me = w.state.player();
    assert_eq!(me.worn_spell_cost(&content), 0);
    assert_eq!(me.armour_spell_cost(&content), 0);
}

/// The player in the Masterpiece, the adder's next bite rigged: its attack roll satisfies
/// `roll`, and the negation's draw `negates` or not.
fn rigged(roll: impl Fn(i32) -> bool, negates: bool) -> World {
    let mut w = world();
    wear(&mut w, masterpiece());
    let foe = adder(&w);
    let strike = format!(
        "fight/strike/{}/{}",
        w.state.actors.key(foe),
        w.state.actors.key(w.state.player)
    );
    let negate = negate_label(&w);
    crate::test_support::rig_all(&mut w, [&strike, &negate], |[mut s, mut n]| {
        roll(crate::combat::roll_natural(&mut s)) && n.chance(50) == negates
    });
    w
}

/// Every attack roll but a fumble: with 100 more to hit, a hit.
fn lands(natural: i32) -> bool {
    natural != crate::combat::FUMBLE
}

#[test]
fn a_negated_hit_does_nothing_at_all() {
    let mut w = rigged(lands, true);
    let hp = w.state.player().hp;
    let blow = bite(&mut w, 100).expect("a blow");
    assert!(told(&w));
    assert_eq!(
        blow.strike,
        Strike::Missed {
            by: Some(Category::Armour)
        }
    );
    assert_eq!(blow.damage, 0);
    let me = w.state.player();
    assert_eq!(me.hp, hp, "no damage");
    assert!(!poisoned(&w), "no poison");
    assert!(me.effects.is_empty(), "no status: {:?}", me.effects);
}

#[test]
fn a_hit_not_negated_lands_and_poisons() {
    // The bite is real: 20 more damage, past the mail's Protection.
    let mut w = rigged(lands, false);
    let hp = w.state.player().hp;
    let foe = adder(&w);
    let mut profile = w.state.actors[&foe].melee(w.content());
    (profile.to_hit, profile.bonus) = (profile.to_hit + 100, profile.bonus + 20);
    let player = w.state.player;
    let blow = (w.attack_with(
        foe,
        player,
        AttackKind::Melee,
        Some(profile),
        &mut Vec::new(),
    ))
    .expect("a blow");
    assert!(!told(&w));
    assert!(blow.damage > 0);
    assert!(w.state.player().hp < hp);
    assert!(poisoned(&w), "a hit that lands poisons");
}

#[test]
fn every_hit_rolls_the_negation() {
    let mut w = rigged(lands, false);
    let label = negate_label(&w);
    let before = peek(&w, &label);
    assert!(bite(&mut w, 100).expect("a blow").strike.is_hit());
    assert_ne!(peek(&w, &label), before);
}

#[test]
fn a_miss_on_defence_never_rolls_the_negation() {
    // 100 less to hit: anything below a natural 22 misses.
    let mut w = rigged(|natural| natural == 12, true);
    let label = negate_label(&w);
    let before = peek(&w, &label);
    let blow = bite(&mut w, -100).expect("a blow");
    assert!(!blow.strike.is_hit());
    assert!(!told(&w));
    assert_eq!(peek(&w, &label), before);
}

#[test]
fn the_message_is_a_line_of_data() {
    assert_eq!(crate::content::data_line::ward("masterpiece"), NEGATED);
}

#[test]
fn nothing_rolled_is_ever_the_masterpiece() {
    let def = CONTENT.unique("masterpiece").expect("the Masterpiece");
    let magic = def.magic();
    assert_eq!(magic.rarity, Rarity::Unique);
    // Its values lie past every tier its affixes roll, and their bases are as they were.
    for (id, value) in [("featherweight", 70), ("hardened", 5), ("of_warding", 5)] {
        let affix = CONTENT.affixes().get(id).expect(id);
        assert!(affix.tiers.iter().all(|t| t.max < value), "{id}");
        assert_eq!(
            magic.affixes.iter().find(|a| a.id == id).map(|a| a.value),
            Some(value)
        );
    }
    // The same make without its id is no item: the values are the unique's alone.
    let object = CONTENT.object(def.object);
    let mut other = magic.clone();
    other.unique = None;
    other.rarity = Rarity::Rare;
    assert!(other.check(object, &CONTENT).is_err());
    // Loot at the top item level never makes a unique, never a power, never those values.
    let chain_mail = CONTENT.object_id("chain_mail").expect("chain mail");
    let mut rng = Rng::stream(7, "masterpiece/loot");
    let equipment = {
        let mut e = crate::equipment::Equipment::default();
        e.put(&[CONTENT.slot_id("body").expect("body")], 0);
        e
    };
    for _ in 0..2_000 {
        let made =
            crate::test_support::made(&CONTENT, &mut rng, chain_mail, 1, 40, LootGrade::Rare);
        let magic = made.magic().expect("a rare");
        assert!(magic.rarity != Rarity::Unique && magic.unique.is_none());
        (magic.check(object, &CONTENT)).expect("within its tiers");
        let made = [made];
        assert_eq!(worn_powers(&made, &equipment, &CONTENT).count(), 0);
    }
}
