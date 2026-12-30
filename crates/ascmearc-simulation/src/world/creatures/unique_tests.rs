//! Unique items: made from their table, of their own rarity with a set
//! name and affixes; hidden until identified, power and lore too; placed once in all content;
//! and their powers, each read in its one place: Inflict (`World::after_blow`, through the
//! attack's profile), Vision (the eyes), and Ward (`World::afflict`).

use crate::action::AttackKind;
use crate::combat::{Blow, Strike};
use crate::content::{ContentError, Power};
use crate::magic::Rarity;
use crate::magic::describe::{self, LineKind};
use crate::test_support::{
    Rolled, Scene, draws, first_of, last as last_message, object, rig, rig_blow, run, scene,
    severity, status, times_said,
};
use crate::world::*;

/// A dark room: the player, and a giant rat three cells off (no light of its own).
fn level() -> Scene {
    scene("#######\n#@..r.#\n#.....#\n#######")
        .level("ambient = [0, 0, 0, 0]")
        .legend('r', "creature = \"rat\"")
}

fn den() -> Scene {
    scene("#######\n#@..r.#\n#.....#\n#######")
        .level("ambient = [0, 0, 0, 0]")
        .legend('r', "creature = \"rat\"")
        .start("stats = { strength = 14, dexterity = 14, toughness = 12 }")
}

fn world() -> World {
    den().seed(1).world()
}

fn unique(w: &World, id: &str) -> Stack {
    w.content().unique(id).expect(id).stack.clone()
}

/// Actor `id` carries unique item `unique` and wears or wields it in `slot`; returns where it lies.
fn wear(w: &mut World, id: ActorId, slot: &str, unique_id: &str) -> usize {
    let stack = unique(w, unique_id);
    wear_stack(w, id, slot, stack)
}

/// Actor `id` carries `stack` and wears or wields it in `slot`; returns where it lies.
fn wear_stack(w: &mut World, id: ActorId, slot: &str, stack: Stack) -> usize {
    let content = w.content().clone();
    let actor = w.state.actors.get_mut(&id).expect("actor");
    actor.edit(&content).inventory.push(stack, &content);
    let item = actor.inventory.len() - 1;
    let slot = content.slot_id(slot).expect("slot");
    let taken = crate::equipment::slots_taken(&content, actor.inventory[item].object, slot);
    actor
        .edit(&content)
        .inventory
        .put_on(&taken, item, &content);
    item
}

const HIT: Blow = Blow {
    strike: Strike::Hit { critical: false },
    damage: 1,
    kind: None,
    ..Blow::missed(None)
};

#[test]
fn unidentified_it_hides_its_name_affixes_power_and_lore() {
    let mut w = world();
    let player = w.player_id();
    let content = w.content().clone();
    let item = wear(&mut w, player, "main_hand", "widowmaker");
    let stack = |w: &World| w.state.actors[&player].inventory[item].clone();
    let hidden = stack(&w);
    assert!(hidden.known_magic().is_none());
    assert_eq!(hidden.title(&content), "stiletto");
    assert!(!hidden.describe(&content).contains("Widowmaker"));
    let lines = describe::lines(&hidden, &content);
    let shown = |lines: &[describe::Line], kind: LineKind| {
        (lines.iter())
            .filter(|l| l.kind == kind)
            .map(|l| l.english(&content))
            .collect::<Vec<_>>()
    };
    assert!(shown(&lines, LineKind::Power).is_empty());
    assert!(shown(&lines, LineKind::Lore).is_empty());
    assert!(!lines.iter().any(|l| matches!(l.kind, LineKind::Affix(_))));
    assert!(
        lines
            .iter()
            .all(|l| !l.english(&content).contains("Widowmaker"))
    );
    // Identified: its name, affixes, power, and lore, the lore last.
    run(&mut w, "identify");
    let known = stack(&w);
    assert_eq!(known.title(&content), "Widowmaker");
    assert_eq!(known.describe(&content), "Widowmaker, a stiletto");
    let lines = describe::lines(&known, &content);
    assert_eq!(shown(&lines, LineKind::Power), ["Its every cut poisons."]);
    assert_eq!(
        lines.last().map(|l| (l.kind, l.english(&content))),
        Some((
            LineKind::Lore,
            "Thin as a hatpin, and never quite clean.".to_string()
        ))
    );
    let affixes = (lines.iter()).filter(|l| matches!(l.kind, LineKind::Affix(_)));
    assert_eq!(affixes.count(), 3);
}

/// The den's content with a unique of the test's own, of `object` and `affixes`.
fn set(object: &str, affixes: &str) -> Result<Content, ContentError> {
    let table = format!(
        "[[unique]]\nid = \"test_set\"\nname = \"Test Set\"\nobject = \"{object}\"\n\
         affixes = [{affixes}]\nlevel = 12\n"
    );
    den().file("data/uniques/test_set.toml", &table).load()
}

#[test]
fn a_unique_is_made_from_its_table_unidentified() {
    let content = set("dagger", "\"keen=1\"").expect("loads");
    let def = content.unique("test_set").expect("loaded");
    let magic = def.magic();
    let named = (magic.name.as_deref(), magic.unique.as_deref());
    assert_eq!(named, (Some("Test Set"), Some("test_set")));
    assert_eq!((magic.rarity, magic.level), (Rarity::Unique, 12));
    assert!(!magic.identified);
    assert_eq!(content.object(def.object).id, "dagger");
    assert_eq!(def.stack.count, 1);
}

/// The form `"mystic=30"`: a unique's affixes are written so, never with a tier,
/// and take the first tier that rolls the value, or past the ladder its last; read at load.
#[test]
fn a_unique_sets_an_affix_value_by_hand_and_the_load_checks_it() {
    let tiers = |content: &Content, id: &str| content.affixes().get(id).expect(id).tiers.clone();
    let content = set("gold_ring", "\"mystic=40\"").expect("a value past the top tier");
    let magic = content.unique("test_set").expect("loaded").magic();
    assert_eq!(magic.affixes[0].value, 40);
    assert_eq!(
        usize::from(magic.affixes[0].tier),
        tiers(&content, "mystic").len()
    );
    // A value the ladder rolls takes the first tier that rolls it.
    let content = set("gold_ring", "\"mystic=7\"").expect("a value on the ladder");
    let affix = &content.unique("test_set").expect("loaded").magic().affixes[0];
    let first = tiers(&content, "mystic").iter().position(|t| t.holds(7));
    assert_eq!((affix.value, Some(usize::from(affix.tier) - 1)), (7, first));
    // A dice family's value is a die: its sides.
    let content = set("dagger", "\"heavy=1d12\", \"flaming=1d3\"").expect("dice");
    let magic = content.unique("test_set").expect("loaded").magic();
    let values: Vec<i32> = magic.affixes.iter().map(|a| a.value).collect();
    assert_eq!(values, [12, 3]);
    // Two dice take the tier of two (Heavy's 2d8).
    let content = set("dagger", "\"heavy=2d8\"").expect("two dice");
    let affix = &content.unique("test_set").expect("loaded").magic().affixes[0];
    let tier = &tiers(&content, "heavy")[usize::from(affix.tier) - 1];
    assert_eq!((affix.value, tier.dice, tier.min), (8, 2, 8));
    // A light's value is its light.
    let content = set("gold_ring", "\"of_light=item_glow_bright\"").expect("a light");
    let affix = &content.unique("test_set").expect("loaded").magic().affixes[0];
    assert_eq!(
        tiers(&content, "of_light")[usize::from(affix.tier) - 1].light,
        content.light_id("item_glow_bright")
    );
    // A bow takes flat damage set by hand, though Sharp never rolls on one.
    set("long_bow", "\"sharp=2\"").expect("an effect a bow's shots use");
    for (object, affixes, needle) in [
        ("gold_ring", "\"mystic=x\"", "must be a number"),
        ("gold_ring", "\"mystic:2\"", "not a tier"),
        ("gold_ring", "\"mystic\"", "not a tier"),
        ("gold_ring", "\"nothing=3\"", "unknown affix"),
        ("dagger", "\"heavy=8\"", "the value is dice"),
        ("dagger", "\"sharp=1d4\"", "must be a number"),
        ("gold_ring", "\"of_light=3\"", "a light's value is a light"),
    ] {
        let e = set(object, affixes).expect_err(affixes).to_string();
        assert!(e.contains(needle), "{affixes}: {e}");
    }
    // Two dice of six sides (Gār's): a tier of one die that rolls 6, the count kept.
    let content = set("dagger", "\"heavy=2d6\"").expect("two dice of a tier of one");
    let unique = content.unique("test_set").expect("loaded");
    assert_eq!(unique.dice("heavy"), Some(2));
    let heavy = &unique.magic().affixes[0];
    let tier = content
        .affixes()
        .get("heavy")
        .and_then(|a| a.tier(heavy.tier));
    assert_eq!((heavy.value, tier.map(|t| t.dice)), (6, Some(1)));
}

/// The save's check: a unique's affixes pass as set, the same magic on any other item is held
/// to every rule, and a unique's id goes with a unique's rarity.
#[test]
fn only_a_unique_passes_the_check_with_what_its_table_set() {
    let check = |affixes: &str, change: fn(&mut crate::magic::Magic)| {
        let content = set("gold_ring", affixes).expect("loads");
        let unique = content.unique("test_set").expect("loaded");
        let mut magic = unique.magic().clone();
        change(&mut magic);
        magic.check(content.object(unique.object), &content).is_ok()
    };
    let (past, rolled) = ("\"mystic=40\"", "\"mystic=7\"");
    let rare = |m: &mut crate::magic::Magic| (m.unique, m.rarity) = (None, Rarity::Rare);
    assert!(check(past, |_| ()), "as set");
    assert!(!check(past, rare), "past the top on a rare");
    assert!(check(rolled, rare), "a rare of a value the ladder rolls");
    assert!(
        !check(rolled, |m| m.rarity = Rarity::Rare),
        "its id on a rare"
    );
    assert!(
        !check(rolled, |m| m.unique = None),
        "a unique without its id"
    );
}

/// A unique follows no affix rule (the owner): its table is taken as written, any value,
/// any dice, any light, any number of one kind or category, on any base, never trimmed; the one
/// check left is that each affix exists.
#[test]
fn a_unique_follows_no_affix_rule() {
    for (object, affixes) in [
        // Nothing, or less than the first tier rolls.
        ("gold_ring", "\"mystic=0\""),
        ("gold_ring", "\"mystic=1\""),
        ("gold_ring", "\"mystic=-3\""),
        // Dice no tier rolls.
        ("dagger", "\"heavy=1d1\""),
        ("dagger", "\"heavy=2d6\""),
        ("dagger", "\"heavy=9d20\""),
        // An effect with nothing to change on its base (Range on a ring, a draw on a crossbow).
        ("gold_ring", "\"hunters=3\""),
        ("heavy_crossbow", "\"steady=6\""),
        // Two of one category, and more suffixes than a rare's three.
        ("gold_ring", "\"mystic=30\", \"mystic=31\""),
        (
            "gold_ring",
            "\"of_the_ox=2\", \"of_the_bear=2\", \"of_the_lynx=2\", \"of_the_owl=2\", \"of_vitality=9\"",
        ),
    ] {
        let content = set(object, affixes).unwrap_or_else(|e| panic!("{affixes}: {e}"));
        let unique = content.unique("test_set").expect("loaded");
        let count = affixes.matches('=').count();
        assert_eq!(
            unique.magic().affixes.len(),
            count,
            "{affixes}: every affix kept"
        );
        let def = content.object(unique.object);
        unique.magic().check(def, &content).expect(affixes);
    }
    // Dice between the tiers' counts keep their count; a light no tier gives keeps its light.
    let content = set("dagger", "\"heavy=2d6\"").expect("two dice");
    let magic = content.unique("test_set").expect("loaded").magic();
    let rolled = magic.rolled(&content);
    assert_eq!((rolled[0].dice, rolled[0].value), (2, 6));
    let content = set("gold_ring", "\"of_light=radiant_hammer\"").expect("a light");
    let magic = content.unique("test_set").expect("loaded").magic();
    let rolled = magic.rolled(&content);
    assert_eq!(rolled[0].light, content.light_id("radiant_hammer"));
}

/// A level's `[[item]]` may write an affix with its value, held within the ladder and
/// the affix's bases as a rolled one is.
#[test]
fn an_item_writes_an_affix_with_its_value_within_the_ladder() {
    let load = |affixes: &str| {
        level()
            .level(&format!(
                "[[item]]\nat = [2, 1]\nobject = \"gold_ring\"\naffixes = [{affixes}]"
            ))
            .load()
            .map_err(|e| e.to_string())
    };
    load("\"mystic=7\"").expect("a value the ladder rolls");
    let e = load("\"mystic=30\"").expect_err("past the ladder");
    assert!(e.contains("no tier of `mystic` rolls it"), "{e}");
    assert!(!e.contains("a unique's"), "{e}");
    let e = load("\"sharp=2\"").expect_err("off the bases");
    assert!(e.contains("does not roll on"), "{e}");
}

#[test]
fn a_unique_is_placed_by_its_id() {
    // A unique of the test's own: the shipped ones are placed already (the criminals' gear).
    let place = |map: &str| {
        scene(map).file(
            "data/uniques/test_blade.toml",
            "[[unique]]\nid = \"test_blade\"\nname = \"Test Blade\"\nobject = \"stiletto\"\n\
             affixes = [\"of_celerity=8\"]\n",
        )
    };
    let load = |objects: &str| {
        (place("####\n#@o#\n####").legend('o', &format!("objects = {objects}")))
            .load()
            .map(|_| ())
            .map_err(|e| e.to_string())
    };
    // Placements are not counted: content places each once, the author's promise.
    load(r#"["unique:test_blade", "unique:test_blade"]"#).expect("twice loads");
    load(r#"["unique:test_blade*2"]"#).expect("two at once loads");
    let unknown = load(r#"["unique:nobody"]"#).expect_err("unknown");
    assert!(
        unknown.contains("unknown unique item `nobody`"),
        "{unknown}"
    );
    // Once is fine, and a legend wields it by the same name.
    let content = (place("#####\n#@.k#\n#####"))
        .legend(
            'k',
            "creature = \"kobold\", carry = [\"unique:test_blade\"], wield = \"unique:test_blade\"",
        )
        .content();
    let spawn = &content.level("scene").expect("level").creatures[0];
    assert_eq!(spawn.carry.len(), 1);
    assert!(spawn.equipment.holds(0), "wielded");
}

/// The player wielding Widowmaker, a far giant rat to strike, its hit points high.
fn widowmaker() -> (World, ActorId, ActorId, usize) {
    let mut w = world();
    let (player, foe) = (w.player_id(), first_of(&w, "rat"));
    let item = wear(&mut w, player, "main_hand", "widowmaker");
    w.state.actors.get_mut(&foe).expect("rat").hp = 10_000;
    (w, player, foe, item)
}

#[test]
fn widowmakers_poison_rides_every_blow_and_is_the_powers_not_the_knifes() {
    let (w, player, _, item) = widowmaker();
    let content = w.content().clone();
    let poisons = |me: &Actor| {
        let riders = me.melee(&content).riders;
        riders
            .iter()
            .any(|r| Some(r.kind) == content.damage_type_id("poison"))
    };
    let mut me = w.state.actors[&player].clone();
    assert!(poisons(&me));
    let knife = Stack::one(object(&w, "stiletto"));
    (me.edit(&content).inventory).change(item, &content, |s| *s = knife);
    assert!(!poisons(&me));
}

/// A degree by its power, one by its poison damage.
#[test]
fn a_widowmaker_hit_poisons_two_degrees_and_a_miss_does_not() {
    for (rolled, poisoned) in [(Rolled::Hit, Some(2)), (Rolled::Miss, None)] {
        let (mut w, player, foe, _) = widowmaker();
        let profile = w.state.actors[&player].melee(w.content());
        rig_blow(&mut w, (player, foe), rolled);
        w.attack_with(player, foe, AttackKind::Melee, profile, &mut Vec::new());
        assert_eq!(severity(&w, foe, "poisoned"), poisoned);
    }
}

#[test]
fn widowmakers_poisoning_draws_nothing() {
    let (mut w, player, foe, _) = widowmaker();
    let profile = w.state.actors[&player].melee(w.content());
    let made = profile.on_hit.clone();
    let before = draws(&w);
    w.after_blow(
        player,
        foe,
        AttackKind::Melee,
        (&HIT, &made),
        &mut Vec::new(),
    );
    assert_eq!(draws(&w), before);
}

#[test]
fn a_kick_carries_nothing_of_widowmaker() {
    let (w, player, _, _) = widowmaker();
    assert!(w.state.actors[&player].kick(w.content()).on_hit.is_empty());
}

/// The player wielding High Toby with arrows ready, and the rat.
fn high_toby() -> (World, ActorId, ActorId) {
    let mut w = world();
    let (player, foe) = (w.player_id(), first_of(&w, "rat"));
    wear(&mut w, player, "missile_weapon", "high_toby");
    let arrows = Stack::new(w.content().object_id("arrow").expect("arrow"), 20);
    wear_stack(&mut w, player, "missiles", arrows);
    (w, player, foe)
}

/// A blunt hit of High Toby's on the rat (no wound of its own bleeds it, a big hit's,
/// docs/dev/combat.md), its rider's draw rigged to land or not (`status/rider`, at its chance).
fn shot_with_high_toby(lands: bool) -> World {
    let (mut w, player, foe) = high_toby();
    let profile = w.state.actors[&player].ranged(w.content()).expect("a shot");
    let blunt = Blow {
        kind: w.content().damage_type_id("bludgeoning"),
        ..HIT
    };
    let label = format!("status/rider/player/{}", w.state.actors.key(foe));
    let chance = u32::from(profile.on_hit[0].chance);
    rig(&mut w, &label, |rng| rng.chance(chance) == lands);
    let made = profile.on_hit.clone();
    w.after_blow(
        player,
        foe,
        AttackKind::Ranged,
        (&blunt, &made),
        &mut Vec::new(),
    );
    w
}

#[test]
fn a_high_toby_hit_bleeds_the_foe_when_its_draw_lands() {
    for lands in [true, false] {
        let w = shot_with_high_toby(lands);
        let bleeds = severity(&w, first_of(&w, "rat"), "bleeding").is_some();
        assert_eq!(bleeds, lands);
    }
}

#[test]
fn high_tobys_rider_takes_one_draw() {
    let (mut w, player, foe) = high_toby();
    let profile = w.state.actors[&player].ranged(w.content()).expect("a shot");
    let blunt = Blow {
        kind: w.content().damage_type_id("bludgeoning"),
        ..HIT
    };
    let made = profile.on_hit.clone();
    let before = draws(&w);
    w.after_blow(
        player,
        foe,
        AttackKind::Ranged,
        (&blunt, &made),
        &mut Vec::new(),
    );
    assert_eq!(draws(&w), before + 1);
}

#[test]
fn the_bedes_give_darkvision_while_worn_and_not_after() {
    let mut w = world();
    let content = w.content.clone();
    let (player, foe) = (w.player_id(), first_of(&w, "rat"));
    assert_eq!(w.eyes().darkvision, 0, "normal eyes");
    let item = wear(&mut w, player, "neck", "unhalwed_bedes");
    assert_eq!(w.eyes().darkvision, 5, "darkvision while worn");
    assert_eq!(w.eyes().id, "normal", "the base profile's name stays");
    // In the dark, the rat three cells off is seen only with it.
    let seen = |w: &mut World| {
        w.perceive(&mut Vec::new());
        (w.perception().actors().iter()).any(|a| a.id == foe)
    };
    assert!(seen(&mut w));
    w.edit_actor(player)
        .expect("player")
        .inventory
        .take_off(item, &content);
    assert_eq!(w.eyes().darkvision, 0, "and not after");
    assert!(!seen(&mut w));
    // The dev profile shows itself as it is.
    let neck = w.content().slot_id("neck").expect("neck");
    let me = w.state.actors.get_mut(&player).expect("player");
    me.edit(&content).inventory.put_on(&[neck], item, &content);
    assert_eq!(w.eyes().darkvision, 5, "on again");
    run(&mut w, "vision:normal");
    assert_eq!(w.eyes().darkvision, 0, "the dev override wins");
    // A creature wearing it sees in the dark too.
    let content = w.content().clone();
    let before = w.state.actors[&foe].eyes(&content).darkvision;
    wear(&mut w, foe, "neck", "unhalwed_bedes");
    let after = w.state.actors[&foe].eyes(&content).darkvision;
    assert_eq!(after, before.max(5));
}

#[test]
fn the_turncoat_wards_off_fear() {
    let mut w = world();
    let (player, foe) = (w.player_id(), first_of(&w, "rat"));
    let frightened = status(&w, "frightened");
    w.afflict(player, frightened, 1, None, &mut Vec::new());
    assert_eq!(
        severity(&w, player, "frightened"),
        Some(1),
        "fear takes the unarmoured"
    );
    w.edit_actor(player)
        .expect("player")
        .effects
        .remove(frightened);
    wear(&mut w, player, "body", "turncoat");
    let mut events = Vec::new();
    w.afflict(player, frightened, 1, Some(foe), &mut events);
    w.perceive(&mut events);
    assert_eq!(severity(&w, player, "frightened"), None);
    assert_eq!(last_message(&w), "Fear finds no hold on you.");
    // Only fear: poison takes as ever.
    let poisoned = status(&w, "poisoned");
    w.afflict(player, poisoned, 1, None, &mut Vec::new());
    assert_eq!(severity(&w, player, "poisoned"), Some(1));
    // A creature wearing it is not frightened either, and nothing is said.
    let said = w.messages().len();
    wear(&mut w, foe, "body", "turncoat");
    w.afflict(foe, frightened, 1, Some(player), &mut Vec::new());
    assert_eq!(severity(&w, foe, "frightened"), None);
    assert_eq!(w.messages().len(), said);
}

/// An aura of fear that a warded player fails to resist is told of the ward, as a blow's fear
/// is: the ward is `afflict`'s, after the aura's own Willpower check.
#[test]
fn the_turncoat_wards_off_an_aura_of_fear_and_says_so() {
    let mut w = world();
    let content = w.content.clone();
    let (player, foe) = (w.player_id(), first_of(&w, "rat"));
    let banshee = w.content().creature_id("banshee").expect("a banshee");
    let beside = w.state.actors[&player].pos.step(Dir::E);
    let them = w.state.actors.get_mut(&foe).expect("the rat");
    them.edit(&content).creature = banshee;
    them.pos = beside;
    wear(&mut w, player, "body", "turncoat");
    let keys = [player, foe].map(|id| w.state.actors.key(id).to_string());
    let label = format!("aura/resist/{}/{}", keys[0], keys[1]);
    let fumble = crate::combat::FUMBLE;
    rig(&mut w, &label, |rng| {
        crate::combat::roll_natural(rng) == fumble
    });
    let mut events = Vec::new();
    w.aura_turn(foe, &mut events);
    w.perceive(&mut events);
    assert_eq!(severity(&w, player, "frightened"), None, "warded");
    assert_eq!(times_said(&w, "Fear finds no hold on you."), 1);
}

/// The Light power: the Radiant lights its bearer's surroundings while wielded.
#[test]
fn the_radiant_lights_the_dark_while_wielded_and_not_after() {
    let mut w = world();
    let (player, foe) = (w.player_id(), first_of(&w, "rat"));
    let content = w.content().clone();
    let power = content
        .unique("radiant")
        .expect("the Radiant")
        .power
        .clone();
    let Some(Power::Light(preset)) = power else {
        panic!("{power:?}")
    };
    // In the dark, the rat three cells off is seen only by its light.
    let seen = |w: &mut World| {
        w.perceive(&mut Vec::new());
        (w.perception().actors().iter()).any(|a| a.id == foe)
    };
    let lit_here = |w: &World| {
        (w.perception().light_sources().iter())
            .any(|s| s.preset() == Some(preset) && s.pos() == Some(w.player_pos()))
    };
    assert!(!seen(&mut w), "dark without it");
    let item = wear(&mut w, player, "main_hand", "radiant");
    assert_eq!(w.state.actors[&player].mods().light, Some(preset));
    assert!(seen(&mut w), "its light shows the rat");
    assert!(lit_here(&w), "a light on its bearer, unidentified too");
    // Carried and not wielded, it gives none.
    w.edit_actor(player)
        .expect("player")
        .inventory
        .take_off(item, &content);
    assert_eq!(w.state.actors[&player].mods().light, None);
    assert!(!seen(&mut w), "dark again");
    // A creature wielding it lights itself up.
    wear(&mut w, foe, "main_hand", "radiant");
    assert!(seen(&mut w), "the rat's own light shows it");
}

/// The Range power: Silverstrike shoots its times as far as a long bow.
#[test]
fn silverstrike_shoots_its_times_as_far_as_its_bow() {
    let content = world().content().clone();
    let bow = content.object_id("long_bow").expect("long bow");
    let range = |stack: Stack| {
        let mut w = world();
        let player = w.player_id();
        wear_stack(&mut w, player, "missile_weapon", stack);
        w.state.actors[&player].launcher_range(&content)
    };
    let plain = range(Stack::new(bow, 1)).expect("a bow's range");
    assert_eq!(Some(plain), content.object(bow).range, "no talent adds");
    let silverstrike = content.unique("silverstrike").expect("Silverstrike");
    let Some(Power::Range(times)) = silverstrike.power else {
        panic!("{:?}", silverstrike.power)
    };
    let far = Some(i32::from(times) * plain);
    assert_eq!(range(silverstrike.stack.clone()), far);
    // Its numbers say so too, once it is identified (before, a long bow's).
    let mut known = silverstrike.stack.clone();
    let numbers = |s: &Stack| crate::magic::numbers::Numbers::of(s, &content);
    assert_eq!(numbers(&known).attack.and_then(|a| a.range), Some(plain));
    known.identify();
    let numbers = numbers(&known);
    assert_eq!(numbers.attack.and_then(|a| a.range), far);
}

/// A Light power names a light preset, a Range power is 2 or more on a base with a range, and a
/// power names one rule.
#[test]
fn the_load_checks_light_and_range_powers() {
    let load = |object: &str, power: &str| {
        den()
            .file(
                "data/uniques/test_power.toml",
                &format!(
                    "[[unique]]\nid = \"test_power\"\nname = \"Test Power\"\n\
             object = \"{object}\"\naffixes = [\"keen=1\"]\n\
             power = {{ {power}, phrase = \"It does.\" }}\n"
                ),
            )
            .load()
            .map(|_| ())
            .map_err(|e| e.to_string())
    };
    load("war_hammer", "light = \"torch\"").expect("a light preset");
    load("short_bow", "range = 3").expect("three times as far");
    for (object, power, needle) in [
        (
            "war_hammer",
            "light = \"nothing\"",
            "unknown light `nothing`",
        ),
        ("short_bow", "range = 1", "2 or more"),
        ("war_hammer", "range = 2", "needs a base that shoots"),
        ("short_bow", "range = 2, light = \"torch\"", "name one of"),
    ] {
        let e = load(object, power).expect_err(power);
        assert!(e.contains(needle), "{power}: {e}");
    }
}

#[test]
fn a_unique_survives_a_save() {
    let (w, ..) = widowmaker();
    let loaded = crate::save::decode(&crate::save::encode(&w), w.content().clone());
    assert_eq!(loaded.expect("loads").state(), w.state());
}

#[test]
fn a_unique_unidentified_says_it_is_unique() {
    let w = world();
    let widowmaker = unique(&w, "widowmaker");
    assert_eq!(widowmaker.describe(w.content()), "a stiletto (unique)");
    let line = describe::lines(&widowmaker, w.content())[0].english(w.content());
    assert!(line.starts_with("Unique stiletto"), "{line}");
}

/// A chest kicked or blown apart never destroys a unique in it, and draws nothing for it.
#[test]
fn a_breaking_chest_spares_a_unique() {
    use crate::chest::{Breaking, destroyed};
    use crate::rng::Rng;
    let w = world();
    let sword = Stack::one(w.content().object_id("long_sword").expect("sword"));
    for how in [Breaking::Smashed, Breaking::BlownUp] {
        let holds = vec![unique(&w, "widowmaker"), sword.clone()];
        let mut rng = Rng::stream(1, "test");
        let (kept, lost) = destroyed(holds, how, 100, (|_| false, |_| false), &mut rng);
        assert_eq!(kept, [unique(&w, "widowmaker")], "{how:?}");
        assert_eq!(lost, std::slice::from_ref(&sword), "{how:?}");
        // One draw, the sword's: the stream goes on as if the unique were not there.
        let mut alone = Rng::stream(1, "test");
        destroyed(
            vec![sword.clone()],
            how,
            100,
            (|_| false, |_| false),
            &mut alone,
        );
        assert_eq!(rng, alone);
    }
}
