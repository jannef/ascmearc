//! Animated blades: what a blade is made of (a melee weapon of its level, made magic or rare by
//! the tier's odds, wielded with a rank), how it shows, and the family read as one kind by first
//! kills, kill quests, and tag objectives.

use crate::magic::Rarity;
use crate::test_support::{
    Rolled, Scene, actor_at, builtin, object, outfit, rig_blow, scene, spoken, wear,
};
use crate::world::combat::fight::Harm;
use crate::world::*;

const QUESTS: &str = r#"
[[quest]]
id = "blades"
name = "Blades"
giver = "shopkeeper"
type = "kill"
target = "animated_blade"
count = 5
offer = "Blades."
accept = "Good."
reminder = "Blades."
done = "Thanks."

[[quest]]
id = "things"
name = "Things"
giver = "shopkeeper"
type = "kill"
target = "trait:animated"
count = 50
offer = "Things."
accept = "Good."
reminder = "Things."
done = "Thanks."
"#;

/// A lit hall: the player between a blade of level 5 (west) and one of 12 (east), one of 20
/// further on.
fn place() -> Scene {
    scene("#########\n#.......#\n#.a@b.c.#\n#.......#\n#########")
        .legend('a', "creature = \"animated_blade_5\"")
        .legend('b', "creature = \"animated_blade_12\"")
        .legend('c', "creature = \"animated_blade_20\"")
        .file("data/quests/blade_test.toml", QUESTS)
}

fn hall() -> World {
    let mut w = place().world();
    w.state.quests = crate::test_support::quests(
        r#"{"records": {"blades": {"stage": "active"}, "things": {"stage": "active"}}}"#,
    );
    w.state.quests.rebuild(&w.content);
    w
}

#[test]
fn a_blade_wields_a_melee_weapon_of_its_level_with_a_rank() {
    let w = hall();
    let content = w.content();
    let main = content.slot_id("main_hand").expect("main hand");
    let melee = content.item_class_id("melee_weapons").expect("melee");
    let mut ranks = Vec::new();
    for (x, level) in [(2, 5u8), (4, 12), (6, 20)] {
        let blade = &w.state.actors[&actor_at(&w, x, 2)];
        assert_eq!(blade.inventory.len(), 1, "one weapon");
        let weapon = &blade.inventory[0];
        let def = content.object(weapon.object);
        assert_eq!(blade.equipment().get(main), Some(0), "wielded");
        assert_eq!(def.class, melee);
        assert!(def.level <= level && def.frequency > 0, "{}", def.id);
        let skill = def.skill.expect("a weapon skill");
        ranks.push(blade.weapon_skills.value(skill));
        // Shown by its weapon: its glyph, in its material's colour.
        let view = w.perception();
        let seen = view.actor_at(Pos::new(x, 2)).expect("seen");
        assert_eq!(seen.glyph(content), def.glyph);
        assert_eq!(seen.fg(content), weapon.fg(content));
    }
    assert!(
        0 < ranks[0] && ranks.is_sorted_by(|a, b| a < b),
        "by level: {ranks:?}"
    );
}

/// The chances in percent that a piece of `creature` (a family's) is made at least magic, and
/// rare: its tier's ramps at its level (`animated::compose_slots`).
fn odds(content: &Content, creature: &str) -> (u32, u32) {
    let def = content.creature(content.creature_id(creature).expect(creature));
    let tier = (content.animated())
        .family_tier(def.animated.as_ref())
        .expect("a family");
    let at = |ramp: Option<crate::content::Ramp>| {
        u32::try_from(ramp.expect("a ramp").at(def.level)).expect("a percent")
    };
    (at(tier.magic), at(tier.rare))
}

/// The first piece of `creature` (a family's: its first line, the weapon) composed from a stream
/// rigged so that its grade draw comes to `roll`: the stream mirrors
/// `animated::piece`, its line's chance, its base item, then `below(100)`.
fn first_piece(content: &Content, creature: &str, roll: u32) -> Rarity {
    let c = content.creature_id(creature).expect(creature);
    let def = content.creature(c);
    let line = &content.animated().lines[def.animated.as_ref().expect("animated").tier][0];
    let spec = crate::magic::loot::Spec::new(crate::magic::loot::Origin::Animated, def.level)
        .classes(&line.classes);
    let seed = crate::test_support::rig_seed("animated/test", |rng| {
        rng.chance(u32::from(line.chance))
            && crate::magic::loot::base(content, &spec, rng).is_some()
            && rng.below(100) == roll
    });
    let mut rng = crate::animated::stream(seed, "test");
    let pack = crate::animated::compose_slots(content, &mut rng, c);
    pack.items[0].rarity()
}

#[test]
fn a_piece_is_graded_by_its_roll_under_the_tiers_odds() {
    let content = builtin();
    let blade = "animated_blade_20";
    let (magic, rare) = odds(&content, blade);
    assert!(0 < rare && rare < magic, "{rare} {magic}");
    for (roll, is_rare, is_magic) in [
        (rare - 1, true, true),
        (rare, false, true),
        (magic - 1, false, true),
        (magic, false, false),
    ] {
        let piece = first_piece(&content, blade, roll);
        assert!(!is_rare || piece == Rarity::Rare, "{roll}: {piece:?}");
        assert_eq!(piece >= Rarity::Magic, is_magic, "{roll}: {piece:?}");
    }
}

/// Kills actor `id` outright by the player's hand.
fn kill(w: &mut World, id: ActorId) {
    let player = w.player_id();
    assert!(
        w.hurt(id, 10_000, Harm::Actor(player), &mut Vec::new()),
        "it died"
    );
}

#[test]
fn a_family_is_learnt_of_and_counted_as_one_kind() {
    let mut w = hall();
    let (a, b) = (actor_at(&w, 2, 2), actor_at(&w, 4, 2));
    kill(&mut w, a);
    kill(&mut w, b);
    let learnt = (spoken(&w, &w.action.news).iter())
        .filter(|m| *m == "You learn something of animated blades.")
        .count();
    assert_eq!(learnt, 1, "once for the family");
    assert!(w.state.progress.discovered.kills.contains("animated_blade"));
    // Both count toward the family's quest and the tag's; the tally is the family's.
    let quests = crate::test_support::quest_log(&w);
    let status = |id: &str| (quests.iter().find(|q| q.id == id)).map(|q| q.status.clone());
    assert_eq!(status("blades").as_deref(), Some("2 / 5 killed."));
    assert_eq!(status("things").as_deref(), Some("2 / 50 killed."));
    assert_eq!(w.state.quests.killed("animated_blade"), 2);
    // The tag's objective names the family once.
    let objective = (quests.iter().find(|q| q.id == "things")).map(|q| q.objective.clone());
    let objective = objective.expect("logged");
    assert_eq!(
        objective.matches("animated blades").count(),
        1,
        "{objective}"
    );
    assert!(objective.contains("animated teapots"), "{objective}");
}

#[test]
fn a_blade_fights_with_its_weapon() {
    for (weapon, kind) in [("rapier", "piercing"), ("mace", "bludgeoning")] {
        let mut w = hall();
        let (blade, player) = (actor_at(&w, 4, 2), w.player_id());
        let stack = Stack::one(object(&w, weapon));
        outfit(&mut w, blade, [stack]);
        rig_blow(&mut w, (blade, player), Rolled::Hit);
        let mut events = Vec::new();
        w.attack(blade, player, &mut events);
        let kind = w.content().damage_type_id(kind).expect(kind);
        let struck = |e: &Event| matches!(e, Event::Attacked { damage: Some(d), .. } if *d == kind);
        assert!(events.iter().any(struck), "{weapon}: {events:?}");
    }
}

#[test]
fn a_blade_in_more_gear_is_still_shown_by_its_weapon() {
    let mut w = hall();
    let blade = actor_at(&w, 4, 2);
    let weapon = w.state.actors[&blade].inventory[0].fg(w.content());
    for id in ["leather_boots", "iron_helm"] {
        let stack = Stack::one(object(&w, id));
        wear(&mut w, blade, stack);
    }
    w.perceive(&mut Vec::new());
    let view = w.perception();
    let seen = view.actor_at(Pos::new(4, 2)).expect("in sight");
    assert_eq!(seen.shape.map(|s| s.fg), Some(weapon));
    assert_eq!(view.gear(blade).count(), 3, "its gear in plain sight");
}
