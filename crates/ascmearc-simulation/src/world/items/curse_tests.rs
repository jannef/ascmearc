//! Curses: the cursed affixes' hindrances, binding on wearing, the refusals, the curse
//! shown but not the affix, identification, a cursed weapon thrown, the temple's decursing, the
//! worth, and what is never cursed (a shop's goods, a kit, an heirloom).

use crate::content::ObjectId;
use crate::magic::{LootGrade, loot};
use crate::object::Stack;
use crate::rng::Rng;
use crate::test_support::{
    Scene, act, affixed, builtin, carried, gives, gives_stack, last_text as last, made, refuses,
    replays_and_saves, rigged_stream, scene, texts, times_said,
};
use crate::world::*;

/// A priest who frees what a curse holds, at 500 gold a cursed thing worn.
const PRIEST: &str = r##"
[[dialogue]]
npc = "priest"
lines = ["Be at peace."]

[[dialogue.service]]
id = "decurse"
name = "Freedom from a curse"
price = 500
does = "decurse"
temple = true
reply = "It has let go of you."
nothing = "Nothing cursed clings to you."
"##;

/// A lit chapel: the priest east of the player, room to throw to the east.
fn chapel() -> Scene {
    scene("#########\n#@P.....#\n#.......#\n#########")
        // South-east of the player: a cursed ring, boots, and dagger, for the replay.
        .level(
            "[[item]]\nat = [3, 2]\nobject = \"iron_ring\"\naffixes = \
[\"of_hunger\"]\n[[item]]\nat = [3, 2]\nobject = \
\"leather_boots\"\naffixes = [\"plodding\"]\n[[item]]\nat = [3, \
2]\nobject = \"dagger\"\naffixes = [\"leaden\"]",
        )
        .legend('P', "creature = \"hermit\", npc = \"priest\"")
        .start("carry = [\"gold_coin*1700\", \"short_sword\"]\nwield = [\"short_sword\"]")
        .file("data/dialogue/zz_test.toml", PRIEST)
}

fn world() -> World {
    chapel().seed(7).world()
}

/// Puts a magic `object` with the one affix `id`, a curse, in the player's pack, unidentified;
/// its position.
fn carry(w: &mut World, object: &str, id: &str, value: i32) -> usize {
    let stack = affixed(w.content(), object, &[(id, value)]);
    gives_stack(w, stack)
}

/// The chapel, a ring of Hunger 25 on the player's left hand; its position.
fn ringed() -> (World, usize) {
    let mut w = world();
    let ring = carry(&mut w, "iron_ring", "of_hunger", 25);
    act(&mut w, &format!("equip:left_ring:{ring}"));
    assert_eq!(last(&w), "It is cursed! It will not come off.");
    (w, ring)
}

fn worn(w: &World, item: usize) -> bool {
    w.state().player().equipment().holds(item)
}

#[test]
fn a_ring_of_hunger_makes_hunger_come_faster() {
    let mut w = world();
    let ring = carry(&mut w, "iron_ring", "of_hunger", 25);
    assert_eq!(w.hunger_percent(), 100);
    act(&mut w, &format!("equip:left_ring:{ring}"));
    assert_eq!(w.hunger_percent(), 125);
}

#[test]
fn a_leaden_piece_is_heavier() {
    let c = builtin();
    let plain = Stack::one(c.object_id("dagger").expect("dagger"));
    let leaden = affixed(&c, "dagger", &[("leaden", 50)]);
    assert_eq!(leaden.weight(&c) * 2, plain.weight(&c) * 3, "half again");
}

#[test]
fn plodding_boots_make_steps_cost_more() {
    let mut w = world();
    let boots = carry(&mut w, "leather_boots", "plodding", 10);
    let step = |w: &World| w.price_of(w.player_id(), crate::content::ActionKind::Step);
    let bare = step(&w);
    act(&mut w, &format!("equip:feet:{boots}"));
    assert!(step(&w) > bare, "{} after {bare}", step(&w));
}

/// Stack `item` of the player's as they know it: its name, whether they know it cursed, and its
/// description.
fn known(w: &World, item: usize) -> (String, bool, Vec<String>) {
    let stack = &w.state().player().inventory[item];
    let lines = w.perception().describe_item(stack).into_iter();
    (
        w.lore().describe(stack),
        stack.known_cursed(w.content()),
        lines.map(|l| l.english(w.content())).collect(),
    )
}

#[test]
fn an_unworn_curse_is_not_told() {
    let mut w = world();
    let ring = carry(&mut w, "iron_ring", "of_hunger", 25);
    let (name, cursed, _) = known(&w, ring);
    assert_eq!((name.as_str(), cursed), ("an iron ring (magic)", false));
}

#[test]
fn putting_one_on_shows_the_curse_but_not_the_affix() {
    let (w, ring) = ringed();
    let (name, cursed, lines) = known(&w, ring);
    assert_eq!(
        (name.as_str(), cursed),
        ("an iron ring (magic, cursed)", true)
    );
    let says = |word: &str| lines.iter().any(|l| l.contains(word));
    assert!(says("Cursed:") && !says("Hunger"), "{lines:?}");
}

#[test]
fn an_identified_curse_is_told_by_its_affix() {
    let (mut w, ring) = ringed();
    w.identify(ring);
    let (name, _, lines) = known(&w, ring);
    assert_eq!(name, "an iron ring of Hunger (cursed)");
    let told = "of Hunger: hunger comes 25% faster";
    assert!(lines.iter().any(|l| l == told), "{lines:?}");
}

#[test]
fn a_bound_thing_will_not_come_off() {
    let (mut w, ring) = ringed();
    let other = gives(&mut w, "iron_ring", 1);
    for action in [
        "remove:left_ring".into(),
        format!("equip:left_ring:{other}"),
        format!("equip:right_ring:{ring}"),
        format!("drop:{ring}"),
    ] {
        refuses(&mut w, action, "Your iron ring will not come off.");
    }
    assert!(worn(&w, ring));
}

#[test]
fn dropping_everything_leaves_a_bound_thing_on() {
    let (mut w, _) = ringed();
    assert!(act(&mut w, "drop").took_turn);
    assert_eq!(w.state().player().inventory.len(), 1);
    assert!(worn(&w, 0));
    assert_eq!(times_said(&w, "Your iron ring will not come off."), 1);
}

/// The chapel, the player's short sword in hand, after a Leaden dagger is thrown; what the throw
/// came to and the dagger's position.
fn dagger_thrown() -> (World, Outcome, usize) {
    let mut w = world();
    let dagger = carry(&mut w, "dagger", "leaden", 30);
    let out = act(&mut w, &format!("throw:{dagger}:6,1"));
    (w, out, dagger)
}

#[test]
fn a_cursed_weapon_thrown_leaps_into_the_main_hand() {
    let (w, out, dagger) = dagger_thrown();
    assert!(out.took_turn);
    assert_eq!(times_said(&w, "You put away a short sword."), 1);
    assert_eq!(
        last(&w),
        "The dagger twists in your grip and will not leave your hand."
    );
    let main = w.content().hand_slots().next().expect("main hand");
    assert_eq!(w.state().player().equipment().get(main), Some(dagger));
    assert!(known(&w, dagger).1, "its curse shows");
}

#[test]
fn a_bound_weapon_is_never_thrown() {
    let (mut w, _, dagger) = dagger_thrown();
    let again = format!("throw:{dagger}:6,1");
    refuses(&mut w, again, "The dagger will not leave your hand.");
}

#[test]
fn a_cursed_weapon_thrown_past_a_bound_one_stays_in_the_pack_its_curse_shown() {
    let (mut w, _, _) = dagger_thrown();
    let other = carry(&mut w, "short_sword", "leaden", 30);
    let out = act(&mut w, &format!("throw:{other}:6,1"));
    assert!(!out.took_turn && out.elapsed.is_zero());
    assert_eq!(
        last(&w),
        "The short sword will not leave you, but your dagger holds your hand."
    );
    assert!(!worn(&w, other) && known(&w, other).1);
}

#[test]
fn the_temple_frees_nothing_that_is_only_carried() {
    let mut w = world();
    carry(&mut w, "iron_ring", "of_hunger", 25);
    assert!(!act(&mut w, "ask:E:decurse").took_turn);
    assert_eq!(
        last(&w),
        "The old hermit says: \"Nothing cursed clings to you.\""
    );
}

#[test]
fn the_temple_lays_every_cursed_thing_worn_at_the_players_feet_for_its_price() {
    let (mut w, _) = ringed();
    let boots = carry(&mut w, "leather_boots", "plodding", 10);
    act(&mut w, &format!("equip:feet:{boots}"));
    let gold = carried(&w, "gold_coin");
    let topic = w.topics(ActorId(1)).pop().expect("the service");
    assert_eq!((topic.price, topic.items), (Some(500), Some(2)));
    assert!(act(&mut w, "ask:E:decurse").took_turn);
    assert_eq!(carried(&w, "gold_coin"), gold - 2 * 500);
    let said = texts(&w);
    let freed = [
        "The curse lets go of your iron ring.",
        "The curse lets go of your pair of leather boots.",
        "What it held falls at your feet.",
    ];
    assert!(
        freed.iter().all(|t| said.iter().any(|s| s == t)),
        "{said:?}"
    );
    assert_eq!(w.cursed_worn(), 0);
    let pile = w.state().current().objects_at(w.player_pos());
    assert_eq!(pile.len(), 2, "{pile:?}");
    assert!(pile.iter().all(|s| s.is_cursed(w.content())), "still");
}

#[test]
fn a_cursed_two_hander_is_paid_for_once() {
    let mut w = world();
    let sword = carry(&mut w, "great_sword", "leaden", 30);
    act(&mut w, &format!("equip:main_hand:{sword}"));
    assert_eq!(w.state().player().equipment().slots_of(sword).len(), 2);
    assert_eq!(w.cursed_worn(), 1);
}

#[test]
fn a_known_curse_makes_the_magic_worth_nothing() {
    let c = builtin();
    let plain = Stack::one(c.object_id("iron_ring").expect("ring")).worth(&c);
    let mut ring = affixed(&c, "iron_ring", &[("of_hunger", 25)]);
    assert!(ring.worth(&c) > plain, "unknown: priced as magic");
    assert!(ring.show_curse(&c));
    assert_eq!(ring.worth(&c), plain);
}

/// Loot of the floor may be cursed: some stream makes a ring so (its search is the check), and the
/// same draws never do for a kit. How often it is: the balance probe `loot_magic_cursed`.
#[test]
fn magic_made_as_loot_may_be_cursed() {
    let c = builtin();
    let ring = c.object_id("iron_ring").expect("a ring");
    let cursed = |origin, rng: &mut Rng| {
        let spec = loot::Spec::new(origin, 1).grade(LootGrade::Magic);
        loot::make(&c, &spec, ring, 1, &loot::Finder::NONE, rng).is_cursed(&c)
    };
    let mut rng = rigged_stream("curses/found", |r| cursed(loot::Origin::Floor, r));
    assert!(!cursed(loot::Origin::Kit, &mut rng));
}

/// Every base item that may be magic, made rare as a shop's goods and a starting kit's are and
/// as an heirloom is: none comes cursed.
#[test]
fn what_is_made_for_someone_is_never_cursed() {
    let c = builtin();
    let mut rng = Rng::stream(5, "curses/made");
    let bases = (c.object_defs().iter().enumerate())
        .filter(|(_, o)| o.kind.is_some() && o.frequency > 0)
        .map(|(i, _)| ObjectId(i as u16));
    let mut magic = 0;
    for base in bases {
        for stack in [
            loot::heirloom(&c, &mut rng, base, 6, (12, None)),
            made(&c, &mut rng, base, 1, 12, LootGrade::Rare),
        ] {
            magic += usize::from(stack.magic().is_some());
            assert!(!stack.is_cursed(&c), "{stack:?}");
        }
    }
    assert!(magic > 0);
}

/// Cursed things put on, the cursed dagger thrown (its curse shown), the boots taken off
/// (refused), and all freed by the temple.
#[test]
fn curses_replay_and_save() {
    let actions = "move:SE move:E pickup equip:left_ring:f equip:feet:e throw:d:7,1 \
                   remove:feet move:W move:NW ask:E:decurse";
    let (w, loaded) = replays_and_saves(world(), actions);
    let freed = loaded.state().current().objects_at(w.player_pos());
    assert_eq!(freed.len(), 3, "{freed:?}");
    assert!(freed.iter().all(|s| s.known_cursed(w.content())));
}

/// The leap takes as long as a throw of the same weapon would have.
#[test]
fn a_cursed_weapon_leaps_in_the_time_of_its_throw() {
    let (_, leapt, _) = dagger_thrown();
    let mut w = world();
    let content = w.content.clone();
    let dagger = Stack::one(content.object_id("dagger").expect("dagger"));
    let item = w.edit_player().inventory.push(dagger, &content);
    let thrown = act(&mut w, &format!("throw:{item}:6,1"));
    assert!(thrown.took_turn);
    assert_eq!(leapt.elapsed, thrown.elapsed);
}
